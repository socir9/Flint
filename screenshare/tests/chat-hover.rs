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
    // The old checkbox toolbar position must not intercept normal text selection.
    click(970.0, 64.0, Left);
    drag(first_middle, last_middle);
    copy_text();
    assert_eq!(&*clipboard.borrow(), &expected);

    click(380.0, 690.0, Left);
    let control: slint::SharedString = slint::platform::Key::Control.into();
    for (text, pressed) in [(control.clone(), true), ("v".into(), true), ("v".into(), false), (control, false)] {
        app.window().dispatch_event(if pressed {
            WindowEvent::KeyPressed { text }
        } else {
            WindowEvent::KeyReleased { text }
        });
    }
    assert_eq!(app.get_chat_draft().as_str(), expected.as_str());
    let sent = Rc::new(RefCell::new(slint::SharedString::default()));
    let sent_message = sent.clone();
    app.on_chat_send_message(move |message| *sent_message.borrow_mut() = message);
    app.window().dispatch_event(WindowEvent::KeyPressed { text: slint::platform::Key::Return.into() });
    assert_eq!(sent.borrow().as_str(), expected.as_str());

    selection.invoke_range(1, 0, 3, 5);
    app.set_chat_active_id("two".into());
    slint::platform::update_timers_and_animations();
    assert!(selection.invoke_range_text().is_empty());
}

#[test]
fn links_open_only_the_clicked_address_and_allow_dragging() {
    use slint::platform::PointerEventButton::{Left, Right};
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let clock = Rc::new(Cell::new(1000));
    slint::platform::set_platform(Box::new(Headless(
        window.clone(), Rc::new(RefCell::new(String::new())), clock.clone(),
    ))).unwrap();
    let app = AppWindow::new().unwrap();
    message_selection::setup(&app);
    history_window::setup(&app);
    let opened = Rc::new(RefCell::new(Vec::new()));
    let sink = opened.clone();
    app.global::<ChatSelection>().on_open_link(move |s| sink.borrow_mut().push(s.to_string()));
    window.set_size(slint::LogicalSize::new(1100.0, 740.0));
    app.set_login_visible(false);
    app.set_page(1);
    app.set_chat_active_id("one".into());
    app.set_chat_messages(ModelRc::new(VecModel::from(vec![ChatMessage {
        id: 1, body: "Hej (https://example.org/a). http://example.net".into(), ..Default::default()
    }])));
    app.show().unwrap();
    let pump = || {
        clock.set(clock.get() + 16);
        slint::platform::update_timers_and_animations();
        row_background(&window);
    };
    for _ in 0..5 { pump(); }
    let gesture = |from, to, button| {
        let position = slint::LogicalPosition::new(from, 165.);
        app.window().dispatch_event(WindowEvent::PointerMoved { position });
        app.window().dispatch_event(WindowEvent::PointerPressed { position, button });
        let position = slint::LogicalPosition::new(to, 165.);
        app.window().dispatch_event(WindowEvent::PointerMoved { position });
        pump();
        app.window().dispatch_event(WindowEvent::PointerReleased { position, button });
        pump();
    };
    gesture(339., 339., Left);
    gesture(410., 410., Left);
    gesture(595., 595., Left);
    assert_eq!(&*opened.borrow(), &["https://example.org/a", "http://example.net"]);
    gesture(410., 470., Left);
    assert!(!app.global::<ChatSelection>().invoke_range_text().is_empty());
    gesture(410., 410., Right);
    assert_eq!(opened.borrow().len(), 2);
}

