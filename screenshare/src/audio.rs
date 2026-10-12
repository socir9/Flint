//! A live microphone level check, started only by the Settings test button.
use crate::AppWindow;
use slint::{ComponentHandle, Model};
use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::{
    sync::{mpsc, Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Default)]
struct State {
    generation: u64,
    running: bool,
    capture: Option<Child>,
    monitor: Option<Child>,
}
fn stop(state: &Arc<Mutex<State>>) {
    let mut state = state.lock().unwrap();
    state.running = false;
    state.generation += 1;
    if let Some(mut child) = state.capture.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
    if let Some(mut child) = state.monitor.take() {
        let _ = child.kill();
        let _ = child.wait();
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
fn pulse_source(sources: &serde_json::Value, id: &str, label: &str) -> Result<String, String> {
    if id.is_empty() {
        return Ok("default".into());
    }
    sources
        .as_array()
        .into_iter()
        .flatten()
        .filter(|source| {
            source["monitor_of_sink"].as_str() == Some("n/a")
                || source["monitor_of_sink"].is_null()
                || source["monitor_of_sink"].as_u64() == Some(u32::MAX as u64)
        })
        .find(|source| {
            source["name"].as_str() == Some(id) || source["description"].as_str() == Some(label)
        })
        .and_then(|source| source["name"].as_str())
        .map(str::to_owned)
        .ok_or_else(|| "Selected microphone unavailable. Refresh devices.".into())
}
fn capture_command(device: &str, label: &str) -> Result<Command, String> {
    let mut command = crate::process::command("ffmpeg");
    command.args(["-v", "error", "-nostdin", "-probesize", "32", "-analyzeduration", "0"]);
    #[cfg(target_os = "linux")]
    {
        let source = if device.is_empty() {
            "default".into()
        } else {
            let output = crate::process::command("pactl")
                .args(["-f", "json", "list", "sources"])
                .output()
                .map_err(|_| {
                    "Microphone check requires PulseAudio or PipeWire's PulseAudio service."
                        .to_string()
                })?;
            let sources = serde_json::from_slice(&output.stdout)
                .map_err(|_| "Could not read microphone devices.".to_string())?;
            pulse_source(&sources, device, label)?
        };
        command.args(["-f", "pulse", "-sample_rate", "48000", "-channels", "1", "-fragment_size", "960", "-i", &source]);
    }
    #[cfg(windows)]
    {
        let name = if device.is_empty() {
            screenshare::audio_devices::inputs()
                .first()
                .map(|d| d.name.clone())
                .ok_or("No microphone available.")?
        } else {
            label.to_string()
        };
        command.args(["-f", "dshow", "-audio_buffer_size", "10", "-i", &format!("audio={name}")]);
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = (device, label);
        return Err("Microphone testing is unavailable on this platform.".into());
    }
    command.args([
        "-ac", "1", "-ar", "48000", "-t", "15", "-flush_packets", "1", "-f", "f32le", "pipe:1",
    ]);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    Ok(command)
}
fn monitor_command() -> Command {
    let mut command = crate::process::command("ffplay");
    command.args([
        "-v",
        "error",
        "-nostats",
        "-nodisp",
        "-autoexit",
        "-probesize",
        "32",
        "-analyzeduration",
        "0",
        "-f",
        "f32le",
        "-sample_rate",
        "48000",
        "-ch_layout",
        "mono",
        "-i",
        "pipe:0",
    ]);
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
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
        if app.get_call_active(){app.set_microphone_check_status("End the call before testing a microphone.".into());return;}
        let label = app.get_microphones().row_data(app.get_microphone_index().max(0) as usize).unwrap_or_default().to_string();
        let mut shared_state = shared.lock().unwrap();
        shared_state.running = true;
        let generation = shared_state.generation;
        drop(shared_state);
        app.set_microphone_check_active(true);
        app.set_microphone_check_status("Listening — speak to see the meter and hear yourself. Use headphones.".into());
        let sender = sender.clone();
        let state = shared.clone();
        std::thread::spawn(move || {
            let result = (|| -> Result<(), String> {
                let mut capture = capture_command(&device, &label)?.spawn().map_err(|_| "Microphone check requires FFmpeg.".to_string())?;
                let mut output = capture.stdout.take().ok_or("Could not open microphone input.")?;
                let mut shared = state.lock().unwrap();
                if shared.generation != generation || !shared.running { let _ = capture.kill(); let _ = capture.wait(); return Ok(()); }
                shared.capture = Some(capture);
                let mut monitor = monitor_command().spawn().map_err(|_| "Microphone monitoring requires ffplay.".to_string())?;
                let mut playback = monitor.stdin.take().ok_or("Could not open microphone monitoring.")?;
                shared.monitor = Some(monitor);
                drop(shared);
                let mut samples = vec![0; 480 * 4];
                while output.read_exact(&mut samples).is_ok() {
                    if state.lock().unwrap().generation != generation { return Ok(()); }
                    let _ = sender.try_send(Event::Level(generation, rms(&samples)));
                    playback.write_all(&samples).map_err(|_| "Could not play microphone monitoring. Check your output device.".to_string())?;
                }
                let mut shared = state.lock().unwrap();
                if shared.generation != generation { return Ok(()); }
                let success = shared.capture.take().is_some_and(|mut child| child.wait().is_ok_and(|s| s.success()));
                if !success { return Err("Could not read this microphone. Check the selected device and its permissions.".into()); }
                Ok(())
            })();
            // The UI owns cleanup; a completion cannot tear down a newer test.
            let _ = sender.send(Event::Failed(generation, result.err().unwrap_or_else(|| "Microphone test finished.".into())));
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
        Duration::from_millis(20),
        move || {
            let Some(app) = weak.upgrade() else { return };
            if app.get_microphone_check_active() && !was_active {
                started = Instant::now();
                last_level = Instant::now();
            }
            if app.get_microphone_check_active()
                && (app.get_call_active()
                    || app.get_page() != 2
                    || started.elapsed() > Duration::from_secs(16))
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
                        app.set_microphone_check_level(meter(level, 100.0));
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
    fn selected_sdk_input_maps_to_pulse_source_without_monitor_loopback() {
        let sources = serde_json::json!([
            {"name":"speaker.monitor","description":"USB microphone","monitor_of_sink":0},
            {"name":"alsa_input.usb","description":"USB microphone","monitor_of_sink":4294967295u64}
        ]);
        assert_eq!(
            pulse_source(&sources, "sdk-guid", "USB microphone").unwrap(),
            "alsa_input.usb"
        );
        assert_eq!(
            pulse_source(&sources, "alsa_input.usb", "Other label").unwrap(),
            "alsa_input.usb"
        );
        assert_eq!(pulse_source(&sources, "", "").unwrap(), "default");
        assert!(pulse_source(&sources, "missing", "missing").is_err());
    }
    #[test]
    fn monitor_uses_pcm_pipe_and_never_opens_a_player_window() {
        let command = monitor_command();
        let args: Vec<_> = command
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(args.contains(&"-nodisp".into()));
        assert!(args.contains(&"f32le".into()));
        assert_eq!(args.last().unwrap(), "pipe:0");
        let state = Arc::new(Mutex::new(State {
            running: true,
            ..Default::default()
        }));
        stop(&state);
        assert!(!state.lock().unwrap().running);
        assert_eq!(state.lock().unwrap().generation, 1);
    }
    #[cfg(feature = "synthetic-media-tests")]
    #[test]
    fn synthetic_pcm_drives_meter_and_headless_monitor() {
        // Generated tone only; no capture device or host audio socket is used.
        assert_eq!(std::env::var("SDL_AUDIODRIVER").as_deref(), Ok("dummy"));
        let samples = crate::process::command("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:sample_rate=48000:duration=0.2",
                "-ac",
                "1",
                "-f",
                "f32le",
                "pipe:1",
            ])
            .output()
            .expect("synthetic FFmpeg tone");
        assert!(samples.status.success());
        assert!(meter(rms(&samples.stdout), 100.0) > 40.0);
        let mut command = monitor_command();
        command.stderr(Stdio::piped());
        let mut monitor = command.spawn().expect("headless ffplay monitor");
        monitor
            .stdin
            .take()
            .unwrap()
            .write_all(&samples.stdout)
            .unwrap();
        let output = monitor.wait_with_output().unwrap();
        assert!(output.status.success());
        assert!(
            output.stderr.is_empty(),
            "monitor errors: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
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
