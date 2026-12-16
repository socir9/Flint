//! Exercise the production Android Rust adapter with a fake JNI boundary.
//! No device, permissions, microphone, network or speaker access.
pub use screenshare::{diagnostics, media_join, media_stats};
#[allow(dead_code)]
#[path = "../android/src/rtc.rs"]
mod android_rtc;
#[allow(dead_code)]
#[path = "../android/src/video_policy.rs"]
mod video_policy;

mod native {
    use serde_json::{json, Value};
    use std::cell::RefCell;
    #[derive(Default)]
    pub struct Boundary {
        pub enabled: bool,
        pub failure: u64,
        pub requires_user_action: bool,
        pub connections: usize,
        pub active: String,
        pub commands: Vec<Value>,
    }
    thread_local! { pub static STATE: RefCell<Boundary> = RefCell::new(Boundary::default()); }
    pub fn request(action: &str, payload: &str) -> Result<String, String> {
        STATE.with(|state| {
            let mut state = state.borrow_mut();
            match action {
                "rtcConnect" => {
                    state.connections += 1;
                    state.active = serde_json::from_str::<Value>(payload).unwrap()["id"].as_str().unwrap().to_owned();
                    state.enabled = false;
                    Ok("OK".into())
                }
                "rtcState" => Ok(json!({"connected":true,"remoteVideo":false,
                    "microphoneRequiresUserAction":state.requires_user_action,
                    "microphoneEnabled":state.enabled,"microphoneFailureRequest":state.failure,
                    "error":if state.failure>0 {"Microphone permission was denied."} else {""}})
                .to_string()),
                "rtcMute" | "rtcVideo" | "rtcVideoStop" | "rtcCaptureRequest" | "rtcInputGain" | "rtcProcessing" | "rtcBitrate" | "rtcClose" => {
                    if action == "rtcClose" && payload == state.active {
                        state.active.clear(); state.enabled = false;
                    }
                    state.commands.push(json!({"action":action,"payload":serde_json::from_str::<Value>(payload).unwrap_or(json!(payload))}));
                    Ok("OK".into())
                }
                _ => Ok("OK".into()),
            }
        })
    }
    pub fn frame(_: &str, _: u64, _: u32, _: u32) -> Result<slint::Image, String> {
        Err("No video fixture".into())
    }
    pub fn frame_pixels(_: &str, _: i64, _: u32, _: u32) -> Result<Vec<u8>, String> {
        Err("No video fixture".into())
    }
}

async fn connect() -> std::sync::Arc<android_rtc::Rtc> {
    native::STATE.with(|s| *s.borrow_mut() = native::Boundary::default());
    android_rtc::Rtc::connect_with_microphone(
        "fixture",
        "fixture",
        false,
        "",
        48000,
        media_join::MediaJoin::new(),
    )
    .await
    .unwrap()
}

#[tokio::test(flavor = "current_thread")]
async fn filter_controls_reach_android_without_activating_capture() {
    let rtc = connect().await;
    let settings = screenshare::audio_processing::Settings { noise_suppression: true, gate_enabled: true,
        gate_threshold_db: -45.0, gate_strength: 35.0, auto_gain_strength: 20.0, ..Default::default() };
    rtc.set_audio_processing(settings).unwrap();
    native::STATE.with(|state| {
        let state = state.borrow();
        assert!(!state.enabled);
        let command = state.commands.last().unwrap();
        assert_eq!(command["action"], "rtcProcessing");
        assert_eq!(command["payload"]["settings"]["gate_threshold_db"], -45.0);
        assert_eq!(command["payload"]["settings"]["gate_strength"], 35.0);
        assert_eq!(command["payload"]["settings"]["noise_suppression"], true);
    });
}

#[tokio::test(flavor = "current_thread")]
async fn denied_unmute_can_be_retried_without_an_extra_timer_tick() {
    let rtc = connect().await;
    rtc.set_muted_explicit(false).unwrap();
    native::STATE.with(|s| s.borrow_mut().failure = 1);
    rtc.poll();
    assert!(rtc.set_muted(false).is_err());
    assert!(rtc.is_muted());
    // User explicitly tries again after the UI restores its actual mute state.
    rtc.set_muted_explicit(false).unwrap();
    native::STATE.with(|s| {
        assert_eq!(
            s.borrow().commands.len(),
            2,
            "A denied request must not suppress the next explicit unmute"
        )
    });
}

