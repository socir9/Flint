use super::{TestPlatform, UiEvent};
use slint::{
    ComponentHandle, ModelRc, VecModel,
    platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

fn child(name: &str, sample: Option<&std::path::Path>) -> bool {
    if std::env::var("ORBITCHAT_RESPONSE_CHILD").as_deref() == Ok(name) {
        return false;
    }
    let mut command = std::process::Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "--exact",
            name,
            "--nocapture",
            "--test-threads=1",
            "--include-ignored",
        ])
        .env("ORBITCHAT_RESPONSE_CHILD", name);
    if let Some(sample) = sample {
        command.env("ORBITCHAT_RESPONSE_VIDEO", sample);
    }
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    println!("{}", String::from_utf8_lossy(&output.stdout));
    true
}
fn platform() -> (
    Rc<MinimalSoftwareWindow>,
    std::sync::mpsc::Receiver<UiEvent>,
) {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let (sender, receiver) = std::sync::mpsc::sync_channel(256);
    slint::platform::set_platform(Box::new(TestPlatform {
        window: window.clone(),
        sender,
    }))
    .unwrap();
    (window, receiver)
}
fn render(window: &MinimalSoftwareWindow, receiver: &std::sync::mpsc::Receiver<UiEvent>) {
    while let Ok(event) = receiver.try_recv() {
        event();
    }
    slint::platform::update_timers_and_animations();
    window.take_snapshot().unwrap();
}
fn click(window: &MinimalSoftwareWindow, x: f32, y: f32) {
    use slint::platform::{PointerEventButton, WindowEvent};
    let position = slint::LogicalPosition::new(x, y);
    window.dispatch_event(WindowEvent::PointerPressed {
        position,
        button: PointerEventButton::Left,
    });
    window.dispatch_event(WindowEvent::PointerReleased {
        position,
        button: PointerEventButton::Left,
    });
}

#[test]
fn first_pointer_click_and_rapid_transport_intent_are_never_swallowed() {
    let name = "media_ui_tests::responsiveness::first_pointer_click_and_rapid_transport_intent_are_never_swallowed";
    if child(name, None) {
        return;
    }
    let (window, receiver) = platform();
    let probe = crate::MediaControlsProbe::new().unwrap();
    let actions = Rc::new(RefCell::new(Vec::new()));
    let seen = actions.clone();
    let weak = probe.as_weak();
    probe.on_action(move |value| {
        seen.borrow_mut().push(value.to_string());
        if let Some(probe) = weak.upgrade() {
            probe.set_source_intent(if value == "play" { "playing" } else { "paused" }.into());
        }
    });
    probe.show().unwrap();
    window.set_size(slint::PhysicalSize::new(320, 80));
    render(&window, &receiver);
    // Starts unfocused. A pointer press/release must activate immediately.
    click(&window, 23., 49.);
    render(&window, &receiver);
    assert_eq!(&*actions.borrow(), &["pause"]);
    // Native status intentionally lags. Accepted intent must make the next
    // gesture Play, rather than sending a second Pause.
    click(&window, 23., 49.);
    click(&window, 23., 49.);
    render(&window, &receiver);
    assert_eq!(&*actions.borrow(), &["pause", "play", "pause"]);
    window.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: " ".into() });
    window.dispatch_event(slint::platform::WindowEvent::KeyReleased { text: " ".into() });
    render(&window, &receiver);
    assert_eq!(actions.borrow().len(), 4);
    assert_eq!(actions.borrow().last().unwrap(), "play");
    probe.set_active(false);
    probe.set_source_intent("".into());
    render(&window, &receiver);
    probe.set_source_status("paused".into());
    probe.set_active(true);
    render(&window, &receiver);
    click(&window, 23., 49.);
    render(&window, &receiver);
    assert_eq!(actions.borrow().len(), 5);
    assert_eq!(actions.borrow().last().unwrap(), "play");
    probe.hide().unwrap();
}

