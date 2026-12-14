//! Local attachment previews. FFmpeg decodes pixels; Slint displays them inside
//! the app. ffplay runs audio-only, with no external player window.
use crate::{AppWindow, ChatAudio};
use slint::{ComponentHandle, Model};
#[cfg(test)]
use slint::{ModelRc, VecModel};
use std::{
    cell::{Cell, RefCell},
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    rc::Rc,
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc, Arc,
    },
    time::{Duration, Instant},
};

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
const FRAME_BYTES: usize = WIDTH as usize * HEIGHT as usize * 4;

pub fn kind(path: &Path) -> &'static str {
    screenshare::media_types::path(path)
}

fn decoder(path: &Path, position: f32) -> Command {
    let mut cmd = crate::process::local_media_command("ffmpeg");
    cmd.args([
        "-v",
        "error",
        "-nostdin",
        "-threads",
        "1",
        "-ss",
        &position.to_string(),
    ]);
    cmd.arg("-i").arg(path).args([
        "-an",
        "-vf",
        "fps=20,scale=1280:720:force_original_aspect_ratio=decrease:flags=lanczos,pad=1280:720:(ow-iw)/2:(oh-ih)/2",
        "-pix_fmt",
        "rgba",
        "-threads",
        "1",
        "-f",
        "rawvideo",
    ]);
    cmd.stdin(Stdio::null()).stderr(Stdio::null());
    cmd
}

fn preview(path: &Path) -> Result<Vec<u8>, String> {
    if !path.is_file() && !crate::process::is_ram_playback(&path.to_string_lossy()) {
        return Err("This file is no longer available.".into());
    }
    preview_cancel(path, &AtomicBool::new(false))
}
fn preview_cancel(path: &Path, cancel: &AtomicBool) -> Result<Vec<u8>, String> {
    let mut cmd = decoder(path, 0.0);
    cmd.args(["-frames:v", "1", "pipe:1"]);
    let bytes = crate::process::run_preview(&mut cmd, Duration::from_secs(8), cancel, FRAME_BYTES)?;
    if bytes.len() != FRAME_BYTES {
        return Err("Invalid preview frame".into());
    }
    Ok(bytes)
}

fn media_prepare(cmd: &mut Command, path: &Path, timeout: Duration, cancel: &AtomicBool, limit: usize) -> Result<Vec<u8>, String> {
    if crate::process::is_ram_playback(&path.to_string_lossy()) {
        crate::process::run_ram_preview(cmd, timeout, cancel, limit)
    } else {
        crate::process::run_preview(cmd, timeout, cancel, limit)
    }
}

#[derive(Debug)]
struct Info {
    duration: f32,
    audio: bool,
    fps: f32,
}
#[cfg(test)]
fn probe(path: &Path) -> Result<Info, String> {
    probe_cancel(path, &AtomicBool::new(false))
}
fn probe_cancel(path: &Path, cancel: &AtomicBool) -> Result<Info, String> {
    if !path.is_file() && !crate::process::is_ram_playback(&path.to_string_lossy()) {
        return Err("This file is no longer available.".into());
    }
    let mut cmd = crate::process::playback_command("ffprobe", path);
    cmd.args([
        "-v",
        "error",
        "-show_entries",
        "format=duration:stream=codec_type,avg_frame_rate",
        "-of",
        "json",
    ])
    .arg(path);
    let bytes = media_prepare(&mut cmd, path, Duration::from_secs(30), cancel, 1024 * 1024)?;
    let json: serde_json::Value = serde_json::from_slice(&bytes)
        .map_err(|_| "Could not read media information.".to_string())?;
    let duration = json["format"]["duration"]
        .as_str()
        .and_then(|s| s.parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v > 0.0)
        .or_else(||crate::process::is_ram_playback(&path.to_string_lossy()).then_some(0.0))
        .ok_or("Could not read the media duration.")?;
    let audio = json["streams"]
        .as_array()
        .is_some_and(|streams| streams.iter().any(|s| s["codec_type"] == "audio"));
    let fps = json["streams"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|s| s["codec_type"] == "video")
        .and_then(|s| s["avg_frame_rate"].as_str())
        .and_then(|s| s.split_once('/'))
        .and_then(|(a, b)| Some(a.parse::<f32>().ok()? / b.parse::<f32>().ok()?))
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(30.0);
    Ok(Info {
        duration,
        audio,
        fps,
    })
}

#[cfg(all(test, feature = "synthetic-media-tests"))]
fn image(bytes: &[u8]) -> slint::Image {
    slint::Image::from_rgba8(
        slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(bytes, WIDTH, HEIGHT),
    )
}
fn time(seconds: f32) -> String {
    let seconds = seconds.max(0.0) as u64;
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

struct StillFrame {
    width: u32,
    height: u32,
    bytes: Vec<u8>,
}
impl StillFrame {
    fn image(&self) -> slint::Image {
        slint::Image::from_rgba8(
            slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                &self.bytes,
                self.width,
                self.height,
            ),
        )
    }
}
fn still_original(path: &Path) -> Result<StillFrame, String> {
    let pixels = screenshare::media_types::original_image(path)?;
    Ok(StillFrame {
        width: pixels.width(),
        height: pixels.height(),
        bytes: pixels.into_raw(),
    })
}
fn still_preview(path: &Path) -> Result<StillFrame, String> {
    let pixels =
        screenshare::media_types::thumbnail_image(path, screenshare::thumbnail::DESKTOP_SCRATCH)?;
    Ok(StillFrame {
        width: pixels.width(),
        height: pixels.height(),
        bytes: pixels.into_raw(),
    })
}
fn original_decoder(path: &Path, position: f32) -> Command {
    let mut cmd = crate::process::playback_command("ffmpeg", path);
    cmd.args([
        "-v",
        "error",
        "-nostdin",
        "-threads",
        "2",
        "-ss",
        &position.to_string(),
    ])
    .arg("-i")
    .arg(path)
    .args(["-an", "-pix_fmt", "rgba", "-threads", "2", "-f", "rawvideo"]);
    cmd.stdin(Stdio::null()).stderr(Stdio::null());
    cmd
}
fn playback_decoder(path: &Path, position: f32, fps: f32) -> Command {
    let mut command = original_decoder(path, position);
    // Raw pixels carry no timestamps. Normalize VFR input to the same cadence
    // used by the presentation clock, rather than assuming uniform input PTS.
    command.args(["-vf", &format!("fps={fps}")]);
    command
}
pub(crate) fn browse_thumbnail(
    path: &Path,
    kind: &str,
) -> Result<slint::SharedPixelBuffer<slint::Rgba8Pixel>, String> {
    if kind == "video" {
        let frame = thumbnail(path, &AtomicBool::new(false))?;
        return Ok(slint::SharedPixelBuffer::clone_from_slice(&frame.bytes, frame.width, frame.height));
    }
    let still = (kind == "image")
        .then(|| screenshare::media_types::original_image(path).ok())
        .flatten();
    let pixels = match still {
        Some(pixels) => pixels,
        None => {
            let mut cmd = decoder(path, 0.0);
            cmd.args(["-frames:v", "1", "pipe:1"]);
            let bytes = media_prepare(
                &mut cmd,
                path,
                Duration::from_secs(8),
                &AtomicBool::new(false),
                FRAME_BYTES,
            )?;
            if bytes.len() != FRAME_BYTES {
                return Err("Invalid preview frame".into());
            }
            image::RgbaImage::from_raw(WIDTH, HEIGHT, bytes).ok_or("Invalid video preview")?
        }
    };
    let pixels = image::DynamicImage::ImageRgba8(pixels)
        .thumbnail(200, 124)
        .into_rgba8();
    Ok(slint::SharedPixelBuffer::clone_from_slice(
        pixels.as_raw(),
        pixels.width(),
        pixels.height(),
    ))
}
#[cfg(test)]
fn original_frame(path: &Path, position: f32) -> Result<StillFrame, String> {
    original_frame_cancel(path, position, &AtomicBool::new(false))
}
fn original_frame_cancel(
    path: &Path,
    position: f32,
    cancel: &AtomicBool,
) -> Result<StillFrame, String> {
    const ENCODED_LIMIT: usize = 256 * 1024 * 1024;
    let mut cmd = crate::process::playback_command("ffmpeg", path);
    cmd.args([
        "-v",
        "error",
        "-nostdin",
        "-threads",
        "2",
        "-ss",
        &position.to_string(),
    ])
    .arg("-i")
    .arg(path)
    .args([
        "-frames:v",
        "1",
        "-f",
        "image2pipe",
        "-vcodec",
        "png",
        "pipe:1",
    ]);
    let bytes =
        media_prepare(&mut cmd, path, Duration::from_secs(30), cancel, ENCODED_LIMIT)?;
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let pixels = screenshare::media_types::decode_original(reader)?;
    Ok(StillFrame {
        width: pixels.width(),
        height: pixels.height(),
        bytes: pixels.into_raw(),
    })
}

