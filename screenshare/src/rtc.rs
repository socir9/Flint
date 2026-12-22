//! Native LiveKit transport. Platform capture starts only after an accepted call.
use futures_util::StreamExt;
use libwebrtc::peer_connection_factory::native::PeerConnectionFactoryExt;
#[path = "rtc_audio_metrics.rs"]
mod audio_metrics;
#[cfg(feature = "synthetic-media-tests")]
#[path = "rtc_synthetic.rs"]
mod synthetic;
use crate::diagnostics::{record, Value as Diagnostic};
#[cfg(feature = "synthetic-media-tests")]
pub use audio_metrics::Snapshot as SyntheticAudioSnapshot;
static NEXT_CONNECTION: AtomicU64 = AtomicU64::new(1);
use libwebrtc::{
    video_frame::{
        native::VideoFrameBufferExt, I420Buffer, VideoFormatType, VideoFrame, VideoRotation,
    },
    video_source::{native::NativeVideoSource, RtcVideoSource, VideoResolution},
    video_stream::native::NativeVideoStream,
};
use livekit::{
    options::TrackPublishOptions,
    publication::RemoteTrackPublication,
    track::{
        LocalAudioTrack, LocalTrack, LocalVideoTrack, RemoteAudioTrack, RemoteTrack, TrackSource,
    },
    PlatformAudio, Room, RoomEvent, RoomOptions,
};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use tokio::io::AsyncReadExt;
use tokio_util::sync::CancellationToken;

// Portrait 4K is the same allocation budget as landscape 4K.
async fn initial_capture_frame<R: tokio::io::AsyncRead + Unpin>(
    reader: &mut R, frame: &mut [u8], cancel: &tokio_util::sync::CancellationToken,
) -> Result<(), String> {
    tokio::select! {
        biased;
        _ = cancel.cancelled() => Err("Capture request was cancelled.".into()),
        result = tokio::time::timeout(Duration::from_secs(8), reader.read_exact(frame)) => match result {
            Ok(Ok(_)) => Ok(()),
            Ok(Err(_)) => Err("Screen/camera capture could not produce a frame. Check the selected monitor and capture support.".into()),
            Err(_) => Err("Screen/camera capture did not start within 8 seconds. Check the selected device and permissions.".into()),
        },
    }
}

fn supported_video_frame_size(width: u32, height: u32) -> bool {
    width > 0 && height > 0 && width <= 4096 && height <= 4096
        && u64::from(width) * u64::from(height) <= 4096 * 2160
}

#[cfg(windows)]
fn ddagrab_available() -> bool {
    if std::env::var("FLINT_CAPTURE_BACKEND").as_deref() == Ok("gdigrab") {
        return false;
    }
    crate::process::command("ffmpeg")
        .args(["-hide_banner", "-filters"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| {
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            text.lines()
                .any(|line| line.split_whitespace().any(|token| token == "ddagrab"))
        })
        .unwrap_or(false)
}

#[derive(Clone)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: slint::SharedPixelBuffer<slint::Rgba8Pixel>,
}
// libyuv ABGR is the 32-bit word order; supported little-endian targets
// expose its bytes as R,G,B,A, which Slint requires.
fn rgba_frame(buffer: &I420Buffer, width: u32, height: u32) -> Frame {
    let mut rgba = slint::SharedPixelBuffer::new(width, height);
    buffer.to_argb(VideoFormatType::ABGR, rgba.make_mut_bytes(), width * 4, width as i32, height as i32);
    Frame { width, height, rgba }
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
struct CaptureRun {
    cancel: CancellationToken,
    sid: livekit::id::TrackSid,
    id: u64,
    done: tokio::sync::oneshot::Receiver<()>,
}
/// A screen-audio publication which can be toggled without restarting the
/// screen share (and without asking for capture consent again).
struct ScreenAudio {
    capture_id: u64,
    original_sid: livekit::id::TrackSid,
    sid: livekit::id::TrackSid,
    stop: CancellationToken,
}
pub struct Rtc {
    connection: u64,
    runtime: tokio::runtime::Handle,
    #[cfg(feature = "synthetic-media-tests")]
    synthetic: bool,
    audio_metrics: Mutex<std::collections::HashMap<&'static str, audio_metrics::Snapshot>>,
    room: Arc<Room>,
    audio: Mutex<Option<PlatformAudio>>,
    raw_microphone: Mutex<Option<crate::microphone::Microphone>>,
    mic: Mutex<Option<LocalAudioTrack>>,
    audio_bitrate: tokio::sync::watch::Sender<u64>,
    remote_audio: Mutex<Vec<(RemoteAudioTrack, TrackSource, RemoteTrackPublication)>>,
    audio_playback_cancel: Mutex<std::collections::HashMap<livekit::id::TrackSid, CancellationToken>>,
    receive_gains: Mutex<(f32, f32)>,
    capture: tokio::sync::Mutex<Option<CaptureRun>>,
    capture_permit: Mutex<Option<CancellationToken>>,
    capture_generation: AtomicU64,
    screen_audio: Mutex<Option<ScreenAudio>>,
    screen_audio_pending: AtomicBool,
    screen_audio_request: AtomicBool,
    cancel: CancellationToken,
    remote_video_track: Mutex<Option<(livekit::id::TrackSid, CancellationToken)>>,
    pub remote: Mutex<Option<Frame>>,
    remote_consumer: AtomicBool,
    remote_consumed: Arc<tokio::sync::Notify>,
    pub local: Mutex<Option<Frame>>,
    pub remote_sharing: AtomicBool,
    pub connected: AtomicBool,
    pub frames_sent: AtomicU64,
    pub frames_captured: AtomicU64,
    pub frames_dropped: AtomicU64,
    pub frames_received: AtomicU64,
    pub error: Mutex<String>,
    muted: AtomicBool,
    input_device: Mutex<String>,
    pub audio_status: Mutex<String>,
    pub stats: Mutex<crate::media_stats::MediaStats>,
    pub receive_stats: Mutex<crate::media_stats::MediaStats>,
}
fn receive_enabled(source: TrackSource, gains: (f32, f32)) -> bool {
    let gain = if source == TrackSource::ScreenshareAudio {
        gains.0
    } else {
        gains.1
    };
    gain.is_finite() && gain > 0.0
}
fn dimensions(value: &str) -> (u32, u32) {
    value
        .split_once('x')
        .and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?)))
        .filter(|(w, h)| {
            *w >= 160 && *h >= 90 && *w <= 3840 && *h <= 2160 && w % 2 == 0 && h % 2 == 0
        })
        .unwrap_or((1280, 720))
}
async fn next_room_event(
    stop: &CancellationToken,
    receive: impl std::future::Future<Output = Option<RoomEvent>>,
) -> Option<RoomEvent> {
    tokio::select! {
        _ = stop.cancelled() => None,
        event = receive => event,
    }
}

async fn publication_while_consented<T>(
    cancel: &CancellationToken,
    publication: impl std::future::Future<Output = T>,
) -> Result<T, String> {
    tokio::select! {biased;_=cancel.cancelled()=>Err("Capture request was cancelled.".into()),result=publication=>Ok(result)}
}
async fn capture_publication<T>(
    cancel: &CancellationToken,
    child: &mut tokio::process::Child,
    publication: impl std::future::Future<Output = T>,
) -> Result<T, String> {
    match publication_while_consented(cancel, publication).await {
        Ok(result) => Ok(result),
        Err(error) => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            Err(error)
        }
    }
}
fn preferred_media_error(current:&str,microphone:Option<&str>)->String{
    if !current.is_empty(){current.to_owned()}else{microphone.unwrap_or_default().to_owned()}
}
fn microphone_selection_pending(wanted:&str,selected:&str,capture_failed:bool)->bool{
    capture_failed||(!wanted.is_empty()&&wanted!=selected)
}
fn paused_microphone_track(source: libwebrtc::audio_source::RtcAudioSource) -> LocalAudioTrack {
    let track = LocalAudioTrack::create_audio_track("ScreenShare microphone", source);
    track.mute();
    track
}

