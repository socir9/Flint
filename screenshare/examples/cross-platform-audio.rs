//! Native cross-OS peer, controlled over private stdin/stdout. Never opens devices.
//! Credentials are accepted only through stdin and never returned or logged.
use reqwest::Method;
use screenshare::{
    network::{api::ApiClient, endpoints::Endpoints, vault::MemoryVault},
    rtc::Rtc,
};
use serde_json::{json, Value};
use std::{
    io::{BufRead, Write},
    path::PathBuf,
    sync::{atomic::Ordering, Arc},
};
use uuid::Uuid;

fn text<'a>(v: &'a Value, key: &str) -> Result<&'a str, &'static str> {
    v[key].as_str().ok_or("missing_input")
}
fn id(v: &Value, key: &str) -> Result<Uuid, &'static str> {
    Uuid::parse_str(text(v, key)?).map_err(|_| "invalid_fixture_id")
}
fn origin(value: &str, scheme: &str, path: &str) -> Result<url::Url, &'static str> {
    let url = url::Url::parse(value).map_err(|_| "invalid_fixture_origin")?;
    if url.scheme() != scheme
        || url.path() != path
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || !matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
    {
        return Err("fixture_origin_not_loopback");
    }
    Ok(url)
}
struct Peer {
    api: Option<Arc<ApiClient>>,
    rtc: Option<Arc<Rtc>>,
    closed: Option<Arc<Rtc>>,
    generation: u64,
    voice_hz: u32,
    screen_hz: u32,
}
impl Peer {
    async fn command(&mut self, input: Value) -> Result<Value, &'static str> {
        let op = text(&input, "op")?;
        if op == "configure" {
            if self.api.is_some()
                || std::env::var("SCREENSHARE_TEST_DISPOSABLE").as_deref() != Ok("1")
            {
                return Err("disposable_guard");
            }
            if text(&input, "expected_os")? != std::env::consts::OS {
                return Err("wrong_operating_system");
            }
            let api = origin(text(&input, "api")?, "http", "/api/v1/")?;
            let mut endpoints =
                Endpoints::new(api.as_str(), true).map_err(|_| "invalid_api_origin")?;
            endpoints.media_origin = origin(text(&input, "media")?, "ws", "/")?;
            let profile = PathBuf::from(text(&input, "profile")?);
            screenshare::diagnostics::initialize(&profile)
                .map_err(|_| "diagnostic_initialization")?;
            screenshare::diagnostics::install_panic_hook();
            let api = Arc::new(
                ApiClient::new(endpoints, Arc::new(MemoryVault::default()))
                    .map_err(|_| "api_initialization")?,
            );
            let user = api
                .authenticate(
                    text(&input, "username")?,
                    text(&input, "password")?,
                    Some("Synthetic audio peer"),
                )
                .await
                .map_err(|_| "fixture_registration_failed")?;
            self.voice_hz = if cfg!(windows) { 440 } else { 660 };
            self.screen_hz = if cfg!(windows) { 880 } else { 1320 };
            self.api = Some(api);
            return Ok(
                json!({"os":std::env::consts::OS,"arch":std::env::consts::ARCH,
                "version":env!("CARGO_PKG_VERSION"),"user_id":user.id,"voice_hz":self.voice_hz,"screen_hz":self.screen_hz}),
            );
        }
        let api = self.api.as_ref().ok_or("not_configured")?;
        match op {
            "friend_request" => {
                let response: Value = api
                    .mutate(
                        Method::POST,
                        "friends/requests",
                        Some(json!({"recipient_id":id(&input,"peer")?})),
                    )
                    .await
                    .map_err(|_| "friend_request_failed")?;
                Ok(json!({"request_id":response["id"]}))
            }
            "accept_friend" => {
                let _: Value = api
                    .mutate(
                        Method::POST,
                        &format!("friends/requests/{}/accept", id(&input, "request")?),
                        None,
                    )
                    .await
                    .map_err(|_| "friend_accept_failed")?;
                Ok(json!({}))
            }
            "conversation" => {
                let response: Value = api
                    .mutate(
                        Method::POST,
                        "direct-conversations",
                        Some(json!({"participant_id":id(&input,"peer")?})),
                    )
                    .await
                    .map_err(|_| "conversation_failed")?;
                Ok(json!({"conversation_id":response["id"]}))
            }
            "call" => {
                let action = text(&input, "action")?;
                if !matches!(action, "start" | "accept" | "end") {
                    return Err("invalid_call_action");
                }
                let response: Value = api
                    .mutate(
                        Method::POST,
                        &format!("media/direct-calls/{}", id(&input, "conversation")?),
                        Some(json!({"action":action,"call_id":id(&input,"call")?})),
                    )
                    .await
                    .map_err(|_| "call_command_failed")?;
                Ok(json!({"state":response["state"]}))
            }
            "call_state" => {
                let call = id(&input, "call")?.to_string();
                let response: Value = api
                    .get("media/direct-calls")
                    .await
                    .map_err(|_| "call_state_failed")?;
                let state = response["items"]
                    .as_array()
                    .and_then(|a| a.iter().find(|c| c["call_id"] == call))
                    .map(|c| c["state"].clone())
                    .unwrap_or(Value::Null);
                Ok(json!({"state":state}))
            }
            "join" => {
                if self.rtc.is_some() {
                    return Err("already_joined");
                }
                // Use the same capability discovery as the desktop call path. The SFU
                // passes this list to Android before it starts a capture or asks for consent.
                let runtime = livekit::rtc_engine::lk_runtime::LkRuntime::instance();
                let factory = runtime.pc_factory();
                let capabilities = factory.get_rtp_receiver_capabilities(libwebrtc::MediaType::Video);
                let receive_codecs: Vec<String> = ["h264", "h265", "av1", "vp8", "vp9"]
                    .into_iter()
                    .filter(|codec| {
                        capabilities.codecs.iter().any(|entry| {
                            entry.mime_type.eq_ignore_ascii_case(&format!("video/{codec}"))
                        })
                    })
                    .map(str::to_owned)
                    .collect();
                let grant = api
                    .media_token_with_codecs(
                        id(&input, "conversation")?,
                        "direct_call",
                        &["microphone", "screen_share", "screen_share_audio"],
                        Some(&receive_codecs),
                    )
                    .await
                    .map_err(|_| "media_grant_failed")?;
                let rtc = Rtc::connect_synthetic(&grant.server_url, &grant.participant_token)
                    .await
                    .map_err(|_| "media_connect_failed")?;
                rtc.publish_synthetic_tone(false, self.voice_hz)
                    .await
                    .map_err(|_| "microphone_publication_failed")?;
                rtc.publish_synthetic_tone(true, self.screen_hz)
                    .await
                    .map_err(|_| "screen_audio_publication_failed")?;
                self.generation += 1;
                self.rtc = Some(rtc);
                Ok(
                    json!({"generation":self.generation,"scoped_room":grant.room_name.ends_with(&id(&input,"call")?.simple().to_string()),
                    "video_receive_codecs":receive_codecs}),
                )
            }
            "video" => {
                let rtc = self.rtc.as_ref().ok_or("not_joined")?;
                rtc.publish_device_color_video()
                    .await
                    .map_err(|_| "video_publication_failed")?;
                Ok(json!({"source":"screen_share","codec":"h264"}))
            }
            "snapshot" => {
                let rtc = self
                    .rtc
                    .as_ref()
                    .or(self.closed.as_ref())
                    .ok_or("no_media_session")?;
                let decoded_screen = rtc.remote.lock().unwrap().as_ref().map(|frame| {
                    let (width, height) = (frame.width as usize, frame.height as usize);
                    let pixels = frame.rgba.as_bytes();
                    let probes = [(1, 3), (2, 3), (3, 5)].map(|(x, y)| {
                        let offset = (height * y / 6 * width + width * x / 6) * 4;
                        [pixels[offset], pixels[offset + 1], pixels[offset + 2]]
                    });
                    json!({"width":width,"height":height,"rgb":probes})
                });
                Ok(
                    json!({"os":std::env::consts::OS,"generation":self.generation,
                    "connected":rtc.connected.load(Ordering::Acquire),"muted":rtc.is_muted(),
                    "audio":rtc.synthetic_observations(),
                    "video_frames":rtc.frames_received.load(Ordering::Acquire),"decoded_screen":decoded_screen}),
                )
            }
            "mute" => {
                let rtc = self.rtc.as_ref().ok_or("not_joined")?.clone();
                let muted = input["muted"].as_bool().ok_or("invalid_mute")?;
                // UI callbacks execute outside Tokio. This thread deliberately does too.
                std::thread::spawn(move || rtc.set_muted(muted))
                    .join()
                    .map_err(|_| "mute_thread_panicked")?
                    .map_err(|_| "mute_failed")?;
                Ok(json!({"muted":muted}))
            }
            "receive" => {
                let rtc = self.rtc.as_ref().ok_or("not_joined")?.clone();
                let screen = input["screen"].as_f64().ok_or("invalid_gain")? as f32;
                let voice = input["voice"].as_f64().ok_or("invalid_gain")? as f32;
                std::thread::spawn(move || rtc.set_receive_volumes(screen, voice))
                    .join()
                    .map_err(|_| "receive_thread_panicked")?;
                Ok(json!({}))
            }
            "disconnect" => {
                if let Some(rtc) = self.rtc.take() {
                    rtc.close().await;
                    self.closed = Some(rtc);
                }
                Ok(json!({}))
            }
            "quit" => {
                if let Some(rtc) = self.rtc.take() {
                    rtc.close().await;
                }
                api.logout(false)
                    .await
                    .map_err(|_| "fixture_logout_failed")?;
                Ok(json!({}))
            }
            _ => Err("unknown_operation"),
        }
    }
}
fn main() {
    // The test peer drives a debug RTC join directly instead of spawning it as a
    // production UI task. Give that future room on the Windows executable's stack.
    std::thread::Builder::new()
        .name("cross-platform-peer".into())
        .stack_size(32 * 1024 * 1024)
        .spawn(run_peer)
        .expect("start the test peer")
        .join()
        .expect("join the test peer");
}

#[tokio::main(flavor = "multi_thread", worker_threads = 4)]
async fn run_peer() {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if line.len() > 16_384 || tx.send(line).is_err() {
                break;
            }
        }
    });
    let mut peer = Peer {
        api: None,
        rtc: None,
        closed: None,
        generation: 0,
        voice_hz: 0,
        screen_hz: 0,
    };
    while let Some(line) = rx.recv().await {
        let input = serde_json::from_str::<Value>(&line).unwrap_or(Value::Null);
        let sequence = input["sequence"].clone();
        let quit = input["op"] == "quit";
        let output = match peer.command(input).await {
            Ok(result) => json!({"sequence":sequence,"ok":true,"result":result}),
            Err(code) => json!({"sequence":sequence,"ok":false,"code":code}),
        };
        println!("{output}");
        let _ = std::io::stdout().flush();
        if quit {
            return;
        }
    }
    if let Some(rtc) = peer.rtc.take() {
        rtc.close().await;
    }
}
