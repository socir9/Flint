//! Actual Slint/controller/HTTP regressions. No physical source or output is opened.
use axum::{
    Router,
    extract::{Path, State},
    routing::{get, post},
};
use orbitchat::network::{api::ApiClient, endpoints::Endpoints, vault::MemoryVault};
use slint::{
    ComponentHandle, Model, ModelRc, VecModel,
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

#[path = "responsiveness_tests.rs"]
mod responsiveness;

#[test]
fn player_slider_preserves_clock_binding_after_real_gestures() {
    const CHILD: &str = "ORBITCHAT_PLAYER_SLIDER_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "media_ui_tests::player_slider_preserves_clock_binding_after_real_gestures",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let (sender, receiver) = std::sync::mpsc::sync_channel::<UiEvent>(64);
    slint::platform::set_platform(Box::new(TestPlatform {
        window: window.clone(),
        sender,
    }))
    .unwrap();
    let probe = crate::MediaControlsProbe::new().unwrap();
    let actions = Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let captured = actions.clone();
    probe.on_action(move |value| captured.borrow_mut().push(value.to_string()));
    probe.show().unwrap();
    window.set_size(slint::PhysicalSize::new(320, 80));
    let render = || {
        while let Ok(event) = receiver.try_recv() {
            event();
        }
        slint::platform::update_timers_and_animations();
        window.take_snapshot().unwrap();
    };
    render();
    use slint::platform::{PointerEventButton, WindowEvent};
    for (x, y) in [(180., 69.), (275., 48.)] {
        let position = slint::LogicalPosition::new(x, y);
        window.dispatch_event(WindowEvent::PointerPressed {
            position,
            button: PointerEventButton::Left,
        });
        window.dispatch_event(WindowEvent::PointerReleased {
            position,
            button: PointerEventButton::Left,
        });
        render();
    }
    assert!(
        actions
            .borrow()
            .iter()
            .any(|value| value.starts_with("seek:")),
        "Real seek slider did not receive the pointer gesture"
    );
    assert!(
        actions
            .borrow()
            .iter()
            .any(|value| value.starts_with("volume:")),
        "Real volume slider did not receive the pointer gesture"
    );
    let count = actions.borrow().len();
    probe.set_source_position(5000.);
    probe.set_source_volume(0.4);
    render();
    assert_eq!(probe.get_observed_position(), 5000.);
    assert_eq!(
        probe.get_observed_seek(),
        5000.,
        "Playback clock stopped updating the slider after user seek"
    );
    assert!((probe.get_observed_volume() - 0.4).abs() < 0.001);
    assert_eq!(
        actions.borrow().len(),
        count,
        "Clock/model updates must not generate user seek/volume commands"
    );
    probe.set_active(false);
    render();
    assert_eq!(probe.get_observed_seek(), 0.);
    probe.set_source_position(9000.);
    probe.set_active(true);
    render();
    assert_eq!(
        probe.get_observed_seek(),
        9000.,
        "Reused card retained the previous slider value"
    );
    probe.hide().unwrap();
}
fn capture_record_view(window: &MinimalSoftwareWindow, phase: &str) {
    let Some(output) = std::env::var_os("ORBITCHAT_UI_CAPTURE_DIRECTORY") else {
        return;
    };
    let output = std::path::PathBuf::from(output);
    std::fs::create_dir_all(&output).unwrap();
    for (width, height) in [(800, 600), (1280, 800), (1920, 1080)] {
        let path = output.join(format!("record-{phase}-{width}x{height}.png"));
        assert!(
            !path.exists(),
            "Historical screenshot must not be overwritten"
        );
        window.set_size(slint::PhysicalSize::new(width, height));
        slint::platform::update_timers_and_animations();
        let pixels = window.take_snapshot().unwrap();
        image::save_buffer(
            &path,
            pixels.as_bytes(),
            pixels.width(),
            pixels.height(),
            image::ColorType::Rgba8,
        )
        .unwrap();
    }
    window.set_size(slint::PhysicalSize::new(800, 600));
}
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
    video: Arc<Vec<u8>>,
    posters: Arc<AtomicUsize>,
    poster_metadata: Arc<AtomicUsize>,
    deny_video: Arc<std::sync::atomic::AtomicBool>,
    slow: Arc<AtomicUsize>,
    fast: Arc<AtomicUsize>,
    retry: Arc<AtomicUsize>,
    release: Arc<tokio::sync::Notify>,
    prepares: Arc<AtomicUsize>,
    transfers: Arc<AtomicUsize>,
    completions: Arc<AtomicUsize>,
    upload_request: Arc<std::sync::Mutex<serde_json::Value>>,
}
async fn prepare_upload(
    State(state): State<Fixture>,
    headers: axum::http::HeaderMap,
    axum::Json(body): axum::Json<serde_json::Value>,
) -> axum::Json<serde_json::Value> {
    assert_eq!(body["content_type"], "audio/ogg");
    assert_eq!(body["purpose"], "voice_message");
    assert_eq!(
        body["conversation_id"],
        uuid::Uuid::from_u128(9).to_string()
    );
    *state.upload_request.lock().unwrap() = body;
    let number = state.prepares.fetch_add(1, Ordering::SeqCst);
    axum::Json(
        serde_json::json!({"id":uuid::Uuid::from_u128(7+number as u128),"upload_url":format!("http://{}/storage",headers["host"].to_str().unwrap()),"upload_method":"POST","upload_fields":{}}),
    )
}
async fn store_upload(
    State(state): State<Fixture>,
    body: axum::body::Bytes,
) -> axum::http::StatusCode {
    use sha2::{Digest, Sha256};
    let request = state.upload_request.lock().unwrap();
    let start = body
        .windows(4)
        .position(|bytes| bytes == b"\r\n\r\n")
        .unwrap()
        + 4;
    let size = request["size"].as_u64().unwrap() as usize;
    let bytes = &body[start..start + size];
    assert!(bytes.starts_with(b"OggS"));
    assert!(body[start + size..].starts_with(b"\r\n--"));
    assert_eq!(
        request["checksum_sha256"],
        format!("{:x}", Sha256::digest(bytes))
    );
    state.transfers.fetch_add(1, Ordering::SeqCst);
    axum::http::StatusCode::NO_CONTENT
}
async fn complete_upload(
    Path(id): Path<String>,
    State(state): State<Fixture>,
) -> (axum::http::StatusCode, axum::Json<serde_json::Value>) {
    if state.completions.fetch_add(1, Ordering::SeqCst) == 0 {
        (
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            axum::Json(serde_json::json!({"error":{"code":"completion_response_lost"}})),
        )
    } else {
        (
            axum::http::StatusCode::OK,
            axum::Json(serde_json::json!({"id":id,"state":"ready","filename":"synthetic.ogg"})),
        )
    }
}
async fn content(
    Path(id): Path<String>,
    State(state): State<Fixture>,
) -> (axum::http::StatusCode, Vec<u8>) {
    use axum::http::StatusCode;
    if id.ends_with('1') {
        state.slow.fetch_add(1, Ordering::SeqCst);
        state.release.notified().await;
    } else if id.ends_with('2') {
        state.fast.fetch_add(1, Ordering::SeqCst);
    } else if id.ends_with('4') {
        return (StatusCode::OK, state.audio.as_ref().clone());
    } else if id.ends_with('6') {
        state.posters.fetch_add(1, Ordering::SeqCst);
        if state.deny_video.load(Ordering::SeqCst) {
            return (StatusCode::FORBIDDEN, Vec::new());
        }
        return (StatusCode::OK, state.video.as_ref().clone());
    } else if id.ends_with('5') {
        if state.retry.fetch_add(1, Ordering::SeqCst) == 0 {
            return (StatusCode::SERVICE_UNAVAILABLE, Vec::new());
        }
    } else {
        return (StatusCode::OK, b"deliberately damaged image".to_vec());
    }
    (StatusCode::OK, state.png.as_ref().clone())
}

