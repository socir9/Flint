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
use std::{
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};
slint::include_modules!();
#[path = "../src/login.rs"]
pub mod login;
#[path = "../src/profile.rs"]
pub mod profile;
fn config_dir() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("flint-login-check-{}", std::process::id()))
}
struct Rejected;
impl login::LoginBackend for Rejected {
    fn login(&self, identifier: &str, password: &str) -> Result<(), String> {
        assert_eq!(identifier, "blender");
        assert_eq!(password, "wrong");
        Err("Invalid username or password.".into())
    }
    fn register(&self, _: &str, _: &str) -> Result<(), String> {
        Err("That username is already taken.".into())
    }
}
struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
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
fn pump(ms: u64) {
    let until = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
        slint::platform::update_timers_and_animations();
    }
}
fn render(window: &MinimalSoftwareWindow, path: impl AsRef<std::path::Path>) {
    let size = window.window().size();
    let mut pixels = vec![slint::Rgb8Pixel::default(); size.width as usize * size.height as usize];
    window.window().request_redraw();
    window.draw_if_needed(|r| {
        r.render(&mut pixels, size.width as usize);
    });
    let mut output = format!("P6\n{} {}\n255\n", size.width, size.height).into_bytes();
    for pixel in pixels {
        output.extend_from_slice(&[pixel.r, pixel.g, pixel.b]);
    }
    preview_outputs::save(path, &output).unwrap();
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var_os("FLINT_LOGIN_NATIVE").is_some() {
        let app = AppWindow::new()?;
        let _runtime = login::setup(&app, std::env::temp_dir().join("flint-login-native.json"));
        app.window()
            .set_size(slint::LogicalSize::new(1200.0, 800.0));
        app.show()?;
        let weak = app.as_weak();
        slint::Timer::single_shot(Duration::from_millis(200), move || {
            slint::invoke_from_event_loop(move || {
                let app = weak.upgrade().unwrap();
                let snapshot = app.window().take_snapshot().unwrap();
                let mut data =
                    format!("P6\n{} {}\n255\n", snapshot.width(), snapshot.height()).into_bytes();
                for p in snapshot.as_slice() {
                    data.extend_from_slice(&[p.r, p.g, p.b]);
                }
                std::fs::write(
                    std::env::temp_dir().join("shareview-login-native.ppm"),
                    data,
                )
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
    let folder = std::env::temp_dir().join(format!("flint-login-check-{}", std::process::id()));
    if folder.exists() {
        std::fs::remove_dir_all(&folder)?;
    }
    let path = folder.join("login.json");
    profile::setup_at(&app, folder.join("profile.json"));
    let runtime = login::setup(&app, path.clone());
    window.set_size(slint::LogicalSize::new(1200.0, 800.0));
    app.show()?;
    render(
        &window,
        std::env::temp_dir().join("shareview-login-wide.ppm"),
    );
    click(&app, 600.0, 517.0);
    assert!(app.get_login_status().contains("username"));
    click(&app, 520.0, 321.0);
    app.window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed {
            text: "blender".into(),
        });
    assert_eq!(app.get_login_identifier(), "blender");
    app.set_login_password("secret-demo".into());
    click(&app, 774.0, 391.0);
    assert!(app.get_login_reveal());
    click(&app, 774.0, 391.0);
    assert!(!app.get_login_reveal());
    click(&app, 408.0, 448.0);
    assert!(!app.get_login_remember());
    click(&app, 408.0, 448.0);
    assert!(app.get_login_remember());
    click(&app, 730.0, 448.0);
    assert!(app.get_login_status().contains("recovery"));
    let previous_email = app.get_profile_email();
    click(&app, 706.0, 636.0);
    assert!(app.get_register_visible());
    render(
        &window,
        std::env::temp_dir().join("shareview-register-wide.ppm"),
    );
    app.invoke_register_submitted();
    assert!(app.get_login_status().contains("username"));
    app.set_register_username("blender".into());
    app.set_register_password("short".into());
    app.invoke_register_submitted();
    assert!(app.get_login_status().contains("at least 8"));
    app.set_register_password("secret-demo".into());
    click(&app, 774.0, 427.0);
    assert!(app.get_register_reveal());
    click(&app, 600.0, 511.0);
    assert!(app.get_login_busy());
    assert!(app.get_register_password().is_empty());
    pump(180);
    assert!(!app.get_register_visible());
    assert!(app.get_login_visible());
    assert!(app.get_login_status().contains("profile created"));
    let local_profile: serde_json::Value =
        serde_json::from_slice(&std::fs::read(folder.join("profile.json"))?)?;
    assert_eq!(local_profile["username"], "blender");
    assert_eq!(local_profile["email"], previous_email.as_str());
    assert!(!local_profile.to_string().contains("secret-demo"));
    app.set_login_password("secret-demo".into());
    click(&app, 600.0, 517.0);
    assert!(app.get_login_busy());
    assert!(app.get_login_password().is_empty());
    pump(150);
    assert!(!app.get_login_visible());
    assert_eq!(app.get_page(), 0);
    let saved = std::fs::read_to_string(&path)?;
    assert!(saved.contains("blender"));
    assert!(!saved.contains("secret-demo"));
    assert!(!saved.contains("password"));
    drop(runtime);
    // Restart with remembered access: restore the session without filling a password.
    let runtime = login::setup(&app, path.clone());
    assert!(app.get_login_busy());
    assert!(app.get_login_password().is_empty());
    pump(150);
    assert!(!app.get_login_visible());
    assert!(!app.get_login_busy());
    assert_eq!(app.get_page(), 0);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&path)?.permissions().mode() & 0o777,
            0o600
        );
    }
    // Use the Profile dialog's real Sign out button to clear remembered access.
    app.set_profile_account_dialog("sign-out".into());
    click(&app, 740.0, 488.0);
    assert!(app.get_login_visible());
    assert!(app.get_profile_account_dialog().is_empty());
    let signed_out: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    assert!(signed_out["session"].is_null());
    drop(runtime);
    let runtime = login::setup(&app, path.clone());
    assert!(app.get_login_visible());
    assert!(!app.get_login_busy());
    app.set_login_password("secret-demo".into());
    app.invoke_login_submitted();
    pump(150);
    assert!(!app.get_login_visible());
    drop(runtime);
    let runtime = login::setup_with_backend(&app, path.clone(), Arc::new(Rejected));
    pump(150);
    assert!(app.get_login_visible());
    assert!(app.get_login_status().contains("Saved sign-in"));
    let rejected: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    assert!(rejected["session"].is_null());
    assert_eq!(app.get_login_identifier(), "blender");
    app.set_login_password("wrong".into());
    app.invoke_login_submitted();
    pump(150);
    assert!(app.get_login_visible());
    assert!(!app.get_login_busy());
    assert!(app.get_login_status().contains("Invalid username"));
    app.invoke_login_signup();
    // Custom service adapters use production registration constraints.
    app.set_register_password("secret-demo-fixture".into());
    app.invoke_register_submitted();
    pump(180);
    assert!(app.get_register_visible());
    assert!(app.get_login_status().contains("already taken"));
    assert!(!app.get_login_busy());
    app.invoke_register_back();
    assert!(!app.get_register_visible());
    drop(runtime);
    let runtime = login::setup(&app, path.clone());
    window.set_size(slint::LogicalSize::new(720.0, 560.0));
    render(
        &window,
        std::env::temp_dir().join("shareview-login-narrow.ppm"),
    );
    app.invoke_login_signup();
    render(
        &window,
        std::env::temp_dir().join("shareview-register-narrow.ppm"),
    );
    app.set_register_password("not-saved".into());
    click(&app, 457.0, 418.0);
    assert!(!app.get_register_visible());
    assert!(app.get_register_password().is_empty());
    app.set_login_remember(false);
    app.set_login_password("demo".into());
    click(&app, 400.0, 273.0);
    app.window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed {
            text: slint::platform::Key::Return.into(),
        });
    pump(150);
    let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    assert_eq!(saved["remember"], false);
    assert_eq!(saved["identifier"], "");
    assert!(saved["session"].is_null());
    drop(runtime);
    let runtime = login::setup(&app, path.clone());
    assert!(app.get_login_visible());
    assert!(!app.get_login_busy());
    assert!(!app.get_login_remember());
    assert!(app.get_login_identifier().is_empty());
    assert!(app.get_login_password().is_empty());
    drop(runtime);
    // Legacy identifier-only preferences must request a fresh login.
    std::fs::write(&path, r#"{"remember":true,"identifier":"blender"}"#)?;
    let runtime = login::setup(&app, path.clone());
    assert!(app.get_login_visible());
    assert!(!app.get_login_busy());
    assert_eq!(app.get_login_identifier(), "blender");
    drop(runtime);
    std::fs::write(
        &path,
        r#"{"remember":true,"identifier":"blender","session":"invalid"}"#,
    )?;
    let runtime = login::setup(&app, path.clone());
    pump(150);
    assert!(app.get_login_visible());
    assert!(!app.get_login_busy());
    assert!(app.get_login_status().contains("expired"));
    let invalid: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    assert!(invalid["session"].is_null());
    drop(runtime);
    std::fs::write(&path, "malformed")?;
    let _runtime = login::setup(&app, path.clone());
    assert!(app.get_login_visible());
    assert!(!app.get_login_busy());
    assert!(app.get_login_identifier().is_empty());
    std::fs::remove_dir_all(folder)?;
    println!("Verified remembered session restore, Sign out, unchecked Remember me, legacy/invalid preferences, backend rejection, login/register controls and password non-persistence.");
    Ok(())
}