#[test]
fn receipt_sits_at_the_far_right_edge_without_read_text() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let clock = Rc::new(Cell::new(1000));
    slint::platform::set_platform(Box::new(Headless(
        window.clone(), Rc::new(RefCell::new(String::new())), clock.clone(),
    ))).unwrap();
    let app = AppWindow::new().unwrap();
    window.set_size(slint::LogicalSize::new(1100.0, 740.0));
    app.set_login_visible(false);
    app.set_page(1);
    app.set_chat_active_id("fixture".into());
    let mut avatar = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(15, 15);
    avatar.make_mut_slice().fill(slint::Rgb8Pixel::new(255, 0, 255));
    app.set_chat_active_avatar(slint::Image::from_rgb8(avatar));
    app.show().unwrap();
    for alignment in [0, 1, 2] {
        app.global::<CustomTheme>().set_message_alignment(alignment);
        app.set_chat_messages(ModelRc::new(VecModel::from(vec![ChatMessage {
            id: 1, outgoing: true, body: "Hi".into(), receipt: "Read".into(),
            ..Default::default()
        }])));
        app.window().dispatch_event(WindowEvent::PointerMoved {
            position: slint::LogicalPosition::new(10.0, 10.0),
        });
        for _ in 0..3 {
            row_background(&window);
            clock.set(clock.get() + 200);
            slint::platform::update_timers_and_animations();
        }
        window.request_redraw();
        let mut pixels = vec![slint::Rgb8Pixel::default(); 1100 * 740];
        window.draw_if_needed(|renderer| { renderer.render(&mut pixels, 1100); });
        let dot = pixels.iter().enumerate().filter_map(|(i, p)| {
            (i / 1100 >= 125 && p.r > 180 && p.g < 42 && p.b > 180)
                .then_some((i % 1100, i / 1100))
        }).collect::<Vec<_>>();
        assert!(!dot.is_empty(), "missing read avatar in alignment {alignment}");
        let min_x = dot.iter().map(|&(x, _)| x).min().unwrap();
        let max_x = dot.iter().map(|&(x, _)| x).max().unwrap();
        let min_y = dot.iter().map(|&(_, y)| y).min().unwrap();
        let max_y = dot.iter().map(|&(_, y)| y).max().unwrap();
        assert!(
            (1062..=1080).contains(&min_x) && (1062..=1080).contains(&max_x),
            "receipt must sit on the far right edge in alignment {alignment}: x=[{min_x}, {max_x}]"
        );
        assert!(
            (175..=198).contains(&min_y) && (175..=198).contains(&max_y),
            "receipt must align to bubble bottom in alignment {alignment}: y=[{min_y}, {max_y}]"
        );
        // No inline read text next to the bubble in left alignment.
        if alignment == 0 {
            let inline_text_pixels = (165..185)
                .flat_map(|row| (430..620).map(move |col| row * 1100 + col))
                .filter(|&i| pixels[i].r > 40 || pixels[i].g > 40 || pixels[i].b > 45)
                .count();
            assert_eq!(inline_text_pixels, 0, "no inline read-receipt text may appear");
        }
        // Hovering the receipt highlights the row without showing a read-time tooltip.
        let cx = (min_x + max_x) / 2;
        let cy = (min_y + max_y) / 2;
        app.window().dispatch_event(WindowEvent::PointerMoved {
            position: slint::LogicalPosition::new(cx as f32, cy as f32),
        });
        for _ in 0..3 {
            clock.set(clock.get() + 120);
            slint::platform::update_timers_and_animations();
            window.request_redraw();
            window.draw_if_needed(|renderer| { renderer.render(&mut pixels, 1100); });
        }
        let hover_bg = pixels[cy * 1100 + 800];
        let clear_left = if alignment == 0 { 430 } else { 994 };
        let tooltip_pixels = (cy - 10..cy + 10)
            .flat_map(|row| (clear_left..cx - 16).map(move |col| row * 1100 + col))
            .filter(|&i| pixels[i] != hover_bg)
            .count();
        assert_eq!(tooltip_pixels, 0, "hovering receipt must not render text or tooltip");
    }
    // Delivered and Sent receipts in Left alignment must also show only the far-right circle without text.
    app.global::<CustomTheme>().set_message_alignment(0);
    app.window().dispatch_event(WindowEvent::PointerMoved {
        position: slint::LogicalPosition::new(10.0, 10.0),
    });
    for receipt_state in ["Delivered", "Sent"] {
        app.set_chat_messages(ModelRc::new(VecModel::from(vec![ChatMessage {
            id: 1, outgoing: true, body: "Hi".into(), receipt: receipt_state.into(),
            ..Default::default()
        }])));
        for _ in 0..3 {
            row_background(&window);
            clock.set(clock.get() + 200);
            slint::platform::update_timers_and_animations();
        }
        window.request_redraw();
        let mut pixels = vec![slint::Rgb8Pixel::default(); 1100 * 740];
        window.draw_if_needed(|renderer| { renderer.render(&mut pixels, 1100); });
        let inline_text_pixels = (165..198)
            .flat_map(|row| (430..1055).map(move |col| row * 1100 + col))
            .filter(|&i| pixels[i].r > 40 || pixels[i].g > 40 || pixels[i].b > 45)
            .count();
        assert_eq!(inline_text_pixels, 0, "{receipt_state} must not render visible text");
        let far_right_circle = (175..=198)
            .flat_map(|row| (1062..=1080).map(move |col| row * 1100 + col))
            .filter(|&i| pixels[i].r > 40 || pixels[i].g > 40 || pixels[i].b > 45)
            .count();
        assert!(far_right_circle > 15, "{receipt_state} circle missing at far right");
    }
}

