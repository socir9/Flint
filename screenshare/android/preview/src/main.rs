use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, WindowAdapter,
    },
    ComponentHandle,
};
use std::{cell::Cell, rc::Rc, time::Duration};
use flint_mobile_layout_check::ui::*;
struct Headless(Rc<MinimalSoftwareWindow>, Rc<Cell<Duration>>);
#[path = "../../src/attachment_actions.rs"]
mod attachment_actions;
#[path = "../../src/media_state.rs"]
mod media_state;
mod ui_audit;
fn click(window: &slint::Window, x: f32, y: f32) {
    use slint::platform::{PointerEventButton, WindowEvent};
    let position = slint::LogicalPosition::new(x, y);
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed {
        position,
        button: PointerEventButton::Left,
    });
    window.dispatch_event(WindowEvent::PointerReleased {
        position,
        button: PointerEventButton::Left,
    });
}
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
    fn duration_since_start(&self) -> Duration {
        self.1.get()
    }
}
fn advance(clock: &Cell<Duration>, millis: u64) {
    clock.set(clock.get() + Duration::from_millis(millis));
    slint::platform::update_timers_and_animations();
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    if let Some(out) = std::env::args().skip_while(|v| v != "--ui-audit").nth(1) {
        return ui_audit::run(std::path::Path::new(&out));
    }
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let clock = Rc::new(Cell::new(Duration::from_secs(1)));
    slint::platform::set_platform(Box::new(Headless(window.clone(), clock.clone())))?;
    let app = AppWindow::new()?;
    app.show()?;
    for (w, h) in [(390, 844), (360, 780), (844, 390), (800, 1200)] {
        app.set_login_visible(false);
        window.set_size(slint::LogicalSize::new(w as f32, h as f32));
        for page in 0..5 {
            app.set_page(page);
            window.window().request_redraw();
            let mut pixels = vec![slint::Rgb8Pixel::default(); w * h];
            window.draw_if_needed(|renderer| {
                renderer.render(&mut pixels, w);
            });
            assert!(pixels.iter().any(|p| p.r > 50 || p.g > 50 || p.b > 50));
        }
        // Exercise the same touch targets as a phone, including selecting the
        // current page: its changed callback cannot close the drawer for us.
        for (index, page) in [0, 1, 2, 4].into_iter().enumerate() {
            app.set_page(page);
            click(app.window(), 28.0, 28.0);
            assert!(app.get_mobile_drawer_open(), "navigation must open");
            app.get_mobile_drawer_progress();
            advance(&clock, 175);
            app.window()
                .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
                    position: slint::LogicalPosition::new(240.0, 200.0),
                    delta_x: 0.0,
                    delta_y: 1000.0,
                });
            let nav_y = if h - 56 < 400 { 60.0 } else { 104.0 };
            let scroll = if index >= 2 {
                app.window()
                    .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
                        position: slint::LogicalPosition::new(240.0, 200.0),
                        delta_x: 0.0,
                        delta_y: -1000.0,
                    });
                (228.0 - (h as f32 - 56.0 - nav_y - 92.0)).max(0.0)
            } else {
                0.0
            };
            click(
                app.window(),
                100.0,
                56.0 + nav_y + 27.0 + index as f32 * 58.0 - scroll,
            );
            assert_eq!(app.get_page(), page, "navigation destination");
            assert!(!app.get_mobile_drawer_open(), "selection must close drawer");
        }
        click(app.window(), 28.0, 28.0);
        app.get_mobile_drawer_progress();
        advance(&clock, 175);
        click(app.window(), w as f32 - 20.0, 100.0);
        assert!(
            !app.get_mobile_drawer_open(),
            "outside tap must close drawer"
        );
        slint::platform::update_timers_and_animations();
        window.window().request_redraw();
        let mut navigation = vec![slint::Rgb8Pixel::default(); w * h];
        window.draw_if_needed(|renderer| {
            renderer.render(&mut navigation, w);
        });
        app.set_login_visible(true);
        app.set_register_visible(true);
        window.window().request_redraw();
        let mut pixels = vec![slint::Rgb8Pixel::default(); w * h];
        window.draw_if_needed(|renderer| {
            renderer.render(&mut pixels, w);
        });
        app.set_register_visible(false);
        app.set_login_visible(false);
    }
    println!("Mobile pages, login and registration rendered; touch navigation passed at phone, landscape and tablet sizes.");
    Ok(())
}
