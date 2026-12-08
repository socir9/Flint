//! Supplied Flint phone UI backed by the production OrbitChat adapters.
extern crate self as screenshare;
use std::path::PathBuf;
slint::include_modules!();
#[path = "../../src/backend.rs"]
pub mod backend;
#[path = "../../src/call_video.rs"]
mod call_video;
#[path = "mobile_sounds.rs"]
pub mod call_sounds;
mod capture;
mod attachment_actions;
mod media_state;
#[path = "../../src/chat.rs"]
pub mod chat;
#[path = "../../src/diagnostics.rs"]
pub mod diagnostics;
pub mod import_lease;
#[path = "../../src/login.rs"]
pub mod login;
#[path = "../../src/media_join.rs"]
pub mod media_join;
pub mod media_stats;
pub mod mobile;
mod mobile_back;
pub mod native;
pub mod network;
#[path = "../../src/profile.rs"]
pub mod profile;
#[path = "../../src/profile_images.rs"]
pub mod profile_images;
#[path = "../../src/media_types.rs"]
pub mod media_types;
pub mod rtc;
#[path = "../../src/audio_processing.rs"]
pub mod audio_processing;
mod theme_maker;
#[path = "../../src/appearance.rs"]
mod appearance;
pub mod updates;
#[cfg(feature = "ui-preview")]
mod ui_preview;
pub mod video_policy;
pub(crate) fn config_dir() -> PathBuf {
    PathBuf::from(native::request("files", "").expect("Android private storage unavailable"))
}
#[no_mangle]
fn android_main(app: slint::android::AndroidApp) {
    slint::android::init(app).expect("Android UI backend unavailable");
    if mobile::run().is_err() {
        diagnostics::record("mobile_ui_failed", &[]);
    }
}

#[path = "../../src/thumbnail.rs"]
pub mod thumbnail;
