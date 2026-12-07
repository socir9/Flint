//! Local attachment previews. FFmpeg decodes pixels; Slint displays them inside
//! the app. ffplay runs audio-only, with no external player window.
use crate::{AppWindow, ChatAudio};
use screenshare::media_types::chat_image_preview;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    rc::Rc,
    sync::{mpsc,Arc,Mutex,atomic::{AtomicU32,Ordering}},
    time::{Duration, Instant},
};

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const FRAME_BYTES: usize = WIDTH as usize * HEIGHT as usize * 4;
const ACTIVE_INTERVAL: Duration = Duration::from_millis(16);
const IDLE_INTERVAL: Duration = Duration::from_millis(50);

pub fn kind(path: &Path) -> &'static str { screenshare::media_types::path(path) }

fn decoder(path: &Path, position: f32) -> Command {
    let mut cmd = crate::process::command("ffmpeg");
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
        "fps=20,scale=640:360:force_original_aspect_ratio=decrease:flags=lanczos,pad=640:360:(ow-iw)/2:(oh-ih)/2",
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
    if !path.is_file() {
        return Err("This file is no longer available.".into());
    }
    let output = decoder(path, 0.0)
        .args(["-frames:v", "1", "pipe:1"])
        .output()
        .map_err(|_| "Preview unavailable. Install FFmpeg to view this file.".to_string())?;
    if !output.status.success() || output.stdout.len() != FRAME_BYTES {
        return Err("This file could not be previewed. It may be missing or unsupported.".into());
    }
    Ok(output.stdout)
}

#[derive(Debug)]
struct Info {
    duration: f32,
    audio: bool,
    fps: f32,
}
fn probe(path: &Path) -> Result<Info, String> {
    if !path.is_file() {
        return Err("This file is no longer available.".into());
    }
    let output = crate::process::command("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration:stream=codec_type,avg_frame_rate",
            "-of",
            "json",
        ])
        .arg(path)
        .output()
        .map_err(|_| "Media playback requires FFmpeg and ffplay.".to_string())?;
    if !output.status.success() {
        return Err("This file is unavailable or unsupported.".into());
    }
    let json: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|_| "Could not read media information.".to_string())?;
    let duration = json["format"]["duration"]
        .as_str()
        .and_then(|s| s.parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v > 0.0)
        .ok_or("Could not read the media duration.")?;
    let audio = json["streams"]
        .as_array()
        .is_some_and(|streams| streams.iter().any(|s| s["codec_type"] == "audio"));
    let fps=json["streams"].as_array().into_iter().flatten().find(|s|s["codec_type"]=="video")
        .and_then(|s|s["avg_frame_rate"].as_str()).and_then(|s|s.split_once('/')).and_then(|(a,b)|Some(a.parse::<f32>().ok()?/b.parse::<f32>().ok()?))
        .filter(|v|v.is_finite() && *v>0.0).unwrap_or(30.0);
    Ok(Info { duration, audio, fps })
}

#[cfg(all(test,feature="synthetic-media-tests"))]
fn image(bytes: &[u8]) -> slint::Image {
    slint::Image::from_rgba8(
        slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(bytes, WIDTH, HEIGHT),
    )
}
fn time(seconds: f32) -> String {
    let seconds = seconds.max(0.0) as u64;
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

struct StillFrame { width: u32, height: u32, bytes: Vec<u8> }
impl StillFrame {
    fn video(bytes: Vec<u8>) -> Self { Self { width: WIDTH, height: HEIGHT, bytes } }
    fn image(&self) -> slint::Image {
        slint::Image::from_rgba8(slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&self.bytes, self.width, self.height))
    }
}
fn still_original(path: &Path) -> Result<StillFrame, String> {
    let pixels=screenshare::media_types::original_image(path)?;
    Ok(StillFrame {width:pixels.width(),height:pixels.height(),bytes:pixels.into_raw()})
}
fn still_preview(path: &Path) -> Result<StillFrame, String> {
    let frame=still_original(path)?;
    let pixels=image::RgbaImage::from_raw(frame.width,frame.height,frame.bytes).ok_or("Invalid image")?;
    let pixels=chat_image_preview(pixels);
    Ok(StillFrame{width:pixels.width(),height:pixels.height(),bytes:pixels.into_raw()})
}
pub(crate) fn browse_thumbnail(
    path: &Path,
    kind: &str,
) -> Result<slint::SharedPixelBuffer<slint::Rgba8Pixel>, String> {
    let still = (kind == "image").then(|| screenshare::media_types::original_image(path).ok()).flatten();
    let pixels = match still {
        Some(pixels) => pixels,
        None => image::RgbaImage::from_raw(WIDTH, HEIGHT, preview(path)?)
            .ok_or("Invalid video preview")?,
    };
    let pixels = image::DynamicImage::ImageRgba8(pixels).thumbnail(200, 124).into_rgba8();
    Ok(slint::SharedPixelBuffer::clone_from_slice(
        pixels.as_raw(),
        pixels.width(),
        pixels.height(),
    ))
}

