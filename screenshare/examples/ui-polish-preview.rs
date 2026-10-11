//! Bounded regression and actual software-rendered visual acceptance.
#[path = "../src/login.rs"]
pub mod login;
#[path = "support/outputs.rs"]
mod outputs;
#[path = "../src/process.rs"]
pub mod process;
#[path = "../src/profile.rs"]
pub mod profile;
use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, WindowAdapter,
    },
    ComponentHandle, ModelRc, VecModel,
};
use std::{rc::Rc, sync::Arc, time::Duration};
slint::include_modules!();
struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
struct Restore(bool);
impl login::LoginBackend for Restore {
    fn login(&self, _: &str, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn restore_session(&self, _: &str, session: &str) -> Result<(), String> {
        assert_eq!(session, "system-vault-v1");
        if self.0 {
            Ok(())
        } else {
            Err("The system keyring is temporarily locked.".into())
        }
    }
}
fn pump() {
    for _ in 0..8 {
        std::thread::sleep(Duration::from_millis(20));
        slint::platform::update_timers_and_animations();
    }
}
fn render(window: &MinimalSoftwareWindow, name: &str) {
    slint::platform::update_timers_and_animations();
    let size = window.window().size();
    let mut pixels = vec![slint::Rgb8Pixel::default(); (size.width * size.height) as usize];
    window.request_redraw();
    window.draw_if_needed(|r| {
        r.render(&mut pixels, size.width as usize);
    });
    let mut bytes = format!("P6\n{} {}\n255\n", size.width, size.height).into_bytes();
    for p in pixels {
        bytes.extend_from_slice(&[p.r, p.g, p.b]);
    }
    outputs::save(name, &bytes).unwrap();
    slint::platform::update_timers_and_animations();
}
fn click(app: &AppWindow, x: f32, y: f32) {
    let position = slint::LogicalPosition::new(x, y);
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
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone())))?;
    let folder = tempfile::tempdir()?;
    let prefs = folder.path().join("login.json");
    std::fs::write(
        &prefs,
        r#"{"remember":true,"identifier":"fixture","session":"system-vault-v1"}"#,
    )?;
    let app = AppWindow::new()?;
    let failed = login::setup_with_backend(&app, prefs.clone(), Arc::new(Restore(false)));
    window.set_size(slint::LogicalSize::new(1200.0, 800.0));
    app.show()?;
    pump();
    assert!(app.get_login_visible());
    assert!(
        std::fs::read_to_string(&prefs)?.contains("system-vault-v1"),
        "temporary failure must retain the nonsecret restart marker"
    );
    render(&window, "login-remember.ppm");
    // Clicking the text toggles the checkbox; keyboard Space still works.
    click(&app, 480.0, 443.0);
    assert!(!app.get_login_remember());
    app.window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed { text: " ".into() });
    app.window()
        .dispatch_event(slint::platform::WindowEvent::KeyReleased { text: " ".into() });
    assert!(app.get_login_remember());
    render(&window, "login-keyboard-focus.ppm");
    drop(failed);
    let restored = login::setup_with_backend(&app, prefs.clone(), Arc::new(Restore(true)));
    pump();
    assert!(
        !app.get_login_visible(),
        "next startup must retry and restore the session"
    );
    profile::setup_at(&app, folder.path().join("profile.json"));
    let mut source = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(200, 100);
    for (i, p) in source.make_mut_slice().iter_mut().enumerate() {
        *p = slint::Rgba8Pixel {
            r: if i % 200 < 50 { 255 } else { 30 },
            g: 160,
            b: 220,
            a: 255,
        };
    }
    let image = slint::Image::from_rgba8(source);
    let circle = app
        .global::<ProfileRendering>()
        .invoke_circle(image.clone())
        .to_rgba8()
        .unwrap();
    assert_eq!(circle.width(), circle.height());
    assert_eq!(circle.as_slice()[0].a, 0);
    assert_eq!(circle.as_slice()[5050].r, 30);
    app.set_profile_picture(image);
    app.set_profile_has_picture(true);
    app.set_page(3);
    render(&window, "profile-gradient.ppm");
    app.set_profile_style(0);
    render(&window, "profile-solid.ppm");
    window.set_size(slint::LogicalSize::new(720.0, 560.0));
    render(&window, "profile-small.ppm");
    app.set_page(2);
    render(&window, "settings-top-small.ppm");
    app.set_settings_scroll_position(-app.get_settings_scroll_range());
    render(&window, "settings-bottom-small.ppm");
    let reset = Rc::new(std::cell::Cell::new(false));
    let observed = reset.clone();
    app.on_sounds_reset(move || observed.set(true));
    let y = 32.0 + 4390.0 - app.get_settings_scroll_range() + 20.0;
    click(&app, 330.0, y);
    assert!(
        reset.get(),
        "last Settings button must remain reachable at minimum window size"
    );
    app.set_page(1);
    app.set_chat_messages(ModelRc::new(VecModel::from(vec![
        ChatMessage {
            body: "Incoming message".into(),
            author: "Fixture".into(),
            time: "12:00".into(),
            ..Default::default()
        },
        ChatMessage {
            body: "Outgoing message".into(),
            outgoing: true,
            time: "12:01".into(),
            ..Default::default()
        },
    ])));
    render(&window, "chat-no-plus.ppm");
    app.invoke_login_signed_out();
    assert!(app.get_login_visible());
    assert!(
        !std::fs::read_to_string(&prefs)?.contains("system-vault-v1"),
        "logout must erase the restart marker"
    );
    drop(restored);
    println!("PASS: actual headless UI renders, circular image center crop, checkbox text/keyboard, Settings last button, transient restoration retry and logout marker.");
    Ok(())
}
fn config_dir() -> std::path::PathBuf {
    std::env::temp_dir().join("unused-ui-polish-config")
}
