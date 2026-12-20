use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, WindowAdapter,
    },
    ComponentHandle,
};
use std::{cell::RefCell, rc::Rc};
use screenshare::ui::AppWindow;
struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
fn snapshot(window: &MinimalSoftwareWindow) -> Vec<slint::Rgb8Pixel> {
    window.window().request_redraw();
    let mut pixels = vec![slint::Rgb8Pixel::default(); 960 * 740];
    window.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, 960);
    });
    pixels
}
#[test]
fn active_call_renders_operation_errors() -> Result<(), Box<dyn std::error::Error>> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone())))?;
    let app = AppWindow::new()?;
    window.set_size(slint::LogicalSize::new(960.0, 740.0));
    app.set_login_visible(false);
    app.set_page(0);
    app.set_call_active(true);
    app.set_call_connected(true);
    app.show()?;
    let normal = snapshot(&window);
    app.set_calling_feedback("Screen sharing failed. Retry the operation.".into());
    let error = snapshot(&window);
    assert!(normal != error, "call failures must be visible to the user");
    app.set_calling_feedback("".into());
    assert!(
        normal == snapshot(&window),
        "clearing an error restores the call UI"
    );
    app.set_call_capture_status("Camera: permission pending · Screen: starting".into());
    assert!(!app.get_call_camera() && !app.get_call_sharing());
    assert!(
        normal != snapshot(&window),
        "pending capture must be visible before tracks are active"
    );
    app.set_call_capture_status("".into());
    assert_eq!(normal, snapshot(&window));
    let visibility = Rc::new(RefCell::new(Vec::new()));
    let observed = visibility.clone();
    app.on_call_video_visibility_changed(move |visible| observed.borrow_mut().push(visible));
    app.set_call_remote_sharing(true);
    slint::platform::update_timers_and_animations();
    app.set_page(1);
    slint::platform::update_timers_and_animations();
    app.set_page(0);
    slint::platform::update_timers_and_animations();
    app.set_call_active(false);
    slint::platform::update_timers_and_animations();
    assert_eq!(*visibility.borrow(), [true, false, true, false]);
    Ok(())
}
