//! Epoch/cancellation-safe adapter to the supported native Android LiveKit SDK.
use crate::diagnostics::{record, Value as Diagnostic};
use crate::{media_stats::MediaStats, native};
static NEXT_CONNECTION: AtomicU64 = AtomicU64::new(1);
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Mutex,
};
use tokio_util::sync::CancellationToken;
#[derive(Clone)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}
#[derive(Clone)]
pub struct VideoSettings {
    #[cfg(feature = "synthetic-media-tests")]
    pub synthetic: bool,
    pub device: String,
    pub resolution: String,
    pub frame_rate: u64,
    pub bitrate_bps: u64,
    pub codec: crate::video_policy::Codec,
    pub camera: bool,
    pub capture_audio: bool,
    pub audio_bitrate_bps: u64,
    pub request_cancel: CancellationToken,
    pub request_id: u64,
}
pub fn receive_codecs() -> Result<Vec<String>, String> {
    serde_json::from_str(&native::request("rtcCodecs", "")?)
        .map_err(|_| "Android codec discovery failed.".into())
}
#[derive(Default)]
struct Capture {
    generation: u64,
    permit: Option<CancellationToken>,
    phase: String,
}
#[derive(Default)]
struct Captures {
    camera: Capture,
    screen: Capture,
}
impl Captures {
    fn source(&mut self, camera: bool) -> &mut Capture {
        if camera {
            &mut self.camera
        } else {
            &mut self.screen
        }
    }
}
pub struct Rtc {
    id: String,
    connection: u64,
    error_reported: AtomicBool,
    cancel: CancellationToken,
    muted: AtomicBool,
    requested_muted: AtomicBool,
    requires_user_action: AtomicBool,
    privacy_epoch: AtomicU64,
    mute_request: AtomicU64,
    handled_mute_failure: AtomicU64,
    mute_error: Mutex<Option<String>>,
    generation: AtomicU64,
    captures: Mutex<Captures>,
    pub connected: AtomicBool,
    pub remote_sharing: AtomicBool,
    pub screen_audio_active: AtomicBool,
    pub remote: Mutex<Option<Frame>>,
    pub local: Mutex<Option<Frame>>,
    pub error: Mutex<String>,
    pub stats: Mutex<MediaStats>,
    pub receive_stats: Mutex<MediaStats>,
}
impl Rtc {
    pub async fn connect_with_microphone(
        url: &str,
        token: &str,
        microphone: bool,
        device: &str,
        bitrate: u64,
        join: crate::media_join::MediaJoin,
    ) -> Result<Arc<Self>, String> {
        Self::connect_with_audio_settings(url, token, microphone, device, bitrate, 100.0, Default::default(), join).await
    }
    pub async fn connect_with_audio_settings(
        url: &str, token: &str, microphone: bool, device: &str, bitrate: u64,
        input_volume: f32, processing: screenshare::audio_processing::Settings,
        join: crate::media_join::MediaJoin,
    ) -> Result<Arc<Self>, String> {
        let input_volume = if input_volume.is_finite() { input_volume.clamp(0.0,100.0) } else { 0.0 };
        let cancel = join.token();
        let id = uuid::Uuid::new_v4().to_string();
        let connection = NEXT_CONNECTION.fetch_add(1, Ordering::Relaxed);
        record(
            "media_connect_started",
            &[
                ("connection", Diagnostic::Count(connection)),
                ("microphone", Diagnostic::Bool(microphone)),
            ],
        );
        join.admit(|| native::request("rtcConnect", &serde_json::json!({"id":id,"url":url,"token":token,"microphone":microphone,"device":device,"bitrate":bitrate,"inputVolume":input_volume,"processing":processing.normalized()}).to_string()))?;
        let rtc = Arc::new(Self {
            id: id.clone(),
            connection,
            error_reported: AtomicBool::new(false),
            cancel: cancel.clone(),
            muted: AtomicBool::new(!microphone),
            requested_muted: AtomicBool::new(!microphone),
            // A muted startup is not consent to a later timer-driven unmute.
            requires_user_action: AtomicBool::new(!microphone),
            privacy_epoch: AtomicU64::new(0),
            mute_request: AtomicU64::new(0),
            handled_mute_failure: AtomicU64::new(0),
            mute_error: Mutex::new(None),
            generation: AtomicU64::new(0),
            captures: Mutex::new(Captures::default()),
            connected: AtomicBool::new(false),
            remote_sharing: AtomicBool::new(false),
            screen_audio_active: AtomicBool::new(false),
            remote: Mutex::new(None),
            local: Mutex::new(None),
            error: Mutex::new(String::new()),
            stats: Mutex::new(Default::default()),
            receive_stats: Mutex::new(Default::default()),
        });
        // Include time for Android's permission dialog before the media handshake.
        for _ in 0..900 {
            if cancel.is_cancelled() {
                rtc.cancel();
                return Err("Media connection cancelled.".into());
            }
            rtc.poll();
            if rtc.connected.load(Ordering::Acquire) {
                return Ok(rtc);
            }
            let error = rtc.error.lock().unwrap().clone();
            if !error.is_empty() {
                rtc.cancel();
                return Err(error);
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        rtc.cancel();
        Err("Media connection timed out.".into())
    }
    pub fn poll(&self) {
        let state = native::request("rtcState", &self.id)
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .unwrap_or_default();
        let connected = state["connected"].as_bool().unwrap_or(false);
        if self.connected.swap(connected, Ordering::AcqRel) != connected {
            record(
                if connected {
                    "media_connected"
                } else {
                    "media_disconnected"
                },
                &[("connection", Diagnostic::Count(self.connection))],
            );
        }
        if connected {
            if let Some(enabled) = state["microphoneEnabled"].as_bool() {
                self.muted.store(!enabled, Ordering::Release);
            }
        }
        let privacy_epoch = state["microphonePrivacyEpoch"].as_u64().unwrap_or(1);
        if state["microphoneRequiresUserAction"].as_bool() == Some(true)
            && self.privacy_epoch.swap(privacy_epoch, Ordering::AcqRel) != privacy_epoch
        {
            self.requires_user_action.store(true, Ordering::Release);
            self.muted.store(true, Ordering::Release);
            self.requested_muted.store(true, Ordering::Release);
        }
        let failed_request = state["microphoneFailureRequest"].as_u64().unwrap_or(0);
        if failed_request > 0
            && failed_request == self.mute_request.load(Ordering::Acquire)
            && self
                .handled_mute_failure
                .swap(failed_request, Ordering::AcqRel)
                != failed_request
        {
            // A denied intent has completed. Restore the actual state so the
            // user's next explicit retry is not mistaken for the pending request.
            self.requested_muted
                .store(self.is_muted(), Ordering::Release);
            *self.mute_error.lock().unwrap() = Some(
                state["error"]
                    .as_str()
                    .unwrap_or("Microphone change failed.")
                    .to_owned(),
            );
        }
        self.screen_audio_active.store(
            state["screenAudioActive"].as_bool().unwrap_or(false),
            Ordering::Release,
        );
        self.remote_sharing.store(
            state["remoteVideo"].as_bool().unwrap_or(false),
            Ordering::Release,
        );
        if let Some(e) = state["error"].as_str() {
            if !e.is_empty() && !self.error_reported.swap(true, Ordering::AcqRel) {
                record(
                    "media_transport_error",
                    &[("connection", Diagnostic::Count(self.connection))],
                );
            }
            if e.is_empty() {
                self.error_reported.store(false, Ordering::Release);
            }
            *self.error.lock().unwrap() = e.into();
        }
        {
            let mut captures = self.captures.lock().unwrap();
            for (name, camera) in [("camera", true), ("screen", false)] {
                let source = captures.source(camera);
                if state[name]["generation"].as_u64() == Some(source.generation) {
                    if let Some(phase) = state[name]["phase"].as_str() {
                        source.phase = phase.to_owned();
                        if matches!(phase, "idle" | "failed") {
                            if let Some(permit) = source.permit.take() {
                                permit.cancel();
                            }
                        }
                    }
                }
            }
        }
        if self.capture_requested() {
            if let Ok(image) = native::frame("rtcLocal", 0, 480, 270) {
                if let Some(pixels) = image.to_rgba8() {
                    *self.local.lock().unwrap() = Some(Frame {
                        width: 480,
                        height: 270,
                        rgba: pixels.as_bytes().to_vec(),
                    });
                }
            }
        }
        for (key, target) in [("sender", &self.stats), ("receiver", &self.receive_stats)] {
            let value = &state[key];
            let mut stats = MediaStats::default();
            stats.codec = value["codec"].as_str().map(str::to_owned);
            stats.encoder = value["encoderImplementation"].as_str().map(str::to_owned);
            stats.decoder = value["decoderImplementation"].as_str().map(str::to_owned);
            stats.efficient_encoder = value["powerEfficientEncoder"].as_bool().filter(|v| *v);
            let fps = value["framesPerSecond"].as_f64().map(|v| v as f32);
            if key == "sender" {
                stats.encoded_fps = fps;
            } else {
                stats.receive_fps = fps;
            }
            stats.packets_sent = value["packetsSent"].as_u64();
            stats.packets_lost = value["packetsLost"].as_u64();
            stats.jitter_ms = value["jitter"].as_f64().map(|s| s * 1000.0);
            if let (Some(w), Some(h)) =
                (value["frameWidth"].as_u64(), value["frameHeight"].as_u64())
            {
                stats.resolution = Some((w as u32, h as u32));
            }
            stats.fallback = state["fallback"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            *target.lock().unwrap() = stats;
        }
    }
    pub fn poll_video(&self) {
        if self.remote_sharing.load(Ordering::Acquire) {
            if let Ok(rgba) = native::frame_pixels("rtc", 0, 960, 540) {
                *self.remote.lock().unwrap() = Some(Frame {
                    width: 960,
                    height: 540,
                    rgba,
                });
            }
        } else {
            self.remote.lock().unwrap().take();
        }
    }
    pub fn is_muted(&self) -> bool {
        self.muted.load(Ordering::Acquire)
    }
    pub fn belongs_to(&self, id: &str) -> bool {
        self.id == id
    }
    pub fn microphone_requires_user_action(&self) -> bool {
        self.requires_user_action.load(Ordering::Acquire)
    }
    pub fn set_muted_explicit(&self, muted: bool) -> Result<(), String> {
        let forced = self.requires_user_action.swap(false, Ordering::AcqRel);
        let result = self.set_muted(muted);
        if result.is_err() && forced {
            self.requires_user_action.store(true, Ordering::Release);
        }
        result
    }
    pub fn set_muted(&self, muted: bool) -> Result<(), String> {
        if !muted && self.microphone_requires_user_action() {
            return Ok(());
        }
        if let Some(error) = self.mute_error.lock().unwrap().take() {
            return Err(error);
        }
        if muted != self.requested_muted.load(Ordering::Acquire) {
            let request = self.mute_request.fetch_add(1, Ordering::AcqRel) + 1;
            native::request(
                "rtcMute",
                &serde_json::json!({"id":self.id,"muted":muted,"muteRequest":request}).to_string(),
            )?;
            self.requested_muted.store(muted, Ordering::Release);
            record(
                "media_mute_requested",
                &[
                    ("connection", Diagnostic::Count(self.connection)),
                    ("muted", Diagnostic::Bool(muted)),
                ],
            );
        }
        Ok(())
    }
    pub fn set_receive_volumes(&self, screen: f32, voice: f32) {
        let _ = native::request("rtcVolumes", &serde_json::json!({"id":self.id,"screen":screen.clamp(0.0,1.0),"voice":voice.clamp(0.0,1.0)}).to_string());
    }
    pub fn select_microphone(&self, device: &str) -> Result<(), String> {
        native::request("audioRoute", device).map(|_| ())
    }
    pub fn set_audio_bitrate(&self, bitrate: u64) -> Result<(), String> {
        native::request("rtcBitrate", &serde_json::json!({"id":self.id,"bitrate":bitrate}).to_string()).map(|_| ())
    }
    pub fn set_input_volume(&self, percent: f32) {
        let percent = if percent.is_finite() {
            percent.clamp(0.0, 100.0)
        } else {
            0.0
        };
        let _ = native::request(
            "rtcInputGain",
            &serde_json::json!({"id":self.id,"percent":percent}).to_string(),
        );
    }
    pub fn set_audio_processing(&self, settings: screenshare::audio_processing::Settings) -> Result<(), String> {
        native::request("rtcProcessing", &serde_json::json!({"id": self.id, "settings": settings.normalized()}).to_string()).map(|_| ())
    }
    pub fn capture_request_for(&self, camera: bool) -> (CancellationToken, u64) {
        // Keep allocation, cancellation and JNI admission in one critical section.
        let mut captures = self.captures.lock().unwrap();
        let source = captures.source(camera);
        if let Some(old) = source.permit.take() {
            old.cancel();
        }
        let generation = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
        let permit = self.cancel.child_token();
        source.generation = generation;
        source.phase = "requested".into();
        if !permit.is_cancelled()
            && native::request("rtcCaptureRequest", &serde_json::json!({"id":self.id,"source":if camera {"camera"} else {"screen"},"generation":generation}).to_string()).is_err()
        {
            permit.cancel();
            source.phase = "failed".into();
        }
        source.permit = Some(permit.clone());
        (permit, generation)
    }
    pub fn capture_request(&self) -> (CancellationToken, u64) {
        self.capture_request_for(false)
    }
    pub fn cancel_capture_for(&self, camera: bool) {
        let mut captures = self.captures.lock().unwrap();
        let source = captures.source(camera);
        if let Some(permit) = source.permit.take() {
            permit.cancel();
        }
        source.phase = "stopping".into();
        // Fence at command admission, not in an arbitrarily delayed Tokio task.
        let _ = native::request("rtcVideoStop", &serde_json::json!({"id":self.id,"source":if camera {"camera"} else {"screen"},"generation":source.generation}).to_string());
    }
    pub fn cancel_capture(&self) -> u64 {
        self.cancel_capture_for(true);
        self.cancel_capture_for(false);
        self.generation.fetch_add(1, Ordering::AcqRel) + 1
    }
    pub fn capture_requested(&self) -> bool {
        let captures = self.captures.lock().unwrap();
        [&captures.camera, &captures.screen].iter().any(|source| {
            source
                .permit
                .as_ref()
                .is_some_and(|permit| !permit.is_cancelled())
        })
    }
    pub fn capture_phases(&self) -> (String, String) {
        let captures = self.captures.lock().unwrap();
        (captures.camera.phase.clone(), captures.screen.phase.clone())
    }
    pub async fn start_video(self: &Arc<Self>, s: VideoSettings) -> Result<(), String> {
        let mut captures = self.captures.lock().unwrap();
        let source = captures.source(s.camera);
        if s.request_cancel.is_cancelled()
            || self.cancel.is_cancelled()
            || source.generation != s.request_id
        {
            return Ok(());
        }
        let result = native::request("rtcVideo",&serde_json::json!({"id":self.id,"camera":s.camera,"device":s.device,"resolution":s.resolution,"fps":s.frame_rate,"bitrate":s.bitrate_bps,"codec":s.codec.name(),"generation":s.request_id,"captureAudio":s.capture_audio,"audioBitrate":s.audio_bitrate_bps}).to_string());
        if let Err(error) = result {
            source.phase = "failed".into();
            s.request_cancel.cancel();
            return Err(error);
        }
        source.phase = "starting".into();
        Ok(())
    }
    pub async fn stop_video_before(&self, before: u64) {
        // Legacy shared API: source-specific Android stops are admitted synchronously.
        if before == self.generation.load(Ordering::Acquire) {
            self.local.lock().unwrap().take();
        }
    }
    pub async fn stop_video(&self) {
        self.cancel_capture();
        self.local.lock().unwrap().take();
    }
    pub fn cancel(&self) {
        if !self.cancel.is_cancelled() {
            record(
                "media_closed",
                &[("connection", Diagnostic::Count(self.connection))],
            );
        }
        self.cancel.cancel();
        self.cancel_capture();
        self.connected.store(false, Ordering::Release);
        let _ = native::request("rtcClose", &self.id);
    }
    pub async fn close(&self) {
        self.cancel();
    }
}
