//! A live microphone level check, started only by the Settings test button.
use crate::AppWindow;
use slint::{ComponentHandle, Model};
use std::{
    io::Read,
    process::{Child, Stdio},
    sync::{mpsc, Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Default)]
struct State {
    generation: u64,
    running: bool,
    child: Option<Child>,
}
fn stop(state: &Arc<Mutex<State>>) {
    let mut state = state.lock().unwrap();
    state.running = false;
    state.generation += 1;
    if let Some(mut child) = state.child.take() {
        std::thread::spawn(move || {
            let _ = child.kill();
            let _ = child.wait();
        });
    }
}
fn rms(bytes: &[u8]) -> f32 {
    let mut count = 0;
    let sum = bytes
        .chunks_exact(4)
        .map(|chunk| {
            let sample = f32::from_le_bytes(chunk.try_into().unwrap());
            count += 1;
            if sample.is_finite() {
                (sample * sample) as f64
            } else {
                0.0
            }
        })
        .sum::<f64>();
    if count == 0 {
        0.0
    } else {
        (sum / count as f64).sqrt() as f32
    }
}
fn meter(rms: f32, gain: f32) -> f32 {
    let amplitude = rms * gain.clamp(0.0, 100.0) / 100.0;
    if amplitude <= 0.000_001 {
        0.0
    } else {
        ((20.0 * amplitude.log10() + 60.0) / 60.0 * 100.0).clamp(0.0, 100.0)
    }
}
enum Event {
    Level(u64, f32),
    Failed(u64, String),
}
pub struct Runtime {
    _timer: slint::Timer,
    state: Arc<Mutex<State>>,
}
impl Drop for Runtime {
    fn drop(&mut self) {
        stop(&self.state);
    }
}

pub fn setup(app: &AppWindow) -> Runtime {
    let state = Arc::new(Mutex::new(State::default()));
    let (sender, receiver) = mpsc::sync_channel(4);
    let weak = app.as_weak();
    let shared = state.clone();
    app.on_microphone_check_toggled(move || {
        let Some(app) = weak.upgrade() else { return };
        stop(&shared);
        if app.get_microphone_check_active() {
            app.set_microphone_check_active(false); app.set_microphone_check_level(0.0); app.set_microphone_check_status("Microphone test stopped.".into()); return;
        }
        let device = app.get_microphone_ids().row_data(app.get_microphone_index().max(0) as usize).unwrap_or_default().to_string();
        let device = if device.is_empty() { "default".to_string() } else { device };
        let mut state = shared.lock().unwrap(); state.running = true; let generation = state.generation; drop(state);
        app.set_microphone_check_active(true); app.set_microphone_check_level(0.0); app.set_microphone_check_status("Listening… Speak to check your microphone.".into());
        let sender = sender.clone(); let state = shared.clone();
        std::thread::spawn(move || {
            let mut child = match crate::process::command("ffmpeg").args(["-v", "error", "-nostdin", "-f", "pulse", "-i", &device, "-ac", "1", "-ar", "48000", "-t", "15", "-f", "f32le", "pipe:1"])
                .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
                Ok(child) => child,
                Err(_) => { let _ = sender.send(Event::Failed(generation, "Microphone check requires FFmpeg with PulseAudio support.".into())); return; }
            };
            let mut output = child.stdout.take().unwrap();
            { let mut state = state.lock().unwrap(); if state.generation != generation || !state.running { let _ = child.kill(); let _ = child.wait(); return; } state.child = Some(child); }
            let mut samples = vec![0; 3840 * 4];
            while output.read_exact(&mut samples).is_ok() {
                if state.lock().unwrap().generation != generation { break; }
                if matches!(sender.try_send(Event::Level(generation, rms(&samples))), Err(mpsc::TrySendError::Disconnected(_))) { break; }
            }
            let mut state = state.lock().unwrap();
            if state.generation == generation {
                if let Some(mut child) = state.child.take() { let status = child.wait();
                    let message = if status.is_ok_and(|s| s.success()) { "Microphone test finished." } else { "Could not read this microphone. Check the selected device and its permissions." };
                    let _ = sender.try_send(Event::Failed(generation, message.into()));
                }
            }
        });
    });
    let weak = app.as_weak();
    let shared = state.clone();
    let timer = slint::Timer::default();
    let mut last_level = Instant::now();
    let mut started = Instant::now();
    let mut was_active = false;
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(50),
        move || {
            let Some(app) = weak.upgrade() else { return };
            if app.get_microphone_check_active() && !was_active {
                started = Instant::now();
                last_level = Instant::now();
            }
            if app.get_microphone_check_active()
                && (app.get_page() != 2 || started.elapsed() > Duration::from_secs(16))
            {
                stop(&shared);
                app.set_microphone_check_active(false);
                app.set_microphone_check_level(0.0);
                app.set_microphone_check_status("Microphone test stopped.".into());
            }
            for event in receiver.try_iter() {
                let generation = shared.lock().unwrap().generation;
                match event {
                    Event::Level(token, level)
                        if token == generation && app.get_microphone_check_active() =>
                    {
                        app.set_microphone_check_level(meter(level, app.get_audio_input_volume()));
                        last_level = Instant::now();
                    }
                    Event::Failed(token, error)
                        if token == generation && app.get_microphone_check_active() =>
                    {
                        stop(&shared);
                        app.set_microphone_check_active(false);
                        app.set_microphone_check_level(0.0);
                        app.set_microphone_check_status(error.into());
                    }
                    _ => {}
                }
            }
            if last_level.elapsed() > Duration::from_millis(250) {
                app.set_microphone_check_level(0.0);
            }
            was_active = app.get_microphone_check_active();
        },
    );
    Runtime {
        _timer: timer,
        state,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn microphone_meter_handles_silence_gain_and_bad_samples() {
        let samples: Vec<u8> = [0.25f32, -0.25, 0.25, -0.25]
            .into_iter()
            .flat_map(f32::to_le_bytes)
            .collect();
        assert!((rms(&samples) - 0.25).abs() < 0.001);
        assert_eq!(meter(0.25, 0.0), 0.0);
        assert!(meter(0.25, 100.0) > meter(0.25, 25.0));
        assert_eq!(rms(&f32::NAN.to_le_bytes()), 0.0);
        assert_eq!(meter(0.0, 100.0), 0.0);
    }
}