impl Rtc {
    pub async fn connect(
        url: &str,
        token: &str,
        microphone: bool,
        cancel: CancellationToken,
    ) -> Result<Arc<Self>, String> {
        Self::connect_with_microphone(url, token, microphone, "", 128_000, cancel).await
    }
    pub async fn connect_with_microphone(
        url: &str,
        token: &str,
        microphone: bool,
        device: &str,
        bitrate: u64,
        cancel: CancellationToken,
    ) -> Result<Arc<Self>, String> {
        Self::connect_with_microphone_volume(url,token,microphone,device,bitrate,100.0,cancel).await
    }
    pub async fn connect_with_microphone_volume(
        url: &str,
        token: &str,
        microphone: bool,
        device: &str,
        bitrate: u64,
        input_volume: f32,
        cancel: CancellationToken,
    ) -> Result<Arc<Self>, String> {
        Self::connect_internal(
            url,
            token,
            microphone,
            device,
            bitrate,
            input_volume,
            cancel,
            false,
            false,
        )
        .await
    }
    /// UI calls publish a muted track and keep capture paused until the first
    /// current mute intent is applied to the installed RTC handle. This differs
    /// from a receive-only connection: a later unmute has a real publication.
    pub async fn connect_with_muted_microphone(
        url: &str,
        token: &str,
        device: &str,
        bitrate: u64,
        input_volume: f32,
        cancel: CancellationToken,
    ) -> Result<Arc<Self>, String> {
        Self::connect_internal(
            url,
            token,
            true,
            device,
            bitrate,
            input_volume,
            cancel,
            false,
            true,
        )
        .await
    }
    async fn connect_internal(
        url: &str,
        token: &str,
        microphone: bool,
        device: &str,
        bitrate: u64,
        input_volume:f32,
        cancel: CancellationToken,
        _synthetic: bool,
        start_muted: bool,
    ) -> Result<Arc<Self>, String> {
        let connection = NEXT_CONNECTION.fetch_add(1, Ordering::Relaxed);
        record(
            "media_connect_started",
            &[
                ("connection", Diagnostic::Count(connection)),
                ("microphone", Diagnostic::Bool(microphone)),
                ("synthetic", Diagnostic::Bool(_synthetic)),
            ],
        );
        let audio = if microphone || !_synthetic {
            Some(
                PlatformAudio::new()
                    .map_err(|_| "Could not initialize audio devices. Check system permissions.")?,
            )
        } else {
            None
        };
        if let Some(audio) = audio.as_ref() {
            crate::playout_route::select(audio)?;
            if !_synthetic {
                #[cfg(target_os = "linux")]
                let available = crate::process::command("pacat").arg("--version").output()
                    .is_ok_and(|output| output.status.success());
                #[cfg(not(target_os = "linux"))]
                let available = crate::process::command("ffplay").arg("-version").output()
                    .is_ok_and(|output| output.status.success());
                if !available { return Err("Call playback utility is unavailable. Repair the media tools installation.".into()); }
                // ADM mixes remote tracks before playback, which makes the
                // two call sliders binary gates. Play decoded tracks ourselves.
                livekit::rtc_engine::lk_runtime::LkRuntime::instance()
                    .pc_factory().set_adm_playout_enabled(false);
            }
            record("media_playout_selected", &[("connection",Diagnostic::Count(connection)),("route",Diagnostic::Code("system_output"))]);
        }
        let started = std::time::Instant::now();
        let connected = tokio::select! {
            _=cancel.cancelled()=>Err(("cancelled", "Call was cancelled.")),
            result=tokio::time::timeout(Duration::from_secs(20),Room::connect(url,token,RoomOptions::default()))=>match result {
                Err(_)=>Err(("timeout", "Media connection timed out.")),
                Ok(Err(_))=>Err(("transport", "Media transport could not connect.")),
                Ok(Ok(value))=>Ok(value),
            },
        };
        let (room, mut events) = connected.map_err(|(stage, message)| {
            record(
                "media_connect_failed",
                &[
                    ("connection", Diagnostic::Count(connection)),
                    ("stage", Diagnostic::Code(stage)),
                    (
                        "elapsed_ms",
                        Diagnostic::Count(started.elapsed().as_millis() as u64),
                    ),
                ],
            );
            message.to_owned()
        })?;
        record(
            "media_connected",
            &[("connection", Diagnostic::Count(connection))],
        );
        let rtc = Arc::new(Self {
            connection,
            runtime: tokio::runtime::Handle::current(),
            #[cfg(feature = "synthetic-media-tests")]
            synthetic: _synthetic,
            audio_metrics: Mutex::new(std::collections::HashMap::new()),
            room: Arc::new(room),
            audio: Mutex::new(None),
            raw_microphone: Mutex::new(None),
            mic: Mutex::new(None),
            audio_bitrate: tokio::sync::watch::channel(bitrate.clamp(64_000, 320_000)).0,
            remote_audio: Mutex::new(Vec::new()),
            audio_playback_cancel: Mutex::new(std::collections::HashMap::new()),
            receive_gains: Mutex::new((1.0, 1.0)),
            capture: tokio::sync::Mutex::new(None),
            capture_permit: Mutex::new(None),
            capture_generation: AtomicU64::new(0),
            screen_audio: Mutex::new(None),
            screen_audio_pending: AtomicBool::new(false),
            screen_audio_request: AtomicBool::new(false),
            cancel,
            remote_video_track: Mutex::new(None),
            remote: Mutex::new(None),
            remote_consumer: AtomicBool::new(false),
            remote_consumed: Arc::new(tokio::sync::Notify::new()),
            local: Mutex::new(None),
            remote_sharing: AtomicBool::new(false),
            connected: AtomicBool::new(true),
            frames_sent: AtomicU64::new(0),
            frames_captured: AtomicU64::new(0),
            frames_dropped: AtomicU64::new(0),
            frames_received: AtomicU64::new(0),
            error: Mutex::new(String::new()),
            muted: AtomicBool::new(true),
            input_device: Mutex::new(String::new()),
            audio_status: Mutex::new(String::new()),
            stats: Mutex::new(Default::default()),
            receive_stats: Mutex::new(Default::default()),
        });
        if let Some(audio) = audio {
            if !microphone {
                // Enable the physical output before the subscriber starts; a late
                // null-to-platform ADM switch can leave Windows playout silent.
                *rtc.audio.lock().unwrap() = Some(audio);
            } else {
            if _synthetic && !device.is_empty() {
                let selected = audio.recording_devices().find(|d| d.id.as_str() == device)
                    .or_else(|| audio.recording_devices().next()).ok_or("No microphone available.")?;
                *rtc.input_device.lock().unwrap() = selected.id.as_str().into();
            }
            let microphone_source=if !_synthetic {
                // Device tracks hard-code AGC and NS in this SDK. Capture PCM
                // separately to retain microphone detail and honor input gain.
                livekit::rtc_engine::lk_runtime::LkRuntime::instance().pc_factory().set_adm_recording_enabled(false);
                #[cfg(target_os = "linux")]
                let selected = {
                    let (selected, fallback) =
                        crate::audio_devices::pulse_input_or_default(device)?;
                    if fallback {
                        *rtc.audio_status.lock().unwrap() =
                            "Selected microphone unavailable; using the system default.".into();
                    }
                    selected
                };
                #[cfg(windows)]
                let selected = {
                    let devices: Vec<_> = audio.recording_devices()
                        .map(|d| crate::audio_devices::InputDevice { id: d.id.as_str().into(), name: d.name }).collect();
                    let requested = crate::audio_devices::requested_input(device, &devices)?;
                    let (selected, fallback) = crate::audio_devices::selection(&requested, &devices)
                        .ok_or("No microphone available.")?;
                    if devices.iter().filter(|d| d.name == selected.name).count() > 1 {
                        return Err("Multiple microphones have the same name. Rename the desired input in system sound settings.".into());
                    }
                    if fallback {
                        *rtc.audio_status.lock().unwrap() = "Selected microphone unavailable; using the first SDK input.".into();
                    }
                    selected.clone()
                };
                *rtc.input_device.lock().unwrap() = selected.id.clone();
                let source=crate::microphone::source();
                let capture=crate::microphone::Microphone::start(selected.id.as_str(),&selected.name,source.clone(),input_volume,rtc.cancel.child_token()).await?;
                *rtc.raw_microphone.lock().unwrap()=Some(capture);
                libwebrtc::audio_source::RtcAudioSource::Native(source)
            }else{audio.rtc_source()};
            let track = paused_microphone_track(microphone_source);
            let publication = match publication_while_consented(
                &rtc.cancel,
                rtc.room.local_participant().publish_track(
                    LocalTrack::Audio(track.clone()),
                    TrackPublishOptions {
                        source: TrackSource::Microphone,
                        // Keep packet flow continuous so a speech onset does not
                        // resume after a discontinuous-transmission interval.
                        dtx: false,
                        audio_encoding: Some(livekit::options::AudioEncoding {
                            max_bitrate: bitrate.clamp(64_000, 320_000),
                        }),
                        ..Default::default()
                    },
                ),
            )
            .await
            {
                Err(_) => {
                    let _ = audio.stop_recording();
                    drop(audio);
                    let _ = tokio::time::timeout(Duration::from_secs(5), rtc.room.close()).await;
                    return Err("Call was cancelled.".into());
                }
                Ok(result) => result,
            };
            if publication.is_err() || rtc.cancel.is_cancelled() {
                let _ = audio.stop_recording();
                drop(audio);
                let _ = rtc.room.close().await;
                return Err("The call server rejected microphone publication.".into());
            }
            *rtc.audio.lock().unwrap() = Some(audio);
            *rtc.mic.lock().unwrap() = Some(track);
            rtc.watch_audio_bitrate();
            if !start_muted {
                rtc.set_muted(false)?;
            }
            }
        }
        let weak = Arc::downgrade(&rtc);
        let stop = rtc.cancel.clone();
        tokio::spawn(async move {
            loop {
                let Some(event) = next_room_event(&stop, events.recv()).await else { break };
                let Some(rtc) = weak.upgrade() else { break };
                if rtc.cancel.is_cancelled() {
                    break;
                }
                match event {
                    RoomEvent::TrackSubscribed {
                        track: RemoteTrack::Audio(track),
                        publication,
                        ..
                    } => {
                        // Native WebRTC sinks play all subscribed audio, including
                        // ScreenShareAudio, independently of microphone state.
                        let mut audio = rtc.audio.lock().unwrap();
                        if audio.is_none() && !rtc.synthetic_mode() {
                            match PlatformAudio::new() {
                                Ok(playout) => {
                                    if let Err(error) = crate::playout_route::select(&playout) { *rtc.error.lock().unwrap()=error; }
                                    *audio = Some(playout);
                                },
                                Err(_) => {
                                    record(
                                        "media_audio_device_failed",
                                        &[
                                            ("connection", Diagnostic::Count(rtc.connection)),
                                            ("stage", Diagnostic::Code("playout")),
                                        ],
                                    );
                                    *rtc.error.lock().unwrap() =
                                        "Could not initialize call audio output.".into()
                                }
                            }
                        }
                        if let Some(playout)=audio.as_ref() {
                            if let Err(error)=crate::playout_route::refresh(playout) { *rtc.error.lock().unwrap()=error; }
                            else { record("media_playout_selected", &[("connection",Diagnostic::Count(rtc.connection)),("route",Diagnostic::Code("system_output_active"))]); }
                        }
                        drop(audio);
                        let source = publication.source();
                        record(
                            "media_audio_subscribed",
                            &[
                                ("connection", Diagnostic::Count(rtc.connection)),
                                (
                                    "source",
                                    Diagnostic::Code(audio_metrics::source_name(source)),
                                ),
                            ],
                        );
                        rtc.monitor_audio(track.clone(), source, publication.clone());
                        let gains = rtc.receive_gains.lock().unwrap();
                        if receive_enabled(source, *gains) {
                            track.enable();
                        } else {
                            track.disable();
                        }
                        rtc.remote_audio
                            .lock()
                            .unwrap()
                            .push((track, source, publication));
                    }
                    RoomEvent::TrackUnsubscribed {
                        track: RemoteTrack::Audio(track),
                        ..
                    } => {
                        if let Some(stop) = rtc.audio_playback_cancel.lock().unwrap().remove(&track.sid()) { stop.cancel(); }
                        rtc.remote_audio
                            .lock()
                            .unwrap()
                            .retain(|(other, _, _)| other.sid() != track.sid());
                    }
                    RoomEvent::TrackSubscribed {
                        track: RemoteTrack::Video(track),
                        publication,
                        ..
                    } => {
                        let _ = publication;
                        record("media_video_subscribed", &[("connection", Diagnostic::Count(rtc.connection))]);
                        let weak = Arc::downgrade(&rtc);
                        let stop = stop.child_token();
                        if !rtc.replace_remote_video(track.sid(), &stop) {
                            continue;
                        }
                        let stats_stop = stop.clone();
                        let stats_weak = weak.clone();
                        let stats_track = track.clone();
                        tokio::spawn(async move {
                            let mut sampler = crate::media_stats::Sampler::default();
                            let mut interval = tokio::time::interval(Duration::from_secs(1));
                            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                            loop {
                                tokio::select! { biased; _=stats_stop.cancelled()=>break, _=interval.tick()=>{} }
                                #[cfg(feature = "synthetic-media-tests")]
                                if stats_weak.upgrade().is_some_and(|r| r.synthetic) && std::env::var("SCREENSHARE_TEST_SLOW_VIDEO_STATS").as_deref() == Ok("1") {
                                    tokio::select! { _=stats_stop.cancelled()=>break, _=tokio::time::sleep(Duration::from_millis(1500))=>{} }
                                }
                                let reports = tokio::select! { biased; _=stats_stop.cancelled()=>break, r=tokio::time::timeout(Duration::from_secs(2),stats_track.get_stats())=>r };
                                let Some(rtc) = stats_weak.upgrade() else { break };
                                if let Ok(Ok(reports)) = reports {
                                    let mut stats = rtc.receive_stats.lock().unwrap();
                                    if stats_stop.is_cancelled() {
                                        break;
                                    }
                                    *stats = sampler.received(&reports);
                                }
                            }
                        });
                        tokio::spawn(async move {
                            // One queued frame: keep the freshest decoded screen, never build latency.
                            let mut stream = NativeVideoStream::with_options(track.rtc_track(),
                                libwebrtc::video_stream::native::NativeVideoStreamOptions { queue_size_frames: Some(1) });
                            let mut reported_frame = false;
                            let mut reported_rejection = false;
                            loop {
                                // The native queue holds the newest decoded frame. While the UI
                                // still owns a pending image, don't expand another frame to RGBA.
                                let Some(rtc) = weak.upgrade() else { break };
                                if rtc.remote_consumer.load(Ordering::Acquire) && rtc.remote.lock().unwrap().is_some() {
                                    let consumed = rtc.remote_consumed.clone();
                                    drop(rtc);
                                    tokio::select! { biased; _ = stop.cancelled() => break, _ = consumed.notified() => continue }
                                }
                                drop(rtc);
                                let frame = tokio::select! { _=stop.cancelled()=>break,frame=stream.next()=>match frame {Some(frame)=>frame,None=>break} };
                                let Some(rtc) = weak.upgrade() else { break };
                                let w = frame.buffer.width();
                                let h = frame.buffer.height();
                                if !supported_video_frame_size(w, h) {
                                    if !reported_rejection {
                                        record("media_video_frame_rejected", &[("connection", Diagnostic::Count(rtc.connection)), ("width", Diagnostic::Count(w.into())), ("height", Diagnostic::Count(h.into()))]);
                                        reported_rejection = true;
                                    }
                                    continue;
                                }
                                if !reported_frame {
                                    record("media_video_first_frame", &[("connection", Diagnostic::Count(rtc.connection)), ("width", Diagnostic::Count(w.into())), ("height", Diagnostic::Count(h.into()))]);
                                    reported_frame = true;
                                }
                                let frame = match frame.buffer.as_i420() {
                                    Some(buffer) => rgba_frame(buffer, w, h),
                                    None => rgba_frame(&frame.buffer.to_i420(), w, h),
                                };
                                let mut remote = rtc.remote.lock().unwrap();
                                if stop.is_cancelled() {
                                    break;
                                }
                                *remote = Some(frame);
                                rtc.frames_received.fetch_add(1, Ordering::Relaxed);
                            }
                            stop.cancel();
                            stream.close();
                        });
                    }
                    RoomEvent::TrackUnsubscribed {
                        track: RemoteTrack::Video(track),
                        ..
                    } => {
                        rtc.clear_remote_video(Some(&track.sid()));
                    }
                    RoomEvent::TrackSubscriptionFailed { .. } => {
                        record(
                            "media_subscription_failed",
                            &[("connection", Diagnostic::Count(rtc.connection))],
                        );
                        *rtc.error.lock().unwrap()="Video subscription failed. The receiver may not support the published codec. Ask the sender to select H.264.".into();
                    }
                    RoomEvent::Reconnecting => {
                        record(
                            "media_reconnecting",
                            &[("connection", Diagnostic::Count(rtc.connection))],
                        );
                        rtc.connected.store(false, Ordering::Release);
                        *rtc.error.lock().unwrap() = "Reconnecting the media connection.".into();
                    }
                    RoomEvent::Reconnected => {
                        record(
                            "media_reconnected",
                            &[("connection", Diagnostic::Count(rtc.connection))],
                        );
                        rtc.connected.store(true, Ordering::Release);
                        rtc.error.lock().unwrap().clear();
                    }
                    RoomEvent::Disconnected { .. } => {
                        record(
                            "media_disconnected",
                            &[("connection", Diagnostic::Count(rtc.connection))],
                        );
                        rtc.connected.store(false, Ordering::Release);
                        *rtc.error.lock().unwrap() = "The media connection closed.".into();
                        break;
                    }
                    _ => {}
                }
            }
            if let Some(rtc) = weak.upgrade() {
                rtc.cancel();
                let _ = rtc.room.close().await;
            }
        });
        Ok(rtc)
    }
    /// Only the desktop timer opts in. Headless consumers also read the slot directly.
    pub fn take_remote_frame(&self) -> Option<Frame> {
        self.remote_consumer.store(true, Ordering::Release);
        let frame = self.remote.lock().unwrap().take();
        if frame.is_some() {
            self.remote_consumed.notify_one();
        }
        frame
    }

