use crate::{native, AppWindow};
use slint::ComponentHandle;
#[path = "sound_settings.rs"]
pub mod settings;

pub struct Runtime;
impl Drop for Runtime {
    fn drop(&mut self) {
        let _ = native::request("sound", "{\"id\":0}");
    }
}
pub fn setup(app: &AppWindow) -> Runtime {
    setup_with_preferences(app, settings::defaults())
}
pub fn setup_with_preferences(app: &AppWindow, preferences: settings::Preferences) -> Runtime {
    let weak = app.as_weak();
    app.on_call_sound(move |id| {
        if let Some(app) = weak.upgrade() {
            let path = match id {
                1 => settings::selected(&preferences, 1),
                3 => settings::selected(&preferences, 2),
                _ => None,
            };
            let payload =
                serde_json::json!({"id":id,"volume":app.get_app_volume(),"path":path}).to_string();
            if let Err(error) = native::request("sound", &payload) {
                app.set_calling_feedback(error.into());
            }
        }
    });
    let weak = app.as_weak();
    app.on_app_sound_volume_changed(move || {
        if let Some(app) = weak.upgrade() {
            let _ = native::request("soundVolume", &app.get_app_volume().to_string());
        }
    });
    Runtime
}