#[test]
fn receipt_alignment_long_messages_and_hover_keep_clear_margins() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let clock = Rc::new(Cell::new(1000));
    slint::platform::set_platform(Box::new(Headless(
        window.clone(), Rc::new(RefCell::new(String::new())), clock.clone(),
    ))).unwrap();
    let app = AppWindow::new().unwrap();
    history_window::setup(&app);
    app.set_login_visible(false);
    app.set_page(1);
    app.set_chat_active_id("fixture".into());
    app.set_chat_active_name("Mika".into());
    app.set_profile_preview_name("Alex".into());
    app.set_profile_initial("A".into());

    let mut avatar = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(15, 15);
    avatar.make_mut_slice().fill(slint::Rgb8Pixel::new(255, 0, 255));
    app.set_chat_active_avatar(slint::Image::from_rgb8(avatar));
    let make_messages = |long_is_read: bool| -> Vec<ChatMessage> {
        let mut rows: Vec<_> = (1..=16).map(|id| ChatMessage {
            id, outgoing: true, body: "Earlier message".into(), time: "15:10".into(),
            ..Default::default()
        }).collect();
        rows.push(ChatMessage {
            id: 17, outgoing: true, grouped: true,
            body: if long_is_read { "Long message wrapping across several lines. ".repeat(4).into() }
                  else { "Short reply".into() },
            time: "15:11".into(), receipt: "Read".into(),
            ..Default::default()
        });
        rows
    };

    app.show().unwrap();

    let render_case = |width: usize, height: usize, name: &str, hover_pos: Option<(f32, f32)>| -> Vec<slint::Rgb8Pixel> {
        window.set_size(slint::LogicalSize::new(width as f32, height as f32));
        app.set_chat_scroll_revision(app.get_chat_scroll_revision() + 1);
        app.window().dispatch_event(WindowEvent::PointerMoved {
            position: slint::LogicalPosition::new(10.0, 10.0),
        });
        let mut pixels = vec![slint::Rgb8Pixel::default(); width * height];
        for _ in 0..8 {
            clock.set(clock.get() + 120);
            slint::platform::update_timers_and_animations();
            window.request_redraw();
            window.draw_if_needed(|renderer| { renderer.render(&mut pixels, width); });
        }
        if let Some((hx, hy)) = hover_pos {
            app.window().dispatch_event(WindowEvent::PointerMoved {
                position: slint::LogicalPosition::new(hx, hy),
            });
            for _ in 0..6 {
                clock.set(clock.get() + 80);
                slint::platform::update_timers_and_animations();
                window.request_redraw();
                window.draw_if_needed(|renderer| { renderer.render(&mut pixels, width); });
            }
        }
        if let Some(dir) = std::env::var_os("FLINT_CHAT_SCREENSHOT_DIR") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).unwrap();
            let bytes = pixels.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
            image::RgbImage::from_raw(width as u32, height as u32, bytes)
                .unwrap()
                .save(dir.join(format!("{name}.png")))
                .unwrap();
        }
        pixels
    };

    for (width, height) in [(1100, 740), (720, 560)] {
        for (alignment, borderless, long) in [(0, true, false), (0, false, true), (1, false, false), (2, true, false)] {
            app.global::<CustomTheme>().set_borderless_messages(borderless);
            app.global::<CustomTheme>().set_message_alignment(alignment);
            app.set_chat_messages(ModelRc::new(VecModel::from(make_messages(long))));
            let name = format!("receipt-{width}-{alignment}-{borderless}");
            let pixels = render_case(width, height, &name, Some((width as f32 - 120., height as f32 - 124.)));
            // Six pixels of breathing room before the reserved scrollbar gutter.
            let right = width - 30;
            let dots: Vec<_> = pixels.iter().enumerate().filter_map(|(i, p)| {
                let (x, y) = (i % width, i / width);
                (y > height - 220 && p.r > 180 && p.g < 42 && p.b > 180).then_some((x,y))
            }).collect();
            assert!(dots.len() >= 145, "{name}: clipped receipt ({} pixels)", dots.len());
            assert!(dots.iter().all(|&(x,_)| (right - 21..right - 6).contains(&x)), "{name}: wrong gutter");
            let top = dots.first().unwrap().1;
            let bottom = dots.last().unwrap().1;
            assert_eq!(bottom - top, 14, "{name}: clipped vertically");
            if borderless {
                // In the compact row the menu and the receipt need separate columns.
                assert!((top..=bottom).any(|y| (right-53..right-25).any(|x| {
                    let p = pixels[y * width + x];
                    p.r > 120 && p.g > 120 && p.b > 130
                })), "{name}: hover menu missing beside the receipt");
            }
        }
    }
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
            position: slint::LogicalPosition::new(if has_body { 412.0 } else { 355.0 }, 165.0),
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
            // The pointer is over glyphs before pressing, not just over bubble padding.
            app.window().dispatch_event(WindowEvent::PointerMoved {
                position: slint::LogicalPosition::new(600.0, 400.0),
            });
            row_background(&window);
            tick(160);
            assert_eq!(row_background(&window), idle);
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
    // The former paste button area is now part of the composer, not a clipboard action.
    let position = slint::LogicalPosition::new(300.0, 682.0);
    for event in [
        WindowEvent::PointerPressed { position, button: slint::platform::PointerEventButton::Left },
        WindowEvent::PointerReleased { position, button: slint::platform::PointerEventButton::Left },
    ] {
        app.window().dispatch_event(event);
    }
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
    let green = slint::Rgb8Pixel::new(0, 255, 0);
    let mut image = slint::SharedPixelBuffer::new(300, 300);
    image.make_mut_slice().fill(green);
    app.set_media_frame(slint::Image::from_rgb8(image));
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
    // A fitted image must move even before zooming. Sample a pixel it vacates.
    clock.set(1600);
    slint::platform::update_timers_and_animations();
    assert_eq!(row_background(&window), green);
    gesture(550.0, 1050.0);
    assert_eq!(app.get_media_zoom(), 1.0);
    let mut pixels = vec![slint::Rgb8Pixel::default(); 1100 * 740];
    window.request_redraw();
    window.draw_if_needed(|renderer| { renderer.render(&mut pixels, 1100); });
    assert_ne!(pixels[370 * 1100 + 550], green);
    assert_eq!(pixels[370 * 1100 + 1000], green);
    gesture(1050.0, 550.0);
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

