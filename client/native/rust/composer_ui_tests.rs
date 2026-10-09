//! Real offscreen Slint input regressions. The software window never opens a GUI.
use crate::OrbitChat;
use slint::ComponentHandle;
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use std::{cell::RefCell, rc::Rc};

fn child(name: &str) -> bool {
    if std::env::var("ORBITCHAT_COMPOSER_CHILD").as_deref() == Ok(name) {
        return false;
    }
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture", "--test-threads=1"])
        .env("ORBITCHAT_COMPOSER_CHILD", name)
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

fn setup() -> (Rc<MinimalSoftwareWindow>, OrbitChat) {
    let window = crate::headless::test_window().unwrap();
    let app = OrbitChat::new().unwrap();
    crate::headless::seed(&app);
    app.set_scope_id("fixture-conversation".into());
    app.set_members_open(false);
    app.show().unwrap();
    window.dispatch_event(WindowEvent::WindowActiveChanged(true));
    window.set_size(slint::PhysicalSize::new(1280, 800));
    for _ in 0..4 {
        render(&window);
    }
    click(
        &window,
        app.get_composer_x() + 20.,
        app.get_composer_y() + 20.,
    );
    (window, app)
}

fn state(draft: &str) -> orbitchat::application::Workspace {
    orbitchat::application::Workspace {
        user: Some(orbitchat::network::models::User {
            id: uuid::Uuid::from_u128(1),
            ..Default::default()
        }),
        scope: Some(orbitchat::network::models::Scope::Conversation(
            uuid::Uuid::from_u128(2),
        )),
        draft: draft.into(),
        ..Default::default()
    }
}

#[test]
fn sending_does_not_disable_the_focused_editor_or_drop_the_next_key() {
    if child("composer_ui_tests::sending_does_not_disable_the_focused_editor_or_drop_the_next_key")
    {
        return;
    }
    let (window, app) = setup();
    let sent = Rc::new(RefCell::new(Vec::new()));
    let observed = sent.clone();
    let weak = app.as_weak();
    app.on_send(move |value| {
        observed.borrow_mut().push(value.to_string());
        weak.upgrade().unwrap().set_busy(true);
    });
    key(&window, "First message");
    key(&window, "\n");
    render(&window);
    key(&window, " next draft");
    assert_eq!(&*sent.borrow(), &["First message"]);
    assert_eq!(
        app.get_draft(),
        "First message next draft",
        "the first key after Send was dropped"
    );
    key(&window, "\n");
    assert_eq!(
        sent.borrow().len(),
        1,
        "an in-flight send allowed duplicate submission"
    );
    app.set_busy(false);
    key(&window, "!");
    assert_eq!(app.get_draft(), "First message next draft!");
    // Shift+Enter remains a newline after a send round trip.
    window.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Shift.into(),
    });
    key(&window, "\n");
    window.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Shift.into(),
    });
    assert_eq!(app.get_draft(), "First message next draft!\n");
}

#[test]
fn delayed_send_snapshot_preserves_new_input_and_failure_preserves_the_original() {
    if child(
        "composer_ui_tests::delayed_send_snapshot_preserves_new_input_and_failure_preserves_the_original",
    ) {
        return;
    }
    let (window, app) = setup();
    let mut snapshot = state("Original");
    crate::presentation::workspace(&app, &snapshot);
    render(&window);
    app.invoke_focus_composer();
    key(&window, Key::End);
    key(&window, " next");
    snapshot.busy = true;
    crate::presentation::workspace(&app, &snapshot);
    assert_eq!(
        app.get_draft(),
        "Original next",
        "pending workspace overwrote local input"
    );
    snapshot.busy = false;
    snapshot.draft.clear();
    crate::presentation::workspace(&app, &snapshot);
    assert_eq!(
        app.get_draft(),
        "Original next",
        "successful old send discarded the newer input"
    );
    snapshot.draft = "Original next".into();
    crate::presentation::workspace(&app, &snapshot);
    snapshot.error = "Synthetic send failed".into();
    crate::presentation::workspace(&app, &snapshot);
    assert_eq!(app.get_draft(), "Original next");
    key(&window, "!");
    assert_eq!(app.get_draft(), "Original next!");
    // Switching destinations restores the new draft; an old completion cannot
    // copy the earlier destination's unsent text into it.
    snapshot.scope = Some(orbitchat::network::models::Scope::Conversation(
        uuid::Uuid::from_u128(3),
    ));
    snapshot.draft = "Different conversation".into();
    crate::presentation::workspace(&app, &snapshot);
    assert_eq!(app.get_draft(), "Different conversation");
}

