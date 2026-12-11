//! Headless layout regression: a loaded page must leave the same message in view.
use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType, Rgb565Pixel},
        Platform, PointerEventButton, WindowAdapter, WindowEvent,
    },
    ComponentHandle, ModelRc, VecModel,
};
use std::{cell::{Cell, RefCell}, rc::Rc};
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
fn desktop_audio_rows_stay_compact_with_and_without_a_cached_file()
    -> Result<(), Box<dyn std::error::Error>>
{
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone())))?;
    let app = AppWindow::new()?;
    app.set_login_visible(false);
    app.set_page(1);
    window.set_size(slint::LogicalSize::new(1000.0, 740.0));
    app.show()?;
    let messages = |path: &str| {
        ModelRc::new(VecModel::from((0..24).map(|id| ChatMessage {
            id,
            grouped: true,
            attachment: "Voice message.wav".into(),
            attachment_kind: "audio".into(),
            attachment_path: path.into(),
            ..Default::default()
        }).collect::<Vec<_>>()))
    };
    app.set_chat_messages(messages(""));
    draw(&window);
    let unloaded = app.get_chat_scroll_range();
    assert!(unloaded > 0.0 && unloaded <= 1400.0, "oversized audio rows: {unloaded}");
    app.set_chat_messages(messages("/tmp/flint-test-voice.wav"));
    draw(&window);
    assert_eq!(app.get_chat_scroll_range(), unloaded, "loading a recording must preserve row height");
    Ok(())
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
    let position = slint::LogicalPosition::new(904.0, 624.0);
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
    app.set_chat_jump_id(7);
    app.set_chat_jump_revision(1);
    draw(&window);
    assert!(app.get_chat_scroll_position() > -100.0, "jump to an earlier message");
    app.set_chat_jump_id(33);
    app.set_chat_jump_revision(2);
    draw(&window);
    assert!(app.get_chat_scroll_position() < -100.0, "jump to a later message");

    let compact_range = app.get_chat_scroll_range();
    app.set_chat_status("Attachment could not open".into());
    app.set_chat_typing_name("Peer".into());
    draw(&window);
    assert_eq!(app.get_chat_scroll_range(), compact_range + 42.0);
    app.set_chat_status("".into());
    app.set_chat_typing_name("".into());
    draw(&window);
    assert_eq!(app.get_chat_scroll_range(), compact_range);
    Ok(())
}

#[test]
fn attachment_preload_tracks_the_viewport() -> Result<(), Box<dyn std::error::Error>> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone())))?;
    let app = AppWindow::new()?;
    app.set_login_visible(false);
    app.set_page(1);
    app.set_chat_active_id("fixture".into());
    window.set_size(slint::LogicalSize::new(1000.0, 740.0));
    let nearby = Rc::new(RefCell::new(std::collections::HashSet::new()));
    let reported = nearby.clone();
    app.on_chat_attachment_nearby(move |conversation, id, near| {
        assert_eq!(conversation, "fixture");
        if near {
            reported.borrow_mut().insert(id);
        } else {
            reported.borrow_mut().remove(&id);
        }
    });
    let row_priorities = Rc::new(RefCell::new(std::collections::HashMap::new()));
    let reported = row_priorities.clone();
    app.on_chat_media_interest(move |conversation, id, priority| {
        assert_eq!(conversation, "fixture");
        reported.borrow_mut().insert(id, priority);
    });
    let attachment_priorities = Rc::new(RefCell::new(std::collections::HashMap::new()));
    let reported = attachment_priorities.clone();
    app.on_chat_media_attachment_interest(move |conversation, id, index, priority| {
        assert_eq!(conversation, "fixture");
        assert_eq!(index, 0);
        reported.borrow_mut().insert(id, priority);
    });

    let mut messages: Vec<_> = (1..=35).map(message).collect();
    for row in [0, 34] {
        messages[row].attachment = "photo.png".into();
        messages[row].attachment_kind = "image".into();
    }
    messages[34].date_label = "Today".into();
    app.set_chat_messages(ModelRc::new(VecModel::from(messages)));
    app.show()?;
    let settle_scroll = || {
        draw(&window);
        std::thread::sleep(std::time::Duration::from_millis(100));
        draw(&window);
    };
    settle_scroll();
    assert!(nearby.borrow().contains(&35));
    assert!(!nearby.borrow().contains(&1));
    assert_eq!(attachment_priorities.borrow().get(&35), Some(&0));
    assert_eq!(row_priorities.borrow().get(&35), Some(&0), "the visible last attachment must pass the row admission gate");
    assert_eq!(row_priorities.borrow().get(&1), Some(&2));

    app.set_chat_scroll_position(0.0);
    settle_scroll();
    assert!(nearby.borrow().contains(&1));
    assert!(!nearby.borrow().contains(&35));
    assert_eq!(attachment_priorities.borrow().get(&1), Some(&0));
    assert_eq!(row_priorities.borrow().get(&1), Some(&0));
    assert_eq!(row_priorities.borrow().get(&35), Some(&2));
    Ok(())
}

#[test]
fn search_and_shared_items_open_from_the_friend_list_row() -> Result<(), Box<dyn std::error::Error>> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone())))?;
    let app = AppWindow::new()?;
    app.set_login_visible(false);
    app.set_page(1);
    app.set_chat_contacts(ModelRc::new(VecModel::from(
        (0..12).map(|id| ChatContact { id: id.to_string().into(), name: format!("Friend {id}").into(), ..Default::default() }).collect::<Vec<_>>(),
    )));
    let queries = Rc::new(RefCell::new(Vec::new()));
    let observed = queries.clone();
    let weak = app.as_weak();
    app.on_chat_browse_search(move |query| {
        if let Some(app) = weak.upgrade() {
            observed.borrow_mut().push((app.get_chat_browse_mode(), query.to_string()));
        }
    });
    window.set_size(slint::LogicalSize::new(1000.0, 740.0));
    app.show()?;
    let click = |x, y| {
        draw(&window);
        let position = slint::LogicalPosition::new(x, y);
        for event in [WindowEvent::PointerPressed { position, button: PointerEventButton::Left }, WindowEvent::PointerReleased { position, button: PointerEventButton::Left }] {
            app.window().dispatch_event(event);
        }
    };
    click(914.0, 64.0);
    assert_eq!(app.get_chat_browse_mode(), 1);
    draw(&window);
    for key in ["f", "l", "i", "n", "t"] {
        app.window().dispatch_event(WindowEvent::KeyPressed { text: key.into() });
        app.window().dispatch_event(WindowEvent::KeyReleased { text: key.into() });
    }
    assert_eq!(queries.borrow().last().unwrap(), &(1, "flint".into()));
    app.set_chat_browse_mode(0);
    click(958.0, 64.0);
    assert_eq!(app.get_chat_browse_mode(), 2);
    assert_eq!(queries.borrow().last().unwrap(), &(2, "".into()));
    click(720.0, 160.0);
    assert_eq!(app.get_chat_browse_mode(), 4);
    click(880.0, 160.0);
    assert_eq!(app.get_chat_browse_mode(), 3);
    Ok(())
}
