//! A message row highlights even when the pointer is over its content.
use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Clipboard, Platform, WindowAdapter, WindowEvent,
    },
    ComponentHandle, ModelRc, VecModel,
};
use std::{cell::{Cell, RefCell}, rc::Rc};
slint::include_modules!();
#[path = "../src/chat/history_window.rs"]
mod history_window;

struct Headless(Rc<MinimalSoftwareWindow>, Rc<RefCell<String>>, Rc<Cell<u64>>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
    fn duration_since_start(&self) -> std::time::Duration {
        std::time::Duration::from_millis(self.2.get())
    }
    fn set_clipboard_text(&self, text: &str, clipboard: Clipboard) {
        if clipboard == Clipboard::DefaultClipboard {
            *self.1.borrow_mut() = text.into();
        }
    }
    fn clipboard_text(&self, clipboard: Clipboard) -> Option<String> {
        (clipboard == Clipboard::DefaultClipboard).then(|| self.1.borrow().clone())
    }
}

fn row_background(window: &MinimalSoftwareWindow) -> slint::Rgb8Pixel {
    window.request_redraw();
    let mut pixels = vec![slint::Rgb8Pixel::default(); 1100 * 740];
    window.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, 1100);
    });
    pixels[165 * 1100 + 700]
}

#[test]
fn message_and_file_content_activate_the_whole_row() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let copied = Rc::new(RefCell::new(String::new()));
    let clock = Rc::new(Cell::new(1_000));
    slint::platform::set_platform(Box::new(Headless(window.clone(), copied.clone(), clock.clone()))).unwrap();
    let tick = |millis| {
        clock.set(clock.get() + millis);
        slint::platform::update_timers_and_animations();
    };
    let app = AppWindow::new().unwrap();
    window.set_size(slint::LogicalSize::new(1100.0, 740.0));
    app.set_login_visible(false);
    app.set_page(1);
    app.set_chat_active_id("fixture".into());
    app.set_chat_active_name("Peer".into());
    let downloads = Rc::new(Cell::new(0));
    let download_count = downloads.clone();
    app.on_chat_download_attachment_at(move |_, _| download_count.set(download_count.get() + 1));
    app.show().unwrap();

    for message in [
        ChatMessage {
            author: "Peer".into(),
            body: "A plain message".into(),
            ..Default::default()
        },
        ChatMessage {
            author: "Peer".into(),
            attachment: "notes.txt".into(),
            attachment_kind: "file".into(),
            attachment_size: "2.4 KB".into(),
            ..Default::default()
        },
    ] {
        let has_body = !message.body.is_empty();
        app.set_chat_messages(ModelRc::new(VecModel::from(vec![message])));
        app.set_chat_scroll_position(0.0);
        app.window().dispatch_event(WindowEvent::PointerMoved {
            position: slint::LogicalPosition::new(600.0, 400.0),
        });
        row_background(&window);
        tick(160);
        let idle = row_background(&window);
        app.window().dispatch_event(WindowEvent::PointerMoved {
            position: slint::LogicalPosition::new(if has_body { 500.0 } else { 355.0 }, 165.0),
        });
        row_background(&window);
        tick(50);
        let intermediate = row_background(&window);
        tick(65);
        let hovered = row_background(&window);
        assert!(intermediate.r > idle.r && intermediate.r < hovered.r,
            "hover should show an intermediate color: {idle:?} -> {intermediate:?} -> {hovered:?}");
        assert!(
            hovered.r > idle.r || hovered.g > idle.g || hovered.b > idle.b,
            "hover over message content should highlight the full row: {idle:?} -> {hovered:?}"
        );
        if has_body {
            let start = slint::LogicalPosition::new(391.0, 165.0);
            app.window().dispatch_event(WindowEvent::PointerMoved { position: start });
            window.request_redraw();
            let mut before = vec![slint::Rgb8Pixel::default(); 1100 * 740];
            window.draw_if_needed(|renderer| { renderer.render(&mut before, 1100); });
            app.window().dispatch_event(WindowEvent::PointerPressed {
                position: start,
                button: slint::platform::PointerEventButton::Left,
            });
            let end = slint::LogicalPosition::new(460.0, 165.0);
            app.window().dispatch_event(WindowEvent::PointerMoved { position: end });
            app.window().dispatch_event(WindowEvent::PointerReleased {
                position: end,
                button: slint::platform::PointerEventButton::Left,
            });
            window.request_redraw();
            let mut after = vec![slint::Rgb8Pixel::default(); 1100 * 740];
            window.draw_if_needed(|renderer| { renderer.render(&mut after, 1100); });
            let changed = (157..178)
                .flat_map(|y| (380..470).map(move |x| y * 1100 + x))
                .filter(|&index| before[index] != after[index])
                .count();
            assert!(changed > 100, "dragging message text should visibly select it: {changed} pixels changed");
            app.window().dispatch_event(WindowEvent::KeyPressed { text: slint::platform::Key::Control.into() });
            app.window().dispatch_event(WindowEvent::KeyPressed { text: "c".into() });
            app.window().dispatch_event(WindowEvent::KeyReleased { text: "c".into() });
            app.window().dispatch_event(WindowEvent::KeyReleased { text: slint::platform::Key::Control.into() });
            assert!(!copied.borrow().is_empty(), "Ctrl+C should copy the selected text");
        } else {
            let position = slint::LogicalPosition::new(355.0, 170.0);
            app.window().dispatch_event(WindowEvent::PointerPressed {
                position,
                button: slint::platform::PointerEventButton::Left,
            });
            app.window().dispatch_event(WindowEvent::PointerReleased {
                position,
                button: slint::platform::PointerEventButton::Left,
            });
            assert_eq!(downloads.get(), 1, "file cards should still respond to clicks");
        }
    }

    // The video controls live inside an attachment card in the chat scroll view.
    // Exercise that actual hit target, not an isolated slider component.
    app.set_chat_messages(ModelRc::new(VecModel::from(vec![ChatMessage {
        author: "Peer".into(),
        attachment: "clip.mp4".into(),
        attachment_kind: "video".into(),
        attachment_path: "/tmp/flint-volume-fixture.mp4".into(),
        ..Default::default()
    }])));
    app.set_chat_scroll_position(0.0);
    let audio = app.global::<ChatAudio>();
    audio.set_path("/tmp/flint-volume-fixture.mp4".into());
    audio.set_volume(80.0);
    let volume_events = Rc::new(Cell::new(0));
    let count = volume_events.clone();
    audio.on_volume_edited(move || count.set(count.get() + 1));
    let start = slint::LogicalPosition::new(520.0, 370.0);
    let end = slint::LogicalPosition::new(548.0, 370.0);
    app.window().dispatch_event(WindowEvent::PointerPressed {
        position: start,
        button: slint::platform::PointerEventButton::Left,
    });
    let pressed_volume = audio.get_volume();
    app.window().dispatch_event(WindowEvent::PointerMoved { position: end });
    app.window().dispatch_event(WindowEvent::PointerReleased {
        position: end,
        button: slint::platform::PointerEventButton::Left,
    });
    assert!(volume_events.get() > 0, "video volume slider must publish edits from the chat card");
    assert!(audio.get_volume() > pressed_volume, "dragging the video slider right should raise volume: {pressed_volume} -> {}", audio.get_volume());

    *copied.borrow_mut() = "ordinary text".into();
    let paste_calls = Rc::new(Cell::new(0));
    let calls = paste_calls.clone();
    app.on_chat_paste_image(move || calls.set(calls.get() + 1));
    let position = slint::LogicalPosition::new(420.0, 682.0);
    app.window().dispatch_event(WindowEvent::PointerPressed {
        position,
        button: slint::platform::PointerEventButton::Left,
    });
    app.window().dispatch_event(WindowEvent::PointerReleased {
        position,
        button: slint::platform::PointerEventButton::Left,
    });
    app.window().dispatch_event(WindowEvent::KeyPressed { text: slint::platform::Key::Control.into() });
    app.window().dispatch_event(WindowEvent::KeyPressed { text: "v".into() });
    app.window().dispatch_event(WindowEvent::KeyReleased { text: "v".into() });
    app.window().dispatch_event(WindowEvent::KeyReleased { text: slint::platform::Key::Control.into() });
    assert_eq!(paste_calls.get(), 1);
    assert_eq!(app.get_chat_draft(), "ordinary text");
}

