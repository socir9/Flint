//! Production preference callbacks with private temporary files and headless UI.
use slint::platform::{
    software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
    Platform, WindowAdapter,
};
use std::{path::PathBuf, rc::Rc, sync::OnceLock};
slint::include_modules!();
static CONFIG: OnceLock<PathBuf> = OnceLock::new();
fn config_dir() -> PathBuf {
    CONFIG.get().unwrap().clone()
}
#[path = "../src/capture_settings.rs"]
pub mod capture_settings;
mod chat {
    pub use crate::capture_settings;
    pub use capture_settings::AudioSettings;
}
#[path = "../android/src/capture.rs"]
mod android_preferences;
#[path = "../src/capture.rs"]
mod desktop_preferences;
struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
#[test]
fn desktop_and_android_callbacks_save_and_restore_the_same_audio_controls() {
    let directory = tempfile::tempdir().unwrap();
    CONFIG.set(directory.path().into()).unwrap();
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window))).unwrap();
    for setup in [desktop_preferences::setup, android_preferences::setup] {
        let app = AppWindow::new().unwrap();
        setup(&app);
        assert!(!app.get_audio_noise_suppression());
        app.set_audio_echo_cancellation(false);
        app.set_audio_noise_suppression(true);
        app.set_audio_auto_gain(true);
        app.set_audio_auto_gain_strength(30.0);
        app.set_audio_high_pass(true);
        app.set_audio_gate_enabled(true);
        app.set_audio_gate_strength(40.0);
        app.set_audio_gate_threshold(25.0);
        app.set_audio_input_volume(35.0);
        let expected = chat::AudioSettings::from_app(&app);
        app.invoke_capture_settings_changed();
        drop(app);
        let restored = AppWindow::new().unwrap();
        setup(&restored);
        assert_eq!(chat::AudioSettings::from_app(&restored), expected);
        assert_eq!(expected.processing.gate_threshold_db, -65.0);
    }
}
