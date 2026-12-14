#[path = "support/outputs.rs"]
mod preview_outputs;
#[path = "../src/process.rs"]
pub mod process;
#[cfg(unix)]
use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, WindowAdapter,
    },
    ComponentHandle, Model,
};
#[cfg(unix)]
use std::{
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};
#[cfg(unix)]
slint::include_modules!();
#[cfg(unix)]
#[path = "../src/call_sounds.rs"]
pub mod call_sounds;
#[cfg(unix)]
#[path = "../src/capture.rs"]
mod capture;
#[cfg(unix)]
#[path = "../src/chat.rs"]
pub mod chat;
#[cfg(unix)]
fn config_dir() -> PathBuf {
    std::env::temp_dir().join(format!("flint-app-sounds-check-{}", std::process::id()))
}
#[cfg(unix)]
#[path = "../src/notifications.rs"]
pub mod notifications;
#[cfg(unix)]
struct Headless(Rc<MinimalSoftwareWindow>);
#[cfg(unix)]
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
#[cfg(unix)]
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
#[cfg(unix)]
fn pump(ms: u64) {
    let until = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
        slint::platform::update_timers_and_animations();
    }
}
#[cfg(unix)]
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

#[cfg(unix)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::os::unix::fs::PermissionsExt;
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone())))?;
    let app = AppWindow::new()?;
    let folder =
        std::env::temp_dir().join(format!("flint-app-sounds-check-{}", std::process::id()));
    if folder.exists() {
        std::fs::remove_dir_all(&folder)?;
    }
    std::fs::create_dir_all(&folder)?;
    let bin = folder.join("bin");
    std::fs::create_dir_all(&bin)?;
    // Stand-ins for desktop chooser/player record the real integration arguments.
    std::fs::write(
        bin.join("zenity"),
        "#!/usr/bin/python3\nimport os\nprint(os.environ['FLINT_TEST_AUDIO_FILE'])\n",
    )?;
    std::fs::write(bin.join("ffplay"), "#!/usr/bin/python3\nimport os,sys,json,time\nwith open(os.environ['FLINT_TEST_SOUND_LOG'], 'a') as f: f.write(json.dumps(sys.argv[1:])+'\\n')\ntime.sleep(.2)\n")?;
    for name in ["zenity", "ffplay"] {
        std::fs::set_permissions(bin.join(name), std::fs::Permissions::from_mode(0o755))?;
    }
    let old_path = std::env::var_os("PATH").unwrap();
    let mut paths = vec![bin];
    paths.extend(std::env::split_paths(&old_path));
    std::env::set_var("PATH", std::env::join_paths(paths)?);
    std::env::set_var("FLINT_TEST_SOUND_LOG", folder.join("playback.log"));
    let path = folder.join("sounds.json");
    let mut runtime = call_sounds::settings::setup(&app, path.clone());
    window.set_size(slint::LogicalSize::new(1000.0, 740.0));
    app.set_page(2);
    app.show()?;
    app.set_settings_scroll_position(-3514.0);
    render(&window, "/tmp/flint-app-sounds.ppm");
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for (index, name) in ["ring.mp3", "notification-sound.mp3", "busy.mp3"]
        .iter()
        .enumerate()
    {
        std::env::set_var("FLINT_TEST_AUDIO_FILE", source.join(name));
        if index == 0 {
            click(&app, 380.0, 298.0);
        } else {
            app.invoke_sound_choose(index as i32);
        }
        assert!(app.get_sound_picking());
        pump(700);
        assert!(!app.get_sound_picking());
        assert_eq!(
            runtime.preferences.lock().unwrap()[index],
            Some(source.join(name))
        );
    }
    drop(runtime);
    runtime = call_sounds::settings::setup(&app, path.clone());
    assert_eq!(
        app.get_sound_filenames().row_data(1).unwrap(),
        "notification-sound.mp3"
    );
    let playback = call_sounds::setup_with_preferences(&app, runtime.preferences.clone());
    capture::setup(&app);
    app.set_audio_output_volume(17.0);
    app.set_settings_scroll_position(-2468.0);
    click(&app, 515.0, 432.0);
    assert!(app.get_app_volume() > 30.0 && app.get_app_volume() < 40.0);
    let volume = app.get_app_volume().round().to_string();
    let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(
        config_dir().join("screenshare/capture.json"),
    )?)?;
    assert!((saved["app_volume"].as_f64().unwrap() - f64::from(app.get_app_volume())).abs() < 0.01);
    app.set_app_volume(100.0);
    capture::setup(&app);
    assert_eq!(app.get_app_volume().round().to_string(), volume);
    render(&window, "/tmp/flint-app-volume.ppm");
    notifications::setup(&app, runtime.preferences.clone());
    app.invoke_chat_notification("Sam".into(), "Sound test".into());
    pump(300);
    app.invoke_call_sound(1);
    pump(300);
    app.invoke_call_sound(0);
    pump(100);
    app.invoke_call_sound(3);
    pump(300);
    app.invoke_call_sound(2);
    pump(300);
    let log = std::fs::read_to_string(folder.join("playback.log"))?;
    let entries: Vec<Vec<String>> = log
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert!(entries
        .iter()
        .any(|args| args.last() == Some(&source.join("ring.mp3").to_string_lossy().into_owned())));
    assert!(entries.iter().any(|args| args.last()
        == Some(
            &source
                .join("notification-sound.mp3")
                .to_string_lossy()
                .into_owned()
        )));
    assert!(entries
        .iter()
        .any(|args| args.last() == Some(&source.join("busy.mp3").to_string_lossy().into_owned())));
    assert!(entries
        .iter()
        .any(|args| args.last().unwrap().contains("flint-call-sounds-")
            && args.last().unwrap().ends_with("callend.mp3")));
    assert!(entries.iter().all(|args| args
        .windows(2)
        .any(|pair| pair[0] == "-volume" && pair[1] == volume)));
    app.invoke_call_sound(1);
    pump(100);
    app.set_app_volume(0.0);
    app.invoke_app_volume_changed();
    pump(150);
    let muted_count = std::fs::read_to_string(folder.join("playback.log"))?
        .lines()
        .count();
    app.invoke_chat_notification("Sam".into(), "Muted test".into());
    app.invoke_call_sound(3);
    app.invoke_call_sound(2);
    pump(350);
    assert_eq!(
        std::fs::read_to_string(folder.join("playback.log"))?
            .lines()
            .count(),
        muted_count
    );
    app.set_app_volume(64.0);
    app.invoke_app_volume_changed();
    app.invoke_call_sound(1);
    pump(150);
    app.set_app_volume(29.0);
    app.invoke_app_volume_changed();
    pump(150);
    app.invoke_call_sound(0);
    let last: Vec<String> = serde_json::from_str(
        std::fs::read_to_string(folder.join("playback.log"))?
            .lines()
            .last()
            .unwrap(),
    )?;
    assert!(last
        .windows(2)
        .any(|pair| pair[0] == "-volume" && pair[1] == "29"));
    // Invalid files do not replace a previously selected sound.
    std::env::set_var("FLINT_TEST_AUDIO_FILE", &path);
    app.invoke_sound_choose(0);
    pump(600);
    assert!(app.get_sound_status().contains("valid audio"));
    assert_eq!(
        runtime.preferences.lock().unwrap()[0],
        Some(source.join("ring.mp3"))
    );
    window.set_size(slint::LogicalSize::new(720.0, 560.0));
    app.set_settings_scroll_position(-3514.0);
    render(&window, "/tmp/flint-app-sounds-narrow.ppm");
    app.invoke_sounds_reset();
    assert_eq!(*runtime.preferences.lock().unwrap(), [None, None, None]);
    drop(runtime);
    runtime = call_sounds::settings::setup(&app, path);
    assert_eq!(*runtime.preferences.lock().unwrap(), [None, None, None]);
    drop(playback);
    drop(runtime);
    std::env::set_var("PATH", old_path);
    std::fs::remove_dir_all(folder)?;
    println!("App volume slider, persistence, all sound playback gains, mute, active ringtone gain changes, sound chooser and reset passed.");
    Ok(())
}

#[cfg(not(unix))]
fn main() {
    println!("SKIPPED: app-sounds-preview uses Unix executable chooser/player fixtures; Windows sound behavior is NOT RUN.");
}
#[path = "support/profile.rs"]
mod profile;