fn thumbnail(path: &Path, cancel: &AtomicBool) -> Result<screenshare::thumbnail::Frame, String> {
    if cancel.load(Ordering::Acquire) {
        return Err("cancelled".into());
    }
    if kind(path) == "image" {
        if let Ok(frame) = still_preview(path) {
            if cancel.load(Ordering::Acquire) {
                return Err("cancelled".into());
            }
            return Ok(screenshare::thumbnail::Frame {
                width: frame.width,
                height: frame.height,
                bytes: frame.bytes,
            });
        }
    }
    let mut cmd = crate::process::playback_command("ffmpeg", path);
    cmd.args([
        "-v",
        "error",
        "-nostdin",
        "-max_alloc",
        "67108864",
        "-max_pixels",
        "16777216",
        "-threads",
        "1",
        "-i",
    ])
    .arg(path)
    .args([
        "-an",
        "-vf",
        "scale=640:640:force_original_aspect_ratio=decrease:flags=lanczos",
        "-frames:v",
        "1",
        "-pix_fmt",
        "rgba",
        "-threads",
        "1",
        "-f",
        "image2pipe",
        "-vcodec",
        "png",
        "pipe:1",
    ]);
    let bytes = media_prepare(
        &mut cmd,
        path,
        Duration::from_secs(8),
        cancel,
        2 * screenshare::thumbnail::FRAME_BYTES,
    )?;
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let pixels = screenshare::media_types::decode_original(reader)?;
    Ok(screenshare::thumbnail::Frame {
        width: pixels.width(),
        height: pixels.height(),
        bytes: pixels.into_raw(),
    })
}
#[path = "media_loader.rs"]
mod loader;

enum Event {
    Loaded(u64, Result<(Info, Option<StillFrame>), String>),
    Frame(u64, Vec<u8>),
}
struct Player {
    loader: Rc<loader::Loader>,
    conversation: String,
    path: PathBuf,
    generation: u64,
    duration: f32,
    offset: f32,
    started: Option<Instant>,
    has_audio: bool,
    width: u32,
    height: u32,
    fps: f32,
    audio: Option<Child>,
    audio_source: Option<Child>,
    gain: Arc<AtomicU32>,
    video: Option<Child>,
    sender: mpsc::SyncSender<Event>,
    played: Arc<std::sync::atomic::AtomicU64>,
    video_drained: Arc<AtomicBool>,
    reader_cancel: Arc<AtomicBool>,
}
fn pump_pcm(
    input: &mut impl Read,
    sink: &mut impl std::io::Write,
    gain: &AtomicU32,
    cancel: &AtomicBool,
    streamed: bool,
    position: impl Fn(u64),
) {
    let mut buffer = [0u8; 3840];
    let mut samples=0u64;
    let mut clock = None;
    loop {
        if cancel.load(Ordering::Acquire){break;}
        let mut filled = 0;
        while filled < buffer.len() {
            match input.read(&mut buffer[filled..]) {
                Ok(0) => break,
                Ok(n) => filled += n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => return,
            }
        }
        if filled < 4 { break; }
        let block = &mut buffer[..filled / 4 * 4];
        let level = gain.load(Ordering::Acquire) as f32 / 100.0;
        for sample in block.chunks_exact_mut(2) {
            let value = i16::from_le_bytes([sample[0], sample[1]]);
            let bytes = ((value as f32 * level).round() as i16).to_le_bytes();
            sample.copy_from_slice(&bytes);
        }
        // Keep a small lead for jitter. Deadlines follow the sample count,
        // so scheduler delays never accumulate across successive writes.
        let start = *clock.get_or_insert_with(Instant::now);
        let queued = samples * 1_000_000 / 48_000;
        if streamed {
            let due = start + Duration::from_micros(queued.saturating_sub(180_000));
            while let Some(delay) = due.checked_duration_since(Instant::now()) {
                if cancel.load(Ordering::Acquire) { return; }
                std::thread::sleep(delay.min(Duration::from_millis(10)));
            }
        }
        if sink.write_all(block).is_err() { break; }
        samples += block.len() as u64 / 4;
        position((start.elapsed().as_micros() as u64).min(queued));
    }
}