#[test]
fn remote_video_poster_and_frames_use_the_same_inline_card() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let clock = Rc::new(Cell::new(1000));
    slint::platform::set_platform(Box::new(Headless(
        window.clone(), Rc::new(RefCell::new(String::new())), clock.clone(),
    ))).unwrap();
    let app = AppWindow::new().unwrap();
    window.set_size(slint::LogicalSize::new(1100.0, 740.0));
    app.set_login_visible(false);
    app.set_page(1);
    app.set_chat_active_id("remote".into());
    app.set_chat_messages(ModelRc::new(VecModel::from(vec![ChatMessage {
        id: 21, attachment: "movie.mp4".into(), attachment_kind: "video".into(),
        ..Default::default()
    }])));
    let image = |color| {
        let mut frame = slint::SharedPixelBuffer::new(160, 90);
        frame.make_mut_slice().fill(color);
        slint::Image::from_rgb8(frame)
    };
    let audio = app.global::<ChatAudio>();
    audio.on_poster(move |scope, id, index, _| {
        assert_eq!(scope, "remote");
        assert_eq!((id, index), (21, 0));
        image(slint::Rgb8Pixel::new(0, 255, 0))
    });
    let weak = app.as_weak();
    app.on_chat_preview_attachment_at(move |id, index| {
        let app = weak.upgrade().unwrap();
        let audio = app.global::<ChatAudio>();
        audio.set_stream_conversation(app.get_chat_active_id());
        audio.set_stream_message(id);
        audio.set_stream_index(index);
        audio.set_path("synthetic.mp4".into());
        audio.set_frame(image(slint::Rgb8Pixel::new(0, 0, 255)));
        audio.set_playing(true);
    });
    app.show().unwrap();
    let render = || {
        let mut pixels = vec![slint::Rgb8Pixel::default(); 1100 * 740];
        for _ in 0..3 {
            clock.set(clock.get() + 200);
            slint::platform::update_timers_and_animations();
            window.request_redraw();
            window.draw_if_needed(|renderer| { renderer.render(&mut pixels, 1100); });
        }
        pixels
    };
    let poster = render();
    let point = poster.iter().position(|p| p.g > 235 && p.r < 20 && p.b < 20).unwrap() + 1100 * 20 + 20;
    let position = slint::LogicalPosition::new((point % 1100) as f32, (point / 1100) as f32);
    let button = slint::platform::PointerEventButton::Left;
    app.window().dispatch_event(WindowEvent::PointerPressed { position, button });
    app.window().dispatch_event(WindowEvent::PointerReleased { position, button });
    assert!(audio.get_playing());
    assert_eq!(render()[point], slint::Rgb8Pixel::new(0, 0, 255));
    assert!(!app.get_media_fullscreen());
}