#[tokio::test(flavor = "current_thread")]
async fn stale_permission_failure_cannot_override_a_newer_mute_request() {
    let rtc = connect().await;
    rtc.set_muted_explicit(false).unwrap(); // request 1
    rtc.set_muted(true).unwrap(); // request 2 supersedes permission request
    native::STATE.with(|s| s.borrow_mut().failure = 1);
    rtc.poll();
    assert!(
        rtc.set_muted(true).is_ok(),
        "Superseded failure must not roll back the current intent"
    );
    native::STATE.with(|s| assert_eq!(s.borrow().commands.len(), 2));
}

#[tokio::test(flavor = "current_thread")]
async fn stale_capture_stop_does_not_cross_jni_after_a_new_start() {
    let rtc = connect().await;
    let (_, first) = rtc.capture_request();
    let stopped = rtc.cancel_capture();
    let (_, second) = rtc.capture_request();
    assert!(second > first);
    let commands_before = native::STATE.with(|s| s.borrow().commands.len());
    rtc.stop_video_before(stopped).await;
    native::STATE.with(|s| {
        assert_eq!(
            s.borrow().commands.len(),
            commands_before,
            "A delayed stop must not be forwarded to the current native publication"
        )
    });
}

fn video(
    camera: bool,
    permit: tokio_util::sync::CancellationToken,
    generation: u64,
) -> android_rtc::VideoSettings {
    android_rtc::VideoSettings {
        #[cfg(feature = "synthetic-media-tests")]
        synthetic: false,
        device: String::new(),
        resolution: "640x480".into(),
        frame_rate: 30,
        bitrate_bps: 1_000_000,
        codec: video_policy::Codec::H264,
        camera,
        capture_audio: false,
        audio_bitrate_bps: 128_000,
        request_cancel: permit,
        request_id: generation,
    }
}

#[tokio::test(flavor = "current_thread")]
async fn camera_and_screen_have_independent_tokens_and_typed_native_stops() {
    let rtc = connect().await;
    let (camera, camera_generation) = rtc.capture_request_for(true);
    rtc.start_video(video(true, camera.clone(), camera_generation))
        .await
        .unwrap();
    let (screen, screen_generation) = rtc.capture_request_for(false);
    rtc.start_video(video(false, screen.clone(), screen_generation))
        .await
        .unwrap();
    assert!(
        !camera.is_cancelled(),
        "Starting screen must not cancel camera"
    );
    rtc.cancel_capture_for(true);
    assert!(camera.is_cancelled());
    assert!(!screen.is_cancelled());
    native::STATE.with(|s| {
        let commands = &s.borrow().commands;
        let stop = commands.last().unwrap();
        assert_eq!(stop["action"], "rtcVideoStop");
        assert_eq!(stop["payload"]["source"], "camera");
        assert_eq!(stop["payload"]["generation"], camera_generation);
        assert!(!commands.iter().any(|c| c["action"] == "rtcMute"));
    });
}

#[tokio::test(flavor = "current_thread")]
async fn delayed_start_and_closed_connection_never_cross_native_boundary() {
    let rtc = connect().await;
    let (old, old_generation) = rtc.capture_request_for(false);
    let (new, new_generation) = rtc.capture_request_for(false);
    assert!(old.is_cancelled());
    native::STATE.with(|s| s.borrow_mut().commands.clear());
    rtc.start_video(video(false, old, old_generation))
        .await
        .unwrap();
    native::STATE.with(|s| assert!(s.borrow().commands.is_empty()));
    rtc.cancel();
    native::STATE.with(|s| s.borrow_mut().commands.clear());
    rtc.start_video(video(false, new, new_generation))
        .await
        .unwrap();
    let (closed, generation) = rtc.capture_request_for(true);
    assert!(closed.is_cancelled());
    rtc.start_video(video(true, closed, generation))
        .await
        .unwrap();
    native::STATE.with(|s| assert!(s.borrow().commands.is_empty()));
}

#[tokio::test(flavor = "current_thread")]
async fn audio_bitrate_updates_the_current_call_without_unmuting() {
    let rtc = connect().await;
    rtc.set_audio_bitrate(192_000).unwrap();
    assert!(rtc.is_muted());
    native::STATE.with(|s| {
        let state = s.borrow();
        assert_eq!(state.connections, 1);
        assert_eq!(state.commands.len(), 1);
        assert_eq!(state.commands[0]["action"], "rtcBitrate");
        assert_eq!(state.commands[0]["payload"]["id"], state.active);
        assert_eq!(state.commands[0]["payload"]["bitrate"], 192_000);
    });
}

