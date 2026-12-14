//! Native Android media playback and cached Slint frames. Decoder work runs on
//! one worker; bounded frame delivery avoids accumulating obsolete video frames.
use crate::{native, AppWindow, ChatAudio};
use slint::{ComponentHandle, Model};
use std::{path::Path, sync::mpsc, time::Duration};

pub fn kind(path: &Path) -> &'static str {
    screenshare::media_types::path(path)
}
fn native_image(path: &str, preview: bool) -> Result<slint::Image, String> {
    let info: serde_json::Value = serde_json::from_str(&native::request("imageInfo", path)?)
        .map_err(|_| "Original image dimensions unavailable.")?;
    let width = info["width"]
        .as_u64()
        .filter(|value| (1..=16384).contains(value))
        .ok_or("Original image width unavailable.")?;
    let height = info["height"]
        .as_u64()
        .filter(|value| (1..=16384).contains(value))
        .ok_or("Original image height unavailable.")?;
    if width * height > 64 * 1024 * 1024 {
        return Err("Image exceeds the supported decoding budget.".into());
    }
    let scale = if preview {
        (640.0 / width.max(height) as f64).min(1.0)
    } else {
        1.0
    };
    native::frame(
        path,
        0,
        (width as f64 * scale).round().max(1.0) as u32,
        (height as f64 * scale).round().max(1.0) as u32,
    )
}

