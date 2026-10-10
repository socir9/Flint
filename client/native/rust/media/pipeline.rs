use super::Frame;
use gstreamer::{self as gst, prelude::*};
use gstreamer_app as app;
use gstreamer_video as video;
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

#[path = "playback_state.rs"]
mod playback_state;

#[cfg(test)]
#[path = "playback_tests.rs"]
mod playback_tests;

pub fn initialize() -> Result<(), String> {
    static INITIALIZED: std::sync::OnceLock<Result<(), String>> = std::sync::OnceLock::new();
    INITIALIZED
        .get_or_init(|| {
            gst::init().map_err(|_| "Native multimedia initialization failed".to_owned())?;
            if let Ok(executable) = std::env::current_exe()
                && let Some(parent) = executable.parent()
            {
                let plugins = parent.join("lib/gstreamer-1.0");
                if plugins.is_dir() {
                    let _ = gst::Registry::get().scan_path(&plugins);
                }
            }
            for name in [
                "playbin3",
                "appsink",
                "audioconvert",
                "audioresample",
                "opusenc",
                "oggmux",
                "videoconvert",
            ] {
                if gst::ElementFactory::find(name).is_none() {
                    return Err(format!("Required native media plugin is missing: {name}"));
                }
            }
            Ok(())
        })
        .clone()
}
fn element(name: &str) -> Result<gst::Element, String> {
    gst::ElementFactory::make(name)
        .build()
        .map_err(|_| format!("Required media plugin is unavailable: {name}"))
}
fn frame_from_sample(sample: &gst::Sample) -> Result<Frame, gst::FlowError> {
    let caps = sample.caps().ok_or(gst::FlowError::Error)?;
    let info = video::VideoInfo::from_caps(caps).map_err(|_| gst::FlowError::Error)?;
    let width = info.width();
    let height = info.height();
    if width == 0 || height == 0 || width > 3840 || height > 2160 {
        return Err(gst::FlowError::Error);
    }
    let buffer = sample.buffer().ok_or(gst::FlowError::Error)?;
    let mapped = buffer.map_readable().map_err(|_| gst::FlowError::Error)?;
    let stride = info.stride()[0] as usize;
    let mut rgba = vec![0; width as usize * height as usize * 4];
    for y in 0..height as usize {
        let source = y * stride;
        let target = y * width as usize * 4;
        let count = width as usize * 4;
        if source + count > mapped.len() {
            return Err(gst::FlowError::Error);
        }
        rgba[target..target + count].copy_from_slice(&mapped[source..source + count]);
    }
    Ok(Frame {
        width,
        height,
        rgba,
        timestamp_us: buffer
            .pts()
            .map(|pts| pts.useconds() as i64)
            .unwrap_or_default(),
    })
}
pub fn video_sink(callback: Arc<dyn Fn(Frame) + Send + Sync>) -> Result<app::AppSink, String> {
    let sink = app::AppSink::builder()
        .caps(
            &gst::Caps::builder("video/x-raw")
                .field("format", "RGBA")
                .build(),
        )
        .max_buffers(2)
        .drop(true)
        .sync(false)
        .build();
    let preroll_callback = callback.clone();
    sink.set_callbacks(
        app::AppSinkCallbacks::builder()
            .new_preroll(move |sink| {
                let sample = sink.pull_preroll().map_err(|_| gst::FlowError::Eos)?;
                preroll_callback(frame_from_sample(&sample)?);
                Ok(gst::FlowSuccess::Ok)
            })
            .new_sample(move |sink| {
                let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                callback(frame_from_sample(&sample)?);
                Ok(gst::FlowSuccess::Ok)
            })
            .build(),
    );
    Ok(sink)
}
pub struct Playback {
    pipeline: gst::Element,
    progress: Mutex<playback_state::Progress>,
    frames: Arc<AtomicU64>,
    opened: Instant,
}

