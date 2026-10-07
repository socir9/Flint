//! Controller regressions with offscreen Slint and owned synthetic sources only.
use super::*;

#[test]
fn file_drop_extensions_match_server_policy_without_accepting_executables() {
    for (filename, mime) in [
        ("voice.opus", "audio/ogg"),
        ("audio.wave", "audio/wav"),
        ("image.jpe", "image/jpeg"),
        ("movie.m4v", "video/mp4"),
        ("notes.md", "text/plain"),
        ("paper.pdf", "application/pdf"),
    ] {
        assert_eq!(
            attachment_mime(std::path::Path::new(filename)).unwrap(),
            mime
        );
    }
    for filename in ["app.exe", "script.js", "archive.zip", "file.unknown"] {
        assert!(attachment_mime(std::path::Path::new(filename)).is_err());
    }
    assert_eq!(webm_mime(b"bounded header A_OPUS"), "audio/webm");
    assert_eq!(webm_mime(b"bounded header V_VP9 A_OPUS"), "video/webm");
}
use orbitchat::network::{endpoints::Endpoints, vault::MemoryVault};
use slint::platform::{
    Platform, WindowAdapter,
    software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
};
use std::{
    rc::Rc,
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
fn offscreen() -> (OrbitChat, std::sync::mpsc::Receiver<UiEvent>) {
    let (sender, receiver) = std::sync::mpsc::sync_channel(256);
    slint::platform::set_platform(Box::new(TestPlatform {
        window: MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer),
        sender,
    }))
    .unwrap();
    (OrbitChat::new().unwrap(), receiver)
}
fn pump(
    receiver: &std::sync::mpsc::Receiver<UiEvent>,
    condition: impl Fn() -> bool,
    timeout: Duration,
) -> bool {
    let started = Instant::now();
    loop {
        while let Ok(event) = receiver.try_recv() {
            event();
        }
        slint::platform::update_timers_and_animations();
        if condition() {
            return true;
        }
        if started.elapsed() >= timeout {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap()
}
fn api(url: &str, media: Option<&str>) -> Arc<ApiClient> {
    let mut endpoints = Endpoints::new(url, true).unwrap();
    if let Some(media) = media {
        endpoints.media_origin = media.parse().unwrap();
    }
    Arc::new(ApiClient::new(endpoints, Arc::new(MemoryVault::default())).unwrap())
}

#[test]
fn actual_preferences_callback_applies_noise_reduction_to_live_local_monitor() {
    const NAME: &str = "media_presentation::media_session_tests::actual_preferences_callback_applies_noise_reduction_to_live_local_monitor";
    if std::env::var("ORBITCHAT_MEDIA_SESSION_CHILD").as_deref() != Ok(NAME) {
        // Slint's event-loop proxy is process-wide, as in the other controller regressions.
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", NAME, "--nocapture"])
            .env("ORBITCHAT_MEDIA_SESSION_CHILD", NAME);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        assert!(command.status().unwrap().success());
        return;
    }
    let runtime = runtime();
    let (app, receiver) = offscreen();
    app.set_noise_suppression(false);
    assert!(!preferences_from_ui(&app).noise_suppression);
    let api = api("http://127.0.0.1:9/api/v1/", None);
    let (commands, _) = mpsc::channel(4);
    let bound = MediaPresentation::bind_synthetic(&app, api, commands, &runtime);
    app.invoke_media_action("Start local microphone test".into(), "".into(), "".into());
    assert!(
        pump(
            &receiver,
            || app.get_mic_test_active() && app.get_input_level() > 0.56,
            Duration::from_secs(4)
        ),
        "UI Off was lost before starting the actual microphone monitor"
    );
    let original_level = app.get_input_level();
    app.set_noise_suppression(true);
    app.invoke_media_action("apply-preferences".into(), "".into(), "".into());
    assert!(
        pump(
            &receiver,
            || app.get_mic_test_active() && app.get_input_level() < original_level - 0.07,
            Duration::from_secs(4)
        ),
        "Actual preference watch did not apply Standard to the running monitor"
    );
    app.set_noise_suppression(false);
    app.invoke_media_action("apply-preferences".into(), "".into(), "".into());
    assert!(
        pump(
            &receiver,
            || app.get_input_level() > original_level - 0.03,
            Duration::from_secs(4)
        ),
        "Actual preference callback did not restore Off without restarting the test"
    );
    app.invoke_media_action("Stop local microphone test".into(), "".into(), "".into());
    assert!(pump(
        &receiver,
        || !app.get_mic_test_active() && app.get_input_level() == 0.0,
        Duration::from_secs(3)
    ));
    runtime.block_on(bound.shutdown());
}
fn native_track() -> livekit::track::LocalAudioTrack {
    use libwebrtc::{audio_source::native::NativeAudioSource, prelude::*};
    livekit::track::LocalAudioTrack::create_audio_track(
        "owned-synthetic-microphone",
        RtcAudioSource::Native(NativeAudioSource::new(
            AudioSourceOptions::default(),
            48000,
            1,
            100,
        )),
    )
}

#[test]
fn account_cancellation_closes_native_gate_and_clears_old_preview_visibility() {
    const NAME: &str = "media_presentation::media_session_tests::account_cancellation_closes_native_gate_and_clears_old_preview_visibility";
    if std::env::var("ORBITCHAT_MEDIA_SESSION_CHILD").as_deref() != Ok(NAME) {
        // Slint's event-loop proxy is process-wide. Keep this actual offscreen
        // controller test independent of the existing preview test's platform.
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", NAME, "--nocapture"])
            .env("ORBITCHAT_MEDIA_SESSION_CHILD", NAME);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let status = command.status().unwrap();
        assert!(
            status.success(),
            "isolated native media cancellation test failed: {status}"
        );
        return;
    }
    let runtime = runtime();
    let (app, receiver) = offscreen();
    let api = api("http://127.0.0.1:1/api/v1/", None);
    let track = native_track();
    let transmit_track = Arc::new(Mutex::new(Some(track.clone())));
    let state = Session {
        synthetic_output: true,
        transmit_track,
        ptt_enabled: true,
        ptt_held: true,
        ..Default::default()
    };
    app.set_call_status("connected".into());
    app.set_microphone_on(true);
    app.set_camera_on(true);
    app.set_local_video_visible(true);
    app.set_input_level(0.5);
    app.set_mic_test_active(true);
    app.set_call_quality("Excellent".into());
    app.set_media_open(true);
    let (commands, _commands_rx) = mpsc::channel(4);
    let (_actions, actions_rx) = mpsc::channel(4);
    let (_transmit, transmit_rx) = tokio::sync::watch::channel((true, true));
    let stop = CancellationToken::new();
    let worker = runtime.spawn(run(
        (actions_rx, transmit_rx),
        app.as_weak(),
        api.clone(),
        commands,
        Arc::new(Mutex::new(CancellationToken::new())),
        stop.clone(),
        state,
    ));
    runtime.block_on(api.invalidate());
    let cleared = pump(
        &receiver,
        || app.get_call_status() == "idle" && !app.get_media_open(),
        Duration::from_secs(2),
    );
    stop.cancel();
    runtime.block_on(worker).unwrap();
    assert!(cleared, "cancelled account did not clear its media view");
    assert!(
        track.is_muted(),
        "old native microphone retained an open gate"
    );
    assert!(
        !app.get_local_video_visible(),
        "old local camera preview remained visible"
    );
    assert_eq!(
        app.get_input_level(),
        0.,
        "old microphone meter survived cancellation"
    );
    assert!(
        !app.get_mic_test_active(),
        "cancelled account retained its microphone test state"
    );
    assert_eq!(app.get_call_quality(), "Not in a call");
}

#[test]
fn closing_settings_stops_local_test_and_settings_devices_keep_the_page_open() {
    const NAME: &str = "media_presentation::media_session_tests::closing_settings_stops_local_test_and_settings_devices_keep_the_page_open";
    if std::env::var("ORBITCHAT_MEDIA_SESSION_CHILD").as_deref() != Ok(NAME) {
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", NAME, "--nocapture"])
            .env("ORBITCHAT_MEDIA_SESSION_CHILD", NAME);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        assert!(command.status().unwrap().success());
        return;
    }
    let runtime = runtime();
    let (app, events) = offscreen();
    let api = api("http://127.0.0.1:1/api/v1/", None);
    app.set_settings_open(true);
    app.set_input_volume(0.3);
    app.set_output_volume(0.7);
    app.set_camera_quality("1080p".into());
    app.set_screen_quality("1080p60".into());
    app.set_video_codec("vp9".into());
    app.set_audio_bitrate(96);
    app.set_receive_quality("low".into());
    let saved = preferences_from_ui(&app);
    assert_eq!(
        (saved.input_volume, saved.output_volume, saved.audio_bitrate),
        (0.3, 0.7, 96)
    );
    assert_eq!(
        (
            saved.camera_quality.as_str(),
            saved.screen_quality.as_str(),
            saved.video_codec.as_str(),
            saved.receive_quality.as_str()
        ),
        ("1080p", "1080p60", "vp9", "low")
    );
    show(
        &app.as_weak(),
        Dialog {
            title: "Audio devices".into(),
            kind: "audio-devices".into(),
            ..Default::default()
        },
    );
    pump(&events, || false, Duration::from_millis(20));
    assert!(app.get_dialog_title().is_empty());
    assert!(app.get_settings_open());
    let mut state = Session {
        synthetic_output: true,
        mic_test: Some(MicTest::start(true, None, None).unwrap()),
        ..Default::default()
    };
    app.set_mic_test_active(true);
    app.set_input_level(0.6);
    let (commands, _receiver) = mpsc::channel(4);
    runtime
        .block_on(media_action(
            &mut state,
            &app.as_weak(),
            &api,
            &commands,
            ("close-devices", "", "", api.epoch()),
            CancellationToken::new(),
        ))
        .unwrap();
    assert!(state.mic_test.is_none());
    assert!(pump(
        &events,
        || !app.get_mic_test_active() && app.get_input_level() == 0.,
        Duration::from_secs(1)
    ));
    // The actual media callback must reject programmatic test requests too;
    // disabling the settings button alone is not the capture boundary.
    let media = MediaPresentation::bind_synthetic(&app, api, commands, &runtime);
    for (status, direct) in [("connecting", false), ("connected", false), ("idle", true)] {
        app.set_call_status(status.into());
        app.set_direct_call_active(direct);
        app.set_error("".into());
        app.invoke_media_action("Start local microphone test".into(), "".into(), "".into());
        assert!(
            app.get_error().contains("Leave or cancel the call"),
            "local test was accepted while status={status}, direct={direct}"
        );
        assert!(!app.get_mic_test_active());
    }
    runtime.block_on(media.shutdown());
}

#[test]
fn pending_microphone_close_bypasses_full_queue_and_slider_changes_coalesce() {
    const NAME: &str = "media_presentation::media_session_tests::pending_microphone_close_bypasses_full_queue_and_slider_changes_coalesce";
    if std::env::var("ORBITCHAT_MEDIA_SESSION_CHILD").as_deref() != Ok(NAME) {
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", NAME, "--nocapture"])
            .env("ORBITCHAT_MEDIA_SESSION_CHILD", NAME);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        assert!(command.status().unwrap().success());
        return;
    }
    // No actor task runs until block_on, giving deterministic queue pressure
    // and a startup that is pending when Settings closes.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let (app, events) = offscreen();
    let api = api("http://127.0.0.1:1/api/v1/", None);
    let (commands, _receiver) = mpsc::channel(4);
    let media = MediaPresentation::bind_synthetic(&app, api.clone(), commands, &runtime);
    for _ in 0..32 {
        media
            .sender
            .try_send(MediaCommand::Action(
                "pause".into(),
                String::new(),
                String::new(),
                api.epoch(),
                None,
            ))
            .unwrap();
    }
    assert_eq!(media.sender.capacity(), 0);
    for index in 0..1000 {
        app.set_input_volume((index % 100) as f32 / 100.);
        app.invoke_media_action("apply-preferences".into(), "".into(), "".into());
    }
    assert_eq!(
        media.sender.capacity(),
        0,
        "slider callbacks used the action queue"
    );
    app.invoke_media_action("Start local microphone test".into(), "".into(), "".into());
    assert!(
        app.get_mic_test_active(),
        "pending setup did not hold the desktop capture guard"
    );
    let pending = media.mic_control.current();
    assert!(pending.start);
    app.invoke_media_action("close-devices".into(), "".into(), "".into());
    assert!(
        pending.cancel.is_cancelled(),
        "close depended on the full action queue"
    );
    assert!(!media.mic_control.current().start);
    runtime.block_on(async {
        tokio::time::sleep(Duration::from_millis(50)).await;
    });
    assert!(pump(
        &events,
        || !app.get_mic_test_active(),
        Duration::from_secs(1)
    ));
    assert_eq!(app.get_input_level(), 0.);
    app.set_input_volume(1.0);
    app.invoke_media_action("Start local microphone test".into(), "".into(), "".into());
    runtime.block_on(async {
        tokio::time::sleep(Duration::from_millis(600)).await;
    });
    assert!(
        pump(
            &events,
            || app.get_input_level() > 0.01,
            Duration::from_secs(1)
        ),
        "synthetic monitor never became active"
    );
    for index in 0..1000 {
        app.set_input_volume(if index == 999 { 0.0 } else { 0.5 });
        app.invoke_media_action("apply-preferences".into(), "".into(), "".into());
    }
    runtime.block_on(async {
        tokio::time::sleep(Duration::from_millis(600)).await;
    });
    assert!(
        pump(
            &events,
            || app.get_input_level() == 0.,
            Duration::from_secs(1)
        ),
        "last slider value did not reach the running PCM monitor"
    );
    app.invoke_media_action("close-devices".into(), "".into(), "".into());
    runtime.block_on(media.shutdown());
}

#[test]
fn latest_ptt_release_overrides_a_stale_held_snapshot_when_reasserting_audio() {
    let (transmit, receive) = tokio::sync::watch::channel((true, true));
    let track = native_track();
    let state = Session {
        ptt_enabled: true,
        ptt_held: true,
        transmit_state: Some(receive),
        transmit_track: Arc::new(Mutex::new(Some(track.clone()))),
        ..Default::default()
    };
    transmit.send_replace((true, false));
    assert!(
        state.reassert_audio_gate(false).unwrap(),
        "device completion used a stale held key"
    );
    assert!(track.is_muted(), "orphaned native source kept an open gate");
    transmit.send_replace((false, false));
    assert!(
        !state.reassert_audio_gate(false).unwrap(),
        "disabling PTT did not release its policy gate"
    );
    assert!(
        state.reassert_audio_gate(true).unwrap(),
        "PTT preference overrode manual mute"
    );
}

#[test]
#[ignore = "requires an explicitly owned loopback LiveKit fixture; no physical devices"]
fn owned_livekit_rejoin_preserves_manual_mute_and_camera_failure_discards_old_frames() {
    use axum::{Router, extract::State, routing::post};
    let media =
        std::env::var("ORBITCHAT_MEDIA_TEST_SERVER").expect("owned LiveKit server required");
    let token = std::env::var("ORBITCHAT_MEDIA_TEST_TOKEN").expect("owned LiveKit grant required");
    assert!(media.starts_with("ws://127.0.0.1:"));
    let runtime = runtime();
    let (app, receiver) = offscreen();
    let room_name = std::env::var("ORBITCHAT_MEDIA_TEST_ROOM").unwrap();
    async fn media_token(
        State(config): State<serde_json::Value>,
        axum::Json(body): axum::Json<serde_json::Value>,
    ) -> axum::Json<serde_json::Value> {
        axum::Json(serde_json::json!({
            "server_url":config["media"], "participant_token":config["token"], "room_name":config["room"],
            "resource_id":body["resource_id"], "resource_type":body["resource_type"], "publish_sources":body["publish_sources"],
        }))
    }
    let router = Router::new()
        .route("/api/v1/media/token", post(media_token))
        .with_state(serde_json::json!({"media":media, "token":token, "room":room_name}));
    let listener = runtime
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .unwrap();
    let address = listener.local_addr().unwrap();
    let server = runtime.spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    let api = api(&format!("http://{address}/api/v1/"), Some(&media));
    let id = Uuid::from_u128(91);
    app.set_ptt_enabled(true);
    let (commands, _commands_rx) = mpsc::channel(4);
    let bound = MediaPresentation::bind_synthetic(&app, api.clone(), commands, &runtime);
    app.invoke_media_action("join".into(), id.to_string().into(), "direct_call".into());
    assert!(
        pump(
            &receiver,
            || app.get_call_status() == "connected",
            Duration::from_secs(5)
        ),
        "bound synthetic call did not join"
    );
    assert!(
        !app.get_microphone_on(),
        "first call ignored the saved PTT preference"
    );
    runtime.block_on(bound.shutdown());
    app.set_ptt_enabled(false);
    let (commands, _commands_rx) = mpsc::channel(4);
    let mut state = Session {
        synthetic_output: true,
        ..Default::default()
    };
    runtime
        .block_on(join(
            &mut state,
            &api,
            id,
            "direct_call",
            app.as_weak(),
            vec!["microphone".into()],
        ))
        .unwrap();
    runtime
        .block_on(media_action(
            &mut state,
            &app.as_weak(),
            &api,
            &commands,
            ("toggle-microphone", "", "", api.epoch()),
            CancellationToken::new(),
        ))
        .unwrap();
    runtime
        .block_on(require_source(&mut state, &app.as_weak(), &api, "camera"))
        .unwrap();
    pump(&receiver, || false, Duration::from_millis(50));
    let preserved = state.muted;
    let microphone_visible = app.get_microphone_on();
    state.muted = false;
    state.ptt_enabled = true;
    state.ptt_held = true;
    app.set_ptt_enabled(true);
    runtime
        .block_on(require_source(
            &mut state,
            &app.as_weak(),
            &api,
            "screen_share",
        ))
        .unwrap();
    pump(&receiver, || false, Duration::from_millis(50));
    assert!(
        !state.ptt_held && !app.get_microphone_on(),
        "same-call rejoin retained an open PTT hold"
    );
    state.preferences.input_device = Some("previous-input".into());
    state.preferences.output_device = Some("previous-output".into());
    // The synthetic call has no platform ADM. Rejected choices must preserve
    // preferences; this is software failure coverage, not physical enumeration.
    state.synthetic_output = false;
    for kind in ["input", "output"] {
        assert!(
            runtime
                .block_on(media_action(
                    &mut state,
                    &app.as_weak(),
                    &api,
                    &commands,
                    (
                        "select-device",
                        &format!("{kind}:unavailable"),
                        "",
                        api.epoch()
                    ),
                    CancellationToken::new()
                ))
                .is_err()
        );
        assert!(
            !state.ptt_held && !app.get_microphone_on(),
            "failed audio choice opened PTT"
        );
    }
    assert_eq!(
        state.preferences.input_device.as_deref(),
        Some("previous-input")
    );
    assert_eq!(
        state.preferences.output_device.as_deref(),
        Some("previous-output")
    );
    state.synthetic_output = true;
    // Keep the predecessor explicitly at 360p, then replace it through the
    // controller with the selected 720p profile. Both are actual videotestsrc
    // frames published to the owned SFU, not inherited helper defaults.
    let callback = frames(
        app.as_weak(),
        api.clone(),
        api.epoch(),
        state.camera_generation.clone(),
        FrameTarget::Local,
    );
    state.camera = Some(
        runtime
            .block_on(Publisher::camera_with_preferences(
                state.call.as_ref().unwrap().room.clone(),
                true,
                None,
                callback.clone(),
                "360p",
                "vp8",
            ))
            .unwrap(),
    );
    assert!(
        pump(
            &receiver,
            || {
                let size = app.get_local_video_image().size();
                (size.width, size.height) == (640, 360)
            },
            Duration::from_secs(3)
        ),
        "synthetic predecessor did not produce the selected 640x360 preview"
    );
    app.set_camera_on(true);
    app.set_local_video_visible(true);
    state.preferences.camera_device = Some("previous-camera".into());
    let publications = state
        .call
        .as_ref()
        .unwrap()
        .room
        .local_participant()
        .track_publications();
    assert_eq!(publications.len(), 1);
    let previous_sid = publications.keys().next().unwrap().clone();
    state.preferences.camera_quality = "720p".into();
    runtime
        .block_on(media_action(
            &mut state,
            &app.as_weak(),
            &api,
            &commands,
            ("select-camera", "owned-generated-camera", "", api.epoch()),
            CancellationToken::new(),
        ))
        .unwrap();
    assert!(
        pump(
            &receiver,
            || {
                let size = app.get_local_video_image().size();
                app.get_camera_on()
                    && app.get_local_video_visible()
                    && (size.width, size.height) == (1280, 720)
            },
            Duration::from_secs(3)
        ),
        "replacement did not apply the selected 1280x720 camera profile"
    );
    let publications = state
        .call
        .as_ref()
        .unwrap()
        .room
        .local_participant()
        .track_publications();
    assert_eq!(
        publications.len(),
        1,
        "camera replacement left the previous track published"
    );
    assert!(
        !publications.contains_key(&previous_sid),
        "camera replacement retained its old publication"
    );
    assert_eq!(
        state.preferences.camera_device.as_deref(),
        Some("owned-generated-camera")
    );
    let callback = frames(
        app.as_weak(),
        api.clone(),
        api.epoch(),
        state.camera_generation.clone(),
        FrameTarget::Local,
    );
    let call_stamp = state.call_generation.load(Ordering::SeqCst);
    // Closing the owned room forces constructor failure before any physical Capture is reached.
    runtime
        .block_on(state.call.as_ref().unwrap().room.close())
        .unwrap();
    state.synthetic_output = false;
    let switched = runtime.block_on(media_action(
        &mut state,
        &app.as_weak(),
        &api,
        &commands,
        ("select-camera", "unavailable-camera", "", api.epoch()),
        CancellationToken::new(),
    ));
    callback(Frame {
        width: 2,
        height: 2,
        rgba: vec![255; 16],
        timestamp_us: 0,
    });
    pump(&receiver, || false, Duration::from_millis(50));
    let stale_visible = app.get_camera_on()
        || app.get_local_video_visible()
        || app.get_local_video_image().size().width > 0;
    let choice = state.preferences.camera_device.clone();
    runtime.block_on(leave(&mut state));
    assert_eq!(
        state.call_generation.load(Ordering::SeqCst),
        call_stamp + 1,
        "camera switching invalidated remote-call callbacks"
    );
    state.synthetic_output = true;
    runtime
        .block_on(join(
            &mut state,
            &api,
            id,
            "direct_call",
            app.as_weak(),
            vec!["microphone".into(), "camera".into()],
        ))
        .unwrap();
    let room = state.call.as_ref().unwrap().room.clone();
    let camera_frames = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let received = camera_frames.clone();
    let local = frames(
        app.as_weak(),
        api.clone(),
        api.epoch(),
        state.camera_generation.clone(),
        FrameTarget::Local,
    );
    state.camera = Some(
        runtime
            .block_on(Publisher::camera_with_preferences(
                room.clone(),
                true,
                None,
                Arc::new(move |frame| {
                    received.fetch_add(1, Ordering::SeqCst);
                    local(frame);
                }),
                &state.preferences.camera_quality,
                &state.preferences.video_codec,
            ))
            .unwrap(),
    );
    let output =
        std::path::PathBuf::from(std::env::var_os("ORBITCHAT_MEDIA_TEST_ARTIFACTS").unwrap())
            .join("cancelled-session.ogg");
    assert!(
        !output.exists(),
        "historical synthetic recording must be preserved"
    );
    let recording = Recording::start(output, true, None)
        .unwrap()
        .finalize(true)
        .unwrap();
    state.player = Some(
        Playback::open(
            &recording.path,
            true,
            frames(
                app.as_weak(),
                api.clone(),
                api.epoch(),
                state.player_generation.clone(),
                FrameTarget::Player,
            ),
        )
        .unwrap(),
    );
    state.player.as_ref().unwrap().play().unwrap();
    state.mic_test = Some(MicTest::start(true, None, None).unwrap());
    let old_track = native_track();
    state.transmit_track = Arc::new(Mutex::new(Some(old_track.clone())));
    assert!(pump(
        &receiver,
        || {
            let size = app.get_local_video_image().size();
            camera_frames.load(Ordering::SeqCst) > 1 && (size.width, size.height) == (1280, 720)
        },
        Duration::from_secs(3)
    ));
    app.set_camera_on(true);
    app.set_local_video_visible(true);
    app.set_media_open(true);
    let (_actions, actions_rx) = mpsc::channel(4);
    let (_transmit, transmit_rx) = tokio::sync::watch::channel((true, false));
    let stop = CancellationToken::new();
    let worker = runtime.spawn(run(
        (actions_rx, transmit_rx),
        app.as_weak(),
        api.clone(),
        commands,
        Arc::new(Mutex::new(CancellationToken::new())),
        stop.clone(),
        state,
    ));
    runtime.block_on(api.invalidate());
    let cancelled = pump(
        &receiver,
        || {
            app.get_call_status() == "idle"
                && !app.get_media_open()
                && !app.get_local_video_visible()
        },
        Duration::from_secs(3),
    );
    let stopped_count = camera_frames.load(Ordering::SeqCst);
    pump(&receiver, || false, Duration::from_millis(150));
    let retained_source = camera_frames.load(Ordering::SeqCst) != stopped_count;
    stop.cancel();
    runtime.block_on(worker).unwrap();
    server.abort();
    assert!(
        switched.is_err(),
        "closed owned room unexpectedly accepted a publisher"
    );
    assert_eq!(
        choice.as_deref(),
        Some("owned-generated-camera"),
        "failed camera switch saved an unavailable choice"
    );
    assert!(
        !stale_visible,
        "failed camera replacement retained its on state or stale preview frame"
    );
    assert!(
        preserved && !microphone_visible,
        "same-call source escalation discarded manual mute"
    );
    assert!(
        cancelled && !retained_source,
        "account cancellation retained the old synthetic camera or player"
    );
    assert!(
        old_track.is_muted(),
        "cancelled account retained an open native microphone"
    );
    assert!(
        room.local_participant().track_publications().is_empty(),
        "cancelled account retained an SFU publication"
    );
    // Explicit SDK close leaves connection_state() as its last snapshot. The
    // owned handle must be closed and all published tracks must be removed.
    assert!(matches!(
        runtime.block_on(room.close()),
        Err(livekit::RoomError::AlreadyClosed)
    ));
    assert_eq!(app.get_media_state(), "idle");
    assert_eq!(app.get_input_level(), 0.);
}

#[test]
fn microphone_meter_is_visible_for_quiet_speech_and_rejects_invalid_samples() {
    let (fraction, label) = microphone_meter(0.01);
    assert!((fraction - 1. / 3.).abs() < 0.001);
    assert!(label.contains("-40 dBFS"));
    for value in [0., -1., f32::NAN, f32::INFINITY] {
        assert_eq!(microphone_meter(value).0, 0.);
    }
    assert_eq!(microphone_meter(2.).0, 1.);
}

#[test]
fn pending_device_selection_cannot_be_overtaken_by_microphone_test_and_is_saved() {
    const NAME: &str = "media_presentation::media_session_tests::pending_device_selection_cannot_be_overtaken_by_microphone_test_and_is_saved";
    if std::env::var("ORBITCHAT_MEDIA_SESSION_CHILD").as_deref() != Ok(NAME) {
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", NAME, "--nocapture"])
            .env("ORBITCHAT_MEDIA_SESSION_CHILD", NAME);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        assert!(command.status().unwrap().success());
        return;
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let (app, receiver) = offscreen();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("settings.json");
    let writer = crate::settings::bind_with_path(&app, path.clone()).unwrap();
    app.set_call_status("idle".into());
    let (commands, _commands) = mpsc::channel(4);
    let media = MediaPresentation::bind_synthetic(
        &app,
        api("http://127.0.0.1:1/api/v1/", None),
        commands,
        &runtime,
    );
    // Current-thread runtime is intentionally not polled yet: selection stays queued.
    app.invoke_media_action(
        "select-device".into(),
        "input:owned-synthetic-input".into(),
        "audio".into(),
    );
    assert!(app.get_device_selection_pending());
    app.invoke_media_action("Start local microphone test".into(), "".into(), "".into());
    assert!(
        !app.get_mic_test_active(),
        "The new selection must commit before capture starts"
    );
    assert!(app.get_error().contains("Wait for device selection"));
    for _ in 0..50 {
        runtime.block_on(async {
            tokio::time::sleep(Duration::from_millis(10)).await;
        });
        pump(
            &receiver,
            || !app.get_device_selection_pending(),
            Duration::from_millis(1),
        );
        if !app.get_device_selection_pending() {
            break;
        }
    }
    assert!(!app.get_device_selection_pending());
    assert_eq!(app.get_input_device(), "owned-synthetic-input");
    let camera_api = api("http://127.0.0.1:1/api/v1/", None);
    let mut session = Session {
        synthetic_output: true,
        ..Default::default()
    };
    let (commands, _receiver) = mpsc::channel(4);
    app.set_device_selection_pending(true);
    runtime
        .block_on(media_action(
            &mut session,
            &app.as_weak(),
            &camera_api,
            &commands,
            (
                "select-camera",
                "owned-synthetic-camera",
                "camera",
                camera_api.epoch(),
            ),
            CancellationToken::new(),
        ))
        .unwrap();
    // Leave/toggle happens before the selection's UI completion callback.
    session.camera_generation.fetch_add(1, Ordering::SeqCst);
    pump(
        &receiver,
        || !app.get_device_selection_pending(),
        Duration::from_secs(1),
    );
    assert!(
        !app.get_device_selection_pending(),
        "Stale preview must not strand the accepted selection"
    );
    assert_eq!(app.get_camera_device(), "owned-synthetic-camera");
    assert!(!app.get_camera_on());
    assert!(!app.get_local_video_visible());
    drop(media);
    drop(writer);
    assert_eq!(
        orbitchat::preferences::Preferences::load(&path)
            .unwrap()
            .input_device
            .as_deref(),
        Some("owned-synthetic-input")
    );
}
