//! Actual offscreen pointer, keyboard and popup regressions. No host devices.
use crate::{MessageRow, OrbitChat};
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::{cell::RefCell, rc::Rc};

fn child(name: &str) -> bool {
    if std::env::var("ORBITCHAT_MESSAGE_ACTIONS_CHILD").as_deref() == Ok(name) {
        return false;
    }
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture", "--test-threads=1"])
        .env("ORBITCHAT_MESSAGE_ACTIONS_CHILD", name)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    true
}

fn render(window: &MinimalSoftwareWindow) {
    slint::platform::update_timers_and_animations();
    window.take_snapshot().unwrap();
}

fn click(window: &MinimalSoftwareWindow, x: f32, y: f32) {
    let position = slint::LogicalPosition::new(x, y);
    window.dispatch_event(WindowEvent::PointerPressed {
        position,
        button: PointerEventButton::Left,
    });
    window.dispatch_event(WindowEvent::PointerReleased {
        position,
        button: PointerEventButton::Left,
    });
}

fn key(window: &MinimalSoftwareWindow, text: impl Into<slint::SharedString>) {
    let text = text.into();
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text });
}

fn setup(width: u32, height: u32) -> (Rc<MinimalSoftwareWindow>, OrbitChat) {
    let window = crate::headless::test_window().unwrap();
    let app = OrbitChat::new().unwrap();
    crate::headless::seed(&app);
    app.set_scope_id("fixture-conversation".into());
    app.set_members_open(false);
    app.show().unwrap();
    window.set_size(slint::PhysicalSize::new(width, height));
    for _ in 0..4 {
        render(&window);
    }
    (window, app)
}

fn show_message_dialog(app: &OrbitChat, actions: &[&str]) {
    crate::presentation::dialog(
        app,
        orbitchat::application::Dialog {
            kind: "message".into(),
            title: "Message actions".into(),
            actions: actions.iter().map(|action| (*action).into()).collect(),
            ..Default::default()
        },
    );
}

fn focus_pixels(window: &MinimalSoftwareWindow, top: u32, bottom: u32) -> usize {
    render(window);
    let pixels = window.take_snapshot().unwrap();
    (top..bottom)
        .flat_map(|y| (5..72).map(move |x| (x, y)))
        .filter(|(x, y)| {
            let pixel = pixels.as_slice()[(y * pixels.width() + x) as usize];
            pixel.r.abs_diff(131) < 3 && pixel.g.abs_diff(239) < 3 && pixel.b.abs_diff(207) < 3
        })
        .count()
}

fn snapshot(window: &MinimalSoftwareWindow, name: &str) {
    let Some(directory) = std::env::var_os("ORBITCHAT_MESSAGE_ACTIONS_ARTIFACT_DIR") else {
        return;
    };
    let directory = std::path::PathBuf::from(directory);
    std::fs::create_dir_all(&directory).unwrap();
    let pixels = window.take_snapshot().unwrap();
    let mut encoder = png::Encoder::new(
        std::io::BufWriter::new(std::fs::File::create(directory.join(name)).unwrap()),
        pixels.width(),
        pixels.height(),
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(pixels.as_bytes())
        .unwrap();
}

#[test]
fn pointer_buttons_do_not_keep_mint_outline_but_keyboard_focus_is_visible() {
    if child(
        "message_actions_ui_tests::pointer_buttons_do_not_keep_mint_outline_but_keyboard_focus_is_visible",
    ) {
        return;
    }
    let (window, app) = setup(1280, 800);
    let actions = Rc::new(RefCell::new(Vec::new()));
    let seen = actions.clone();
    app.on_action(move |action| seen.borrow_mut().push(action.to_string()));

    click(&window, 30., 714.);
    assert_eq!(&*actions.borrow(), &["add-community"]);
    assert_eq!(
        focus_pixels(&window, 690, 736),
        0,
        "mouse activation left the Add community keyboard outline visible"
    );
    key(&window, " ");
    assert_eq!(&*actions.borrow(), &["add-community", "add-community"]);
    assert!(
        focus_pixels(&window, 690, 736) > 40,
        "keyboard activation must expose the focus outline"
    );

    click(&window, 30., 764.);
    assert_eq!(actions.borrow().last().unwrap(), "settings");
    assert_eq!(focus_pixels(&window, 738, 792), 0);
    // Move away and back through real Tab navigation, not a synthetic focus API.
    window.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Shift.into(),
    });
    key(&window, Key::Tab);
    window.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Shift.into(),
    });
    key(&window, Key::Tab);
    assert!(focus_pixels(&window, 738, 792) > 40);
    key(&window, "\n");
    assert_eq!(actions.borrow().last().unwrap(), "settings");
}