    fn replace_remote_video(&self, sid: livekit::id::TrackSid, stop: &CancellationToken) -> bool {
        let mut active = self.remote_video_track.lock().unwrap();
        if stop.is_cancelled() {
            return false;
        }
        if let Some((_, previous)) = active.replace((sid, stop.clone())) {
            previous.cancel();
        }
        *self.remote.lock().unwrap() = None;
        *self.receive_stats.lock().unwrap() = Default::default();
        self.remote_sharing.store(true, Ordering::Release);
        true
    }

    fn clear_remote_video(&self, expected: Option<&livekit::id::TrackSid>) {
        let mut active = self.remote_video_track.lock().unwrap();
        if expected.is_some_and(|sid| active.as_ref().is_none_or(|(current, _)| sid != current)) {
            return;
        }
        if let Some((_, stop)) = active.take() {
            stop.cancel();
        }
        *self.remote.lock().unwrap() = None;
        *self.receive_stats.lock().unwrap() = Default::default();
        self.remote_sharing.store(false, Ordering::Release);
    }

    pub fn set_receive_volumes(&self, screen: f32, voice: f32) {
        let _entered = self.runtime.enter();
        record(
            "media_receive_gates",
            &[
                ("connection", Diagnostic::Count(self.connection)),
                (
                    "screen_muted",
                    Diagnostic::Bool(!screen.is_finite() || screen <= 0.0),
                ),
                (
                    "voice_muted",
                    Diagnostic::Bool(!voice.is_finite() || voice <= 0.0),
                ),
            ],
        );
        let gains = (screen.clamp(0.0, 1.0), voice.clamp(0.0, 1.0));
        *self.receive_gains.lock().unwrap() = gains;
        for (track, source, _) in self.remote_audio.lock().unwrap().iter() {
            if receive_enabled(*source, gains) {
                track.enable();
            } else {
                track.disable();
            }
        }
    }
    pub fn set_input_volume(&self,volume:f32){
        if let Some(input)=self.raw_microphone.lock().unwrap().as_ref(){input.volume(volume);}
    }
    pub fn set_audio_processing(&self, settings: crate::audio_processing::Settings) -> Result<(), String> {
        if let Some(input) = self.raw_microphone.lock().unwrap().as_ref() { input.processing(settings); }
        Ok(())
    }
    pub fn media_error(&self)->String{
        preferred_media_error(&self.error.lock().unwrap(),self.raw_microphone.lock().unwrap().as_ref().map(|input|input.status()).as_deref())
    }
    pub fn set_audio_bitrate(&self, bitrate: u64) {
        let bitrate = bitrate.clamp(64_000, 320_000);
        self.audio_bitrate.send_if_modified(|current| {
            let changed = *current != bitrate;
            *current = bitrate;
            changed
        });
    }

    fn watch_audio_bitrate(self: &Arc<Self>) {
        let weak = Arc::downgrade(self);
        let mut requests = self.audio_bitrate.subscribe();
        let stop = self.cancel.clone();
        self.runtime.spawn(async move {
            loop {
                tokio::select! {
                    biased;
                    _ = stop.cancelled() => break,
                    result = requests.changed() => if result.is_err() { break },
                }
                let Some(rtc) = weak.upgrade() else { break };
                let bitrate = *requests.borrow_and_update();
                for source in [TrackSource::Microphone, TrackSource::ScreenshareAudio] {
                    if let Err(error) = rtc.replace_audio_encoding(source, bitrate).await {
                        if !stop.is_cancelled() {
                            *rtc.audio_status.lock().unwrap() = error;
                        }
                    }
                }
            }
        });
    }

