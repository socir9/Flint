//! Actual offscreen pointer, keyboard and popup regressions. No host devices.
use crate::{MessageRow, OrbitChat};
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, ModelRc, VecModel};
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
fn five_message_actions_fit_and_dispatch_without_scrolling() {
    if child("message_actions_ui_tests::five_message_actions_fit_and_dispatch_without_scrolling") {
        return;
    }
    let (window, app) = setup(640, 480);
    show_message_dialog(&app, &["Reply", "Pin", "React", "Edit", "Delete"]);
    app.set_message_menu_x(628.);
    app.set_message_menu_y(468.);
    let actions = Rc::new(RefCell::new(Vec::new()));
    let seen = actions.clone();
    app.on_dialog_action(move |action| seen.borrow_mut().push(action.to_string()));
    for _ in 0..4 {
        render(&window);
    }
    snapshot(&window, "message-actions-640x480.png");
    // The supplied design is 388px high; even at the minimum window size the
    // final Delete row must be visible and clickable above the bottom margin.
    for (index, expected) in ["Reply", "Pin", "React", "Edit", "Delete"]
        .iter()
        .enumerate()
    {
        click(&window, 440., 175. + index as f32 * 62.);
        assert_eq!(actions.borrow().last().map(String::as_str), Some(*expected));
    }
    assert_eq!(actions.borrow().len(), 5);
    // Text scaling must not turn this fixed action set into a scroll region.
    app.global::<crate::Theme>().set_scale(1.25);
    for _ in 0..4 {
        render(&window);
    }
    snapshot(&window, "message-actions-640x480-text125.png");
    actions.borrow_mut().clear();
    for (index, expected) in ["Reply", "Pin", "React", "Edit", "Delete"]
        .iter()
        .enumerate()
    {
        click(&window, 440., 175. + index as f32 * 62.);
        assert_eq!(actions.borrow().last().map(String::as_str), Some(*expected));
    }
    assert_eq!(actions.borrow().len(), 5);
    window.set_size(slint::PhysicalSize::new(1280, 800));
    app.set_message_menu_x(1268.);
    app.set_message_menu_y(788.);
    for _ in 0..4 {
        render(&window);
    }
    snapshot(&window, "message-actions-1280x800.png");
    window.dispatch_event(WindowEvent::PointerScrolled {
        position: slint::LogicalPosition::new(1080., 560.),
        delta_x: 0.,
        delta_y: -1000.,
    });
    actions.borrow_mut().clear();
    for (index, expected) in ["Reply", "Pin", "React", "Edit", "Delete"]
        .iter()
        .enumerate()
    {
        click(&window, 1080., 495. + index as f32 * 62.);
        assert_eq!(actions.borrow().last().map(String::as_str), Some(*expected));
    }
    assert_eq!(actions.borrow().len(), 5);
}

#[test]
fn message_menu_preserves_permissions_unpin_moderation_and_dismissal() {
    if child(
        "message_actions_ui_tests::message_menu_preserves_permissions_unpin_moderation_and_dismissal",
    ) {
        return;
    }
    let (window, app) = setup(640, 480);
    show_message_dialog(
        &app,
        &[
            "Reply",
            "Unpin",
            "React",
            "Delete as moderator",
            "Open fixture.png",
        ],
    );
    app.set_message_menu_x(628.);
    app.set_message_menu_y(468.);
    let actions = Rc::new(RefCell::new(Vec::new()));
    let seen = actions.clone();
    app.on_dialog_action(move |action| seen.borrow_mut().push(action.to_string()));
    let dismissed = Rc::new(RefCell::new(0));
    let closed = dismissed.clone();
    app.on_close_dialog(move || *closed.borrow_mut() += 1);
    for _ in 0..4 {
        render(&window);
    }

    key(&window, Key::Tab); // Close.
    key(&window, Key::Tab); // Reply.
    key(&window, "\n");
    assert_eq!(&*actions.borrow(), &["Reply"]);
    actions.borrow_mut().clear();
    click(&window, 440., 361.);
    assert!(
        actions.borrow().is_empty(),
        "Edit enabled for a different author"
    );
    click(&window, 440., 237.);
    assert_eq!(actions.borrow().last().unwrap(), "Unpin");
    click(&window, 440., 423.);
    assert_eq!(actions.borrow().last().unwrap(), "Delete as moderator");
    app.set_dialog_read_only(true);
    click(&window, 440., 175.);
    assert_eq!(
        actions.borrow().len(),
        2,
        "read-only dialog dispatched Reply"
    );
    app.set_dialog_read_only(false);
    app.set_dialog_busy(true);
    click(&window, 440., 175.);
    assert_eq!(actions.borrow().len(), 2, "busy dialog dispatched Reply");
    app.set_dialog_busy(false);
    // Escape is captured regardless of which action most recently held focus.
    key(&window, Key::Escape);
    assert_eq!(*dismissed.borrow(), 1);
    click(&window, 588., 116.);
    assert_eq!(*dismissed.borrow(), 2, "close icon did not dismiss menu");
    click(&window, 100., 120.);
    assert_eq!(*dismissed.borrow(), 3, "outside click did not dismiss menu");
}
