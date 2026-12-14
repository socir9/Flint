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
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};
slint::include_modules!();
#[path = "../src/capture.rs"]
mod capture;
#[path = "../src/chat.rs"]
pub mod chat;
fn config_dir() -> PathBuf {
    std::env::temp_dir().join(format!("flint-settings-check-{}", std::process::id()))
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
fn render(window: &MinimalSoftwareWindow, path: &str) {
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
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone())))?;
    let folder = config_dir().join("screenshare");
    std::fs::create_dir_all(&folder)?;
    std::fs::write(
        folder.join("capture.json"),
        r#"{"resolution":"1920x1080","frame_rate":60,"capture_audio":false,"bitrate_bps":12000000,"codec":"av1"}"#,
    )?;
    let app = AppWindow::new()?;
    capture::setup(&app);
    let _chat = chat::setup(&app);
    app.set_page(2);
    window.set_size(slint::LogicalSize::new(1000.0, 740.0));
    app.show()?;
    assert!(!app.get_developer_options());
    assert_eq!(app.get_audio_input_volume(), 100.0);
    assert_eq!(app.get_resolution_index(), 2);
    app.set_settings_scroll_position(-1960.0);
    render(&window, "/tmp/flint-settings-developer.ppm");
    click(&app, 857.0, 407.0);
    assert!(app.get_developer_options());
    app.set_settings_scroll_position(-2460.0);
    render(&window, "/tmp/flint-settings-audio.ppm");
    click(&app, 606.0, 409.0);
    assert_eq!(
        app.get_audio_input_volume(),
        100.0,
        "native input gain remains unavailable"
    );
    app.set_audio_bitrate_index(3);
    app.set_audio_output_volume(60.0);
    app.invoke_audio_settings_changed();
    app.set_camera_quality_index(3);
    app.invoke_capture_settings_changed();
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(folder.join("capture.json"))?)?;
    assert_eq!(saved["developer_options"], true);
    assert_eq!(saved["audio_bitrate_bps"], 192000);
    assert_eq!(saved["output_volume"], 60.0);
    assert_eq!(saved["camera_resolution"], "1920x1080");
    assert_eq!(saved["resolution"], "1920x1080");
    assert_eq!(saved["frame_rate"], 60);
    app.set_developer_options(false);
    app.set_audio_input_volume(100.0);
    app.set_audio_output_volume(100.0);
    app.set_camera_quality_index(0);
    capture::setup(&app);
    assert!(app.get_developer_options());
    assert_eq!(app.get_audio_input_volume(), 100.0);
    assert_eq!(app.get_audio_output_volume(), 60.0);
    assert_eq!(app.get_camera_quality_index(), 3);
    app.set_settings_scroll_position(-3104.0);
    render(&window, "/tmp/flint-settings-camera.ppm");
    window.set_size(slint::LogicalSize::new(720.0, 560.0));
    app.set_settings_scroll_position(-3304.0);
    render(&window, "/tmp/flint-settings-camera-small.ppm");
    if std::env::var_os("FLINT_DEVICE_ACCEPTANCE").is_some() {
        app.set_microphone_ids(slint::ModelRc::new(slint::VecModel::from(vec![
            "flint-missing-test-device".into(),
        ])));
        app.set_microphone_index(0);
        app.invoke_microphone_check_toggled();
        assert!(app.get_microphone_check_active());
        let until = Instant::now() + Duration::from_secs(4);
        while app.get_microphone_check_active() && Instant::now() < until {
            pump(50);
        }
        assert!(!app.get_microphone_check_active());
        assert!(app.get_microphone_check_status().contains("Could not read"));
        app.invoke_microphone_check_toggled();
        app.invoke_microphone_check_toggled();
        assert!(!app.get_microphone_check_active());
        app.invoke_microphone_check_toggled();
        app.set_page(0);
        pump(100);
        assert!(!app.get_microphone_check_active());
    } else {
        println!(
            "NOT RUN: physical microphone acceptance; headless checks do not open host devices."
        );
    }
    std::fs::remove_dir_all(config_dir())?;
    println!("Verified developer toggle, audio sliders, persisted audio/camera preferences, old settings compatibility, responsive settings.");
    Ok(())
}
#[path = "support/profile.rs"]
mod profile;