pub struct PlaybackSnapshot {
    pub phase: &'static str,
    pub position: u64,
    pub duration: u64,
    pub error: Option<String>,
    pub ended: bool,
}
impl Playback {
    pub fn open(
        path: &Path,
        synthetic_output: bool,
        callback: Arc<dyn Fn(Frame) + Send + Sync>,
    ) -> Result<Self, String> {
        Self::open_with_output(path, synthetic_output, None, callback)
    }
    pub fn open_with_output(
        path: &Path,
        synthetic_output: bool,
        output_device: Option<&str>,
        callback: Arc<dyn Fn(Frame) + Send + Sync>,
    ) -> Result<Self, String> {
        initialize()?;
        let audio = if synthetic_output {
            element("fakesink")?
        } else {
            super::audio::device_element("output", output_device)?
        };
        audio.set_property("sync", true);
        crate::diagnostics::record(
            "media_output",
            &[(
                "selection",
                crate::diagnostics::Value::Code(if synthetic_output {
                    "synthetic"
                } else if output_device.is_some_and(|id| !id.is_empty()) {
                    "selected"
                } else {
                    "system_default"
                }),
            )],
        );
        Self::open_with_sink(path, audio, callback)
    }
    fn open_with_sink(
        path: &Path,
        audio: gst::Element,
        callback: Arc<dyn Fn(Frame) + Send + Sync>,
    ) -> Result<Self, String> {
        initialize()?;
        let pipeline = element("playbin3")?;
        let url = url::Url::from_file_path(path).map_err(|_| "Invalid media file path")?;
        let frames = Arc::new(AtomicU64::new(0));
        let observed = frames.clone();
        let sink = video_sink(Arc::new(move |frame| {
            observed.fetch_add(1, Ordering::Relaxed);
            callback(frame);
        }))?;
        sink.set_property("sync", true);
        // Only verified local files reach this player. There is no network
        // buffering controller or subtitle UI here; do not request those streams.
        pipeline.set_property_from_str(
            "flags",
            "video+audio+soft-volume+deinterlace+soft-colorbalance",
        );
        pipeline.set_property("uri", url.as_str());
        pipeline.set_property("video-sink", sink.upcast::<gst::Element>());
        pipeline.set_property("audio-sink", audio);
        pipeline
            .downcast_ref::<gst::Bin>()
            .ok_or("Invalid native player")?
            .connect_deep_element_added(|_, _, element| {
                if let Some(factory) = element.factory()
                    && let Some(class) = factory.metadata("klass")
                    && class.split('/').any(|part| part == "Decoder")
                {
                    let name = factory.name();
                    let backend = if name.starts_with("avdec_") {
                        "ffmpeg"
                    } else if name.starts_with("d3d12") {
                        "d3d12"
                    } else if name.starts_with("d3d11") {
                        "d3d11"
                    } else if name.starts_with("va") {
                        "va"
                    } else if name.starts_with("nv") {
                        "nv"
                    } else if name == "openh264dec" {
                        "openh264"
                    } else {
                        "other"
                    };
                    crate::diagnostics::record(
                        "media_decoder",
                        &[
                            ("backend", crate::diagnostics::Value::Code(backend)),
                            (
                                "kind",
                                crate::diagnostics::Value::Code(if class.contains("Video") {
                                    "video"
                                } else if class.contains("Audio") {
                                    "audio"
                                } else {
                                    "other"
                                }),
                            ),
                        ],
                    );
                }
            });
        let opened = Instant::now();
        let player = Self {
            pipeline,
            frames,
            opened,
            progress: Mutex::new(playback_state::Progress::new(opened)),
        };
        player
            .pipeline
            .set_state(gst::State::Paused)
            .map_err(|_| "Could not open media")?;
        Ok(player)
    }
    pub fn play(&self) -> Result<(), String> {
        // Drain the previous stream's EOS before a replay/seek resets the guard.
        let observed = self.snapshot();
        if let Some(error) = observed.error {
            return Err(error);
        }
        let duration = self.duration();
        if observed.ended || (duration > 0 && self.position() >= duration) {
            self.seek(0)?;
        }
        self.pipeline
            .set_state(gst::State::Playing)
            .map_err(|_| "Playback could not start".to_owned())?;
        self.progress
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .request(true, self.position(), Instant::now());
        Ok(())
    }
    pub fn pause(&self) -> Result<(), String> {
        self.pipeline
            .set_state(gst::State::Paused)
            .map_err(|_| "Playback could not pause".to_owned())?;
        self.progress
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .request(false, self.position(), Instant::now());
        Ok(())
    }
    pub fn seek(&self, milliseconds: u64) -> Result<(), String> {
        self.pipeline
            .seek_simple(
                gst::SeekFlags::FLUSH | gst::SeekFlags::ACCURATE,
                gst::ClockTime::from_mseconds(milliseconds),
            )
            .map_err(|_| "This media cannot seek".to_owned())?;
        self.progress
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .reset(milliseconds, Instant::now());
        Ok(())
    }
    pub fn volume(&self, value: f64) {
        if value.is_finite() {
            self.pipeline.set_property("volume", value.clamp(0., 1.));
        }
    }
    pub fn volume_value(&self) -> f64 {
        self.pipeline.property("volume")
    }
    pub fn ready(&self) -> bool {
        matches!(
            self.pipeline.current_state(),
            gst::State::Paused | gst::State::Playing
        )
    }
    pub fn transitioning(&self) -> bool {
        self.pipeline.pending_state() != gst::State::VoidPending
    }
    pub fn playing(&self) -> bool {
        let duration = self.duration();
        self.pipeline.current_state() == gst::State::Playing
            && !(duration > 0 && self.position() >= duration)
    }
    pub fn position(&self) -> u64 {
        self.pipeline
            .query_position::<gst::ClockTime>()
            .map(|v| v.mseconds())
            .unwrap_or(0)
    }
    pub fn duration(&self) -> u64 {
        self.pipeline
            .query_duration::<gst::ClockTime>()
            .map(|v| v.mseconds())
            .unwrap_or(0)
    }
    pub fn error(&self) -> Option<String> {
        self.snapshot().error
    }
    pub fn snapshot(&self) -> PlaybackSnapshot {
        let position = self.position();
        let duration = self.duration();
        let mut progress = self.progress.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(bus) = self.pipeline.bus() {
            // Bounded work on the controller tick. Never copy SDK messages,
            // private file paths, stream tags or device identifiers into logs.
            for message in bus.iter().take(256) {
                match message.view() {
                    gst::MessageView::Error(error) => {
                        if progress.fault.is_none() {
                            progress.fault = Some(playback_error(&error.error()));
                        }
                    }
                    gst::MessageView::Eos(_) => progress.eos = true,
                    gst::MessageView::Warning(_) => {
                        crate::diagnostics::record("media_native_warning", &[])
                    }
                    gst::MessageView::Element(element)
                        if element
                            .structure()
                            .is_some_and(|s| s.name() == "missing-plugin") =>
                    {
                        crate::diagnostics::record("media_missing_optional_plugin", &[]);
                    }
                    _ => {}
                }
            }
        }
        // EOS is a native bus event. A position query can still show the old
        // end while a seek is pending, and duration metadata can be inaccurate.
        let phase = progress.phase(
            Instant::now(),
            self.ready(),
            self.playing(),
            self.transitioning(),
            position,
        );
        let changed = progress.last_phase != phase;
        if changed {
            crate::diagnostics::record(
                "media_native_state",
                &[
                    ("phase", crate::diagnostics::Value::Code(phase)),
                    (
                        "state",
                        crate::diagnostics::Value::Code(state_code(self.pipeline.current_state())),
                    ),
                    (
                        "pending",
                        crate::diagnostics::Value::Code(state_code(self.pipeline.pending_state())),
                    ),
                    ("position_ms", crate::diagnostics::Value::Count(position)),
                    (
                        "frames",
                        crate::diagnostics::Value::Count(self.frames.load(Ordering::Relaxed)),
                    ),
                    (
                        "elapsed_ms",
                        crate::diagnostics::Value::Count(self.opened.elapsed().as_millis() as u64),
                    ),
                ],
            );
            progress.last_phase = phase;
        }
        let snapshot = PlaybackSnapshot {
            phase,
            position,
            duration,
            error: progress.fault.clone(),
            ended: progress.eos,
        };
        drop(progress);
        if changed && phase == "error" {
            let _ = self.pipeline.set_state(gst::State::Null);
        }
        snapshot
    }
}