#[test]
fn media_button_only_shows_its_focus_ring_for_keyboard_input() {
    if child("message_actions_ui_tests::media_button_only_shows_its_focus_ring_for_keyboard_input")
    {
        return;
    }
    let window = crate::headless::test_window().unwrap();
    let app = crate::MediaControlsProbe::new().unwrap();
    let actions = Rc::new(RefCell::new(Vec::new()));
    let seen = actions.clone();
    app.on_action(move |action| seen.borrow_mut().push(action.to_string()));
    app.show().unwrap();
    window.set_size(slint::PhysicalSize::new(320, 80));
    render(&window);
    let ring_pixels = || {
        let pixels = window.take_snapshot().unwrap();
        (34..64)
            .flat_map(|y| (8..38).map(move |x| (x, y)))
            .filter(|(x, y)| {
                let pixel = pixels.as_slice()[(y * pixels.width() + x) as usize];
                // A one-pixel circular stroke is antialiased against the card;
                // its mint hue survives even where no pixel is fully opaque.
                pixel.g > 100
                    && pixel.g > pixel.b
                    && pixel.g.saturating_sub(pixel.r) > 30
                    && pixel.b.saturating_sub(pixel.r) > 20
            })
            .count()
    };
    click(&window, 23., 49.);
    render(&window);
    snapshot(&window, "media-button-pointer.png");
    assert_eq!(&*actions.borrow(), &["pause"]);
    let pointer_ring_pixels = ring_pixels();
    key(&window, " ");
    render(&window);
    snapshot(&window, "media-button-keyboard.png");
    let keyboard_ring_pixels = ring_pixels();
    assert_eq!(
        pointer_ring_pixels, 0,
        "pointer left the media focus ring visible"
    );
    assert_eq!(actions.borrow().len(), 2);
    assert!(keyboard_ring_pixels > 10, "keyboard focus ring is missing");
}

#[test]
fn both_header_and_grouped_message_actions_open_from_the_right() {
    if child(
        "message_actions_ui_tests::both_header_and_grouped_message_actions_open_from_the_right",
    ) {
        return;
    }
    let (window, app) = setup(1280, 800);
    app.set_messages(ModelRc::new(VecModel::from(vec![
        MessageRow {
            id: "header".into(),
            author: "Synthetic".into(),
            content: "First message".into(),
            ..Default::default()
        },
        MessageRow {
            id: "grouped".into(),
            content: "Continuation".into(),
            grouped: true,
            ..Default::default()
        },
    ])));
    for _ in 0..4 {
        render(&window);
    }
    snapshot(&window, "message-openers.png");
    let opened = Rc::new(RefCell::new(Vec::new()));
    let seen = opened.clone();
    app.on_message_action(move |id, action| {
        assert_eq!(action, "menu");
        seen.borrow_mut().push(id.to_string());
    });
    let right = app.get_conversation_right();
    let top = app.get_conversation_top();
    for offset in (4..160).step_by(4) {
        click(&window, right - 38., top + offset as f32);
    }
    assert!(opened.borrow().iter().any(|id| id == "header"));
    assert!(
        opened.borrow().iter().any(|id| id == "grouped"),
        "grouped message has no action opener at the right edge"
    );
    opened.borrow_mut().clear();
    for offset in (4..160).step_by(4) {
        click(&window, 359., top + offset as f32);
    }
    assert!(
        opened.borrow().is_empty(),
        "an action opener remains beside the avatar"
    );
}

