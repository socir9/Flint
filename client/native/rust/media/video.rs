use super::{Frame, pipeline::Capture};
use libwebrtc::video_frame::native::VideoFrameBufferExt;
use libwebrtc::{
    desktop_capturer::{
        CaptureError, DesktopCaptureSourceType, DesktopCapturer, DesktopCapturerOptions,
    },
    prelude::*,
    video_source::native::NativeVideoSource,
};
use livekit::{
    Room,
    options::TrackPublishOptions,
    track::{LocalTrack, LocalVideoTrack, TrackSource},
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[cfg(test)]
#[path = "codec_tests.rs"]
mod codec_tests;
#[cfg(test)]
#[path = "codec_session_tests.rs"]
mod media_session_tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecSupport {
    pub id: &'static str,
    pub label: &'static str,
    pub can_encode: bool,
    pub can_decode: bool,
}

/// Advertised capabilities of the bundled WebRTC implementation. A codec can
/// be receive-only; successful publication still depends on the SFU/peer and
/// successful encoder initialization. This does not open capture devices.
pub fn codec_support() -> Vec<CodecSupport> {
    let factory = libwebrtc::peer_connection_factory::PeerConnectionFactory::default();
    codec_support_from_capabilities(
        &factory.get_rtp_sender_capabilities(libwebrtc::MediaType::Video),
        &factory.get_rtp_receiver_capabilities(libwebrtc::MediaType::Video),
    )
}

fn codec_support_from_capabilities(
    sender: &libwebrtc::rtp_parameters::RtpCapabilities,
    receiver: &libwebrtc::rtp_parameters::RtpCapabilities,
) -> Vec<CodecSupport> {
    [
        ("vp8", "VP8"),
        ("h264", "H.264"),
        ("vp9", "VP9"),
        ("av1", "AV1"),
        ("h265", "H.265 / HEVC"),
    ]
    .into_iter()
    .map(|(id, label)| {
        let mime = format!("video/{id}");
        CodecSupport {
            id,
            label,
            can_encode: sender
                .codecs
                .iter()
                .any(|codec| codec.mime_type.eq_ignore_ascii_case(&mime)),
            can_decode: receiver
                .codecs
                .iter()
                .any(|codec| codec.mime_type.eq_ignore_ascii_case(&mime)),
        }
    })
    .collect()
}

fn selected_codec(id: &str) -> Result<livekit::options::VideoCodec, String> {
    use livekit::options::VideoCodec;
    match id {
        "vp8" => Ok(VideoCodec::VP8),
        "h264" => Ok(VideoCodec::H264),
        "vp9" => Ok(VideoCodec::VP9),
        "av1" => Ok(VideoCodec::AV1),
        "h265" => Ok(VideoCodec::H265),
        _ => Err("Unsupported video codec".into()),
    }
}

fn screen_options(
    quality: &str,
    codec: &str,
    bitrate_kbps: u32,
) -> Result<(VideoProfile, TrackPublishOptions), String> {
    let profile = VideoProfile::screen(quality)?.with_bitrate(bitrate_kbps)?;
    let mut options = profile.publish(TrackSource::Screenshare, codec)?;
    if bitrate_kbps != 0 {
        // A manual cap applies to the whole video stream. SDK simulcast adds
        // lower layers on top of the highest layer's max_bitrate.
        options.simulcast = false;
    }
    Ok((profile, options))
}

pub struct Publisher {
    track: LocalVideoTrack,
    room: Arc<Room>,
    capture: Option<Capture>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
    error: Arc<std::sync::Mutex<Option<String>>>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoProfile {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate: u64,
}
impl VideoProfile {
    pub fn camera(value: &str) -> Result<Self, String> {
        match value {
            "360p" => Ok(Self {
                width: 640,
                height: 360,
                fps: 30,
                bitrate: 600_000,
            }),
            "720p" => Ok(Self {
                width: 1280,
                height: 720,
                fps: 30,
                bitrate: 1_700_000,
            }),
            "1080p" => Ok(Self {
                width: 1920,
                height: 1080,
                fps: 30,
                bitrate: 3_000_000,
            }),
            _ => Err("Unsupported camera quality".into()),
        }
    }
    pub fn screen(value: &str) -> Result<Self, String> {
        match value {
            "720p" => Ok(Self {
                width: 1280,
                height: 720,
                fps: 15,
                bitrate: 1_500_000,
            }),
            "1080p" => Ok(Self {
                width: 1920,
                height: 1080,
                fps: 30,
                bitrate: 3_000_000,
            }),
            "1080p60" => Ok(Self {
                width: 1920,
                height: 1080,
                fps: 60,
                bitrate: 6_000_000,
            }),
            _ => Err("Unsupported screen quality".into()),
        }
    }
    pub fn with_bitrate(mut self, bitrate_kbps: u32) -> Result<Self, String> {
        match bitrate_kbps {
            0 => {}
            250..=50_000 => self.bitrate = u64::from(bitrate_kbps) * 1_000,
            _ => return Err("Screen video bitrate must be Auto or 250–50000 kbps".into()),
        }
        Ok(self)
    }
    fn fit(self, width: u32, height: u32) -> (u32, u32) {
        let scale = (self.width as f64 / width as f64)
            .min(self.height as f64 / height as f64)
            .min(1.0);
        (
            ((width as f64 * scale) as u32 / 2 * 2).max(2),
            ((height as f64 * scale) as u32 / 2 * 2).max(2),
        )
    }
    fn publish(self, source: TrackSource, codec: &str) -> Result<TrackPublishOptions, String> {
        let video_codec = selected_codec(codec)?;
        if !codec_support()
            .iter()
            .any(|supported| supported.id == codec && supported.can_encode)
        {
            return Err(format!(
                "The bundled WebRTC encoder does not support {codec}; choose another codec"
            ));
        }
        Ok(TrackPublishOptions {
            source,
            video_codec,
            video_encoding: Some(livekit::options::VideoEncoding {
                max_bitrate: self.bitrate,
                max_framerate: self.fps as f64,
            }),
            ..Default::default()
        })
    }
}
/// libyuv names describe register order. ABGR produces RGBA bytes for Slint.
pub fn rgba(buffer: &I420Buffer, timestamp_us: i64) -> Option<Frame> {
    let (width, height) = (buffer.width(), buffer.height());
    if width == 0 || height == 0 || width > 3840 || height > 2160 {
        return None;
    }
    let mut pixels = vec![0; width as usize * height as usize * 4];
    buffer.to_argb(
        VideoFormatType::ABGR,
        &mut pixels,
        width * 4,
        width as i32,
        height as i32,
    );
    Some(Frame {
        width,
        height,
        rgba: pixels,
        timestamp_us,
    })
}

pub fn i420(frame: &Frame) -> Option<I420Buffer> {
    if !frame.validate() {
        return None;
    }
    let mut buffer = I420Buffer::new(frame.width, frame.height);
    let (ys, us, vs) = buffer.strides();
    let (y, u, v) = buffer.data_mut();
    // libyuv's ABGR describes register order; in memory it consumes RGBA.
    // The bundled SIMD converter also handles odd-sized application windows.
    libwebrtc::native::yuv_helper::abgr_to_i420(
        &frame.rgba,
        frame.width * 4,
        y,
        ys,
        u,
        us,
        v,
        vs,
        frame.width as i32,
        frame.height as i32,
    );
    Some(buffer)
}
impl Publisher {
    pub async fn camera(
        room: Arc<Room>,
        synthetic: bool,
        device: Option<&str>,
        preview: Arc<dyn Fn(Frame) + Send + Sync>,
    ) -> Result<Self, String> {
        Self::camera_with_preferences(room, synthetic, device, preview, "720p", "vp8").await
    }
    pub async fn camera_with_preferences(
        room: Arc<Room>,
        synthetic: bool,
        device: Option<&str>,
        preview: Arc<dyn Fn(Frame) + Send + Sync>,
        quality: &str,
        codec: &str,
    ) -> Result<Self, String> {
        let profile = VideoProfile::camera(quality)?;
        let options = profile.publish(TrackSource::Camera, codec)?;
        let source = NativeVideoSource::new(
            VideoResolution {
                width: profile.width,
                height: profile.height,
            },
            false,
        );
        let track =
            LocalVideoTrack::create_video_track("camera", RtcVideoSource::Native(source.clone()));
        room.local_participant()
            .publish_track(LocalTrack::Video(track.clone()), options)
            .await
            .map_err(|_| "Camera publication or selected codec was rejected")?;
        let capture = Capture::camera_with_profile(
            synthetic,
            device,
            profile,
            Arc::new(move |frame| {
                if let Some(buffer) = i420(&frame) {
                    source.capture_frame(&VideoFrame {
                        rotation: VideoRotation::VideoRotation0,
                        timestamp_us: frame.timestamp_us,
                        frame_metadata: None,
                        buffer,
                    });
                    preview(frame);
                }
            }),
        );
        let capture = match capture {
            Ok(capture) => capture,
            Err(error) => {
                let _ = room.local_participant().unpublish_track(&track.sid()).await;
                return Err(error);
            }
        };
        Ok(Self {
            track,
            room,
            capture: Some(capture),
            stop: Arc::new(AtomicBool::new(false)),
            thread: None,
            error: Arc::new(std::sync::Mutex::new(None)),
        })
    }
    pub fn screen_sources(window: bool) -> Result<Vec<(u64, String)>, String> {
        let kind = if window {
            DesktopCaptureSourceType::Window
        } else {
            DesktopCaptureSourceType::Screen
        };
        let capture = DesktopCapturer::new(DesktopCapturerOptions::new(kind))
            .ok_or("Screen capture is unavailable")?;
        Ok(capture
            .get_source_list()
            .into_iter()
            .map(|s| (s.id(), s.title()))
            .collect())
    }
    pub async fn screen(
        room: Arc<Room>,
        window: bool,
        id: Option<u64>,
        preview: Arc<dyn Fn(Frame) + Send + Sync>,
    ) -> Result<Self, String> {
        Self::screen_with_preferences(room, window, id, preview, "1080p", "vp8").await
    }
    pub async fn screen_with_preferences(
        room: Arc<Room>,
        window: bool,
        id: Option<u64>,
        preview: Arc<dyn Fn(Frame) + Send + Sync>,
        quality: &str,
        codec: &str,
    ) -> Result<Self, String> {
        Self::screen_with_bitrate_preferences(room, window, id, preview, quality, codec, 0).await
    }
    pub async fn screen_with_bitrate_preferences(
        room: Arc<Room>,
        window: bool,
        id: Option<u64>,
        preview: Arc<dyn Fn(Frame) + Send + Sync>,
        quality: &str,
        codec: &str,
        bitrate_kbps: u32,
    ) -> Result<Self, String> {
        let (profile, options) = screen_options(quality, codec, bitrate_kbps)?;
        let source = NativeVideoSource::new(
            VideoResolution {
                width: profile.width,
                height: profile.height,
            },
            true,
        );
        let track =
            LocalVideoTrack::create_video_track("screen", RtcVideoSource::Native(source.clone()));
        room.local_participant()
            .publish_track(LocalTrack::Video(track.clone()), options)
            .await
            .map_err(|_| "Screen publication or selected codec was rejected")?;
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = stop.clone();
        let error = Arc::new(std::sync::Mutex::new(None));
        let failure = error.clone();
        let thread = std::thread::spawn(move || {
            let kind = match super::screen_policy::current(window) {
                super::screen_policy::Route::Portal => {
                    #[cfg(target_os = "linux")]
                    {
                        DesktopCaptureSourceType::Generic
                    }
                    #[cfg(not(target_os = "linux"))]
                    {
                        DesktopCaptureSourceType::Screen
                    }
                }
                super::screen_policy::Route::Window => DesktopCaptureSourceType::Window,
                super::screen_policy::Route::Screen => DesktopCaptureSourceType::Screen,
            };
            let Some(mut capture) = DesktopCapturer::new(DesktopCapturerOptions::new(kind)) else {
                if let Ok(mut error) = failure.lock() {
                    *error = Some("Screen capture is unavailable".into());
                }
                return;
            };
            let selected =
                id.and_then(|id| capture.get_source_list().into_iter().find(|s| s.id() == id));
            if id.is_some() && selected.is_none() {
                if let Ok(mut error) = failure.lock() {
                    *error = Some("The selected screen/window is no longer available".into());
                }
                return;
            }
            capture.start_capture(selected, move |result| {
                if matches!(result, Err(CaptureError::Permanent)) {
                    if let Ok(mut error) = failure.lock() {
                        *error = Some("Screen sharing ended or permission was cancelled".into());
                    }
                    return;
                }
                if let Ok(raw) = result {
                    let width = raw.width() as u32;
                    let height = raw.height() as u32;
                    if width > 3840 || height > 2160 || width == 0 || height == 0 {
                        return;
                    }
                    let mut rgba = vec![0; width as usize * height as usize * 4];
                    for row in 0..height as usize {
                        for column in 0..width as usize {
                            let start = row * raw.stride() as usize + column * 4;
                            let target = (row * width as usize + column) * 4;
                            if start + 4 > raw.data().len() {
                                return;
                            }
                            let bytes = &raw.data()[start..start + 4];
                            rgba[target..target + 4]
                                .copy_from_slice(&[bytes[2], bytes[1], bytes[0], 255]);
                        }
                    }
                    let frame = Frame {
                        width,
                        height,
                        rgba,
                        timestamp_us: chrono::Utc::now().timestamp_micros(),
                    };
                    if let Some(mut buffer) = i420(&frame) {
                        let (width, height) = profile.fit(frame.width, frame.height);
                        let buffer = if (width, height) != (frame.width, frame.height) {
                            buffer.scale(width as i32, height as i32)
                        } else {
                            buffer
                        };
                        source.capture_frame(&VideoFrame {
                            rotation: VideoRotation::VideoRotation0,
                            timestamp_us: frame.timestamp_us,
                            frame_metadata: None,
                            buffer,
                        });
                        preview(frame);
                    }
                }
            });
            let frame_period = std::time::Duration::from_micros(1_000_000 / u64::from(profile.fps));
            while !thread_stop.load(Ordering::SeqCst) {
                let started = std::time::Instant::now();
                capture.capture_frame();
                std::thread::sleep(frame_period.saturating_sub(started.elapsed()));
            }
        });
        Ok(Self {
            track,
            room,
            capture: None,
            stop,
            thread: Some(thread),
            error,
        })
    }
    pub fn error(&self) -> Option<String> {
        self.capture
            .as_ref()
            .and_then(Capture::error)
            .or_else(|| self.error.lock().ok().and_then(|mut error| error.take()))
    }
    pub async fn close(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.capture.take();
        if let Some(thread) = self.thread.take() {
            let _ = tokio::task::spawn_blocking(move || thread.join()).await;
        }
        let _ = self
            .room
            .local_participant()
            .unpublish_track(&self.track.sid())
            .await;
    }
}
impl Drop for Publisher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rgba_conversion_keeps_red_and_handles_odd_window_dimensions() {
        let frame = Frame {
            width: 3,
            height: 3,
            rgba: [255, 0, 0, 255].repeat(9),
            timestamp_us: 0,
        };
        let buffer = i420(&frame).unwrap();
        let (y, u, v) = buffer.data();
        assert!(y.iter().all(|value| (80..=83).contains(value)));
        assert!(u.iter().all(|value| (89..=92).contains(value)));
        assert!(v.iter().all(|value| (238..=241).contains(value)));
    }
    #[test]
    fn screen_profile_scales_even_dimensions_preserving_aspect_and_sets_60fps_budget() {
        let profile = VideoProfile::screen("1080p60").unwrap();
        assert_eq!(profile.fit(3840, 2160), (1920, 1080));
        assert_eq!(profile.fit(1600, 1200), (1440, 1080));
        assert_eq!(profile.fit(801, 601), (800, 600));
        assert_eq!((profile.fps, profile.bitrate), (60, 6_000_000));
        assert!(VideoProfile::camera("1080p60").is_err());
        assert!(VideoProfile::screen("4k").is_err());
    }
    #[test]
    fn synthetic_camera_captures_selected_resolution_without_devices() {
        let profile = VideoProfile::camera("720p").unwrap();
        let (sender, receiver) = std::sync::mpsc::sync_channel(2);
        let capture = Capture::camera_with_profile(
            true,
            None,
            profile,
            Arc::new(move |frame| {
                let _ = sender.try_send((frame.width, frame.height));
            }),
        )
        .unwrap();
        assert_eq!(
            receiver
                .recv_timeout(std::time::Duration::from_secs(3))
                .unwrap(),
            (1280, 720)
        );
        drop(capture);
    }
    #[test]
    fn black_frame_has_valid_limited_range_yuv() {
        let frame = Frame {
            width: 2,
            height: 2,
            rgba: vec![0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255],
            timestamp_us: 0,
        };
        let buffer = i420(&frame).unwrap();
        let (y, u, v) = buffer.data();
        assert_eq!(y, &[16, 16, 16, 16]);
        assert_eq!(u, &[128]);
        assert_eq!(v, &[128]);
    }
}
