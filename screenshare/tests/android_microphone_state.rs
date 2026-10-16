//! Exercise the production Android Rust adapter with a fake JNI boundary.
//! No device, permissions, microphone, network or speaker access.
pub use screenshare::{diagnostics, media_stats};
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
        pub commands: Vec<Value>,
    }
    thread_local! { pub static STATE: RefCell<Boundary> = RefCell::new(Boundary::default()); }
    pub fn request(action: &str, payload: &str) -> Result<String, String> {
        STATE.with(|state| {
            let mut state = state.borrow_mut();
            match action {
                "rtcState" => Ok(json!({"connected":true,"remoteVideo":false,
                    "microphoneEnabled":state.enabled,"microphoneFailureRequest":state.failure,
                    "error":if state.failure>0 {"Microphone permission was denied."} else {""}})
                .to_string()),
                "rtcMute" => {
                    state.commands.push(serde_json::from_str(payload).unwrap());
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
        tokio_util::sync::CancellationToken::new(),
    )
    .await
    .unwrap()
}

#[tokio::test(flavor = "current_thread")]
async fn denied_unmute_can_be_retried_without_an_extra_timer_tick() {
    let rtc = connect().await;
    rtc.set_muted(false).unwrap();
    native::STATE.with(|s| s.borrow_mut().failure = 1);
    rtc.poll();
    assert!(rtc.set_muted(false).is_err());
    assert!(rtc.is_muted());
    // User explicitly tries again after the UI restores its actual mute state.
    rtc.set_muted(false).unwrap();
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
    rtc.set_muted(false).unwrap(); // request 1
    rtc.set_muted(true).unwrap(); // request 2 supersedes permission request
    native::STATE.with(|s| s.borrow_mut().failure = 1);
    rtc.poll();
    assert!(
        rtc.set_muted(true).is_ok(),
        "Superseded failure must not roll back the current intent"
    );
    native::STATE.with(|s| assert_eq!(s.borrow().commands.len(), 2));
}