#[test]
fn hover_toolbar_dispatches_reply_and_reaction_without_covering_message_text() {
    if child(
        "message_actions_ui_tests::hover_toolbar_dispatches_reply_and_reaction_without_covering_message_text",
    ) {
        return;
    }
    let (window, app) = setup(1280, 800);
    app.global::<crate::Theme>().set_navy(true);
    app.set_messages(ModelRc::new(VecModel::from(vec![MessageRow {
        id: "hovered".into(),
        author: "Synthetic".into(),
        content: "The whole message remains selectable below its toolbar.".into(),
        own: true,
        ..Default::default()
    }])));
    for _ in 0..4 {
        render(&window);
    }
    let events = Rc::new(RefCell::new(Vec::new()));
    let seen = events.clone();
    app.on_message_action(move |id, action| {
        seen.borrow_mut().push((id.to_string(), action.to_string()))
    });
    let right = app.get_conversation_right();
    let top = app.get_conversation_top();
    window.dispatch_event(WindowEvent::PointerMoved {
        position: slint::LogicalPosition::new(right - 120., top + 22.),
    });
    render(&window);
    snapshot(&window, "hover-toolbar-navy.png");
    let navy_pixels = || {
        let pixels = window.take_snapshot().unwrap();
        ((top as u32 + 4)..(top as u32 + 40))
            .flat_map(|y| ((right as u32 - 186)..(right as u32 - 20)).map(move |x| (x, y)))
            .filter(|(x, y)| {
                let pixel = pixels.as_slice()[(y * pixels.width() + x) as usize];
                pixel.r.abs_diff(38) < 3 && pixel.g.abs_diff(54) < 3 && pixel.b.abs_diff(75) < 3
            })
            .count()
    };
    assert!(
        navy_pixels() > 100,
        "the pointer toolbar is invisible over its buttons"
    );
    click(&window, right - 128., top + 22.);
    assert_eq!(
        events.borrow().last(),
        Some(&("hovered".into(), "Reply".into()))
    );
    click(&window, right - 158., top + 22.);
    assert_eq!(
        events.borrow().last(),
        Some(&("hovered".into(), "React".into()))
    );
    // Keyboard access must work even after the mouse has left the row.
    window.dispatch_event(WindowEvent::PointerMoved {
        position: slint::LogicalPosition::new(40., 40.),
    });
    render(&window);
    snapshot(&window, "hover-toolbar-hidden.png");
    assert_eq!(
        navy_pixels(),
        0,
        "toolbar stayed visible after leaving the message"
    );
    click(&window, right - 39., top + 22.);
    window.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Shift.into(),
    });
    key(&window, Key::Tab);
    window.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Shift.into(),
    });
    window.dispatch_event(WindowEvent::PointerMoved {
        position: slint::LogicalPosition::new(40., 40.),
    });
    render(&window);
    snapshot(&window, "hover-toolbar-keyboard.png");
    assert!(
        navy_pixels() > 100,
        "keyboard focus did not reveal the toolbar"
    );
    key(&window, "\n");
    assert_eq!(
        events.borrow().last(),
        Some(&("hovered".into(), "Reply".into()))
    );
}

