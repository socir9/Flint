//! Actual Slint/controller/HTTP regressions. No physical source or output is opened.
use axum::{
    Router,
    extract::{Path, State},
    routing::get,
};
use orbitchat::network::{api::ApiClient, endpoints::Endpoints, vault::MemoryVault};
use slint::{
    ComponentHandle,
    platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
    platform::{Platform, WindowAdapter},
};
use std::{
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

type UiEvent = Box<dyn FnOnce() + Send>;
struct Proxy(std::sync::mpsc::SyncSender<UiEvent>);
impl slint::platform::EventLoopProxy for Proxy {
    fn quit_event_loop(&self) -> Result<(), slint::EventLoopError> {
        Ok(())
    }
    fn invoke_from_event_loop(&self, event: UiEvent) -> Result<(), slint::EventLoopError> {
        self.0
            .try_send(event)
            .map_err(|_| slint::EventLoopError::EventLoopTerminated)
    }
}
struct TestPlatform {
    window: Rc<MinimalSoftwareWindow>,
    sender: std::sync::mpsc::SyncSender<UiEvent>,
}
impl Platform for TestPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }
    fn new_event_loop_proxy(&self) -> Option<Box<dyn slint::platform::EventLoopProxy>> {
        Some(Box::new(Proxy(self.sender.clone())))
    }
}
#[derive(Clone)]
struct Fixture {
    png: Arc<Vec<u8>>,
    audio: Arc<Vec<u8>>,
    slow: Arc<AtomicUsize>,
    fast: Arc<AtomicUsize>,
    release: Arc<tokio::sync::Notify>,
}
async fn content(Path(id): Path<String>, State(state): State<Fixture>) -> Vec<u8> {
    if id.ends_with('1') {
        state.slow.fetch_add(1, Ordering::SeqCst);
        state.release.notified().await;
    } else if id.ends_with('2') {
        state.fast.fetch_add(1, Ordering::SeqCst);
    } else if id.ends_with('4') {
        return state.audio.as_ref().clone();
    } else {
        return b"deliberately damaged image".to_vec();
    }
    state.png.as_ref().clone()
}

