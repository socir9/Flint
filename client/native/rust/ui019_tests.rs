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

fn polish012_snapshot(window: &MinimalSoftwareWindow, name: &str) {
    let Some(directory) = std::env::var_os("ORBITCHAT_POLISH_ARTIFACT_DIR") else {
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

#[test]
fn revealed_first_grouped_message_stays_visible_across_viewport_resize() {
    const NAME: &str = "presentation::ui019_tests::revealed_first_grouped_message_stays_visible_across_viewport_resize";
    if child(NAME) {
        return;
    }
    let window = crate::headless::test_window().unwrap();
    let app = OrbitChat::new().unwrap();
    let scope = Uuid::from_u128(90);
    let author = Uuid::from_u128(1);
    let target = Uuid::from_u128(100);
    let mut state = Workspace {
        epoch: 1,
        user: Some(
            serde_json::from_value(
                serde_json::json!({"id":author,"username":"fixture","display_name":"Fixture"}),
            )
            .unwrap(),
        ),
        scope: Some(Scope::Conversation(scope)),
        history_focus: Some(target),
        ..Default::default()
    };
    state.messages=(0..13).map(|i|serde_json::from_value(serde_json::json!({"id":Uuid::from_u128(100+i),"author_id":author,"direct_conversation_id":scope,"content":format!("Grouped history {i}"),"created_at":format!("2026-10-09T08:00:{i:02}Z")})).unwrap()).collect();
    workspace(&app, &state);
    app.show().unwrap();
    app.invoke_reveal_history_target();
    for (width, height) in [(1920, 1080), (800, 600), (1280, 800)] {
        window.set_size(slint::PhysicalSize::new(width, height));
        for _ in 0..10 {
            render(&window);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(app.get_messages().row_count(), 13);
        assert_eq!(app.get_history_target_id(), target.to_string());
        assert!(
            app.get_history_target_top() >= app.get_conversation_top() - 1.
                && app.get_history_target_top()
                    < app.get_conversation_top() + app.get_conversation_visible_height(),
            "Revealed first grouped row was lost after resize to {width}x{height}: target {}, viewport {}+{}",
            app.get_history_target_top(),
            app.get_conversation_top(),
            app.get_conversation_visible_height()
        );
    }
}

#[test]
fn pin013_back_to_latest_follows_new_message_after_delayed_ack() {
    const NAME: &str =
        "presentation::ui019_tests::pin013_back_to_latest_follows_new_message_after_delayed_ack";
    if child(NAME) {
        return;
    }
    let window = crate::headless::test_window().unwrap();
    let app = OrbitChat::new().unwrap();
    let scope = Uuid::from_u128(90);
    let author = Uuid::from_u128(1);
    let target = Uuid::from_u128(100);
    let mut state = Workspace {
        epoch: 1,
        user: Some(
            serde_json::from_value(serde_json::json!({
                "id":author,"username":"fixture","display_name":"Fixture"
            }))
            .unwrap(),
        ),
        scope: Some(Scope::Conversation(scope)),
        ..Default::default()
    };
    state.messages = (0..32)
        .map(|i| {
            serde_json::from_value(serde_json::json!({
        "id":Uuid::from_u128(100+i),"author_id":author,"direct_conversation_id":scope,
        "content":format!("Pin history {i}"),"created_at":format!("2026-10-09T08:00:{i:02}Z")
    })).unwrap()
        })
        .collect();
    workspace(&app, &state);
    app.show().unwrap();
    window.set_size(slint::PhysicalSize::new(1280, 800));
    for _ in 0..4 {
        render(&window);
    }
    state.history_focus = Some(target);
    workspace(&app, &state);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        render(&window);
        if app.get_history_target_id() == target.to_string()
            && app.get_history_target_top() >= app.get_conversation_top() - 1.
            && app.get_history_target_top()
                < app.get_conversation_top() + app.get_conversation_visible_height() - 20.
        {
            break;
        }
        assert!(
            std::time::Instant::now() < until,
            "Fixture pin did not become visible"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let requested = std::rc::Rc::new(std::cell::Cell::new(false));
    let seen = requested.clone();
    app.on_action(move |action| {
        if action == "latest-messages" {
            seen.set(true);
        }
    });
    // Click the real Back to latest button; its controller ACK is held until
    // the UI has processed its immediate scroll-to-bottom and geometry changes.
    click(
        &window,
        app.get_composer_x() + 30.,
        app.get_conversation_top() - 24.,
    );
    assert!(
        requested.get(),
        "Back to latest pointer missed its real control"
    );
    for _ in 0..10 {
        render(&window);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    state.history_focus = None;
    workspace(&app, &state);
    for _ in 0..4 {
        render(&window);
    }
    let previous_bottom = app.get_conversation_scroll_y();
    state.messages.push(
        serde_json::from_value(serde_json::json!({
            "id":Uuid::from_u128(132),"author_id":author,"direct_conversation_id":scope,
            "content":"New message after delayed latest ACK","created_at":"2026-10-09T08:00:32Z"
        }))
        .unwrap(),
    );
    workspace(&app, &state);
    for _ in 0..8 {
        render(&window);
    }
    let gap = app.get_conversation_content_height() + app.get_conversation_scroll_y()
        - app.get_conversation_visible_height();
    assert!(
        app.get_conversation_scroll_y() < previous_bottom - 20. && gap <= 24.,
        "Delayed latest ACK left the new message below the viewport: scroll {}, old {}, gap {}",
        app.get_conversation_scroll_y(),
        previous_bottom,
        gap
    );
    assert!(app.get_conversation_follows_tail());
}

#[test]
fn pin013_manual_scroll_survives_composer_and_window_resize() {
    const NAME: &str =
        "presentation::ui019_tests::pin013_manual_scroll_survives_composer_and_window_resize";
    if child(NAME) {
        return;
    }
    let window = crate::headless::test_window().unwrap();
    let app = OrbitChat::new().unwrap();
    let scope = Uuid::from_u128(90);
    let author = Uuid::from_u128(1);
    let target = Uuid::from_u128(100);
    let mut state = Workspace {
        epoch: 1,
        user: Some(
            serde_json::from_value(serde_json::json!({
                "id":author,"username":"fixture","display_name":"Fixture"
            }))
            .unwrap(),
        ),
        scope: Some(Scope::Conversation(scope)),
        ..Default::default()
    };
    state.messages = (0..40)
        .map(|i| {
            serde_json::from_value(serde_json::json!({
        "id":Uuid::from_u128(100+i),"author_id":author,"direct_conversation_id":scope,
        "content":format!("Manual pin history {i}"),"created_at":format!("2026-10-09T08:00:{i:02}Z")
    })).unwrap()
        })
        .collect();
    workspace(&app, &state);
    app.show().unwrap();
    window.set_size(slint::PhysicalSize::new(1280, 800));
    for _ in 0..4 {
        render(&window);
    }
    state.history_focus = Some(target);
    workspace(&app, &state);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        render(&window);
        if app.get_history_target_id() == target.to_string()
            && app.get_history_target_top() >= app.get_conversation_top() - 1.
            && app.get_history_target_top()
                < app.get_conversation_top() + app.get_conversation_visible_height() - 20.
        {
            break;
        }
        assert!(
            std::time::Instant::now() < until,
            "Fixture pin did not become visible"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    window.dispatch_event(WindowEvent::PointerScrolled {
        position: slint::LogicalPosition::new(
            app.get_conversation_right() - 80.,
            app.get_conversation_top() + 60.,
        ),
        delta_x: 0.,
        delta_y: -420.,
    });
    // Fluent's actual wheel animation lasts180ms; settle its user input before
    // changing unrelated viewport geometry.
    for _ in 0..12 {
        render(&window);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let reading = app.get_conversation_scroll_y();
    assert!(
        reading < -100.,
        "Real wheel input did not leave the revealed pin"
    );
    assert!(!app.get_conversation_follows_tail());
    let composer_height = app.get_composer_height();
    click(
        &window,
        app.get_composer_x() + 24.,
        app.get_composer_y() + 20.,
    );
    key(&window, "Draft line 0");
    for line in 1..8 {
        window.dispatch_event(WindowEvent::KeyPressed {
            text: slint::platform::Key::Shift.into(),
        });
        key(&window, "\n");
        window.dispatch_event(WindowEvent::KeyReleased {
            text: slint::platform::Key::Shift.into(),
        });
        key(&window, format!("Draft line {line}"));
    }
    for _ in 0..10 {
        render(&window);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(
        app.get_composer_height() > composer_height + 30.,
        "Real multiline input did not resize the composer"
    );
    assert!(
        (app.get_conversation_scroll_y() - reading).abs() < 3.,
        "Composer growth re-revealed an old pin after explicit wheel input: {} vs {}",
        app.get_conversation_scroll_y(),
        reading
    );
    window.set_size(slint::PhysicalSize::new(1280, 740));
    for _ in 0..10 {
        render(&window);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(
        (app.get_conversation_scroll_y() - reading).abs() < 3.,
        "Window resize undid explicit wheel input: {} vs {}",
        app.get_conversation_scroll_y(),
        reading
    );
    assert!(!app.get_conversation_follows_tail());
}

#[test]
fn polish012_reveal_preserves_the_complete_loaded_timeline() {
    if child("presentation::ui019_tests::polish012_reveal_preserves_the_complete_loaded_timeline") {
        return;
    }
    let window = crate::headless::test_window().unwrap();
    let app = OrbitChat::new().unwrap();
    let scope = Uuid::from_u128(90);
    let mut state = Workspace {
        epoch: 1,
        user: Some(serde_json::from_value(serde_json::json!({"id":Uuid::from_u128(1),"username":"fixture","display_name":"Fixture"})).unwrap()),
        scope: Some(Scope::Conversation(scope)),
        draft: "Keep this draft".into(),
        next_cursor: Some("older-page".into()),
        ..Default::default()
    };
    state.messages = (0..16).map(|i| serde_json::from_value(serde_json::json!({"id":Uuid::from_u128(100+i),"direct_conversation_id":scope,"content":format!("History {i}"),"created_at":format!("2026-10-09T08:00:{i:02}Z")})).unwrap()).collect();
    workspace(&app, &state);
    app.show().unwrap();
    window.set_size(slint::PhysicalSize::new(1280, 800));
    render(&window);
    assert_eq!(app.get_messages().row_count(), 16);
    state.history_focus = Some(Uuid::from_u128(105));
    workspace(&app, &state);
    render(&window);
    assert_eq!(
        app.get_messages().row_count(),
        16,
        "Revealing a search result hid the rest of the conversation"
    );
    assert_eq!(app.get_draft(), "Keep this draft");
    assert_eq!(app.get_history_focus(), Uuid::from_u128(105).to_string());
    state.messages=(0..120).map(|i|serde_json::from_value(serde_json::json!({"id":Uuid::from_u128(100+i),"direct_conversation_id":scope,"content":format!("History {i}\n{}","Different height\n".repeat((i%7) as usize)),"created_at":format!("2026-10-09T08:{:02}:{:02}Z",i/60,i%60)})).unwrap()).collect();
    for index in [5, 65, 110] {
        state.history_focus = Some(Uuid::from_u128(100 + index));
        workspace(&app, &state);
        app.invoke_reveal_history_target();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(3);
        loop {
            render(&window);
            if app.get_history_target_id() == Uuid::from_u128(100 + index).to_string()
                && app.get_history_target_top() >= app.get_conversation_top() - 1.
                && app.get_history_target_top()
                    < app.get_conversation_top() + app.get_conversation_visible_height() - 20.
            {
                break;
            }
            assert!(
                std::time::Instant::now() < until,
                "Target{index} was not brought into view: top{},viewport{}+{}",
                app.get_history_target_top(),
                app.get_conversation_top(),
                app.get_conversation_visible_height()
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(app.get_messages().row_count(), 120);
    }
    polish012_snapshot(&window, "history-reveal.png");
}

#[test]
fn polish012_search_projects_actual_excerpt_author_and_scope() {
    if child("presentation::ui019_tests::polish012_search_projects_actual_excerpt_author_and_scope")
    {
        return;
    }
    let _window = crate::headless::test_window().unwrap();
    let app = OrbitChat::new().unwrap();
    app.set_dialog_title("Search messages".into());
    app.set_dialog_kind("search".into());
    app.set_field_value("needle".into());
    dialog(
        &app,
        Dialog {
            title: "Search messages".into(),
            kind: "search".into(),
            field: "needle".into(),
            preserve_fields: true,
            rows: vec![
                serde_json::json!({"message_id":Uuid::from_u128(5),"excerpt":"A matching needle in context","author":{"display_name":"Ada"},"scope_name":"Design discussion","created_at":"2026-10-09T08:15:00Z"}),
            ],
            ..Default::default()
        },
    );
    let row = app.get_dialog_rows().row_data(0).unwrap();
    assert_eq!(row.title, "A matching needle in context");
    assert!(row.subtitle.contains("Ada") && row.subtitle.contains("Design discussion"));
}

#[test]
fn polish012_stale_message_search_cannot_replace_newer_query_or_reopen() {
    if child(
        "presentation::ui019_tests::polish012_stale_message_search_cannot_replace_newer_query_or_reopen",
    ) {
        return;
    }
    let _window = crate::headless::test_window().unwrap();
    let app = OrbitChat::new().unwrap();
    let reply = || Dialog {
        title: "Search messages".into(),
        kind: "search".into(),
        field: "old".into(),
        preserve_fields: true,
        rows: vec![serde_json::json!({"message_id":Uuid::from_u128(5),"excerpt":"Old result"})],
        ..Default::default()
    };
    app.set_dialog_title("Search messages".into());
    app.set_dialog_kind("search".into());
    app.set_field_value("new".into());
    dialog(&app, reply());
    assert_eq!(app.get_field_value(), "new");
    assert_eq!(
        app.get_dialog_rows().row_count(),
        0,
        "Stale message search replaced the newer query's results"
    );
    app.set_dialog_title("".into());
    app.set_field_value("old".into());
    dialog(&app, reply());
    assert!(app.get_dialog_title().is_empty());
}

#[test]
fn polish012_typing_search_debounces_and_shows_preview_without_submit() {
    if child(
        "presentation::ui019_tests::polish012_typing_search_debounces_and_shows_preview_without_submit",
    ) {
        return;
    }
    let window = crate::headless::test_window().unwrap();
    let app = OrbitChat::new().unwrap();
    crate::headless::seed(&app);
    app.set_session_key(format!("{}:0", Uuid::from_u128(1)).into());
    app.set_scope_id(Uuid::from_u128(90).to_string().into());
    let (tx, mut rx) = tokio::sync::mpsc::channel(32);
    bind_message_search(&app, tx);
    dialog(
        &app,
        Dialog {
            title: "Search messages".into(),
            kind: "search".into(),
            field_label: "Message text".into(),
            ..Default::default()
        },
    );
    app.show().unwrap();
    window.set_size(slint::PhysicalSize::new(1280, 800));
    render(&window);
    while let Ok(command) = rx.try_recv() {
        assert!(matches!(
            command,
            Command::CancelMessageSearch { close: true }
        ));
    }
    key(&window, "nee");
    key(&window, "dle");
    render(&window);
    assert_eq!(app.get_field_value(), "needle");
    assert!(app.get_message_search_pending());
    let mut cancellations = 0;
    while let Ok(command) = rx.try_recv() {
        assert!(matches!(
            command,
            Command::CancelMessageSearch { close: false }
        ));
        cancellations += 1;
    }
    assert!(
        cancellations >= 2,
        "Typing did not immediately cancel in-flight searches"
    );
    std::thread::sleep(std::time::Duration::from_millis(280));
    render(&window);
    let Some(Command::Scoped { scope, command, .. }) = rx.try_recv().ok() else {
        panic!("Typing did not dispatch a scoped message search")
    };
    assert!(scope == Scope::Conversation(Uuid::from_u128(90)));
    assert!(matches!(*command,Command::MessageSearch(ref query) if query=="needle"));
    assert!(
        rx.try_recv().is_err(),
        "Debounce issued an obsolete request"
    );
    dialog(
        &app,
        Dialog {
            title: "Search messages".into(),
            kind: "search".into(),
            field_label: "Message text".into(),
            field: "needle".into(),
            preserve_fields: true,
            description: "1 matching message".into(),
            rows: vec![
                serde_json::json!({"message_id":Uuid::from_u128(5),"excerpt":"A matching needle in the conversation preview","author":{"display_name":"Ada"},"scope_name":"Design discussion","created_at":"2026-10-09T08:15:00Z"}),
            ],
            ..Default::default()
        },
    );
    render(&window);
    assert!(!app.get_message_search_pending());
    assert_eq!(app.get_dialog_rows().row_count(), 1);
    polish012_snapshot(&window, "search-preview.png");
    assert!(
        app.get_search_results_height() >= 96.,
        "Search clipped the preview metadata: {}px",
        app.get_search_results_height()
    );
    key(&window, " changed");
    app.set_dialog_title("".into());
    std::thread::sleep(std::time::Duration::from_millis(280));
    render(&window);
    let mut closed = false;
    while let Ok(command) = rx.try_recv() {
        let Command::CancelMessageSearch { close } = command else {
            panic!("Closing the panel did not cancel queued search input");
        };
        closed |= close;
    }
    assert!(closed, "Closing the panel did not abort the HTTP search");
}

#[test]
fn polish012_grouped_message_actions_have_separate_hit_targets() {
    if child(
        "presentation::ui019_tests::polish012_grouped_message_actions_have_separate_hit_targets",
    ) {
        return;
    }
    let window = crate::headless::test_window().unwrap();
    let app = OrbitChat::new().unwrap();
    crate::headless::seed(&app);
    app.set_messages(ModelRc::new(VecModel::from(
        (0..5)
            .map(|i| MessageRow {
                id: format!("row-{i}").into(),
                content: "Short message".into(),
                grouped: true,
                ..Default::default()
            })
            .collect::<Vec<_>>(),
    )));
    let hits = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let pointer_y = std::rc::Rc::new(std::cell::Cell::new(0f32));
    let seen = hits.clone();
    let clicked_y = pointer_y.clone();
    app.on_message_action(move |id, action| {
        if action == "menu" {
            seen.borrow_mut().push((id.to_string(), clicked_y.get()));
        }
    });
    app.show().unwrap();
    window.set_size(slint::PhysicalSize::new(1280, 800));
    for scale in [0.9, 1., 1.35] {
        app.global::<crate::Theme>().set_scale(scale);
        for _ in 0..3 {
            render(&window);
        }
        hits.borrow_mut().clear();
        let x = app.get_conversation_right() - 39.;
        let top = app.get_conversation_top();
        for offset in (4..370).step_by(4) {
            let y = top + offset as f32;
            pointer_y.set(y);
            window.dispatch_event(WindowEvent::PointerMoved {
                position: slint::LogicalPosition::new(x, y),
            });
            click(&window, x, y);
        }
        let observed = hits.borrow();
        let mut centers = Vec::new();
        for i in 0..5 {
            let expected = format!("row-{i}");
            let y = observed
                .iter()
                .find(|(id, _)| id == &expected)
                .map(|(_, y)| *y)
                .unwrap_or_else(|| {
                    panic!("Grouped row {i} has no menu hit target at scale {scale}")
                });
            centers.push(y);
        }
        assert!(
            centers.windows(2).all(|pair| pair[1] - pair[0] >= 40.),
            "Grouped toolbar targets overlap at scale {scale}: {centers:?}"
        );
    }
}
#[test]
fn polish012_emoji_picker_offers_a_real_catalog() {
    if child("presentation::ui019_tests::polish012_emoji_picker_offers_a_real_catalog") {
        return;
    }
    let _window = crate::headless::test_window().unwrap();
    let app = OrbitChat::new().unwrap();
    crate::editor::bind(&app);
    assert!(
        app.get_emoji_choices().row_count() >= 250,
        "Picker still has only a few placeholder choices"
    );
}

#[test]
fn polish012_color_emoji_search_inserts_at_caret_during_inline_playback() {
    if child(
        "presentation::ui019_tests::polish012_color_emoji_search_inserts_at_caret_during_inline_playback",
    ) {
        return;
    }
    let window = crate::headless::test_window().unwrap();
    let app = OrbitChat::new().unwrap();
    crate::headless::seed(&app);
    crate::editor::bind(&app);
    app.show().unwrap();
    window.set_size(slint::PhysicalSize::new(800, 600));
    render(&window);
    app.set_draft("ab".into());
    app.invoke_focus_composer();
    key(&window, slint::platform::Key::End);
    key(&window, slint::platform::Key::LeftArrow);
    app.set_media_open(true);
    app.set_media_inline(true);
    app.invoke_open_emoji();
    render(&window);
    polish012_snapshot(&window, "emoji-catalog.png");
    assert!(app.get_emoji_open(), "Inline playback closed the picker");
    let pixels = window.take_snapshot().unwrap();
    let colored = (100..470)
        .flat_map(|y| (170..630).map(move |x| (x, y)))
        .filter(|(x, y)| {
            let p = pixels.as_slice()[(y * pixels.width() + x) as usize];
            p.r > 180 && p.g > 100 && p.b < 100
        })
        .count();
    assert!(
        colored > 2000,
        "Emoji artwork is still monochrome/placeholders: {colored}"
    );
    key(&window, "sparkles");
    render(&window);
    assert_eq!(app.get_emoji_choices().row_count(), 1);
    assert_eq!(app.get_emoji_choices().row_data(0).unwrap().glyph, "✨");
    key(&window, "\n");
    render(&window);
    assert_eq!(app.get_draft(), "a✨b");
    assert!(!app.get_emoji_open());
    app.invoke_open_emoji();
    render(&window);
    key(&window, "no-such-emoji-xyz");
    render(&window);
    assert_eq!(app.get_emoji_choices().row_count(), 0);
    key(&window, "\n");
    assert!(app.get_emoji_open());
    key(&window, slint::platform::Key::Escape);
    assert_eq!(app.get_draft(), "a✨b");
}

#[test]
fn request_refresh_cannot_reopen_a_page_after_navigation() {
    if child("presentation::ui019_tests::request_refresh_cannot_reopen_a_page_after_navigation") {
        return;
    }
    let _window = crate::headless::test_window().unwrap();
    let app = OrbitChat::new().unwrap();
    let refresh = || Dialog {
        title: "Friend requests".into(),
        kind: "requests".into(),
        preserve_fields: true,
        rows: vec![
            serde_json::json!({"id":Uuid::from_u128(200),"direction":"incoming","state":"pending","user":{"display_name":"Synthetic request"}}),
        ],
        ..Default::default()
    };
    app.set_dialog_kind("requests".into());
    app.set_dialog_title("Friend requests".into());
    dialog(&app, refresh());
    assert_eq!(app.get_dialog_rows().row_count(), 1);
    app.set_dialog_title("".into());
    dialog(&app, refresh());
    assert_eq!(
        app.get_dialog_title(),
        "",
        "Dismissed request page reopened"
    );
    app.set_dialog_kind("user-search".into());
    app.set_dialog_title("Add friend".into());
    app.set_field_value("new search".into());
    dialog(&app, refresh());
    assert_eq!(app.get_dialog_kind(), "user-search");
    assert_eq!(app.get_field_value(), "new search");
}