    // The SDK exposes encoding options at publish time. Keep the old track
    // live until a muted replacement using the very same PCM source is ready.
    async fn replace_audio_encoding(&self, source: TrackSource, bitrate: u64) -> Result<(), String> {
        let participant = self.room.local_participant();
        let sid = if source == TrackSource::Microphone {
            self.mic.lock().unwrap().as_ref().map(|track| track.sid())
        } else {
            self.screen_audio.lock().unwrap().as_ref().map(|audio| audio.sid.clone())
        };
        let Some(publication) = sid.as_ref().and_then(|id| participant.get_track_publication(id)) else {
            return Ok(());
        };
        let mut options = publication.publish_options();
        if options.audio_encoding.as_ref().is_some_and(|e| e.max_bitrate == bitrate) {
            return Ok(());
        }
        let Some(LocalTrack::Audio(old)) = publication.track() else { return Ok(()) };
        let replacement = LocalAudioTrack::create_audio_track(&old.name(), old.rtc_source());
        replacement.mute();
        options.audio_encoding = Some(livekit::options::AudioEncoding { max_bitrate: bitrate });
        let new = publication_while_consented(&self.cancel, participant.publish_track(
            LocalTrack::Audio(replacement.clone()), options,
        )).await?.map_err(|_| "Audio quality change failed. The previous track is still active.")?;

        let switched = if source == TrackSource::Microphone {
            let mut slot = self.mic.lock().unwrap();
            if slot.as_ref().is_some_and(|track| track.sid() == old.sid())
                && !self.cancel.is_cancelled() && *self.audio_bitrate.borrow() == bitrate {
                old.mute();
                if !self.is_muted() { replacement.unmute(); }
                *slot = Some(replacement);
                true
            } else { false }
        } else {
            let mut slot = self.screen_audio.lock().unwrap();
            if let Some(audio) = slot.as_mut().filter(|a| a.sid == old.sid() && !a.stop.is_cancelled()
                && !self.cancel.is_cancelled() && *self.audio_bitrate.borrow() == bitrate) {
                old.mute();
                replacement.unmute();
                audio.sid = new.sid();
                true
            } else { false }
        };
        let retired = if switched { old.sid() } else { new.sid() };
        participant.unpublish_track(&retired).await.map_err(|_| "Could not retire the previous muted audio track.")?;
        Ok(())
    }

