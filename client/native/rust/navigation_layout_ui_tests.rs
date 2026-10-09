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
