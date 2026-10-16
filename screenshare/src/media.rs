//! Local attachment previews. FFmpeg decodes pixels; Slint displays them inside
//! the app. ffplay runs audio-only, with no external player window.
use crate::{AppWindow, ChatAudio};
use screenshare::media_types::chat_image_preview;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    rc::Rc,
    sync::{mpsc,Arc,atomic::{AtomicU32,Ordering}},
    time::{Duration, Instant},
};

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
const FRAME_BYTES: usize = WIDTH as usize * HEIGHT as usize * 4;

pub fn kind(path: &Path) -> &'static str { screenshare::media_types::path(path) }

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
    let output = crate::process::local_media_command("ffprobe")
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
fn original_decoder(path:&Path, position:f32) -> Command {
    let mut cmd=crate::process::local_media_command("ffmpeg");
    cmd.args(["-v","error","-nostdin","-threads","2","-ss",&position.to_string()]).arg("-i").arg(path)
        .args(["-an","-pix_fmt","rgba","-threads","2","-f","rawvideo"]);
    cmd.stdin(Stdio::null()).stderr(Stdio::null()); cmd
}
fn original_frame(path:&Path, position:f32) -> Result<StillFrame,String> {
    const ENCODED_LIMIT: u64 = 256 * 1024 * 1024;
    let mut child=crate::process::local_media_command("ffmpeg").args(["-v","error","-nostdin","-threads","2","-ss",&position.to_string()])
        .arg("-i").arg(path).args(["-frames:v","1","-f","image2pipe","-vcodec","png","pipe:1"])
        .stdin(Stdio::null()).stderr(Stdio::null()).stdout(Stdio::piped()).spawn().map_err(|e|e.to_string())?;
    let mut bytes = Vec::new();
    let read = child.stdout.take().unwrap().take(ENCODED_LIMIT + 1).read_to_end(&mut bytes);
    if read.is_err() || bytes.len() as u64 > ENCODED_LIMIT {
        let _ = child.kill();
        let _ = child.wait();
        return Err("Original media exceeds the preview memory budget.".into());
    }
    if !child.wait().map_err(|e| e.to_string())?.success() {return Err("Original media could not be decoded.".into());}
    let reader=image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|e|e.to_string())?;
    let pixels=screenshare::media_types::decode_original(reader)?;
    Ok(StillFrame{width:pixels.width(),height:pixels.height(),bytes:pixels.into_raw()})
}