fn state_code(state: gst::State) -> &'static str {
    match state {
        gst::State::Null => "null",
        gst::State::Ready => "ready",
        gst::State::Paused => "paused",
        gst::State::Playing => "playing",
        _ => "none",
    }
}

fn playback_error(error: &gst::glib::Error) -> String {
    let (category, message) = if error.matches(gst::CoreError::MissingPlugin)
        || error.matches(gst::StreamError::CodecNotFound)
    {
        (
            "missing_decoder",
            "A decoder for this video or audio is missing. Install the current OrbitChat package; on Arch ensure gst-libav is installed.",
        )
    } else if error.matches(gst::StreamError::Decode)
        || error.matches(gst::StreamError::Demux)
        || error.matches(gst::StreamError::Format)
        || error.matches(gst::StreamError::TypeNotFound)
    {
        (
            "decode_failure",
            "The media stream could not be decoded. The file may be incomplete, damaged or use an unsupported format.",
        )
    } else if error.matches(gst::ResourceError::NotFound)
        || error.matches(gst::ResourceError::Read)
        || error.matches(gst::ResourceError::OpenRead)
    {
        (
            "read_failure",
            "The staged media file cannot be read. Close the preview and open the attachment again.",
        )
    } else if error.matches(gst::ResourceError::Settings) {
        (
            "device_failure",
            "The playback device could not accept this stream. Check your output device and permissions.",
        )
    } else {
        (
            "playback_failure",
            "Media playback failed. Check the selected output device or try opening the attachment again.",
        )
    };
    crate::diagnostics::record(
        "media_playback_error",
        &[("category", crate::diagnostics::Value::Code(category))],
    );
    message.into()
}
impl Drop for Playback {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gst::State::Null);
    }
}

/// Decode a bounded poster from paused preroll with an explicit fake audio sink.
/// Preview loading never starts a clock, opens an output device or changes the
/// active player.
pub fn video_thumbnail(
    path: &Path,
    cancel: &tokio_util::sync::CancellationToken,
) -> Result<Frame, String> {
    if cancel.is_cancelled() {
        return Err("Video preview cancelled".into());
    }
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    let player = Playback::open(
        path,
        true,
        Arc::new(move |frame| {
            let _ = sender.try_send(frame);
        }),
    )?;
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        if cancel.is_cancelled() {
            return Err("Video preview cancelled".into());
        }
        if let Some(error) = player.error() {
            return Err(error);
        }
        if std::time::Instant::now() >= deadline {
            return Err("Video preview unavailable".into());
        }
        if let Ok(frame) = receiver.recv_timeout(Duration::from_millis(50)) {
            let rgba = image::RgbaImage::from_raw(frame.width, frame.height, frame.rgba)
                .ok_or("Invalid video preview")?;
            let poster = image::DynamicImage::ImageRgba8(rgba)
                .thumbnail(320, 180)
                .into_rgba8();
            return Ok(Frame {
                width: poster.width(),
                height: poster.height(),
                rgba: poster.into_raw(),
                timestamp_us: frame.timestamp_us,
            });
        }
    }
}