#[test]
fn chat_media_uses_intrinsic_aspect_in_portrait_landscape_and_square() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let clock = Rc::new(Cell::new(1000));
    slint::platform::set_platform(Box::new(Headless(
        window.clone(), Rc::new(RefCell::new(String::new())), clock.clone(),
    ))).unwrap();
    let app = AppWindow::new().unwrap();
    window.set_size(slint::LogicalSize::new(1100.0, 980.0));
    app.set_login_visible(false);
    app.set_page(1);
    app.set_chat_active_id("aspect".into());
    app.show().unwrap();
    for (kind, w, h, expected) in [
        ("video", 90, 160, (216, 384)),
        ("video", 160, 90, (288, 162)),
        ("video", 100, 100, (288, 288)),
        ("image", 90, 160, (180, 320)),
        ("image", 160, 90, (288, 162)),
        ("image", 100, 100, (288, 288)),
    ] {
        let mut frame = slint::SharedPixelBuffer::new(w, h);
        frame.make_mut_slice().fill(slint::Rgb8Pixel::new(0, 255, 0));
        app.set_chat_messages(ModelRc::new(VecModel::from(vec![ChatMessage {
            id: 21, attachment: "fixture".into(), attachment_kind: kind.into(),
            attachment_preview: slint::Image::from_rgb8(frame),
            ..Default::default()
        }])));
        let mut pixels = vec![slint::Rgb8Pixel::default(); 1100 * 980];
        for _ in 0..3 {
            clock.set(clock.get() + 200);
            slint::platform::update_timers_and_animations();
            window.request_redraw();
            window.draw_if_needed(|renderer| { renderer.render(&mut pixels, 1100); });
        }
        let mut bounds = (1100, 980, 0, 0);
        for (i, pixel) in pixels.iter().enumerate() {
            if pixel.g > 235 && pixel.r < 20 && pixel.b < 20 {
                bounds.0 = bounds.0.min(i % 1100);
                bounds.1 = bounds.1.min(i / 1100);
                bounds.2 = bounds.2.max(i % 1100);
                bounds.3 = bounds.3.max(i / 1100);
            }
        }
        assert!(bounds.0 <= bounds.2 && bounds.1 <= bounds.3, "missing {kind} {w}x{h}");
        let rendered = (bounds.2 + 1 - bounds.0, bounds.3 + 1 - bounds.1);
        assert!(rendered.0.abs_diff(expected.0) <= 1 && rendered.1.abs_diff(expected.1) <= 1,
            "{kind} {w}x{h} rendered as {rendered:?}, expected {expected:?}");
    }
}

