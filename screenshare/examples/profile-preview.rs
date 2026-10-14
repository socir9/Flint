#[path = "support/outputs.rs"]
mod preview_outputs;
#[path = "../src/process.rs"]
pub mod process;
use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, WindowAdapter,
    },
    ComponentHandle,
};
use std::{path::PathBuf, rc::Rc};
slint::include_modules!();
#[path = "../src/profile.rs"]
pub mod profile;
fn config_dir() -> PathBuf {
    std::env::temp_dir().join("flint-profile-preview")
}
struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
fn render(
    window: &MinimalSoftwareWindow,
    width: usize,
    height: usize,
    path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut pixels = vec![slint::Rgb8Pixel::default(); width * height];
    window.window().request_redraw();
    window.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, width);
    });
    let mut data = format!("P6\n{width} {height}\n255\n").into_bytes();
    for p in pixels {
        data.extend_from_slice(&[p.r, p.g, p.b]);
    }
    preview_outputs::save(path, &data)?;
    Ok(())
}
fn click(app: &AppWindow, x: f32, y: f32) {
    let position = slint::LogicalPosition::new(x, y);
    app.window()
        .dispatch_event(slint::platform::WindowEvent::PointerMoved { position });
    app.window()
        .dispatch_event(slint::platform::WindowEvent::PointerPressed {
            position,
            button: slint::platform::PointerEventButton::Left,
        });
    app.window()
        .dispatch_event(slint::platform::WindowEvent::PointerReleased {
            position,
            button: slint::platform::PointerEventButton::Left,
        });
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var_os("FLINT_PROFILE_NATIVE").is_some() {
        let app = AppWindow::new()?;
        app.set_page(3);
        // Use the real winit window/renderer, with local fixture data only.
        // No login, network, capture, device enumeration or preference writes.
        let view = std::env::var("FLINT_LAYOUT_VIEW").unwrap_or_else(|_| "profile".into());
        match view.as_str() {
            "home" => app.set_page(0),
            "settings" => app.set_page(2),
            "appearance" => {
                app.set_page(2);
                app.set_settings_scroll_position(-730.0);
            }
            "sidebar" => {
                app.set_page(2);
                app.set_settings_scroll_position(-1136.0);
            }
            "customize" => app.global::<CustomTheme>().set_opened(true),
            "login" | "register" => {
                app.set_login_visible(true);
                app.set_register_visible(view == "register");
            }
            "chat" => {
                app.set_page(1);
                app.set_chat_active_name("A very long conversation name".into());
                app.set_chat_unread_count(123);
                app.set_chat_reply_label(
                    "Reply to a long message from a conversation participant".into(),
                );
                app.set_chat_typing_name("A participant with a very long name".into());
                app.set_chat_status("Message is queued while the connection is restored.".into());
                app.set_chat_contacts(slint::ModelRc::new(slint::VecModel::from(vec![
                    ChatContact {
                        id: "fixture".into(),
                        name: "A very long participant name".into(),
                        unread: 123,
                        ..Default::default()
                    },
                ])));
                app.set_chat_messages(slint::ModelRc::new(slint::VecModel::from(vec![
                    ChatMessage {
                        id: 1,
                        author: "WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW".into(),
                        reply_label: "Quoted message from another participant".into(),
                        body: "A message that wraps at the minimum window width.".into(),
                        time: "12:00".into(),
                        ..Default::default()
                    },
                ])));
            }
            "call" => app.set_call_open(true),
            "incoming" => app.set_incoming_preview(true),
            "updates" => app.set_page(4),
            "profile" => {}
            _ => return Err("Unknown FLINT_LAYOUT_VIEW".into()),
        }
        app.global::<Theme>()
            .set_light(std::env::var("FLINT_LAYOUT_THEME").as_deref() == Ok("light"));
        if std::env::var_os("FLINT_PROFILE_COLOR").is_some() {
            profile::setup_at(
                &app,
                std::env::temp_dir().join("flint-native-color-preview.json"),
            );
            app.invoke_profile_choose_color();
        }
        let width = std::env::var("FLINT_LAYOUT_WIDTH")
            .unwrap_or_else(|_| "1400".into())
            .parse::<u32>()?;
        let height = std::env::var("FLINT_LAYOUT_HEIGHT")
            .unwrap_or_else(|_| "920".into())
            .parse::<u32>()?;
        app.window()
            .set_size(slint::LogicalSize::new(width as f32, height as f32));
        app.show()?;
        let weak = app.as_weak();
        let delay = std::env::var("FLINT_LAYOUT_CAPTURE_DELAY_MS")
            .unwrap_or_else(|_| "700".into())
            .parse::<u64>()?
            .min(10_000);
        slint::Timer::single_shot(std::time::Duration::from_millis(delay), move || {
            slint::invoke_from_event_loop(move || {
                let app = weak.upgrade().unwrap();
                let snapshot = app.window().take_snapshot().unwrap();
                let mut data =
                    format!("P6\n{} {}\n255\n", snapshot.width(), snapshot.height()).into_bytes();
                for p in snapshot.as_slice() {
                    data.extend_from_slice(&[p.r, p.g, p.b]);
                }
                println!(
                    "Native winit snapshot: {view}, {}x{}, scale {}",
                    snapshot.width(),
                    snapshot.height(),
                    app.window().scale_factor()
                );
                preview_outputs::save(format!("native-{view}-{width}x{height}.ppm"), &data)
                    .unwrap();
                slint::quit_event_loop().unwrap();
            })
            .unwrap();
        });
        slint::run_event_loop()?;
        return Ok(());
    }
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone())))?;
    let app = AppWindow::new()?;
    let path =
        std::env::temp_dir().join(format!("flint-profile-preview-{}.json", std::process::id()));
    profile::setup_at(&app, path.clone());
    window.set_size(slint::LogicalSize::new(1400.0, 920.0));
    app.show()?;
    render(&window, 1400, 920, "/tmp/flint-profile-home.ppm")?;
    click(&app, 100.0, 872.0);
    assert_eq!(app.get_page(), 3);
    render(&window, 1400, 920, "/tmp/flint-profile-wide.ppm")?;
    assert!(!app.get_profile_stacked());
    assert!(app.get_profile_background_visible());
    click(&app, 765.0, 594.0);
    assert!(app.get_profile_color_dialog());
    assert!(!app.get_profile_picker_busy());
    render(&window, 1400, 920, "/tmp/flint-profile-color.ppm")?;
    let old_primary = app.get_profile_custom_primary();
    click(&app, 580.0, 499.0);
    assert_ne!(app.get_profile_draft_primary_hex(), "#3066b8");
    click(&app, 780.0, 650.0);
    assert!(!app.get_profile_color_dialog());
    assert_eq!(app.get_profile_custom_primary(), old_primary);
    click(&app, 765.0, 594.0);
    app.invoke_profile_color_edited(0, "invalid".into());
    click(&app, 900.0, 650.0);
    assert!(app.get_profile_color_dialog());
    app.invoke_profile_color_edited(0, "#123456".into());
    app.invoke_profile_color_edited(1, "#654321".into());
    app.invoke_profile_channel_edited(0, 2, 77.0);
    assert_eq!(app.get_profile_draft_primary_hex(), "#12344d");
    click(&app, 900.0, 650.0);
    assert!(!app.get_profile_color_dialog());
    assert_eq!(app.get_profile_palette(), -1);
    assert_eq!(
        app.get_profile_custom_primary(),
        slint::Color::from_rgb_u8(18, 52, 77)
    );
    for page in 0..3 {
        app.set_page(page);
        assert!(!app.get_profile_background_visible());
    }
    app.set_page(3);
    assert!(app.get_profile_background_visible());
    click(&app, 440.0, 745.0);
    assert_eq!(app.get_profile_status(), 1);
    app.set_profile_name("renamed".into());
    app.invoke_profile_name_edited("renamed".into());
    assert_eq!(app.get_profile_preview_name(), "renamed");
    assert_eq!(app.get_profile_name_count(), 7);
    app.invoke_profile_name_edited("Display Name".into());
    assert!(app.get_profile_name_valid());
    assert_eq!(app.get_profile_preview_name(), "Display Name");
    app.invoke_profile_name_edited("".into());
    assert!(!app.get_profile_name_valid());
    assert_eq!(app.get_profile_preview_name(), "Display Name");
    app.set_profile_name("renamed".into());
    app.invoke_profile_name_edited("renamed".into());
    app.invoke_profile_remove_picture();
    assert!(!app.get_profile_has_picture());
    app.invoke_profile_select_palette(2);
    assert_eq!(app.get_profile_palette(), 2);
    click(&app, 950.0, 530.0);
    assert_eq!(app.get_profile_account_dialog(), "email");
    app.invoke_profile_email_edited("invalid".into());
    assert!(!app.get_profile_account_error().is_empty());
    app.invoke_profile_email_edited("new@example.com".into());
    assert_eq!(app.get_profile_email(), "new@example.com");
    assert!(app.get_profile_account_dialog().is_empty());
    window.set_size(slint::LogicalSize::new(720.0, 700.0));
    render(&window, 720, 700, "/tmp/flint-profile-narrow.ppm")?;
    assert!(app.get_profile_stacked());
    for _ in 0..6 {
        app.window()
            .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
                position: slint::LogicalPosition::new(680.0, 400.0),
                delta_x: 0.0,
                delta_y: -40.0,
            });
    }
    render(&window, 720, 700, "/tmp/flint-profile-narrow-bottom.ppm")?;
    profile::setup_at(&app, path.clone());
    assert_eq!(app.get_profile_preview_name(), "renamed");
    assert_eq!(app.get_profile_status(), 1);
    assert_eq!(app.get_profile_palette(), 2);
    assert!(!app.get_profile_has_picture());
    std::fs::remove_file(path)?;
    println!("Verified sidebar navigation, live profile changes, persistence, and wide/stacked profile rendering.");
    Ok(())
}