#[test]
fn send_button_restores_focus_immediately_and_completion_respects_later_navigation() {
    if child(
        "composer_ui_tests::send_button_restores_focus_immediately_and_completion_respects_later_navigation",
    ) {
        return;
    }
    let (window, app) = setup();
    let mut snapshot = state("Send by pointer");
    crate::presentation::workspace(&app, &snapshot);
    for _ in 0..3 {
        render(&window);
    }
    let sent = Rc::new(RefCell::new(Vec::new()));
    let observed = sent.clone();
    let weak = app.as_weak();
    app.on_send(move |value| {
        observed.borrow_mut().push(value.to_string());
        weak.upgrade().unwrap().set_busy(true);
    });
    click(
        &window,
        app.get_conversation_right() - 55.,
        app.get_composer_y() + 20.,
    );
    render(&window);
    assert_eq!(&*sent.borrow(), &["Send by pointer"]);
    snapshot.draft.clear();
    crate::presentation::workspace(&app, &snapshot);
    assert_eq!(app.get_draft(), "");
    key(&window, "Second");
    assert_eq!(
        app.get_draft(),
        "Second",
        "success required another click before typing"
    );
    snapshot.draft = "Second".into();
    crate::presentation::workspace(&app, &snapshot);
    // A deliberate click on another control before completion must win.
    click(&window, 30., 764.);
    assert!(!app.get_composer_editing());
    snapshot.busy = false;
    snapshot.draft.clear();
    crate::presentation::workspace(&app, &snapshot);
    key(&window, "Must not steal focus");
    assert_eq!(app.get_draft(), "");
    assert!(!app.get_composer_editing());
}

#[test]
fn successful_delayed_ack_removes_the_sent_prefix_and_next_enter_sends_only_new_text() {
    if child(
        "composer_ui_tests::successful_delayed_ack_removes_the_sent_prefix_and_next_enter_sends_only_new_text",
    ) {
        return;
    }
    let (window, app) = setup();
    let mut snapshot = state("First");
    crate::presentation::workspace(&app, &snapshot);
    render(&window);
    app.invoke_focus_composer();
    key(&window, Key::End);
    let sent = Rc::new(RefCell::new(Vec::new()));
    let seen = sent.clone();
    let weak = app.as_weak();
    app.on_send(move |content| {
        seen.borrow_mut().push(content.to_string());
        weak.upgrade().unwrap().set_busy(true);
    });
    key(&window, "\n");
    key(&window, "next");
    assert_eq!(app.get_draft(), "Firstnext");
    assert_eq!(&*sent.borrow(), &["First"]);
    crate::presentation::sent(
        &app,
        uuid::Uuid::from_u128(1),
        0,
        snapshot.scope.unwrap(),
        "First",
    );
    assert_eq!(
        app.get_draft(),
        "next",
        "successful ACK left already-sent text in the next draft"
    );
    snapshot.draft.clear();
    crate::presentation::workspace(&app, &snapshot);
    assert_eq!(app.get_draft(), "next");
    key(&window, "\n");
    assert_eq!(
        &*sent.borrow(),
        &["First", "next"],
        "second Enter duplicated the first message"
    );
    snapshot.scope = Some(orbitchat::network::models::Scope::Conversation(
        uuid::Uuid::from_u128(3),
    ));
    snapshot.draft = "Another conversation".into();
    crate::presentation::workspace(&app, &snapshot);
    crate::presentation::sent(
        &app,
        uuid::Uuid::from_u128(1),
        0,
        orbitchat::network::models::Scope::Conversation(uuid::Uuid::from_u128(2)),
        "Another",
    );
    assert_eq!(
        app.get_draft(),
        "Another conversation",
        "stale ACK stripped another destination's draft"
    );
}
