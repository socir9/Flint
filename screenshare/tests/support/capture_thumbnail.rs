//! Real C scheduler/UI ownership and D Rust adapter; only JNI/codec input are faked.
use super::*;
use slint::{Model, ModelRc, VecModel};
use std::{
    path::Path,
    rc::Rc,
    sync::{atomic::AtomicBool, mpsc, Mutex},
    time::{Duration, Instant},
};
struct DecodeGate {
    started: mpsc::Sender<()>,
    release: mpsc::Receiver<()>,
}
static GATE: Mutex<Option<DecodeGate>> = Mutex::new(None);
fn decode(path: &Path, _: &AtomicBool) -> Result<screenshare::thumbnail::Frame, String> {
    let old = path == Path::new("old.png");
    if old {
        let gate = GATE.lock().unwrap().take().unwrap();
        gate.started.send(()).unwrap();
        // Deliberately finish despite cancellation, like an uninterruptible native codec.
        gate.release.recv_timeout(Duration::from_secs(5)).unwrap();
    }
    Ok(screenshare::thumbnail::Frame {
        width: 1,
        height: 1,
        bytes: if old {
            vec![255, 0, 0, 255]
        } else {
            vec![0, 0, 255, 255]
        },
    })
}
fn pump_until(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(4);
    while !condition() {
        assert!(
            Instant::now() < deadline,
            "bounded integration checkpoint timed out"
        );
        std::thread::sleep(Duration::from_millis(10));
        slint::platform::update_timers_and_animations();
    }
}
fn pixels(app: &AppWindow) -> Vec<u8> {
    app.get_chat_messages()
        .row_data(0)
        .unwrap()
        .attachment_preview
        .to_rgba8()
        .map(|p| p.as_bytes().to_vec())
        .unwrap_or_default()
}
#[tokio::test(flavor = "current_thread")]
async fn late_thumbnail_and_capture_callbacks_keep_independent_owners_across_reconnect() {
    use slint::platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, WindowAdapter,
    };
    struct Headless;
    impl Platform for Headless {
        fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
            Ok(MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer))
        }
    }
    slint::platform::set_platform(Box::new(Headless)).unwrap();
    let app = AppWindow::new().unwrap();
    app.set_page(1);
    app.set_chat_active_id("owned".into());
    for release_before_reconnect in [true, false] {
        let (started, pending) = mpsc::channel();
        let (release, blocked) = mpsc::channel();
        *GATE.lock().unwrap() = Some(DecodeGate {
            started,
            release: blocked,
        });
        app.set_chat_messages(ModelRc::new(VecModel::from(vec![ChatMessage {
            id: 7,
            attachment: "owned.png".into(),
            attachment_path: "old.png".into(),
            attachment_kind: "image".into(),
            ..Default::default()
        }])));
        let thumbnails =
            thumbnail_ui::setup_with_budget(&app, decode, screenshare::thumbnail::ANDROID_BYTES);
        app.invoke_chat_media_interest("owned".into(), 7, 0);
        app.invoke_chat_media_attachment_interest("owned".into(), 7, 0, 0);
        pump_until(|| pending.try_recv().is_ok());
        assert_eq!(thumbnails.metrics().active_decoders, 1);
        let rtc = connect().await;
        let (screen, screen_generation) = rtc.capture_request_for(false);
        let mut settings = video(false, screen.clone(), screen_generation);
        settings.capture_audio = true;
        rtc.start_video(settings).await.unwrap();
        let (camera, camera_generation) = rtc.capture_request_for(true);
        rtc.start_video(video(true, camera.clone(), camera_generation))
            .await
            .unwrap();
        rtc.cancel_capture_for(true);
        assert!(camera.is_cancelled());
        assert!(
            !screen.is_cancelled(),
            "camera OFF cannot cancel screen/audio"
        );
        assert_eq!(rtc.capture_phases(), ("stopping".into(), "starting".into()));
        assert!(rtc.is_muted());
        assert!(
            pixels(&app).is_empty(),
            "blocked thumbnail must not block capture admission"
        );
        if release_before_reconnect {
            release.send(()).unwrap();
            pump_until(|| pixels(&app) == [255, 0, 0, 255]);
            assert!(!screen.is_cancelled());
        }
        rtc.cancel();
        assert!(screen.is_cancelled());
        app.set_chat_media_epoch(app.get_chat_media_epoch() + 1);
        let mut row = app.get_chat_messages().row_data(0).unwrap();
        row.attachment_path = "fresh.png".into();
        row.attachment_preview = slint::Image::default();
        app.get_chat_messages().set_row_data(0, row);
        let current = connect().await;
        let (fresh_screen, generation) = current.capture_request_for(false);
        current
            .start_video(video(false, fresh_screen.clone(), generation))
            .await
            .unwrap();
        let command_count = native::STATE.with(|s| s.borrow().commands.len());
        rtc.start_video(video(false, screen, screen_generation))
            .await
            .unwrap();
        rtc.start_video(video(true, camera, camera_generation))
            .await
            .unwrap();
        rtc.stop_video_before(camera_generation).await;
        native::STATE.with(|s| assert_eq!(s.borrow().commands.len(), command_count));
        // Let the UI install the new thumbnail epoch while the old codec is still blocked.
        let scans = thumbnails.metrics().scans;
        pump_until(|| thumbnails.metrics().scans > scans);
        if !release_before_reconnect {
            release.send(()).unwrap();
        }
        pump_until(|| {
            let value = pixels(&app);
            assert!(
                value != [255, 0, 0, 255],
                "old thumbnail crossed the UI epoch"
            );
            value == [0, 0, 255, 255]
        });
        assert!(!fresh_screen.is_cancelled());
        assert_eq!(current.capture_phases().1, "starting");
        assert!(current.is_muted());
        assert!(thumbnails.metrics().retained_bytes <= screenshare::thumbnail::ANDROID_BYTES);
        assert!(thumbnails.metrics().active_decoders <= 1);
        current.cancel();
        drop(thumbnails);
        assert!(pixels(&app).is_empty());
    }
    drop(app);
    // A replacement UI owns a fresh scheduler while the same process RTC and
    // capture permits stay alive. Dropping UI images cannot close that call.
    let rtc = connect().await;
    let (screen, generation) = rtc.capture_request_for(false);
    rtc.start_video(video(false, screen.clone(), generation))
        .await
        .unwrap();
    for _ in 0..2 {
        let ui = AppWindow::new().unwrap();
        ui.set_page(1);
        ui.set_chat_active_id("owned".into());
        ui.set_chat_messages(ModelRc::new(VecModel::from(vec![ChatMessage {
            id: 9,
            attachment: "fresh.png".into(),
            attachment_path: "fresh.png".into(),
            attachment_kind: "image".into(),
            ..Default::default()
        }])));
        let scheduler =
            thumbnail_ui::setup_with_budget(&ui, decode, screenshare::thumbnail::ANDROID_BYTES);
        ui.invoke_chat_media_interest("owned".into(), 9, 0);
        ui.invoke_chat_media_attachment_interest("owned".into(), 9, 0, 0);
        pump_until(|| pixels(&ui) == [0, 0, 255, 255]);
        assert!(!screen.is_cancelled());
        assert!(rtc.is_muted());
        native::STATE.with(|s| assert_eq!(s.borrow().connections, 1));
        drop(scheduler);
        assert!(pixels(&ui).is_empty());
        drop(ui);
    }
    assert!(!screen.is_cancelled());
    rtc.cancel();
}