#[test]
fn preview_reports_loading_cancels_promptly_and_keeps_errors_visible() {
    let directory = tempfile::tempdir().unwrap();
    let record = orbitchat::media::pipeline::Recording::start(
        directory.path().join("ui-synthetic.ogg"),
        true,
        None,
    )
    .unwrap()
    .finalize(true)
    .unwrap();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
        8,
        4,
        image::Rgba([20, 180, 80, 255]),
    ))
    .write_to(&mut png, image::ImageFormat::Png)
    .unwrap();
    let fixture = Fixture {
        png: Arc::new(png.into_inner()),
        audio: Arc::new(std::fs::read(record.path).unwrap()),
        slow: Default::default(),
        fast: Default::default(),
        release: Default::default(),
    };
    let router = Router::new()
        .route("/api/v1/uploads/{id}/content", get(content))
        .with_state(fixture.clone());
    let listener = runtime
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .unwrap();
    let address = listener.local_addr().unwrap();
    let server = runtime.spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let (sender, receiver) = std::sync::mpsc::sync_channel::<UiEvent>(256);
    slint::platform::set_platform(Box::new(TestPlatform {
        window: window.clone(),
        sender,
    }))
    .unwrap();
    let app = crate::OrbitChat::new().unwrap();
    crate::headless::seed(&app);
    let _settings =
        crate::settings::bind_with_path(&app, directory.path().join("preferences.json")).unwrap();
    let api = Arc::new(
        ApiClient::new(
            Endpoints::new(&format!("http://{address}/api/v1/"), true).unwrap(),
            Arc::new(MemoryVault::default()),
        )
        .unwrap(),
    );
    let (commands, _received) = tokio::sync::mpsc::channel(32);
    let media =
        crate::media_presentation::MediaPresentation::bind_synthetic(&app, api, commands, &runtime);
    app.show().unwrap();
    window.set_size(slint::PhysicalSize::new(800, 600));
    let pump = |condition: &dyn Fn() -> bool, timeout: Duration| {
        let started = Instant::now();
        loop {
            while let Ok(event) = receiver.try_recv() {
                event();
            }
            slint::platform::update_timers_and_animations();
            let _ = window.take_snapshot().unwrap();
            if condition() {
                return true;
            }
            if started.elapsed() >= timeout {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let mut failures = Vec::new();
    app.invoke_media_action(
        "attachment:image/png".into(),
        uuid::Uuid::from_u128(1).to_string().into(),
        "Slow image".into(),
    );
    assert!(
        pump(
            &|| fixture.slow.load(Ordering::SeqCst) == 1,
            Duration::from_secs(2)
        ),
        "fixture did not receive the real HTTP request"
    );
    if !pump(
        &|| app.get_media_open() && app.get_media_state() == "loading",
        Duration::from_millis(300),
    ) {
        failures.push("preview must visibly open in loading state before network completion");
    }
    app.invoke_media_action("close-player".into(), "".into(), "".into());
    app.invoke_media_action(
        "attachment:image/png".into(),
        uuid::Uuid::from_u128(2).to_string().into(),
        "Fast image".into(),
    );
    if !pump(
        &|| fixture.fast.load(Ordering::SeqCst) == 1,
        Duration::from_millis(400),
    ) {
        failures.push("closing a pending preview left the media queue blocked on its HTTP request");
    }
    fixture.release.notify_waiters();
    assert!(pump(
        &|| app.get_media_open()
            && app.get_media_image().size().width > 0
            && app.get_media_status() == "Fast image",
        Duration::from_secs(2)
    ));
    app.invoke_media_action(
        "attachment:image/png".into(),
        uuid::Uuid::from_u128(3).to_string().into(),
        "Damaged image".into(),
    );
    assert!(pump(
        &|| !app.get_error().is_empty() || !app.get_media_error().is_empty(),
        Duration::from_secs(2)
    ));
    if app.get_media_state() != "error" || app.get_media_error().is_empty() {
        failures.push("decode error was not exposed inside the open preview");
    }
    if app.get_media_image().size().width != 0 {
        failures.push("previous image remained visible after a failed load");
    }
    app.invoke_media_action(
        "attachment:audio/ogg".into(),
        uuid::Uuid::from_u128(4).to_string().into(),
        "Synthetic voice".into(),
    );
    if !pump(
        &|| app.get_media_state() == "paused" && app.get_media_duration() > 100.,
        Duration::from_secs(3),
    ) {
        failures.push("native audio preview did not expose a real paused/duration state");
    }
    app.invoke_media_action("volume:0.25".into(), "".into(), "".into());
    if !pump(
        &|| (app.get_media_volume() - 0.25).abs() < 0.001,
        Duration::from_secs(1),
    ) {
        failures.push("UI volume did not reflect the native audio engine");
    }
    app.invoke_media_action("play".into(), "".into(), "".into());
    if !pump(
        &|| app.get_media_state() == "playing" && app.get_media_position() > 0.,
        Duration::from_secs(2),
    ) {
        failures.push("Play did not expose actual native playing/position state");
    }
    app.invoke_media_action("pause".into(), "".into(), "".into());
    if !pump(
        &|| app.get_media_state() == "paused",
        Duration::from_secs(1),
    ) {
        failures.push("Pause did not reach native engine state");
    }
    let middle = app.get_media_duration() / 2.;
    app.invoke_media_action(format!("seek:{middle:.0}").into(), "".into(), "".into());
    if !pump(
        &|| app.get_media_position() >= middle - 30.,
        Duration::from_secs(1),
    ) {
        eprintln!(
            "seek target={middle} position={} duration={} error={}",
            app.get_media_position(),
            app.get_media_duration(),
            app.get_error()
        );
        failures.push("Seek did not update the real engine position");
    }
    app.invoke_media_action("close-player".into(), "".into(), "".into());
    if !pump(
        &|| !app.get_media_open() && app.get_media_state() == "idle",
        Duration::from_secs(1),
    ) {
        failures.push("closing native playback did not clear its view state");
    }
    let conversation = uuid::Uuid::from_u128(9).to_string();
    app.invoke_media_action(
        "record-voice".into(),
        conversation.clone().into(),
        "conversation".into(),
    );
    assert!(pump(&|| app.get_recording(), Duration::from_secs(2)));
    app.invoke_media_action(
        "record-voice".into(),
        conversation.into(),
        "conversation".into(),
    );
    assert!(pump(
        &|| !app.get_recording() && app.get_dialog_kind() == "voice-preview",
        Duration::from_secs(3)
    ));
    app.invoke_media_action("Preview recording".into(), "".into(), "".into());
    assert!(
        pump(
            &|| app.get_media_open() && app.get_media_state() == "playing",
            Duration::from_secs(2)
        ),
        "finalized synthetic voice did not reach the actual player"
    );
    app.invoke_media_action("close-player".into(), "".into(), "".into());
    app.invoke_media_action("Cancel recording".into(), "".into(), "".into());
    assert!(pump(
        &|| !app.get_media_open() && app.get_dialog_title().is_empty() && !app.get_recording(),
        Duration::from_secs(2)
    ));
    runtime.block_on(media.shutdown());
    server.abort();
    app.hide().unwrap();
    assert!(failures.is_empty(), "{}", failures.join("; "));
}