    pub fn microphone_monitor(&self) -> Option<crate::microphone::Monitor> {
        self.raw_microphone.lock().unwrap().as_ref()?.monitor()
    }
    pub fn microphone_needs_selection(&self,wanted:&str)->bool{
        let failed=self.raw_microphone.lock().unwrap().as_ref().is_some_and(|input|!input.status().is_empty());
        microphone_selection_pending(wanted,&self.input_device.lock().unwrap(),failed)
    }
    fn synthetic_mode(&self) -> bool {
        #[cfg(feature = "synthetic-media-tests")]
        {
            return self.synthetic;
        }
        #[cfg(not(feature = "synthetic-media-tests"))]
        {
            false
        }
    }
    pub fn is_muted(&self) -> bool {
        self.muted.load(Ordering::Acquire)
    }
    pub fn set_muted(&self, muted: bool) -> Result<(), String> {
        if self.cancel.is_cancelled() {
            return Err("Call was cancelled.".into());
        }
        if self.is_muted() == muted {
            return Ok(());
        }
        record(
            "media_mute_requested",
            &[
                ("connection", Diagnostic::Count(self.connection)),
                ("muted", Diagnostic::Bool(muted)),
                (
                    "caller_tokio",
                    Diagnostic::Bool(tokio::runtime::Handle::try_current().is_ok()),
                ),
            ],
        );
        // Slint callbacks run outside Tokio; LiveKit mute callbacks spawn
        // signaling work and must enter the runtime that owns this connection.
        let _entered = self.runtime.enter();
        if let Some(input) = self.raw_microphone.lock().unwrap().as_ref() {
            let publication = self.mic.lock().unwrap();
            if self.cancel.is_cancelled() {
                return Err("Call was cancelled.".into());
            }
            if let Some(track) = publication.as_ref() {
                if muted {
                    track.mute();
                } else {
                    track.unmute();
                }
            }
            input.muted(muted);
            self.muted.store(muted, Ordering::Release);
            return Ok(());
        }
        if self.mic.lock().unwrap().is_none() {
            return Err("This call has no microphone publication.".into());
        }
        let audio = self.audio.lock().unwrap();
        let audio = audio.as_ref();
        if audio.is_none() && !self.synthetic_mode() {
            return Ok(());
        }
        if muted {
            // Cut the published track even if the device refuses to stop.
            if let Some(track) = self.mic.lock().unwrap().as_ref() {
                track.mute();
            }
            self.muted.store(true, Ordering::Release);
            if audio.is_some_and(|audio| audio.stop_recording().is_err()) {
                let error =
                    "Published microphone is muted, but the recording device could not stop."
                        .to_string();
                *self.audio_status.lock().unwrap() = error.clone();
                return Err(error);
            }
        } else {
            if let Some(audio) = audio {
                audio.start_recording().map_err(|_| {
                    let error =
                        "Could not start microphone; published track remains muted.".to_string();
                    *self.audio_status.lock().unwrap() = error.clone();
                    error
                })?;
            }
            if let Some(track) = self.mic.lock().unwrap().as_ref() {
                track.unmute();
            }
            self.muted.store(false, Ordering::Release);
        }
        record(
            "media_mute_applied",
            &[
                ("connection", Diagnostic::Count(self.connection)),
                ("muted", Diagnostic::Bool(muted)),
            ],
        );
        Ok(())
    }
    pub fn select_microphone(&self, wanted: &str) -> Result<(), String> {
        let _entered = self.runtime.enter();
        if self.mic.lock().unwrap().is_none() {
            return Err("This call has no microphone publication.".into());
        }
        #[cfg(target_os = "linux")]
        if let Some(input) = self.raw_microphone.lock().unwrap().as_ref() {
            let (selected, fallback) = crate::audio_devices::pulse_input_or_default(wanted)?;
            let mut current = self.input_device.lock().unwrap();
            if *current != selected.id || !input.status().is_empty() {
                input.select(&selected.id, &selected.name);
                *current = selected.id;
            }
            *self.audio_status.lock().unwrap() = if fallback {
                "Selected microphone unavailable; using the system default.".into()
            } else {
                String::new()
            };
            return Ok(());
        }
        let audio = self.audio.lock().unwrap();
        let Some(audio) = audio.as_ref() else {
            return Ok(());
        };
        let devices: Vec<_> = audio
            .recording_devices()
            .map(|d| crate::audio_devices::InputDevice {
                id: d.id.as_str().into(),
                name: d.name,
            })
            .collect();
        let requested=crate::audio_devices::requested_input(wanted,&devices)?;
        let Some((selected, fallback)) = crate::audio_devices::selection(&requested, &devices) else {
            return Err("No microphone available. Reconnect a device.".into());
        };
        let mut current = self.input_device.lock().unwrap();
        if *current == selected.id {
            if let Some(input)=self.raw_microphone.lock().unwrap().as_ref(){if !input.status().is_empty(){input.select(&selected.id,&selected.name);}}
            return Ok(());
        }
        if let Some(input)=self.raw_microphone.lock().unwrap().as_ref(){
            if devices.iter().filter(|d|d.name==selected.name).count()>1{return Err("Multiple microphones have the same name. Rename the desired input in system sound settings.".into());}
            input.select(&selected.id,&selected.name);*current=selected.id.clone();return Ok(());
        }
        let id = livekit::RecordingDeviceId::from_unchecked_guid(&selected.id);
        let result = audio.switch_recording_device(&id);
        // SDK hot-swap may restart recording even when the track was muted.
        if self.muted.load(Ordering::Acquire) {
            let _ = audio.stop_recording();
        }
        result.map_err(|_| {
            "Could not switch microphone. Check permissions and reconnect the device."
        })?;
        *current = selected.id.clone();
        *self.audio_status.lock().unwrap()=if fallback {"Selected microphone disconnected; using the first available SDK input. It will be restored after reconnect."}else{"Microphone selected by SDK device ID."}.into();
        Ok(())
    }
    pub fn capture_request(&self) -> (CancellationToken, u64) {
        let mut permit = self.capture_permit.lock().unwrap();
        if let Some(old) = permit.take() {
            old.cancel();
        }
        let id = self.capture_generation.fetch_add(1, Ordering::AcqRel) + 1;
        let token = self.cancel.child_token();
        *permit = Some(token.clone());
        (token, id)
    }
    pub fn cancel_capture(&self) -> u64 {
        let mut permit = self.capture_permit.lock().unwrap();
        let old = self.capture_generation.fetch_add(1, Ordering::AcqRel);
        if let Some(token) = permit.take() {
            token.cancel();
        }
        *self.local.lock().unwrap() = None;
        old
    }
    pub fn capture_requested(&self) -> bool {
        self.capture_permit
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|token| !token.is_cancelled())
    }
    pub async fn start_video(self: &Arc<Self>, settings: VideoSettings) -> Result<(), String> {
        if settings.request_cancel.is_cancelled()
            || settings.request_id != self.capture_generation.load(Ordering::Acquire)
        {
            return Err("Capture request was cancelled.".into());
        }
        self.stop_video_before(settings.request_id.saturating_sub(1))
            .await;
        if settings.request_cancel.is_cancelled()
            || settings.request_id != self.capture_generation.load(Ordering::Acquire)
        {
            return Err("Capture request was cancelled.".into());
        }
        let factory = livekit::rtc_engine::lk_runtime::LkRuntime::instance();
        let capabilities = factory
            .pc_factory()
            .get_rtp_sender_capabilities(libwebrtc::MediaType::Video);
        let send: Vec<_> = crate::video_policy::Codec::ALL
            .into_iter()
            .filter(|codec| {
                capabilities
                    .codecs
                    .iter()
                    .any(|c| c.mime_type.eq_ignore_ascii_case(codec.mime()))
            })
            .collect();
        drop(factory);
        let peers = self.room.remote_participants();
        let mut receivers = Vec::new();
        for peer in peers.values() {
            let attributes = peer.attributes();
            if let Some(value) = attributes.get("orbitchat_video_receive_codecs") {
                receivers.push(
                    value
                        .split(',')
                        .filter_map(|c| match c {
                            "h264" => Some(crate::video_policy::Codec::H264),
                            "h265" => Some(crate::video_policy::Codec::Hevc),
                            "av1" => Some(crate::video_policy::Codec::Av1),
                            _ => None,
                        })
                        .collect(),
                );
            } else if settings.codec == crate::video_policy::Codec::H264
                && send.contains(&settings.codec)
            {
                // Legacy peer: ordinary H.264 SDP negotiation is retained. This
                // is not used as proof for an advanced-codec fallback.
                receivers.push(vec![crate::video_policy::Codec::H264]);
            } else {
                return Err("Receiver has not advertised codec capabilities. Update the receiver/server, or select H.264 explicitly.".into());
            }
        }
        let (codec, fallback) = crate::video_policy::choose(settings.codec, &send, &receivers)?;
        #[cfg(feature = "synthetic-media-tests")]
        let synthetic = settings.synthetic;
        #[cfg(not(feature = "synthetic-media-tests"))]
        let synthetic = false;
        #[cfg(target_os = "linux")]
        let wayland = !synthetic && !settings.camera && std::env::var_os("WAYLAND_DISPLAY").is_some();
        #[cfg(not(target_os = "linux"))]
        let wayland = false;
        let geometry = if !synthetic && !settings.camera && !wayland && !settings.device.starts_with("window:")
        {
            let monitors = crate::capture_sources::monitors();
            Some(crate::capture_sources::monitor_rect(&monitors, &settings.device)
                .ok_or("Selected monitor unavailable. Check permissions and refresh sources.")?)
        } else {
            None
        };
        #[cfg(target_os = "linux")]
        let wayland_sources = if wayland { crate::capture_sources::monitors() } else { vec![] };
        #[cfg(target_os = "linux")]
        let wayland_selected = if wayland {
            Some(crate::wayland_direct::selected(&wayland_sources, &settings.device)?)
        } else { None };
        let (width, height) = if settings.resolution == "source" {
            geometry
                .map(|r| dimensions(&format!("{}x{}", r.width, r.height)))
                .or_else(|| {
                    #[cfg(target_os = "linux")]
                    { wayland_selected.as_ref().and_then(|sources| {
                        let width: u32 = sources.iter().map(|s| s.rect.width).sum();
                        let height = sources.iter().map(|s| s.rect.height).max()?;
                        Some(dimensions(&format!("{width}x{height}")))
                    }) }
                    #[cfg(not(target_os = "linux"))]
                    { None }
                })
                .unwrap_or((1280, 720))
        } else {
            dimensions(&settings.resolution)
        };
        let fps = settings.frame_rate.clamp(1, 120);
        #[cfg(target_os = "linux")]
        let mut recorder_guard = None;
        let command = {
        let mut command = crate::process::command("ffmpeg");
        command.args(["-nostdin", "-hide_banner", "-loglevel", "error"]);
        if synthetic {
            #[cfg(feature = "synthetic-media-tests")]
            let fps = if std::env::var("FLINT_TEST_FAST_CAPTURE").as_deref() == Ok("1") {
                300
            } else {
                fps
            };
            command
                .args(["-re", "-f", "lavfi", "-i"])
                .arg(format!("testsrc2=size={width}x{height}:rate={fps}"));
        } else if settings.camera {
            #[cfg(windows)]
            {
                if settings.device.is_empty() {
                    return Err("Choose a camera device before starting video.".into());
                }
                command
                    .args(["-f", "dshow", "-i"])
                    .arg(format!("video={}", settings.device));
            }
            #[cfg(target_os = "linux")]
            {
                let device = if settings.device.starts_with("/dev/video") {
                    settings.device.as_str()
                } else {
                    "/dev/video0"
                };
                command
                    .args(["-f", "v4l2", "-framerate"])
                    .arg(fps.to_string())
                    .arg("-i")
                    .arg(device);
            }
        } else {
            #[cfg(windows)]
            {
                if !settings.device.starts_with("window:")
                    && settings.device.starts_with("monitor:")
                    && ddagrab_available()
                {
                    let output_idx = crate::capture_sources::monitors()
                        .iter()
                        .position(|source| source.id == settings.device)
                        .unwrap_or(0);
                    let rect = geometry.unwrap();
                    command
                        .args(["-f", "lavfi", "-i"])
                        .arg(format!(
                            "ddagrab=output_idx={output_idx}:framerate={fps}:video_size={}x{}:draw_mouse=1:dup_frames=0",
                            rect.width, rect.height
                        ));
                } else {
                    command
                        .args(["-f", "gdigrab", "-framerate"])
                        .arg(fps.to_string());
                    if settings.device.starts_with("window:") {
                        crate::capture_sources::window_id(&settings.device)?;
                        let windows = crate::capture_sources::windows();
                        let (_, title) = windows
                            .iter()
                            .find(|(id, _)| id == &settings.device)
                            .ok_or("Selected window unavailable. Refresh sources.")?;
                        if windows.iter().filter(|(_, name)| name == title).count() != 1 {
                            return Err("Window title is ambiguous. Choose a monitor instead.".into());
                        }
                        command.arg("-i").arg(format!("title={title}"));
                    } else {
                        command
                            .arg("-offset_x")
                            .arg(geometry.unwrap().x.to_string())
                            .arg("-offset_y")
                            .arg(geometry.unwrap().y.to_string())
                            .arg("-video_size")
                            .arg(format!(
                                "{}x{}",
                                geometry.unwrap().width,
                                geometry.unwrap().height
                            ))
                            .args(["-i", "desktop"]);
                    }
                }
            }
            #[cfg(target_os = "linux")]
            {
                if !wayland {
                let display = std::env::var("DISPLAY")
                    .map_err(|_| "No desktop session is available for screen capture.")?;
                command
                    .args(["-f", "x11grab", "-framerate"])
                    .arg(fps.to_string());
                if settings.device.starts_with("window:") {
                    let id = crate::capture_sources::window_id(&settings.device)?;
                    if !crate::capture_sources::windows()
                        .iter()
                        .any(|(id, _)| id == &settings.device)
                    {
                        return Err("Selected window unavailable. Refresh sources.".into());
                    }
                    command.arg("-window_id").arg(id.to_string());
                    command.arg("-i").arg(display);
                } else {
                    let rect = geometry.unwrap();
                    command
                        .arg("-video_size")
                        .arg(format!("{}x{}", rect.width, rect.height))
                        .arg("-i")
                        .arg(format!("{display}+{},{}", rect.x, rect.y));
                }
                }
            }
        }
        // GDI timestamps can jump during publication or encoder startup. Do not
        // let FFmpeg synthesize a backlog of duplicate desktop frames.
        #[cfg(windows)]
        if !settings.camera {
            command.args(["-fps_mode", "passthrough"]);
        }
        command.arg("-vf").arg(format!("scale={width}:{height}:force_original_aspect_ratio=decrease:flags=lanczos,setsar=1,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2")).args(["-an","-pix_fmt","yuv420p","-f","rawvideo","pipe:1"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
        #[cfg(target_os = "linux")]
        if let Some(ref sources) = wayland_selected {
            let (direct_command, guard) = crate::wayland_direct::command(sources, width, height, fps)?;
            command = direct_command;
            recorder_guard = Some(guard);
        }
        command.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
        command
        };
        let mut command = tokio::process::Command::from(command);
        command.kill_on_drop(true);
        let mut child = command
            .spawn()
            .map_err(|_| "Could not start bundled screen/camera capture.")?;
        let mut output = child.stdout.take().ok_or("Capture output unavailable.")?;
        // Do not advertise a live share until capture has produced a complete frame.
        let mut first_frame = vec![0; width as usize * height as usize * 3 / 2];
        if let Err(error) = initial_capture_frame(&mut output, &mut first_frame, &settings.request_cancel).await {
            let _ = child.kill().await;
            let _ = child.wait().await;
            return Err(error);
        }
        let hardware = crate::gpu_encoder::Encoder::start(
            codec, width, height, fps,
            crate::video_policy::bitrate_limit(width,height,fps,settings.bitrate_bps,codec,settings.camera),
            &first_frame, &settings.request_cancel,
        ).await;
        let encoder_name = hardware.as_ref().map(|encoder|format!("FFmpeg {} (GPU)",encoder.name));
        let source = hardware.as_ref().map(|encoder|encoder.source.clone())
            .unwrap_or_else(||NativeVideoSource::new(VideoResolution { width, height }, !settings.camera));
        let track = LocalVideoTrack::create_video_track(
            if settings.camera { "camera" } else { "screen" },
            RtcVideoSource::Native(source.clone()),
        );
        let publication = match capture_publication(
            &settings.request_cancel,
            &mut child,
            self.room.local_participant().publish_track(
                LocalTrack::Video(track.clone()),
                {
                let mut options=crate::video_policy::publish_options(
                    codec,
                    width,
                    height,
                    fps,
                    settings.bitrate_bps,
                    settings.camera,
                );
                if hardware.is_some(){options.video_encoder=livekit::options::VideoEncoderBackend::PreEncoded;}
                options
                },
            ),
        )
        .await?
        {
            Ok(publication) => publication,
            Err(_) => {
                let _ = child.kill().await;
                let _ = child.wait().await;
                return Err("The call server rejected video publication.".into());
            }
        };
        let stop = settings.request_cancel.clone();
        if let Some(encoder)=hardware.as_ref(){encoder.activate();}
        let audio = if settings.capture_audio && !settings.camera {
            let audio_stop = stop.child_token();
            match self.start_screen_audio(audio_stop.clone(), settings.audio_bitrate_bps).await {
                Ok(sid) => Some(ScreenAudio { capture_id: settings.request_id, original_sid: sid.clone(), sid, stop: audio_stop }),
                Err(error) => {
                    stop.cancel();
                    let _ = child.kill().await; let _ = child.wait().await;
                    let _ = self.room.local_participant().unpublish_track(&publication.sid()).await;
                    return Err(error);
                }
            }
        } else { None };
        let request_id = settings.request_id;
        let mut capture = self.capture.lock().await;
        if stop.is_cancelled() || self.capture_generation.load(Ordering::Acquire) != request_id {
            drop(capture);
            stop.cancel();
            if let Some(audio) = &audio { audio.stop.cancel(); let _ = self.room.local_participant().unpublish_track(&audio.sid).await; }
            let _ = child.kill().await;
            let _ = child.wait().await;
            let _ = self
                .room
                .local_participant()
                .unpublish_track(&publication.sid())
                .await;
            return Err("Capture request was cancelled.".into());
        }
        let (done, finished) = tokio::sync::oneshot::channel();
        *capture = Some(CaptureRun {
            cancel: stop.clone(),
            sid: publication.sid(),
            id: request_id,
            done: finished,
        });
        drop(capture);
        self.screen_audio_request.store(settings.capture_audio, Ordering::Release);
        *self.screen_audio.lock().unwrap() = audio;
        *self.stats.lock().unwrap() = crate::media_stats::MediaStats {
            status: "Waiting for encoded RTP frames".into(),
            fallback: fallback.map(str::to_owned),
            ..Default::default()
        };
        self.error.lock().unwrap().clear();
        if !synthetic && !settings.camera {
            if let Some(original) = geometry {
                let monitor_stop = stop.clone();
                let weak = Arc::downgrade(self);
                let selector = settings.device.clone();
                tokio::spawn(async move {
                    let mut interval = tokio::time::interval(Duration::from_secs(2));
                    loop {
                        tokio::select! { _=monitor_stop.cancelled()=>break, _=interval.tick()=>{} }
                        let selected = selector.clone();
                        let current = tokio::select! {
                            _=monitor_stop.cancelled()=>break,
                            r=tokio::task::spawn_blocking(move || {
                                let monitors = crate::capture_sources::monitors();
                                crate::capture_sources::monitor_rect(&monitors, &selected)
                            })=>r.ok().flatten()
                        };
                        if current != Some(original) {
                            if let Some(rtc) = weak.upgrade() {
                                if rtc.capture_generation.load(Ordering::Acquire) == request_id {
                                    *rtc.error.lock().unwrap() = "Display geometry changed or source disconnected. Sharing stopped; refresh sources and start again.".into();
                                }
                            }
                            monitor_stop.cancel();
                            break;
                        }
                    }
                });
            }
        }
        let dropped_at_start = self.frames_dropped.load(Ordering::Relaxed);
        let weak_stats = Arc::downgrade(self);
        let stats_stop = stop.clone();
        tokio::spawn(async move {
            let mut sampler = crate::media_stats::Sampler::default();
            let mut interval = tokio::time::interval(Duration::from_secs(1));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            let started = std::time::Instant::now();
            let mut previous: Option<(std::time::Instant, u64, u64)> = None;
            let mut last_progress = started;
            let mut frames = 0;
            loop {
                tokio::select! {_=stats_stop.cancelled()=>break,_=interval.tick()=>{}}
                let Some(rtc) = weak_stats.upgrade() else {
                    break;
                };
                let reports = tokio::select! {_=stats_stop.cancelled()=>break,r=tokio::time::timeout(Duration::from_secs(2),track.get_stats())=>r};
                if let Ok(Ok(reports)) = reports {
                    let mut sample = sampler.sample(&reports);
                    if sample.frames_encoded>0 {
                        if let Some(name)=encoder_name.as_ref(){sample.encoder=Some(name.clone());}
                    }
                    let now = std::time::Instant::now();
                    let sent = rtc.frames_captured.load(Ordering::Relaxed);
                    let received = rtc.frames_received.load(Ordering::Relaxed);
                    if let Some((time, captured, decoded)) = previous {
                        let elapsed = now.duration_since(time).as_secs_f32();
                        if elapsed > 0.0 {
                            sample.capture_fps =
                                Some(sent.saturating_sub(captured) as f32 / elapsed);
                            sample.receive_fps =
                                Some(received.saturating_sub(decoded) as f32 / elapsed);
                        }
                    }
                    previous = Some((now, sent, received));
                    if !rtc.connected.load(Ordering::Acquire) {
                        last_progress = now;
                    }
                    if sample.frames_encoded > frames {
                        last_progress = now;
                        frames = sample.frames_encoded;
                    }
                    let mismatch = sample.frames_encoded > 0
                        && sample
                            .codec
                            .as_ref()
                            .is_some_and(|c| !c.eq_ignore_ascii_case(codec.mime()));
                    sample.status = if frames > 0 {
                        "Sending encoded video"
                    } else {
                        "Waiting for encoded RTP frames"
                    }
                    .into();
                    sample.fallback = fallback.map(str::to_owned);
                    sample.dropped = rtc.frames_dropped.load(Ordering::Relaxed).saturating_sub(dropped_at_start);
                    *rtc.stats.lock().unwrap() = sample;
                    if mismatch
                        || (rtc.connected.load(Ordering::Acquire)
                            && now.duration_since(last_progress) > Duration::from_secs(10))
                    {
                        *rtc.error.lock().unwrap()=if mismatch {"Negotiated codec differs from the requested publication; sharing stopped."}else{"No encoded video progress for 10 seconds; sharing stopped. Check codec and encoder availability."}.into();
                        stats_stop.cancel();
                        break;
                    }
                } else {
                    *rtc.stats.lock().unwrap() = crate::media_stats::MediaStats {
                        status: "Video statistics unavailable; codec cannot be verified".into(),
                        ..Default::default()
                    };
                    if std::time::Instant::now().duration_since(last_progress)
                        > Duration::from_secs(10)
                    {
                        *rtc.error.lock().unwrap() =
                            "Could not verify encoded video for 10 seconds; sharing stopped."
                                .into();
                        stats_stop.cancel();
                        break;
                    }
                }
            }
        });
        let weak = Arc::downgrade(self);
        tokio::spawn(async move {
            #[cfg(target_os = "linux")]
            let _recorders = recorder_guard;
            let mut bytes = first_frame;
            let mut first = true;
            let mut preview_due = std::time::Instant::now();
            // Apply backpressure before reading another raw frame. The first
            // tick is immediate. Missed slots must never cause a catch-up burst.
            let mut cadence = tokio::time::interval(Duration::from_secs_f64(1.0 / fps as f64));
            cadence.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                if !settings.camera {
                    tokio::select! {
                        biased;
                        _ = stop.cancelled() => break,
                        _ = cadence.tick() => {}
                    }
                }
                let read = if first {
                    first = false;
                    Ok(bytes.len())
                } else {
                    tokio::select! {biased;_=stop.cancelled()=>break,result=output.read_exact(&mut bytes)=>result}
                };
                if read.is_err() {
                    if let Some(rtc) = weak.upgrade() {
                        if rtc.capture_generation.load(Ordering::Acquire) == request_id {
                            *rtc.error.lock().unwrap() =
                                "Capture stopped. Check permissions and selected device.".into();
                        }
                    }
                    stop.cancel();
                    break;
                }
                let Some(rtc) = weak.upgrade() else { break };
                if stop.is_cancelled()
                    || rtc.capture_generation.load(Ordering::Acquire) != request_id
                {
                    break;
                }
                rtc.frames_captured.fetch_add(1, Ordering::Relaxed);
                let preview_now = std::time::Instant::now() >= preview_due;
                // The GPU already consumes planar bytes. Build a WebRTC buffer only
                // for a preview or when software encoding needs the full image.
                let mut buffer = (hardware.is_none() || preview_now).then(|| {
                    let mut buffer = I420Buffer::new(width, height);
                    let y_len = width as usize * height as usize;
                    let uv = y_len / 4;
                    let (y, u, v) = buffer.data_mut();
                    y.copy_from_slice(&bytes[..y_len]);
                    u.copy_from_slice(&bytes[y_len..y_len + uv]);
                    v.copy_from_slice(&bytes[y_len + uv..]);
                    buffer
                });
                if let Some(full) = buffer.as_mut().filter(|_| preview_now) {
                    preview_due = std::time::Instant::now() + Duration::from_millis(50);
                    let preview_width = width.min(640);
                    let preview_height =
                        ((height as u64 * preview_width as u64 / width as u64) as u32).max(2) & !1;
                    let preview = full.scale(preview_width as i32, preview_height as i32);
                    *rtc.local.lock().unwrap() = Some(rgba_frame(&preview, preview_width, preview_height));
                }
                if let Some(encoder) = hardware.as_ref() {
                    if let Ok(slot) = encoder.input.try_reserve() {
                        // The capture buffer is no longer needed after this
                        // handoff. Move it into the bounded encoder queue
                        // instead of cloning an entire 4K frame on every tick.
                        let frame = std::mem::replace(
                            &mut bytes,
                            vec![0; width as usize * height as usize * 3 / 2],
                        );
                        slot.send(frame);
                        rtc.frames_sent.fetch_add(1, Ordering::Relaxed);
                    } else {
                        rtc.frames_dropped.fetch_add(1, Ordering::Relaxed);
                    }
                    continue;
                }
                let Some(buffer) = buffer else { break };
                let mut frame = VideoFrame::new(VideoRotation::VideoRotation0, buffer);
                frame.timestamp_us = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_micros() as i64;
                if source.capture_frame(&frame) {
                    rtc.frames_sent.fetch_add(1, Ordering::Relaxed);
                } else {
                    rtc.frames_dropped.fetch_add(1, Ordering::Relaxed);
                }
            }
            let _ = child.kill().await;
            let _ = child.wait().await;
            let _ = done.send(());
            if let Some(rtc) = weak.upgrade() {
                rtc.stop_video_before(request_id).await;
            }
        });
        Ok(())
    }
    async fn start_screen_audio(self: &Arc<Self>, stop: CancellationToken, bitrate: u64) -> Result<livekit::id::TrackSid, String> {
        use libwebrtc::audio_source::{native::NativeAudioSource, AudioSourceOptions, RtcAudioSource};
        let mut input = crate::screen_audio::start(stop.clone()).await?;
        let source = NativeAudioSource::new(AudioSourceOptions { echo_cancellation:false, noise_suppression:false, auto_gain_control:false }, 48000, 2, 0);
        let track = LocalAudioTrack::create_audio_track("screen-playback", RtcAudioSource::Native(source.clone()));
        let publication = match publication_while_consented(&stop, self.room.local_participant().publish_track(LocalTrack::Audio(track), TrackPublishOptions {
            source: TrackSource::ScreenshareAudio, dtx:false,
            audio_encoding:Some(livekit::options::AudioEncoding { max_bitrate:bitrate.clamp(64000,320000) }), ..Default::default()
        })).await? {
            Ok(p) => p, Err(_) => { stop.cancel(); return Err("The call server rejected screen audio publication.".into()); }
        };
        record("screen_audio_started", &[("connection",Diagnostic::Count(self.connection))]);
        let sid = publication.sid();
        let weak = Arc::downgrade(self);
        let cleanup_sid = sid.clone();
        tokio::spawn(async move {
            let mut pending = Vec::with_capacity(3840);
            loop {
                let next = tokio::select! { biased; _=stop.cancelled()=>break, next=input.samples.recv()=>next };
                let Some(pcm) = next else { if let Some(rtc)=weak.upgrade() { *rtc.error.lock().unwrap()="System audio capture stopped. Restart screen sharing.".into(); } break; };
                pending.extend(pcm);
                while pending.len()>=960 {
                    let frame=libwebrtc::audio_frame::AudioFrame { data:std::borrow::Cow::Owned(pending.drain(..960).collect()), sample_rate:48000, num_channels:2, samples_per_channel:480 };
                    let sent=tokio::select! { biased; _=stop.cancelled()=>break, r=source.capture_frame(&frame)=>r };
                    if sent.is_err() { stop.cancel(); break; }
                }
            }
            stop.cancel(); drop(input.samples);
            let _=tokio::time::timeout(Duration::from_secs(2), &mut input.done).await;
            // Release the dead publication so a later "audio on" can start a
            // fresh one instead of believing the old handle is still alive.
            if let Some(rtc) = weak.upgrade() {
                let retired = {
                    let mut slot = rtc.screen_audio.lock().unwrap();
                    if slot.as_ref().is_some_and(|audio| audio.original_sid == cleanup_sid) {
                        slot.take().unwrap().sid
                    } else { cleanup_sid }
                };
                let _ = rtc.room.local_participant().unpublish_track(&retired).await;
            }
        });
        Ok(sid)
    }
    pub async fn stop_video_before(&self, before: u64) {
        let old = {
            let mut capture = self.capture.lock().await;
            if capture.as_ref().is_some_and(|run| run.id <= before) {
                capture.take()
            } else {
                None
            }
        };
        if let Some(run) = old {
            run.cancel.cancel();
            let audio = {
                let mut slot = self.screen_audio.lock().unwrap();
                if slot.as_ref().is_some_and(|audio| audio.capture_id == run.id) { slot.take() } else { None }
            };
            if let Some(audio) = audio {
                audio.stop.cancel();
                let _ = self.room.local_participant().unpublish_track(&audio.sid).await;
            }
            let _ = tokio::time::timeout(Duration::from_secs(3), run.done).await;
            let _ = self
                .room
                .local_participant()
                .unpublish_track(&run.sid)
                .await;
        }
    }
    pub async fn stop_video(&self) {
        let before = self.cancel_capture();
        self.stop_video_before(before).await;
    }
    /// Start or stop the screen-audio publication of the running share. Video
    /// and capture consent stay untouched, so this is safe to call mid-call.
    pub async fn set_screen_audio(self: &Arc<Self>, enabled: bool, bitrate: u64) -> Result<(), String> {
        self.screen_audio_request.store(enabled, Ordering::Release);
        if !enabled {
            let audio = self.screen_audio.lock().unwrap().take();
            if let Some(audio) = audio {
                audio.stop.cancel();
                let _ = self.room.local_participant().unpublish_track(&audio.sid).await;
            }
            return Ok(());
        }
        let capture_id = {
            let capture = self.capture.lock().await;
            match capture.as_ref() {
                Some(run) => run.id,
                None => return Ok(()),
            }
        };
        if self.screen_audio.lock().unwrap().is_some() {
            return Ok(());
        }
        if self.screen_audio_pending.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_err() {
            return Ok(());
        }
        let result = async {
            let stop = {
                let capture = self.capture.lock().await;
                match capture.as_ref().filter(|run| run.id == capture_id) {
                    Some(run) if !run.cancel.is_cancelled() => run.cancel.child_token(),
                    _ => return Ok(()),
                }
            };
            let sid = self.start_screen_audio(stop.clone(), bitrate).await?;
            let keep = self.screen_audio_request.load(Ordering::Acquire)
                && !stop.is_cancelled()
                && {
                    let capture = self.capture.lock().await;
                    capture.as_ref().is_some_and(|run| run.id == capture_id)
                };
            if keep {
                *self.screen_audio.lock().unwrap() = Some(ScreenAudio { capture_id, original_sid: sid.clone(), sid, stop });
            } else {
                stop.cancel();
                let _ = self.room.local_participant().unpublish_track(&sid).await;
            }
            Ok(())
        }.await;
        self.screen_audio_pending.store(false, Ordering::Release);
        result
    }
    pub fn cancel(&self) {
        let _entered = self.runtime.enter();
        if !self.cancel.is_cancelled() {
            record(
                "media_closed",
                &[("connection", Diagnostic::Count(self.connection))],
            );
        }
        {
            let mut publication = self.mic.lock().unwrap();
            self.cancel.cancel();
            if let Some(track) = publication.take() {
                track.mute();
            }
            self.muted.store(true, Ordering::Release);
        }
        self.cancel_capture();
        if let Some(audio) = self.screen_audio.lock().unwrap().take() {
            audio.stop.cancel();
        }
        self.clear_remote_video(None);
        self.connected.store(false, Ordering::Release);
        if let Some(audio) = self.audio.lock().unwrap().take() {
            let _ = audio.stop_recording();
        }
        for (track, _, _) in self.remote_audio.lock().unwrap().drain(..) {
            track.disable();
        }
        self.audio_playback_cancel.lock().unwrap().clear();
    }
    pub async fn close(&self) {
        self.cancel();
        self.stop_video().await;
        let _ = self.room.close().await;
        *self.audio.lock().unwrap() = None;
        *self.mic.lock().unwrap() = None;
    }
}
#[cfg(test)]
mod review_error_tests{
    use super::*;
    #[tokio::test]
    async fn room_event_wait_exits_on_cancel_or_closed_stream() {
        let stop = CancellationToken::new();
        assert!(next_room_event(&stop, async { None }).await.is_none());
        stop.cancel();
        assert!(next_room_event(&stop, std::future::pending()).await.is_none());
    }

