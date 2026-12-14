//! Desktop artwork. Decode, dialogs and preference writes stay off the UI thread.
use crate::{AppWindow, SidebarImage};
use serde::{Deserialize, Serialize};
use slint::{ComponentHandle, Timer, TimerMode};
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Preferences {
    path: PathBuf,
    enabled: bool,
    position: i32,
    size: f32,
    opacity: f32,
    x: f32,
    y: f32,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            path: PathBuf::new(),
            enabled: false,
            position: 0,
            size: 80.,
            opacity: 100.,
            x: 0.,
            y: 0.,
        }
    }
}
impl Preferences {
    fn normalize(&mut self) {
        fn bound(v: f32, default: f32, lo: f32, hi: f32) -> f32 {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                default
            }
        }
        self.position = self.position.clamp(0, 2);
        self.size = bound(self.size, 80., 10., 200.);
        self.opacity = bound(self.opacity, 100., 0., 100.);
        self.x = bound(self.x, 0., -300., 300.);
        self.y = bound(self.y, 0., -300., 300.);
    }
}
fn decode(path: &Path) -> Result<image::RgbaImage, String> {
    let metadata =
        std::fs::metadata(path).map_err(|_| "Saved image is unavailable. Choose it again.")?;
    if !metadata.is_file() || metadata.len() > 25 * 1024 * 1024 {
        return Err("Choose an image smaller than 25 MB.".into());
    }
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("svg"))
    {
        let bytes = std::fs::read(path).map_err(|_| "Image is unavailable.")?;
        let options = resvg::usvg::Options {
            image_href_resolver: resvg::usvg::ImageHrefResolver {
                resolve_data: Box::new(|_, _, _| None),
                resolve_string: Box::new(|_, _| None),
            },
            ..Default::default()
        };
        let tree = resvg::usvg::Tree::from_data(&bytes, &options)
            .map_err(|_| "This SVG could not be loaded.")?;
        let scale = (2048. / tree.size().width().max(tree.size().height())).min(1.);
        let width = (tree.size().width() * scale).ceil().max(1.) as u32;
        let height = (tree.size().height() * scale).ceil().max(1.) as u32;
        let mut pixmap =
            resvg::tiny_skia::Pixmap::new(width, height).ok_or("SVG dimensions are invalid.")?;
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_scale(scale, scale),
            &mut pixmap.as_mut(),
        );
        let mut pixels = image::RgbaImage::from_raw(width, height, pixmap.take())
            .ok_or("SVG dimensions are invalid.")?;
        for pixel in pixels.pixels_mut() {
            let alpha = pixel[3] as u16;
            for c in 0..3 {
                pixel[c] = if alpha == 0 {
                    0
                } else {
                    (pixel[c] as u16 * 255 / alpha).min(255) as u8
                };
            }
        }
        return Ok(pixels);
    }
    let pixels = screenshare::media_types::original_image(path)
        .map_err(|_| "This image could not be loaded.")?;
    // This is a maximum decode size, not a request to enlarge small artwork.
    // Slint already scales it to the requested sidebar geometry at render time.
    if pixels.width() <= 2048 && pixels.height() <= 2048 {
        return Ok(pixels);
    }
    Ok(image::DynamicImage::ImageRgba8(pixels)
        .resize(2048, 2048, image::imageops::FilterType::Lanczos3)
        .into_rgba8())
}
fn save(path: &Path, preferences: &Preferences) -> Result<(), String> {
    use std::io::Write;
    let parent = path.parent().ok_or("Preference directory is missing.")?;
    std::fs::create_dir_all(parent).map_err(|_| "Could not save sidebar preferences.")?;
    let mut file = tempfile::NamedTempFile::new_in(parent)
        .map_err(|_| "Could not save sidebar preferences.")?;
    let bytes = serde_json::to_vec(preferences).map_err(|_| "Invalid sidebar preferences.")?;
    file.write_all(&bytes)
        .and_then(|_| file.as_file().sync_all())
        .map_err(|_| "Could not save sidebar preferences.")?;
    file.persist(path)
        .map_err(|_| "Could not save sidebar preferences.")?;
    Ok(())
}
pub fn setup(app: &AppWindow, path: PathBuf) -> Timer {
    enum Work {
        Choose(u64),
        Save(Preferences),
    }
    enum Event {
        Loaded(Preferences, Result<Option<image::RgbaImage>, String>),
        Chosen(u64, Result<Option<(PathBuf, image::RgbaImage)>, String>),
        Saved(Result<(), String>),
    }
    let (work, receiver) = mpsc::channel();
    let (results, events) = mpsc::channel();
    std::thread::spawn(move || {
        let mut prefs: Preferences = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        prefs.normalize();
        let pixels = if prefs.path.as_os_str().is_empty() {
            Ok(None)
        } else {
            decode(&prefs.path).map(Some)
        };
        let _ = results.send(Event::Loaded(prefs, pixels));
        while let Ok(request) = receiver.recv() {
            match request {
                Work::Save(prefs) => {
                    let _ = results.send(Event::Saved(save(&path, &prefs)));
                }
                Work::Choose(revision) => {
                    let result = rfd::FileDialog::new()
                        .set_title("Choose sidebar image")
                        .add_filter(
                            "Images",
                            &["png", "jpg", "jpeg", "webp", "bmp", "gif", "svg"],
                        )
                        .pick_file()
                        .map(|file| decode(&file).map(|pixels| (file, pixels)))
                        .transpose();
                    let _ = results.send(Event::Chosen(revision, result));
                }
            }
        }
    });
    let selected = std::rc::Rc::new(std::cell::RefCell::new(PathBuf::new()));
    let dirty = std::rc::Rc::new(std::cell::Cell::new(None::<Instant>));
    let revision = std::rc::Rc::new(std::cell::Cell::new(0u64));
    let ui = app.global::<SidebarImage>();
    let changed = dirty.clone();
    let changes = revision.clone();
    ui.on_changed(move || {
        changes.set(changes.get().wrapping_add(1));
        changed.set(Some(Instant::now()));
    });
    let weak = app.as_weak();
    let changes = revision.clone();
    let cleared = selected.clone();
    ui.on_remove(move || {
        if let Some(app) = weak.upgrade() {
            changes.set(changes.get().wrapping_add(1));
            cleared.borrow_mut().clear();
            let ui = app.global::<SidebarImage>();
            ui.set_picture(slint::Image::default());
            ui.set_has_picture(false);
            ui.set_enabled(false);
            ui.set_status("".into());
            ui.invoke_changed();
        }
    });
    let weak = app.as_weak();
    let requests = work.clone();
    let changes = revision.clone();
    ui.on_choose(move || {
        if let Some(app) = weak.upgrade() {
            let ui = app.global::<SidebarImage>();
            if ui.get_busy() {
                return;
            }
            changes.set(changes.get().wrapping_add(1));
            ui.set_busy(true);
            ui.set_status("Choose an image…".into());
            let _ = requests.send(Work::Choose(changes.get()));
        }
    });
    let weak = app.as_weak();
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, Duration::from_millis(50), move || {
        let Some(app) = weak.upgrade() else { return };
        let ui = app.global::<SidebarImage>();
        let publish = |pixels: image::RgbaImage| {
            ui.set_picture(slint::Image::from_rgba8(
                slint::SharedPixelBuffer::clone_from_slice(
                    pixels.as_raw(),
                    pixels.width(),
                    pixels.height(),
                ),
            ));
            ui.set_has_picture(true);
        };
        for event in events.try_iter() {
            match event {
                Event::Loaded(prefs, pixels) if revision.get() == 0 && dirty.get().is_none() => {
                    *selected.borrow_mut() = prefs.path;
                    ui.set_enabled(prefs.enabled);
                    ui.set_position(prefs.position);
                    ui.set_size(prefs.size);
                    ui.set_opacity(prefs.opacity);
                    ui.set_offset_x(prefs.x);
                    ui.set_offset_y(prefs.y);
                    match pixels {
                        Ok(Some(pixels)) => publish(pixels),
                        Err(error) => ui.set_status(error.into()),
                        _ => {}
                    }
                }
                Event::Chosen(id, result) => {
                    ui.set_busy(false);
                    if id != revision.get() {
                        continue;
                    }
                    match result {
                        Ok(Some((file, pixels))) => {
                            *selected.borrow_mut() = file;
                            publish(pixels);
                            ui.set_enabled(true);
                            ui.set_status("".into());
                            ui.invoke_changed();
                        }
                        Ok(None) => ui.set_status("".into()),
                        Err(error) => ui.set_status(error.into()),
                    }
                }
                Event::Saved(Err(error)) => ui.set_status(error.into()),
                _ => {}
            }
        }
        if dirty
            .get()
            .is_some_and(|t| t.elapsed() >= Duration::from_millis(250))
        {
            dirty.set(None);
            let mut prefs = Preferences {
                path: selected.borrow().clone(),
                enabled: ui.get_enabled(),
                position: ui.get_position(),
                size: ui.get_size(),
                opacity: ui.get_opacity(),
                x: ui.get_offset_x(),
                y: ui.get_offset_y(),
            };
            prefs.normalize();
            let _ = work.send(Work::Save(prefs));
        }
    });
    timer
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sidebar_preferences_roundtrip_clamp_and_remove_without_deleting_original() {
        let dir = tempfile::tempdir().unwrap();
        let image = dir.path().join("source.png");
        image::RgbaImage::from_pixel(30, 60, image::Rgba([30, 60, 90, 0]))
            .save(&image)
            .unwrap();
        let mut prefs = Preferences {
            path: image.clone(),
            enabled: true,
            size: 999.,
            x: -999.,
            opacity: f32::NAN,
            ..Preferences::default()
        };
        prefs.normalize();
        assert_eq!((prefs.size, prefs.x, prefs.opacity), (200., -300., 100.));
        let decoded = decode(&image).unwrap();
        assert_eq!(
            decoded.dimensions(),
            (30, 60),
            "small artwork must retain native pixels instead of allocating a 2048px image"
        );
        assert_eq!(decoded.get_pixel(0, 0)[3], 0);
        let path = dir.path().join("sidebar-image.json");
        save(&path, &prefs).unwrap();
        let restored: Preferences = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(restored.path, image);
        save(&path, &Preferences::default()).unwrap();
        assert!(image.is_file());
        assert!(decode(&dir.path().join("missing.png")).is_err());
        std::fs::write(&image, b"broken").unwrap();
        assert!(decode(&image).is_err());
    }
    #[test]
    fn svg_artwork_preserves_alpha_without_loading_external_resources() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("art.svg");
        std::fs::write(&path,r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="200"><rect width="50" height="100" fill="red" fill-opacity="0.5"/><image href="file:///missing/private.png" width="100" height="200"/></svg>"#).unwrap();
        let pixels = decode(&path).unwrap();
        assert_eq!(pixels.dimensions(), (100, 200));
        assert_eq!(pixels.get_pixel(10, 10)[0], 255);
        assert!((127..=128).contains(&pixels.get_pixel(10, 10)[3]));
        assert_eq!(pixels.get_pixel(90, 190)[3], 0);
    }
}
