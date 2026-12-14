use crate::{AppWindow, ChatAudio};
use slint::ComponentHandle;

pub fn reset(app: &AppWindow) {
    app.set_media_open(false);
    app.set_media_fullscreen(false);
    app.set_media_loading(false);
    app.set_media_playing(false);
    app.set_media_error("".into());
    app.set_media_frame(slint::Image::default());
    app.set_media_position(0.0);
    app.set_media_duration(0.0);
    app.set_media_time("00:00 / 00:00".into());
    let audio = app.global::<ChatAudio>();
    audio.set_path("".into());
    audio.set_fullscreen(false);
    audio.set_loading(false);
    audio.set_playing(false);
    audio.set_error("".into());
}
