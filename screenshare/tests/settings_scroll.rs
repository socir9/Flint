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
#[test]
fn settings_wheel_speed_is_consistent_through_capture() -> Result<(), Box<dyn std::error::Error>> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone())))?;
    let app = AppWindow::new()?;
    app.set_page(2);
    window.set_size(slint::LogicalSize::new(1000.0, 740.0));
    app.show()?;
    let mut wheel_step = None;
    for (name, offset, x, y) in [
        ("Appearance blank", 0.0, 950.0, 400.0),
        ("Appearance theme button", 0.0, 500.0, 400.0),
        ("Capture blank", -900.0, 950.0, 400.0),
        ("Capture card heading", -900.0, 500.0, 390.0),
        ("Capture resolution dropdown", -900.0, 500.0, 460.0),
        ("Capture frame rate dropdown", -1000.0, 500.0, 550.0),
        ("Capture audio toggle", -1000.0, 845.0, 650.0),
        ("Developer toggle", -1700.0, 845.0, 400.0),
        ("Audio bitrate dropdown", -2000.0, 500.0, 450.0),
        ("Input volume slider", -2200.0, 500.0, 410.0),
        ("Output volume slider", -2400.0, 500.0, 410.0),
        ("App volume slider", -2468.0, 500.0, 432.0),
        ("Microphone check button", -2644.0, 815.0, 410.0),
        ("Camera dropdown", -2794.0, 500.0, 540.0),
        ("Notification sound button", -3604.0, 380.0, 468.0),
        ("Ringtone sound button", -3654.0, 380.0, 562.0),
        ("Busy sound button", -3704.0, 380.0, 656.0),
    ] {
        app.set_settings_scroll_position(offset);
        app.window()
            .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
                position: slint::LogicalPosition::new(x, y),
                delta_x: 0.0,
                delta_y: -10.0,
            });
        let actual = app.get_settings_scroll_position();
        let step = actual - offset;
        let expected_step = *wheel_step.get_or_insert(step);
        assert_eq!(
            step, -10.0,
            "Settings must use precise pixel deltas without amplification"
        );
        assert!(
            step < 0.0,
            "{name}: wheel must move immediately (offset={offset}, actual={actual}, range={})",
            app.get_settings_scroll_range()
        );
        assert_eq!(step, expected_step, "{name}: inconsistent wheel movement");
    }
    // Repeat with a stationary pointer as content moves under it.
    app.set_settings_scroll_position(0.0);
    for step in 1..=30 {
        app.window()
            .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
                position: slint::LogicalPosition::new(950.0, 400.0),
                delta_x: 0.0,
                delta_y: -10.0,
            });
        assert_eq!(
            app.get_settings_scroll_position(),
            wheel_step.unwrap() * step as f32
        );
    }
    Ok(())
}
