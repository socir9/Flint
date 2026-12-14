//! Actual login UI + production Linux session store; synthetic account only.
#![cfg(target_os = "linux")]
use slint::{platform::{software_renderer::{MinimalSoftwareWindow, RepaintBufferType}, Platform, WindowAdapter}};
use screenshare::network::vault::{SecretStore, SystemVault};
use std::{rc::Rc, sync::{Arc, atomic::{AtomicBool, Ordering}}, time::{Duration, Instant}};
slint::include_modules!();
#[allow(dead_code)]
#[path = "../src/login.rs"]
mod login;

struct Headless;
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer))
    }
}
struct Account {
    store: Arc<dyn SecretStore>,
    remember: AtomicBool,
}
impl login::LoginBackend for Account {
    fn login(&self, identifier: &str, password: &str) -> Result<(), String> {
        assert_eq!(identifier, "fixture");
        assert_eq!(password, "owned-password");
        if self.remember.load(Ordering::Acquire) { self.store.write("owned-refresh-session") } else { self.store.clear() }
    }
    fn remembered_session(&self, _: &str) -> Result<Option<String>, String> { Ok(Some("flint-session-v1".into())) }
    fn restore_session(&self, _: &str, session: &str) -> Result<(), String> {
        assert_eq!(session, "flint-session-v1");
        if self.store.read()?.as_deref() == Some("owned-refresh-session") { Ok(()) } else { Err("Expired".into()) }
    }
    fn restore_without_marker(&self) -> bool { true }
    fn restore_on_startup(&self, _: &str, _: Option<&str>) -> Result<bool, String> {
        Ok(self.store.read()?.as_deref() == Some("owned-refresh-session"))
    }
    fn set_remember(&self, remember: bool) {
        self.remember.store(remember, Ordering::Release);
    }
    fn logout(&self) -> Result<(), String> {
        self.store.clear()
    }
}
fn wait(app: &AppWindow) {
    let until = Instant::now() + Duration::from_secs(3);
    while app.get_login_busy() {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(20));
        slint::platform::update_timers_and_animations();
    }
}
#[test]
fn remember_me_reopens_the_app_and_logout_or_unchecking_prevents_restoration() {
    slint::platform::set_platform(Box::new(Headless)).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("login.json");
    let account = || Arc::new(Account {
        store: SystemVault::for_profile("owned-fixture".into(), directory.path().into()),
        remember: AtomicBool::new(true),
    });
    let app = AppWindow::new().unwrap();
    let runtime = login::setup_with_backend(&app, path.clone(), account());
    wait(&app);
    app.set_login_identifier("fixture".into());
    app.set_login_password("owned-password".into());
    app.set_login_remember(true);
    app.invoke_login_submitted();
    wait(&app);
    assert!(!app.get_login_visible());
    let prefs = std::fs::read_to_string(&path).unwrap();
    assert!(!prefs.contains("owned-password"));
    assert!(!prefs.contains("owned-refresh-session"));
    drop(runtime);
    // The UI marker is expendable; the server session store is authoritative.
    let mut preference: serde_json::Value = serde_json::from_str(&prefs).unwrap();
    preference["session"] = serde_json::Value::Null;
    std::fs::write(&path, serde_json::to_vec(&preference).unwrap()).unwrap();
    drop(app);
    let app = AppWindow::new().unwrap();
    let runtime = login::setup_with_backend(&app, path.clone(), account());
    wait(&app);
    assert!(!app.get_login_visible(), "remembered session should bypass login");
    app.invoke_login_signed_out();
    assert!(app.get_login_visible());
    assert!(account().store.read().unwrap().is_none());
    drop(runtime);
    let runtime = login::setup_with_backend(&app, path.clone(), account());
    wait(&app);
    assert!(app.get_login_visible());
    wait(&app);
    app.set_login_identifier("fixture".into());
    app.set_login_password("owned-password".into());
    app.set_login_remember(false);
    app.invoke_login_submitted();
    wait(&app);
    assert!(!app.get_login_visible());
    drop(runtime);
    let _runtime = login::setup_with_backend(&app, path, account());
    assert!(app.get_login_visible());
    assert!(!app.get_login_remember());
    assert!(account().store.read().unwrap().is_none());

    struct FailedLogout;
    impl login::LoginBackend for FailedLogout {
        fn login(&self, _: &str, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn logout(&self) -> Result<(), String> {
            Err("Owned protected storage failure".into())
        }
    }
    let fallback = directory.path().join("failed-logout.json");
    let _failed = login::setup_with_backend(&app, fallback.clone(), Arc::new(FailedLogout));
    app.set_login_visible(false);
    app.set_login_remember(true);
    app.invoke_login_signed_out();
    assert!(app.get_login_visible());
    assert!(!app.get_login_remember());
    assert_eq!(app.get_login_status(), "Owned protected storage failure");
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fallback).unwrap()).unwrap();
    assert_eq!(saved["remember"], false);
}