#[test]
fn compact_menu_rows_fit_at_window_edges_and_copy_does_not_open_a_dialog() {
    if child(
        "message_actions_ui_tests::compact_menu_rows_fit_at_window_edges_and_copy_does_not_open_a_dialog",
    ) {
        return;
    }
    let (window, app) = setup(640, 480);
    let actions = Rc::new(RefCell::new(Vec::new()));
    let seen = actions.clone();
    app.on_dialog_action(move |action| seen.borrow_mut().push(action.to_string()));
    let weak = app.as_weak();
    app.on_close_dialog(move || weak.upgrade().unwrap().set_dialog_title("".into()));
    for (width, height, scale, ys, name) in [
        (
            640,
            480,
            1.,
            [357., 395., 441.],
            "message-actions-640x480.png",
        ),
        (
            640,
            480,
            1.25,
            [333., 381., 436.],
            "message-actions-640x480-text125.png",
        ),
        (
            1280,
            800,
            1.25,
            [653., 701., 756.],
            "message-actions-1280x800.png",
        ),
    ] {
        window.set_size(slint::PhysicalSize::new(width, height));
        app.global::<crate::Theme>().set_scale(scale);
        app.global::<crate::Theme>().set_navy(true);
        app.set_message_menu_x(width as f32 - 12.);
        app.set_message_menu_y(height as f32 - 12.);
        let x = width as f32 - 140.;
        show_message_dialog(&app, &["View source", "Edit", "Delete"]);
        for _ in 0..3 {
            render(&window);
        }
        snapshot(&window, name);
        click(&window, x, ys[0] - 38. * scale);
        assert!(
            actions.borrow().is_empty(),
            "Copy dispatched a server action"
        );
        assert_eq!(app.get_dialog_title(), "", "Copy opened another dialog");
        for (y, expected) in ys.into_iter().zip(["View source", "Edit", "Delete"]) {
            show_message_dialog(&app, &["View source", "Edit", "Delete"]);
            render(&window);
            click(&window, x, y);
            assert_eq!(actions.borrow().last().map(String::as_str), Some(expected));
            assert_eq!(
                app.get_dialog_title(),
                "",
                "selected action left the popup open"
            );
        }
        actions.borrow_mut().clear();
    }
    for (name, light) in [
        ("message-actions-dark.png", false),
        ("message-actions-light.png", true),
    ] {
        app.global::<crate::Theme>().set_light(light);
        app.global::<crate::Theme>().set_navy(false);
        app.global::<crate::Theme>().set_scale(1.);
        show_message_dialog(&app, &["View source", "Edit", "Delete"]);
        for _ in 0..3 {
            render(&window);
        }
        snapshot(&window, name);
        click(&window, 1140., 677.);
        assert_eq!(
            actions.borrow().last().map(String::as_str),
            Some("View source")
        );
        assert_eq!(app.get_dialog_title(), "");
    }
}

#[test]
fn message_menu_preserves_permissions_moderation_keyboard_and_dismissal() {
    if child(
        "message_actions_ui_tests::message_menu_preserves_permissions_moderation_keyboard_and_dismissal",
    ) {
        return;
    }
    let (window, app) = setup(640, 480);
    show_message_dialog(&app, &["View source", "Delete as moderator"]);
    app.set_message_menu_x(628.);
    app.set_message_menu_y(468.);
    let actions = Rc::new(RefCell::new(Vec::new()));
    let seen = actions.clone();
    app.on_dialog_action(move |action| seen.borrow_mut().push(action.to_string()));
    let dismissed = Rc::new(RefCell::new(0));
    let closed = dismissed.clone();
    app.on_close_dialog(move || *closed.borrow_mut() += 1);
    for _ in 0..3 {
        render(&window);
    }
    key(&window, Key::Tab); // Disabled unsupported rows are skipped.
    key(&window, Key::Tab); // Copy is local; inspect the next View source action.
    key(&window, "\n");
    assert_eq!(&*actions.borrow(), &["View source"]);
    assert_eq!(*dismissed.borrow(), 1);
    click(&window, 440., 395.);
    assert_eq!(
        actions.borrow().len(),
        1,
        "Edit enabled for a different author"
    );
    click(&window, 440., 441.);
    assert_eq!(actions.borrow().last().unwrap(), "Delete as moderator");
    assert_eq!(*dismissed.borrow(), 2);
    app.set_dialog_read_only(true);
    click(&window, 440., 357.);
    assert_eq!(
        actions.borrow().len(),
        2,
        "read-only source action was enabled"
    );
    app.set_dialog_read_only(false);
    app.set_dialog_busy(true);
    click(&window, 440., 357.);
    assert_eq!(
        actions.borrow().len(),
        2,
        "busy dialog accepted another action"
    );
    app.set_dialog_busy(false);
    key(&window, Key::Escape);
    assert_eq!(*dismissed.borrow(), 3);
    click(&window, 100., 120.);
    assert_eq!(
        *dismissed.borrow(),
        4,
        "outside click did not dismiss the menu"
    );
}

