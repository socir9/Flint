//! Exercise the production Back handler against actual generated phone UI.
use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, WindowAdapter,
    },
    ComponentHandle,
};
use std::{cell::Cell, rc::Rc};
use flint_mobile_layout_check::ui::*;
#[path = "../../src/mobile_back.rs"]
mod mobile_back;
mod native {
    pub static BACKGROUND: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    pub fn request(action: &str, _: &str) -> Result<String, String> {
        assert_eq!(action, "background");
        BACKGROUND.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok("OK".into())
    }
}
struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
fn render(window: &MinimalSoftwareWindow) -> Vec<slint::Rgb8Pixel> {
    slint::platform::update_timers_and_animations();
    window.request_redraw();
    let size = window.window().size();
    let mut pixels = vec![slint::Rgb8Pixel::default(); (size.width * size.height) as usize];
    window.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, size.width as usize);
    });
    pixels
}
#[test]
fn back_closes_top_rendered_layer_once_and_preserves_call_and_draft() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
    let app = AppWindow::new().unwrap();
    app.window().set_size(slint::PhysicalSize::new(480, 800));
    app.set_login_visible(false);
    app.set_page(1);
    app.set_chat_draft("unsaved fixture".into());
    app.set_call_active(true);
    mobile_back::setup(&app);
    app.show().unwrap();
    let baseline = render(&window);
    app.on_chat_respond_friend(|_, _| panic!("Back must not mutate friend requests"));
    app.set_chat_reply_label("reply must survive".into());
    app.set_chat_requests_open(true);
    let dialog = render(&window);
    assert!(dialog != baseline, "requests must be visibly rendered");
    app.invoke_mobile_back();
    assert!(!app.get_chat_requests_open());
    assert_eq!(app.get_page(), 1);
    assert!(
        render(&window) != dialog,
        "requests layer must actually disappear"
    );
    assert!(app.get_call_active());
    assert_eq!(app.get_chat_reply_label(), "reply must survive");
    app.set_chat_reply_label("".into());
    assert_eq!(app.get_chat_draft(), "unsaved fixture");
    assert_eq!(
        native::BACKGROUND.load(std::sync::atomic::Ordering::SeqCst),
        0
    );

    // Click the real Add friend button in the rendered requests dialog.
    app.set_chat_requests_open(true);
    render(&window);
    use slint::platform::{PointerEventButton, WindowEvent};
    let position = slint::LogicalPosition::new(405.0, 190.0);
    for event in [
        WindowEvent::PointerMoved { position },
        WindowEvent::PointerPressed {
            position,
            button: PointerEventButton::Left,
        },
        WindowEvent::PointerReleased {
            position,
            button: PointerEventButton::Left,
        },
    ] {
        app.window().dispatch_event(event);
    }
    assert!(!app.get_chat_requests_open());
    assert!(app.get_chat_friend_open());
    app.invoke_mobile_back();
    assert!(!app.get_chat_friend_open());
    assert_eq!(app.get_page(), 1);
    app.set_chat_requests_open(true);
    app.set_chat_friend_open(true);
    app.invoke_mobile_back();
    assert!(!app.get_chat_friend_open());
    assert!(app.get_chat_requests_open());
    app.invoke_mobile_back();
    assert!(!app.get_chat_requests_open());
    app.set_mobile_drawer_open(true);
    app.invoke_mobile_back();
    assert!(!app.get_mobile_drawer_open());
    app.set_mobile_emoji_open(true);
    app.invoke_mobile_back();
    assert!(!app.get_mobile_emoji_open());
    app.set_peer_profile_open(true);
    app.set_chat_requests_open(true);
    app.invoke_mobile_back();
    assert!(!app.get_peer_profile_open());
    assert!(app.get_chat_requests_open());
    app.invoke_mobile_back();
    app.set_profile_account_dialog("email".into());
    app.invoke_mobile_back();
    assert!(app.get_profile_account_dialog().is_empty());
    app.set_profile_color_dialog(true);
    app.invoke_mobile_back();
    assert!(!app.get_profile_color_dialog());
    let dismissed = Rc::new(Cell::new(0));
    let seen = dismissed.clone();
    let weak = app.as_weak();
    app.on_media_dismissed(move || {
        seen.set(seen.get() + 1);
        weak.unwrap().set_media_open(false);
    });
    let weak = app.as_weak();
    app.on_media_fullscreen_toggled(move |_| weak.unwrap().set_media_fullscreen(false));
    app.set_media_kind("image".into());
    app.set_media_open(true);
    app.set_media_fullscreen(true);
    app.set_chat_requests_open(true);
    app.invoke_mobile_back();
    assert!(!app.get_media_fullscreen());
    assert!(app.get_media_open());
    assert!(app.get_chat_requests_open());
    assert_eq!(dismissed.get(), 0);
    app.invoke_mobile_back();
    assert!(!app.get_media_open());
    assert_eq!(dismissed.get(), 1);
    app.invoke_mobile_back();
    assert!(!app.get_chat_requests_open());
    app.set_call_open(true);
    app.invoke_mobile_back();
    assert!(!app.get_call_open());
    assert!(app.get_call_active());
    let weak = app.as_weak();
    app.on_register_back(move || weak.unwrap().set_register_visible(false));
    app.set_login_visible(true);
    app.set_register_visible(true);
    app.invoke_mobile_back();
    assert!(!app.get_register_visible());
    assert!(app.get_login_visible());
    app.invoke_mobile_back();
    assert_eq!(
        native::BACKGROUND.load(std::sync::atomic::Ordering::SeqCst),
        1
    );
    app.set_login_visible(false);
    app.set_page(1);
    app.invoke_mobile_back();
    assert_eq!(app.get_page(), 0);
    app.invoke_mobile_back();
    assert_eq!(
        native::BACKGROUND.load(std::sync::atomic::Ordering::SeqCst),
        2
    );
    assert_eq!(app.get_chat_draft(), "unsaved fixture");
    assert!(app.get_call_active());
    let mut samples = Vec::new();
    for _ in 0..200 {
        app.set_chat_requests_open(true);
        let start = std::time::Instant::now();
        app.invoke_mobile_back();
        samples.push(start.elapsed().as_nanos());
        assert!(!app.get_chat_requests_open());
    }
    samples.sort();
    println!("BACK_HARNESS_NS p50={} p95={}", samples[100], samples[189]);
}
