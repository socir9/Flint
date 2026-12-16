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
    route: Route,
    started: Option<Instant>,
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
fn capture_command(device: &str, label: &str) -> Result<Command, String> {
    let mut command = crate::process::command("ffmpeg");
    #[cfg(all(test, feature = "synthetic-media-tests"))]
    if device == "owned-test-tone" {
        command.args(["-v", "error", "-nostdin", "-re", "-f", "lavfi", "-i",
            "sine=frequency=440:sample_rate=48000:duration=5", "-ac", "1", "-f", "f32le", "pipe:1"])
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        return Ok(command);
    }
    command.args(["-v", "error", "-nostdin", "-probesize", "32", "-analyzeduration", "0"]);
    #[cfg(target_os = "linux")]
    {
        let _ = label;
        let source = screenshare::audio_devices::pulse_input(device)?.id;
        command.args(["-f", "pulse", "-sample_rate", "48000", "-channels", "1", "-fragment_size", "960", "-i", &source]);
    }
    #[cfg(windows)]
    {
        let name = if device.is_empty() {
            let inputs = screenshare::audio_devices::inputs();
            let id = screenshare::audio_devices::requested_input("", &inputs)?;
            inputs.into_iter().find(|d| d.id == id).map(|d| d.name)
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
    #[cfg(target_os = "linux")]
    {
        let output = screenshare::audio_playback::output();
        if !output.is_empty() {
            command.env("SDL_AUDIODRIVER", "pulseaudio").env("PULSE_SINK", output);
        }
    }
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

#[derive(Default, Copy, Clone, PartialEq, Eq)]
struct Route {
    in_call: bool,
    live_input: bool,
    sharing_audio: bool,
}
impl Route {
    fn current(app: &AppWindow) -> Self {
        Self {
            in_call: app.get_call_active(),
            live_input: app.get_call_connected() && !app.get_call_muted(),
            sharing_audio: app.get_call_sharing() && app.get_capture_audio(),
        }
    }
}

fn read_monitor(input: &screenshare::microphone::Monitor, samples: &mut [u8]) -> Result<(), String> {
    let frame = input.recv_timeout(Duration::from_secs(2))
        .map_err(|_| "No audio from the call microphone. Check the input device.")?;
    for (out, sample) in samples.chunks_exact_mut(4).zip(frame) {
        out.copy_from_slice(&(sample as f32 / 32768.0).to_le_bytes());
    }
    Ok(())
}

pub fn setup(app: &AppWindow, monitor_input: impl Fn() -> Option<screenshare::microphone::Monitor> + 'static) -> Runtime {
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
        let route = Route::current(&app);
        // Muted calls have no capture worker running. An explicit local test
        // then uses the standalone input and never changes the published track.
        let input = monitor_input();
        let label = app.get_microphones().row_data(app.get_microphone_index().max(0) as usize).unwrap_or_default().to_string();
        let mut shared_state = shared.lock().unwrap();
        shared_state.running = true;
        shared_state.route = route;
        shared_state.started = Some(Instant::now());
        let generation = shared_state.generation;
        drop(shared_state);
        app.set_microphone_check_active(true);
        app.set_microphone_check_level(0.0);
        app.set_microphone_check_status(if route.sharing_audio {
            "Meter only while sharing audio. Your test won't play into the stream."
        } else if route.in_call && app.get_call_muted() {
            "Local test only. You stay muted in the call. Use headphones."
        } else {
            "Listening — speak to see the meter and hear yourself. Use headphones."
        }.into());
        let sender = sender.clone();
        let state = shared.clone();
        std::thread::spawn(move || {
            let result = (|| -> Result<(), String> {
                let mut output = if input.is_some() {
                    None
                } else {
                    let mut capture = capture_command(&device, &label)?.spawn()
                        .map_err(|_| "Microphone check requires FFmpeg.".to_string())?;
                    let output = capture.stdout.take().ok_or("Could not open microphone input.")?;
                    let mut shared = state.lock().unwrap();
                    if shared.generation != generation {
                        let _ = capture.kill();
                        let _ = capture.wait();
                        return Ok(());
                    }
                    shared.capture = Some(capture);
                    Some(output)
                };
                let mut playback = if route.sharing_audio {
                    None
                } else {
                    let mut shared = state.lock().unwrap();
                    if shared.generation != generation { return Ok(()); }
                    let mut monitor = monitor_command().spawn()
                        .map_err(|_| "Microphone monitoring requires ffplay.".to_string())?;
                    let playback = monitor.stdin.take().ok_or("Could not open microphone monitoring.")?;
                    shared.monitor = Some(monitor);
                    Some(playback)
                };
                let mut samples = [0; 480 * 4];
                let deadline = Instant::now() + Duration::from_secs(15);
                loop {
                    if let Some(input) = &input {
                        if Instant::now() >= deadline { return Ok(()); }
                        read_monitor(input, &mut samples)?;
                    } else if output.as_mut().unwrap().read_exact(&mut samples).is_err() {
                        break;
                    }
                    if state.lock().unwrap().generation != generation { return Ok(()); }
                    let _ = sender.try_send(Event::Level(generation, rms(&samples)));
                    if let Some(playback) = &mut playback {
                        playback.write_all(&samples).map_err(|_| "Could not play microphone monitoring. Check your output device.".to_string())?;
                    }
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
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(20),
        move || {
            let Some(app) = weak.upgrade() else { return };
            if app.get_microphone_check_active() && {
                let state = shared.lock().unwrap();
                state.route != Route::current(&app) || app.get_page() != 2
                    || state.started.is_some_and(|start| start.elapsed() > Duration::from_secs(16))
            } {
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
    fn in_call_meter_uses_live_input_without_opening_a_device() {
        use slint::platform::{
            software_renderer::{MinimalSoftwareWindow, RepaintBufferType}, Platform, WindowAdapter,
        };
        use std::{cell::RefCell, rc::Rc};
        struct Headless;
        impl Platform for Headless {
            fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
                Ok(MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer))
            }
        }
        slint::platform::set_platform(Box::new(Headless)).unwrap();
        let app = AppWindow::new().unwrap();
        app.set_page(2);
        app.set_call_active(true);
        app.set_call_connected(true);
        app.set_call_muted(false);
        app.set_call_sharing(true);
        app.set_capture_audio(true);
        let (sender, receiver) = mpsc::sync_channel(4);
        let receiver = RefCell::new(Some(receiver));
        let runtime = setup(&app, move || receiver.borrow_mut().take());
        app.invoke_microphone_check_toggled();
        sender.send([8192; 480]).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while app.get_microphone_check_level() == 0.0 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(25));
            slint::platform::update_timers_and_animations();
        }
        assert!(app.get_microphone_check_level() > 70.0);
        assert!(runtime.state.lock().unwrap().capture.is_none());
        assert!(runtime.state.lock().unwrap().monitor.is_none());
        app.set_page(0);
        std::thread::sleep(Duration::from_millis(30));
        slint::platform::update_timers_and_animations();
        assert!(!app.get_microphone_check_active());
        assert_eq!(app.get_microphone_check_level(), 0.0);
        assert!(app.get_call_connected() && app.get_call_active() && !app.get_call_muted());

        #[cfg(feature = "synthetic-media-tests")]
        {
            assert_eq!(std::env::var("SDL_AUDIODRIVER").as_deref(), Ok("dummy"));
            app.set_page(2);
            app.set_call_muted(true);
            app.set_call_sharing(false);
            app.set_microphone_ids(slint::ModelRc::new(slint::VecModel::from(vec!["owned-test-tone".into()])));
            app.set_microphone_index(0);
            app.invoke_microphone_check_toggled();
            let deadline = Instant::now() + Duration::from_secs(3);
            while app.get_microphone_check_level() == 0.0 && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(25));
                slint::platform::update_timers_and_animations();
            }
            assert!(app.get_microphone_check_level() > 40.0);
            assert!(runtime.state.lock().unwrap().monitor.is_some());
            app.invoke_microphone_check_toggled();
            assert!(runtime.state.lock().unwrap().monitor.is_none());
            assert!(runtime.state.lock().unwrap().capture.is_none());
            assert!(app.get_call_active() && app.get_call_connected() && app.get_call_muted());
        }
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
