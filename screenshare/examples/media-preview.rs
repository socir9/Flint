#[path = "support/outputs.rs"]
mod preview_outputs;
#[path = "support/profile.rs"]
mod profile;
#[path = "../src/process.rs"]
pub mod process;
use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, WindowAdapter,
    },
    ComponentHandle, Model,
};
use std::{
    path::PathBuf,
    process::Command,
    rc::Rc,
    time::{Duration, Instant},
};
slint::include_modules!();
#[path = "../src/chat.rs"]
pub mod chat;
struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
fn pump(ms: u64) {
    let until = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
        slint::platform::update_timers_and_animations();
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
fn loaded(app: &AppWindow) {
    let until = Instant::now() + Duration::from_secs(5);
    while app.get_media_loading() && Instant::now() < until {
        pump(50);
    }
    assert!(!app.get_media_loading());
    assert_eq!(app.get_media_error(), "");
}
fn render(window: &MinimalSoftwareWindow, path: &str) {
    let size = window.window().size();
    let width = size.width as usize;
    let height = size.height as usize;
    let mut pixels = vec![slint::Rgb8Pixel::default(); width * height];
    window.window().request_redraw();
    window.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, width);
    });
    let mut output = format!("P6\n{width} {height}\n255\n").into_bytes();
    for pixel in pixels {
        output.extend_from_slice(&[pixel.r, pixel.g, pixel.b]);
    }
    preview_outputs::save(path, &output).unwrap();
}
fn fixture(args: &[&str], path: &str) {
    assert!(Command::new("ffmpeg")
        .args(["-v", "error", "-y"])
        .args(args)
        .arg(path)
        .status()
        .unwrap()
        .success());
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    if std::env::var_os("FLINT_MEDIA_NATIVE").is_some() {
        let app = AppWindow::new()?;
        let runtime = chat::setup(&app);
        app.set_page(1);
        runtime
            .events
            .send(chat::ChatEvent::MessageUpsert(chat::Message {
                id: 100,
                conversation: "alex".into(),
                author: "alex".into(),
                body: "".into(),
                time: "12:30".into(),
                sent_at: None,
                outgoing: false,
                edited: false,
                attachment: Some(chat::Attachment::from_path(PathBuf::from(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/notification-sound.mp3"
                )))?),
            }))?;
        fixture(
            &[
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=160x90:rate=20",
                "-t",
                "3",
                "-c:v",
                "mpeg4",
                "-threads",
                "1",
            ],
            "/tmp/flint-native-video.mp4",
        );
        runtime
            .events
            .send(chat::ChatEvent::MessageUpsert(chat::Message {
                id: 101,
                conversation: "alex".into(),
                author: "alex".into(),
                body: "".into(),
                time: "12:31".into(),
                sent_at: None,
                outgoing: false,
                edited: false,
                attachment: Some(chat::Attachment::from_path(PathBuf::from(
                    "/tmp/flint-native-video.mp4",
                ))?),
            }))?;
        app.show()?;
        let weak = app.as_weak();
        slint::Timer::single_shot(Duration::from_millis(100), move || {
            weak.upgrade().unwrap().invoke_chat_open_media(
                concat!(env!("CARGO_MANIFEST_DIR"), "/notification-sound.mp3").into(),
            );
        });
        let weak = app.as_weak();
        slint::Timer::single_shot(Duration::from_millis(1000), move || {
            slint::invoke_from_event_loop(move || {
                let app = weak.upgrade().unwrap();
                assert!(!app.get_media_loading());
                assert_eq!(app.get_media_error(), "");
                assert!(app.get_media_playing());
                let snapshot = app.window().take_snapshot().unwrap();
                let mut output =
                    format!("P6\n{} {}\n255\n", snapshot.width(), snapshot.height()).into_bytes();
                for pixel in snapshot.as_slice() {
                    output.extend_from_slice(&[pixel.r, pixel.g, pixel.b]);
                }
                std::fs::write("/tmp/flint-media-native.ppm", output).unwrap();
                app.invoke_media_dismissed();
                assert!(!app.get_media_playing());
                app.global::<ChatAudio>()
                    .invoke_fullscreen_toggled("/tmp/flint-native-video.mp4".into());
                assert!(app.window().is_fullscreen());
                assert!(app.get_media_fullscreen());
                let weak = app.as_weak();
                slint::Timer::single_shot(Duration::from_millis(800), move || {
                    let app = weak.upgrade().unwrap();
                    assert!(!app.get_media_loading());
                    assert_eq!(app.get_media_error(), "");
                    assert!(app.get_media_playing());
                    app.window()
                        .dispatch_event(slint::platform::WindowEvent::KeyPressed {
                            text: slint::platform::Key::Escape.into(),
                        });
                    assert!(!app.window().is_fullscreen());
                    assert!(!app.get_media_fullscreen());
                    assert!(app.get_media_playing());
                    app.invoke_media_dismissed();
                    slint::quit_event_loop().unwrap();
                });
            })
            .unwrap();
        });
        slint::run_event_loop()?;
        return Ok(());
    }
    fixture(
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=160x90:rate=20",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=3",
            "-t",
            "3",
            "-c:v",
            "mpeg4",
            "-c:a",
            "aac",
            "-threads",
            "1",
        ],
        "/tmp/flint-media-test.mp4",
    );
    fixture(
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=160x90",
            "-frames:v",
            "1",
            "-threads",
            "1",
        ],
        "/tmp/flint-media-test.png",
    );
    fixture(
        &["-f", "lavfi", "-i", "sine=frequency=440:duration=3"],
        "/tmp/flint-media-test.wav",
    );
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone())))?;
    let app = AppWindow::new()?;
    let runtime = chat::setup(&app);
    app.set_page(1);
    app.window().set_size(slint::PhysicalSize::new(1100, 740));
    app.show()?;
    for (id, path) in [
        (100, "/tmp/flint-media-test.png"),
        (101, "/tmp/flint-media-test.mp4"),
        (102, "/tmp/flint-media-test.wav"),
    ] {
        runtime
            .events
            .send(chat::ChatEvent::MessageUpsert(chat::Message {
                id,
                conversation: "alex".into(),
                author: "alex".into(),
                body: "".into(),
                time: "12:30".into(),
                sent_at: None,
                outgoing: false,
                edited: false,
                attachment: Some(chat::Attachment::from_path(PathBuf::from(path))?),
            }))?;
    }
    pump(700);
    app.set_chat_scroll_revision(app.get_chat_scroll_revision() + 1);
    render(&window, "/tmp/flint-media-attachments.ppm");
    // Exercise saving with a deterministic save-dialog stand-in.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let folder =
            std::env::temp_dir().join(format!("flint-download-dialog-{}", std::process::id()));
        std::fs::create_dir_all(&folder)?;
        let chooser = folder.join("zenity");
        std::fs::write(
            &chooser,
            "#!/bin/sh\nprintf '%s\\n' \"$FLINT_TEST_DOWNLOAD\"\n",
        )?;
        std::fs::set_permissions(&chooser, std::fs::Permissions::from_mode(0o700))?;
        let saved = folder.join("downloaded.mp4");
        std::env::set_var("FLINT_TEST_DOWNLOAD", &saved);
        let old_path = std::env::var_os("PATH").unwrap_or_default();
        let mut paths = vec![folder.clone()];
        paths.extend(std::env::split_paths(&old_path));
        std::env::set_var("PATH", std::env::join_paths(paths)?);
        app.invoke_chat_download_attachment(101);
        let until = Instant::now() + Duration::from_secs(3);
        while !app.get_chat_status().starts_with("Saved to") && Instant::now() < until {
            pump(50);
        }
        assert!(
            app.get_chat_status().starts_with("Saved to"),
            "{}",
            app.get_chat_status()
        );
        assert_eq!(
            std::fs::read(&saved)?,
            std::fs::read("/tmp/flint-media-test.mp4")?
        );
        std::fs::write(&chooser, "#!/bin/sh\nexit 1\n")?;
        app.invoke_chat_download_attachment(102);
        pump(200);
        assert_eq!(app.get_chat_status(), "Download cancelled.");
        app.invoke_chat_download_attachment(-1);
        assert_eq!(
            app.get_chat_status(),
            "This attachment is no longer available."
        );
        std::env::set_var("PATH", old_path);
        std::env::remove_var("FLINT_TEST_DOWNLOAD");
        std::fs::remove_dir_all(folder)?;
    }
    for extension in [
        "MP4", "webm", "mkv", "mov", "avi", "m4v", "mpeg", "mpg", "m2ts", "ogv", "wmv", "flv",
        "3gp",
    ] {
        assert_eq!(
            chat::media::kind(&PathBuf::from(format!("example.{extension}"))),
            "video"
        );
    }
    // Let both thumbnails determine the row heights before targeting inline controls.
    app.set_chat_status("".into());
    let deadline = Instant::now() + Duration::from_secs(5);
    while app.get_chat_messages().iter().filter(|m| {
        matches!(m.id, 100 | 101) && m.attachment_preview.size().width > 0
    }).count() != 2 {
        assert!(Instant::now() < deadline, "timed out waiting for media previews");
        pump(50);
    }
    app.set_chat_scroll_revision(app.get_chat_scroll_revision() + 1);
    pump(250);
    app.invoke_chat_open_media("/tmp/flint-media-test.png".into());
    loaded(&app);
    assert_eq!(app.get_media_kind(), "image");
    assert!(app.get_media_frame().size().width > 0);
    render(&window, "/tmp/flint-media-image.ppm");
    app.window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed {
            text: slint::platform::Key::Escape.into(),
        });
    assert!(!app.get_media_open());
    render(&window, "/tmp/flint-media-attachments.ppm");
    click(&app, 460.0, 471.0);
    assert!(app.get_media_open());
    loaded(&app);
    assert!(app.get_media_duration() >= 2.9);
    assert!(!app.get_media_fullscreen());
    pump(450);
    assert!(app.get_media_playing());
    assert!(app.get_media_position() >= 0.3);
    assert_eq!(app.get_media_error(), "");
    app.invoke_media_toggle();
    let paused = app.get_media_position();
    pump(200);
    assert!((app.get_media_position() - paused).abs() < 0.1);
    app.invoke_media_seek(1.5);
    pump(250);
    assert!((app.get_media_position() - 1.5).abs() < 0.05);
    render(&window, "/tmp/flint-media-video.ppm");
    click(&app, 583.0, 533.0);
    assert!(app.get_media_fullscreen());
    render(&window, "/tmp/flint-media-video-fullscreen.ppm");
    app.window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed {
            text: slint::platform::Key::Escape.into(),
        });
    assert!(!app.get_media_fullscreen());
    assert!(app.get_media_open());
    assert!((app.get_media_position() - 1.5).abs() < 0.05);

    app.invoke_media_toggle();
    app.invoke_media_dismissed();
    pump(100);
    assert!(!app.get_media_playing());
    render(&window, "/tmp/flint-media-attachments.ppm");
    click(&app, 340.0, 601.0);
    assert!(app.get_media_open());
    loaded(&app);
    pump(100);
    assert_eq!(app.get_media_kind(), "audio");
    assert!(app.get_media_playing());
    assert_eq!(
        app.global::<ChatAudio>().get_path(),
        "/tmp/flint-media-test.wav"
    );
    render(&window, "/tmp/flint-media-audio.ppm");
    click(&app, 340.0, 601.0);
    pump(100);
    assert!(!app.get_media_playing());
    let paused = app.get_media_position();
    pump(150);
    assert!((app.get_media_position() - paused).abs() < 0.1);
    render(&window, "/tmp/flint-media-audio-paused.ppm");
    click(&app, 340.0, 601.0);
    pump(100);
    assert!(app.get_media_playing());
    // The composer remains reachable while audio plays; no modal covers chat.
    click(&app, 500.0, 690.0);
    app.window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed {
            text: "inline audio".into(),
        });
    assert_eq!(app.get_chat_draft(), "inline audio");
    click(&app, 414.0, 613.0);
    pump(100);
    assert!((app.get_media_position() - 1.5).abs() < 0.3);
    click(&app, 522.0, 613.0);
    pump(100);
    assert!(app.get_media_volume() > 40.0 && app.get_media_volume() < 70.0);
    app.invoke_media_seek(2.8);
    pump(400);
    assert!(!app.get_media_playing());
    app.global::<ChatAudio>().invoke_toggle();
    pump(100);
    assert!(app.get_media_playing());
    assert!(app.get_media_position() < 1.0);
    app.set_page(0);
    pump(100);
    assert!(!app.get_media_open());
    assert!(!app.get_media_playing());
    assert!(app.global::<ChatAudio>().get_path().is_empty());
    app.set_page(1);
    app.invoke_chat_open_media("/tmp/flint-media-test.wav".into());
    loaded(&app);
    app.invoke_chat_select_contact("ren".into());
    pump(100);
    assert!(!app.get_media_playing());
    assert!(app.global::<ChatAudio>().get_path().is_empty());
    app.invoke_chat_select_contact("alex".into());
    pump(100);
    app.invoke_chat_open_media("/tmp/flint-media-test.wav".into());
    loaded(&app);
    app.invoke_chat_delete_message(102);
    pump(100);
    assert!(!app.get_media_playing());
    assert!(app.global::<ChatAudio>().get_path().is_empty());
    runtime
        .events
        .send(chat::ChatEvent::MessageUpsert(chat::Message {
            id: 103,
            conversation: "alex".into(),
            author: "alex".into(),
            body: "".into(),
            time: "12:31".into(),
            sent_at: None,
            outgoing: false,
            edited: false,
            attachment: Some(chat::Attachment {
                path: PathBuf::from("/tmp/flint-media-missing.mp4"),
                name: "missing.mp4".into(),
                bytes: 0,
                mime: String::new(),
            }),
        }))?;
    pump(100);
    app.invoke_chat_open_media("/tmp/flint-media-missing.mp4".into());
    pump(500);
    assert!(!app.get_media_loading());
    assert!(!app.get_media_error().is_empty());
    app.invoke_media_dismissed();
    app.window().set_size(slint::PhysicalSize::new(720, 560));
    app.global::<ChatAudio>()
        .invoke_fullscreen_toggled("/tmp/flint-media-test.mp4".into());
    loaded(&app);
    render(&window, "/tmp/flint-media-narrow.ppm");
    click(&app, 688.0, 32.0);
    assert!(!app.get_media_fullscreen());
    assert!(app.get_media_open());
    app.global::<ChatAudio>()
        .invoke_fullscreen_toggled("/tmp/flint-media-test.mp4".into());
    app.invoke_chat_select_contact("ren".into());
    pump(100);
    assert!(!app.get_media_fullscreen());
    assert!(!app.get_media_playing());
    assert!(!app.get_media_open());
    println!("Verified inline audio/video playback, fullscreen/exit, downloading, thumbnails, pause, seeking, volume, replay, lifecycle cleanup, missing-file errors and narrow layout.");
    Ok(())
}