#[test]
fn conversation_wheel_over_scrollbar_preserves_history_during_growth() {
    let name = "media_ui_tests::responsiveness::conversation_wheel_over_scrollbar_preserves_history_during_growth";
    if child(name, None) {
        return;
    }
    let (window, receiver) = platform();
    let probe = crate::OrbitChat::new().unwrap();
    crate::headless::seed(&probe);
    probe.set_scope_id("fixture-scroll-conversation".into());
    let messages = |count: usize| {
        ModelRc::new(VecModel::from(
            (0..count)
                .map(|index| crate::MessageRow {
                    id: format!("message-{index}").into(),
                    author: "Synthetic".into(),
                    content: format!("History item {index}\nSecond line\nThird line").into(),
                    ..Default::default()
                })
                .collect::<Vec<_>>(),
        ))
    };
    probe.set_messages(messages(60));
    probe.show().unwrap();
    window.set_size(slint::PhysicalSize::new(1280, 900));
    for _ in 0..8 {
        render(&window, &receiver);
    }
    probe.invoke_scroll_to_bottom();
    render(&window, &receiver);
    let bottom = probe.get_conversation_scroll_y();
    assert!(bottom < -1000.);
    let right = probe.get_conversation_right();
    let top = probe.get_conversation_top();
    assert!(right > 320.);
    window.dispatch_event(slint::platform::WindowEvent::PointerScrolled {
        position: slint::LogicalPosition::new(right - 6., top + 70.),
        delta_x: 0.,
        delta_y: 240.,
    });
    render(&window, &receiver);
    let reading = probe.get_conversation_scroll_y();
    assert!(
        reading > bottom + 30.,
        "scrollbar wheel did not move history"
    );
    assert!(
        !probe.get_conversation_follows_tail(),
        "scrollbar position change was mistaken for following tail"
    );
    probe.set_messages(messages(61));
    for _ in 0..8 {
        render(&window, &receiver);
    }
    assert!(!probe.get_conversation_follows_tail());
    assert!(
        probe.get_conversation_scroll_y() >= reading - 2.,
        "new message snapped history back down"
    );
    let previous = probe.get_conversation_scroll_y();
    window.dispatch_event(slint::platform::WindowEvent::PointerScrolled {
        position: slint::LogicalPosition::new(right - 150., top + 70.),
        delta_x: 0.,
        delta_y: 120.,
    });
    for _ in 0..8 {
        render(&window, &receiver);
    }
    assert!(
        probe.get_conversation_scroll_y() > previous + 30.,
        "wheel over conversation content did not move it"
    );
    probe.set_scope_id("next-conversation".into());
    for _ in 0..8 {
        render(&window, &receiver);
    }
    assert!(probe.get_conversation_follows_tail());
    assert!(
        (probe.get_conversation_content_height() + probe.get_conversation_scroll_y()
            - probe.get_conversation_visible_height())
        .abs()
            < 3.
    );
    probe.hide().unwrap();
}

#[derive(Clone)]
struct VideoFixture {
    bytes: Arc<Vec<u8>>,
    metadata: Arc<AtomicUsize>,
    content: Arc<AtomicUsize>,
    tampered: Arc<AtomicBool>,
    paced: bool,
}

#[test]
fn real_four_mib_video_measures_cold_warm_shared_load_and_rapid_native_controls() {
    let name = "media_ui_tests::responsiveness::real_four_mib_video_measures_cold_warm_shared_load_and_rapid_native_controls";
    if std::env::var("ORBITCHAT_RESPONSE_CHILD").as_deref() != Ok(name) {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("four-mib.mp4");
        orbitchat::media::pipeline::synthetic_h264_video(&path).unwrap();
        let mut bytes = std::fs::read(&path).unwrap();
        let padding = 4 * 1024 * 1024 - bytes.len();
        assert!(padding >= 8);
        bytes.extend_from_slice(&(padding as u32).to_be_bytes());
        bytes.extend_from_slice(b"free");
        bytes.resize(4 * 1024 * 1024, 0);
        std::fs::write(&path, bytes).unwrap();
        assert!(child(name, Some(&path)));
        return;
    }
    verify_video_fixture(true);
}