fn original_decoder(path:&Path, position:f32) -> Command {
    let mut cmd=crate::process::command("ffmpeg");
    cmd.args(["-v","error","-nostdin","-threads","2","-ss",&position.to_string()]).arg("-i").arg(path)
        .args(["-an","-pix_fmt","rgba","-threads","2","-f","rawvideo"]);
    cmd.stdin(Stdio::null()).stderr(Stdio::null()); cmd
}
fn playback_decoder(path: &Path, position: f32, fps: f32) -> Command {
    let mut command = original_decoder(path, position);
    // Raw pixels carry no timestamps. Normalize VFR input to the same cadence
    // used by the presentation clock, rather than assuming uniform input PTS.
    command.args(["-vf", &format!("fps={fps}")]);
    command
}
fn original_frame(path:&Path, position:f32) -> Result<StillFrame,String> {
    let output=crate::process::command("ffmpeg").args(["-v","error","-nostdin","-threads","2","-ss",&position.to_string()])
        .arg("-i").arg(path).args(["-frames:v","1","-f","image2pipe","-vcodec","png","pipe:1"]).output().map_err(|e|e.to_string())?;
    if !output.status.success() {return Err("Original media could not be decoded.".into());}
    let mut reader=image::ImageReader::new(std::io::Cursor::new(output.stdout)).with_guessed_format().map_err(|e|e.to_string())?;
    let mut limits=image::Limits::default(); limits.max_alloc=Some(256*1024*1024); reader.limits(limits);
    let pixels=reader.decode().map_err(|e|e.to_string())?.into_rgba8();
    Ok(StillFrame{width:pixels.width(),height:pixels.height(),bytes:pixels.into_raw()})
}

enum Event {
    Loaded(u64, Result<(Info, Option<StillFrame>), String>),
    Frame(u64, Vec<u8>),
}
#[derive(Default)]
struct VideoFrames {
    generation: u64,
    latest: Option<slint::SharedPixelBuffer<slint::Rgba8Pixel>>,
}

fn pump_video(
    mut input: impl Read,
    size: (u32, u32),
    fps: f32,
    generation: u64,
    frames: &Mutex<VideoFrames>,
) -> std::io::Result<()> {
    let mut started = None;
    let mut count = 0u64;
    loop {
        let mut frame = slint::SharedPixelBuffer::new(size.0, size.1);
        input.read_exact(frame.make_mut_bytes())?;
        // Decoder startup must not create an overdue burst of initial frames.
        let start = *started.get_or_insert_with(Instant::now);
        let due = start + Duration::from_secs_f64(count as f64 / fps as f64);
        if let Some(delay) = due.checked_duration_since(Instant::now()) {
            std::thread::sleep(delay);
        }
        let mut slot = frames.lock().unwrap();
        if slot.generation != generation { return Ok(()); }
        // A slow UI needs the current picture, not a backlog of stale frames.
        slot.latest = Some(frame);
        count += 1;
    }
}

struct Player {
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
    frames: Arc<Mutex<VideoFrames>>,
    sender: mpsc::SyncSender<Event>,
}

const PCM_BYTES_PER_SECOND: u64 = 48_000 * 2 * 2;
const AUDIO_LEAD: Duration = Duration::from_millis(80);

fn audio_write_offset(bytes_written: u64) -> Duration {
    Duration::from_secs_f64(bytes_written as f64 / PCM_BYTES_PER_SECOND as f64)
        .saturating_sub(AUDIO_LEAD)
}

