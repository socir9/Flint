use super::{Frame, pipeline::Capture};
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

pub struct Publisher {
    track: LocalVideoTrack,
    room: Arc<Room>,
    capture: Option<Capture>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
    error: Arc<std::sync::Mutex<Option<String>>>,
}
pub fn i420(frame: &Frame) -> Option<I420Buffer> {
    if !frame.validate() || !frame.width.is_multiple_of(2) || !frame.height.is_multiple_of(2) {
        return None;
    }
    let mut buffer = I420Buffer::new(frame.width, frame.height);
    let (ys, us, vs) = buffer.strides();
    let (y, u, v) = buffer.data_mut();
    for row in 0..frame.height as usize {
        for column in 0..frame.width as usize {
            let index = (row * frame.width as usize + column) * 4;
            let r = frame.rgba[index] as i32;
            let g = frame.rgba[index + 1] as i32;
            let b = frame.rgba[index + 2] as i32;
            y[row * ys as usize + column] =
                (((66 * r + 129 * g + 25 * b + 128) >> 8) + 16).clamp(0, 255) as u8;
        }
    }
    for row in (0..frame.height as usize).step_by(2) {
        for column in (0..frame.width as usize).step_by(2) {
            let (mut r, mut g, mut b) = (0, 0, 0);
            for dy in 0..2 {
                for dx in 0..2 {
                    let index = ((row + dy) * frame.width as usize + column + dx) * 4;
                    r += frame.rgba[index] as i32;
                    g += frame.rgba[index + 1] as i32;
                    b += frame.rgba[index + 2] as i32;
                }
            }
            r /= 4;
            g /= 4;
            b /= 4;
            u[(row / 2) * us as usize + column / 2] =
                (((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128).clamp(0, 255) as u8;
            v[(row / 2) * vs as usize + column / 2] =
                (((112 * r - 94 * g - 18 * b + 128) >> 8) + 128).clamp(0, 255) as u8;
        }
    }
    Some(buffer)
}
impl Publisher {
    pub async fn camera(
        room: Arc<Room>,
        synthetic: bool,
        device: Option<&str>,
        preview: Arc<dyn Fn(Frame) + Send + Sync>,
    ) -> Result<Self, String> {
        let source = NativeVideoSource::new(
            VideoResolution {
                width: 640,
                height: 360,
            },
            false,
        );
        let track =
            LocalVideoTrack::create_video_track("camera", RtcVideoSource::Native(source.clone()));
        room.local_participant()
            .publish_track(
                LocalTrack::Video(track.clone()),
                TrackPublishOptions {
                    source: TrackSource::Camera,
                    ..Default::default()
                },
            )
            .await
            .map_err(|_| "Camera publication was rejected")?;
        let capture = Capture::camera(
            synthetic,
            device,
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
        let source = NativeVideoSource::new(
            VideoResolution {
                width: 1920,
                height: 1080,
            },
            true,
        );
        let track =
            LocalVideoTrack::create_video_track("screen", RtcVideoSource::Native(source.clone()));
        room.local_participant()
            .publish_track(
                LocalTrack::Video(track.clone()),
                TrackPublishOptions {
                    source: TrackSource::Screenshare,
                    ..Default::default()
                },
            )
            .await
            .map_err(|_| "Screen publication was rejected")?;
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
                    if let Some(buffer) = i420(&frame) {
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
            while !thread_stop.load(Ordering::SeqCst) {
                capture.capture_frame();
                std::thread::sleep(std::time::Duration::from_millis(33));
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