#[test]
fn inline_video_controls_follow_the_frame_and_handle_pointer_input() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let clock = Rc::new(Cell::new(1000));
    slint::platform::set_platform(Box::new(Headless(
        window.clone(),
        Rc::new(RefCell::new(String::new())),
        clock.clone(),
    )))
    .unwrap();
    let app = AppWindow::new().unwrap();
    window.set_size(slint::LogicalSize::new(1100.0, 740.0));
    app.set_login_visible(false);
    app.set_page(1);
    app.set_chat_active_id("controls".into());
    app.show().unwrap();
    let audio = app.global::<ChatAudio>();
    let seek = Rc::new(Cell::new(0.0));
    let target = seek.clone();
    audio.on_seek(move |value| target.set(value));
    let expanded = Rc::new(Cell::new(false));
    let flag = expanded.clone();
    audio.on_fullscreen_toggled(move |path| flag.set(path == "clip.mp4"));
    let edits = Rc::new(Cell::new(0));
    let count = edits.clone();
    audio.on_volume_edited(move || count.set(count.get() + 1));
    let weak = app.as_weak();
    audio.on_toggle(move || {
        let app = weak.upgrade().unwrap();
        let audio = app.global::<ChatAudio>();
        audio.set_playing(!audio.get_playing());
    });
    let render = || {
        let mut pixels = vec![slint::Rgb8Pixel::default(); 1100 * 740];
        for _ in 0..3 {
            clock.set(clock.get() + 200);
            slint::platform::update_timers_and_animations();
            window.request_redraw();
            window.draw_if_needed(|renderer| {
                renderer.render(&mut pixels, 1100);
            });
        }
        pixels
    };
    for (w, h) in [(216usize, 384usize), (288, 162), (288, 288)] {
        audio.set_path("".into());
        app.window().dispatch_event(WindowEvent::PointerMoved {
            position: slint::LogicalPosition::new(10., 10.),
        });
        let mut frame = slint::SharedPixelBuffer::new(w as u32, h as u32);
        let marker = slint::Rgb8Pixel::new(0, 255, 0);
        frame.make_mut_slice().fill(marker);
        let show = |preview| {
            app.set_chat_messages(ModelRc::new(VecModel::from(vec![ChatMessage {
                id: 21,
                author: "Alex".into(),
                attachment: "clip.mp4".into(),
                attachment_kind: "video".into(),
                attachment_path: "clip.mp4".into(),
                attachment_preview: preview,
                ..Default::default()
            }])))
        };
        show(slint::Image::from_rgb8(frame.clone()));
        let pixels = render();
        let y = pixels.iter().position(|p| *p == marker).unwrap() / 1100;
        let x = pixels
            .chunks_exact(1100)
            .nth(y + 20)
            .unwrap()
            .iter()
            .position(|p| *p == marker)
            .unwrap();
        // A contrasting synthetic scene with a bright lower edge to check legibility.
        for (i, p) in frame.make_mut_slice().iter_mut().enumerate() {
            let u = (i % w) as f32 / w as f32;
            let v = (i / w) as f32 / h as f32;
            let rgb = if v > 0.68 {
                let t = (v - 0.68) * 340. + 10. * (v * 236. + u * 4.).sin();
                [110. + t, 150. + t, 167. + t]
            } else if v > 0.48 + 0.12 * (u * 5.).sin() {
                [29., 55., 74.]
            } else if v > 0.37 + 0.18 * (u * 6. + 1.).cos() {
                [83., 104., 136.]
            } else if (u - 0.73).hypot((v - 0.27) * h as f32 / w as f32) < 0.085 {
                [255., 244., 204.]
            } else {
                [98. + v * 370., 112. + v * 170., 169. + v * 6.]
            };
            *p = slint::Rgb8Pixel::new(rgb[0] as u8, rgb[1] as u8, rgb[2] as u8);
        }
        let scene = slint::Image::from_rgb8(frame);
        show(scene.clone());
        let capture = |name: &str| {
            let pixels = render();
            if let Some(dir) = std::env::var_os("FLINT_CONTROLS_EVIDENCE") {
                let img = image::RgbImage::from_fn((w + 40) as u32, (h + 80) as u32, |a, b| {
                    let p = pixels[(y + b as usize - 50) * 1100 + x + a as usize - 20];
                    image::Rgb([p.r, p.g, p.b])
                });
                img.save(std::path::PathBuf::from(dir).join(format!("{w}x{h}-{name}.png")))
                    .unwrap();
            }
            pixels
        };
        let pos = |a, b| slint::LogicalPosition::new((x + a) as f32, (y + b) as f32);
        let drag = |position, end| {
            let button = slint::platform::PointerEventButton::Left;
            app.window()
                .dispatch_event(WindowEvent::PointerMoved { position });
            app.window()
                .dispatch_event(WindowEvent::PointerPressed { position, button });
            app.window()
                .dispatch_event(WindowEvent::PointerMoved { position: end });
            app.window().dispatch_event(WindowEvent::PointerReleased {
                position: end,
                button,
            });
        };
        let click = |p| drag(p, p);
        capture("idle");
        audio.set_path("clip.mp4".into());
        audio.set_frame(scene);
        audio.set_duration(14.);
        audio.set_position(8.);
        audio.set_time("00:08 / 00:14".into());
        audio.set_playing(true);
        audio.set_volume(80.);
        let center = pos(w / 2, h / 2);
        app.window()
            .dispatch_event(WindowEvent::PointerMoved { position: center });
        let playing = capture("playing");
        app.window().dispatch_event(WindowEvent::PointerMoved {
            position: pos(w + 10, h / 2),
        });
        let clean = render();
        let sample = (y + h - 9) * 1100 + x + 12;
        assert!(
            playing[sample].r < clean[sample].r / 2,
            "controls should fade on exit"
        );
        click(center);
        assert!(!audio.get_playing());
        capture("paused");
        click(center);
        assert!(audio.get_playing());
        edits.set(0);
        drag(pos(w - 85, h - 19), pos(w - 50, h - 19));
        assert!(
            edits.get() >= 2 && audio.get_volume() > 80.,
            "live volume drag"
        );
        let before = audio.get_volume();
        let speaker = pos(w - 53 - (w * 28 / 100).min(74), h - 19);
        click(speaker);
        assert_eq!(audio.get_volume(), 0.);
        capture("muted");
        click(speaker);
        assert_eq!(audio.get_volume(), before);
        seek.set(0.);
        drag(pos(20, h - 40), pos(w / 2, h - 40));
        assert!((seek.get() - 7.).abs() < 0.2);
        audio.set_position(13.);
        let after_seek = render();
        assert!(
            after_seek[(y + h - 40) * 1100 + x + w * 3 / 4].r > 225,
            "progress must follow playback after seeking"
        );
        app.window().dispatch_event(WindowEvent::PointerMoved {
            position: pos(w + 10, h / 2),
        });
        assert_eq!(
            render()[sample],
            clean[sample],
            "sliders should hide after a drag"
        );
        expanded.set(false);
        click(pos(w - 21, h - 19));
        assert!(expanded.get() && audio.get_playing());
    }
}