    #[test]
    fn newer_rtc_failures_are_not_masked_by_a_stale_microphone_error(){
        for current in ["Media connection closed","Codec mismatch","Display disconnected","System audio stopped"]{
            assert_eq!(preferred_media_error(current,Some("Old microphone failure")),current);
        }
        assert_eq!(preferred_media_error("",Some("Microphone stopped")),"Microphone stopped");
        assert_eq!(preferred_media_error("",None),"");
    }
    #[test]
    fn fallback_or_failed_microphones_still_need_selection(){
        assert!(microphone_selection_pending("owned-yeti","owned-fallback",false));
        assert!(microphone_selection_pending("owned-yeti","owned-yeti",true));
        assert!(!microphone_selection_pending("owned-yeti","owned-yeti",false));
        assert!(!microphone_selection_pending("","owned-default",false));
        assert!(microphone_selection_pending("","owned-default",true));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn microphone_track_is_muted_before_publication_and_supports_later_unmute() {
        let track = paused_microphone_track(libwebrtc::audio_source::RtcAudioSource::Native(
            crate::microphone::source(),
        ));
        assert!(
            track.is_muted(),
            "the track passed to publish_track must start muted"
        );
        track.unmute();
        assert!(
            !track.is_muted(),
            "safe startup must retain a usable microphone publication"
        );
        track.mute();
        assert!(track.is_muted());
    }

    #[tokio::test]
    async fn cancelled_publication_drops_pending_rpc_without_waiting() {
        struct Guard(Arc<AtomicBool>);
        impl Drop for Guard {
            fn drop(&mut self) {
                self.0.store(true, Ordering::Release);
            }
        }
        let dropped = Arc::new(AtomicBool::new(false));
        let guard = Guard(dropped.clone());
        let cancel = CancellationToken::new();
        let stop = cancel.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(20)).await;
            stop.cancel();
        });
        let pending = async move {
            let _guard = guard;
            std::future::pending::<()>().await
        };
        let result = tokio::time::timeout(
            Duration::from_secs(2),
            publication_while_consented(&cancel, pending),
        )
        .await
        .unwrap();
        assert!(result.is_err());
        assert!(dropped.load(Ordering::Acquire));
    }
    #[tokio::test]
    async fn cancelled_video_publication_kills_synthetic_child_before_rpc_returns() {
        // FFmpeg lavfi generates synthetic pixels; no display, microphone or camera.
        let mut command = tokio::process::Command::from(crate::process::command("ffmpeg"));
        command
            .args([
                "-nostdin",
                "-loglevel",
                "error",
                "-re",
                "-f",
                "lavfi",
                "-i",
                "color=size=16x16:rate=1",
                "-f",
                "null",
                "-",
            ])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true);
        let mut child = command.spawn().expect("Synthetic FFmpeg test dependency");
        let cancel = CancellationToken::new();
        let stop = cancel.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(50)).await;
            stop.cancel();
        });
        let result = tokio::time::timeout(
            Duration::from_secs(2),
            capture_publication(&cancel, &mut child, std::future::pending::<()>()),
        )
        .await
        .unwrap();
        assert!(result.is_err());
        assert!(child.try_wait().unwrap().is_some());
    }
    #[test]
    fn capture_dimensions_are_even_and_bounded() {
        assert_eq!(dimensions("3840x2160"), (3840, 2160));
        assert_eq!(dimensions("999999x999999"), (1280, 720));
        assert_eq!(dimensions("321x181"), (1280, 720));
        assert_eq!(dimensions("source"), (1280, 720));
    }
}

