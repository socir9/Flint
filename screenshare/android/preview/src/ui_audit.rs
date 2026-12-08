use super::*;
use slint::{ModelRc, VecModel};
use std::{fs, path::Path};

fn draw(window: &MinimalSoftwareWindow, w: usize, h: usize, out: &Path, name: &str) {
    let mut pixels = vec![slint::Rgb8Pixel::default(); w * h];
    for _ in 0..2 {
        slint::platform::update_timers_and_animations();
        window.window().request_redraw();
        window.draw_if_needed(|renderer| {
            renderer.render(&mut pixels, w);
        });
    }
    let mut bytes = format!("P6\n{w} {h}\n255\n").into_bytes();
    for p in pixels {
        bytes.extend_from_slice(&[p.r, p.g, p.b]);
    }
    fs::write(out.join(format!("{name}.ppm")), bytes).unwrap();
}
fn scroll(app: &AppWindow, w: usize, h: usize) {
    app.window()
        .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
            position: slint::LogicalPosition::new(w as f32 - 30.0, h as f32 / 2.0),
            delta_x: 0.0,
            delta_y: -1000.0,
        });
}
fn swipe(window: &slint::Window, clock: &Cell<Duration>, from: (f32, f32), to: (f32, f32)) {
    use slint::platform::{PointerEventButton, WindowEvent};
    let position = |fraction: f32| slint::LogicalPosition::new(
        from.0 + (to.0 - from.0) * fraction,
        from.1 + (to.1 - from.1) * fraction,
    );
    let button = PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerPressed { position: position(0.), button });
    let start = clock.get();
    for frame in 1..=12 {
        clock.set(start + Duration::from_secs_f64(frame as f64 / 120.));
        slint::platform::update_timers_and_animations();
        window.dispatch_event(WindowEvent::PointerMoved { position: position(frame as f32 / 12.) });
    }
    window.dispatch_event(WindowEvent::PointerReleased { position: position(1.), button });
    slint::platform::update_timers_and_animations();
}
pub fn run(out: &Path) -> Result<(), Box<dyn std::error::Error>> {
    fs::create_dir_all(out)?;
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let clock = Rc::new(Cell::new(Duration::from_secs(1)));
    slint::platform::set_platform(Box::new(Headless(window.clone(), clock.clone())))?;
    let app = AppWindow::new()?;
    app.set_login_visible(false);
    app.set_profile_preview_name("UI fixture".into());
    app.set_profile_email("fixture@example.invalid".into());
    app.set_chat_active_name("UI fixture".into());
    app.show()?;
    let mut failures = Vec::new();
    window.set_size(slint::LogicalSize::new(390.0, 844.0));
    app.get_mobile_drawer_progress();
    click(app.window(), 28.0, 28.0);
    app.get_mobile_drawer_progress();
    advance(&clock, 45);
    let opening = app.get_mobile_drawer_progress();
    click(app.window(), 28.0, 28.0);
    let close_immediate = !app.get_mobile_drawer_open();
    app.get_mobile_drawer_progress();
    advance(&clock, 35);
    let closing = app.get_mobile_drawer_progress();
    click(app.window(), 28.0, 28.0);
    let reopen_immediate = app.get_mobile_drawer_open();
    app.get_mobile_drawer_progress();
    advance(&clock, 170);
    let arrived = app.get_mobile_drawer_progress() == 1.;
    click(app.window(), 28.0, 28.0);
    app.get_mobile_drawer_progress();
    advance(&clock, 170);
    let drawer_ok = opening > 0. && opening < 1. && closing > 0. && closing < opening &&
        close_immediate && reopen_immediate && arrived && app.get_mobile_drawer_progress() == 0.;
    println!("drawer_slide_interruptible={drawer_ok}");
    if !drawer_ok {
        failures.push("drawer_slide_interruptible");
    }
    let downloaded = Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = downloaded.clone();
    crate::attachment_actions::setup(&app, move |conversation, id, index| {
        seen.borrow_mut().push((conversation.to_owned(), id, index));
        Ok(())
    });
    swipe(app.window(), &clock, (37., 150.), (43., 260.));
    let ignores_vertical = !app.get_mobile_drawer_open();
    swipe(app.window(), &clock, (37., 150.), (147., 152.));
    let edge_drawer = ignores_vertical && app.get_mobile_drawer_open();
    println!("drawer_edge_swipe={edge_drawer}");
    if !edge_drawer {
        failures.push("drawer_edge_swipe");
    }
    app.set_mobile_drawer_open(false);
    app.get_mobile_drawer_progress();
    advance(&clock, 175);

    app.set_chat_active_id("fixture".into());
    app.set_page(1);
    let replied = Rc::new(std::cell::RefCell::new(Vec::new()));
    let captured = replied.clone();
    let weak = app.as_weak();
    app.on_chat_reply_message(move |id| {
        captured.borrow_mut().push(id);
        if let Some(app) = weak.upgrade() {
            app.set_chat_reply_label(if id == 501 {
                "You: Sent fixture message"
            } else {
                "Fixture: Received message"
            }.into());
        }
    });
    app.set_chat_messages(ModelRc::new(VecModel::from(vec![ChatMessage {
        id: 501,
        outgoing: true,
        body: "Sent fixture message".into(),
        ..Default::default()
    }])));
    draw(&window, 390, 844, out, "sent-message");
    swipe(app.window(), &clock, (290., 132.), (269., 132.));
    let ignores_short = replied.borrow().is_empty();
    swipe(app.window(), &clock, (290., 132.), (252., 140.));
    let reply_swipe = ignores_short && *replied.borrow() == [501];
    println!("sent_message_swipe_reply={reply_swipe}");
    if !reply_swipe {
        failures.push("sent_message_swipe_reply");
    }
    draw(&window, 390, 844, out, "reply-slide-start");
    advance(&clock, 45);
    draw(&window, 390, 844, out, "reply-slide-midway");
    advance(&clock, 135);
    draw(&window, 390, 844, out, "reply-slide-settled");
    let reply_frame = |name| -> std::io::Result<[u8; 3]> {
        let frame = fs::read(out.join(format!("reply-slide-{name}.ppm")))?;
        let index = "P6\n390 844\n255\n".len() + (696 * 390 + 50) * 3;
        Ok(frame[index..index + 3].try_into().unwrap())
    };
    let reply_slides = reply_frame("start")? == reply_frame("midway")?
        && reply_frame("midway")? != reply_frame("settled")?;
    println!("reply_bar_slides_in={reply_slides}");
    if !reply_slides {
        failures.push("reply_bar_slides_in");
    }
    app.set_chat_reply_label("".into());
    advance(&clock, 150);
    app.set_chat_messages(ModelRc::new(VecModel::from(vec![ChatMessage {
        id: 502,
        author: "Fixture".into(),
        body: "Received message".into(),
        ..Default::default()
    }])));
    draw(&window, 390, 844, out, "received-message");
    // The swipe begins in the empty part of the row and uses the other direction.
    swipe(app.window(), &clock, (210., 132.), (246., 138.));
    let received_reply = *replied.borrow() == [501, 502];
    println!("received_message_swipe_reply={received_reply}");
    if !received_reply {
        failures.push("received_message_swipe_reply");
    }
    app.set_chat_reply_label("".into());
    advance(&clock, 150);

    app.set_chat_messages(ModelRc::new(VecModel::from((1..=48).map(|id| ChatMessage {
        id,
        outgoing: true,
        author: "Fixture".into(),
        body: format!("Synthetic chat message {id}").into(),
        ..Default::default()
    }).collect::<Vec<_>>())));
    window.set_size(slint::LogicalSize::new(390.0, 844.0));
    draw(&window, 390, 844, out, "chat-before-keyboard");
    let full_range = app.get_chat_scroll_range();
    let followed_before = (app.get_chat_scroll_position() + full_range).abs() < 1.;
    window.set_size(slint::LogicalSize::new(390.0, 360.0));
    draw(&window, 390, 360, out, "chat-with-keyboard");
    let compact_range = app.get_chat_scroll_range();
    let followed_after = (app.get_chat_scroll_position() + compact_range).abs() < 1.;
    app.set_chat_scroll_position(-140.0);
    draw(&window, 390, 360, out, "chat-history-reading");
    window.set_size(slint::LogicalSize::new(390.0, 844.0));
    draw(&window, 390, 844, out, "chat-after-keyboard");
    let kept_history = (app.get_chat_scroll_position() + 140.0).abs() < 1.;
    let anchors = full_range > 0. && compact_range > full_range && followed_before && followed_after && kept_history;
    println!("chat_viewport_anchors={anchors}");
    if !anchors {
        failures.push("chat_viewport_anchors");
    }
    app.set_chat_scroll_position(-full_range);
    draw(&window, 390, 844, out, "sent-message-scroll");
    let before_swipe = app.get_chat_scroll_position();
    swipe(app.window(), &clock, (290., 520.), (292., 610.));
    let vertical_scroll =
        app.get_chat_scroll_position() > before_swipe && *replied.borrow() == [501, 502];
    println!("sent_message_vertical_swipe_scrolls={vertical_scroll}");
    if !vertical_scroll {
        failures.push("sent_message_vertical_swipe_scrolls");
    }
    app.set_chat_messages(ModelRc::default());
    app.invoke_chat_fetch_attachment(7);
    app.invoke_chat_fetch_attachment_at(8, 2);
    let downloads_ok =
        *downloaded.borrow() == vec![("fixture".to_owned(), 7, 0), ("fixture".to_owned(), 8, 2)];
    println!("attachment_controls_dispatch={downloads_ok}");
    if !downloads_ok {
        failures.push("attachment_controls_dispatch");
    }
    app.set_media_loading(true);
    app.set_media_playing(true);
    app.set_media_error("old failure".into());
    app.set_media_fullscreen(true);
    app.global::<ChatAudio>().set_fullscreen(true);
    crate::media_state::reset(&app);
    let media_reset = !app.get_media_loading()
        && !app.get_media_playing()
        && app.get_media_error().is_empty()
        && !app.get_media_fullscreen()
        && !app.global::<ChatAudio>().get_fullscreen();
    println!("media_state_reset={media_reset}");
    if !media_reset {
        failures.push("media_state_reset");
    }
    // Media overlay must receive a tap before the underlying navigation button.
    window.set_size(slint::LogicalSize::new(390.0, 844.0));
    app.set_page(1);
    app.set_media_kind("image".into());
    app.set_media_open(true);
    let weak = app.as_weak();
    app.on_media_dismissed(move || {
        if let Some(app) = weak.upgrade() {
            app.set_media_open(false);
        }
    });
    draw(&window, 390, 844, out, "media-overlay");
    click(app.window(), 28.0, 28.0);
    let media_ok = !app.get_mobile_drawer_open() && !app.get_media_open();
    println!("media_blocks_navigation={media_ok}");
    if !media_ok {
        failures.push("media_blocks_navigation");
    }
    app.set_media_open(false);
    app.set_mobile_drawer_open(false);
    // Keyboard-sized application viewport: all dialog actions remain reachable.
    let (w, h) = (390usize, 280usize);
    window.set_size(slint::LogicalSize::new(w as f32, h as f32));
    let added = Rc::new(Cell::new(0));
    let seen = added.clone();
    app.on_chat_add_friend(move |_, _| seen.set(seen.get() + 1));
    app.set_chat_friend_open(true);
    draw(&window, w, h, out, "friend-before-scroll");
    app.window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed {
            text: "ui-fixture".into(),
        });
    app.window()
        .dispatch_event(slint::platform::WindowEvent::KeyReleased {
            text: "ui-fixture".into(),
        });
    scroll(&app, w, h);
    draw(&window, w, h, out, "friend-after-scroll");
    let height = (h as f32 - 24.0).min(392.0);
    click(
        app.window(),
        w as f32 / 2.0 + (w as f32 - 40.0).min(520.0) / 2.0 - 77.0,
        (h as f32 - height) / 2.0 + 348.0 - (392.0 - height).max(0.0),
    );
    println!("friend_confirm_keyboard={}", added.get() == 1);
    if added.get() != 1 {
        failures.push("friend_confirm_keyboard");
    }
    app.set_chat_friend_open(false);
    let applied = Rc::new(Cell::new(0));
    let seen = applied.clone();
    app.on_profile_colors_applied(move || seen.set(seen.get() + 1));
    app.set_profile_color_dialog(true);
    draw(&window, w, h, out, "colors-before-scroll");
    scroll(&app, w, h);
    draw(&window, w, h, out, "colors-after-scroll");
    let height = (h as f32 - 24.0).min(444.0);
    click(
        app.window(),
        w as f32 / 2.0 + (w as f32 - 40.0).min(580.0) / 2.0 - 84.0,
        (h as f32 - height) / 2.0 + 410.0 - (444.0 - height).max(0.0),
    );
    println!("profile_apply_keyboard={}", applied.get() == 1);
    if applied.get() != 1 {
        failures.push("profile_apply_keyboard");
    }
    app.set_profile_color_dialog(false);
    let selected = Rc::new(Cell::new(0));
    let seen = selected.clone();
    app.on_call_selected(move |_| seen.set(seen.get() + 1));
    app.set_call_contacts(ModelRc::new(VecModel::from(vec![ChatContact {
        id: "fixture".into(),
        name: "UI fixture".into(),
        presence: "online".into(),
        ..Default::default()
    }])));
    app.set_call_open(true);
    draw(&window, w, h, out, "call-picker-keyboard");
    click(app.window(), w as f32 / 2.0, 12.0 + 156.0 + 36.0);
    println!("call_friend_keyboard={}", selected.get() == 1);
    if selected.get() != 1 {
        failures.push("call_friend_keyboard");
    }
    app.set_call_open(false);
    for (w, h) in [(320usize, 568usize), (844, 390), (390, 280)] {
        window.set_size(slint::LogicalSize::new(w as f32, h as f32));
        app.set_page(1);
        draw(&window, w, h, out, &format!("empty-chat-{w}x{h}"));
        app.set_mobile_drawer_open(true);
        draw(&window, w, h, out, &format!("drawer-{w}x{h}"));
        app.set_mobile_drawer_open(false);
    }
    println!("ui_audit_failures={failures:?}");
    if !failures.is_empty() {
        return Err(format!("UI audit failed: {failures:?}").into());
    }
    Ok(())
}
