//! Headless layout regression: a loaded page must leave the same message in view.
use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType, Rgb565Pixel},
        Platform, PointerEventButton, WindowAdapter, WindowEvent,
    },
    ComponentHandle, ModelRc, VecModel,
};
use std::{cell::Cell, rc::Rc};
slint::include_modules!();
struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
fn draw(window: &MinimalSoftwareWindow) {
    slint::platform::update_timers_and_animations();
    window.request_redraw();
    let mut pixels = vec![Rgb565Pixel::default(); 1000 * 740];
    window.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, 1000);
    });
    slint::platform::update_timers_and_animations();
}
fn message(id: i32) -> ChatMessage {
    ChatMessage {
        id,
        body: format!("History message {id}").into(),
        author: "Fixture".into(),
        time: "12:00".into(),
        ..Default::default()
    }
}
#[test]
fn prepend_preserves_anchor_and_top_scroll_requests_next_page(
) -> Result<(), Box<dyn std::error::Error>> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone())))?;
    let app = AppWindow::new()?;
    app.set_login_visible(false);
    app.set_page(1);
    window.set_size(slint::LogicalSize::new(1000.0, 740.0));
    app.set_chat_messages(ModelRc::new(VecModel::from(
        (10..40).map(message).collect::<Vec<_>>(),
    )));
    app.show()?;
    draw(&window);
    assert!(
        (app.get_chat_scroll_position() + app.get_chat_scroll_range()).abs() < 2.0,
        "new conversation must open at the bottom"
    );
    app.set_chat_messages(ModelRc::new(VecModel::from(
        (10..41).map(message).collect::<Vec<_>>(),
    )));
    draw(&window);
    assert!(
        (app.get_chat_scroll_position() + app.get_chat_scroll_range()).abs() < 2.0,
        "incoming message must follow the bottom"
    );
    app.set_chat_scroll_position(-200.0);
    draw(&window);
    app.window()
        .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
            position: slint::LogicalPosition::new(800.0, 400.0),
            delta_x: 0.0,
            delta_y: -10.0,
        });
    assert_eq!(app.get_chat_scroll_position(), -300.0, "chat wheel speed");
    app.set_chat_scroll_position(-200.0);
    app.window()
        .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
            position: slint::LogicalPosition::new(800.0, 400.0),
            delta_x: 0.0,
            delta_y: -120.0,
        });
    assert_eq!(app.get_chat_scroll_position(), -320.0, "wheel notch must stay bounded");
    app.set_chat_scroll_position(-200.0);
    app.set_chat_messages(ModelRc::new(VecModel::from(
        (10..42).map(message).collect::<Vec<_>>(),
    )));
    draw(&window);
    assert!(
        (app.get_chat_scroll_position() + 200.0).abs() < 2.0,
        "incoming message must preserve the reader's position"
    );
    app.set_chat_scroll_revision(1);
    draw(&window);
    assert!(
        (app.get_chat_scroll_position() + app.get_chat_scroll_range()).abs() < 2.0,
        "own send must jump to the latest message"
    );
    let mut expanded = (10..42).map(message).collect::<Vec<_>>();
    expanded.last_mut().unwrap().body = "Late media/error layout growth\n".repeat(8).into();
    app.set_chat_messages(ModelRc::new(VecModel::from(expanded)));
    draw(&window);
    assert!(
        (app.get_chat_scroll_position() + app.get_chat_scroll_range()).abs() < 2.0,
        "late height changes must follow the bottom"
    );
    app.set_chat_messages(ModelRc::new(VecModel::from(
        (10..40).map(message).collect::<Vec<_>>(),
    )));
    draw(&window);
    app.set_chat_scroll_position(-200.0);
    draw(&window);
    let before = app.get_chat_scroll_range();
    app.set_chat_messages(ModelRc::new(VecModel::from(
        (5..40).map(message).collect::<Vec<_>>(),
    )));
    app.set_chat_prepend_revision(1);
    draw(&window);
    let added = app.get_chat_scroll_range() - before;
    assert!(
        added > 0.0,
        "range before={before}, after={}",
        app.get_chat_scroll_range()
    );
    assert!(
        (app.get_chat_scroll_position() - (-200.0 - added)).abs() < 2.0,
        "prepend shifted the visible message: position={}, added={added}",
        app.get_chat_scroll_position()
    );
    let calls = Rc::new(Cell::new(0));
    let observed = calls.clone();
    app.on_chat_load_older(move || observed.set(observed.get() + 1));
    app.set_chat_has_older(true);
    app.set_chat_scroll_position(0.0);
    draw(&window);
    assert!(
        calls.get() > 0,
        "scrolling to the top must request the next cursor page"
    );
    let latest = Rc::new(Cell::new(0));
    let observed = latest.clone();
    app.on_chat_load_latest(move || observed.set(observed.get() + 1));
    let position = slint::LogicalPosition::new(904.0, 580.0);
    app.window().dispatch_event(WindowEvent::PointerPressed {
        position,
        button: PointerEventButton::Left,
    });
    app.window().dispatch_event(WindowEvent::PointerReleased {
        position,
        button: PointerEventButton::Left,
    });
    draw(&window);
    assert_eq!(latest.get(), 1);
    assert!(
        (app.get_chat_scroll_position() + app.get_chat_scroll_range()).abs() < 2.0,
        "Jump to latest must scroll to the bottom immediately"
    );
    Ok(())
}
