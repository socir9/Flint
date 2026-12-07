//! Native Android media playback and cached Slint frames. Decoder work runs on
//! one worker; bounded frame delivery avoids accumulating obsolete video frames.
use crate::{native, AppWindow, ChatAudio};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::mpsc,
    time::Duration,
};

pub fn kind(path: &Path) -> &'static str { screenshare::media_types::path(path) }
fn native_image(path: &str, preview: bool) -> Result<slint::Image, String> {
    let info: serde_json::Value = serde_json::from_str(&native::request("imageInfo", path)?)
        .map_err(|_| "Original image dimensions unavailable.")?;
    let width = info["width"].as_u64().filter(|value| (1..=16384).contains(value))
        .ok_or("Original image width unavailable.")?;
    let height = info["height"].as_u64().filter(|value| (1..=16384).contains(value))
        .ok_or("Original image height unavailable.")?;
    if width * height > 64 * 1024 * 1024 { return Err("Image exceeds the supported decoding budget.".into()); }
    let scale = if preview { (720.0 / width.max(height) as f64).min(1.0) } else { 1.0 };
    native::frame(path, 0, (width as f64 * scale).round().max(1.0) as u32,
        (height as f64 * scale).round().max(1.0) as u32)
}

enum Command {
    Open(String, u64, f32),
    Thumbnail(String),
    Stop,
    Shutdown,
}
enum Event {
    State(u64, String),
    Frame(u64, u32, u32, Vec<u8>),
    Thumbnail(String, u32, u32, Vec<u8>),
}
// Image is UI-thread-owned. Workers transfer RGBA bytes rather than Slint handles.
fn pixels(image: slint::Image) -> Vec<u8> {
    image
        .to_rgba8()
        .map(|p| p.as_bytes().to_vec())
        .unwrap_or_default()
}
fn image(bytes: &[u8], width: u32, height: u32) -> slint::Image {
    slint::Image::from_rgba8(slint::SharedPixelBuffer::clone_from_slice(bytes, width, height))
}
pub struct Runtime {
    _timer: slint::Timer,
    commands: mpsc::Sender<Command>,
}
impl Drop for Runtime {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Shutdown);
    }
}
pub fn setup(app: &AppWindow) -> Runtime {
    let (commands, receiver) = mpsc::channel();
    let (events, results) = mpsc::sync_channel(4);
    std::thread::spawn(move || {
        let mut active: Option<(String, u64, u32, u32)> = None;
        loop {
            match receiver.recv_timeout(Duration::from_millis(50)) {
                Ok(Command::Open(path, generation, volume)) => {
                    let result = native::request(
                        "mediaOpen",
                        &serde_json::json!({"path":path,"volume":volume,"nativeVideo":kind(Path::new(&path))=="video"}).to_string(),
                    );
                    if let Err(error) = result {
                        let _ = events.try_send(Event::State(
                            generation,
                            serde_json::json!({"error":error}).to_string(),
                        ));
                    }
                    let info=native::request("mediaInfo",&path).ok().and_then(|v|serde_json::from_str::<serde_json::Value>(&v).ok());
                    let dimensions=info.and_then(|v|Some((v["width"].as_u64()? as u32,v["height"].as_u64()? as u32)));
                    if kind(Path::new(&path))=="video" {
                        if let Some((width,height))=dimensions.filter(|(w,h)| *w>0 && *h>0 && (*w as u64)*(*h as u64)<=64*1024*1024) { active=Some((path,generation,width,height)); }
                        else { let _=events.try_send(Event::State(generation,serde_json::json!({"error":"Original video dimensions unavailable."}).to_string())); }
                    } else {active=Some((path,generation,0,0));}
                }
                Ok(Command::Thumbnail(path)) => {
                    if kind(Path::new(&path)) == "image" {
                        if let Ok(original) = screenshare::media_types::original_image(Path::new(&path)) {
                            let preview = image::DynamicImage::ImageRgba8(original)
                                .resize(720, 720, image::imageops::FilterType::Triangle)
                                .into_rgba8();
                            let _ = events.send(Event::Thumbnail(path, preview.width(), preview.height(), preview.into_raw()));
                        } else if let Ok(frame) = native_image(&path, true) {
                            // Native AVIF/HEIF decoding retains orientation and aspect ratio.
                            let size = frame.size();
                            let _ = events.send(Event::Thumbnail(path, size.width, size.height, pixels(frame)));
                        }
                    } else if let Ok(frame) = native::frame(&path, 0, 480, 270) {
                        let _ = events.send(Event::Thumbnail(path, 480, 270, pixels(frame)));
                    }
                }
                Ok(Command::Stop) => {
                    active = None;
                    let _ = native::request("mediaStop", "");
                }
                Ok(Command::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                    let _ = native::request("mediaStop", "");
                    break;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            if let Some((path, generation, width, height)) = &active {
                if let Ok(state) = native::request("mediaState", "") {
                    let json: serde_json::Value = serde_json::from_str(&state).unwrap_or_default();
                    if kind(Path::new(path)) == "video"
                        && !json["nativeVideo"].as_bool().unwrap_or(false)
                        && json["playing"].as_bool().unwrap_or(false)
                    {
                        if let Ok(frame) =
                            native::frame(path, json["position"].as_i64().unwrap_or(0), *width, *height)
                        {
                            let _ = events.try_send(Event::Frame(*generation, *width, *height, pixels(frame)));
                        }
                    }
                    let _ = events.try_send(Event::State(*generation, state));
                }
            }
        }
    });
    let generation = std::rc::Rc::new(std::cell::Cell::new(0u64));
    let weak = app.as_weak();
    let sender = commands.clone();
    let current = generation.clone();
    app.on_chat_open_media(move |path| {
        let Some(app) = weak.upgrade() else { return };
        let media_kind = kind(Path::new(path.as_str()));
        app.set_media_filename(
            Path::new(path.as_str())
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
                .into(),
        );
        if !matches!(media_kind, "image" | "audio" | "video") {
            return;
        }
        current.set(current.get().wrapping_add(1));
        let _ = sender.send(Command::Stop);
        app.window().set_fullscreen(false);
        let _ = native::request("fullscreen", "off");
        crate::media_state::reset(&app);
        app.set_mobile_drawer_open(false);
        if media_kind == "image" {
            match screenshare::media_types::original_image(Path::new(path.as_str()))
                .map(|pixels|slint::Image::from_rgba8(slint::SharedPixelBuffer::clone_from_slice(pixels.as_raw(),pixels.width(),pixels.height())))
                .or_else(|_| native_image(path.as_str(), false)) {
                Ok(frame) => {
                    app.set_media_frame(frame);
                    app.set_media_kind("image".into());
                    app.set_media_zoom(1.0);
        app.set_media_open(true);
                    app.global::<ChatAudio>().set_path(path);
                }
                Err(error) => app.set_chat_status(error.to_string().into()),
            }
            return;
        }
        app.set_media_kind(media_kind.into());
        app.set_media_open(true);
        app.set_media_loading(true);
        app.set_media_error("".into());
        app.set_media_frame(slint::Image::default());
        app.set_media_position(0.0);
        app.set_media_duration(0.0);
        app.global::<ChatAudio>().set_path(path.clone());
        let _ = sender.send(Command::Open(
            path.to_string(),
            current.get(),
            app.get_media_volume(),
        ));
    });
    let weak = app.as_weak();
    app.on_media_toggle(move || {
        if let Some(app) = weak.upgrade() {
            let _ = native::request(
                "mediaPlay",
                if app.get_media_playing() {
                    "pause"
                } else {
                    "play"
                },
            );
        }
    });
    let weak = app.as_weak();
    app.on_media_seek(move |value| {
        if let Some(app) = weak.upgrade() {
            if !value.is_finite() || app.get_media_loading() || !app.get_media_open() {
                return;
            }
            let _ = native::request(
                "mediaSeek",
                &((value.clamp(0.0, app.get_media_duration().max(0.0)) * 1000.0) as i64)
                    .to_string(),
            );
        }
    });
    let weak = app.as_weak();
    app.on_media_volume_edited(move || {
        if let Some(app) = weak.upgrade() {
            let value = app.get_media_volume();
            app.set_media_volume(value.clamp(0.0, 100.0));
            let _ = native::request("mediaVolume", &value.to_string());
        }
    });
    let weak = app.as_weak();
    let sender = commands.clone();
    let current = generation.clone();
    app.on_media_dismissed(move || {
        if let Some(app) = weak.upgrade() {
            let _ = sender.send(Command::Stop);
            app.window().set_fullscreen(false);
            current.set(current.get().wrapping_add(1));
            let _ = native::request("fullscreen", "off");
            crate::media_state::reset(&app);
        }
    });
    let weak = app.as_weak();
    app.on_media_fullscreen_toggled(move |path| {
        if let Some(app) = weak.upgrade() {
            if app.global::<ChatAudio>().get_path() != path {
                app.invoke_chat_open_media(path);
            }
            let enabled = !app.get_media_fullscreen();
            app.window().set_fullscreen(enabled);
            app.set_media_fullscreen(enabled);
            app.global::<ChatAudio>().set_fullscreen(enabled);
            let _ = native::request("fullscreen", if enabled { "on" } else { "off" });
        }
    });
    let weak = app.as_weak();
    app.global::<ChatAudio>()
        .on_fullscreen_toggled(move |path| {
            if let Some(app) = weak.upgrade() {
                app.invoke_media_fullscreen_toggled(path);
            }
        });
    let weak = app.as_weak();
    app.global::<ChatAudio>().on_open(move |path| {
        if let Some(app) = weak.upgrade() {
            if app.global::<ChatAudio>().get_path() != path {
                app.invoke_chat_open_media(path);
            } else {
                app.invoke_media_toggle();
            }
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
    let weak = app.as_weak();
    let sender = commands.clone();
    let mut requested = HashSet::new();
    let mut previews = HashMap::new();
    let mut visible = HashSet::new();
    let mut last_revision = None;
    let mut last_model = None;
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(160),
        move || {
            let Some(app) = weak.upgrade() else { return };
            let model = app.get_chat_messages();
            let revision = app.get_chat_content_revision();
            let content_changed = last_revision != Some(revision)
                || last_model.as_ref() != Some(&model);
            if content_changed {
                last_revision = Some(revision);
                last_model = Some(model.clone());
                visible.clear();
                for message in model.iter() {
                    if !message.attachment_path.is_empty() {
                        visible.insert(message.attachment_path);
                    }
                    for attachment in message.extra_attachments.iter() {
                        if !attachment.path.is_empty() {
                            visible.insert(attachment.path);
                        }
                    }
                }
                requested.retain(|p: &String| visible.contains(p.as_str()));
                previews.retain(|p: &String, _| visible.contains(p.as_str()));
            }
            let mut previews_changed = false;
            for event in results.try_iter() {
                match event {
                    Event::State(id, state) if id == generation.get() && app.get_media_open() => {
                        let data: serde_json::Value =
                            serde_json::from_str(&state).unwrap_or_default();
                        if data["closed"].as_bool().unwrap_or(false) {crate::media_state::reset(&app);continue;}
                        app.set_media_error(data["error"].as_str().unwrap_or("").into());
                        app.set_media_loading(data["loading"].as_bool().unwrap_or(false));
                        app.set_media_playing(data["playing"].as_bool().unwrap_or(false));
                        app.set_media_position(
                            data["position"].as_f64().unwrap_or(0.0) as f32 / 1000.0,
                        );
                        app.set_media_duration(
                            data["duration"].as_f64().unwrap_or(0.0) as f32 / 1000.0,
                        );
                        app.set_media_time(
                            format!(
                                "{} / {}",
                                time(app.get_media_position()),
                                time(app.get_media_duration())
                            )
                            .into(),
                        );
                    }
                    Event::Frame(id, width, height, bytes)
                        if id == generation.get()
                            && app.get_media_open()
                            && bytes.len() == width as usize * height as usize * 4 =>
                    {
                        app.set_media_frame(slint::Image::from_rgba8(slint::SharedPixelBuffer::clone_from_slice(&bytes,width,height)))
                    }
                    Event::Thumbnail(path, width, height, bytes)
                        if visible.contains(path.as_str()) && width > 0 && height > 0
                            && bytes.len() == width as usize * height as usize * 4 =>
                    {
                        previews.insert(path, image(&bytes, width, height));
                        previews_changed = true;
                    }
                    _ => {}
                }
            }
            if content_changed || previews_changed {
                let mut replacements = Vec::new();
                for (index, mut message) in model.iter().enumerate() {
                    let mut changed = false;
                    if !message.attachment_path.is_empty()
                        && matches!(message.attachment_kind.as_str(), "image" | "video")
                    {
                        if let Some(preview) = previews.get(message.attachment_path.as_str()) {
                            if message.attachment_preview != *preview {
                                message.attachment_preview = preview.clone();
                                changed = true;
                            }
                        } else if requested.insert(message.attachment_path.to_string()) {
                            let _ = sender.send(Command::Thumbnail(message.attachment_path.to_string()));
                        }
                    }
                    let mut extras: Vec<_> = message.extra_attachments.iter().collect();
                    let mut extras_changed = false;
                    for attachment in &mut extras {
                        if attachment.path.is_empty() || !matches!(attachment.kind.as_str(), "image" | "video") {
                            continue;
                        }
                        if let Some(preview) = previews.get(attachment.path.as_str()) {
                            if attachment.preview != *preview {
                                attachment.preview = preview.clone();
                                extras_changed = true;
                            }
                        } else if requested.insert(attachment.path.to_string()) {
                            let _ = sender.send(Command::Thumbnail(attachment.path.to_string()));
                        }
                    }
                    if extras_changed {
                        message.extra_attachments = ModelRc::new(VecModel::from(extras));
                        changed = true;
                    }
                    if changed { replacements.push((index, message)); }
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
            }
            if app.get_media_open()
                && (app.get_page() != 1
                    || !visible.contains(app.global::<ChatAudio>().get_path().as_str()))
            {
                app.invoke_media_dismissed();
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
        commands,
    }
}
fn time(seconds: f32) -> String {
    let value = seconds.max(0.0) as u64;
    format!("{:02}:{:02}", value / 60, value % 60)
}