#[test]
fn replacing_a_virtual_row_cannot_retarget_a_held_download() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let clock = Rc::new(Cell::new(1_000));
    slint::platform::set_platform(Box::new(Headless(
        window.clone(), Rc::new(RefCell::new(String::new())), clock.clone(),
    ))).unwrap();
    let app = AppWindow::new().unwrap();
    history_window::setup(&app);
    window.set_size(slint::LogicalSize::new(1100.0, 740.0));
    app.set_login_visible(false);
    app.set_page(1);
    app.set_chat_active_id("fixture".into());
    let actions = Rc::new(RefCell::new(Vec::new()));
    let recorded = actions.clone();
    app.on_chat_download_attachment_at(move |id, _| recorded.borrow_mut().push(id));
    let model = |id| ModelRc::new(VecModel::from(vec![ChatMessage {
        id,
        author: "Peer".into(),
        attachment: "notes.txt".into(),
        attachment_kind: "file".into(),
        attachment_size: "2.4 KB".into(),
        ..Default::default()
    }]));
    let settle = || {
        for _ in 0..5 {
            clock.set(clock.get() + 40);
            slint::platform::update_timers_and_animations();
            row_background(&window);
        }
    };
    app.set_chat_messages(model(17));
    app.show().unwrap();
    settle();
    let position = slint::LogicalPosition::new(355.0, 170.0);
    let button = slint::platform::PointerEventButton::Left;
    let press = || app.window().dispatch_event(WindowEvent::PointerPressed { position, button });
    let release = || app.window().dispatch_event(WindowEvent::PointerReleased { position, button });
    press();
    app.set_chat_messages(model(23));
    release();
    assert!(actions.borrow().is_empty(), "a press on the old model must cancel");
    settle();
    press();
    release();
    assert_eq!(&*actions.borrow(), &[23]);
}