pub struct Recording {
    pipeline: gst::Pipeline,
    path: PathBuf,
    finished: bool,
}
pub struct RecordedFile {
    pub path: PathBuf,
    pub bytes: u64,
    pub checksum: String,
    pub content_type: String,
}
impl Recording {
    pub fn start(path: PathBuf, synthetic: bool, device: Option<&str>) -> Result<Self, String> {
        initialize()?;
        let pipeline = gst::Pipeline::new();
        let source = if synthetic {
            element("audiotestsrc")?
        } else {
            super::audio::device_element("input", device)?
        };
        if synthetic {
            source.set_property("num-buffers", 50i32);
            source.set_property("freq", 440.0f64);
            source.set_property("volume", 0.2f64);
        }
        let convert = element("audioconvert")?;
        let resample = element("audioresample")?;
        let filter = element("capsfilter")?;
        filter.set_property(
            "caps",
            gst::Caps::builder("audio/x-raw")
                .field("rate", 48000i32)
                .field("channels", 1i32)
                .build(),
        );
        let encoder = element("opusenc")?;
        encoder.set_property("bitrate", 64000i32);
        let mux = element("oggmux")?;
        let output = element("filesink")?;
        output.set_property("location", path.to_string_lossy().as_ref());
        let elements = [
            &source, &convert, &resample, &filter, &encoder, &mux, &output,
        ];
        pipeline
            .add_many(elements)
            .map_err(|_| "Could not construct recording")?;
        gst::Element::link_many(elements).map_err(|_| "Could not link recording")?;
        pipeline
            .set_state(gst::State::Playing)
            .map_err(|_| "Recording could not start")?;
        Ok(Self {
            pipeline,
            path,
            finished: false,
        })
    }
    pub fn finalize(mut self, synthetic: bool) -> Result<RecordedFile, String> {
        if !synthetic {
            self.pipeline.send_event(gst::event::Eos::new());
        }
        let bus = self.pipeline.bus().ok_or("Recording bus unavailable")?;
        let message = bus
            .timed_pop_filtered(
                gst::ClockTime::from_seconds(10),
                &[gst::MessageType::Eos, gst::MessageType::Error],
            )
            .ok_or("Recording finalization timed out")?;
        if matches!(message.view(), gst::MessageView::Error(_)) {
            return Err("Recording failed before finalization".into());
        }
        self.pipeline
            .set_state(gst::State::Null)
            .map_err(|_| "Could not release recording")?;
        self.finished = true;
        let data = std::fs::read(&self.path).map_err(|_| "Could not read finalized recording")?;
        if data.len() < 128 || !data.starts_with(b"OggS") {
            return Err("Final recording is not valid Ogg".into());
        }
        use sha2::{Digest, Sha256};
        Ok(RecordedFile {
            path: self.path.clone(),
            bytes: data.len() as u64,
            checksum: format!("{:x}", Sha256::digest(&data)),
            content_type: "audio/ogg".into(),
        })
    }
}
impl Drop for Recording {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gst::State::Null);
        if !self.finished {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

pub struct Capture {
    pipeline: gst::Pipeline,
}
impl Capture {
    pub fn error(&self) -> Option<String> {
        self.pipeline
            .bus()?
            .pop_filtered(&[gst::MessageType::Error])
            .map(|_| "Camera permission, device or capture failed".into())
    }
    pub fn camera(
        synthetic: bool,
        device: Option<&str>,
        callback: Arc<dyn Fn(Frame) + Send + Sync>,
    ) -> Result<Self, String> {
        Self::camera_with_profile(
            synthetic,
            device,
            super::video::VideoProfile::camera("360p")?,
            callback,
        )
    }
    pub fn camera_with_profile(
        synthetic: bool,
        device: Option<&str>,
        profile: super::video::VideoProfile,
        callback: Arc<dyn Fn(Frame) + Send + Sync>,
    ) -> Result<Self, String> {
        initialize()?;
        let pipeline = gst::Pipeline::new();
        let source = if synthetic {
            element("videotestsrc")?
        } else {
            super::audio::device_element("camera", device)?
        };
        if synthetic {
            source.set_property("is-live", true);
        }
        let convert = element("videoconvert")?;
        let scale = element("videoscale")?;
        let rate = element("videorate")?;
        rate.set_property("drop-only", true);
        let filter = element("capsfilter")?;
        filter.set_property(
            "caps",
            gst::Caps::builder("video/x-raw")
                .field("format", "RGBA")
                .field("width", profile.width as i32)
                .field("height", profile.height as i32)
                .field("framerate", gst::Fraction::new(profile.fps as i32, 1))
                .build(),
        );
        let sink = video_sink(callback)?;
        let elements = [
            &source,
            &convert,
            &scale,
            &rate,
            &filter,
            sink.upcast_ref::<gst::Element>(),
        ];
        pipeline
            .add_many(elements)
            .map_err(|_| "Could not create camera capture")?;
        gst::Element::link_many(elements).map_err(|_| "Could not link camera capture")?;
        if pipeline.set_state(gst::State::Playing).is_err() {
            let _ = pipeline.set_state(gst::State::Null);
            return Err("Camera capture failed".into());
        }
        Ok(Self { pipeline })
    }
}
impl Drop for Capture {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gst::State::Null);
    }
}