enum Event {
    Loaded(u64, Result<(Info, Option<StillFrame>), String>),
    Frame(u64, Vec<u8>),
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
    sender: mpsc::SyncSender<Event>,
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
        if self.offset >= self.duration {
            self.offset = 0.0;
        }
        self.gain.store(volume.clamp(0.0,100.0) as u32,Ordering::Release);
        if self.has_audio {
            let mut output=crate::process::local_media_command("ffplay").args(["-nodisp","-autoexit","-loglevel","error","-nostats","-f","s16le","-ar","48000","-ch_layout","stereo","-i","pipe:0"])
                .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|_|"Audio playback requires FFplay.")?;
            let source=crate::process::local_media_command("ffmpeg").args(["-v","error","-nostdin","-ss",&self.offset.to_string()]).arg("-i").arg(&self.path)
                .args(["-vn","-f","s16le","-ar","48000","-ac","2","pipe:1"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
            let mut source=match source {Ok(source)=>source,Err(_)=>{let _=output.kill();let _=output.wait();return Err("Audio decoding requires FFmpeg.".into());}};
            let mut input=source.stdout.take().unwrap();let mut sink=output.stdin.take().unwrap();let gain=self.gain.clone();
            std::thread::spawn(move || {use std::io::Write; let mut block=[0u8;1920];loop{if input.read_exact(&mut block).is_err(){break;}let level=gain.load(Ordering::Acquire) as f32/100.0;
                for sample in block.chunks_exact_mut(2){let value=i16::from_le_bytes([sample[0],sample[1]]);let bytes=((value as f32*level).round() as i16).to_le_bytes();sample.copy_from_slice(&bytes);}
                if sink.write_all(&block).is_err(){break;}
            }});
            self.audio=Some(output);self.audio_source=Some(source);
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
            let frame_bytes=self.width as usize*self.height as usize*4;
            let fps=self.fps;
            std::thread::spawn(move || {
                let started = Instant::now();
                let mut count = 0;
                loop {
                    let mut frame = vec![0; frame_bytes];
                    if output.read_exact(&mut frame).is_err() {
                        break;
                    }
                    let due = Duration::from_secs_f64(count as f64 / fps as f64);
                    if let Some(delay) = due.checked_sub(started.elapsed()) {
                        std::thread::sleep(delay);
                    }
                    if matches!(
                        sender.try_send(Event::Frame(generation, frame)),
                        Err(mpsc::TrySendError::Disconnected(_))
                    ) {
                        break;
                    }
                    count += 1;
                }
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
        sender,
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
        state.borrow().gain.store(app.get_media_volume().clamp(0.0,100.0) as u32,Ordering::Release);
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
        }
    });

    let (thumb_sender, thumb_receiver) = mpsc::channel::<PathBuf>();
    let (result_sender, result_receiver) = mpsc::channel();
    std::thread::spawn(move || {
        while let Ok(path) = thumb_receiver.recv() {
            let frame = if kind(&path) == "image" {
                still_preview(&path).or_else(|_| preview(&path).map(StillFrame::video))
            } else { preview(&path).map(StillFrame::video) };
            if result_sender.send((path, frame)).is_err() {
                break;
            }
        }
    });
    let mut previews = HashMap::<PathBuf, slint::Image>::new();
    let mut requested = HashSet::new();
    let mut retry_after = HashMap::<PathBuf, Instant>::new();
    let weak = app.as_weak();
    let state = player.clone();
    let previous = fullscreen_previous.clone();
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(16),
        move || {
            let Some(app) = weak.upgrade() else { return };
            app.set_media_pixel_ratio(app.window().scale_factor());
            let model = app.get_chat_messages();
            let drafts = app.get_chat_draft_attachments();
            let mut visible_paths = HashSet::new();
            for message in model.iter() {
                if !message.attachment_path.is_empty()
                    && matches!(message.attachment_kind.as_str(), "image" | "video")
                {
                    visible_paths.insert(PathBuf::from(message.attachment_path.as_str()));
                }
                for file in message.extra_attachments.iter() {
                    if !file.path.is_empty() && matches!(file.kind.as_str(), "image" | "video") {
                        visible_paths.insert(PathBuf::from(file.path.as_str()));
                    }
                }
            }
            for file in drafts.iter() {
                if !file.path.is_empty() && matches!(file.kind.as_str(), "image" | "video") {
                    visible_paths.insert(PathBuf::from(file.path.as_str()));
                }
            }
            previews.retain(|path, _| visible_paths.contains(path));
            requested.retain(|path| visible_paths.contains(path));
            retry_after.retain(|path, _| visible_paths.contains(path));
            for path in &visible_paths {
                if !previews.contains_key(path)
                    && retry_after.get(path).is_none_or(|until| Instant::now() >= *until)
                    && requested.insert(path.clone()) {
                    let _ = thumb_sender.send(path.clone());
                }
            }
            for (path, result) in result_receiver
                .try_iter()
                .filter(|(path, _)| visible_paths.contains(path))
            {
                match result {
                    Ok(frame) => { previews.insert(path, frame.image()); }
                    Err(_) => {
                        requested.remove(&path);
                        retry_after.insert(path, Instant::now() + Duration::from_secs(30));
                    }
                }
            }
            let mut replacements = Vec::new();
            for (index, mut message) in model.iter().enumerate() {
                let mut changed = false;
                if message.attachment_kind == "image" || message.attachment_kind == "video" {
                    let path = Path::new(message.attachment_path.as_str());
                    if let Some(preview) = previews.get(path) {
                        if message.attachment_preview != *preview {
                            message.attachment_preview = preview.clone();
                            changed = true;
                        }
                    }
                }
                let mut files: Vec<_> = message.extra_attachments.iter().collect();
                for file in &mut files {
                    if let Some(preview) = previews.get(Path::new(file.path.as_str())) {
                        if file.preview != *preview {
                            file.preview = preview.clone();
                            changed = true;
                        }
                    }
                }
                if changed {
                    if let Some(rows) = message
                        .extra_attachments
                        .as_any()
                        .downcast_ref::<VecModel<crate::ChatAttachment>>()
                    {
                        for (index, file) in files.into_iter().enumerate() {
                            if rows.row_data(index).as_ref() != Some(&file) {
                                rows.set_row_data(index, file);
                            }
                        }
                    } else {
                        message.extra_attachments = ModelRc::new(VecModel::from(files));
                    }
                    replacements.push((index, message));
                }
            }
            if !replacements.is_empty() {
                if let Some(rows) = model
                    .as_any()
                    .downcast_ref::<VecModel<crate::ChatMessage>>()
                {
                    for (index, message) in replacements {
                        rows.set_row_data(index, message);
                    }
                } else {
                    let mut messages: Vec<_> = model.iter().collect();
                    for (index, message) in replacements {
                        messages[index] = message;
                    }
                    app.set_chat_messages(ModelRc::new(VecModel::from(messages)));
                }
            }
            let mut draft_files: Vec<_> = drafts.iter().collect();
            let mut draft_changed = false;
            for file in &mut draft_files {
                if let Some(preview) = previews.get(Path::new(file.path.as_str())) {
                    if file.preview != *preview {
                        file.preview = preview.clone();
                        draft_changed = true;
                    }
                }
            }
            if draft_changed {
                if let Some(rows) = drafts
                    .as_any()
                    .downcast_ref::<VecModel<crate::ChatAttachment>>()
                {
                    for (index, file) in draft_files.into_iter().enumerate() {
                        if rows.row_data(index).as_ref() != Some(&file) {
                            rows.set_row_data(index, file);
                        }
                    }
                } else {
                    app.set_chat_draft_attachments(ModelRc::new(VecModel::from(draft_files)));
                }
            }
            let mut player = state.borrow_mut();
            if app.get_media_open()
                && (app.get_page() != 1
                    || app.get_chat_active_id().as_str() != player.conversation
                    || !app.get_chat_messages().iter().any(|m| {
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
                } else if player.position() >= player.duration {
                    player.stop();
                    player.offset = player.duration;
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
        _player: player,
        _fullscreen_previous: fullscreen_previous,
        _app: app.as_weak(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repair_photo_zoom_controls_use_original_pixels() {
        use slint::platform::{Platform,WindowAdapter,WindowEvent,PointerEventButton,software_renderer::{MinimalSoftwareWindow,RepaintBufferType}};
        struct Headless(Rc<MinimalSoftwareWindow>);impl Platform for Headless{fn create_window_adapter(&self)->Result<Rc<dyn WindowAdapter>,slint::PlatformError>{Ok(self.0.clone())}}
        let window=MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();let app=AppWindow::new().unwrap();app.set_login_visible(false);app.set_page(1);
        window.set_size(slint::LogicalSize::new(1200.0,800.0));app.set_media_open(true);app.set_media_kind("image".into());app.set_media_frame(slint::Image::from_rgba8(slint::SharedPixelBuffer::new(3840,2160)));app.show().unwrap();
        let mut pixels=vec![slint::platform::software_renderer::Rgb565Pixel::default();1200*800];window.draw_if_needed(|renderer|{renderer.render(&mut pixels,1200);});
        let position=slint::LogicalPosition::new(300.0,127.0);window.dispatch_event(WindowEvent::PointerPressed{position,button:PointerEventButton::Left});window.dispatch_event(WindowEvent::PointerReleased{position,button:PointerEventButton::Left});
        assert!(app.get_media_zoom()>1.0,"The actual visible + control must increase magnification");assert_eq!(app.get_media_frame().size().width,3840);
    }
    #[test]
    fn repair_volume_adjustment_keeps_video_process_and_clock_running() {
        let directory=tempfile::tempdir().unwrap();let path=directory.path().join("with-audio.mkv");let status=crate::process::command("ffmpeg").args(["-v","error","-nostdin","-f","lavfi","-i","testsrc2=s=64x64:r=30:d=3","-f","lavfi","-i","sine=frequency=440:sample_rate=48000:duration=3","-c:v","ffv1","-c:a","pcm_s16le","-threads","1"]).arg(&path).status().unwrap();assert!(status.success());
        let (sender,receiver)=mpsc::sync_channel(3);let mut player=Player{conversation:"fixture".into(),path,generation:0,duration:3.0,offset:0.0,started:None,has_audio:true,width:64,height:64,fps:30.0,audio:None,audio_source:None,gain:Arc::new(AtomicU32::new(100)),video:None,sender};
        player.play(100.0).unwrap();let id=player.video.as_ref().unwrap().id();let generation=player.generation;
        std::thread::sleep(Duration::from_millis(100));let start=player.position();let mut count=0;
        for gain in [80,40,0,100,30,70]{player.gain.store(gain,Ordering::Release);std::thread::sleep(Duration::from_millis(60));count+=receiver.try_iter().count();}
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
        let full=original_frame(&video,0.0).unwrap();assert_eq!((full.width,full.height),(3840,2160));assert_eq!(full.bytes,frame.bytes);
        let playback=original_decoder(&video,0.0).args(["-frames:v","1","pipe:1"]).output().unwrap();assert!(playback.status.success());assert_eq!(playback.stdout,frame.bytes);
        let thumb=still_preview(&photo).unwrap();assert_eq!((thumb.width,thumb.height),(2048,1152));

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
