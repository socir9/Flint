//! Pointer/layout regressions in the actual offscreen Slint application.
use crate::{NavRow, OrbitChat};
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::{cell::RefCell, rc::Rc};

fn child(name: &str) -> bool {
    if std::env::var("ORBITCHAT_LAYOUT_CHILD").as_deref() == Ok(name) {
        return false;
    }
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture", "--test-threads=1"])
        .env("ORBITCHAT_LAYOUT_CHILD", name)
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
    for _ in 0..4 {
        slint::platform::update_timers_and_animations();
        window.take_snapshot().unwrap();
    }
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

fn setup() -> (Rc<MinimalSoftwareWindow>, OrbitChat) {
    let window = crate::headless::test_window().unwrap();
    let app = OrbitChat::new().unwrap();
    crate::headless::seed(&app);
    app.set_server_id("".into());
    app.show().unwrap();
    (window, app)
}

fn snapshot(window: &MinimalSoftwareWindow, name: &str) {
    let Some(directory) = std::env::var_os("ORBITCHAT_LAYOUT_ARTIFACT_DIR") else {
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
fn friends_open_only_from_explicit_button() {
    if child("navigation_layout_ui_tests::friends_open_only_from_explicit_button") {
        return;
    }
    let (window, app) = setup();
    app.set_scope_id("".into());
    app.set_friends(ModelRc::new(VecModel::from(vec![NavRow {
        id: "friend-fixture".into(),
        title: "Synthetic friend".into(),
        subtitle: "Friend".into(),
        initials: "SF".into(),
        ..Default::default()
    }])));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let captured = opened.clone();
    app.on_home_action(move |id| captured.borrow_mut().push(id.to_string()));
    window.set_size(slint::PhysicalSize::new(1280, 800));
    render(&window);
    snapshot(&window, "friends-1280.png");
    click(&window, 1210., 235.);
    assert_eq!(
        &*opened.borrow(),
        &["friend-fixture"],
        "Open must activate exactly once"
    );
    opened.borrow_mut().clear();
    for x in [380., 450., 750., 1100.] {
        click(&window, x, 235.);
        assert!(opened.borrow().is_empty(), "Friend row opened from x={x}");
    }
    click(&window, 1210., 235.);
    for text in [" ", "\n"] {
        window.dispatch_event(WindowEvent::KeyPressed { text: text.into() });
        window.dispatch_event(WindowEvent::KeyReleased { text: text.into() });
    }
    assert_eq!(opened.borrow().len(), 3, "Open retains keyboard activation");
    app.set_settings_open(true);
    render(&window);
    click(&window, 1210., 235.);
    assert_eq!(
        opened.borrow().len(),
        3,
        "Settings must block the background button"
    );
}

#[test]
fn settings_fill_window_and_close_at_right_edge_after_resize() {
    if child(
        "navigation_layout_ui_tests::settings_fill_window_and_close_at_right_edge_after_resize",
    ) {
        return;
    }
    let (window, app) = setup();
    let closed = Rc::new(std::cell::Cell::new(0));
    let captured = closed.clone();
    app.on_settings_close(move || captured.set(captured.get() + 1));
    app.set_settings_open(true);
    for (index, (width, height)) in [(1920, 1080), (1280, 800), (800, 600)]
        .into_iter()
        .enumerate()
    {
        window.set_size(slint::PhysicalSize::new(width, height));
        app.set_settings_section("voice".into());
        render(&window);
        snapshot(&window, &format!("settings-{width}.png"));
        click(&window, width as f32 - 40., 40.);
        assert_eq!(
            closed.get(),
            index + 1,
            "Settings close button must follow the right edge at {width}px"
        );
    }
}

#[test]
fn dm_reclaims_members_space_and_community_toggle_still_works() {
    if child(
        "navigation_layout_ui_tests::dm_reclaims_members_space_and_community_toggle_still_works",
    ) {
        return;
    }
    let (window, app) = setup();
    app.set_members_open(true);
    window.set_size(slint::PhysicalSize::new(1280, 800));
    render(&window);
    snapshot(&window, "dm-1280.png");
    assert!(
        (app.get_conversation_right() - 1280.).abs() < 2.,
        "DM keeps unused member space: {}",
        app.get_conversation_right()
    );
    app.set_server_id("community-fixture".into());
    render(&window);
    assert!(
        (app.get_conversation_right() - 1048.).abs() < 2.,
        "Community members must remain visible"
    );
    click(&window, 1224., 29.);
    render(&window);
    assert!(!app.get_members_open());
    assert!((app.get_conversation_right() - 1280.).abs() < 2.);
    click(&window, 1224., 29.);
    render(&window);
    assert!(app.get_members_open());
    app.set_server_id("".into());
    render(&window);
    assert!(
        (app.get_conversation_right() - 1280.).abs() < 2.,
        "Switching back to DM must hide community members"
    );
    let actions = Rc::new(RefCell::new(Vec::new()));
    let captured = actions.clone();
    app.on_action(move |action| captured.borrow_mut().push(action.to_string()));
    click(&window, 1228., 29.);
    assert_eq!(
        &*actions.borrow(),
        &["pins"],
        "Pins must occupy the former Members position in a DM"
    );
    assert!(
        app.get_members_open(),
        "DM header must not toggle community members preference"
    );
}

#[test]
fn keyboard_navigation_and_overlay_verification() {
    if child("navigation_layout_ui_tests::keyboard_navigation_and_overlay_verification") {
        return;
    }
    crate::headless::verify_ux().unwrap();
}

#[test]
fn friend_search_is_inline_and_navigation_remains_available() {
    if child("navigation_layout_ui_tests::friend_search_is_inline_and_navigation_remains_available")
    {
        return;
    }
    let (window, app) = setup();
    let actions = Rc::new(RefCell::new(Vec::new()));
    let seen = actions.clone();
    app.on_action(move |action| seen.borrow_mut().push(action.to_string()));
    for (width, height) in [(1280, 800), (800, 600), (640, 480)] {
        window.set_size(slint::PhysicalSize::new(width, height));
        crate::presentation::dialog(
            &app,
            orbitchat::application::Dialog {
                title: "Add friend".into(),
                kind: "user-search".into(),
                field_label: "Username or display name".into(),
                ..Default::default()
            },
        );
        render(&window);
        assert!(app.get_friends_page());
        window.dispatch_event(WindowEvent::KeyPressed {
            text: "alex".into(),
        });
        window.dispatch_event(WindowEvent::KeyReleased {
            text: "alex".into(),
        });
        assert_eq!(
            app.get_field_value(),
            "alex",
            "Inline search must retain native input at {width}px"
        );
        snapshot(&window, &format!("inline-add-friend-{width}.png"));
        actions.borrow_mut().clear();
        // At normal widths the sidebar remains clickable. Narrow windows use
        // the page's own Friends tab, without a backdrop intercepting clicks.
        if width > 760 {
            click(&window, 125., 90.);
        } else {
            click(&window, 206., 36.);
        }
        assert_eq!(
            actions.borrow().last().map(String::as_str),
            Some("friends"),
            "Navigation is blocked at {width}px"
        );
    }
}

#[test]
fn requests_offer_actions_in_the_page_and_label_outgoing_rows() {
    if child(
        "navigation_layout_ui_tests::requests_offer_actions_in_the_page_and_label_outgoing_rows",
    ) {
        return;
    }
    use slint::Model;
    let (window, app) = setup();
    let incoming = uuid::Uuid::from_u128(100);
    let outgoing = uuid::Uuid::from_u128(101);
    let actions = Rc::new(RefCell::new(Vec::new()));
    let seen = actions.clone();
    app.on_request_action(move |id, action| {
        seen.borrow_mut().push((id.to_string(), action.to_string()))
    });
    for (width, height) in [(1280, 800), (800, 600), (640, 480)] {
        window.set_size(slint::PhysicalSize::new(width, height));
        crate::presentation::dialog(
            &app,
            orbitchat::application::Dialog {
                title: "Friend requests".into(),
                kind: "requests".into(),
                rows: vec![
                    serde_json::json!({"id": incoming, "user": {"display_name": "Incoming fixture"}, "direction": "incoming", "state": "pending"}),
                    serde_json::json!({"id": outgoing, "user": {"display_name": "Outgoing fixture"}, "direction": "outgoing", "state": "pending"}),
                ],
                ..Default::default()
            },
        );
        render(&window);
        assert!(app.get_friends_page());
        assert!(app.get_dialog_rows().row_data(0).unwrap().incoming_request);
        assert!(!app.get_dialog_rows().row_data(1).unwrap().incoming_request);
        assert_eq!(
            app.get_dialog_rows().row_data(1).unwrap().subtitle,
            "Outgoing · pending"
        );
        snapshot(&window, &format!("inline-requests-{width}.png"));
        actions.borrow_mut().clear();
        // Exercise actual hit targets across the list. The outgoing row must
        // never dispatch recipient-only actions, irrespective of window size.
        for y in (185..430).step_by(8) {
            for x in ((if width > 1050 {
                351
            } else if width > 760 {
                307
            } else {
                95
            })..width - 24)
                .step_by(18)
            {
                click(&window, x as f32, y as f32);
            }
        }
        assert!(
            actions
                .borrow()
                .iter()
                .any(|(_, action)| action == "Accept"),
            "Accept missing at {width}px"
        );
        assert!(
            actions
                .borrow()
                .iter()
                .any(|(_, action)| action == "Decline"),
            "Decline missing at {width}px"
        );
        assert!(
            actions
                .borrow()
                .iter()
                .all(|(id, _)| id == &incoming.to_string()),
            "Outgoing request offered an action"
        );
        assert_eq!(
            app.get_dialog_kind(),
            "requests",
            "An inline action opened a detail popup"
        );
    }
}

#[test]
fn reaction_list_is_inline_and_dispatches_the_selected_unicode() {
    if child(
        "navigation_layout_ui_tests::reaction_list_is_inline_and_dispatches_the_selected_unicode",
    ) {
        return;
    }
    use slint::Model;
    let (window, app) = setup();
    crate::editor::bind(&app);
    let weak = app.as_weak();
    app.on_close_dialog(move || weak.upgrade().unwrap().set_dialog_title("".into()));
    let id = uuid::Uuid::from_u128(102);
    let actions = Rc::new(RefCell::new(Vec::new()));
    let seen = actions.clone();
    app.on_message_action(move |id, action| {
        seen.borrow_mut().push((id.to_string(), action.to_string()))
    });
    for (width, height) in [(1280, 800), (800, 600), (640, 480)] {
        window.set_size(slint::PhysicalSize::new(width, height));
        crate::presentation::dialog(
            &app,
            orbitchat::application::Dialog {
                title: "Add reaction".into(),
                kind: "react-message".into(),
                rows: vec![serde_json::json!({"id":id})],
                ..Default::default()
            },
        );
        render(&window);
        snapshot(&window, &format!("inline-reactions-{width}.png"));
        assert!(app.get_reaction_panel_visible());
        actions.borrow_mut().clear();
        let left = if width > 1050 {
            323.
        } else if width > 760 {
            291.
        } else {
            75.
        };
        assert!(
            !app.get_reaction_list_open(),
            "The compact strip should open first"
        );
        click(&window, left + 316., 87.);
        assert_eq!(
            app.get_reaction_offset(),
            1,
            "Next must reveal more recent choices"
        );
        window.dispatch_event(WindowEvent::KeyPressed { text: "\n".into() });
        window.dispatch_event(WindowEvent::KeyReleased { text: "\n".into() });
        assert_eq!(app.get_reaction_offset(), 2, "Keyboard must activate Next");
        click(&window, left + 24., 87.);
        assert_eq!(app.get_reaction_offset(), 1, "Previous must move left");
        click(&window, left + 80., 87.);
        assert_eq!(
            actions.borrow().as_slice(),
            &[(
                id.to_string(),
                format!(
                    "reaction:{}",
                    app.get_recent_reaction_choices().row_data(1).unwrap().glyph
                )
            )],
            "Actual reaction list click at {width}px must preserve the glyph"
        );
        assert!(!app.get_reaction_panel_visible());
        crate::presentation::dialog(
            &app,
            orbitchat::application::Dialog {
                title: "Add reaction".into(),
                kind: "react-message".into(),
                rows: vec![serde_json::json!({"id":id})],
                ..Default::default()
            },
        );
        render(&window);
        click(&window, left + 369., 87.);
        assert!(
            app.get_reaction_list_open(),
            "Plus must open all available reactions"
        );
        snapshot(&window, &format!("all-reactions-{width}.png"));
        actions.borrow_mut().clear();
        click(&window, left + 80., 181.);
        assert_eq!(
            actions.borrow().as_slice(),
            &[(
                id.to_string(),
                format!(
                    "reaction:{}",
                    app.get_reaction_choices().row_data(0).unwrap().glyph
                )
            )]
        );
        crate::presentation::dialog(
            &app,
            orbitchat::application::Dialog {
                title: "Add reaction".into(),
                kind: "react-message".into(),
                rows: vec![serde_json::json!({"id":id})],
                ..Default::default()
            },
        );
        render(&window);
        window.dispatch_event(WindowEvent::KeyPressed {
            text: slint::platform::Key::Escape.into(),
        });
        window.dispatch_event(WindowEvent::KeyReleased {
            text: slint::platform::Key::Escape.into(),
        });
        assert!(
            !app.get_reaction_panel_visible(),
            "Escape must close the inline reaction list"
        );
        let navigated = Rc::new(RefCell::new(Vec::new()));
        let seen = navigated.clone();
        app.on_action(move |action| seen.borrow_mut().push(action.to_string()));
        if width > 760 {
            click(&window, 125., 90.);
            assert_eq!(
                navigated.borrow().last().map(String::as_str),
                Some("friends")
            );
        }
    }
}

#[test]
fn recent_reactions_persist_per_account_and_reset_when_switching_accounts() {
    if child(
        "navigation_layout_ui_tests::recent_reactions_persist_per_account_and_reset_when_switching_accounts",
    ) {
        return;
    }
    use slint::Model;
    let (_window, app) = setup();
    let directory = tempfile::tempdir().unwrap();
    let writer =
        crate::settings::bind_with_path(&app, directory.path().join("preferences.json")).unwrap();
    let alice = uuid::Uuid::from_u128(201).to_string();
    let bob = uuid::Uuid::from_u128(202).to_string();
    app.invoke_preference_account(alice.clone().into());
    assert_eq!(
        app.get_recent_reaction_choices().row_data(0).unwrap().glyph,
        "👍"
    );
    app.invoke_record_reaction("❤️".into());
    app.invoke_record_reaction("😂".into());
    assert_eq!(
        app.get_recent_reaction_choices().row_data(0).unwrap().glyph,
        "😂"
    );
    assert_eq!(
        app.get_recent_reaction_choices().row_data(1).unwrap().glyph,
        "❤️"
    );
    app.invoke_preference_account(bob.clone().into());
    assert_eq!(
        app.get_recent_reaction_choices().row_data(0).unwrap().glyph,
        "👍"
    );
    app.invoke_record_reaction("🔥".into());
    app.invoke_preference_account(alice.clone().into());
    assert_eq!(
        app.get_recent_reaction_choices().row_data(0).unwrap().glyph,
        "😂"
    );
    assert_eq!(app.get_recent_reaction_choices().row_count(), 12);
    drop(writer);
    assert_eq!(
        orbitchat::preferences::Preferences::load(
            &directory.path().join(format!("preferences-{alice}.json"))
        )
        .unwrap()
        .recent_reactions,
        ["😂", "❤️"]
    );
    assert_eq!(
        orbitchat::preferences::Preferences::load(
            &directory.path().join(format!("preferences-{bob}.json"))
        )
        .unwrap()
        .recent_reactions,
        ["🔥"]
    );
}
