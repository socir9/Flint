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
        if std::env::var_os("FLINT_PROFILE_COLOR").is_some() {
            profile::setup_at(
                &app,
                std::env::temp_dir().join("flint-native-color-preview.json"),
            );
            app.invoke_profile_choose_color();
        }
        app.window()
            .set_size(slint::LogicalSize::new(1400.0, 920.0));
        app.show()?;
        let weak = app.as_weak();
        slint::Timer::single_shot(std::time::Duration::from_millis(200), move || {
            slint::invoke_from_event_loop(move || {
                let app = weak.upgrade().unwrap();
                let snapshot = app.window().take_snapshot().unwrap();
                let mut data =
                    format!("P6\n{} {}\n255\n", snapshot.width(), snapshot.height()).into_bytes();
                for p in snapshot.as_slice() {
                    data.extend_from_slice(&[p.r, p.g, p.b]);
                }
                std::fs::write("/tmp/flint-profile-native.ppm", data).unwrap();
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