#[test]
fn meetings_call_link_follows_the_peer_even_in_another_chat() {
    use slint::platform::PointerEventButton;
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let clock = Rc::new(Cell::new(1000));
    slint::platform::set_platform(Box::new(Headless(
        window.clone(), Rc::new(RefCell::new(String::new())), clock.clone(),
    ))).unwrap();
    let app = AppWindow::new().unwrap();
    app.set_login_visible(false);
    app.set_page(1);
    app.set_chat_active_id("1".into());
    app.set_chat_active_name("Mika".into());
    app.set_profile_preview_name("Alex".into());
    app.set_profile_initial("A".into());
    app.set_chat_contacts(ModelRc::new(VecModel::from(
        ["Mika", "Ren", "Kai", "Sam", "Noah"].iter().enumerate()
            .map(|(i, name)| ChatContact {
                id: (i+1).to_string().into(), name: (*name).into(),
                presence: "online".into(), ..Default::default()
            }).collect::<Vec<_>>(),
    )));
    app.set_chat_messages(ModelRc::new(VecModel::from(vec![ChatMessage {
        id: 1, body: "See you tomorrow!".into(), author: "Mika".into(),
        time: "15:10".into(), ..Default::default()
    }])));
    app.set_call_peer(ChatContact { id: "5".into(), name: "Noah".into(), ..Default::default() });
    app.set_call_active(true);
    app.show().unwrap();
    let render = |width: usize| {
        window.set_size(slint::LogicalSize::new(width as f32, 560.0));
        let mut pixels = vec![slint::Rgb8Pixel::default(); width * 560];
        for _ in 0..4 {
            clock.set(clock.get() + 150);
            slint::platform::update_timers_and_animations();
            window.request_redraw();
            window.draw_if_needed(|renderer| { renderer.render(&mut pixels, width); });
        }
        pixels
    };
    let phone = |width: usize, pixels: &[slint::Rgb8Pixel]| {
        (56..72).flat_map(|y| (width-280..width-115).map(move |x| (x,y)))
            .filter(|&(x,y)| {
                let p = pixels[y * width + x];
                p.r < 80 && p.g > 145 && p.b > 90
            }).map(|(x,_)| x).collect::<Vec<_>>()
    };
    assert!(phone(720, &render(720)).is_empty(), "still ringing");
    app.set_call_connected(true);
    for width in [1000, 720] {
        let pixels = render(width);
        let icon = phone(width, &pixels);
        assert!(icon.len() > 15, "missing call indicator at {width}");
        if let Some(dir) = std::env::var_os("FLINT_CHAT_SCREENSHOT_DIR") {
            std::fs::create_dir_all(&dir).unwrap();
            let bytes = pixels.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
            image::RgbImage::from_raw(width as u32, 560, bytes).unwrap()
                .save(std::path::Path::new(&dir).join(format!("meetings-{width}.png"))).unwrap();
        }
    }
    app.set_call_peer(ChatContact {
        id: "5".into(), name: "Noah with a very long display name".into(), ..Default::default()
    });
    let x = phone(720, &render(720))[0];
    let position = slint::LogicalPosition::new(x as f32, 64.);
    let button = PointerEventButton::Left;
    app.window().dispatch_event(WindowEvent::PointerPressed { position, button });
    app.window().dispatch_event(WindowEvent::PointerReleased { position, button });
    assert_eq!(app.get_page(), 0);
    assert_eq!(app.get_chat_active_id(), "1");
    assert!(app.get_call_connected());
    app.set_page(1);
    app.set_call_active(false);
    assert!(phone(720, &render(720)).is_empty(), "stale call indicator");
}

