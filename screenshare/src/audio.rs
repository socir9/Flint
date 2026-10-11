//! A live microphone level check, started only by the Settings test button.
use crate::AppWindow;
use slint::{ComponentHandle, Model};
use std::{
    sync::{mpsc, Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Default)]
struct State {
    generation: u64,
    running: bool,
    cancel: Option<tokio_util::sync::CancellationToken>,
}
fn stop(state: &Arc<Mutex<State>>) {
    let mut state = state.lock().unwrap();
    state.running = false;
    state.generation += 1;
    if let Some(cancel) = state.cancel.take() {
        cancel.cancel();
    }
}
#[cfg(test)]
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
        if app.get_call_active(){app.set_microphone_check_status("End the call before testing a microphone.".into());return;}
        let mut shared_state=shared.lock().unwrap();shared_state.running=true;let generation=shared_state.generation;
        let cancel=tokio_util::sync::CancellationToken::new();shared_state.cancel=Some(cancel.clone());drop(shared_state);
        app.set_microphone_check_active(true);app.set_microphone_check_status("Listening through the call audio runtime…".into());
        let sender=sender.clone();
        std::thread::spawn(move||{
            let result=(||->Result<(),String>{
                let audio=livekit::PlatformAudio::new().map_err(|_|"Audio device initialization failed.")?;
                if !device.is_empty(){let selected=audio.recording_devices().find(|d|d.id.as_str()==device).ok_or("Selected microphone unavailable. Refresh devices.")?;audio.set_recording_device(&selected.id).map_err(|_|"Could not select microphone.")?;}
                let track=livekit::track::LocalAudioTrack::create_audio_track("microphone-test",audio.rtc_source());
                let mut stream=libwebrtc::audio_stream::native::NativeAudioStream::new(track.rtc_track(),48_000,1);
                audio.start_recording().map_err(|_|"Microphone permission or device initialization failed.")?;
                let runtime=tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_|"Could not start microphone test worker.")?;
                runtime.block_on(async {
                    use futures_util::StreamExt;
                    loop {
                        let frame=tokio::select!{_=cancel.cancelled()=>break,frame=stream.next()=>match frame {Some(frame)=>frame,None=>break}};
                        let energy=frame.data.iter().map(|sample|{let value=*sample as f64/32768.0;value*value}).sum::<f64>();
                        let level=(energy/frame.data.len().max(1) as f64).sqrt() as f32;
                        if matches!(sender.try_send(Event::Level(generation,level)),Err(mpsc::TrySendError::Disconnected(_))){break;}
                    }
                });
                stream.close();let _=audio.stop_recording();Ok(())
            })();
            let _=sender.try_send(Event::Failed(generation,result.err().unwrap_or_else(||"Microphone test finished.".into())));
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
                && (app.get_call_active() || app.get_page() != 2 || started.elapsed() > Duration::from_secs(16))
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
