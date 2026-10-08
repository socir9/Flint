//! Real offscreen controls and timeline regressions. No physical peripherals.
use super::*;
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{PointerEventButton, WindowEvent};

fn child(name: &str) -> bool {
    if std::env::var("ORBITCHAT_UI019_CHILD").as_deref() == Ok(name) {
        return false;
    }
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture", "--test-threads=1"])
        .env("ORBITCHAT_UI019_CHILD", name)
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

#[test]
fn message_text_supports_selection_and_cannot_be_edited() {
    if child("presentation::ui019_tests::message_text_supports_selection_and_cannot_be_edited") {
        return;
    }
    let window = crate::headless::test_window().unwrap();
    let app = crate::MessageSelectionProbe::new().unwrap();
    app.show().unwrap();
    window.set_size(slint::PhysicalSize::new(420, 100));
    render(&window);
    click(&window, 80., 12.);
    window.dispatch_event(WindowEvent::KeyPressed {
        text: slint::platform::Key::Control.into(),
    });
    key(&window, "a");
    window.dispatch_event(WindowEvent::KeyReleased {
        text: slint::platform::Key::Control.into(),
    });
    render(&window);
    assert_ne!(
        app.get_cursor(),
        app.get_anchor(),
        "Ctrl+A did not select the focused message"
    );
    assert_eq!(
        (app.get_cursor() - app.get_anchor()).unsigned_abs() as usize,
        app.get_content().len()
    );
    key(&window, "changed");
    assert_eq!(app.get_content(), "Select this message without editing it.");
}

#[test]
fn playback_refresh_and_append_preserve_upward_scroll_and_row_identity() {
    if child(
        "presentation::ui019_tests::playback_refresh_and_append_preserve_upward_scroll_and_row_identity",
    ) {
        return;
    }
    let window = crate::headless::test_window().unwrap();
    let app = OrbitChat::new().unwrap();
    crate::headless::seed(&app);
    app.set_scope_id("fixture-room".into());
    let rows = |count: usize| {
        (0..count)
            .map(|index| MessageRow {
                id: format!("message-{index}").into(),
                author: "Synthetic".into(),
                content: format!("History {index}\nSecond line\nThird line").into(),
                attachments: if index == 59 {
                    ModelRc::new(VecModel::from(vec![AttachmentRow {
                        id: "video".into(),
                        kind: "video".into(),
                        content_type: "video/mp4".into(),
                        filename: "Synthetic.mp4".into(),
                        ..Default::default()
                    }]))
                } else {
                    Default::default()
                },
                ..Default::default()
            })
            .collect::<Vec<_>>()
    };
    sync_message_rows(&app, rows(60), true);
    let model = app.get_messages();
    app.show().unwrap();
    window.set_size(slint::PhysicalSize::new(1280, 900));
    for _ in 0..8 {
        render(&window);
    }
    app.invoke_scroll_to_bottom();
    render(&window);
    let bottom = app.get_conversation_scroll_y();
    window.dispatch_event(WindowEvent::PointerScrolled {
        position: slint::LogicalPosition::new(
            app.get_conversation_right() - 80.,
            app.get_conversation_top() + 70.,
        ),
        delta_x: 0.,
        delta_y: 300.,
    });
    for _ in 0..4 {
        render(&window);
    }
    let reading = app.get_conversation_scroll_y();
    assert!(reading > bottom + 30.);
    assert!(!app.get_conversation_follows_tail());
    for frame in 0..20 {
        sync_message_rows(&app, rows(60), false);
        app.set_media_open(true);
        app.set_media_inline(true);
        app.set_media_attachment_id("video".into());
        app.set_media_state("playing".into());
        app.set_media_position(frame as f32 * 33.);
        // Portrait/landscape changes must not change timeline geometry.
        let (w, h) = if frame % 2 == 0 { (16, 9) } else { (9, 16) };
        app.set_media_image(slint::Image::from_rgba8(slint::SharedPixelBuffer::new(
            w, h,
        )));
        render(&window);
    }
    assert_eq!(
        app.get_messages(),
        model,
        "unrelated refresh replaced the timeline model"
    );
    assert!(!app.get_conversation_follows_tail());
    assert!(
        (app.get_conversation_scroll_y() - reading).abs() < 3.,
        "video ticks moved the reading position"
    );
    sync_message_rows(&app, rows(61), false);
    for _ in 0..8 {
        render(&window);
    }
    assert!(!app.get_conversation_follows_tail());
    assert!(
        app.get_conversation_scroll_y() >= reading - 3.,
        "new message snapped history to the tail"
    );
}

#[test]
fn call_panel_is_scoped_and_inactive_calls_disappear() {
    if child("presentation::ui019_tests::call_panel_is_scoped_and_inactive_calls_disappear") {
        return;
    }
    let _window = crate::headless::test_window().unwrap();
    let app = OrbitChat::new().unwrap();
    app.set_scope_id("".into());
    app.set_direct_call_active(true);
    app.set_direct_call_scope_id("room".into());
    assert!(!app.get_call_panel_visible());
    assert!(app.get_compact_call_visible());
    app.set_scope_id("room".into());
    assert!(app.get_call_panel_visible());
    assert!(!app.get_compact_call_visible());
    app.set_direct_call_active(false);
    app.set_call_status("idle".into());
    assert!(!app.get_call_panel_visible());
    assert!(!app.get_compact_call_visible());
}

#[test]
fn composer_shift_enter_preserves_newline_and_enter_sends_once() {
    if child(
        "presentation::ui019_tests::composer_shift_enter_preserves_newline_and_enter_sends_once",
    ) {
        return;
    }
    let window = crate::headless::test_window().unwrap();
    let app = OrbitChat::new().unwrap();
    crate::headless::seed(&app);
    app.set_can_send(true);
    app.set_can_submit(true);
    app.set_busy(false);
    app.set_draft("".into());
    let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let captured = sent.clone();
    app.on_send(move |value| captured.borrow_mut().push(value.to_string()));
    app.show().unwrap();
    window.set_size(slint::PhysicalSize::new(1280, 900));
    for _ in 0..4 {
        render(&window);
    }
    click(
        &window,
        app.get_composer_x() + 30.,
        app.get_composer_y() + 20.,
    );
    key(&window, "First line");
    window.dispatch_event(WindowEvent::KeyPressed {
        text: slint::platform::Key::Shift.into(),
    });
    key(&window, "\n");
    window.dispatch_event(WindowEvent::KeyReleased {
        text: slint::platform::Key::Shift.into(),
    });
    key(&window, "Second line");
    assert!(sent.borrow().is_empty());
    assert_eq!(app.get_draft(), "First line\nSecond line");
    key(&window, "\n");
    assert_eq!(&*sent.borrow(), &["First line\nSecond line"]);
    app.set_draft((0..30).map(|_| "A line\n").collect::<String>().into());
    render(&window);
    assert!(
        app.get_composer_height() <= 176.,
        "composer grew over its bounded height"
    );
}

#[test]
fn search_replies_cannot_erase_newer_input_or_reopen_dismissed_dialog() {
    if child(
        "presentation::ui019_tests::search_replies_cannot_erase_newer_input_or_reopen_dismissed_dialog",
    ) {
        return;
    }
    let _window = crate::headless::test_window().unwrap();
    let app = OrbitChat::new().unwrap();
    let reply = || Dialog {
        title: "Add friend".into(),
        kind: "user-search".into(),
        field: "old".into(),
        preserve_fields: true,
        rows: vec![serde_json::json!({"id":Uuid::nil(),"display_name":"Old result"})],
        ..Default::default()
    };
    app.set_dialog_title("Add friend".into());
    app.set_dialog_kind("user-search".into());
    app.set_field_value("new".into());
    dialog(&app, reply());
    assert_eq!(app.get_field_value(), "new");
    assert_eq!(app.get_dialog_rows().row_count(), 0);
    app.set_dialog_title("".into());
    app.set_field_value("old".into());
    dialog(&app, reply());
    assert_eq!(app.get_dialog_title(), "");
}

#[test]
fn malware_scan_labels_never_promote_unknown_or_unscanned_files_to_clean() {
    assert_eq!(attachment_scan_notice("clean"), "");
    for status in ["", "unknown", "not_scanned", "not_scanned_size", "pending"] {
        assert!(!attachment_scan_notice(status).is_empty());
    }
    assert!(attachment_scan_notice("not_scanned_size").contains("supported size"));
}