#[test]
fn received_file_has_one_confirmed_delete_and_dismissal_clears_pointer_focus() {
    use slint::platform::PointerEventButton;
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let clock = Rc::new(Cell::new(1000));
    slint::platform::set_platform(Box::new(Headless(
        window.clone(), Rc::new(RefCell::new(String::new())), clock.clone(),
    ))).unwrap();
    let app = AppWindow::new().unwrap();
    history_window::setup(&app);
    window.set_size(slint::LogicalSize::new(1100.0, 740.0));
    app.set_login_visible(false);
    app.set_page(1);
    app.set_chat_active_id("one".into());
    app.set_chat_messages(ModelRc::new(VecModel::from(vec![ChatMessage {
        id: 17, author: "Mika".into(), attachment: "photo.png".into(),
        attachment_kind: "image".into(), ..Default::default()
    }])));
    let deleted = Rc::new(Cell::new(0));
    let shared = deleted.clone();
    app.on_chat_delete_message(move |id| shared.set(id));
    app.show().unwrap();
    let draw = || {
        for _ in 0..4 {
            clock.set(clock.get() + 150);
            slint::platform::update_timers_and_animations();
            row_background(&window);
        }
    };
    let click = |x, y| {
        let position = slint::LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        app.window().dispatch_event(WindowEvent::PointerMoved { position });
        draw();
        app.window().dispatch_event(WindowEvent::PointerPressed { position, button });
        app.window().dispatch_event(WindowEvent::PointerReleased { position, button });
        draw();
        if let Some(dir) = std::env::var_os("FLINT_CHAT_SCREENSHOT_DIR") {
            std::fs::create_dir_all(&dir).unwrap();
            let mut pixels = vec![slint::Rgb8Pixel::default(); 1100 * 740];
            window.request_redraw();
            window.draw_if_needed(|renderer| { renderer.render(&mut pixels, 1100); });
            let bytes = pixels.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
            image::RgbImage::from_raw(1100, 740, bytes).unwrap()
                .save(std::path::Path::new(&dir).join(format!("delete-{x}-{y}.png"))).unwrap();
        }
    };
    draw();
    let menu = || click(1062., 132.);
    let menu_pixels = || {
        let mut pixels = vec![slint::Rgb8Pixel::default(); 1100 * 740];
        window.request_redraw();
        window.draw_if_needed(|renderer| { renderer.render(&mut pixels, 1100); });
        (117..148).flat_map(|y| pixels[y * 1100 + 1045..y * 1100 + 1080].to_vec()).collect::<Vec<_>>()
    };
    let before = menu_pixels();
    menu();
    click(750., 550.); // Dismiss by clicking outside and moving off the row.
    assert!(before == menu_pixels(), "pointer dismissal left a focus ring");
    menu();
    click(978., 354.);
    assert_eq!(deleted.get(), 0);
    click(572., 416.); // Cancel
    assert_eq!(deleted.get(), 0);
    menu();
    click(978., 354.);
    assert_eq!(deleted.get(), 0);
    click(732., 416.); // Confirm
    assert_eq!(deleted.replace(0), 17);
    menu();
    click(978., 354.);
    app.set_chat_active_id("two".into());
    draw();
    click(732., 416.);
    assert_eq!(deleted.get(), 0, "confirmation must not follow a chat switch");
}
