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
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
slint::include_modules!();
#[path = "../src/updates.rs"]
pub mod updates;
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

struct Rejected;
impl updates::UpdateChecker for Rejected {
    fn check(&self, _: &str) -> Result<updates::CheckResult, String> {
        Err("Synthetic signature verification rejected the update.".into())
    }
}
struct Available {
    installs: Arc<AtomicUsize>,
}
impl updates::UpdateChecker for Available {
    fn check(&self, _: &str) -> Result<updates::CheckResult, String> {
        std::thread::sleep(Duration::from_millis(80));
        Ok(updates::CheckResult::Available("0.3.0".into()))
    }
    fn install(&self, approve: &dyn Fn() -> bool) -> Result<(), String> {
        self.installs.fetch_add(1, Ordering::SeqCst);
        if !approve() {
            return Err("Synthetic safe-restart guard blocked commit.".into());
        }
        Ok(())
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone())))?;
    let app = AppWindow::new()?;
    let runtime = updates::setup_with_checker(&app, Arc::new(Rejected));
    window.set_size(slint::LogicalSize::new(1200.0, 800.0));
    app.show()?;
    click(&app, 100.0, 305.0);
    assert_eq!(app.get_page(), 4);
    render(
        &window,
        std::env::temp_dir().join("screenshare-updates-wide.ppm"),
    );
    click(&app, 1050.0, 230.0);
    assert!(app.get_updates_scanning());
    pump(160);
    assert!(!app.get_updates_scanning());
    assert!(app
        .get_updates_status()
        .contains("signature verification rejected"));
    assert!(!app.get_updates_ready());
    drop(runtime);
    let installs = Arc::new(AtomicUsize::new(0));
    let active_work = Arc::new(AtomicBool::new(false));
    let guard_work = active_work.clone();
    let runtime = updates::setup_with_checker_and_activity_guard(
        &app,
        Arc::new(Available {
            installs: installs.clone(),
        }),
        Arc::new(move || guard_work.load(Ordering::SeqCst)),
    );
    app.invoke_updates_scan();
    assert!(app.get_updates_scanning());
    pump(180);
    assert!(app
        .get_updates_status()
        .contains("0.3.0 is verified and ready"));
    assert!(app.get_updates_ready());
    assert_eq!(
        installs.load(Ordering::SeqCst),
        0,
        "Checking must never authorize restart"
    );
    app.set_call_active(true);
    app.invoke_updates_install();
    pump(100);
    assert_eq!(
        installs.load(Ordering::SeqCst),
        0,
        "Active call must block restart"
    );
    assert!(app.get_updates_status().contains("Finish the active call"));
    app.set_call_active(false);
    active_work.store(true, Ordering::SeqCst);
    app.invoke_updates_install();
    pump(100);
    assert_eq!(
        installs.load(Ordering::SeqCst),
        0,
        "Active transfer must block preparation"
    );
    assert!(app
        .get_updates_status()
        .contains("Finish the active transfer"));
    active_work.store(false, Ordering::SeqCst);
    app.set_updates_status("".into());
    window.set_size(slint::LogicalSize::new(720.0, 560.0));
    render(
        &window,
        std::env::temp_dir().join("screenshare-updates-narrow.ppm"),
    );
    click(&app, 460.0, 315.0);
    assert!(app.get_updates_scanning());
    // Transfer starts after preparation was requested, before the UI commits.
    active_work.store(true, Ordering::SeqCst);
    pump(180);
    assert!(!app.get_updates_scanning());
    assert_eq!(installs.load(Ordering::SeqCst), 1);
    assert!(!app.get_updates_restarting());
    assert!(app.get_updates_status().contains("guard blocked commit"));
    active_work.store(false, Ordering::SeqCst);
    app.invoke_updates_install();
    pump(180);
    assert_eq!(installs.load(Ordering::SeqCst), 2);
    assert!(app.get_updates_restarting());
    assert!(runtime.restart_requested());
    app.invoke_updates_install();
    pump(100);
    assert_eq!(
        installs.load(Ordering::SeqCst),
        2,
        "Committed restart must not repeat installation"
    );
    println!("PASS: headless updates navigation, failed signature fixture, verified-ready state, download-only checking, active-call/transfer guards, pre-commit activity race cancellation and explicit restart freeze; synthetic helper fixture only, no live feed or installed profile accessed.");
    Ok(())
}