impl Player {
    fn position(&self) -> f32 {
        if self.started.is_some() && crate::process::is_ram_playback(&self.path.to_string_lossy()) {
            let played=self.played.load(Ordering::Acquire) as f32 / 1_000_000.0;
            return if self.duration>0.0 {played.min(self.duration)} else {played};
        }
        let position=self.offset
            + self
                .started
                .map(|t| t.elapsed().as_secs_f32())
                .unwrap_or(0.0);
        if self.duration>0.0 {position.min(self.duration)} else {position}
    }
    fn stop(&mut self) {
        self.reader_cancel.store(true,Ordering::Release);
        self.loader.cancel();
        self.offset = self.position();
        self.started = None;
        for child in [&mut self.audio, &mut self.audio_source, &mut self.video] {
            if let Some(mut child) = child.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
        self.generation += 1; // Discard frames queued by the previous decoder.
    }
    fn play(&mut self, volume: f32) -> Result<(), String> {
        self.stop();
        if self.duration>0.0 && self.offset >= self.duration {
            self.offset = 0.0;
        }
        self.gain
            .store(volume.clamp(0.0, 100.0) as u32, Ordering::Release);
        self.played=Arc::new(std::sync::atomic::AtomicU64::new((self.offset*1_000_000.0) as u64));
        self.video_drained=Arc::new(AtomicBool::new(false));
        self.reader_cancel=Arc::new(AtomicBool::new(false));
        if self.has_audio {
            let mut output = crate::process::local_media_command("ffplay")
                .args([
                    "-nodisp",
                    "-autoexit",
                    "-loglevel",
                    "error",
                    "-nostats",
                    "-probesize",
                    "32",
                    "-analyzeduration",
                    "0",
                    "-f",
                    "s16le",
                    "-ar",
                    "48000",
                    "-ch_layout",
                    "stereo",
                    "-i",
                    "pipe:0",
                ])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|_| "Audio playback requires FFplay.")?;
            let source = crate::process::playback_command("ffmpeg", &self.path)
                .args(["-v", "error", "-nostdin", "-ss", &self.offset.to_string()])
                .arg("-i")
                .arg(&self.path)
                .args(["-vn", "-f", "s16le", "-ar", "48000", "-ac", "2", "pipe:1"])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn();
            let mut source = match source {
                Ok(source) => source,
                Err(_) => {
                    let _ = output.kill();
                    let _ = output.wait();
                    return Err("Audio decoding requires FFmpeg.".into());
                }
            };
            let mut input = source.stdout.take().unwrap();
            let mut sink = output.stdin.take().unwrap();
            let gain = self.gain.clone();
            let played=self.played.clone();
            let base=self.offset;
            let audio_only=kind(&self.path)=="audio";
            let streamed=crate::process::is_ram_playback(&self.path.to_string_lossy());
            let cancel=self.reader_cancel.clone();
            std::thread::spawn(move || {
                pump_pcm(&mut input, &mut sink, &gain, &cancel, streamed, |elapsed| {
                    if audio_only {
                        played.store((base * 1_000_000.0) as u64 + elapsed, Ordering::Release);
                    }
                });
            });
            self.audio = Some(output);
            self.audio_source = Some(source);
        }
        if kind(&self.path) == "video" {
            // Pace the decoded frames at 20fps; the pipe applies backpressure.
            let mut cmd = original_decoder(&self.path, self.offset);
            let mut child = match cmd.arg("pipe:1").stdout(Stdio::piped()).spawn() {
                Ok(child) => child,
                Err(_) => {
                    self.stop();
                    return Err("Video playback requires FFmpeg.".into());
                }
            };
            let mut output = child.stdout.take().unwrap();
            let sender = self.sender.clone();
            let generation = self.generation;
            let frame_bytes = self.width as usize * self.height as usize * 4;
            let fps = self.fps;
            let played=self.played.clone();
            let drained=self.video_drained.clone();
            let cancel=self.reader_cancel.clone();
            let base=self.offset;
            std::thread::spawn(move || {
                let mut due = Instant::now();
                let mut count = 0;
                loop {
                    if cancel.load(Ordering::Acquire){break;}
                    let mut frame = vec![0; frame_bytes];
                    if output.read_exact(&mut frame).is_err() {
                        break;
                    }
                    while let Some(delay) = due.checked_duration_since(Instant::now()) {
                        if cancel.load(Ordering::Acquire){return;}
                        std::thread::sleep(delay.min(Duration::from_millis(10)));
                    }
                    played.store(((base+(count+1) as f32/fps)*1_000_000.0) as u64,Ordering::Release);
                    due = (due + Duration::from_secs_f64(1.0 / fps as f64)).max(Instant::now());
                    if matches!(
                        sender.try_send(Event::Frame(generation, frame)),
                        Err(mpsc::TrySendError::Disconnected(_))
                    ) {
                        break;
                    }
                    count += 1;
                }
                drained.store(true,Ordering::Release);
            });
            self.video = Some(child);
        }
        self.started = Some(Instant::now());
        Ok(())
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        self.stop();
    }
}

pub struct Runtime {
    _timer: slint::Timer,
    _thumbnails: crate::chat::thumbnail_ui::Runtime,
    _player: Rc<RefCell<Player>>,
    _fullscreen_previous: Rc<Cell<Option<bool>>>,
    _app: slint::Weak<AppWindow>,
}
impl Drop for Runtime {
    fn drop(&mut self) {
        self._player.borrow_mut().stop();
        self._player.borrow().loader.shutdown();
        if let Some(app) = self._app.upgrade() {
            exit_fullscreen(&app, &self._fullscreen_previous);
        }
    }
}

fn exit_fullscreen(app: &AppWindow, previous: &Cell<Option<bool>>) {
    if let Some(fullscreen) = previous.take() {
        app.window().set_fullscreen(fullscreen);
    }
    app.set_media_fullscreen(false);
    app.global::<ChatAudio>().set_fullscreen(false);
}

// Stream URLs never appear in attachment_path, so no inline card owns their frames.
fn needs_viewer(app: &AppWindow, path: &Path) -> bool {
    let source = path.to_string_lossy();
    (kind(path) == "video" && crate::process::is_ram_playback(&source))
        || app.get_chat_draft_attachments().iter().any(|a| a.path.as_str() == source)
}