#[test]
fn message_copy_uses_the_clicked_message_and_menu_tracks_resize() {
    if child(
        "message_actions_ui_tests::message_copy_uses_the_clicked_message_and_menu_tracks_resize",
    ) {
        return;
    }
    struct ClipboardPlatform {
        window: Rc<MinimalSoftwareWindow>,
        clipboard: Rc<RefCell<String>>,
    }
    impl slint::platform::Platform for ClipboardPlatform {
        fn create_window_adapter(
            &self,
        ) -> Result<Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> {
            Ok(self.window.clone())
        }
        fn set_clipboard_text(&self, text: &str, _: slint::platform::Clipboard) {
            *self.clipboard.borrow_mut() = text.to_owned();
        }
    }
    let clipboard = Rc::new(RefCell::new(String::new()));
    let window = MinimalSoftwareWindow::new(
        slint::platform::software_renderer::RepaintBufferType::NewBuffer,
    );
    slint::platform::set_platform(Box::new(ClipboardPlatform {
        window: window.clone(),
        clipboard: clipboard.clone(),
    }))
    .unwrap();
    let app = OrbitChat::new().unwrap();
    crate::headless::seed(&app);
    app.set_scope_id("copy-fixture".into());
    app.set_members_open(false);
    app.set_messages(ModelRc::new(VecModel::from(vec![MessageRow {
        id: "clicked-message".into(),
        content: "Original 😀 text\nZażółć gęślą jaźń".into(),
        author: "Synthetic author".into(),
        ..Default::default()
    }])));
    app.set_history_focus("clicked-message".into());
    let weak = app.as_weak();
    app.on_message_action(move |id, action| {
        assert_eq!(id, "clicked-message");
        assert_eq!(action, "menu");
        show_message_dialog(&weak.upgrade().unwrap(), &["View source"]);
    });
    let weak = app.as_weak();
    app.on_close_dialog(move || weak.upgrade().unwrap().set_dialog_title("".into()));
    app.show().unwrap();
    window.set_size(slint::PhysicalSize::new(1280, 800));
    for _ in 0..5 {
        render(&window);
    }
    click(
        &window,
        app.get_conversation_right() - 39.,
        app.get_history_target_top() + 22.,
    );
    render(&window);
    assert_eq!(app.get_message_menu_id(), "clicked-message");
    assert_eq!(app.get_dialog_kind(), "message");
    let before = app.get_message_menu_x();
    window.set_size(slint::PhysicalSize::new(960, 800));
    for _ in 0..5 {
        render(&window);
    }
    assert!(
        (app.get_message_menu_x() - before + 320.).abs() < 2.,
        "The menu kept stale window coordinates"
    );
    app.invoke_copy_message_text();
    assert_eq!(&*clipboard.borrow(), "Original 😀 text\nZażółć gęślą jaźń");
    assert_eq!(app.get_dialog_title(), "");
    snapshot(&window, "message-copy-inline.png");
}