#[test]
#[ignore = "requires ORBITCHAT_REAL_MEDIA_FILE; local private fixture, never uploaded"]
fn reported_mp4_runs_through_verified_http_slint_and_native_controls() {
    let name = "media_ui_tests::responsiveness::reported_mp4_runs_through_verified_http_slint_and_native_controls";
    let path = std::env::var_os("ORBITCHAT_REAL_MEDIA_FILE").expect("Set local media fixture path");
    if child(name, Some(std::path::Path::new(&path))) {
        return;
    }
    verify_video_fixture(false);
}

fn verify_video_fixture(paced: bool) {
    use axum::{
        Router,
        body::{Body, Bytes},
        routing::get,
    };
    use orbitchat::network::{api::ApiClient, endpoints::Endpoints, vault::MemoryVault};
    use sha2::{Digest, Sha256};
    let bytes =
        Arc::new(std::fs::read(std::env::var_os("ORBITCHAT_RESPONSE_VIDEO").unwrap()).unwrap());
    if paced {
        assert_eq!(bytes.len(), 4 * 1024 * 1024);
    }
    assert!(bytes.len() < 100 * 1024 * 1024);
    let fixture = VideoFixture {
        bytes,
        metadata: Default::default(),
        content: Default::default(),
        tampered: Default::default(),
        paced,
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let id = uuid::Uuid::from_u128(700);
    let checksum = format!("{:x}", Sha256::digest(fixture.bytes.as_slice()));
    let metadata = fixture.clone();
    let content = fixture.clone();
    let router=Router::new().route("/api/v1/uploads/{id}",get(move|axum::extract::Path(upload):axum::extract::Path<uuid::Uuid>|{
        let metadata=metadata.clone();let checksum=checksum.clone();async move{
            metadata.metadata.fetch_add(1,Ordering::SeqCst);
            if metadata.paced { tokio::time::sleep(Duration::from_millis(25)).await; }
            axum::Json(serde_json::json!({"id":upload,"state":"ready","filename":"four-mib.mp4","actual_size":metadata.bytes.len(),"checksum_sha256":checksum}))
        }
    })).route("/api/v1/uploads/{id}/content",get(move||{
        let fixture=content.clone();async move{
            fixture.content.fetch_add(1,Ordering::SeqCst);
            let size=fixture.bytes.len();
            let stream=futures_util::stream::unfold((fixture,0usize),|(fixture,offset)|async move{
                if offset==fixture.bytes.len(){return None;}
                if fixture.paced { tokio::time::sleep(Duration::from_millis(8)).await; }
                let end=(offset+65536).min(fixture.bytes.len());let mut part=fixture.bytes[offset..end].to_vec();
                if offset==0 && fixture.tampered.load(Ordering::SeqCst){part[0]^=1;}
                Some((Ok::<_,std::convert::Infallible>(Bytes::from(part)),(fixture,end)))
            });
            axum::http::Response::builder().header("content-length",size).body(Body::from_stream(stream)).unwrap()
        }
    }));
    let listener = runtime
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .unwrap();
    let address = listener.local_addr().unwrap();
    let server = runtime.spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    let (window, receiver) = platform();
    let app = crate::OrbitChat::new().unwrap();
    crate::headless::seed(&app);
    app.set_scope_id("fixture-video-conversation".into());
    app.set_messages(ModelRc::new(VecModel::from(vec![crate::MessageRow {
        id: "fixture-video".into(),
        author: "Synthetic".into(),
        attachments: ModelRc::new(VecModel::from(vec![crate::AttachmentRow {
            id: id.to_string().into(),
            filename: "four-mib.mp4".into(),
            kind: "video".into(),
            content_type: "video/mp4".into(),
            size: "4 MiB".into(),
            ..Default::default()
        }])),
        ..Default::default()
    }])));
    let api = Arc::new(
        ApiClient::new(
            Endpoints::new(&format!("http://{address}/api/v1/"), true).unwrap(),
            Arc::new(MemoryVault::default()),
        )
        .unwrap(),
    );
    let (commands, _) = tokio::sync::mpsc::channel(32);
    let media =
        crate::media_presentation::MediaPresentation::bind_synthetic(&app, api, commands, &runtime);
    app.show().unwrap();
    window.set_size(slint::PhysicalSize::new(1280, 900));
    render(&window, &receiver);
    let pump = |condition: &dyn Fn() -> bool, timeout: Duration| {
        let started = Instant::now();
        loop {
            render(&window, &receiver);
            if condition() {
                return true;
            }
            if started.elapsed() > timeout {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let mut rows = Vec::new();
    for mode in ["cold", "warm", "shared-preview"] {
        if mode == "shared-preview" {
            app.invoke_media_action("cancel-context".into(), "".into(), "".into());
            assert!(pump(&|| !app.get_media_open(), Duration::from_secs(1)));
            app.invoke_media_action("cache-video".into(), id.to_string().into(), "".into());
            assert!(pump(
                &|| fixture.content.load(Ordering::SeqCst) == 2,
                Duration::from_secs(2)
            ));
        }
        crate::media_presentation::take_media_timings();
        let started = Instant::now();
        let bodies_before = fixture.content.load(Ordering::SeqCst);
        let metadata_before = fixture.metadata.load(Ordering::SeqCst);
        app.invoke_attachment_action(
            id.to_string().into(),
            "video/mp4".into(),
            "four-mib.mp4".into(),
            "play".into(),
        );
        assert!(
            pump(
                &|| app.get_media_image().size().width > 0
                    && app.get_media_state() == "playing"
                    && app.get_media_position() > 0.,
                Duration::from_secs(6)
            ),
            "Video never produced actual Slint pixels and advancing clock"
        );
        let rendered_ms = started.elapsed().as_secs_f64() * 1000.;
        let phases = crate::media_presentation::take_media_timings();
        let phases: std::collections::BTreeMap<_, _> = phases
            .into_iter()
            .map(|(name, time)| {
                (
                    name,
                    time.saturating_duration_since(started).as_secs_f64() * 1000.,
                )
            })
            .collect();
        for name in [
            "verified_body",
            "staged_file",
            "decoder_open",
            "native_frame",
            "slint_frame",
        ] {
            assert!(phases.contains_key(name), "missing stage {name}");
        }
        assert!(
            phases["native_frame"] >= phases["verified_body"],
            "decoder saw bytes before full verification"
        );
        if mode == "cold" {
            assert_eq!(fixture.content.load(Ordering::SeqCst), 1);
        }
        if mode == "warm" {
            assert_eq!(fixture.content.load(Ordering::SeqCst), bodies_before);
            assert!(fixture.metadata.load(Ordering::SeqCst) > metadata_before);
        }
        if mode == "shared-preview" {
            assert_eq!(
                fixture.content.load(Ordering::SeqCst),
                2,
                "preview plus Play downloaded another body"
            );
        }
        // Latest accepted intent wins even before the native polling tick.
        for value in ["pause", "play", "pause", "play", "pause"] {
            app.invoke_attachment_action(
                id.to_string().into(),
                "video/mp4".into(),
                "four-mib.mp4".into(),
                value.into(),
            );
        }
        assert_eq!(app.get_media_transport_intent(), "paused");
        assert!(pump(
            &|| app.get_media_state() == "paused" && app.get_media_transport_intent().is_empty(),
            Duration::from_secs(2)
        ));
        let position = app.get_media_position();
        pump(&|| false, Duration::from_millis(350));
        assert!((app.get_media_position() - position).abs() < 50.);
        rows.push(serde_json::json!({"mode":mode,"bytes":fixture.bytes.len(),"phases_ms":phases,"first_rendered_and_playing_ms":rendered_ms,"content_gets":fixture.content.load(Ordering::SeqCst),"metadata_gets":fixture.metadata.load(Ordering::SeqCst)}));
        app.invoke_media_action("close-player".into(), "".into(), "".into());
        assert!(pump(&|| !app.get_media_open(), Duration::from_secs(1)));
    }
    // Acknowledged pause must not carry over when a different player starts.
    app.invoke_attachment_action(
        id.to_string().into(),
        "video/mp4".into(),
        "four-mib.mp4".into(),
        "play".into(),
    );
    assert!(pump(
        &|| app.get_media_state() == "playing" && app.get_media_image().size().width > 0,
        Duration::from_secs(3)
    ));
    app.invoke_attachment_action(
        id.to_string().into(),
        "video/mp4".into(),
        "four-mib.mp4".into(),
        "pause".into(),
    );
    assert_eq!(app.get_media_transport_intent(), "paused");
    let other = uuid::Uuid::from_u128(701).to_string();
    app.invoke_attachment_action(
        other.clone().into(),
        "video/mp4".into(),
        "second-four-mib.mp4".into(),
        "play".into(),
    );
    assert!(pump(
        &|| app.get_media_attachment_id() == other
            && app.get_media_state() == "playing"
            && app.get_media_image().size().width > 0,
        Duration::from_secs(6)
    ));
    assert_ne!(app.get_media_transport_intent(), "paused");
    assert!(pump(
        &|| app.get_media_duration() > 500.,
        Duration::from_secs(2)
    ));
    // End of stream before the next state poll must revoke a confirmed Play
    // intent too; a single subsequent Play must restart the clock.
    app.invoke_media_action("pause".into(), "".into(), "".into());
    assert!(pump(
        &|| app.get_media_state() == "paused" && app.get_media_transport_intent().is_empty(),
        Duration::from_secs(2)
    ));
    let end = app.get_media_duration();
    app.invoke_media_action(
        format!("seek:{}", (end - 10.).max(0.) as u64).into(),
        "".into(),
        "".into(),
    );
    app.invoke_media_action("play".into(), "".into(), "".into());
    assert!(
        pump(
            &|| app.get_media_state() == "paused"
                && app.get_media_transport_intent().is_empty()
                && app.get_media_position() >= end - 40.,
            Duration::from_secs(3)
        ),
        "Play intent stuck at end of stream"
    );
    app.invoke_media_action("play".into(), "".into(), "".into());
    assert!(
        pump(
            &|| app.get_media_state() == "playing"
                && app.get_media_position() > 50.
                && app.get_media_position() < end / 2.,
            Duration::from_secs(2)
        ),
        "One Play did not restart actual clock at EOS"
    );
    fixture.tampered.store(true, Ordering::SeqCst);
    app.invoke_media_action("cancel-context".into(), "".into(), "".into());
    pump(&|| false, Duration::from_millis(100));
    crate::media_presentation::take_media_timings();
    app.invoke_attachment_action(
        id.to_string().into(),
        "video/mp4".into(),
        "four-mib.mp4".into(),
        "play".into(),
    );
    assert!(pump(
        &|| app.get_media_state() == "error",
        Duration::from_secs(3)
    ));
    assert_eq!(app.get_media_image().size().width, 0);
    assert!(
        !crate::media_presentation::take_media_timings()
            .iter()
            .any(|(phase, _)| *phase == "native_frame")
    );
    let artifact = std::path::Path::new("artifacts/playback-startup-018").join(format!(
        "{}-four-mib-{}.json",
        std::env::consts::OS,
        std::process::id()
    ));
    std::fs::create_dir_all(artifact.parent().unwrap()).unwrap();
    let report = serde_json::json!({"source":"local-process","complete":true,"rows":rows,"whole_body_before_decode":true,"tamper_rejected":true,"fixture":if paced {"Synthetic H264320x180 padded to4MiB; 25ms metadata/8ms per64KiB pacing"} else {"Operator-provided actual MP4; loopback HTTP, no artificial pacing"},"physical_audio":false,"rendering":"headless Slint software"});
    use std::io::Write;
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(artifact)
        .unwrap()
        .write_all(&serde_json::to_vec_pretty(&report).unwrap())
        .unwrap();
    println!("MEDIA_RESPONSE {}", report);
    app.hide().unwrap();
    runtime.block_on(media.shutdown());
    server.abort();
}
