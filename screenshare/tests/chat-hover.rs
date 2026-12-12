//! A message row highlights even when the pointer is over its content.
use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Clipboard, Platform, WindowAdapter, WindowEvent,
    },
    ComponentHandle, Model, ModelRc, VecModel,
};
use std::{cell::{Cell, RefCell}, rc::Rc};
slint::include_modules!();
#[path = "../src/chat/history_window.rs"]
mod history_window;
#[path = "../src/message_selection.rs"]
mod message_selection;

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
fn desktop_selection_copies_message_text_in_conversation_order() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let clipboard = Rc::new(RefCell::new(String::new()));
    let clock = Rc::new(Cell::new(1000));
    slint::platform::set_platform(Box::new(Headless(window.clone(), clipboard.clone(), clock.clone()))).unwrap();
    let app = AppWindow::new().unwrap();
    message_selection::setup(&app);
    history_window::setup(&app);
    window.set_size(slint::LogicalSize::new(1100.0, 740.0));
    app.set_login_visible(false);
    app.set_page(1);
    app.set_chat_active_id("one".into());
    app.set_chat_messages(ModelRc::new(VecModel::from(vec![
        ChatMessage { id: 1, body: "First message".into(), ..Default::default() },
        ChatMessage { id: 2, body: "Skip this one".into(), ..Default::default() },
        ChatMessage { id: 3, body: "Last message".into(), ..Default::default() },
    ])));
    app.show().unwrap();

    let click = |x, y, button| {
        let position = slint::LogicalPosition::new(x, y);
        app.window().dispatch_event(WindowEvent::PointerMoved { position });
        app.window().dispatch_event(WindowEvent::PointerPressed { position, button });
        app.window().dispatch_event(WindowEvent::PointerReleased { position, button });
        clock.set(clock.get() + 180);
        slint::platform::update_timers_and_animations();
        row_background(&window);
    };
    for _ in 0..3 {
        row_background(&window);
        clock.set(clock.get() + 16);
        slint::platform::update_timers_and_animations();
    }
    assert_eq!(app.get_chat_history_rows().row_count(), 3);
    use slint::platform::PointerEventButton::Left;
    let copy_text = || {
        let control: slint::SharedString = slint::platform::Key::Control.into();
        for (text, pressed) in [(control.clone(), true), ("c".into(), true), ("c".into(), false), (control, false)] {
            app.window().dispatch_event(if pressed {
                WindowEvent::KeyPressed { text }
            } else {
                WindowEvent::KeyReleased { text }
            });
        }
    };
    let drag = |start, end| {
        app.window().dispatch_event(WindowEvent::PointerMoved { position: start });
        app.window().dispatch_event(WindowEvent::PointerPressed { position: start, button: Left });
        app.window().dispatch_event(WindowEvent::PointerMoved { position: end });
        slint::platform::update_timers_and_animations();
        row_background(&window);
        app.window().dispatch_event(WindowEvent::PointerReleased { position: end, button: Left });
        clock.set(clock.get() + 600);
    };

    let first_start = slint::LogicalPosition::new(330.0, 165.0);
    let first_middle = slint::LogicalPosition::new(370.0, 165.0);
    let last_start = slint::LogicalPosition::new(330.0, 341.0);
    let last_middle = slint::LogicalPosition::new(370.0, 341.0);
    drag(first_start, first_middle);
    copy_text();
    {
        let partial = clipboard.borrow();
        assert!(!partial.is_empty() && partial.len() < "First message".len());
        assert!("First message".contains(partial.as_str()));
    }

    drag(last_start, last_middle);
    copy_text();
    let last_prefix = clipboard.borrow().clone();
    assert!("Last message".starts_with(&last_prefix) && !last_prefix.is_empty());

    drag(first_middle, slint::LogicalPosition::new(490.0, 165.0));
    copy_text();
    let first_suffix = clipboard.borrow().clone();
    assert!("First message".ends_with(&first_suffix) && !first_suffix.is_empty());
    assert!(first_suffix.len() < "First message".len());

    let snapshot = || {
        window.request_redraw();
        let mut pixels = vec![slint::Rgb8Pixel::default(); 1100 * 740];
        assert!(window.draw_if_needed(|renderer| { renderer.render(&mut pixels, 1100); }));
        pixels
    };
    let idle = snapshot();
    let selection = app.global::<ChatSelection>();
    let expected = format!("{first_suffix}\nSkip this one\n{last_prefix}");
    for (start, end) in [(first_middle, last_middle), (last_middle, first_middle)] {
        drag(start, end);
        assert_eq!(selection.get_count(), 0, "A text drag never enters message checkbox mode");
        let span = |id| selection.invoke_span(id, selection.get_text_revision());
        assert!(span(1).active && span(2).active && span(3).active);
        assert_eq!((span(2).anchor, span(2).focus), (0, "Skip this one".len() as i32));
        copy_text();
        assert_eq!(&*clipboard.borrow(), &expected);
        let selected = snapshot();
        let changed_text_pixels = (245..263)
            .flat_map(|y| (330..435).map(move |x| y * 1100 + x))
            .filter(|&index| idle[index] != selected[index])
            .count();
        assert!(changed_text_pixels > 300, "the middle message must render a text highlight");
        assert_eq!(selected[254 * 1100 + 700], idle[254 * 1100 + 700],
            "the highlight must remain within the text");

    }

    click(370.0, 165.0, Left);
    assert!(!selection.invoke_span(2, selection.get_text_revision()).active);
    click(970.0, 64.0, Left);
    click(402.0, 341.0, Left);
    assert_eq!(selection.get_count(), 1);
    assert!(selection.invoke_contains(3, 1));
    click(402.0, 254.0, Left);
    click(402.0, 254.0, Left);
    click(402.0, 166.0, Left);
    assert_eq!(selection.get_count(), 2);

    copy_text();
    assert_eq!(&*clipboard.borrow(), "First message\nLast message");
    assert_eq!(selection.get_count(), 0);

    click(380.0, 690.0, Left);
    let control: slint::SharedString = slint::platform::Key::Control.into();
    for (text, pressed) in [(control.clone(), true), ("v".into(), true), ("v".into(), false), (control, false)] {
        app.window().dispatch_event(if pressed {
            WindowEvent::KeyPressed { text }
        } else {
            WindowEvent::KeyReleased { text }
        });
    }
    assert_eq!(app.get_chat_draft().as_str(), "First message\nLast message");
    let sent = Rc::new(RefCell::new(slint::SharedString::default()));
    let sent_message = sent.clone();
    app.on_chat_send_message(move |message| *sent_message.borrow_mut() = message);
    app.window().dispatch_event(WindowEvent::KeyPressed { text: slint::platform::Key::Return.into() });
    assert_eq!(sent.borrow().as_str(), "First message\nLast message");

    selection.invoke_toggle(1);
    app.set_chat_active_id("two".into());
    slint::platform::update_timers_and_animations();
    assert_eq!(selection.get_count(), 0);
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
    app.on_chat_paste_image(move |text| {
        calls.set(calls.get() + 1);
        text == "/tmp/screenshot.png"
    });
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
    *copied.borrow_mut() = "/tmp/screenshot.png".into();
    app.window().dispatch_event(WindowEvent::KeyPressed { text: slint::platform::Key::Control.into() });
    app.window().dispatch_event(WindowEvent::KeyPressed { text: "v".into() });
    app.window().dispatch_event(WindowEvent::KeyReleased { text: "v".into() });
    app.window().dispatch_event(WindowEvent::KeyReleased { text: slint::platform::Key::Control.into() });
    assert_eq!(paste_calls.get(), 2);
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

