use crate::audio_processing::{AutomaticGain, NoiseGate, Settings};
use libwebrtc::native::apm::AudioProcessingModule;
use std::{
    collections::{HashMap, VecDeque},
    time::{Duration, Instant},
};

pub struct Processor {
    settings: Settings,
    apm: AudioProcessingModule,
    gate: NoiseGate,
    gain: AutomaticGain,
    // A bounded queue per remote publication; combine simultaneous sources
    // into one render reference at the microphone's 10ms capture cadence.
    reference: HashMap<String, (Instant, VecDeque<[i16; 480]>)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_filters_off_is_an_exact_pcm_bypass() {
        let mut processor = Processor::default();
        processor.configure(Settings {
            echo_cancellation: false,
            ..Default::default()
        });
        let original: Vec<_> = (0..480)
            .map(|i| ((i * 7919) % 65536 - 32768) as i16)
            .collect();
        let mut pcm = original.clone();
        processor.process(&mut pcm).unwrap();
        assert_eq!(pcm, original);
    }

    #[test]
    fn high_pass_toggle_removes_dc_and_turning_off_restores_raw_input() {
        let mut processor = Processor::default();
        processor.configure(Settings {
            echo_cancellation: false,
            high_pass_filter: true,
            ..Default::default()
        });
        let mut pcm = [1000; 480];
        for _ in 0..100 {
            pcm.fill(1000);
            processor.process(&mut pcm).unwrap();
        }
        assert!(pcm.iter().map(|s| s.abs() as i32).sum::<i32>() / 480 < 100);
        processor.configure(Settings {
            echo_cancellation: false,
            ..Default::default()
        });
        pcm.fill(1000);
        processor.process(&mut pcm).unwrap();
        assert_eq!(pcm, [1000; 480]);
    }

    #[test]
    fn web_rtc_noise_suppression_changes_actual_stationary_noise() {
        let mut processor = Processor::default();
        processor.configure(Settings {
            echo_cancellation: false,
            noise_suppression: true,
            ..Default::default()
        });
        let mut rng = 1234u32;
        let (mut input_energy, mut output_energy) = (0f64, 0f64);
        for frame in 0..300 {
            let mut pcm = [0; 480];
            for value in &mut pcm {
                rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
                *value = (((rng >> 16) as i32 - 32768) / 16) as i16;
            }
            if frame > 200 {
                input_energy += pcm.iter().map(|s| (*s as f64).powi(2)).sum::<f64>();
            }
            processor.process(&mut pcm).unwrap();
            if frame > 200 {
                output_energy += pcm.iter().map(|s| (*s as f64).powi(2)).sum::<f64>();
            }
        }
        assert!(
            output_energy < input_energy * 0.8,
            "Noise suppression must attenuate synthetic background noise"
        );
    }

    #[test]
    fn echo_reference_keeps_sources_separate_and_buffers_bounded() {
        let mut processor = Processor::default();
        let stereo: Vec<_> = [12000, -4000].into_iter().cycle().take(960).collect();
        for _ in 0..30 {
            processor.reference("voice", &stereo);
        }
        processor.reference("screen", &[2000; 960]);
        assert_eq!(processor.reference["voice"].1.len(), 10);
        assert_eq!(processor.reference["voice"].1[0], [4000; 480]);
        assert_eq!(processor.reference["screen"].1.len(), 1);
        processor.process(&mut [0; 480]).unwrap();
        assert_eq!(processor.reference["voice"].1.len(), 9);
        assert_eq!(processor.reference["screen"].1.len(), 0);
    }

    #[test]
    fn closed_gate_is_never_compensated_by_automatic_gain() {
        let mut processor = Processor::default();
        processor.configure(Settings {
            echo_cancellation: false,
            gate_enabled: true,
            gate_threshold_db: -20.0,
            gate_strength: 50.0,
            auto_gain_control: true,
            auto_gain_strength: 100.0,
            ..Default::default()
        });
        let mut pcm = [1000; 480];
        for _ in 0..300 {
            pcm.fill(1000);
            processor.process(&mut pcm).unwrap();
        }
        assert!((pcm[479] - 500).abs() <= 1);
    }