// Give the output a small PCM lead so scheduler wake-up jitter does not starve
// the audio device. Keep deadlines tied to sample count to avoid accumulating it.
fn pump_audio(
    mut input: impl std::io::Read,
    mut output: impl std::io::Write,
    gain: &AtomicU32,
) -> std::io::Result<()> {
    let mut block = [0u8; 1920]; // 48 kHz, stereo, signed 16-bit.
    let mut start = None;
    let mut written = 0;
    loop {
        let mut length = 0;
        while length < block.len() {
            let read = input.read(&mut block[length..])?;
            if read == 0 { break; }
            length += read;
        }
        if length == 0 { return Ok(()); }
        let due = *start.get_or_insert_with(Instant::now) + audio_write_offset(written);
        if let Some(delay) = due.checked_duration_since(Instant::now()) {
            std::thread::sleep(delay);
        }
        let level = gain.load(Ordering::Acquire).min(100) as f32 / 100.0;
        for sample in block[..length].chunks_exact_mut(2) {
            let value = i16::from_le_bytes([sample[0], sample[1]]);
            sample.copy_from_slice(&((value as f32 * level).round() as i16).to_le_bytes());
        }
        output.write_all(&block[..length])?;
        written += length as u64;
    }
}

impl Player {
    fn position(&self) -> f32 {
        (self.offset
            + self
                .started
                .map(|t| t.elapsed().as_secs_f32())
                .unwrap_or(0.0))
        .min(self.duration)
    }
    fn stop(&mut self) {
        self.offset = self.position();
        self.started = None;
        self.generation += 1;
        *self.frames.lock().unwrap() = VideoFrames { generation: self.generation, latest: None };
        for child in [&mut self.audio, &mut self.audio_source, &mut self.video] {
            if let Some(mut child) = child.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
    fn play(&mut self, volume: f32) -> Result<(), String> {
        self.stop();
        if self.offset >= self.duration {
            self.offset = 0.0;
        }
        self.gain.store(volume.clamp(0.0,100.0) as u32,Ordering::Release);
        if self.has_audio {
            let mut output=crate::process::command("ffplay").args(["-nodisp","-autoexit","-loglevel","error","-nostats","-probesize","32","-analyzeduration","0","-f","s16le","-ar","48000","-ch_layout","stereo","-i","pipe:0"])
                .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|_|"Audio playback requires FFplay.")?;
            let source=crate::process::command("ffmpeg").args(["-v","error","-nostdin","-threads","1","-ss",&self.offset.to_string()]).arg("-i").arg(&self.path)
                .args(["-vn","-f","s16le","-ar","48000","-ac","2","pipe:1"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
            let mut source=match source {Ok(source)=>source,Err(_)=>{let _=output.kill();let _=output.wait();return Err("Audio decoding requires FFmpeg.".into());}};
            let input=source.stdout.take().unwrap();let sink=output.stdin.take().unwrap();let gain=self.gain.clone();
            std::thread::spawn(move || { let _ = pump_audio(input, sink, &gain); });
            self.audio=Some(output);self.audio_source=Some(source);
        }
        if kind(&self.path) == "video" {
            let fps = self.fps.clamp(1.0, 60.0);
            let mut cmd = playback_decoder(&self.path, self.offset, fps);
            let mut child = match cmd.arg("pipe:1").stdout(Stdio::piped()).spawn() {
                Ok(child) => child,
                Err(_) => {
                    self.stop();
                    return Err("Video playback requires FFmpeg.".into());
                }
            };
            let output = child.stdout.take().unwrap();
            let frames = self.frames.clone();
            let generation = self.generation;
            let size = (self.width, self.height);
            std::thread::spawn(move || {
                let _ = pump_video(output, size, fps, generation, &frames);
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
    _timer: Rc<slint::Timer>,
    _player: Rc<RefCell<Player>>,
    _fullscreen_previous: Rc<Cell<Option<bool>>>,
    _app: slint::Weak<AppWindow>,
}
impl Drop for Runtime {
    fn drop(&mut self) {
        self._player.borrow_mut().stop();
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

fn update_preview_rows<T: Clone + 'static>(
    model: &ModelRc<T>,
    mut update: impl FnMut(&mut T) -> bool,
) -> Option<ModelRc<T>> {
    if let Some(rows) = model.as_any().downcast_ref::<VecModel<T>>() {
        for (index, mut row) in rows.iter().enumerate() {
            if update(&mut row) {
                rows.set_row_data(index, row);
            }
        }
        None
    } else {
        let mut rows: Vec<_> = model.iter().collect();
        let mut changed = false;
        for row in &mut rows {
            changed |= update(row);
        }
        changed.then(|| ModelRc::new(VecModel::from(rows)))
    }
}

pub fn setup(app: &AppWindow) -> Runtime {
    let fullscreen_previous = Rc::new(Cell::new(None));
    let timer = Rc::new(slint::Timer::default());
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
    let player = Rc::new(RefCell::new(Player {
        conversation: String::new(),
        path: PathBuf::new(),
        generation: 0,
        duration: 0.0,
        offset: 0.0,
        started: None,
        has_audio: false,
        width: WIDTH, height: HEIGHT, fps:30.0,
        audio: None,
        audio_source: None,
        gain: Arc::new(AtomicU32::new(80)),
        video: None,
        frames: Arc::new(Mutex::new(VideoFrames::default())),
        sender,
    }));
    let weak = app.as_weak();
    let state = player.clone();
    let previous = fullscreen_previous.clone();
    let media_timer = Rc::downgrade(&timer);
    app.on_chat_open_media(move |path| {
        let Some(app) = weak.upgrade() else { return };
        let path = PathBuf::from(path.as_str());
        if kind(&path) == "file" {
            return;
        }
        exit_fullscreen(&app, &previous);
        let mut player = state.borrow_mut();
        player.stop();
        player.path = path.clone();
        player.conversation = app.get_chat_active_id().to_string();
        player.duration = 0.0;
        player.offset = 0.0;
        let generation = player.generation;
        let sender = player.sender.clone();
        app.set_media_filename(
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
                .into(),
        );
        app.set_media_kind(kind(&path).into());
        app.set_media_standalone(
            app.get_chat_draft_attachments()
                .iter()
                .any(|a| a.path.as_str() == path.to_string_lossy()),
        );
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
        if let Some(timer) = media_timer.upgrade() {
            timer.set_interval(ACTIVE_INTERVAL);
        }
        app.set_media_loading(true);
        app.set_media_error("".into());
        app.set_media_playing(false);
        app.set_media_frame(slint::Image::default());
        app.set_media_duration(0.0);
        app.set_media_position(0.0);
        app.set_media_time("00:00 / 00:00".into());
        std::thread::spawn(move || {
            let loaded = if kind(&path) == "image" {
                still_original(&path).or_else(|_| original_frame(&path,0.0)).map(|frame| {
                    (
                        Info {
                            duration: 0.0,
                            audio: false, fps:30.0,
                        },
                        Some(frame),
                    )
                })
            } else {
                probe(&path).and_then(|info| {
                    if kind(&path) == "video" {
                        original_frame(&path,0.0).map(|frame| (info,Some(frame)))
                    } else {
                        Ok((info, None))
                    }
                })
            };
            let _ = sender.send(Event::Loaded(generation, loaded));
        });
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
            let sender = player.sender.clone();
            std::thread::spawn(move || {
                if let Ok(frame)=original_frame(&path,offset) { let _=sender.send(Event::Frame(generation,frame.bytes)); }
            });
        }
    });
    let weak = app.as_weak();
    let state = player.clone();
    app.on_media_volume_edited(move || {
        let Some(app) = weak.upgrade() else { return };
        let volume = app.get_media_volume().clamp(0.0, 100.0);
        state.borrow().gain.store(volume as u32, Ordering::Release);
        app.global::<ChatAudio>().set_volume(volume);
    });
    let weak = app.as_weak();
    let state = player.clone();
    let previous = fullscreen_previous.clone();
    app.on_media_dismissed(move || {
        state.borrow_mut().stop();
        if let Some(app) = weak.upgrade() {
            exit_fullscreen(&app, &previous);
            app.set_media_open(false);
            app.set_media_playing(false);
            app.global::<ChatAudio>().set_path("".into());
            app.set_media_frame(slint::Image::default());
            app.global::<ChatAudio>().set_frame(slint::Image::default());
        }
    });

    let (thumb_sender, thumb_receiver) = mpsc::sync_channel::<SharedString>(1);
    let (result_sender, result_receiver) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
        while let Ok(path) = thumb_receiver.recv() {
            let file = Path::new(path.as_str());
            let frame = if kind(file) == "image" {
                still_preview(file).or_else(|_| preview(file).map(StillFrame::video))
            } else {
                preview(file).map(StillFrame::video)
            };
            if result_sender.send((path, frame)).is_err() {
                break;
            }
        }
    });
    let mut previews = HashMap::<SharedString, slint::Image>::new();
    let mut retry_after = HashMap::<SharedString, Instant>::new();
    let mut paths = HashSet::new();
    let mut preview_paths = HashSet::new();
    let mut candidates = Vec::new();
    let mut thumbnail_in_flight = false;
    let mut next_retry = None;
    let mut last_revision = None;
    let mut last_models = None;
    let mut last_time = None;
    let weak = app.as_weak();
    let state = player.clone();
    let previous = fullscreen_previous.clone();
    let timer_handle = Rc::downgrade(&timer);
    timer.start(
        slint::TimerMode::Repeated,
        IDLE_INTERVAL,
        move || {
            let Some(app) = weak.upgrade() else { return };
            app.set_media_pixel_ratio(app.window().scale_factor());
            let model = app.get_chat_messages();
            let drafts = app.get_chat_draft_attachments();
            let revision = app.get_chat_content_revision();
            // Chat updates rows in place to preserve input and scroll state.
            let content_changed = last_revision != Some(revision)
                || last_models.as_ref() != Some(&(model.clone(), drafts.clone()));
            if content_changed {
                last_revision = Some(revision);
                last_models = Some((model.clone(), drafts.clone()));
                paths.clear();
                preview_paths.clear();
                candidates.clear();
                let mut add = |path: SharedString, kind: &str| {
                    if path.is_empty() {
                        return;
                    }
                    paths.insert(path.clone());
                    if matches!(kind, "image" | "video") && preview_paths.insert(path.clone()) {
                        candidates.push(path);
                    }
                };
                for file in drafts.iter() {
                    add(file.path, file.kind.as_str());
                }
                for message in (0..model.row_count()).rev().filter_map(|row| model.row_data(row)) {
                    add(message.attachment_path, message.attachment_kind.as_str());
                    for file in message.extra_attachments.iter() {
                        add(file.path, file.kind.as_str());
                    }
                }
                previews.retain(|path, _| preview_paths.contains(path));
                retry_after.retain(|path, _| preview_paths.contains(path));
                next_retry = None;
            }
            let mut preview_changed = false;
            if let Ok((path, result)) = result_receiver.try_recv() {
                thumbnail_in_flight = false;
                next_retry = None;
                if preview_paths.contains(&path) {
                    match result {
                        Ok(frame) => {
                            retry_after.remove(&path);
                            previews.insert(path, frame.image());
                            preview_changed = true;
                        }
                        Err(_) => {
                            retry_after.insert(path, Instant::now() + Duration::from_secs(30));
                        }
                    }
                }
            }
            if app.get_page() == 1 && !thumbnail_in_flight {
                let now = Instant::now();
                if next_retry.is_none_or(|retry| now >= retry) {
                    if let Some(path) = candidates.iter().find(|path| {
                        !previews.contains_key(*path)
                            && retry_after.get(*path).is_none_or(|until| now >= *until)
                    }) {
                        thumbnail_in_flight = thumb_sender.try_send(path.clone()).is_ok();
                    } else {
                        next_retry = Some(retry_after.values().copied().min()
                            .unwrap_or(now + Duration::from_secs(30)));
                    }
                }
            }
            if (content_changed || preview_changed) && !previews.is_empty() {
                let update_attachment = |file: &mut crate::ChatAttachment| {
                    if let Some(preview) = previews.get(&file.path) {
                        if file.preview != *preview {
                            file.preview = preview.clone();
                            return true;
                        }
                    }
                    false
                };
                let replacement = update_preview_rows(&model, |message| {
                    let mut changed = false;
                    if let Some(preview) = previews.get(&message.attachment_path) {
                        if message.attachment_preview != *preview {
                            message.attachment_preview = preview.clone();
                            changed = true;
                        }
                    }
                    if let Some(extras) = update_preview_rows(&message.extra_attachments, update_attachment) {
                        message.extra_attachments = extras;
                        changed = true;
                    }
                    changed
                });
                if let Some(messages) = replacement {
                    app.set_chat_messages(messages);
                }
                if let Some(drafts) = update_preview_rows(&drafts, update_attachment) {
                    app.set_chat_draft_attachments(drafts);
                }
            }
            if let Some(timer) = timer_handle.upgrade() {
                let interval = if app.get_media_open() || thumbnail_in_flight {
                    ACTIVE_INTERVAL
                } else {
                    IDLE_INTERVAL
                };
                if timer.interval() != interval {
                    timer.set_interval(interval);
                }
            }
            if !app.get_media_open() && last_time.is_none() {
                for _ in receiver.try_iter() {}
                return;
            }
            let mut player = state.borrow_mut();
            if app.get_media_open()
                && (app.get_page() != 1
                    || app.get_chat_active_id().as_str() != player.conversation
                    || !paths.contains(player.path.to_string_lossy().as_ref()))
            {
                exit_fullscreen(&app, &previous);
                player.stop();
                app.set_media_open(false);
                app.set_media_playing(false);
                app.global::<ChatAudio>().set_path("".into());
                app.set_media_frame(slint::Image::default());
                app.global::<ChatAudio>().set_frame(slint::Image::default());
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
                                player.fps=info.fps;
                                if let Some(frame)=&frame { player.width=frame.width; player.height=frame.height; }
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
                            && frame.len() == player.width as usize * player.height as usize * 4
                            && app.get_media_open() =>
                    {
                        app.set_media_frame(StillFrame{width:player.width,height:player.height,bytes:frame}.image())
                    }
                    _ => {}
                }
            }
            let latest = player.frames.lock().unwrap().latest.take();
            if let Some(frame) = latest.filter(|_| app.get_media_open()) {
                app.set_media_frame(slint::Image::from_rgba8(frame));
            }
            if let Some(started) = player.started {
                let player = &mut *player;
                let status = |child: &mut Option<Child>| {
                    child.as_mut().and_then(|child| child.try_wait().ok().flatten())
                };
                let audio = status(&mut player.audio);
                let failure = [audio, status(&mut player.audio_source), status(&mut player.video)]
                    .into_iter().flatten().any(|status| !status.success());
                if failure {
                    player.stop();
                    app.set_media_error(
                        "Playback failed. Check that the file and your audio device are available."
                            .into(),
                    );
                    app.set_media_playing(false);
                } else if player.position() >= player.duration
                    && (player.audio.is_none() || audio.is_some()
                        || player.offset + started.elapsed().as_secs_f32() >= player.duration + 1.0)
                {
                    player.stop();
                    player.offset = player.duration;
                    app.set_media_playing(false);
                }
            }
            if app.get_media_open() {
                let position = player.position();
                app.set_media_position(position);
                let seconds = (player.generation, position as u64, player.duration as u64);
                if last_time != Some(seconds) {
                    last_time = Some(seconds);
                    app.set_media_time(format!("{} / {}", time(position), time(player.duration)).into());
                }
            } else {
                last_time = None;
            }
            let audio = app.global::<ChatAudio>();
            audio.set_frame(app.get_media_frame());
            audio.set_playing(app.get_media_playing());
            audio.set_loading(app.get_media_loading());
            audio.set_error(app.get_media_error());
            audio.set_duration(app.get_media_duration());
            audio.set_position(app.get_media_position());
            audio.set_time(app.get_media_time());
        },
    );
    Runtime {
        _timer: timer,
        _player: player,
        _fullscreen_previous: fullscreen_previous,
        _app: app.as_weak(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbnails_follow_in_place_attachment_changes() {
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
        slint::platform::set_platform(Box::new(Headless(window))).unwrap();
        let app = AppWindow::new().unwrap();
        app.set_page(1);
        let runtime = setup(&app);
        assert_eq!(runtime._timer.interval(), IDLE_INTERVAL);
        let directory = tempfile::tempdir().unwrap();
        let attachment = |name: &str, width| {
            let path = directory.path().join(name);
            image::RgbaImage::new(width, 10).save(&path).unwrap();
            crate::ChatAttachment {
                path: path.to_string_lossy().as_ref().into(),
                kind: "image".into(),
                ..Default::default()
            }
        };
        let primary = attachment("primary.png", 12);
        let extra = attachment("extra.png", 16);
        let extras = Rc::new(VecModel::from(vec![extra]));
        let messages = Rc::new(VecModel::from(vec![crate::ChatMessage {
            attachment_path: primary.path,
            attachment_kind: primary.kind,
            extra_attachments: extras.clone().into(),
            ..Default::default()
        }]));
        app.set_chat_messages(messages.clone().into());
        let wait_for = |expected| {
            let deadline = Instant::now() + Duration::from_secs(3);
            while Instant::now() < deadline {
                slint::platform::update_timers_and_animations();
                if extras.row_data(0).unwrap().preview.size().width == expected
                    && messages.row_data(0).unwrap().attachment_preview.size().width == 12
                {
                    return;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            panic!("thumbnail updates did not reach both existing models");
        };
        wait_for(16);
        assert_eq!(runtime._timer.interval(), IDLE_INTERVAL);
        extras.set_row_data(0, attachment("replacement.png", 24));
        app.set_chat_content_revision(1);
        wait_for(24);
    }

    #[test]
    fn video_startup_is_paced_and_slow_consumers_get_the_latest_frame() {
        struct SlowStartup { bytes: std::io::Cursor<Vec<u8>>, first: bool }
        impl Read for SlowStartup {
            fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
                if self.first {
                    self.first = false;
                    std::thread::sleep(Duration::from_millis(80));
                }
                self.bytes.read(buffer)
            }
        }
        let source = SlowStartup {
            bytes: std::io::Cursor::new((0u8..6).flat_map(|n| [n; 4]).collect()), first: true,
        };
        let slot = Mutex::new(VideoFrames::default());
        let start = Instant::now();
        let result = pump_video(source, (1, 1), 50.0, 0, &slot);
        assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::UnexpectedEof);
        assert!(start.elapsed() >= Duration::from_millis(175),
            "decoder startup must not collapse the first frames into a catch-up burst");
        assert_eq!(slot.lock().unwrap().latest.take().unwrap().as_bytes(), &[5; 4],
            "after a UI stall, present the newest frame rather than the oldest queued frame");
        let frame = slint::SharedPixelBuffer::clone_from_slice(&[99u8; 4], 1, 1);
        *slot.lock().unwrap() = VideoFrames { generation: 1, latest: Some(frame) };
        pump_video([0u8; 4].as_slice(), (1, 1), 50.0, 0, &slot).unwrap();
        assert_eq!(slot.lock().unwrap().latest.as_ref().unwrap().as_bytes(), &[99; 4],
            "a stopped or sought decoder cannot replace the new playback frame");
    }

    #[test]
    fn playback_decoder_emits_frames_at_the_presentation_cadence() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("cadence.mkv");
        let status = crate::process::command("ffmpeg")
            .args(["-v", "error", "-nostdin", "-f", "lavfi", "-i", "testsrc2=s=64x64:r=10:d=1", "-c:v", "ffv1", "-threads", "1"])
            .arg(&path).status().unwrap();
        assert!(status.success());
        let decoded = playback_decoder(&path, 0.0, 30.0).arg("pipe:1").output().unwrap();
        assert!(decoded.status.success());
        assert_eq!(decoded.stdout.len(), 30 * 64 * 64 * 4,
            "the raw frame cadence must agree with the playback clock");
    }

    #[test]
    fn volume_changes_reach_the_next_pcm_block_without_pause() {
        struct Sink<'a> { gain: &'a AtomicU32, values: Vec<i16> }
        impl std::io::Write for Sink<'_> {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.values.push(i16::from_le_bytes([bytes[0], bytes[1]]));
                self.gain.store(if self.values.len() == 1 { 25 } else { 0 }, Ordering::Release);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
        }
        let gain = AtomicU32::new(100);
        let input = [1000i16.to_le_bytes(); 960 * 3].concat();
        let mut sink = Sink { gain: &gain, values: vec![] };
        pump_audio(input.as_slice(), &mut sink, &gain).unwrap();
        assert_eq!(sink.values, [1000, 250, 0]);
        assert_eq!(audio_write_offset(1_920 * 8), Duration::ZERO);
        assert_eq!(audio_write_offset(1_920 * 9), Duration::from_millis(10));
        assert_eq!(audio_write_offset(PCM_BYTES_PER_SECOND * 60), Duration::from_millis(59_920));
    }

    #[test]
    fn audio_starts_with_a_short_lead_and_paces_the_rest() {
        struct Sink(Vec<Instant>);
        impl std::io::Write for Sink {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.push(Instant::now());
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
        }
        let input = [0; 1_920 * 14];
        let mut sink = Sink(Vec::new());
        pump_audio(input.as_slice(), &mut sink, &AtomicU32::new(100)).unwrap();
        assert_eq!(sink.0.len(), 14);
        assert!(sink.0[13].duration_since(sink.0[0]) >= Duration::from_millis(45));
    }
    #[test]
    fn repair_photo_zoom_controls_use_original_pixels() {
        use slint::platform::{Platform,WindowAdapter,WindowEvent,PointerEventButton,software_renderer::{MinimalSoftwareWindow,RepaintBufferType}};
        struct Headless(Rc<MinimalSoftwareWindow>);impl Platform for Headless{fn create_window_adapter(&self)->Result<Rc<dyn WindowAdapter>,slint::PlatformError>{Ok(self.0.clone())}}
        let window=MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();let app=AppWindow::new().unwrap();app.set_login_visible(false);app.set_page(1);
        window.set_size(slint::LogicalSize::new(1200.0,800.0));app.set_media_open(true);app.set_media_kind("image".into());app.set_media_frame(slint::Image::from_rgba8(slint::SharedPixelBuffer::new(3840,2160)));app.show().unwrap();
        let mut pixels=vec![slint::platform::software_renderer::Rgb565Pixel::default();1200*800];window.draw_if_needed(|renderer|{renderer.render(&mut pixels,1200);});
        let position=slint::LogicalPosition::new(300.0,127.0);window.dispatch_event(WindowEvent::PointerPressed{position,button:PointerEventButton::Left});window.dispatch_event(WindowEvent::PointerReleased{position,button:PointerEventButton::Left});
        assert!(app.get_media_zoom()>1.0,"The actual visible + control must increase magnification");assert_eq!(app.get_media_frame().size().width,3840);
        let _runtime = setup(&app);
        app.global::<ChatAudio>().set_frame(app.get_media_frame());
        app.invoke_media_dismissed();
        assert_eq!(app.get_media_frame().size().width, 0, "closing media must release the original frame");
        assert_eq!(app.global::<ChatAudio>().get_frame().size().width, 0, "inline playback must release its frame too");
    }
    #[test]
    fn repair_volume_adjustment_keeps_video_process_and_clock_running() {
        let directory=tempfile::tempdir().unwrap();let path=directory.path().join("with-audio.mkv");let status=crate::process::command("ffmpeg").args(["-v","error","-nostdin","-f","lavfi","-i","testsrc2=s=64x64:r=30:d=3","-f","lavfi","-i","sine=frequency=440:sample_rate=48000:duration=3","-c:v","ffv1","-c:a","pcm_s16le","-threads","1"]).arg(&path).status().unwrap();assert!(status.success());
        let (sender,_receiver)=mpsc::sync_channel(3);let mut player=Player{conversation:"fixture".into(),path,generation:0,duration:3.0,offset:0.0,started:None,has_audio:true,width:64,height:64,fps:30.0,audio:None,audio_source:None,gain:Arc::new(AtomicU32::new(100)),video:None,frames:Arc::new(Mutex::new(VideoFrames::default())),sender};
        player.play(100.0).unwrap();let id=player.video.as_ref().unwrap().id();let generation=player.generation;
        std::thread::sleep(Duration::from_millis(100));let start=player.position();let mut count=0;
        for gain in [80,40,0,100,30,70]{player.gain.store(gain,Ordering::Release);std::thread::sleep(Duration::from_millis(60));count+=usize::from(player.frames.lock().unwrap().latest.take().is_some());}
        assert!(player.audio.as_mut().unwrap().try_wait().unwrap().is_none(),"Audio sink must remain running");assert_eq!(player.video.as_ref().unwrap().id(),id);assert_eq!(player.generation,generation);assert!(player.position()>start+0.25);assert!(count>3);player.stop();
    }
    #[test]
    fn delivery_legacy_photo_keeps_native_detail_and_aspect_ratio() {
        let directory = tempfile::tempdir().unwrap();
        let photo = directory.path().join("legacy.bin");
        let original = image::RgbaImage::from_fn(3840,2160,|x,y| {
            let value = if (x+y)%2 == 0 { 20 } else { 220 };
            image::Rgba([value,50,140,255])
        });
        original.save_with_format(&photo,image::ImageFormat::Png).unwrap();
        assert_eq!(kind(&photo),"image");
        let frame = still_original(&photo).unwrap();
        assert_eq!((frame.width,frame.height),(3840,2160));
        assert_eq!(frame.bytes,original.into_raw());
        let decoded=frame.image();
        assert_eq!((decoded.size().width,decoded.size().height),(3840,2160));
        let video=directory.path().join("original.mkv");
        let status=crate::process::command("ffmpeg").args(["-v","error","-nostdin","-i"]).arg(&photo).args(["-frames:v","1","-c:v","ffv1","-pix_fmt","bgra"]).arg(&video).status().unwrap();
        assert!(status.success());
        let thumbnail = browse_thumbnail(&video, "video").unwrap();
        assert_eq!((thumbnail.width(), thumbnail.height()), (200, 113));

        let full=original_frame(&video,0.0).unwrap();assert_eq!((full.width,full.height),(3840,2160));assert_eq!(full.bytes,frame.bytes);
        let playback=original_decoder(&video,0.0).args(["-frames:v","1","pipe:1"]).output().unwrap();assert!(playback.status.success());assert_eq!(playback.stdout,frame.bytes);
        let thumb=still_preview(&photo).unwrap();assert_eq!((thumb.width,thumb.height),(640,360));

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
        std::thread::sleep(Duration::from_millis(100));
        slint::platform::update_timers_and_animations();
        window.request_redraw();
        window.draw_if_needed(|renderer| {
            renderer.render(&mut pixels, 1000);
        });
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
            "progress updates must not swallow the pressed attachment"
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