enum Command {
    Open(String, u64, f32),
    Stop,
    Shutdown,
}
enum Event {
    State(u64, String),
    Frame(u64, u32, u32, Vec<u8>),
}
// Image is UI-thread-owned. Workers transfer RGBA bytes rather than Slint handles.
fn pixels(image: slint::Image) -> Vec<u8> {
    image
        .to_rgba8()
        .map(|p| p.as_bytes().to_vec())
        .unwrap_or_default()
}
pub struct Runtime {
    _timer: slint::Timer,
    _thumbnails: crate::chat::thumbnail_ui::Runtime,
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
                    let streaming=screenshare::network::api::is_ram_playback(&path);
                    let stream_info=if streaming {
                        reqwest::blocking::Client::builder().no_proxy().timeout(Duration::from_secs(40)).build().ok()
                            .and_then(|client|client.get(format!("{path}/info")).send().ok())
                            .and_then(|response|response.json::<serde_json::Value>().ok())
                    }else{None};
                    if streaming && stream_info.is_none() {
                        let _=events.try_send(Event::State(generation,serde_json::json!({"error":"Could not prepare streaming playback."}).to_string()));
                        continue;
                    }
                    let result = native::request(
                        "mediaOpen",
                        &serde_json::json!({"path":path,"volume":volume,"nativeVideo":kind(Path::new(&path))=="video",
                            "compatible":stream_info.as_ref().is_some_and(|i|i["mode"]=="transcode"),
                            "durationMs":stream_info.as_ref().and_then(|i|i["duration_ms"].as_u64()).unwrap_or(0)}).to_string(),
                    );
                    if let Err(error) = result {
                        let _ = events.try_send(Event::State(
                            generation,
                            serde_json::json!({"error":error}).to_string(),
                        ));
                    }
                    let info = if streaming { None } else { native::request("mediaInfo", &path)
                        .ok()
                        .and_then(|v| serde_json::from_str::<serde_json::Value>(&v).ok()) };
                    let dimensions = info.and_then(|v| {
                        Some((v["width"].as_u64()? as u32, v["height"].as_u64()? as u32))
                    });
                    if kind(Path::new(&path)) == "video" {
                        if streaming {
                            active=Some((path,generation,0,0));
                        } else if let Some((width, height)) = dimensions.filter(|(w, h)| {
                            *w > 0 && *h > 0 && (*w as u64) * (*h as u64) <= 64 * 1024 * 1024
                        }) {
                            active = Some((path, generation, width, height));
                        } else {
                            let _=events.try_send(Event::State(generation,serde_json::json!({"error":"Original video dimensions unavailable."}).to_string()));
                        }
                    } else {
                        active = Some((path, generation, 0, 0));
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
                        if let Ok(frame) = native::frame(
                            path,
                            json["position"].as_i64().unwrap_or(0),
                            *width,
                            *height,
                        ) {
                            let _ = events.try_send(Event::Frame(
                                *generation,
                                *width,
                                *height,
                                pixels(frame),
                            ));
                        }
                    }
                    let _ = events.try_send(Event::State(*generation, state));
                }
            }
        }
    });
    let generation = std::rc::Rc::new(std::cell::Cell::new(0u64));
    let opened_conversation=std::rc::Rc::new(std::cell::RefCell::new(String::new()));
    let opening=opened_conversation.clone();
    let weak = app.as_weak();
    let sender = commands.clone();
    let current = generation.clone();
    app.on_chat_open_media(move |path| {
        let Some(app) = weak.upgrade() else { return };
        let media_kind = kind(Path::new(path.as_str()));
        *opening.borrow_mut()=app.get_chat_active_id().to_string();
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
                .map(|pixels| {
                    slint::Image::from_rgba8(slint::SharedPixelBuffer::clone_from_slice(
                        pixels.as_raw(),
                        pixels.width(),
                        pixels.height(),
                    ))
                })
                .or_else(|_| native_image(path.as_str(), false))
            {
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
    let thumbnails = crate::chat::thumbnail_ui::setup(app, thumbnail);
    let weak = app.as_weak();
    let mut ownership_key = None;
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(160),
        move || {
            let Some(app) = weak.upgrade() else { return };
            for event in results.try_iter() {
                match event {
                    Event::State(id, state) if id == generation.get() && app.get_media_open() => {
                        let data: serde_json::Value =
                            serde_json::from_str(&state).unwrap_or_default();
                        if data["closed"].as_bool().unwrap_or(false) {
                            crate::media_state::reset(&app);
                            continue;
                        }
                        app.set_media_error(data["error"].as_str().unwrap_or("").into());
                        app.set_media_loading(data["loading"].as_bool().unwrap_or(false));
                        app.set_media_playing(data["playing"].as_bool().unwrap_or(false));
                        if data["ended"].as_bool().unwrap_or(false) {
                            screenshare::network::api::clear_playback_cache(app.global::<ChatAudio>().get_path().as_str());
                        }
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
                        app.set_media_frame(slint::Image::from_rgba8(
                            slint::SharedPixelBuffer::clone_from_slice(&bytes, width, height),
                        ))
                    }
                    _ => {}
                }
            }
            let key = (
                app.get_chat_media_revision(),
                app.get_page(),
                app.get_chat_media_epoch(),
                app.get_chat_active_id(),
                generation.get(),
            );
            let ownership_changed = ownership_key.as_ref() != Some(&key);
            ownership_key = Some(key);
            if app.get_media_open()
                && ownership_changed
                && (app.get_page() != 1
                    || app.get_chat_active_id().as_str()!=opened_conversation.borrow().as_str()
                    || !screenshare::network::api::is_ram_playback(app.global::<ChatAudio>().get_path().as_str()) && !app.get_chat_messages().iter().any(|m| {
                        m.attachment_path == app.global::<ChatAudio>().get_path()
                            || m.extra_attachments
                                .iter()
                                .any(|a| a.path == app.global::<ChatAudio>().get_path())
                    }))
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
        _thumbnails: thumbnails,
        commands,
    }
}
fn time(seconds: f32) -> String {
    let value = seconds.max(0.0) as u64;
    format!("{:02}:{:02}", value / 60, value % 60)
}

fn thumbnail(
    path: &Path,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<screenshare::thumbnail::Frame, String> {
    use std::sync::atomic::Ordering;
    if cancel.load(Ordering::Acquire) {
        return Err("cancelled".into());
    }
    let frame = native_thumbnail(path).or_else(|error| {
        if kind(path) != "image" || cancel.load(Ordering::Acquire) {
            return Err(error);
        }
        // Keep the existing Rust codec fallback for Android versions whose
        // native ImageDecoder does not support a format, with finite scratch.
        let pixels = screenshare::media_types::thumbnail_image(
            path,
            screenshare::thumbnail::ANDROID_SCRATCH,
        )?;
        Ok(screenshare::thumbnail::Frame {
            width: pixels.width(),
            height: pixels.height(),
            bytes: pixels.into_raw(),
        })
    })?;
    if cancel.load(Ordering::Acquire) {
        return Err("cancelled".into());
    }
    Ok(frame)
}
fn native_thumbnail(path: &Path) -> Result<screenshare::thumbnail::Frame, String> {
    let is_image = kind(path) == "image";
    let (width, height) = if is_image {
        let info: serde_json::Value =
            serde_json::from_str(&native::request("imageInfo", &path.to_string_lossy())?)
                .map_err(|e| e.to_string())?;
        let width = info["width"]
            .as_u64()
            .filter(|n| (1..=16384).contains(n))
            .ok_or("Invalid width")?;
        let height = info["height"]
            .as_u64()
            .filter(|n| (1..=16384).contains(n))
            .ok_or("Invalid height")?;
        if width * height > 64 * 1024 * 1024 {
            return Err("Image exceeds decoder budget".into());
        }
        let scale = (640.0 / width.max(height) as f64).min(1.0);
        (
            (width as f64 * scale).round().max(1.0) as u32,
            (height as f64 * scale).round().max(1.0) as u32,
        )
    } else {
        (480, 270)
    };
    let bytes = native::thumbnail_pixels(&path.to_string_lossy(), width, height, is_image)?;
    Ok(screenshare::thumbnail::Frame {
        width,
        height,
        bytes,
    })
}