    #[test]
    fn reference_publication_churn_is_bounded_and_echo_off_collects_nothing() {
        let mut processor = Processor::default();
        for key in 0..1000 {
            processor.reference(&key.to_string(), &[1000; 960]);
        }
        assert_eq!(processor.reference.len(), 64);
        processor.configure(Settings {
            echo_cancellation: false,
            ..Default::default()
        });
        processor.reference("disabled", &[1000; 960]);
        assert!(processor.reference.is_empty());
        processor.reset();
        assert!(!processor.settings.echo_cancellation);
    }
    #[test]
    fn capture_reset_does_not_carry_boost_to_a_louder_microphone() {
        let mut processor = Processor::default();
        processor.configure(Settings {
            echo_cancellation: false,
            auto_gain_control: true,
            auto_gain_strength: 100.0,
            ..Default::default()
        });
        let mut pcm = [1000; 480];
        for _ in 0..300 {
            pcm.fill(1000);
            processor.process(&mut pcm).unwrap();
        }
        assert!(pcm[479] > 3900);
        processor.reset();
        pcm.fill(12000);
        processor.process(&mut pcm).unwrap();
        assert!(pcm.iter().all(|s| *s <= 12000));
    }
}
impl Default for Processor {
    fn default() -> Self {
        let settings = Settings::default();
        Self {
            settings,
            apm: Self::module(settings),
            gate: NoiseGate::default(),
            gain: AutomaticGain::default(),
            reference: HashMap::new(),
        }
    }
}
impl Processor {
    fn module(s: Settings) -> AudioProcessingModule {
        // Keep automatic gain before the user volume stage on both platforms.
        AudioProcessingModule::new(
            s.echo_cancellation,
            false,
            s.high_pass_filter,
            s.noise_suppression,
        )
    }
    pub fn configure(&mut self, settings: Settings) {
        let settings = settings.normalized();
        let old = self.settings;
        if (
            old.echo_cancellation,
            old.noise_suppression,
            old.auto_gain_control,
            old.high_pass_filter,
        ) != (
            settings.echo_cancellation,
            settings.noise_suppression,
            settings.auto_gain_control,
            settings.high_pass_filter,
        ) {
            self.apm = Self::module(settings);
        }
        self.settings = settings;
        if !settings.echo_cancellation {
            self.reference.clear();
        }
    }
    pub fn reset(&mut self) {
        self.apm = Self::module(self.settings);
        self.gate = NoiseGate::default();
        self.gain = AutomaticGain::default();
        self.reference.clear();
    }
    pub fn reference(&mut self, key: &str, stereo: &[i16]) {
        if !self.settings.echo_cancellation {
            return;
        }
        self.reference
            .retain(|_, (last, _)| last.elapsed() < Duration::from_millis(200));
        // Bound publication churn even if capture is currently stopped.
        if !self.reference.contains_key(key) && self.reference.len() >= 64 {
            if let Some(oldest) = self
                .reference
                .iter()
                .min_by_key(|(_, (last, _))| *last)
                .map(|(key, _)| key.clone())
            {
                self.reference.remove(&oldest);
            }
        }
        let (last, queue) = self
            .reference
            .entry(key.into())
            .or_insert_with(|| (Instant::now(), VecDeque::new()));
        *last = Instant::now();
        for frame in stereo.as_chunks::<960>().0 {
            let mut mono = [0; 480];
            for (output, pair) in mono.iter_mut().zip(frame.as_chunks::<2>().0) {
                *output = ((pair[0] as i32 + pair[1] as i32) / 2) as i16;
            }
            if queue.len() == 10 {
                queue.pop_front();
            }
            queue.push_back(mono);
        }
    }
    pub fn process(&mut self, samples: &mut [i16]) -> Result<(), String> {
        let s = self.settings;
        if s.echo_cancellation {
            self.reference
                .retain(|_, (last, _)| last.elapsed() < Duration::from_millis(200));
            let mut mix = [0i32; 480];
            for (_, queue) in self.reference.values_mut() {
                if let Some(frame) = queue.pop_front() {
                    for (output, sample) in mix.iter_mut().zip(frame) {
                        *output += sample as i32;
                    }
                }
            }
            let mut reference = mix.map(|s| s.clamp(-32768, 32767) as i16);
            self.apm
                .process_reverse_stream(&mut reference, 48000, 1)
                .map_err(|_| "Could not process the echo reference.")?;
            self.apm
                .set_stream_delay_ms(100)
                .map_err(|_| "Could not configure echo cancellation.")?;
        }
        if s.echo_cancellation || s.noise_suppression || s.high_pass_filter {
            self.apm
                .process_stream(samples, 48000, 1)
                .map_err(|_| "Could not process microphone audio.")?;
        }
        self.gate.process(samples, s);
        self.gain.process_gated(
            samples,
            s,
            !s.gate_enabled || s.gate_strength == 0.0 || self.gate.allows_boost(),
        );
        Ok(())
    }
}
