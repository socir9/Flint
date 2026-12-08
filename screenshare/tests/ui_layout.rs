//! Focused layout checks against the actual compiled desktop UI, without services.
use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, PointerEventButton, WindowAdapter, WindowEvent,
    },
    ComponentHandle,
};
use std::{cell::Cell, rc::Rc};
slint::include_modules!();

struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

fn click(app: &AppWindow, x: f32, y: f32) {
    let position = slint::LogicalPosition::new(x, y);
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
}

fn draw(window: &MinimalSoftwareWindow) -> Vec<slint::Rgb8Pixel> {
    window.request_redraw();
    let mut pixels = vec![slint::Rgb8Pixel::default(); 720 * 560];
    assert!(window.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, 720);
    }));
    pixels
}

#[test]
fn authentication_forms_render_and_forward_actions_at_minimum_size() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
    let app = AppWindow::new().unwrap();
    app.set_login_visible(true);
    window.set_size(slint::LogicalSize::new(720.0, 560.0));
    app.show().unwrap();
    let submitted = Rc::new(Cell::new(0));
    let observed = submitted.clone();
    app.on_login_submitted(move || observed.set(observed.get() + 1));
    let observed = submitted.clone();
    app.on_register_submitted(move || observed.set(observed.get() + 1));
    for register in [false, true] {
        app.set_register_visible(register);
        let pixels = draw(&window);
        assert!(
            pixels
                .iter()
                .filter(|p| p.r > 60 || p.g > 60 || p.b > 60)
                .count()
                > 2000,
            "{} must render its form, not a blank window",
            if register { "Registration" } else { "Login" }
        );
        click(&app, 360.0, if register { 364.0 } else { 381.0 });
        assert_eq!(submitted.get(), if register { 2 } else { 1 });
    }
}

#[test]
fn quoted_message_is_above_body_and_long_author_stays_in_header() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
    let app = AppWindow::new().unwrap();
    app.set_page(1);
    app.set_chat_messages(slint::ModelRc::new(slint::VecModel::from(vec![
        ChatMessage {
            author: "WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW".into(),
            reply_label: "Quoted message".into(),
            body: "Message body".into(),
            time: "12:00".into(),
            ..Default::default()
        },
    ])));
    window.set_size(slint::LogicalSize::new(720.0, 560.0));
    app.show().unwrap();
    let pixels = draw(&window);
    // The quote's accent bar belongs in the 28px band below the 24px header,
    // not underneath the body bubble. Coordinates are at the app's minimum size.
    let marker = pixels[152 * 720 + 311];
    assert!(
        marker.b > 80 && marker.b > marker.r,
        "Quote must be visible above the body"
    );
    assert!(
        (125..140).all(|y| (620..680).all(|x| {
            let p = pixels[y * 720 + x];
            p.r < 60 && p.g < 60 && p.b < 60
        })),
        "Long author must not draw beyond the header"
    );
}

#[test]
fn public_profile_only_shows_a_separate_handle_when_it_differs() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
    let app = AppWindow::new().unwrap();
    app.set_login_visible(false);
    app.set_peer_profile_open(true);
    app.set_peer_profile_name("Flint User".into());
    app.set_peer_profile_bio("A short bio".into());
    window.set_size(slint::LogicalSize::new(720.0, 560.0));
    app.show().unwrap();
    let without_handle = draw(&window);
    app.set_peer_profile_username("flint user".into());
    assert!(draw(&window) == without_handle, "a duplicate name must render once");
    app.set_peer_profile_username("flint_user_27".into());
    assert!(draw(&window) != without_handle, "a distinct handle must remain visible");
}