#[test]
fn inline_search_keeps_the_composer_and_send_keyboard_action_available() {
    if child(
        "message_actions_ui_tests::inline_search_keeps_the_composer_and_send_keyboard_action_available",
    ) {
        return;
    }
    let (window, app) = setup(1280, 800);
    let sent = Rc::new(RefCell::new(Vec::new()));
    let seen = sent.clone();
    app.on_send(move |text| seen.borrow_mut().push(text.to_string()));
    crate::presentation::dialog(
        &app,
        orbitchat::application::Dialog {
            kind: "search".into(),
            title: "Search messages".into(),
            field_label: "Message text".into(),
            ..Default::default()
        },
    );
    app.set_message_search_pending(true);
    for _ in 0..4 {
        render(&window);
    }
    key(&window, "needle");
    assert_eq!(app.get_field_value(), "needle");
    click(
        &window,
        app.get_composer_x() + 70.,
        app.get_composer_y() + 20.,
    );
    key(&window, "A message while searching 😀");
    assert_eq!(app.get_draft(), "A message while searching 😀");
    key(&window, "\n");
    assert_eq!(&*sent.borrow(), &["A message while searching 😀"]);
    assert_eq!(app.get_field_value(), "needle");
    assert_eq!(app.get_dialog_kind(), "search");
    assert!(!app.get_dialog_title().is_empty());
    snapshot(&window, "inline-search-and-composer.png");
}

#[test]
fn reaction_picker_keeps_original_emoji_colors() {
    if child("message_actions_ui_tests::reaction_picker_keeps_original_emoji_colors") {
        return;
    }
    let (window, app) = setup(1280, 800);
    crate::editor::bind(&app);
    app.set_message_menu_x(1000.);
    app.set_message_menu_y(100.);
    crate::presentation::dialog(
        &app,
        orbitchat::application::Dialog {
            kind: "react-message".into(),
            title: "Add reaction".into(),
            ..Default::default()
        },
    );
    for (full_list, top, bottom, left, right) in
        [(false, 64, 110, 350, 640), (true, 160, 260, 335, 1250)]
    {
        app.set_reaction_list_open(full_list);
        render(&window);
        let pixels = window.take_snapshot().unwrap();
        let colored = (top..bottom)
            .flat_map(|y| (left..right).map(move |x| (x, y)))
            .filter(|(x, y)| {
                let pixel = pixels.as_slice()[(y * pixels.width() + x) as usize];
                pixel.r > 180 && pixel.g > 100 && pixel.b < 90
            })
            .count();
        assert!(
            colored > 30,
            "Reaction artwork was tinted as a monochrome UI icon (full list: {full_list})"
        );
    }
    snapshot(&window, "reaction-original-colors.png");
}

fn inline_edit_dialog(kind: &str, content: &str, error: &str) -> orbitchat::application::Dialog {
    orbitchat::application::Dialog {
        kind: kind.into(),
        field: content.into(),
        description: error.into(),
        rows: vec![
            serde_json::json!({"id":uuid::Uuid::from_u128(10),"user":uuid::Uuid::from_u128(1),"epoch":0,"scope":uuid::Uuid::from_u128(2)}),
        ],
        ..Default::default()
    }
}

