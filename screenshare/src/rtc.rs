//! Native LiveKit transport. Platform capture starts only after an accepted call.
use futures_util::StreamExt;
use libwebrtc::{
    video_frame::{
        native::VideoFrameBufferExt, I420Buffer, VideoFormatType, VideoFrame, VideoRotation,
    },
    video_source::{native::NativeVideoSource, RtcVideoSource, VideoResolution},
    video_stream::native::NativeVideoStream,
};
use livekit::{
    options::{TrackPublishOptions, VideoEncoding},
    track::{LocalAudioTrack, LocalTrack, LocalVideoTrack, RemoteTrack, TrackSource},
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

#[derive(Clone)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}
pub struct VideoSettings {
    pub device: String,
    pub resolution: String,
    pub frame_rate: u64,
    pub bitrate_bps: u64,
    pub camera: bool,
    pub request_cancel: CancellationToken,
    pub request_id: u64,
}
pub struct Rtc {
    room: Arc<Room>,
    audio: Mutex<Option<PlatformAudio>>,
    mic: Mutex<Option<LocalAudioTrack>>,
    capture: tokio::sync::Mutex<Option<(CancellationToken, livekit::id::TrackSid, u64)>>,
    capture_permit: Mutex<Option<CancellationToken>>,
    capture_generation: AtomicU64,
    cancel: CancellationToken,
    pub remote: Mutex<Option<Frame>>,
    pub local: Mutex<Option<Frame>>,
    pub remote_sharing: AtomicBool,
    pub connected: AtomicBool,
    pub frames_sent: AtomicU64,
    pub frames_received: AtomicU64,
    pub error: Mutex<String>,
    muted: AtomicBool,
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
impl Rtc {
    pub async fn connect(
        url: &str,
        token: &str,
        microphone: bool,
        cancel: CancellationToken,
    ) -> Result<Arc<Self>, String> {
        let audio = if microphone {
            Some(
                PlatformAudio::new()
                    .map_err(|_| "Could not initialize audio devices. Check system permissions.")?,
            )
        } else {
            None
        };
        let (room, mut events) = tokio::select! {
            _=cancel.cancelled()=>return Err("Call was cancelled.".into()),
            result=tokio::time::timeout(Duration::from_secs(20),Room::connect(url,token,RoomOptions::default()))=>result.map_err(|_|"Media connection timed out.")?.map_err(|_|"Media transport could not connect.")?,
        };
        let rtc = Arc::new(Self {
            room: Arc::new(room),
            audio: Mutex::new(None),
            mic: Mutex::new(None),
            capture: tokio::sync::Mutex::new(None),
            capture_permit: Mutex::new(None),
            capture_generation: AtomicU64::new(0),
            cancel,
            remote: Mutex::new(None),
            local: Mutex::new(None),
            remote_sharing: AtomicBool::new(false),
            connected: AtomicBool::new(true),
            frames_sent: AtomicU64::new(0),
            frames_received: AtomicU64::new(0),
            error: Mutex::new(String::new()),
            muted: AtomicBool::new(false),
        });
        if let Some(audio) = audio {
            let track =
                LocalAudioTrack::create_audio_track("ScreenShare microphone", audio.rtc_source());
            let publication = match publication_while_consented(
                &rtc.cancel,
                rtc.room.local_participant().publish_track(
                    LocalTrack::Audio(track.clone()),
                    TrackPublishOptions {
                        source: TrackSource::Microphone,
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
        }
        let weak = Arc::downgrade(&rtc);
        let stop = rtc.cancel.clone();
        tokio::spawn(async move {
            loop {
                let event = tokio::select! { _=stop.cancelled()=>break, event=events.recv()=>match event { Some(event)=>event,None=>break } };
                let Some(rtc) = weak.upgrade() else { break };
                match event {
                    RoomEvent::TrackSubscribed {
                        track: RemoteTrack::Video(track),
                        publication,
                        ..
                    } => {
                        let _ = publication;
                        rtc.remote_sharing.store(true, Ordering::Release);
                        let weak = Arc::downgrade(&rtc);
                        let stop = stop.clone();
                        tokio::spawn(async move {
                            let mut stream = NativeVideoStream::new(track.rtc_track());
                            loop {
                                let frame = tokio::select! { _=stop.cancelled()=>break,frame=stream.next()=>match frame {Some(frame)=>frame,None=>break} };
                                let Some(rtc) = weak.upgrade() else { break };
                                let w = frame.buffer.width();
                                let h = frame.buffer.height();
                                if w == 0 || h == 0 || w > 4096 || h > 2160 {
                                    continue;
                                }
                                let buffer = frame.buffer.to_i420();
                                let mut rgba = vec![0u8; (w as usize) * (h as usize) * 4];
                                buffer.to_argb(
                                    VideoFormatType::RGBA,
                                    &mut rgba,
                                    w * 4,
                                    w as i32,
                                    h as i32,
                                );
                                *rtc.remote.lock().unwrap() = Some(Frame {
                                    width: w,
                                    height: h,
                                    rgba,
                                });
                                rtc.frames_received.fetch_add(1, Ordering::Relaxed);
                            }
                            stream.close();
                        });
                    }
                    RoomEvent::TrackUnsubscribed {
                        track: RemoteTrack::Video(_),
                        ..
                    } => {
                        rtc.remote_sharing.store(false, Ordering::Release);
                        *rtc.remote.lock().unwrap() = None;
                    }
                    RoomEvent::Reconnecting => {
                        rtc.connected.store(false, Ordering::Release);
                        *rtc.error.lock().unwrap() = "Reconnecting the media connection.".into();
                    }
                    RoomEvent::Reconnected => {
                        rtc.connected.store(true, Ordering::Release);
                        rtc.error.lock().unwrap().clear();
                    }
                    RoomEvent::Disconnected { .. } => {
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
    pub fn set_muted(&self, muted: bool) {
        if self.muted.swap(muted, Ordering::AcqRel) == muted {
            return;
        }
        if let Some(audio) = self.audio.lock().unwrap().as_ref() {
            let _ = if muted {
                audio.stop_recording()
            } else {
                audio.start_recording()
            };
        }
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
        if !settings.camera && !settings.device.is_empty() {
            return Err(
                "This build shares the entire desktop. Select Entire desktop before sharing."
                    .into(),
            );
        }
        self.stop_video_before(settings.request_id.saturating_sub(1))
            .await;
        if settings.request_cancel.is_cancelled()
            || settings.request_id != self.capture_generation.load(Ordering::Acquire)
        {
            return Err("Capture request was cancelled.".into());
        }
        let (width, height) = dimensions(&settings.resolution);
        let fps = settings.frame_rate.clamp(1, 120);
        let mut command = crate::process::command("ffmpeg");
        command.args(["-nostdin", "-hide_banner", "-loglevel", "error"]);
        if settings.camera {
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
                command
                    .args(["-f", "gdigrab", "-framerate"])
                    .arg(fps.to_string())
                    .args(["-i", "desktop"]);
            }
            #[cfg(target_os = "linux")]
            {
                if std::env::var_os("WAYLAND_DISPLAY").is_some() {
                    return Err("This build needs an X11 session for screen capture. Wayland portal capture is not connected yet.".into());
                }
                let display = std::env::var("DISPLAY")
                    .map_err(|_| "No desktop session is available for screen capture.")?;
                command
                    .args(["-f", "x11grab", "-framerate"])
                    .arg(fps.to_string())
                    .arg("-i")
                    .arg(display);
            }
        }
        command.arg("-vf").arg(format!("scale={width}:{height}:force_original_aspect_ratio=decrease,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2")).args(["-an","-pix_fmt","yuv420p","-f","rawvideo","pipe:1"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
        let mut command = tokio::process::Command::from(command);
        command.kill_on_drop(true);
        let mut child = command
            .spawn()
            .map_err(|_| "Could not start bundled screen/camera capture.")?;
        let mut output = child.stdout.take().ok_or("Capture output unavailable.")?;
        let source = NativeVideoSource::new(VideoResolution { width, height }, !settings.camera);
        let track = LocalVideoTrack::create_video_track(
            if settings.camera { "camera" } else { "screen" },
            RtcVideoSource::Native(source.clone()),
        );
        let publication = match capture_publication(
            &settings.request_cancel,
            &mut child,
            self.room.local_participant().publish_track(
                LocalTrack::Video(track),
                TrackPublishOptions {
                    source: if settings.camera {
                        TrackSource::Camera
                    } else {
                        TrackSource::Screenshare
                    },
                    video_encoding: Some(VideoEncoding {
                        max_bitrate: settings.bitrate_bps.max(2_000_000),
                        max_framerate: fps as f64,
                    }),
                    simulcast: false,
                    ..Default::default()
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
        let request_id = settings.request_id;
        let mut capture = self.capture.lock().await;
        if stop.is_cancelled() || self.capture_generation.load(Ordering::Acquire) != request_id {
            drop(capture);
            let _ = child.kill().await;
            let _ = child.wait().await;
            let _ = self
                .room
                .local_participant()
                .unpublish_track(&publication.sid())
                .await;
            return Err("Capture request was cancelled.".into());
        }
        *capture = Some((stop.clone(), publication.sid(), request_id));
        drop(capture);
        let weak = Arc::downgrade(self);
        tokio::spawn(async move {
            let frame_bytes = (width as usize) * (height as usize) * 3 / 2;
            let mut bytes = vec![0; frame_bytes];
            loop {
                let read = tokio::select! {biased;_=stop.cancelled()=>break,result=output.read_exact(&mut bytes)=>result};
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
                let mut buffer = I420Buffer::new(width, height);
                let y_len = (width as usize) * (height as usize);
                let uv = y_len / 4;
                let (y, u, v) = buffer.data_mut();
                y.copy_from_slice(&bytes[..y_len]);
                u.copy_from_slice(&bytes[y_len..y_len + uv]);
                v.copy_from_slice(&bytes[y_len + uv..]);
                let mut rgba = vec![0; y_len * 4];
                buffer.to_argb(
                    VideoFormatType::RGBA,
                    &mut rgba,
                    width * 4,
                    width as i32,
                    height as i32,
                );
                *rtc.local.lock().unwrap() = Some(Frame {
                    width,
                    height,
                    rgba,
                });
                let mut frame = VideoFrame::new(VideoRotation::VideoRotation0, buffer);
                frame.timestamp_us = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_micros() as i64;
                if source.capture_frame(&frame) {
                    rtc.frames_sent.fetch_add(1, Ordering::Relaxed);
                }
            }
            let _ = child.kill().await;
            let _ = child.wait().await;
        });
        Ok(())
    }
    pub async fn stop_video_before(&self, before: u64) {
        let old = {
            let mut capture = self.capture.lock().await;
            if capture.as_ref().is_some_and(|(_, _, id)| *id <= before) {
                capture.take()
            } else {
                None
            }
        };
        if let Some((cancel, sid, _)) = old {
            cancel.cancel();
            let _ = self.room.local_participant().unpublish_track(&sid).await;
        }
    }
    pub async fn stop_video(&self) {
        let before = self.cancel_capture();
        self.stop_video_before(before).await;
    }
    pub fn cancel(&self) {
        self.cancel.cancel();
        self.cancel_capture();
        self.connected.store(false, Ordering::Release);
        if let Some(audio) = self.audio.lock().unwrap().take() {
            let _ = audio.stop_recording();
        }
        self.mic.lock().unwrap().take();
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
mod tests {
    use super::*;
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