#[tokio::test(flavor = "current_thread")]
async fn input_gain_command_never_unmutes_and_clamps_invalid_values() {
    let rtc = connect().await;
    for percent in [0.0, 25.0, 50.0, 100.0, f32::NAN] {
        rtc.set_input_volume(percent);
    }
    assert!(rtc.is_muted());
    native::STATE.with(|s| {
        let state = s.borrow();
        assert_eq!(state.commands.len(), 5);
        assert!(state.commands.iter().all(|c| c["action"] == "rtcInputGain"));
        assert_eq!(
            state
                .commands
                .iter()
                .map(|c| c["payload"]["percent"].as_f64().unwrap())
                .collect::<Vec<_>>(),
            vec![0.0, 25.0, 50.0, 100.0, 0.0]
        );
    });
}

#[tokio::test(flavor = "current_thread")]
async fn reconnect_cannot_replay_ui_unmute_without_a_new_user_action() {
    let rtc = connect().await;
    rtc.set_muted_explicit(false).unwrap();
    native::STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.enabled = false;
        s.requires_user_action = true;
    });
    rtc.poll();
    assert!(rtc.is_muted());
    rtc.set_muted(false).unwrap();
    native::STATE.with(|s| assert_eq!(s.borrow().commands.len(), 1));
    rtc.set_muted_explicit(false).unwrap();
    // A delayed snapshot of the same forced-mute epoch must not cancel this click.
    rtc.poll();
    assert!(!rtc.microphone_requires_user_action());
    native::STATE.with(|s| assert_eq!(s.borrow().commands.len(), 2));
}

#[tokio::test(flavor = "current_thread")]
async fn muted_start_cannot_be_unmuted_by_ui_snapshot_or_gain() {
    let rtc = connect().await;
    assert!(rtc.is_muted());
    assert!(rtc.microphone_requires_user_action());
    rtc.set_muted(false).unwrap(); // stale/default UI snapshot, not a click
    rtc.set_input_volume(100.0);
    rtc.poll();
    rtc.set_muted(false).unwrap();
    native::STATE.with(|s| {
        assert!(s.borrow().commands.iter().all(|c| c["action"] != "rtcMute"));
    });
    rtc.set_muted_explicit(false).unwrap();
    native::STATE.with(|s| {
        assert_eq!(
            s.borrow()
                .commands
                .iter()
                .filter(|c| c["action"] == "rtcMute")
                .count(),
            1
        );
    });
}

#[tokio::test(flavor = "current_thread")]
async fn notification_uses_connection_identity_not_a_reused_ui_or_account_id() {
    let first = connect().await;
    first.cancel();
    let old_id = native::STATE.with(|s| {
        s.borrow()
            .commands
            .iter()
            .find(|c| c["action"] == "rtcClose")
            .unwrap()["payload"]
            .as_str()
            .unwrap()
            .to_owned()
    });
    let second = connect().await;
    assert!(first.belongs_to(&old_id));
    assert!(!second.belongs_to(&old_id));
}
slint::include_modules!();
#[path = "support/capture_thumbnail.rs"]
mod capture_thumbnail;
#[path = "../src/thumbnail_ui.rs"]
mod thumbnail_ui;

#[tokio::test(flavor = "current_thread")]
async fn cancelled_late_grant_cannot_replace_an_active_unmuted_call() {
    let current = connect().await;
    current.set_muted_explicit(false).unwrap();
    let active = native::STATE.with(|s| {
        let mut state = s.borrow_mut();
        state.enabled = true;
        state.active.clone()
    });
    let cancelled = media_join::MediaJoin::new();
    cancelled.cancel(); // A ended while its already-issued media grant was delayed.
    assert!(android_rtc::Rtc::connect_with_microphone(
        "fixture",
        "late-grant-A",
        false,
        "",
        48000,
        cancelled,
    )
    .await
    .is_err());
    native::STATE.with(|s| {
        let state = s.borrow();
        assert_eq!(
            state.active, active,
            "stale A must not enter rtcConnect or close active B"
        );
        assert!(state.enabled);
        assert_eq!(state.connections, 1);
        assert!(!state.commands.iter().any(|c| c["action"] == "rtcClose"));
    });
}