pub fn setup(app: &AppWindow) -> Runtime {
    let fullscreen_previous = Rc::new(Cell::new(None));
    let weak = app.as_weak();
    app.global::<ChatAudio>()
        .on_fullscreen_toggled(move |path| {
            if let Some(app) = weak.upgrade() {
                app.invoke_media_fullscreen_toggled(path);
            }
        });
    let previous = fullscreen_previous.clone();
    let weak = app.as_weak();
    app.on_media_fullscreen_toggled(move |path| {
        let Some(app) = weak.upgrade() else { return };
        if app.get_media_fullscreen() {
            exit_fullscreen(&app, &previous);
            return;
        }
        if kind(Path::new(path.as_str())) != "video" {
            return;
        }
        if app.global::<ChatAudio>().get_path() != path || !app.get_media_open() {
            app.invoke_chat_open_media(path);
        }
        previous.set(Some(app.window().is_fullscreen()));
        app.window().set_fullscreen(true);
        app.set_media_fullscreen(true);
        app.global::<ChatAudio>().set_fullscreen(true);
    });
    let weak = app.as_weak();
    app.global::<ChatAudio>().on_open(move |path| {
        if let Some(app) = weak.upgrade() {
            app.invoke_chat_open_media(path);
        }
    });
    let weak = app.as_weak();
    app.global::<ChatAudio>().on_toggle(move || {
        if let Some(app) = weak.upgrade() {
            app.invoke_media_toggle();
        }
    });
    let weak = app.as_weak();
    app.global::<ChatAudio>().on_seek(move |value| {
        if let Some(app) = weak.upgrade() {
            app.invoke_media_seek(value);
        }
    });
    let weak = app.as_weak();
    app.global::<ChatAudio>().on_volume_edited(move || {
        if let Some(app) = weak.upgrade() {
            app.set_media_volume(app.global::<ChatAudio>().get_volume());
            app.invoke_media_volume_edited();
        }
    });
    let (sender, receiver) = mpsc::sync_channel(3);
    let loader = Rc::new(loader::Loader::new(sender.clone()));
    let player = Rc::new(RefCell::new(Player {
        loader,
        conversation: String::new(),
        path: PathBuf::new(),
        generation: 0,
        duration: 0.0,
        offset: 0.0,
        started: None,
        has_audio: false,
        width: WIDTH,
        height: HEIGHT,
        fps: 30.0,
        audio: None,
        audio_source: None,
        gain: Arc::new(AtomicU32::new(80)),
        video: None,
        sender,
        played: Default::default(),
        video_drained: Default::default(),
        reader_cancel: Default::default(),
    }));
    let weak = app.as_weak();
    let state = player.clone();
    let previous = fullscreen_previous.clone();
    app.on_chat_open_media(move |path| {
        let Some(app) = weak.upgrade() else { return };
        let path = PathBuf::from(path.as_str());
        if kind(&path) == "file" {
            return;
        }
        app.global::<ChatAudio>().set_stream_conversation(Default::default());
        exit_fullscreen(&app, &previous);
        let mut player = state.borrow_mut();
        player.stop();
        player.path = path.clone();
        player.conversation = app.get_chat_active_id().to_string();
        player.duration = 0.0;
        player.offset = 0.0;
        let generation = player.generation;
        app.set_media_filename(
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
                .into(),
        );
        app.set_media_kind(kind(&path).into());
        app.set_media_standalone(needs_viewer(&app, &path));
        app.global::<ChatAudio>()
            .set_path(if kind(&path) == "audio" || kind(&path) == "video" {
                path.to_string_lossy().into_owned().into()
            } else {
                "".into()
            });
        let inline = app.global::<ChatAudio>();
        inline.set_loading(true);
        inline.set_playing(false);
        inline.set_error("".into());
        inline.set_frame(slint::Image::default());
        app.set_media_zoom(1.0);
        app.set_media_open(true);
        app.set_media_loading(true);
        app.set_media_error("".into());
        app.set_media_playing(false);
        app.set_media_frame(slint::Image::default());
        app.set_media_duration(0.0);
        app.set_media_position(0.0);
        app.set_media_time("00:00 / 00:00".into());
        player.loader.submit(path, 0.0, generation, false);
    });
    let weak = app.as_weak();
    let state = player.clone();
    app.on_media_toggle(move || {
        let Some(app) = weak.upgrade() else { return };
        if app.get_media_loading()
            || !app.get_media_open()
            || app.get_media_kind() == "image"
            || !app.get_media_error().is_empty()
        {
            return;
        }
        let mut player = state.borrow_mut();
        if player.started.is_some() {
            player.stop();
            app.set_media_playing(false);
        } else {
            match player.play(app.get_media_volume()) {
                Ok(()) => app.set_media_playing(true),
                Err(error) => app.set_media_error(error.into()),
            }
        }
    });
    let weak = app.as_weak();
    let state = player.clone();
    app.on_media_seek(move |position| {
        let Some(app) = weak.upgrade() else { return };
        if app.get_media_loading() || !app.get_media_open() || !position.is_finite() {
            return;
        }
        let mut player = state.borrow_mut();
        let playing = player.started.is_some();
        player.stop();
        player.offset = position.clamp(0.0, player.duration);
        if playing {
            if let Err(error) = player.play(app.get_media_volume()) {
                app.set_media_error(error.into());
                app.set_media_playing(false);
            }
        } else if kind(&player.path) == "video" {
            let path = player.path.clone();
            let offset = player.offset;
            let generation = player.generation;
            player.loader.submit(path, offset, generation, true);
        }
    });
    let weak = app.as_weak();
    let state = player.clone();
    app.on_media_volume_edited(move || {
        let Some(app) = weak.upgrade() else { return };
        state.borrow().gain.store(
            app.get_media_volume().clamp(0.0, 100.0) as u32,
            Ordering::Release,
        );
    });
    let weak = app.as_weak();
    let state = player.clone();
    let previous = fullscreen_previous.clone();
    app.on_media_dismissed(move || {
        state.borrow_mut().stop();
        if let Some(app) = weak.upgrade() {
            exit_fullscreen(&app, &previous);
            app.set_media_open(false);
            app.set_media_frame(slint::Image::default());
            app.global::<ChatAudio>().set_frame(slint::Image::default());
            app.set_media_playing(false);
            app.global::<ChatAudio>().set_path("".into());
        }
    });

    let thumbnails = crate::chat::thumbnail_ui::setup_projected(
        app,
        thumbnail,
        crate::chat::thumbnail_ui::HistoryProjection {
            enabled: AppWindow::get_chat_history_virtual,
            rows: AppWindow::get_chat_history_rows,
            index: AppWindow::invoke_chat_history_index,
            changed: |app| {
                // Decoded pixels update the projection without changing a row's geometry.
                #[cfg(not(target_os = "android"))]
                app.invoke_chat_history_published(slint::ModelRc::default());
                #[cfg(target_os = "android")]
                app.set_chat_content_revision(app.get_chat_content_revision().wrapping_add(1));
            },
        },
    );
    let weak = app.as_weak();
    let state = player.clone();
    let previous = fullscreen_previous.clone();
    let mut ownership_key = None;
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(16),
        move || {
            let Some(app) = weak.upgrade() else { return };
            app.set_media_pixel_ratio(app.window().scale_factor());
            let mut player = state.borrow_mut();
            let key = (
                app.get_chat_media_revision(),
                app.get_page(),
                app.get_chat_media_epoch(),
                app.get_chat_active_id(),
                player.generation,
            );
            let ownership_changed = ownership_key.as_ref() != Some(&key);
            ownership_key = Some(key);
            if app.get_media_open()
                && ownership_changed
                && (app.get_page() != 1
                    || app.get_chat_active_id().as_str() != player.conversation
                    || !crate::process::is_ram_playback(&player.path.to_string_lossy()) && !app.get_chat_messages().iter().any(|m| {
                        m.attachment_path.as_str() == player.path.to_string_lossy()
                            || m.extra_attachments
                                .iter()
                                .any(|a| a.path.as_str() == player.path.to_string_lossy())
                    }) && !app
                        .get_chat_draft_attachments()
                        .iter()
                        .any(|a| a.path.as_str() == player.path.to_string_lossy()))
            {
                exit_fullscreen(&app, &previous);
                player.stop();
                app.set_media_open(false);
                app.set_media_frame(slint::Image::default());
                app.global::<ChatAudio>().set_frame(slint::Image::default());
                app.set_media_playing(false);
                app.global::<ChatAudio>().set_path("".into());
            }
            for event in receiver.try_iter() {
                match event {
                    Event::Loaded(generation, loaded)
                        if generation == player.generation && app.get_media_open() =>
                    {
                        app.set_media_loading(false);
                        match loaded {
                            Ok((info, frame)) => {
                                player.duration = info.duration;
                                player.has_audio = info.audio;
                                player.fps = info.fps;
                                if let Some(frame) = &frame {
                                    player.width = frame.width;
                                    player.height = frame.height;
                                }
                                app.set_media_duration(info.duration);
                                if kind(&player.path) == "audio" || kind(&player.path) == "video" {
                                    match player.play(app.get_media_volume()) {
                                        Ok(()) => app.set_media_playing(true),
                                        Err(error) => app.set_media_error(error.into()),
                                    }
                                }
                                if let Some(frame) = frame {
                                    app.set_media_frame(frame.image());
                                }
                            }
                            Err(error) => app.set_media_error(error.into()),
                        }
                    }
                    Event::Frame(generation, frame)
                        if generation == player.generation
                            && frame.len()
                                == player.width as usize * player.height as usize * 4
                            && app.get_media_open() =>
                    {
                        app.set_media_frame(
                            StillFrame {
                                width: player.width,
                                height: player.height,
                                bytes: frame,
                            }
                            .image(),
                        )
                    }
                    _ => {}
                }
            }
            if player.started.is_some() {
                let player = &mut *player;
                let failure = [&mut player.audio, &mut player.video]
                    .into_iter()
                    .filter_map(|child| child.as_mut().and_then(|c| c.try_wait().ok().flatten()))
                    .any(|status| !status.success());
                if failure {
                    player.stop();
                    app.set_media_error(
                        "Playback failed. Check that the file and your audio device are available."
                            .into(),
                    );
                    app.set_media_playing(false);
                } else if if crate::process::is_ram_playback(&player.path.to_string_lossy()) {
                    (player.video.is_none() || player.video_drained.load(Ordering::Acquire))
                    && [&mut player.audio,&mut player.video].into_iter().filter_map(|child|child.as_mut()).all(|child|child.try_wait().ok().flatten().is_some_and(|s|s.success()))
                } else {player.position() >= player.duration} {
                    player.stop();
                    player.offset = player.duration;
                    screenshare::network::api::clear_playback_cache(&player.path.to_string_lossy());
                    app.set_media_playing(false);
                }
            }
            if app.get_media_open() {
                app.set_media_position(player.position());
                app.set_media_time(
                    format!("{} / {}", time(player.position()), time(player.duration)).into(),
                );
            }
            let audio = app.global::<ChatAudio>();
            audio.set_frame(app.get_media_frame());
            audio.set_playing(app.get_media_playing());
            audio.set_loading(app.get_media_loading());
            audio.set_error(app.get_media_error());
            audio.set_duration(app.get_media_duration());
            audio.set_position(app.get_media_position());
            audio.set_time(app.get_media_time());
            audio.set_volume(app.get_media_volume());
        },
    );
    Runtime {
        _timer: timer,
        _thumbnails: thumbnails,
        _player: player,
        _fullscreen_previous: fullscreen_previous,
        _app: app.as_weak(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn streamed_pcm_keeps_tail_and_buffers_ahead_without_per_packet_drift() {
        let data = vec![37u8; 3840 * 20 + 44];
        let mut output = Vec::new();
        let clock = Cell::new(0);
        pump_pcm(&mut data.as_slice(), &mut output, &AtomicU32::new(100),
            &AtomicBool::new(false), true, |elapsed| clock.set(elapsed));
        assert_eq!(output, data);
        assert!(clock.get() >= 220_000 && clock.get() <= 400_000);
    }

    #[test]
    fn streaming_clock_does_not_advance_while_waiting_for_decoded_media() {
        let runtime=tokio::runtime::Runtime::new().unwrap();
        let _entered=runtime.enter();
        let api=screenshare::network::api::ApiClient::new(
            screenshare::network::endpoints::Endpoints::new("http://127.0.0.1:1/api/v1/",true).unwrap(),
            Arc::new(screenshare::network::vault::MemoryVault::default()),
        ).unwrap();
        let source=screenshare::network::api::RamPlayback::start(api,uuid::Uuid::new_v4(),"movie.mp4").unwrap();
        let(sender,_receiver)=mpsc::sync_channel(2);
        let mut player=Player {
            loader:Rc::new(loader::Loader::new(sender.clone())),conversation:"fixture".into(),path:source.url.clone().into(),generation:0,
            duration:1.0,offset:0.0,started:Some(Instant::now()-Duration::from_secs(30)),has_audio:false,width:64,height:48,fps:10.0,
            audio:None,audio_source:None,gain:Arc::new(AtomicU32::new(100)),video:None,sender,
            played:Default::default(),video_drained:Default::default(),reader_cancel:Default::default(),
        };
        assert_eq!(player.position(),0.0);
        player.played.store(350000,Ordering::Release);
        assert!((player.position()-0.35).abs()<0.001);
        player.stop();
        assert!(player.reader_cancel.load(Ordering::Acquire));
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn stage_c_blocked_metadata_switch_and_shutdown_reap_children() {
        fn child_for(path: &Path) -> Option<u32> {
            // Observe the owned synthetic ffprobe by its unique input path.
            // Thread children lists differ between process/container runtimes.
            for process in std::fs::read_dir("/proc").ok()?.flatten() {
                let Ok(pid) = process.file_name().to_string_lossy().parse::<u32>() else {
                    continue;
                };
                if std::fs::read_to_string(process.path().join("comm"))
                    .unwrap_or_default()
                    .trim()
                    != "ffprobe"
                {
                    continue;
                }
                let cmd = std::fs::read(process.path().join("cmdline")).unwrap_or_default();
                if String::from_utf8_lossy(&cmd).contains(path.to_string_lossy().as_ref()) {
                    return Some(pid);
                }
            }
            None
        }
        let dir = tempfile::tempdir().unwrap();
        let fifo = dir.path().join("blocked-segment.mp4");
        assert!(Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success());
        let playlist = dir.path().join("owned.mp4");
        std::fs::write(&playlist, format!(r#"<MPD xmlns="urn:mpeg:dash:schema:mpd:2011" profiles="urn:mpeg:dash:profile:isoff-on-demand:2011" type="static" minBufferTime="PT1S" mediaPresentationDuration="PT1S"><Period duration="PT1S"><AdaptationSet mimeType="video/mp4"><Representation id="1" bandwidth="1000"><BaseURL>{}</BaseURL><SegmentBase indexRange="0-100"><Initialization range="0-100"/></SegmentBase></Representation></AdaptationSet></Period></MPD>"#,fifo.display())).unwrap();
        let photo = dir.path().join("next.png");
        image::RgbaImage::new(16, 16).save(&photo).unwrap();
        let (sender, receiver) = mpsc::sync_channel(3);
        let loader = loader::Loader::new(sender);
        for generation in [1, 3] {
            loader.submit(playlist.clone(), 0.0, generation, false);
            let deadline = Instant::now() + Duration::from_secs(2);
            let pid = loop {
                if let Some(pid) = child_for(&playlist) {
                    break pid;
                }
                if Instant::now() >= deadline {
                    if let Ok(Event::Loaded(_, Err(error))) = receiver.try_recv() {
                        panic!("blocking fixture exited before observation: {error}");
                    }
                    panic!("owned ffprobe was not observed for generation {generation}");
                }
                std::thread::sleep(Duration::from_millis(5));
            };
            let start = Instant::now();
            if generation == 1 {
                loader.submit(photo.clone(), 0.0, 2, false);
                match receiver.recv_timeout(Duration::from_secs(1)).unwrap() {
                    Event::Loaded(2, result) => assert!(result.is_ok()),
                    _ => panic!("stale load escaped cancellation"),
                }
            } else {
                loader.shutdown();
            }
            assert!(start.elapsed() < Duration::from_millis(500));
            assert!(
                !Path::new("/proc").join(pid.to_string()).exists(),
                "child survived switch/shutdown"
            );
        }
    }
    #[test]
    fn stage_c_real_thumbnail_image_video_corrupt_and_loader_shutdown() {
        let dir = tempfile::tempdir().unwrap();
        let photo = dir.path().join("owned.png");
        image::RgbaImage::from_pixel(80, 40, image::Rgba([10u8, 30, 80, 255]))
            .save(&photo)
            .unwrap();
        let frame = thumbnail(&photo, &AtomicBool::new(false)).unwrap();
        assert_eq!((frame.width, frame.height), (80, 40));
        let video = dir.path().join("owned.mkv");
        assert!(crate::process::command("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=s=80x40:d=0.1",
                "-c:v",
                "ffv1",
                "-threads",
                "1"
            ])
            .arg(&video)
            .status()
            .unwrap()
            .success());
        let frame = thumbnail(&video, &AtomicBool::new(false)).unwrap();
        assert_eq!(frame.width, 2 * frame.height);
        assert!(frame.valid());
        let corrupt = dir.path().join("bad.mp4");
        std::fs::write(&corrupt, b"owned invalid fixture").unwrap();
        assert!(thumbnail(&corrupt, &AtomicBool::new(false)).is_err());
        let (sender, receiver) = mpsc::sync_channel(3);
        let loader = loader::Loader::new(sender);
        for generation in 0..100 {
            loader.submit(corrupt.clone(), 0.0, generation, false);
            loader.cancel();
        }
        loader.submit(photo, 0.0, 101, false);
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            if let Ok(Event::Loaded(101, result)) = receiver.recv_timeout(Duration::from_millis(10))
            {
                assert!(result.is_ok());
                break;
            }
            assert!(Instant::now() < deadline);
        }
        let start = Instant::now();
        loader.shutdown();
        assert!(start.elapsed() < Duration::from_millis(300));
    }
    #[test]
    fn streamed_chat_video_has_a_visible_frame_without_a_downloaded_path() {
        use slint::platform::{
            software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
            Platform, WindowAdapter,
        };
        struct Headless(Rc<MinimalSoftwareWindow>);
        impl Platform for Headless {
            fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
                Ok(self.0.clone())
            }
        }
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let app = AppWindow::new().unwrap();
        app.set_login_visible(false);
        app.set_page(1);
        window.set_size(slint::LogicalSize::new(1200.0, 800.0));
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let _entered = runtime.enter();
        let api = screenshare::network::api::ApiClient::new(
            screenshare::network::endpoints::Endpoints::new("http://127.0.0.1:1/api/v1/", true).unwrap(),
            Arc::new(screenshare::network::vault::MemoryVault::default()),
        ).unwrap();
        let source = screenshare::network::api::RamPlayback::start(
            api, uuid::Uuid::new_v4(), "movie.mp4",
        ).unwrap();
        let media = setup(&app);
        // This is a render test. Disable the loader before opening the synthetic
        // source so ffprobe cannot race injected frames or wait on a fake API.
        media._player.borrow().loader.shutdown();
        app.invoke_chat_open_media(source.url.clone().into());
        assert_eq!(app.get_media_kind(), "video");
        let standalone = app.get_media_standalone();
        app.set_media_loading(false);
        app.show().unwrap();
        let mut pixels = vec![slint::Rgb8Pixel::default(); 1200 * 800];
        // Render the old hidden state and two successive decoder frames. The
        // viewer starts at 88% opacity, so compare colour dominance, not 255.
        for (visible, colour) in [
            (false, [255, 0, 0, 255]),
            (standalone, [255, 0, 0, 255]),
            (standalone, [0, 255, 0, 255]),
        ] {
            app.set_media_standalone(visible);
            app.set_media_frame(StillFrame {
                width: 320,
                height: 180,
                bytes: colour.repeat(320 * 180),
            }.image());
            window.request_redraw();
            window.draw_if_needed(|renderer| {
                renderer.render(&mut pixels, 1200);
            });
            let count = pixels.iter().filter(|p| {
                if colour[0] == 255 {
                    p.r > 200 && p.g < 50 && p.b < 50
                } else {
                    p.g > 200 && p.r < 50 && p.b < 50
                }
            }).count();
            println!("streamed video: {visible} {colour:?} {count} pixels");
            assert_eq!(count > 1000, visible);
        }
        assert!(standalone);
        app.invoke_media_dismissed();
        assert!(!app.get_media_open());
        assert_eq!(app.get_media_frame().size().width, 0);
    }
    #[test]
    fn streamed_video_renders_in_viewer_without_a_cached_attachment() {
        use slint::platform::{
            software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
            Platform, WindowAdapter,
        };
        struct Headless(Rc<MinimalSoftwareWindow>);
        impl Platform for Headless {
            fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
                Ok(self.0.clone())
            }
        }
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let _entered = runtime.enter();
        let api = screenshare::network::api::ApiClient::new(
            screenshare::network::endpoints::Endpoints::new("http://127.0.0.1:1/api/v1/", true).unwrap(),
            Arc::new(screenshare::network::vault::MemoryVault::default()),
        ).unwrap();
        let source = screenshare::network::api::RamPlayback::start(api, uuid::Uuid::new_v4(), "clip.mp4").unwrap();
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let app = AppWindow::new().unwrap();
        window.set_size(slint::LogicalSize::new(1000.0, 740.0));
        app.set_login_visible(false);
        app.set_page(1);
        assert!(!needs_viewer(&app, Path::new("cached.mp4")));
        let path = Path::new(&source.url);
        app.set_media_kind(kind(path).into());
        app.set_media_standalone(needs_viewer(&app, path));
        app.set_media_open(true);
        app.show().unwrap();
        let mut pixels = vec![slint::Rgb8Pixel::default(); 1000 * 740];
        for color in [slint::Rgb8Pixel::new(255, 0, 0), slint::Rgb8Pixel::new(0, 255, 0)] {
            let mut frame = slint::SharedPixelBuffer::new(120, 120);
            frame.make_mut_slice().fill(color);
            app.set_media_frame(slint::Image::from_rgb8(frame));
            std::thread::sleep(Duration::from_millis(180));
            slint::platform::update_timers_and_animations();
            window.request_redraw();
            window.draw_if_needed(|renderer| { renderer.render(&mut pixels, 1000); });
            assert_eq!(pixels[320 * 1000 + 500], color);
        }
    }

    #[test]
    fn repair_photo_zoom_controls_use_original_pixels() {
        use slint::platform::{
            software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
            Platform, PointerEventButton, WindowAdapter, WindowEvent,
        };
        struct Headless(Rc<MinimalSoftwareWindow>);
        impl Platform for Headless {
            fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
                Ok(self.0.clone())
            }
        }
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let app = AppWindow::new().unwrap();
        app.set_login_visible(false);
        app.set_page(1);
        window.set_size(slint::LogicalSize::new(1200.0, 800.0));
        app.set_media_open(true);
        app.set_media_kind("image".into());
        app.set_media_frame(slint::Image::from_rgba8(slint::SharedPixelBuffer::new(
            3840, 2160,
        )));
        app.show().unwrap();
        let mut pixels =
            vec![slint::platform::software_renderer::Rgb565Pixel::default(); 1200 * 800];
        window.draw_if_needed(|renderer| {
            renderer.render(&mut pixels, 1200);
        });
        let position = slint::LogicalPosition::new(300.0, 127.0);
        window.dispatch_event(WindowEvent::PointerPressed {
            position,
            button: PointerEventButton::Left,
        });
        window.dispatch_event(WindowEvent::PointerReleased {
            position,
            button: PointerEventButton::Left,
        });
        assert!(
            app.get_media_zoom() > 1.0,
            "The actual visible + control must increase magnification"
        );
        assert_eq!(app.get_media_frame().size().width, 3840);
    }
    #[test]
    fn repair_volume_adjustment_keeps_video_process_and_clock_running() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("with-audio.mkv");
        let fixture_started = Instant::now();
        let status = crate::process::command("ffmpeg")
            .args([
                "-v",
                "error",
                "-nostdin",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=64x64:r=30:d=3",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:sample_rate=48000:duration=3",
                "-c:v",
                "ffv1",
                "-c:a",
                "pcm_s16le",
                "-threads",
                "1",
            ])
            .arg(&path)
            .status()
            .unwrap();
        assert!(status.success());
        let generated_in = fixture_started.elapsed();
        let mut probe = crate::process::local_media_command("ffprobe");
        probe
            .args([
                "-v",
                "error",
                "-count_frames",
                "-select_streams",
                "v:0",
                "-show_entries",
                "stream=nb_read_frames",
                "-of",
                "csv=p=0",
            ])
            .arg(&path);
        let generated = crate::process::run_preview(
            &mut probe,
            Duration::from_secs(5),
            &AtomicBool::new(false),
            1024,
        )
        .unwrap();
        assert_eq!(String::from_utf8(generated).unwrap().trim(), "90");
        eprintln!(
            "fixture: 90 generated frames in {} ms",
            generated_in.as_millis()
        );
        let (sender, receiver) = mpsc::sync_channel(3);
        let mut player = Player {
            loader: Rc::new(loader::Loader::new(sender.clone())),
            conversation: "fixture".into(),
            path,
            generation: 0,
            duration: 3.0,
            offset: 0.0,
            started: None,
            has_audio: true,
            width: 64,
            height: 64,
            fps: 30.0,
            audio: None,
            audio_source: None,
            gain: Arc::new(AtomicU32::new(100)),
            video: None,
            sender,
            played: Default::default(),
            video_drained: Default::default(),
            reader_cancel: Default::default(),
        };
        let playback_started = Instant::now();
        player.play(100.0).unwrap();
        let id = player.video.as_ref().unwrap().id();
        let generation = player.generation;
        let accept_frame = |deadline: Instant, checkpoint: &str| {
            let event = receiver
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .unwrap_or_else(|error| panic!("{checkpoint}: no decoded frame: {error}"));
            match event {
                Event::Frame(frame_generation, frame) => {
                    assert_eq!(frame_generation, generation, "stale decoder frame");
                    assert_eq!(frame.len(), 64 * 64 * 4, "incomplete RGBA frame");
                }
                _ => panic!("{checkpoint}: unexpected metadata event"),
            }
        };
        // Process creation is not decoder readiness. Begin the gain exercise
        // only after a complete frame crosses the real FFmpeg pipe and queue.
        accept_frame(Instant::now() + Duration::from_secs(3), "decoder startup");
        eprintln!(
            "playback: first accepted frame after {} ms",
            playback_started.elapsed().as_millis()
        );
        let start = player.position();
        let mut count = 0;
        let deadline = Instant::now() + Duration::from_secs(2);
        for gain in [80, 40, 0, 100, 30, 70] {
            player.gain.store(gain, Ordering::Release);
            let changed_at = player.position();
            // Require BOTH decoded-frame progress and clock progress after
            // every gain change, rather than sleeping through a cold startup.
            loop {
                accept_frame(deadline, "video progress after gain change");
                count += 1;
                if player.position() > changed_at + 0.06 {
                    break;
                }
            }
            assert_eq!(player.video.as_ref().unwrap().id(), id);
            assert_eq!(player.generation, generation);
        }
        assert!(
            player.audio.as_mut().unwrap().try_wait().unwrap().is_none(),
            "Audio sink must remain running"
        );
        assert!(
            player.video.as_mut().unwrap().try_wait().unwrap().is_none(),
            "Video decoder must remain running"
        );
        assert_eq!(player.video.as_ref().unwrap().id(), id);
        assert_eq!(player.generation, generation);
        assert!(player.position() > start + 0.25);
        assert!(count > 3);
        eprintln!(
            "playback: {count} accepted gain-phase frames; clock {start:.3} -> {:.3}",
            player.position()
        );
        player.stop();
    }
    #[test]
    fn delivery_legacy_photo_keeps_native_detail_and_aspect_ratio() {
        let directory = tempfile::tempdir().unwrap();
        let photo = directory.path().join("legacy.bin");
        let original = image::RgbaImage::from_fn(3840, 2160, |x, y| {
            let value = if (x + y) % 2 == 0 { 20 } else { 220 };
            image::Rgba([value, 50, 140, 255])
        });
        original
            .save_with_format(&photo, image::ImageFormat::Png)
            .unwrap();
        assert_eq!(kind(&photo), "image");
        let frame = still_original(&photo).unwrap();
        assert_eq!((frame.width, frame.height), (3840, 2160));
        assert_eq!(frame.bytes, original.into_raw());
        let decoded = frame.image();
        assert_eq!((decoded.size().width, decoded.size().height), (3840, 2160));
        let video = directory.path().join("original.mkv");
        let status = crate::process::command("ffmpeg")
            .args(["-v", "error", "-nostdin", "-i"])
            .arg(&photo)
            .args(["-frames:v", "1", "-c:v", "ffv1", "-pix_fmt", "bgra"])
            .arg(&video)
            .status()
            .unwrap();
        assert!(status.success());
        let full = original_frame(&video, 0.0).unwrap();
        assert_eq!((full.width, full.height), (3840, 2160));
        assert_eq!(full.bytes, frame.bytes);
        let playback = original_decoder(&video, 0.0)
            .args(["-frames:v", "1", "pipe:1"])
            .output()
            .unwrap();
        assert!(playback.status.success());
        assert_eq!(playback.stdout, frame.bytes);
        let thumb = still_preview(&photo).unwrap();
        assert_eq!((thumb.width, thumb.height), (640, 360));
    }
    #[cfg(feature = "synthetic-media-tests")]
    fn for_global(app: &AppWindow, clicks: Rc<Cell<usize>>) {
        app.global::<ChatAudio>()
            .on_open(move |_| clicks.set(clicks.get() + 1));
    }
    #[cfg(feature = "synthetic-media-tests")]
    #[test]
    fn cached_image_video_and_audio_decode_from_owned_fixtures() {
        let directory = tempfile::tempdir().unwrap();
        let photo = directory.path().join("photo.png");
        let video = directory.path().join("clip.webm");
        let audio = directory.path().join("sound.wav");
        for (path, input, options) in [
            (
                &photo,
                "color=c=red:s=64x64:d=0.2",
                vec!["-frames:v", "1", "-update", "1"],
            ),
            (&video, "color=c=blue:s=64x64:d=0.2", vec!["-c:v", "libvpx"]),
            (
                &audio,
                "sine=frequency=440:sample_rate=48000:duration=0.2",
                vec!["-ac", "1"],
            ),
        ] {
            let status = crate::process::command("ffmpeg")
                .args(["-v", "error", "-nostdin", "-f", "lavfi", "-i", input])
                .args(options)
                .args(["-threads", "1"])
                .arg(path)
                .status()
                .unwrap();
            assert!(
                status.success(),
                "fixture generation failed: {}",
                path.display()
            );
        }
        for path in [&photo, &video] {
            let pixels = preview(path).unwrap();
            assert_eq!(pixels.len(), FRAME_BYTES);
            let center = (HEIGHT as usize / 2 * WIDTH as usize + WIDTH as usize / 2) * 4;
            assert_eq!(pixels[center + 3], 255);
            assert!(pixels[center] > 200 || pixels[center + 2] > 200);
        }
        assert!(probe(&video).unwrap().duration > 0.0);
        let sound = probe(&audio).unwrap();
        assert!(sound.audio);
        assert!(sound.duration > 0.0);
        use slint::platform::{
            software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
            Platform, PointerEventButton, WindowAdapter, WindowEvent,
        };
        struct Headless(Rc<MinimalSoftwareWindow>);
        impl Platform for Headless {
            fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
                Ok(self.0.clone())
            }
        }
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let app = AppWindow::new().unwrap();
        app.set_login_visible(false);
        app.set_page(1);
        app.set_chat_active_id("fixture".into());
        app.set_chat_active_name("Fixture".into());
        window.set_size(slint::LogicalSize::new(1000.0, 740.0));
        let clicks = Rc::new(Cell::new(0usize));
        for_global(&app, clicks.clone());
        let count = clicks.clone();
        app.on_chat_open_media(move |_| count.set(count.get() + 1));
        let count = clicks.clone();
        app.on_chat_preview_attachment_at(move |_, _| count.set(count.get() + 1));
        app.show().unwrap();
        let red = image(&preview(&photo).unwrap());
        let mut failures = Vec::new();
        for (media_kind, cached) in [
            ("image", false),
            ("image", true),
            ("video", false),
            ("video", true),
        ] {
            clicks.set(0);
            app.set_chat_messages(ModelRc::new(VecModel::from(vec![crate::ChatMessage {
                id: 1,
                author: "Fixture".into(),
                attachment: "fixture.jpg".into(),
                attachment_kind: media_kind.into(),
                attachment_path: if cached {
                    photo.to_string_lossy().into_owned().into()
                } else {
                    "".into()
                },
                attachment_preview: red.clone(),
                ..Default::default()
            }])));
            let mut pixels = vec![slint::Rgb8Pixel::default(); 1000 * 740];
            for _ in 0..2 {
                slint::platform::update_timers_and_animations();
                window.request_redraw();
                window.draw_if_needed(|renderer| {
                    renderer.render(&mut pixels, 1000);
                });
            }
            let points: Vec<_> = pixels
                .iter()
                .enumerate()
                .filter(|(_, p)| p.r > 200 && p.g < 50 && p.b < 50)
                .map(|(i, _)| ((i % 1000) as f32, (i / 1000) as f32))
                .collect();
            assert!(!points.is_empty(), "fixture thumbnail must be visible");
            let x = points.iter().map(|p| p.0).sum::<f32>() / points.len() as f32;
            let y = points.iter().map(|p| p.1).sum::<f32>() / points.len() as f32;
            let position = slint::LogicalPosition::new(x, y);
            app.window()
                .dispatch_event(WindowEvent::PointerMoved { position });
            app.window().dispatch_event(WindowEvent::PointerPressed {
                position,
                button: PointerEventButton::Left,
            });
            app.window().dispatch_event(WindowEvent::PointerReleased {
                position,
                button: PointerEventButton::Left,
            });
            eprintln!(
                "attachment_click kind={media_kind} cached={cached} x={x} y={y} callbacks={}",
                clicks.get()
            );
            if clicks.get() != 1 {
                failures.push(format!("{media_kind} cached={cached}: {}", clicks.get()));
            }
        }
        assert!(
            failures.is_empty(),
            "attachment click failures: {failures:?}"
        );
        use crate::chat::{
            Attachment, ChatBackend, ChatEvent, Contact, DemoBackend, Message, Presence,
        };
        let mut backend = DemoBackend::new();
        let fixture_message = |path: &Path, cached: bool| Message {
            id: 42,
            conversation: "fixture".into(),
            author: "Fixture".into(),
            body: String::new(),
            time: "12:00".into(),
            sent_at: None,
            outgoing: false,
            edited: false,
            attachment: Some(Attachment {
                path: if cached {
                    path.to_owned()
                } else {
                    PathBuf::new()
                },
                name: path.file_name().unwrap().to_string_lossy().into_owned(),
                bytes: std::fs::metadata(path).unwrap().len(),
                mime: String::new(),
            }),
        };
        backend
            .apply_event(ChatEvent::Snapshot {
                contacts: vec![Contact {
                    id: "fixture".into(),
                    name: "Fixture".into(),
                    presence: Presence::Online,
                    avatar: 0,
                    avatar_path: None,
                    unread: 0,
                }],
                messages: vec![fixture_message(&photo, true)],
            })
            .unwrap();
        let runtime = crate::chat::setup_with_backend(&app, Box::new(backend));
        let requested = Rc::new(Cell::new(0usize));
        let r = requested.clone();
        app.on_chat_fetch_attachment_at(move |_, _| r.set(r.get() + 1));
        let saved = Rc::new(Cell::new(0usize));
        let s = saved.clone();
        app.on_chat_download_attachment_at(move |_, _| s.set(s.get() + 1));
        for (path, cached) in [(&photo, true), (&video, false)] {
            runtime
                .events
                .send(ChatEvent::MessageUpsert(fixture_message(path, cached)))
                .unwrap();
            for _ in 0..3 {
                std::thread::sleep(Duration::from_millis(60));
                slint::platform::update_timers_and_animations();
            }
            // Exercise the same intent callback reached by the pointer checks above.
            app.invoke_chat_preview_attachment_at(42, 0);
            if !cached {
                runtime
                    .events
                    .send(ChatEvent::MessageUpsert(fixture_message(path, true)))
                    .unwrap();
                runtime
                    .events
                    .send(ChatEvent::AttachmentReady {
                        conversation: "fixture".into(),
                        id: 42,
                        index: 0,
                    })
                    .unwrap();
            }
            for _ in 0..30 {
                std::thread::sleep(Duration::from_millis(50));
                slint::platform::update_timers_and_animations();
                if app.get_media_open() && !app.get_media_loading() {
                    break;
                }
            }
            eprintln!("attachment_runtime kind={} cached={cached} open={} loading={} error={} saves={} fetches={}",
                kind(path), app.get_media_open(), app.get_media_loading(), app.get_media_error(), saved.get(), requested.get());
            assert!(app.get_media_open(), "preview must open");
            assert!(!app.get_media_loading(), "preview must finish loading");
            assert!(
                app.get_media_error().is_empty(),
                "{}",
                app.get_media_error()
            );
            assert_eq!(saved.get(), 0, "preview must not fall through into Save");
            app.invoke_media_dismissed();
        }
        runtime
            .events
            .send(ChatEvent::MessageUpsert(fixture_message(&photo, true)))
            .unwrap();
        let mut pixels = vec![slint::Rgb8Pixel::default(); 1000 * 740];
        for _ in 0..8 {
            std::thread::sleep(Duration::from_millis(50));
            slint::platform::update_timers_and_animations();
            window.request_redraw();
            window.draw_if_needed(|renderer| {
                renderer.render(&mut pixels, 1000);
            });
        }
        let points: Vec<_> = pixels
            .iter()
            .enumerate()
            .filter(|(_, p)| p.r > 200 && p.g < 50 && p.b < 50)
            .map(|(i, _)| ((i % 1000) as f32, (i / 1000) as f32))
            .collect();
        assert!(!points.is_empty());
        let position = slint::LogicalPosition::new(
            points.iter().map(|p| p.0).sum::<f32>() / points.len() as f32,
            points.iter().map(|p| p.1).sum::<f32>() / points.len() as f32,
        );
        app.window()
            .dispatch_event(WindowEvent::PointerMoved { position });
        app.window().dispatch_event(WindowEvent::PointerPressed {
            position,
            button: PointerEventButton::Left,
        });
        runtime
            .events
            .send(ChatEvent::TransferProgress("Downloading fixture…".into()))
            .unwrap();
        runtime
            .events
            .send(ChatEvent::MessageUpsert(Message {
                id: 43,
                body: "Incoming while the existing attachment is pressed".into(),
                attachment: None,
                ..fixture_message(&photo, true)
            }))
            .unwrap();
        std::thread::sleep(Duration::from_millis(100));
        slint::platform::update_timers_and_animations();
        window.request_redraw();
        window.draw_if_needed(|renderer| {
            renderer.render(&mut pixels, 1000);
        });
        assert!(
            app.get_chat_messages().iter().any(|message| message.id == 43),
            "the append must reach the history before the pointer is released"
        );
        app.window().dispatch_event(WindowEvent::PointerReleased {
            position,
            button: PointerEventButton::Left,
        });
        for _ in 0..10 {
            std::thread::sleep(Duration::from_millis(50));
            slint::platform::update_timers_and_animations();
        }
        eprintln!(
            "attachment_click_during_progress open={} error={}",
            app.get_media_open(),
            app.get_media_error()
        );
        assert!(
            app.get_media_open(),
            "progress and a tail append must not swallow the pressed attachment"
        );
        app.invoke_media_dismissed();
    }
    #[test]
    fn media_types_and_time() {
        assert_eq!(kind(Path::new("picture.JPG")), "image");
        assert_eq!(kind(Path::new("movie.webm")), "video");
        assert_eq!(kind(Path::new("voice.opus")), "audio");
        assert_eq!(kind(Path::new("notes.pdf")), "file");
        assert_eq!(time(65.9), "01:05");
    }
}

#[cfg(test)]
#[path = "media_memory_tests.rs"]
mod memory_tests;