#[cfg(test)]
mod issue167_audio_tests {
    use super::*;
    #[test]
    fn issue167_screen_audio_mute_is_independent_of_remote_microphone() {
        assert!(receive_enabled(TrackSource::ScreenshareAudio, (1.0, 0.0)));
        assert!(!receive_enabled(TrackSource::Microphone, (1.0, 0.0)));
        assert!(!receive_enabled(TrackSource::ScreenshareAudio, (0.0, 1.0)));
        assert!(receive_enabled(TrackSource::Microphone, (0.0, 1.0)));
        assert!(!receive_enabled(TrackSource::ScreenshareAudio, (0.0, 0.0)));
        assert!(!receive_enabled(
            TrackSource::ScreenshareAudio,
            (f32::NAN, 1.0)
        ));
    }
}

#[cfg(test)]
mod portrait_frame_tests {
    #[test]
    fn portrait_screen_share_retains_landscape_memory_budget() {
        for (w,h) in [(1440,3120),(3120,1440),(2160,3840),(3840,2160)] { assert!(super::supported_video_frame_size(w,h)); }
        for (w,h) in [(0,3120),(1440,0),(4096,4096),(4097,1),(1,4097)] { assert!(!super::supported_video_frame_size(w,h)); }
    }
}

#[cfg(test)]
mod color_frame_tests {
    #[test]
    fn video_pixels_are_rgba_and_gray_has_no_red_tint() {
        for (y,u,v,expected) in [(81,90,240,[254u8,0,0]),(145,54,34,[0,255,2]),(41,240,110,[0,0,253]),(126,128,128,[128,128,128])] {
            let mut b=super::I420Buffer::new(2,2);let(yy,uu,vv)=b.data_mut();yy.fill(y);uu.fill(u);vv.fill(v);
            let frame=super::rgba_frame(&b,2,2);
            for pixel in frame.rgba.as_bytes().chunks_exact(4) {
                assert_eq!(pixel[3],255,"Alpha must never be mistaken for the red channel");
                for i in 0..3 {assert!((pixel[i] as i16-expected[i] as i16).abs()<=2,"{pixel:?} != {expected:?}");}
            }
        }
    }
}