async fn metadata(
    Path(id): Path<String>,
    State(state): State<Fixture>,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    use sha2::{Digest, Sha256};
    if id.ends_with('6') {
        state.poster_metadata.fetch_add(1, Ordering::SeqCst);
        if state.deny_video.load(Ordering::SeqCst) {
            return axum::http::StatusCode::FORBIDDEN.into_response();
        }
    }
    let bytes: &[u8] = if id.ends_with('4') {
        state.audio.as_slice()
    } else if id.ends_with('6') {
        state.video.as_slice()
    } else if id.ends_with('1') || id.ends_with('2') || id.ends_with('5') {
        state.png.as_slice()
    } else {
        b"deliberately damaged image"
    };
    axum::Json(serde_json::json!({"id":id,"state":"ready","filename":"synthetic-media","detected_content_type":"application/octet-stream","actual_size":bytes.len(),"checksum_sha256":format!("{:x}",Sha256::digest(bytes))})).into_response()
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
        video: {
            let path = directory.path().join("poster-synthetic.mp4");
            orbitchat::media::pipeline::synthetic_h264_video(&path).unwrap();
            Arc::new(std::fs::read(path).unwrap())
        },
        posters: Default::default(),
        poster_metadata: Default::default(),
        deny_video: Default::default(),
        slow: Default::default(),
        fast: Default::default(),
        retry: Default::default(),
        release: Default::default(),
        prepares: Default::default(),
        transfers: Default::default(),
        completions: Default::default(),
        upload_request: Default::default(),
    };
    let router = Router::new()
        .route("/api/v1/uploads/{id}", get(metadata))
        .route("/api/v1/uploads/{id}/content", get(content))
        .route("/api/v1/uploads/prepare", post(prepare_upload))
        .route("/storage", post(store_upload))
        .route("/api/v1/uploads/{id}/complete", post(complete_upload))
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
    let (commands, mut received_commands) = tokio::sync::mpsc::channel(32);
    let media = crate::media_presentation::MediaPresentation::bind_synthetic(
        &app,
        api.clone(),
        commands,
        &runtime,
    );
    let weak = app.as_weak();
    app.on_dialog_action(move |action| {
        if let Some(app) = weak.upgrade() {
            crate::presentation::media_dialog_action(&app, action);
        }
    });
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
    // Always-visible controls share the real attachment action, not a modal opener.
    app.invoke_attachment_action(
        uuid::Uuid::from_u128(4).to_string().into(),
        "audio/ogg".into(),
        "Synthetic inline voice".into(),
        "play".into(),
    );
    assert!(
        pump(
            &|| app.get_media_inline() && app.get_media_state() == "playing",
            Duration::from_secs(3)
        ),
        "Explicit inline Play did not start actual native playback"
    );
    assert_eq!(
        app.get_media_attachment_id(),
        uuid::Uuid::from_u128(4).to_string()
    );
    app.invoke_media_action("expand-player".into(), "".into(), "".into());
    assert!(pump(
        &|| !app.get_media_inline() && app.get_media_open(),
        Duration::from_secs(1)
    ));
    app.invoke_media_action("close-player".into(), "".into(), "".into());
    assert!(pump(
        &|| !app.get_media_open() && app.get_media_attachment_id().is_empty(),
        Duration::from_secs(1)
    ));
    let video_id = uuid::Uuid::from_u128(6).to_string();
    app.set_messages(ModelRc::new(VecModel::from(vec![crate::MessageRow {
        id: "private-video".into(),
        attachments: ModelRc::new(VecModel::from(vec![crate::AttachmentRow {
            id: video_id.clone().into(),
            filename: "Protected video.mp4".into(),
            kind: "video".into(),
            content_type: "video/mp4".into(),
            size: "Synthetic".into(),
            ..Default::default()
        }])),
        ..Default::default()
    }])));
    app.invoke_media_action("cache-video".into(), video_id.clone().into(), "".into());
    assert!(
        pump(
            &|| app
                .get_messages()
                .row_data(0)
                .unwrap()
                .attachments
                .row_data(0)
                .unwrap()
                .poster
                .size()
                .width
                > 0,
            Duration::from_secs(6)
        ),
        "Native video poster did not reach the actual attachment card"
    );
    assert!(
        !app.get_media_open(),
        "Preview decoding must not open a player or play audio"
    );
    assert_eq!(fixture.posters.load(Ordering::SeqCst), 1);
    app.invoke_attachment_action(
        video_id.clone().into(),
        "video/mp4".into(),
        "Protected video.mp4".into(),
        "play".into(),
    );
    assert!(
        pump(
            &|| app.get_media_inline()
                && app.get_media_attachment_id() == video_id
                && app.get_media_image().size().width > 0,
            Duration::from_secs(3)
        ),
        "Play in the card must produce actual video frames without a modal"
    );
    app.invoke_attachment_action(
        video_id.into(),
        "video/mp4".into(),
        "Protected video.mp4".into(),
        "pause".into(),
    );
    assert!(pump(
        &|| app.get_media_state() == "paused",
        Duration::from_secs(1)
    ));
    assert_eq!(
        fixture.posters.load(Ordering::SeqCst),
        1,
        "Poster and first Play must share one body transfer"
    );
    app.invoke_media_action("close-player".into(), "".into(), "".into());
    assert!(pump(&|| !app.get_media_open(), Duration::from_secs(1)));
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
    capture_record_view(&window, "before-close");
    app.invoke_close_dialog();
    assert!(pump(
        &|| !app.get_media_open() && app.get_dialog_title().is_empty() && !app.get_recording(),
        Duration::from_secs(2)
    ));
    capture_record_view(&window, "after-close");
    app.invoke_media_action("Preview recording".into(), "".into(), "".into());
    if !pump(
        &|| app.get_media_error() == "No finalized recording",
        Duration::from_secs(1),
    ) {
        failures.push("closing the voice dialog retained its finalized private recording");
    }
    app.invoke_media_action("close-player".into(), "".into(), "".into());
    app.invoke_media_action("Cancel recording".into(), "".into(), "".into());
    let sends = Rc::new(std::cell::Cell::new(0));
    let seen = sends.clone();
    app.on_send(move |_| seen.set(seen.get() + 1));
    let conversation = uuid::Uuid::from_u128(9).to_string();
    app.set_scope_id(conversation.clone().into());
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
        &|| !app.get_recording()
            && !app.get_dialog_title().is_empty()
            && app.get_dialog_kind() == "voice-preview",
        Duration::from_secs(3)
    ));
    app.invoke_dialog_action("Send recording".into());
    assert!(pump(
        &|| !app.get_uploading()
            && app.get_dialog_kind() == "media-upload"
            && !app.get_dialog_title().is_empty(),
        Duration::from_secs(3)
    ));
    capture_record_view(&window, "upload-error");
    // The dialog renders root.error directly; it is not part of its description.
    assert!(!app.get_error().is_empty());
    assert_eq!(sends.get(), 0, "failed upload emitted Send");
    app.invoke_dialog_action("Retry upload".into());
    assert!(pump(
        &|| sends.get() == 1 && !app.get_uploading(),
        Duration::from_secs(3)
    ));
    capture_record_view(&window, "upload-complete");
    if !app.get_error().is_empty() {
        failures.push("successful voice upload retained the old failure message");
    }
    assert_eq!(fixture.prepares.load(Ordering::SeqCst), 1);
    assert_eq!(fixture.transfers.load(Ordering::SeqCst), 1);
    assert_eq!(fixture.completions.load(Ordering::SeqCst), 2);
    assert!(
        matches!(received_commands.try_recv().unwrap(),orbitchat::application::Command::AttachmentReady {upload,scope,epoch:0} if upload==uuid::Uuid::from_u128(7) && scope==orbitchat::network::models::Scope::Conversation(uuid::Uuid::from_u128(9)))
    );
    assert!(
        received_commands.try_recv().is_err(),
        "retry delivered duplicate attachment commands"
    );
    let image_id = uuid::Uuid::from_u128(5).to_string();
    app.set_messages(ModelRc::new(VecModel::from(vec![crate::MessageRow {
        id: "private-image".into(),
        thumbnail_key: image_id.clone().into(),
        ..Default::default()
    }])));
    app.invoke_media_action("cache-image".into(), image_id.clone().into(), "".into());
    if !pump(
        &|| app.get_messages().row_data(0).unwrap().thumbnail_state == "error",
        Duration::from_secs(2),
    ) {
        failures.push("failed thumbnail did not expose an explicit retry state");
    }
    for _ in 0..12 {
        app.invoke_media_action("cache-image".into(), image_id.clone().into(), "".into());
    }
    pump(&|| false, Duration::from_millis(200));
    if fixture.retry.load(Ordering::SeqCst) != 1 {
        failures.push("passive redraws retried a failed thumbnail without user intent");
    }
    app.invoke_media_action("retry-image".into(), image_id.clone().into(), "".into());
    if !pump(
        &|| {
            app.get_messages()
                .row_data(0)
                .unwrap()
                .thumbnail
                .size()
                .width
                > 0
        },
        Duration::from_secs(2),
    ) {
        failures.push("explicit thumbnail retry did not fetch and fill the actual row");
    }
    let pixels =
        slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&[9, 80, 120, 255], 1, 1);
    let old_image = slint::Image::from_rgba8(pixels);
    app.set_user_avatar(old_image.clone());
    app.set_user_avatar_key(image_id.clone().into());
    app.set_session_key("old-account:0".into());
    let user = orbitchat::network::models::User {
        id: uuid::Uuid::from_u128(99),
        display_name: "New account".into(),
        avatar_storage_id: Some(uuid::Uuid::from_u128(5)),
        ..Default::default()
    };
    crate::presentation::workspace(
        &app,
        &orbitchat::application::Workspace {
            user: Some(user),
            epoch: 1,
            ..Default::default()
        },
    );
    if app.get_user_avatar().size().width != 0 {
        failures.push("coalesced account transition reused the previous account's image");
    }
    app.set_user_avatar(old_image);
    crate::presentation::workspace(&app, &Default::default());
    if app.get_user_avatar().size().width != 0
        || !app.get_user_avatar_key().is_empty()
        || !app.get_username().is_empty()
    {
        failures.push("logout retained private profile pixels or identity in the view");
    }
    let fetched_before_logout = fixture.retry.load(Ordering::SeqCst);
    runtime.block_on(api.invalidate());
    app.set_messages(ModelRc::new(VecModel::from(vec![crate::MessageRow {
        id: "new-session-image".into(),
        thumbnail_key: image_id.clone().into(),
        ..Default::default()
    }])));
    app.invoke_media_action("cache-image".into(), image_id.into(), "".into());
    if !pump(
        &|| {
            fixture.retry.load(Ordering::SeqCst) == fetched_before_logout + 1
                && app
                    .get_messages()
                    .row_data(0)
                    .unwrap()
                    .thumbnail
                    .size()
                    .width
                    > 0
        },
        Duration::from_secs(2),
    ) {
        failures.push("image cache crossed a session epoch or failed to reauthorize the new fetch");
    }
    // One authorized image can serve both roles; preserve the distinct transforms.
    let raw = slint::Image::from_rgba8(slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(2, 1));
    let avatar = slint::Image::from_rgba8(slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(1, 1));
    let asset = uuid::Uuid::from_u128(5);
    let user = orbitchat::network::models::User {
        id: uuid::Uuid::from_u128(99),
        avatar_storage_id: Some(asset),
        ..Default::default()
    };
    app.set_session_key(format!("{}:1", user.id).into());
    app.set_user_avatar_key(asset.to_string().into());
    app.set_user_avatar(avatar);
    app.set_messages(ModelRc::new(VecModel::from(vec![crate::MessageRow {
        thumbnail_key: asset.to_string().into(),
        thumbnail: raw,
        thumbnail_state: "ready".into(),
        ..Default::default()
    }])));
    let message = serde_json::from_value(serde_json::json!({
        "id":uuid::Uuid::from_u128(71), "created_at":"2026-10-04T12:00:00Z",
        "attachments":[{"id":asset,"upload_id":asset,"filename":"fixture.png","content_type":"image/png","size":1}]
    })).unwrap();
    crate::presentation::workspace(
        &app,
        &orbitchat::application::Workspace {
            user: Some(user),
            epoch: 1,
            messages: vec![message],
            ..Default::default()
        },
    );
    assert_eq!(
        app.get_user_avatar().size().width,
        1,
        "uncropped thumbnail was reused as an avatar"
    );
    assert_eq!(
        app.get_messages()
            .row_data(0)
            .unwrap()
            .thumbnail
            .size()
            .width,
        2,
        "avatar transform replaced its original attachment"
    );
    assert_eq!(
        app.get_messages().row_data(0).unwrap().thumbnail_state,
        "ready",
        "redraw lost thumbnail state"
    );
    // A new account epoch must authorize a new poster fetch; rejected content
    // cannot reuse pixels from the preceding account or retry on every redraw.
    let before = fixture.posters.load(Ordering::SeqCst);
    let metadata_before = fixture.poster_metadata.load(Ordering::SeqCst);
    runtime.block_on(api.invalidate());
    fixture.deny_video.store(true, Ordering::SeqCst);
    let video_id = uuid::Uuid::from_u128(6).to_string();
    app.set_messages(ModelRc::new(VecModel::from(vec![crate::MessageRow {
        id: "new-account-video".into(),
        attachments: ModelRc::new(VecModel::from(vec![crate::AttachmentRow {
            id: video_id.clone().into(),
            kind: "video".into(),
            content_type: "video/mp4".into(),
            ..Default::default()
        }])),
        ..Default::default()
    }])));
    app.invoke_media_action("cache-video".into(), video_id.clone().into(), "".into());
    assert!(pump(
        &|| app
            .get_messages()
            .row_data(0)
            .unwrap()
            .attachments
            .row_data(0)
            .unwrap()
            .preview_state
            == "error",
        Duration::from_secs(2)
    ));
    assert_eq!(fixture.posters.load(Ordering::SeqCst), before);
    assert_eq!(
        fixture.poster_metadata.load(Ordering::SeqCst),
        metadata_before + 1
    );
    assert_eq!(
        app.get_messages()
            .row_data(0)
            .unwrap()
            .attachments
            .row_data(0)
            .unwrap()
            .poster
            .size()
            .width,
        0
    );
    app.invoke_media_action("cache-video".into(), video_id.clone().into(), "".into());
    pump(&|| false, Duration::from_millis(120));
    assert_eq!(fixture.posters.load(Ordering::SeqCst), before);
    fixture.deny_video.store(false, Ordering::SeqCst);
    app.invoke_media_action("retry-video".into(), video_id.into(), "".into());
    assert!(pump(
        &|| app
            .get_messages()
            .row_data(0)
            .unwrap()
            .attachments
            .row_data(0)
            .unwrap()
            .poster
            .size()
            .width
            > 0,
        Duration::from_secs(6)
    ));
    assert_eq!(fixture.posters.load(Ordering::SeqCst), before + 1);
    runtime.block_on(media.shutdown());
    server.abort();
    app.hide().unwrap();
    assert!(failures.is_empty(), "{}", failures.join("; "));
}
