use crate::{native, AppWindow};
use slint::ComponentHandle;
pub struct Runtime {
    _timer: slint::Timer,
}
impl Drop for Runtime {
    fn drop(&mut self) {
        let _ = native::request("microphone", "stop");
    }
}
pub fn setup(app: &AppWindow) -> Runtime {
    let weak = app.as_weak();
    app.on_microphone_check_toggled(move || {
        if let Some(app) = weak.upgrade() {
            let active = !app.get_microphone_check_active();
            match native::request("microphone", if active { "start" } else { "stop" }) {
                Ok(_) => {
                    app.set_microphone_check_active(active);
                    app.set_microphone_check_status(
                        if active {
                            "Speak to check your microphone."
                        } else {
                            "Microphone test stopped."
                        }
                        .into(),
                    );
                }
                Err(error) => {
                    app.set_microphone_check_active(false);
                    app.set_microphone_check_status(error.into());
                }
            }
        }
    });
    let timer = slint::Timer::default();
    let weak = app.as_weak();
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(100),
        move || {
            let Some(app) = weak.upgrade() else { return };
            if !app.get_microphone_check_active() {
                return;
            }
            if app.get_page() != 2 {
                let _ = native::request("microphone", "stop");
                app.set_microphone_check_active(false);
                return;
            }
            match native::request("microphoneLevel", "") {
                Ok(level) => {
                    let level: f32 = level.parse().unwrap_or(0.0);
                    app.set_microphone_check_level(
                        (level * app.get_audio_input_volume() / 100.0).clamp(0.0, 100.0),
                    );
                }
                Err(error) => {
                    app.set_microphone_check_active(false);
                    app.set_microphone_check_status(error.into());
                }
            }
        },
    );
    Runtime { _timer: timer }
}