#[test]
fn inline_editor_preserves_original_on_failure_and_cancel_fences_late_completion() {
    if child(
        "message_actions_ui_tests::inline_editor_preserves_original_on_failure_and_cancel_fences_late_completion",
    ) {
        return;
    }
    let (window, app) = setup(1280, 800);
    app.set_session_key(format!("{}:0", uuid::Uuid::from_u128(1)).into());
    app.set_scope_id(uuid::Uuid::from_u128(2).to_string().into());
    app.set_messages(ModelRc::new(VecModel::from(vec![MessageRow {
        id: uuid::Uuid::from_u128(10).to_string().into(),
        content: "Original message".into(),
        own: true,
        ..Default::default()
    }])));
    crate::presentation::dialog(
        &app,
        inline_edit_dialog("inline-edit", "Original message", ""),
    );
    let saves = Rc::new(RefCell::new(Vec::new()));
    let seen = saves.clone();
    let weak = app.as_weak();
    app.on_save_message_edit(move |id, content| {
        seen.borrow_mut()
            .push((id.to_string(), content.to_string()));
        weak.upgrade().unwrap().set_message_edit_busy(true);
    });
    for _ in 0..4 {
        render(&window);
    }
    window.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Control.into(),
    });
    key(&window, "a");
    window.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Control.into(),
    });
    key(&window, "Updated message ❤️");
    key(&window, "\n");
    assert_eq!(saves.borrow().last().unwrap().1, "Updated message ❤️");
    assert_eq!(
        app.get_messages().row_data(0).unwrap().content,
        "Original message"
    );
    crate::presentation::dialog(
        &app,
        inline_edit_dialog(
            "inline-edit-result",
            "Updated message ❤️",
            "Synthetic save failure",
        ),
    );
    assert_eq!(app.get_message_edit_draft(), "Updated message ❤️");
    assert_eq!(app.get_message_edit_error(), "Synthetic save failure");
    key(&window, "!");
    assert_eq!(app.get_message_edit_draft(), "Updated message ❤️!");
    render(&window);
    snapshot(&window, "inline-edit-error.png");
    key(&window, Key::Escape);
    render(&window);
    assert_eq!(app.get_message_edit_id(), "");
    crate::presentation::dialog(
        &app,
        inline_edit_dialog("inline-edit-result", "Updated message ❤️", ""),
    );
    assert_eq!(
        app.get_message_edit_id(),
        "",
        "late Save reopened a cancelled editor"
    );
    assert_eq!(
        app.get_messages().row_data(0).unwrap().content,
        "Original message"
    );
    crate::presentation::dialog(
        &app,
        inline_edit_dialog("inline-edit", "Original message", ""),
    );
    app.set_scope_id(uuid::Uuid::from_u128(3).to_string().into());
    render(&window);
    crate::presentation::dialog(
        &app,
        inline_edit_dialog(
            "inline-edit-result",
            "Updated message ❤️",
            "Synthetic old scope error",
        ),
    );
    assert_eq!(app.get_message_edit_id(), "");
    assert_eq!(app.get_message_edit_error(), "");
}

#[test]
fn reaction_counts_mine_and_full_unicode_dispatch_survive_canonical_refresh() {
    if child(
        "message_actions_ui_tests::reaction_counts_mine_and_full_unicode_dispatch_survive_canonical_refresh",
    ) {
        return;
    }
    let (window, app) = setup(1280, 800);
    crate::editor::bind(&app);
    let palette = app.get_reaction_choices();
    assert_eq!(palette.row_count(), 12);
    for supported in [
        "✨", "🌿", "💫", "👍", "❤️", "🎉", "😺", "🚀", "👋", "🔥", "😂", "👎",
    ] {
        assert!(
            palette.iter().any(|choice| choice.glyph == supported),
            "supported reaction {supported} missing from the picker"
        );
    }
    let user = uuid::Uuid::from_u128(1);
    let other = uuid::Uuid::from_u128(3);
    let scope = uuid::Uuid::from_u128(2);
    let mut message:orbitchat::network::models::Message=serde_json::from_value(serde_json::json!({"id":uuid::Uuid::from_u128(10),"author_id":user,"direct_conversation_id":scope,"content":"Persistent reactions","created_at":"2026-10-09T10:00:00Z","reactions":[{"emoji":"❤️","user_id":user},{"emoji":"❤️","user_id":other},{"emoji":"❤️","user_id":other}]})).unwrap();
    let mut state = orbitchat::application::Workspace {
        user: Some(orbitchat::network::models::User {
            id: user,
            ..Default::default()
        }),
        scope: Some(orbitchat::network::models::Scope::Conversation(scope)),
        messages: vec![message.clone()],
        ..Default::default()
    };
    crate::presentation::workspace(&app, &state);
    for _ in 0..4 {
        render(&window);
    }
    let reaction = app
        .get_messages()
        .row_data(0)
        .unwrap()
        .reactions
        .row_data(0)
        .unwrap();
    assert_eq!(reaction.emoji, "❤️");
    assert_eq!(reaction.count, 2);
    assert!(reaction.mine);
    let actions = Rc::new(RefCell::new(Vec::new()));
    let seen = actions.clone();
    app.on_message_action(move |id, action| {
        seen.borrow_mut().push((id.to_string(), action.to_string()))
    });
    for offset in (40..180).step_by(4) {
        click(
            &window,
            app.get_composer_x() + 16.,
            app.get_conversation_top() + offset as f32,
        );
    }
    assert!(
        actions
            .borrow()
            .iter()
            .any(|(_, action)| action == "reaction:❤️"),
        "reaction badge did not dispatch its full Unicode emoji"
    );
    snapshot(&window, "reaction-counts.png");
    message.reactions = vec![serde_json::json!({"emoji":"❤️","user_id":other})];
    state.messages = vec![message];
    crate::presentation::workspace(&app, &state);
    render(&window);
    let reaction = app
        .get_messages()
        .row_data(0)
        .unwrap()
        .reactions
        .row_data(0)
        .unwrap();
    assert_eq!(reaction.count, 1);
    assert!(!reaction.mine);
}

