#[path = "support/outputs.rs"]
mod preview_outputs;
#[path = "../src/process.rs"]
pub mod process;
use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, WindowAdapter,
    },
    ComponentHandle, Model,
};
use std::{cell::RefCell, rc::Rc};
slint::include_modules!();
#[path = "../src/chat.rs"]
pub mod chat;
struct Headless(Rc<MinimalSoftwareWindow>, Rc<RefCell<String>>);
impl Platform for Headless {
    fn set_clipboard_text(&self, text: &str, _: slint::platform::Clipboard) {
        *self.1.borrow_mut() = text.into();
    }
    fn clipboard_text(&self, _: slint::platform::Clipboard) -> Option<String> {
        Some(self.1.borrow().clone())
    }
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
fn render(
    window: &MinimalSoftwareWindow,
    width: usize,
    height: usize,
    path: &str,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut pixels = vec![slint::Rgb8Pixel::default(); width * height];
    window.window().request_redraw();
    window.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, width);
    });
    let mut data = format!("P6\n{width} {height}\n255\n").into_bytes();
    for pixel in pixels {
        data.extend_from_slice(&[pixel.r, pixel.g, pixel.b]);
    }
    preview_outputs::save(path, &data)?;
    Ok(data)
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
fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var_os("FLINT_CALL_NATIVE").is_some() {
        let app = AppWindow::new()?;
        let _runtime = chat::setup(&app);
        app.invoke_start_clicked();
        let share = std::env::var_os("FLINT_CALL_NATIVE_SHARE").is_some();
        let peer = if share { "ren" } else { "mika" };
        app.invoke_call_selected(peer.into());
        app.invoke_call_requested(peer.into());
        app.window()
            .set_size(slint::LogicalSize::new(1400.0, 920.0));
        app.show()?;
        let weak = app.as_weak();
        slint::Timer::single_shot(
            std::time::Duration::from_millis(if share { 3400 } else { 200 }),
            move || {
                slint::invoke_from_event_loop(move || {
                    let app = weak.upgrade().unwrap();
                    if share {
                        assert!(app.get_call_remote_sharing());
                        app.invoke_call_fullscreen_toggled();
                        assert!(app.window().is_fullscreen());
                        app.invoke_call_fullscreen_toggled();
                        assert!(!app.window().is_fullscreen());
                        app.set_call_volumes_open(true);
                    }
                    let snapshot = app.window().take_snapshot().unwrap();
                    let mut data = format!("P6\n{} {}\n255\n", snapshot.width(), snapshot.height())
                        .into_bytes();
                    for p in snapshot.as_slice() {
                        data.extend_from_slice(&[p.r, p.g, p.b]);
                    }
                    std::fs::write("/tmp/flint-calling-native.ppm", data).unwrap();
                    slint::quit_event_loop().unwrap();
                })
                .unwrap();
            },
        );
        slint::run_event_loop()?;
        return Ok(());
    }
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(
        window.clone(),
        Rc::new(RefCell::new(String::new())),
    )))?;
    let app = AppWindow::new()?;
    let runtime = chat::setup(&app);
    window.set_size(slint::LogicalSize::new(1200.0, 800.0));
    app.show()?;
    render(&window, 1200, 800, "/tmp/flint-call-home.ppm")?;
    click(&app, 708.0, 480.0);
    assert!(app.get_call_open());
    assert_eq!(app.get_call_contacts().row_count(), 4);
    assert_eq!(app.get_call_selected_id(), "alex");
    render(&window, 1200, 800, "/tmp/flint-call.ppm")?;
    click(&app, 470.0, 415.0);
    assert_eq!(app.get_call_selected_id(), "kai");
    assert!(!app.get_call_can_start());
    click(&app, 700.0, 615.0);
    assert!(app.get_call_open());
    click(&app, 500.0, 258.0);
    app.window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed { text: "ReN".into() });
    assert_eq!(app.get_call_contacts().row_count(), 1);
    assert_eq!(app.get_call_selected_id(), "ren");
    assert!(app.get_call_can_start());
    render(&window, 1200, 800, "/tmp/flint-call-search.ppm")?;
    click(&app, 700.0, 615.0);
    assert!(!app.get_call_open());
    assert!(app.get_call_active());
    assert_eq!(app.get_call_peer().id, "ren");
    let before_wave = render(&window, 1200, 800, "/tmp/flint-calling.ppm")?;
    let phase = app.get_call_wave_phase();
    std::thread::sleep(std::time::Duration::from_millis(200));
    slint::platform::update_timers_and_animations();
    let after_wave = render(&window, 1200, 800, "/tmp/flint-calling-wave.ppm")?;
    assert_ne!(app.get_call_wave_phase(), phase);
    assert!(before_wave != after_wave, "calling wave must animate");
    click(&app, 548.0, 540.0);
    assert!(app.get_call_muted());
    click(&app, 628.0, 540.0);
    assert!(app.get_call_camera());
    app.set_monitor_ids(slint::ModelRc::new(slint::VecModel::from(vec![
        "".into(),
        "DP-2".into(),
    ])));
    app.set_microphone_ids(slint::ModelRc::new(slint::VecModel::from(vec![
        "usb-mic".into()
    ])));
    app.set_monitor_index(1);
    app.set_microphone_index(0);
    app.set_microphone_preferred_id("usb-mic".into());
    app.set_resolution_index(3);
    app.set_framerate_index(3);
    app.set_capture_audio(false);
    app.set_bitrate_index(5);
    app.set_codec_index(2);
    assert_eq!(
        chat::CaptureSettings::from_app(&app),
        chat::CaptureSettings {
            monitor: "DP-2".into(),
            microphone: "usb-mic".into(),
            resolution: "2560x1440".into(),
            frame_rate: 120,
            capture_audio: false,
            bitrate_bps: 12_000_000,
            codec: "av1".into(),
            audio: chat::capture_settings::AudioSettings {
                microphone: "usb-mic".into(),
                ..Default::default()
            },
        }
    );
    click(&app, 708.0, 540.0);
    assert!(app.get_call_sharing());
    assert!(app
        .get_calling_feedback()
        .contains("2560x1440 · 120 fps · AV1 · audio off"));
    app.set_developer_options(true);
    app.set_call_stream_diagnostics(
        "Ping: — ms · Packets: — · Lost: —\nBitrate: — · FPS: —".into(),
    );
    let empty_preview = render(&window, 1200, 800, "/tmp/flint-call-self-preview-empty.ppm")?;
    app.set_call_local_preview(slint::Image::load_from_svg_data(include_bytes!(
        "../ui/avatars/alex.svg"
    ))?);
    app.set_call_local_preview_status("".into());
    let frame_preview = render(&window, 1200, 800, "/tmp/flint-call-self-preview-frame.ppm")?;
    assert!(
        empty_preview != frame_preview,
        "local preview must render the supplied frame"
    );
    click(&app, 788.0, 744.0);
    render(&window, 1200, 800, "/tmp/flint-calling-options.ppm")?;
    click(&app, 1000.0, 700.0);
    window.set_size(slint::LogicalSize::new(720.0, 560.0));
    render(&window, 720, 560, "/tmp/flint-calling-small.ppm")?;
    app.set_page(2);
    assert_eq!(app.get_call_wave_phase(), 0.0);
    app.set_page(0);
    app.invoke_call_ended();
    assert!(!app.get_call_active());
    assert!(!app.get_call_muted() && !app.get_call_camera() && !app.get_call_sharing());
    assert_eq!(app.get_call_wave_phase(), 0.0);
    window.set_size(slint::LogicalSize::new(1200.0, 800.0));
    app.invoke_start_clicked();
    app.invoke_call_selected("mika".into());
    app.invoke_call_requested("mika".into());
    assert!(app.get_call_active());
    render(&window, 1200, 800, "/tmp/flint-calling-mika.ppm")?;
    click(&app, 868.0, 540.0);
    assert!(!app.get_call_active());
    app.invoke_start_clicked();
    app.invoke_call_searched("does-not-exist".into());
    assert_eq!(app.get_call_contacts().row_count(), 0);
    assert!(!app.get_call_can_start());
    render(&window, 1200, 800, "/tmp/flint-call-empty.ppm")?;
    app.invoke_call_searched("".into());
    for (index, name) in ["zane", "lily", "noah", "chy", "sora", "sam", "june", "pat"]
        .iter()
        .enumerate()
    {
        runtime
            .events
            .send(chat::ChatEvent::ContactUpsert(chat::Contact {
                id: (*name).into(),
                name: (*name).into(),
                presence: chat::Presence::Online,
                avatar: index % 4,
                avatar_path: None,
                unread: 0,
            }))?;
    }
    std::thread::sleep(std::time::Duration::from_millis(60));
    slint::platform::update_timers_and_animations();
    assert_eq!(app.get_call_contacts().row_count(), 12);
    render(&window, 1200, 800, "/tmp/flint-call-many.ppm")?;
    window.set_size(slint::LogicalSize::new(720.0, 560.0));
    render(&window, 720, 560, "/tmp/flint-call-small.ppm")?;
    for _ in 0..4 {
        app.window()
            .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
                position: slint::LogicalPosition::new(650.0, 300.0),
                delta_x: 0.0,
                delta_y: -40.0,
            });
    }
    render(&window, 720, 560, "/tmp/flint-call-small-bottom.ppm")?;
    app.window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed {
            text: slint::platform::Key::Escape.into(),
        });
    assert!(!app.get_call_open());
    app.invoke_start_clicked();
    assert!(app.get_call_search().is_empty());
    click(&app, 674.0, 57.0);
    assert!(!app.get_call_open());
    app.invoke_start_clicked();
    render(&window, 720, 560, "/tmp/flint-call-reopened.ppm")?;
    click(&app, 100.0, 400.0);
    assert!(!app.get_call_open());
    // Exercise the timed demo transitions through the same runtime as the app.
    app.invoke_start_clicked();
    app.invoke_call_selected("alex".into());
    app.invoke_call_requested("alex".into());
    assert!(!app.get_call_connected());
    std::thread::sleep(std::time::Duration::from_millis(2150));
    slint::platform::update_timers_and_animations();
    assert!(app.get_call_connected());
    assert!(!app.get_call_remote_sharing());
    assert_eq!(app.get_call_wave_phase(), 0.0);
    render(&window, 720, 560, "/tmp/flint-call-answered-small.ppm")?;
    std::thread::sleep(std::time::Duration::from_millis(1100));
    slint::platform::update_timers_and_animations();
    assert_ne!(app.get_call_duration(), "00:00");
    window.set_size(slint::LogicalSize::new(1200.0, 800.0));
    let pill_before = render(&window, 1200, 800, "/tmp/flint-call-answered.ppm")?;
    click(&app, 788.0, 540.0);
    let pill_after = render(&window, 1200, 800, "/tmp/flint-call-voice-only.ppm")?;
    assert!(app.get_call_volumes_open());
    let header = b"P6\n1200 800\n255\n".len();
    for y in 220..312 {
        let start = header + (y * 1200 + 558) * 3;
        assert_eq!(
            &pill_before[start..start + 300 * 3],
            &pill_after[start..start + 300 * 3]
        );
    }
    click(&app, 1153.0, 350.0);
    assert!(app.get_call_voice_volume() < 100.0);
    assert_eq!(app.get_call_screen_volume(), 100.0);
    window.set_size(slint::LogicalSize::new(720.0, 560.0));
    render(&window, 720, 560, "/tmp/flint-call-voice-only-small.ppm")?;
    window.set_size(slint::LogicalSize::new(1200.0, 800.0));
    app.invoke_call_ended();
    app.invoke_start_clicked();
    app.invoke_call_selected("ren".into());
    app.invoke_call_requested("ren".into());
    assert!(!app.get_call_connected() && !app.get_call_remote_sharing());
    std::thread::sleep(std::time::Duration::from_millis(3150));
    slint::platform::update_timers_and_animations();
    assert!(app.get_call_connected() && app.get_call_remote_sharing());
    assert!(!app.get_call_sharing());
    assert!(app.get_call_screen_error().contains("contact support"));
    let peer = app.get_call_peer();
    let mut invalid_peer = peer.clone();
    invalid_peer.id = "missing".into();
    app.set_call_peer(invalid_peer);
    app.invoke_call_sharing_toggled();
    assert!(!app.get_call_sharing());
    assert!(app.get_calling_feedback().contains("No active call"));
    app.set_call_peer(peer);
    render(&window, 1200, 800, "/tmp/flint-call-share-error.ppm")?;
    click(&app, 708.0, 744.0);
    assert!(app.get_call_sharing());
    render(&window, 1200, 800, "/tmp/flint-call-self-preview-pip.ppm")?;
    click(&app, 708.0, 744.0);
    assert!(!app.get_call_sharing());
    assert!(app.get_call_remote_sharing());
    click(&app, 788.0, 744.0);
    assert!(app.get_call_volumes_open());
    render(&window, 1200, 800, "/tmp/flint-call-volume.ppm")?;
    click(&app, 1099.0, 300.0);
    assert!(app.get_call_screen_volume() < 100.0);
    assert_eq!(app.get_call_voice_volume(), 100.0);
    click(&app, 1153.0, 550.0);
    assert!(app.get_call_voice_volume() < app.get_call_screen_volume());
    render(&window, 1200, 800, "/tmp/flint-call-volume-adjusted.ppm")?;
    click(&app, 788.0, 744.0);
    assert!(!app.get_call_volumes_open());
    click(&app, 1142.0, 588.0);
    assert!(app.get_call_fullscreen());
    assert!(app.window().is_fullscreen());
    render(&window, 1200, 800, "/tmp/flint-call-share-expanded.ppm")?;
    app.window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed {
            text: slint::platform::Key::Escape.into(),
        });
    assert!(!app.get_call_fullscreen());
    assert!(!app.window().is_fullscreen());
    window.set_size(slint::LogicalSize::new(720.0, 560.0));
    render(&window, 720, 560, "/tmp/flint-call-share-small.ppm")?;
    app.invoke_call_fullscreen_toggled();
    assert!(app.window().is_fullscreen());
    app.invoke_call_ended();
    assert!(!app.window().is_fullscreen());
    assert!(!app.get_call_fullscreen());
    assert!(!app.get_call_active() && !app.get_call_connected() && !app.get_call_remote_sharing());
    assert_eq!(app.get_call_duration(), "00:00");
    println!("Verified Start navigation, typed search, friend selection, offline state, calling screen, animated wave, control toggles, hang-up/restart, live contacts, scrolling, small layout, dismissal, timed answers, duration, remote share error, independent volume faders, actual fullscreen, Escape, and window restoration.");
    Ok(())
}
#[path = "support/profile.rs"]
mod profile;
