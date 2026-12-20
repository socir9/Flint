//! Compiles the real mobile adapter against real Android Slint; JNI is a local
//! synthetic boundary. This does not establish Android codec/device acceptance.
extern crate self as screenshare;
use flint_mobile_layout_check::ui::*;
#[path = "../../../src/media_types.rs"]
pub mod media_types;
#[path = "../../../src/thumbnail.rs"]
pub mod thumbnail;
#[path = "../../../src/thumbnail_ui.rs"]
pub(crate) mod thumbnail_ui;
mod chat {
    pub(crate) use super::thumbnail_ui;
}
#[path = "../../src/media_state.rs"]
mod media_state;
#[path = "../../src/mobile_media.rs"]
mod mobile_media;
mod network {
    pub mod api {
        pub fn is_ram_playback(_: &str) -> bool {
            false
        }

        pub fn clear_playback_cache(_: &str) {}
    }
}
mod native {
    pub fn request(action: &str, _: &str) -> Result<String, String> {
        Ok(match action {
            "imageInfo" => r#"{"width":2048,"height":1024}"#,
            "mediaState" => r#"{"playing":false}"#,
            _ => "{}",
        }
        .into())
    }
    pub fn frame(_: &str, _: i64, width: u32, height: u32) -> Result<slint::Image, String> {
        Ok(slint::Image::from_rgba8(slint::SharedPixelBuffer::new(
            width, height,
        )))
    }
    pub fn thumbnail_pixels(
        path: &str,
        width: u32,
        height: u32,
        _: bool,
    ) -> Result<Vec<u8>, String> {
        if path.contains("rust-fallback") {
            return Err("native format unavailable".into());
        }
        assert!(width <= 640 && height <= 640);
        Ok(vec![30; width as usize * height as usize * 4])
    }
}
use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType, Rgb565Pixel},
        Platform, WindowAdapter,
    },
    ComponentHandle, Model, ModelRc, VecModel,
};
use std::{rc::Rc, time::Duration};
struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
#[test]
fn mobile_adapter_scales_thumbnails_keeps_original_and_releases_on_logout() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
    let app = AppWindow::new().unwrap();
    window.set_size(slint::LogicalSize::new(1000.0, 740.0));
    app.set_login_visible(false);
    app.set_page(1);
    app.set_chat_active_id("fixture".into());
    let _runtime = mobile_media::setup(&app);
    app.set_chat_messages(ModelRc::new(VecModel::from(vec![ChatMessage {
        id: 1,
        attachment: "owned.png".into(),
        attachment_path: "/owned.png".into(),
        attachment_kind: "image".into(),
        ..Default::default()
    }])));
    app.set_chat_media_revision(1);
    app.show().unwrap();
    for _ in 0..8 {
        std::thread::sleep(Duration::from_millis(85));
        slint::platform::update_timers_and_animations();
        window.request_redraw();
        let mut pixels = vec![Rgb565Pixel::default(); 1000 * 740];
        window.draw_if_needed(|renderer| {
            renderer.render(&mut pixels, 1000);
        });
    }
    let preview = app
        .get_chat_messages()
        .row_data(0)
        .unwrap()
        .attachment_preview;
    assert_eq!((preview.size().width, preview.size().height), (640, 320));
    drop(preview);
    app.invoke_chat_open_media("/owned.png".into());
    assert_eq!(app.get_media_frame().size().width, 2048);
    assert_eq!(app.get_media_frame().size().height, 1024);
    let dir = tempfile::tempdir().unwrap();
    let fallback = dir.path().join("rust-fallback.png");
    image::RgbaImage::from_pixel(8, 4, image::Rgba([20u8, 30, 40, 255]))
        .save(&fallback)
        .unwrap();
    let model = app.get_chat_messages();
    let mut message = model.row_data(0).unwrap();
    message.attachment_path = fallback.to_string_lossy().into_owned().into();
    model
        .as_any()
        .downcast_ref::<VecModel<ChatMessage>>()
        .unwrap()
        .set_row_data(0, message);
    app.set_chat_media_revision(2);
    for _ in 0..5 {
        std::thread::sleep(Duration::from_millis(85));
        slint::platform::update_timers_and_animations();
    }
    let frame = app
        .get_chat_messages()
        .row_data(0)
        .unwrap()
        .attachment_preview;
    assert_eq!(
        (frame.size().width, frame.size().height),
        (8, 4),
        "bounded Rust fallback must remain available"
    );
    drop(frame);
    app.set_page(0);
    app.set_chat_media_epoch(1);
    std::thread::sleep(Duration::from_millis(180));
    slint::platform::update_timers_and_animations();
    assert_eq!(
        app.get_chat_messages()
            .row_data(0)
            .unwrap()
            .attachment_preview
            .size()
            .width,
        0
    );
    assert_eq!(app.get_media_frame().size().width, 0);
}