#[test]
fn attachment_download_and_error_remain_visible_when_preview_is_hidden() {
    if child(
        "message_actions_ui_tests::attachment_download_and_error_remain_visible_when_preview_is_hidden",
    ) {
        return;
    }
    let (window, app) = setup(1280, 800);
    app.set_messages(ModelRc::new(VecModel::from(vec![MessageRow {
        id: "attachment-message".into(),
        content: "Attachment fixture".into(),
        attachments: ModelRc::new(VecModel::from(vec![crate::AttachmentRow {
            id: "image-upload".into(),
            filename: "fixture.png".into(),
            content_type: "image/png".into(),
            kind: "image".into(),
            size: "24 KB".into(),
            ..Default::default()
        }])),
        ..Default::default()
    }])));
    let actions = Rc::new(RefCell::new(Vec::new()));
    let seen = actions.clone();
    let y = Rc::new(std::cell::Cell::new(0f32));
    let clicked_y = y.clone();
    let x = Rc::new(std::cell::Cell::new(0f32));
    let clicked_x = x.clone();
    app.on_media_action(move |action, id, title| {
        seen.borrow_mut().push((
            action.to_string(),
            id.to_string(),
            title.to_string(),
            clicked_x.get(),
            clicked_y.get(),
        ))
    });
    for _ in 0..4 {
        render(&window);
    }
    snapshot(&window, "attachment-preview.png");
    'find: for offset in (40..200).step_by(4) {
        let current = app.get_conversation_top() + offset as f32;
        y.set(current);
        for position in (400..app.get_conversation_right() as i32).step_by(12).rev() {
            x.set(position as f32);
            click(&window, position as f32, current);
            if actions
                .borrow()
                .iter()
                .any(|(action, _, _, _, _)| action == "download-attachment:image/png")
            {
                break 'find;
            }
        }
    }
    let download = actions
        .borrow()
        .iter()
        .find(|(action, _, _, _, _)| action == "download-attachment:image/png")
        .cloned()
        .expect("persistent Download button is missing");
    assert_eq!(
        (&download.1, &download.2),
        (&"image-upload".to_string(), &"fixture.png".to_string())
    );
    let initial_height = app.get_conversation_content_height();
    click(&window, download.3 - 110., download.4);
    render(&window);
    snapshot(&window, "attachment-hidden-preview.png");
    assert!(
        app.get_conversation_content_height() < initial_height - 120.,
        "Hide preview did not collapse the image body"
    );
    app.set_download_attachment_id("image-upload".into());
    app.set_download_status("Download interrupted".into());
    app.set_download_error("Synthetic network failure · retry Download".into());
    render(&window);
    snapshot(&window, "attachment-hidden-preview-error.png");
    let before = actions.borrow().len();
    click(&window, download.3, download.4);
    assert_eq!(
        actions.borrow().len(),
        before + 1,
        "Download vanished with the preview"
    );
}
