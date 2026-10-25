//! User controls shared by native desktop and Android audio adapters.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub echo_cancellation: bool,
    pub noise_suppression: bool,
    pub auto_gain_control: bool,
    pub auto_gain_strength: f32,
    pub high_pass_filter: bool,
    pub gate_enabled: bool,
    pub gate_threshold_db: f32,
    pub gate_strength: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            echo_cancellation: true,
            noise_suppression: false,
            auto_gain_control: false,
            auto_gain_strength: 50.0,
            high_pass_filter: false,
            gate_enabled: false,
            gate_threshold_db: -50.0,
            gate_strength: 75.0,
        }
    }
}

impl Settings {
    pub fn normalized(mut self) -> Self {
        self.gate_threshold_db = if self.gate_threshold_db.is_finite() {
            self.gate_threshold_db.clamp(-80.0, -20.0)
        } else {
            -50.0
        };
        self.gate_strength = if self.gate_strength.is_finite() {
            self.gate_strength.clamp(0.0, 100.0)
        } else {
            0.0
        };
        self.auto_gain_strength = if self.auto_gain_strength.is_finite() {
            self.auto_gain_strength.clamp(0.0, 100.0)
        } else {
            0.0
        };
        self
    }
}

/// A bounded automatic gain stage before the user's final input-volume control.
pub struct AutomaticGain {
    gain: f32,
}
impl Default for AutomaticGain {
    fn default() -> Self {
        Self { gain: 1.0 }
    }
}
impl AutomaticGain {
    pub fn process(&mut self, samples: &mut [i16], settings: Settings) {
        self.process_gated(samples, settings, true);
    }
    pub fn process_gated(&mut self, samples: &mut [i16], settings: Settings, allow_boost: bool) {
        let s = settings.normalized();
        if !s.auto_gain_control || s.auto_gain_strength == 0.0 {
            self.gain = 1.0;
            return;
        }
        if samples.is_empty() {
            return;
        }
        let rms = (samples
            .iter()
            .map(|s| (*s as f64 / 32768.0).powi(2))
            .sum::<f64>()
            / samples.len() as f64)
            .sqrt() as f32;
        let target = if rms < 0.003 || !allow_boost {
            1.0
        } else {
            (0.125 / rms).clamp(0.1, 1.0 + 3.0 * s.auto_gain_strength / 100.0)
        };
        if !allow_boost {
            self.gain = self.gain.min(1.0);
        }
        let smoothing = 1.0 - (-1.0f32 / (48000.0 * 0.3)).exp();
        for sample in samples {
            self.gain += (target - self.gain) * smoothing;
            *sample = (*sample as f32 * self.gain)
                .round()
                .clamp(-32768.0, 32767.0) as i16;
        }
    }
}

/// Soft gate: retain 150ms of speech tail, then smoothly attenuate quiet input.
/// Strength blends the original with the gated signal; 0% is an exact bypass.
pub struct NoiseGate {
    gain: f32,
    hold_seconds: f32,
}
impl Default for NoiseGate {
    fn default() -> Self {
        Self {
            gain: 1.0,
            hold_seconds: 0.0,
        }
    }
}
impl NoiseGate {
    pub fn allows_boost(&self) -> bool {
        self.hold_seconds > 0.0
    }
    pub fn process(&mut self, samples: &mut [i16], settings: Settings) {
        let settings = settings.normalized();
        if !settings.gate_enabled || settings.gate_strength == 0.0 {
            *self = Self::default();
            return;
        }
        if samples.is_empty() {
            return;
        }
        let rms = (samples
            .iter()
            .map(|s| (*s as f64 / 32768.0).powi(2))
            .sum::<f64>()
            / samples.len() as f64)
            .sqrt();
        let duration = samples.len() as f32 / 48000.0;
        if rms >= 10.0f64.powf(settings.gate_threshold_db as f64 / 20.0) {
            self.hold_seconds = 0.15;
        } else {
            self.hold_seconds = (self.hold_seconds - duration).max(0.0);
        }
        let target = if self.hold_seconds > 0.0 {
            1.0
        } else {
            1.0 - settings.gate_strength / 100.0
        };
        let time = if target > self.gain { 0.005 } else { 0.1 };
        let smoothing = 1.0 - (-1.0f32 / (48000.0 * time)).exp();
        for sample in samples {
            self.gain += (target - self.gain) * smoothing;
            *sample = (*sample as f32 * self.gain).round() as i16;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn automatic_gain_has_adjustable_boost_and_exact_bypass() {
        let mut outputs = Vec::new();
        for strength in [0.0, 50.0, 100.0] {
            let mut gain = AutomaticGain::default();
            let settings = Settings {
                auto_gain_control: true,
                auto_gain_strength: strength,
                ..Default::default()
            };
            let mut pcm = [1000; 480];
            for _ in 0..300 {
                pcm.fill(1000);
                gain.process(&mut pcm, settings);
            }
            outputs.push(pcm[479]);
        }
        assert_eq!(outputs[0], 1000);
        assert!((outputs[1] - 2500).abs() < 20);
        assert!((outputs[2] - 4000).abs() < 20);
    }
    #[test]
    fn disabled_or_zero_strength_gate_preserves_quiet_speech() {
        for settings in [
            Settings::default(),
            Settings {
                gate_enabled: true,
                gate_strength: 0.0,
                ..Default::default()
            },
        ] {
            let mut gate = NoiseGate::default();
            let original = [-32768, -10, -1, 0, 1, 10, 32767];
            let mut pcm = original;
            gate.process(&mut pcm, settings);
            assert_eq!(pcm, original);
        }
    }
    #[test]
    fn gate_strength_and_threshold_change_actual_quiet_pcm() {
        let mut peaks = Vec::new();
        for strength in [0.0, 50.0, 100.0] {
            let mut gate = NoiseGate::default();
            let settings = Settings {
                gate_enabled: true,
                gate_strength: strength,
                gate_threshold_db: -30.0,
                ..Default::default()
            };
            let mut samples = vec![100; 480];
            for _ in 0..100 {
                samples.fill(100);
                gate.process(&mut samples, settings);
            }
            peaks.push(samples[479]);
        }
        assert_eq!(peaks, [100, 50, 0]);
        let mut gate = NoiseGate::default();
        let mut samples = vec![100; 480];
        gate.process(
            &mut samples,
            Settings {
                gate_enabled: true,
                gate_strength: 100.0,
                gate_threshold_db: -80.0,
                ..Default::default()
            },
        );
        assert!(samples.iter().all(|s| *s == 100));
    }
    #[test]
    fn speech_tail_survives_brief_pauses_and_disabling_restores_immediately() {
        let settings = Settings {
            gate_enabled: true,
            gate_strength: 100.0,
            ..Default::default()
        };
        let mut gate = NoiseGate::default();
        gate.process(&mut [10000; 480], settings);
        for _ in 0..10 {
            let mut quiet = [10; 480];
            gate.process(&mut quiet, settings);
            assert!(quiet.iter().all(|s| *s == 10));
        }
        let mut quiet = [10; 480];
        gate.process(&mut quiet, Settings::default());
        assert_eq!(quiet, [10; 480]);
    }
}
