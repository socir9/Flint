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
    cell::Cell,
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
struct Headless {
    window: Rc<MinimalSoftwareWindow>,
    time: Rc<Cell<Duration>>,
}
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }

    fn duration_since_start(&self) -> Duration {
        self.time.get()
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
fn pump(time: &Cell<Duration>, ms: u64) {
    let start = Instant::now();
    let window_time = time.get();
    while start.elapsed() < Duration::from_millis(ms) {
        std::thread::sleep(Duration::from_millis(20));
        time.set(window_time + start.elapsed());
        slint::platform::update_timers_and_animations();
    }
}
fn draw(window: &MinimalSoftwareWindow) -> Vec<slint::Rgb8Pixel> {
    let size = window.window().size();
    let mut pixels = vec![slint::Rgb8Pixel::default(); size.width as usize * size.height as usize];
    window.window().request_redraw();
    window.draw_if_needed(|r| {
        r.render(&mut pixels, size.width as usize);
    });
    pixels
}

fn render(window: &MinimalSoftwareWindow, path: impl AsRef<std::path::Path>) {
    let size = window.window().size();
    let mut output = format!("P6\n{} {}\n255\n", size.width, size.height).into_bytes();
    for pixel in draw(window) {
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
    checks: Arc<AtomicUsize>,
    active_work: Arc<AtomicBool>,
    installs: Arc<AtomicUsize>,
}
impl updates::UpdateChecker for Available {
    fn check(&self, _: &str) -> Result<updates::CheckResult, String> {
        self.checks.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(80));
        Ok(updates::CheckResult::Available("0.3.0".into()))
    }
    fn install(&self, approve: &dyn Fn() -> bool) -> Result<(), String> {
        if self.installs.fetch_add(1, Ordering::SeqCst) == 0 {
            // Simulate work starting after preparation but before the final handoff.
            self.active_work.store(true, Ordering::SeqCst);
        }
        if !approve() {
            return Err("Synthetic safe-restart guard blocked commit.".into());
        }
        Ok(())
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let time = Rc::new(Cell::new(Duration::ZERO));
    slint::platform::set_platform(Box::new(Headless {
        window: window.clone(),
        time: time.clone(),
    }))?;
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
    pump(&time, 160);
    assert!(!app.get_updates_scanning());
    assert!(app
        .get_updates_status()
        .contains("signature verification rejected"));
    assert!(!app.get_updates_ready());
    drop(runtime);
    let checks = Arc::new(AtomicUsize::new(0));
    let installs = Arc::new(AtomicUsize::new(0));
    let active_work = Arc::new(AtomicBool::new(false));
    let guard_work = active_work.clone();
    let runtime = updates::setup_with_checker_and_activity_guard(
        &app,
        Arc::new(Available {
            checks: checks.clone(),
            active_work: active_work.clone(),
            installs: installs.clone(),
        }),
        Arc::new(move || guard_work.load(Ordering::SeqCst)),
    );
    app.invoke_updates_scan();
    assert!(app.get_updates_scanning());
    pump(&time, 180);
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
    click(&app, 1050.0, 230.0);
    assert!(app.get_updates_scanning());
    assert!(!app.get_updates_installing());
    pump(&time, 200);
    assert_eq!(checks.load(Ordering::SeqCst), 2);
    assert!(app.get_updates_ready());
    assert_eq!(
        installs.load(Ordering::SeqCst),
        0,
        "Active call must block restart"
    );
    assert!(app.get_updates_status().contains("after the call"));
    app.invoke_updates_install();
    app.set_call_active(false);
    pump(&time, 200);
    assert_eq!(checks.load(Ordering::SeqCst), 3);
    assert_eq!(installs.load(Ordering::SeqCst), 0);
    assert!(!runtime.restart_requested());
    active_work.store(true, Ordering::SeqCst);
    app.invoke_updates_install();
    pump(&time, 100);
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
    // The first frame starts the 105 ms compact layout animation.
    // Click the narrow button after the transition, regardless of render speed.
    draw(&window);
    time.set(time.get() + Duration::from_millis(150));
    slint::platform::update_timers_and_animations();
    render(
        &window,
        std::env::temp_dir().join("screenshare-updates-narrow.ppm"),
    );
    click(&app, 460.0, 315.0);
    assert!(app.get_updates_scanning());
    // A transfer starting during the fresh check blocks preparation.
    active_work.store(true, Ordering::SeqCst);
    pump(&time, 240);
    assert_eq!(checks.load(Ordering::SeqCst), 4);
    assert_eq!(installs.load(Ordering::SeqCst), 0);
    assert!(!app.get_updates_installing());
    active_work.store(false, Ordering::SeqCst);
    // A click during a background check joins it, without a second download.
    app.invoke_updates_scan();
    app.invoke_updates_install();
    app.invoke_updates_install();
    pump(&time, 360);
    assert_eq!(checks.load(Ordering::SeqCst), 5);
    assert!(!app.get_updates_scanning());
    assert_eq!(installs.load(Ordering::SeqCst), 1);
    assert!(!app.get_updates_restarting());
    assert!(app.get_updates_status().contains("guard blocked commit"));
    active_work.store(false, Ordering::SeqCst);
    assert!(!app.get_updates_ready());
    click(&app, 460.0, 315.0);
    pump(&time, 360);
    assert_eq!(checks.load(Ordering::SeqCst), 6);
    assert_eq!(installs.load(Ordering::SeqCst), 2);
    assert!(app.get_updates_restarting());
    assert!(runtime.restart_requested());
    app.invoke_updates_install();
    pump(&time, 100);
    assert_eq!(
        installs.load(Ordering::SeqCst),
        2,
        "Committed restart must not repeat installation"
    );
    println!("PASS: headless updates navigation, failed signature fixture, verified-ready state, download-only checking, active-call/transfer guards, one-click fresh check, joining background downloads, pre-commit activity race cancellation and explicit restart freeze; synthetic helper fixture only, no live feed or installed profile accessed.");
    Ok(())
}
