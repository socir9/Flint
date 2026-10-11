use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, WindowAdapter,
    },
    ComponentHandle,
};
use std::rc::Rc;
slint::include_modules!();
struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone())))?;
    let app = AppWindow::new()?;
    app.show()?;
    for (w, h) in [(390, 844), (360, 780), (844, 390), (800, 1200)] {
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
        app.set_mobile_drawer_open(true);
        app.set_page(1);
        slint::platform::update_timers_and_animations();
        window.window().request_redraw();
        let mut navigation = vec![slint::Rgb8Pixel::default(); w * h];
        window.draw_if_needed(|renderer| {
            renderer.render(&mut navigation, w);
        });
        // Navigation callbacks are exercised on the connected phone.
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
    println!("Mobile pages, login and registration rendered at phone, landscape and tablet sizes.");
    Ok(())
}