#[test]
fn photo_click_zooms_drag_keeps_zoom_and_backdrop_dismisses() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let clock = Rc::new(Cell::new(1000));
    slint::platform::set_platform(Box::new(Headless(
        window.clone(), Rc::new(RefCell::new(String::new())), clock.clone(),
    ))).unwrap();
    let app = AppWindow::new().unwrap();
    window.set_size(slint::LogicalSize::new(1100.0, 740.0));
    app.set_login_visible(false);
    app.set_media_kind("image".into());
    app.set_media_frame(slint::Image::from_rgb8(slint::SharedPixelBuffer::new(300, 300)));
    app.set_media_open(true);
    let closed = Rc::new(Cell::new(false));
    let flag = closed.clone();
    app.on_media_dismissed(move || flag.set(true));
    app.show().unwrap();
    row_background(&window);
    clock.set(1400);
    slint::platform::update_timers_and_animations();
    row_background(&window);
    let gesture = |x, end| {
        let button = slint::platform::PointerEventButton::Left;
        let pos = |x| slint::LogicalPosition::new(x, 370.0);
        app.window().dispatch_event(WindowEvent::PointerPressed { position: pos(x), button });
        app.window().dispatch_event(WindowEvent::PointerMoved { position: pos(end) });
        app.window().dispatch_event(WindowEvent::PointerReleased { position: pos(end), button });
    };
    gesture(550.0, 550.0);
    assert_eq!(app.get_media_zoom(), 2.0);
    gesture(550.0, 650.0);
    assert_eq!(app.get_media_zoom(), 2.0);
    gesture(550.0, 550.0);
    assert_eq!(app.get_media_zoom(), 1.0);
    assert!(!closed.get());
    gesture(45.0, 45.0);
    assert!(closed.get());
}