#[cfg(test)]
mod capture_start_tests {
    use super::*;
    #[tokio::test]
    async fn capture_requires_a_complete_frame_and_honors_cancellation() {
        let cancel = tokio_util::sync::CancellationToken::new();
        let mut frame = [0; 6];
        let mut data: &[u8] = &[1,2,3,4,5,6,7];
        initial_capture_frame(&mut data, &mut frame, &cancel).await.unwrap();
        assert_eq!(frame, [1,2,3,4,5,6]);
        assert_eq!(data, &[7]);
        assert!(initial_capture_frame(&mut data, &mut frame, &cancel).await.is_err());
        cancel.cancel();
        let mut data: &[u8] = &[1,2,3,4,5,6];
        assert!(initial_capture_frame(&mut data, &mut frame, &cancel).await.unwrap_err().contains("cancelled"));
    }
}

#[cfg(all(test, feature = "synthetic-media-tests"))]
mod remote_video_ownership_tests {
    use super::*;
    use livekit::id::TrackSid;

    #[tokio::test]
    #[ignore = "Requires owned loopback LiveKit and disposable tokens"]
    async fn live_audio_settings_keep_the_same_room_and_mute() -> Result<(), Box<dyn std::error::Error>> {
        let url = std::env::var("ORBITCHAT_TEST_LIVEKIT_URL")?;
        let tokens: serde_json::Value = serde_json::from_slice(
            &std::fs::read(std::env::var("ORBITCHAT_TEST_MEDIA_TOKENS")?)?,
        )?;
        let rtc = Rtc::connect_synthetic(&url, tokens["sender"].as_str().unwrap()).await?;
        let peer = Rtc::connect_synthetic(&url, tokens["receiver"].as_str().unwrap()).await?;
        let local = rtc.room.local_participant();
        let original = local.sid();
        let source = crate::microphone::source();
        let mic = crate::microphone::Microphone::start("owned-synthetic-sine", "synthetic",
            source.clone(), 100.0, rtc.cancel.child_token()).await?;
        let track = paused_microphone_track(libwebrtc::audio_source::RtcAudioSource::Native(source));
        local.publish_track(LocalTrack::Audio(track.clone()), TrackPublishOptions {
            source: TrackSource::Microphone, dtx: false, ..Default::default()
        }).await?;
        *rtc.mic.lock().unwrap() = Some(track);
        *rtc.raw_microphone.lock().unwrap() = Some(mic);
        rtc.publish_synthetic_tone(true, 440).await?;
        let screen = local.track_publications().into_values()
            .find(|p| p.source() == TrackSource::ScreenshareAudio).unwrap().sid();
        *rtc.screen_audio.lock().unwrap() = Some(ScreenAudio {
            original_sid: screen.clone(), sid: screen, capture_id: 1, stop: rtc.cancel.child_token(),
        });
        rtc.watch_audio_bitrate();
        for (muted, bitrate) in [(true, 64000), (false, 192000), (true, 128000)] {
            rtc.set_muted(muted)?;
            if !muted {
                let input = rtc.microphone_monitor().unwrap();
                let samples = tokio::task::spawn_blocking(move ||
                    input.recv_timeout(Duration::from_secs(3))).await??;
                assert!(samples.iter().any(|&sample| sample != 0));
            }
            rtc.set_audio_bitrate(bitrate);
            tokio::time::timeout(Duration::from_secs(12), async {
                loop {
                    let tracks = local.track_publications();
                    let sid = rtc.mic.lock().unwrap().as_ref().unwrap().sid();
                    let remote = peer.room.remote_participants();
                    let screen = rtc.screen_audio.lock().unwrap().as_ref().unwrap().sid.clone();
                    if tracks.len() == 2 && tracks.values().all(|p|
                        p.publish_options().audio_encoding.is_some_and(|a| a.max_bitrate == bitrate))
                        && remote.get(&local.identity()).is_some_and(|user| {
                            let received = user.track_publications();
                            received.len() == 2 &&
                                received.get(&sid).is_some_and(|p| p.is_muted() == muted) &&
                                received.get(&screen).is_some_and(|p| !p.is_muted())
                        }) {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(40)).await;
                }
            }).await?;
            // Check actual decoded PCM after the retired tracks have gone.
            let baseline = peer.synthetic_observations();
            tokio::time::timeout(Duration::from_secs(8), async {
                loop {
                    let now = peer.synthetic_observations();
                    let playing = |name| now.get(name).is_some_and(|data|
                        data.nonzero_frames > baseline.get(name).map_or(0, |v| v.nonzero_frames) + 10);
                    if playing("screen_audio") && (muted || playing("microphone")) { break; }
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            }).await?;
            assert_eq!(local.sid(), original);
            assert_eq!(rtc.is_muted(), muted);
            assert_eq!(rtc.mic.lock().unwrap().as_ref().unwrap().is_muted(), muted);
        }
        rtc.cancel();
        peer.cancel();
        Ok(())
    }

    const WIDTH: u32 = 320;
    const HEIGHT: u32 = 180;

    async fn publish_fixture(
        room: &Room,
        name: &str,
        camera: bool,
    ) -> Result<(NativeVideoSource, TrackSid), Box<dyn std::error::Error>> {
        let source = NativeVideoSource::new(
            VideoResolution { width: WIDTH, height: HEIGHT },
            true,
        );
        let track = LocalVideoTrack::create_video_track(
            name,
            RtcVideoSource::Native(source.clone()),
        );
        let publication = room.local_participant().publish_track(
            LocalTrack::Video(track),
            crate::video_policy::publish_options(
                crate::video_policy::Codec::H264, WIDTH, HEIGHT, 30, 0, camera,
            ),
        ).await?;
        Ok((source, publication.sid()))
    }

    async fn receive_fixture(
        rtc: &Rtc,
        source: &NativeVideoSource,
        bright: bool,
        count: usize,
    ) -> Result<(), tokio::time::error::Elapsed> {
        rtc.take_remote_frame();
        tokio::time::timeout(Duration::from_secs(8), async {
            let mut observed = 0;
            while observed < count {
                let mut pixels = I420Buffer::new(WIDTH, HEIGHT);
                let (y, u, v) = pixels.data_mut();
                y.fill(if bright { 210 } else { 40 });
                u.fill(128);
                v.fill(128);
                let mut frame = VideoFrame::new(VideoRotation::VideoRotation0, pixels);
                frame.timestamp_us = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH).unwrap().as_micros() as i64;
                source.capture_frame(&frame);
                tokio::time::sleep(Duration::from_millis(33)).await;
                let decoded = rtc.take_remote_frame();
                if let Some(decoded) = decoded {
                    let red = decoded.rgba.as_bytes()[0];
                    if (bright && red > 150) || (!bright && red < 75) {
                        observed += 1;
                    }
                }
            }
        }).await
    }

    async fn observe_unsubscribe(
        events: &mut tokio::sync::mpsc::UnboundedReceiver<RoomEvent>,
        sid: &TrackSid,
    ) -> Result<(), Box<dyn std::error::Error>> {
        tokio::time::timeout(Duration::from_secs(8), async {
            while let Some(event) = events.recv().await {
                if let RoomEvent::TrackUnsubscribed { track: RemoteTrack::Video(track), .. } = event {
                    if &track.sid() == sid {
                        return Ok(());
                    }
                }
            }
            Err("Fixture receiver room events closed")
        }).await??;
        Ok(())
    }

    #[tokio::test]
    #[ignore = "Requires owned loopback LiveKit, fixture tokens and SCREENSHARE_TEST_DISPOSABLE=1"]
    async fn unsubscribing_previous_track_keeps_replacement_video(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let url = std::env::var("ORBITCHAT_TEST_LIVEKIT_URL")?;
        let tokens: serde_json::Value = serde_json::from_slice(
            &std::fs::read(std::env::var("ORBITCHAT_TEST_MEDIA_TOKENS")?)?,
        )?;
        let receiver = Rtc::connect_synthetic(&url, tokens["receiver"].as_str().ok_or("receiver token missing")?).await?;
        let mut events = receiver.room.subscribe();
        let (sender, _) = tokio::time::timeout(Duration::from_secs(20), Room::connect(
            &url, tokens["sender"].as_str().ok_or("sender token missing")?, RoomOptions::default(),
        )).await??;
        let result = async {
            let (camera, camera_sid) = publish_fixture(&sender, "fixture-first", true).await?;
            receive_fixture(&receiver, &camera, false, 3).await.map_err(|_| "first video did not arrive")?;

            let (screen, screen_sid) = publish_fixture(&sender, "fixture-replacement", false).await?;
            receive_fixture(&receiver, &screen, true, 3).await.map_err(|_| "replacement video did not arrive")?;
            sender.local_participant().unpublish_track(&camera_sid).await?;
            observe_unsubscribe(&mut events, &camera_sid).await?;
            receive_fixture(&receiver, &screen, true, 8).await
                .map_err(|_| "replacement video stopped after the previous track was unsubscribed")?;
            assert!(receiver.remote_sharing.load(Ordering::Acquire));

            sender.local_participant().unpublish_track(&screen_sid).await?;
            observe_unsubscribe(&mut events, &screen_sid).await?;
            tokio::time::timeout(Duration::from_secs(3), async {
                loop {
                    if !receiver.remote_sharing.load(Ordering::Acquire)
                        && receiver.remote.lock().unwrap().is_none()
                    {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            }).await.map_err(|_| "active track unsubscribe did not release remote video")?;
            Ok::<(), Box<dyn std::error::Error>>(())
        }.await;
        let sender_closed = tokio::time::timeout(Duration::from_secs(8), sender.close()).await;
        let receiver_closed = tokio::time::timeout(Duration::from_secs(8), receiver.close()).await;
        result?;
        sender_closed??;
        receiver_closed?;
        Ok(())
    }
}
