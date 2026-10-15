use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, PointerEventButton, WindowAdapter, WindowEvent,
    },
    ComponentHandle, Model, ModelRc, VecModel,
};
use std::rc::Rc;
slint::include_modules!();
#[path = "../src/chat.rs"]
pub mod chat;
#[path = "../src/process.rs"]
pub mod process;

struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
fn yellow_pixels(window: &MinimalSoftwareWindow, bounds: (usize, usize, usize, usize)) -> usize {
    window.window().request_redraw();
    let mut pixels = vec![slint::Rgb8Pixel::default(); 1100 * 740];
    window.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, 1100);
    });
    let (left, top, right, bottom) = bounds;
    (top..bottom)
        .flat_map(|y| &pixels[y * 1100 + left..y * 1100 + right])
        .filter(|pixel| pixel.r > 180 && pixel.g > 110 && pixel.b < 100)
        .count()
}

#[test]
fn software_renderer_shows_colored_picker_and_emoji_messages(
) -> Result<(), Box<dyn std::error::Error>> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone())))?;
    let app = AppWindow::new()?;
    let _runtime = chat::setup(&app);
    app.set_page(1);
    window.set_size(slint::LogicalSize::new(1100.0, 740.0));
    app.show()?;
    let point = slint::LogicalPosition::new(980.0, 690.0);
    for event in [
        WindowEvent::PointerPressed {
            position: point,
            button: PointerEventButton::Left,
        },
        WindowEvent::PointerReleased {
            position: point,
            button: PointerEventButton::Left,
        },
    ] {
        app.window().dispatch_event(event);
    }
    app.global::<EmojiPicker>().set_query("grinning".into());
    app.global::<EmojiPicker>().invoke_refresh();
    assert!(app.global::<EmojiPicker>().get_results().row_count() > 0);
    assert!(
        yellow_pixels(&window, (680, 365, 1065, 535)) > 40,
        "the software-rendered emoji picker must contain colored face pixels"
    );

    app.window().dispatch_event(WindowEvent::PointerPressed {
        position: slint::LogicalPosition::new(400.0, 600.0),
        button: PointerEventButton::Left,
    });
    app.window().dispatch_event(WindowEvent::PointerReleased {
        position: slint::LogicalPosition::new(400.0, 600.0),
        button: PointerEventButton::Left,
    });
    app.invoke_chat_send_message("😀 👍🏽".into());
    let message = app.get_chat_messages().iter().last().unwrap();
    assert!(message.emoji_only);
    app.set_chat_messages(ModelRc::new(VecModel::from(vec![message])));
    app.set_chat_scroll_revision(app.get_chat_scroll_revision() + 1);
    for _ in 0..12 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        slint::platform::update_timers_and_animations();
        window.window().request_redraw();
        let mut pixels = vec![slint::Rgb8Pixel::default(); 1100 * 740];
        window.draw_if_needed(|renderer| { renderer.render(&mut pixels, 1100); });
    }
    assert!(
        yellow_pixels(&window, (300, 200, 1060, 590)) > 100,
        "emoji-only chat messages must show colored images, not missing glyphs"
    );
    Ok(())
}
#[path = "../examples/support/profile.rs"]
mod profile;
