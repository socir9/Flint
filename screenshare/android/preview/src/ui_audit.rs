use super::*;
use slint::{ModelRc, VecModel};
use std::{cell::Cell, fs, path::Path};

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
pub fn run(out: &Path) -> Result<(), Box<dyn std::error::Error>> {
    fs::create_dir_all(out)?;
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone())))?;
    let app = AppWindow::new()?;
    app.set_login_visible(false);
    app.set_profile_preview_name("UI fixture".into());
    app.set_profile_email("fixture@example.invalid".into());
    app.set_chat_active_name("UI fixture".into());
    app.show()?;
    let mut failures = Vec::new();
    let downloaded = Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = downloaded.clone();
    crate::attachment_actions::setup(&app, move |conversation, id, index| {
        seen.borrow_mut().push((conversation.to_owned(), id, index));
        Ok(())
    });
    app.set_chat_active_id("fixture".into());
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