pub fn verify_synthetic() -> Result<(), String> {
    let directory =
        tempfile::tempdir().map_err(|_| "Could not create synthetic media directory")?;
    let record =
        Recording::start(directory.path().join("synthetic.ogg"), true, None)?.finalize(true)?;
    if record.bytes <= 128 || record.checksum.len() != 64 {
        return Err("Final audio metadata is invalid".into());
    }
    let player = Playback::open(&record.path, true, Arc::new(|_| {}))?;
    player.play()?;
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while player.duration() == 0 && std::time::Instant::now() < deadline {
        if let Some(error) = player.error() {
            return Err(error);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    if player.duration() == 0 {
        return Err("Actual audio engine reported no duration".into());
    }
    player.seek(player.duration() / 2)?;
    player.volume(0.25);
    player.pause()?;
    let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let frames = count.clone();
    let capture = Capture::camera(
        true,
        None,
        Arc::new(move |frame| {
            if frame.validate() {
                frames.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }
        }),
    )?;
    std::thread::sleep(Duration::from_millis(400));
    drop(capture);
    if count.load(std::sync::atomic::Ordering::SeqCst) < 2 {
        return Err("Synthetic video produced no changing stream".into());
    }
    let meter = MicTest::start(true, None, None)?;
    std::thread::sleep(Duration::from_millis(150));
    if meter.level() <= 0.01 {
        return Err("Synthetic local microphone path produced no PCM signal".into());
    }
    drop(meter);
    let video_path = directory.path().join("synthetic.webm");
    synthetic_video(&video_path)?;
    verify_video_playback(&video_path)?;
    let h264_path = directory.path().join("synthetic-h264.mp4");
    synthetic_h264_video(&h264_path)?;
    verify_video_playback(&h264_path)?;
    println!(
        "PASS: finalized native Ogg/Opus bytes/hash, real duration/seek/volume/pause, synthetic VP8/H.264 RGBA video and cleanup"
    );
    Ok(())
}

pub fn synthetic_video(path: &Path) -> Result<(), String> {
    synthetic_video_dimensions(path, 320, 180)
}
fn synthetic_video_dimensions(path: &Path, width: u32, height: u32) -> Result<(), String> {
    synthetic_video_codec(path, width, height, false)
}

pub fn synthetic_h264_video(path: &Path) -> Result<(), String> {
    synthetic_video_codec(path, 320, 180, true)
}

fn synthetic_video_codec(path: &Path, width: u32, height: u32, h264: bool) -> Result<(), String> {
    if !(16..=1920).contains(&width)
        || !(16..=1920).contains(&height)
        || !width.is_multiple_of(2)
        || !height.is_multiple_of(2)
    {
        return Err("Synthetic video dimensions must be bounded even values".into());
    }
    initialize()?;
    let format = if h264 {
        format!(
            "videotestsrc num-buffers=45 ! video/x-raw,width={width},height={height},framerate=30/1 ! videoconvert ! video/x-raw,format=I420 ! openh264enc ! h264parse ! mp4mux ! filesink name=output"
        )
    } else if path.extension().and_then(|value| value.to_str()) == Some("mp4") {
        format!(
            "videotestsrc num-buffers=45 ! video/x-raw,width={width},height={height},framerate=30/1 ! videoconvert ! video/x-raw,format=I420 ! vp9enc deadline=1 ! vp9parse ! mp4mux ! filesink name=output"
        )
    } else {
        format!(
            "videotestsrc num-buffers=45 ! video/x-raw,width={width},height={height},framerate=30/1 ! videoconvert ! vp8enc deadline=1 ! webmmux ! filesink name=output"
        )
    };
    let pipeline = gst::parse::launch(&format)
        .map_err(|_| "Synthetic video encoder unavailable")?
        .downcast::<gst::Pipeline>()
        .map_err(|_| "Synthetic video pipeline failed")?;
    pipeline
        .by_name("output")
        .ok_or("Synthetic file sink missing")?
        .set_property("location", path.to_string_lossy().as_ref());
    let result = (|| {
        pipeline
            .set_state(gst::State::Playing)
            .map_err(|_| "Synthetic encode failed")?;
        let message = pipeline
            .bus()
            .ok_or("Synthetic bus missing")?
            .timed_pop_filtered(
                gst::ClockTime::from_seconds(10),
                &[gst::MessageType::Eos, gst::MessageType::Error],
            )
            .ok_or("Synthetic video encode timed out")?;
        if let gst::MessageView::Error(error) = message.view() {
            return Err(format!("Synthetic video encode failed: {}", error.error()));
        }
        Ok(())
    })();
    let _ = pipeline.set_state(gst::State::Null);
    result
}
pub fn verify_video_playback(path: &Path) -> Result<(), String> {
    let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let frames = count.clone();
    let player = Playback::open(
        path,
        true,
        Arc::new(move |frame| {
            if frame.validate() {
                frames.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
        }),
    )?;
    player.play()?;
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while (count.load(std::sync::atomic::Ordering::Relaxed) < 2 || player.duration() == 0)
        && std::time::Instant::now() < deadline
    {
        if let Some(error) = player.error() {
            return Err(error);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    if player.duration() == 0 || count.load(std::sync::atomic::Ordering::Relaxed) < 2 {
        return Err("Native decoder did not produce actual video frames and duration".into());
    }
    player.seek(player.duration() / 2)?;
    player.volume(0.25);
    player.pause()?;
    Ok(())
}

/// User-triggered local monitor. The synthetic verification uses fakesink and no OS devices.
pub struct MicTest {
    pipeline: gst::Pipeline,
    input_gain: gst::Element,
    output_gain: gst::Element,
    level: Arc<std::sync::atomic::AtomicU32>,
    cancel: Option<tokio_util::sync::CancellationToken>,
    stop_task: Option<tokio::task::JoinHandle<()>>,
    transition: Arc<std::sync::Mutex<()>>,
    noise_suppression: Arc<std::sync::atomic::AtomicBool>,
}
impl MicTest {
    pub fn start(
        synthetic: bool,
        input: Option<&str>,
        output: Option<&str>,
    ) -> Result<Self, String> {
        Self::start_with_volumes(synthetic, input, output, 1.0, 1.0)
    }
    pub fn start_with_volumes(
        synthetic: bool,
        input: Option<&str>,
        output: Option<&str>,
        input_volume: f32,
        output_volume: f32,
    ) -> Result<Self, String> {
        Self::start_inner(
            synthetic,
            input,
            output,
            input_volume,
            output_volume,
            None,
            false,
        )
    }
    pub fn start_cancellable(
        synthetic: bool,
        input: Option<&str>,
        output: Option<&str>,
        input_volume: f32,
        output_volume: f32,
        cancel: tokio_util::sync::CancellationToken,
    ) -> Result<Self, String> {
        Self::start_inner(
            synthetic,
            input,
            output,
            input_volume,
            output_volume,
            Some(cancel),
            false,
        )
    }
    pub fn start_cancellable_with_noise(
        synthetic: bool,
        input: Option<&str>,
        output: Option<&str>,
        input_volume: f32,
        output_volume: f32,
        cancel: tokio_util::sync::CancellationToken,
        noise_suppression: bool,
    ) -> Result<Self, String> {
        Self::start_inner(
            synthetic,
            input,
            output,
            input_volume,
            output_volume,
            Some(cancel),
            noise_suppression,
        )
    }
    fn start_inner(
        synthetic: bool,
        input: Option<&str>,
        output: Option<&str>,
        input_volume: f32,
        output_volume: f32,
        cancel: Option<tokio_util::sync::CancellationToken>,
        noise_suppression: bool,
    ) -> Result<Self, String> {
        if cancel.as_ref().is_some_and(|cancel| cancel.is_cancelled()) {
            return Err("Microphone test cancelled".into());
        }
        if ![input_volume, output_volume]
            .iter()
            .all(|value| value.is_finite() && (0.0..=1.0).contains(value))
        {
            return Err("Invalid microphone test volume".into());
        }
        initialize()?;
        let source = if synthetic {
            element("audiotestsrc")?
        } else {
            super::audio::device_element("input", input)?
        };
        if synthetic {
            source.set_property("is-live", true);
            source.set_property("volume", 0.1f64);
            source.set_property("samplesperbuffer", 480i32);
        }
        let sink = if synthetic {
            element("fakesink")?
        } else {
            super::audio::device_element("output", output)?
        };
        Self::start_pipeline(
            source,
            sink,
            input_volume,
            output_volume,
            cancel,
            noise_suppression,
        )
    }
    fn start_pipeline(
        source: gst::Element,
        sink: gst::Element,
        input_volume: f32,
        output_volume: f32,
        cancel: Option<tokio_util::sync::CancellationToken>,
        noise_suppression: bool,
    ) -> Result<Self, String> {
        // Local monitoring uses the same device periods as a call. Defaults on
        // platform endpoints can otherwise add hundreds of milliseconds here.
        super::audio::configure_latency(&source, 20_000);
        super::audio::configure_latency(&sink, 30_000);
        let pipeline = gst::Pipeline::new();
        let input_gain = element("volume")?;
        let output_gain = element("volume")?;
        input_gain.set_property("volume", f64::from(input_volume));
        output_gain.set_property("volume", f64::from(output_volume));
        let convert = element("audioconvert")?;
        let resample = element("audioresample")?;
        let output_convert = element("audioconvert")?;
        let output_resample = element("audioresample")?;
        let caps = element("capsfilter")?;
        let tee = element("tee")?;
        let output_queue = element("queue")?;
        let meter_queue = element("queue")?;
        for queue in [&output_queue, &meter_queue] {
            queue.set_property("max-size-buffers", 2u32);
            queue.set_property("max-size-bytes", 0u32);
            queue.set_property("max-size-time", 20_000_000u64);
            queue.set_property_from_str("leaky", "downstream");
        }
        let pcm_caps = gst::Caps::builder("audio/x-raw")
            .field("format", "S16LE")
            .field("layout", "interleaved")
            .field("rate", 48000i32)
            .field("channels", 1i32)
            .build();
        caps.set_property("caps", &pcm_caps);
        let processed_source = app::AppSrc::builder()
            .caps(&pcm_caps)
            .is_live(true)
            .format(gst::Format::Time)
            .do_timestamp(false)
            .max_bytes(480 * 2 * 2)
            .max_buffers(2)
            .max_time(gst::ClockTime::from_mseconds(20))
            .block(false)
            .build();
        processed_source.set_leaky_type(app::AppLeakyType::Downstream);
        let capture = app::AppSink::builder()
            .max_buffers(2)
            .drop(true)
            .sync(false)
            .build();
        // The capture callback feeds the second live source. Waiting for this
        // sink's preroll would otherwise leave both output branches waiting for
        // PCM that cannot be produced until capture has reached Playing.
        capture.set_property("async", false);
        let noise_suppression = Arc::new(std::sync::atomic::AtomicBool::new(noise_suppression));
        let setting = noise_suppression.clone();
        let processed = processed_source.clone();
        let processor = std::sync::Mutex::new(super::processing::MonitorProcessor::new(
            setting.load(std::sync::atomic::Ordering::Relaxed),
        ));
        capture.set_callbacks(
            app::AppSinkCallbacks::builder()
                .new_sample(move |sink| {
                    let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                    let raw = sample.buffer().ok_or(gst::FlowError::Error)?;
                    let capture_pts = raw
                        .pts()
                        .or_else(|| processed.current_running_time())
                        .unwrap_or(gst::ClockTime::ZERO)
                        .nseconds();
                    let discontinuity = raw.flags().contains(gst::BufferFlags::DISCONT);
                    let buffer = raw.map_readable().map_err(|_| gst::FlowError::Error)?;
                    if buffer.len() > 96_000 || buffer.len() % 2 != 0 {
                        return Err(gst::FlowError::Error);
                    }
                    let samples: Vec<_> = buffer
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|bytes| i16::from_le_bytes(*bytes))
                        .collect();
                    let mut processor = processor.lock().map_err(|_| gst::FlowError::Error)?;
                    if let Some(packet) = processor
                        .process(
                            &samples,
                            capture_pts,
                            discontinuity,
                            setting.load(std::sync::atomic::Ordering::Relaxed),
                        )
                        .map_err(|_| gst::FlowError::Error)?
                    {
                        // Device packets can contain several DSP frames. Submit
                        // individual 10 ms frames so queue bounds describe time,
                        // and retain the original capture PTS for each frame.
                        let frame_duration = packet.duration_ns / (packet.pcm.len() / 480) as u64;
                        for (index, frame) in packet.pcm.as_chunks::<480>().0.iter().enumerate() {
                            let bytes: Vec<_> = frame
                                .iter()
                                .flat_map(|sample| sample.to_le_bytes())
                                .collect();
                            let mut output = gst::Buffer::from_mut_slice(bytes);
                            let writable = output.get_mut().ok_or(gst::FlowError::Error)?;
                            writable.set_pts(gst::ClockTime::from_nseconds(
                                packet.pts_ns + index as u64 * 10_000_000,
                            ));
                            writable.set_duration(gst::ClockTime::from_nseconds(frame_duration));
                            if packet.discontinuity && index == 0 {
                                writable.set_flags(gst::BufferFlags::DISCONT);
                            }
                            processed.push_buffer(output)?;
                        }
                    }
                    Ok(gst::FlowSuccess::Ok)
                })
                .build(),
        );
        let level = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let value = level.clone();
        let meter = app::AppSink::builder()
            .max_buffers(2)
            .drop(true)
            .sync(false)
            .build();
        meter.set_callbacks(
            app::AppSinkCallbacks::builder()
                .new_sample(move |sink| {
                    let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                    let buffer = sample
                        .buffer()
                        .ok_or(gst::FlowError::Error)?
                        .map_readable()
                        .map_err(|_| gst::FlowError::Error)?;
                    let samples = buffer
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|bytes| i16::from_le_bytes([bytes[0], bytes[1]]) as f64 / 32768.)
                        .collect::<Vec<_>>();
                    let rms = (samples.iter().map(|value| value * value).sum::<f64>()
                        / samples.len().max(1) as f64)
                        .sqrt() as f32;
                    value.store(rms.to_bits(), std::sync::atomic::Ordering::Relaxed);
                    Ok(gst::FlowSuccess::Ok)
                })
                .build(),
        );
        pipeline
            .add_many([
                &source,
                &convert,
                &resample,
                &output_convert,
                &output_resample,
                &caps,
                &input_gain,
                &output_gain,
                &tee,
                &output_queue,
                &meter_queue,
                &sink,
                meter.upcast_ref(),
                capture.upcast_ref(),
                processed_source.upcast_ref(),
            ])
            .map_err(|_| "Could not build local microphone test")?;
        gst::Element::link_many([&source, &convert, &resample, &caps, capture.upcast_ref()])
            .map_err(|_| "Could not link microphone input")?;
        // Both meter and local playback hear the same processed, input-gain PCM.
        // Output format negotiation remains independent of the mono DSP contract.
        gst::Element::link_many([processed_source.upcast_ref(), &input_gain, &tee])
            .map_err(|_| "Could not link microphone processing")?;
        tee.link(&output_queue)
            .map_err(|_| "Could not create local playback branch")?;
        // The meter's mono S16LE/48 kHz contract must not constrain the selected
        // render endpoint, which can require stereo float PCM or another rate.
        gst::Element::link_many([
            &output_queue,
            &output_gain,
            &output_convert,
            &output_resample,
            &sink,
        ])
        .map_err(|_| "Local output is unavailable")?;
        tee.link(&meter_queue)
            .map_err(|_| "Could not create level meter")?;
        meter_queue.link(&meter).map_err(|_| "Level meter failed")?;
        let transition = Arc::new(std::sync::Mutex::new(()));
        let stop_task = if let Some(cancel) = cancel.clone() {
            let runtime = tokio::runtime::Handle::try_current()
                .map_err(|_| "Microphone cancellation runtime unavailable")?;
            let output = pipeline.clone();
            let gate = transition.clone();
            let meter = level.clone();
            Some(runtime.spawn(async move {
                cancel.cancelled().await;
                // This task is independent of the media command processor.
                // Device enumeration or a full action queue cannot delay stop.
                let _ = tokio::task::spawn_blocking(move || {
                    let _guard = gate.lock().unwrap_or_else(|poison| poison.into_inner());
                    let _ = output.set_state(gst::State::Null);
                    meter.store(0, std::sync::atomic::Ordering::Relaxed);
                })
                .await;
            }))
        } else {
            None
        };
        let monitor = Self {
            pipeline,
            level,
            input_gain,
            output_gain,
            cancel,
            stop_task,
            transition,
            noise_suppression,
        };
        {
            let _guard = monitor
                .transition
                .lock()
                .map_err(|_| "Microphone startup unavailable")?;
            // Enumeration can be slow. A close request received during setup
            // must be observed before opening the capture/playback pipeline.
            if monitor
                .cancel
                .as_ref()
                .is_some_and(|cancel| cancel.is_cancelled())
            {
                return Err("Microphone test cancelled".into());
            }
            monitor
                .pipeline
                .set_state(gst::State::Playing)
                .map_err(|_| "Microphone permission or local output failed")?;
            if monitor
                .cancel
                .as_ref()
                .is_some_and(|cancel| cancel.is_cancelled())
            {
                let _ = monitor.pipeline.set_state(gst::State::Null);
                return Err("Microphone test cancelled".into());
            }
        }
        Ok(monitor)
    }
    pub fn noise_suppression(&self, enabled: bool) {
        self.noise_suppression
            .store(enabled, std::sync::atomic::Ordering::Relaxed);
    }
    pub fn volumes(&self, input: f32, output: f32) {
        self.input_gain
            .set_property("volume", f64::from(input.clamp(0.0, 1.0)));
        self.output_gain
            .set_property("volume", f64::from(output.clamp(0.0, 1.0)));
    }
    pub fn error(&self) -> Option<String> {
        self.pipeline
            .bus()?
            .pop_filtered(&[gst::MessageType::Error])
            .map(|_| "Microphone test device or permission failed".into())
    }
    pub fn level(&self) -> f32 {
        f32::from_bits(self.level.load(std::sync::atomic::Ordering::Relaxed))
    }
}
impl Drop for MicTest {
    fn drop(&mut self) {
        if let Some(cancel) = &self.cancel {
            cancel.cancel();
        }
        let _guard = self
            .transition
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let _ = self.pipeline.set_state(gst::State::Null);
        if let Some(task) = self.stop_task.take() {
            task.abort();
        }
    }
}

pub fn notification() -> Result<(), String> {
    notification_with_output(false, None, 1.)
}
pub fn notification_with_output(
    synthetic_output: bool,
    output_device: Option<&str>,
    volume: f64,
) -> Result<(), String> {
    initialize()?;
    if !volume.is_finite() || volume <= 0. {
        return Ok(());
    }
    let output = if synthetic_output {
        element("fakesink")?
    } else {
        super::audio::device_element("output", output_device)?
    };
    output.set_property("sync", true);
    run_notification(&notification_with_sink(output, volume)?)
}
#[cfg(test)]
fn notification_pipeline(output: &str) -> Result<gst::Element, String> {
    initialize()?;
    let sink = gst::parse::bin_from_description(output, true)
        .map_err(|_| "Notification output is unavailable")?;
    notification_with_sink(sink.upcast(), 1.)
}
fn notification_with_sink(output: gst::Element, volume: f64) -> Result<gst::Element, String> {
    use std::sync::atomic::AtomicBool;
    let pipeline = gst::Pipeline::new();
    let source = app::AppSrc::builder()
        .caps(&gst::Caps::builder("audio/x-wav").build())
        .format(gst::Format::Bytes)
        .build();
    let parser = element("wavparse")?;
    let convert = element("audioconvert")?;
    let resample = element("audioresample")?;
    let caps = element("capsfilter")?;
    caps.set_property(
        "caps",
        gst::Caps::builder("audio/x-raw")
            .field("format", "F32LE")
            .field("rate", 48_000i32)
            .field("channels", 1i32)
            .build(),
    );
    let gain = element("volume")?;
    gain.set_property("volume", volume.clamp(0., 1.));
    pipeline
        .add_many([
            source.upcast_ref(),
            &parser,
            &convert,
            &resample,
            &caps,
            &gain,
            &output,
        ])
        .map_err(|_| "Notification audio is unavailable")?;
    gst::Element::link_many([
        source.upcast_ref(),
        &parser,
        &convert,
        &resample,
        &caps,
        &gain,
        &output,
    ])
    .map_err(|_| "Notification audio is unavailable")?;
    let sent = AtomicBool::new(false);
    source.set_callbacks(
        app::AppSrcCallbacks::builder()
            .need_data(move |source, _| {
                if !sent.swap(true, Ordering::SeqCst) {
                    let _ = source
                        .push_buffer(gst::Buffer::from_slice(super::sounds::NOTIFICATION_WAV));
                    let _ = source.end_of_stream();
                }
            })
            .build(),
    );
    Ok(pipeline.upcast())
}
fn run_notification(pipeline: &gst::Element) -> Result<(), String> {
    let result = (|| {
        pipeline
            .set_state(gst::State::Playing)
            .map_err(|_| "Notification could not start")?;
        let message = pipeline
            .bus()
            .ok_or("Notification bus unavailable")?
            .timed_pop_filtered(
                gst::ClockTime::from_seconds(3),
                &[gst::MessageType::Eos, gst::MessageType::Error],
            )
            .ok_or("Notification timed out")?;
        if matches!(message.view(), gst::MessageView::Error(_)) {
            return Err("Notification output failed".into());
        }
        Ok(())
    })();
    let _ = pipeline.set_state(gst::State::Null);
    result
}
