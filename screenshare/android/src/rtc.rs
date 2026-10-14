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
pub struct Rtc {
    id: String,
    connection: u64,
    error_reported: AtomicBool,
    cancel: CancellationToken,
    muted: AtomicBool,
    requested_muted: AtomicBool,
    mute_request: AtomicU64,
    handled_mute_failure: AtomicU64,
    mute_error: Mutex<Option<String>>,
    capture: AtomicBool,
    generation: AtomicU64,
    permit: Mutex<Option<CancellationToken>>,
    pub connected: AtomicBool,
    pub remote_sharing: AtomicBool,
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
        cancel: CancellationToken,
    ) -> Result<Arc<Self>, String> {
        let id = uuid::Uuid::new_v4().to_string();
        let connection = NEXT_CONNECTION.fetch_add(1, Ordering::Relaxed);
        record(
            "media_connect_started",
            &[
                ("connection", Diagnostic::Count(connection)),
                ("microphone", Diagnostic::Bool(microphone)),
            ],
        );
        native::request("rtcConnect", &serde_json::json!({"id":id,"url":url,"token":token,"microphone":microphone,"device":device,"bitrate":bitrate}).to_string())?;
        let rtc = Arc::new(Self {
            id: id.clone(),
            connection,
            error_reported: AtomicBool::new(false),
            cancel: cancel.clone(),
            muted: AtomicBool::new(!microphone),
            requested_muted: AtomicBool::new(!microphone),
            mute_request: AtomicU64::new(0),
            handled_mute_failure: AtomicU64::new(0),
            mute_error: Mutex::new(None),
            capture: AtomicBool::new(false),
            generation: AtomicU64::new(0),
            permit: Mutex::new(None),
            connected: AtomicBool::new(false),
            remote_sharing: AtomicBool::new(false),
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
        let failed_request = state["microphoneFailureRequest"].as_u64().unwrap_or(0);
        if failed_request > 0
            && failed_request == self.mute_request.load(Ordering::Acquire)
            && self.handled_mute_failure.swap(failed_request, Ordering::AcqRel) != failed_request
        {
            // A denied intent has completed. Restore the actual state so the
            // user's next explicit retry is not mistaken for the pending request.
            self.requested_muted.store(self.is_muted(), Ordering::Release);
            *self.mute_error.lock().unwrap() = Some(
                state["error"].as_str().unwrap_or("Microphone change failed.").to_owned()
            );
        }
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
        if self.capture_requested() {
            if let Ok(image) = native::frame("rtcLocal", 0, 480, 270) {
                if let Some(pixels) = image.to_rgba8() {
                    *self.local.lock().unwrap() = Some(Frame { width: 480, height: 270, rgba: pixels.as_bytes().to_vec() });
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
                *self.remote.lock().unwrap() = Some(Frame { width: 960, height: 540, rgba });
            }
        } else { self.remote.lock().unwrap().take(); }
    }
    pub fn is_muted(&self) -> bool {
        self.muted.load(Ordering::Acquire)
    }
    pub fn set_muted(&self, muted: bool) -> Result<(), String> {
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
    pub fn capture_request(&self) -> (CancellationToken, u64) {
        self.cancel_capture();
        let stop = CancellationToken::new();
        *self.permit.lock().unwrap() = Some(stop.clone());
        self.capture.store(true, Ordering::Release);
        (stop, self.generation.load(Ordering::Acquire))
    }
    pub fn cancel_capture(&self) -> u64 {
        if let Some(p) = self.permit.lock().unwrap().take() {
            p.cancel();
        }
        self.capture.store(false, Ordering::Release);
        self.generation.fetch_add(1, Ordering::AcqRel) + 1
    }
    pub fn capture_requested(&self) -> bool {
        self.capture.load(Ordering::Acquire)
    }
    pub async fn start_video(self: &Arc<Self>, s: VideoSettings) -> Result<(), String> {
        if s.request_cancel.is_cancelled() || self.cancel.is_cancelled() {
            return Ok(());
        }
        native::request("rtcVideo",&serde_json::json!({"id":self.id,"camera":s.camera,"device":s.device,"resolution":s.resolution,"fps":s.frame_rate,"bitrate":s.bitrate_bps,"codec":s.codec.name(),"generation":s.request_id,"captureAudio":s.capture_audio,"audioBitrate":s.audio_bitrate_bps}).to_string())?;
        Ok(())
    }
    pub async fn stop_video_before(&self, before: u64) {
        if before <= self.generation.load(Ordering::Acquire) {
            self.stop_video().await;
        }
    }
    pub async fn stop_video(&self) {
        let _ = native::request("rtcVideoStop", &self.id);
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
