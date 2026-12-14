//! Local profile preferences. Account authentication remains a backend hook.
use crate::{AppWindow, ProfileRendering};
use serde_json::{json, Value};
use slint::ComponentHandle;

fn small_avatar(source: &slint::Image) -> slint::Image {
    let Some(pixels) = source.to_rgba8() else {
        return source.clone();
    };
    let Some(pixels) =
        image::RgbaImage::from_raw(pixels.width(), pixels.height(), pixels.as_bytes().to_vec())
    else {
        return source.clone();
    };
    let scaled = screenshare::profile_images::avatar_thumbnail(&pixels, 128);
    circle_picture(slint::Image::from_rgba8(
        slint::SharedPixelBuffer::clone_from_slice(
            scaled.as_raw(),
            scaled.width(),
            scaled.height(),
        ),
    ))
}



// Center-crop before masking so rectangular photos keep their proportions.
fn circle_picture(image: slint::Image) -> slint::Image {
    let Some(source) = image.to_rgba8() else {
        return slint::Image::default();
    };
    let side = source.width().min(source.height());
    if side == 0 {
        return slint::Image::default();
    }
    let size = side;
    let mut output = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(size, size);
    let offset_x = (source.width() - side) / 2;
    let offset_y = (source.height() - side) / 2;
    for (index, pixel) in output.make_mut_slice().iter_mut().enumerate() {
        let x = index as u32 % size;
        let y = index as u32 / size;
        *pixel = source.as_slice()
            [((offset_y + y * side / size) * source.width() + offset_x + x * side / size) as usize];
        pixel.a = (pixel.a as f32 * circle_coverage(x, y, size)).round() as u8;
    }
    slint::Image::from_rgba8(output)
}

fn circle_coverage(x: u32, y: u32, size: u32) -> f32 {
    let radius = size as f32 / 2.0;
    let dx = x as f32 + 0.5 - radius;
    let dy = y as f32 + 0.5 - radius;
    (radius + 0.5 - dx.hypot(dy)).clamp(0.0, 1.0)
}

fn circle_swatch(primary: slint::Color, secondary: slint::Color) -> slint::Image {
    let size = 64;
    let mut output = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(size, size);
    for (index, pixel) in output.make_mut_slice().iter_mut().enumerate() {
        let x = index as u32 % size;
        let y = index as u32 / size;
        let color = primary.mix(&secondary, (x + y) as f32 / (2 * (size - 1)) as f32);
        *pixel = slint::Rgba8Pixel {
            r: color.red(),
            g: color.green(),
            b: color.blue(),
            a: (color.alpha() as f32 * circle_coverage(x, y, size)).round() as u8,
        };
    }
    slint::Image::from_rgba8(output)
}

fn pill_background(
    image: slint::Image,
    primary: slint::Color,
    secondary: slint::Color,
    width: f32,
    height: f32,
) -> slint::Image {
    let width = (width.round() as u32).clamp(1, 1024);
    let height = (height.round() as u32).clamp(1, 256);
    let source = image.to_rgba8().filter(|source| {
        source.width() > 0 && source.height() > 0 && source.as_slice().iter().any(|p| p.a > 0)
    });
    let mut output = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(width, height);
    let radius = height.min(width) as f32 / 2.0;
    for (index, pixel) in output.make_mut_slice().iter_mut().enumerate() {
        let x = index as u32 % width;
        let y = index as u32 / width;
        if let Some(source) = &source {
            let scale =
                (source.width() as f32 / width as f32).min(source.height() as f32 / height as f32);
            let sx =
                ((source.width() as f32 - width as f32 * scale) / 2.0 + x as f32 * scale) as u32;
            let sy =
                ((source.height() as f32 - height as f32 * scale) / 2.0 + y as f32 * scale) as u32;
            *pixel = source.as_slice()[(sy.min(source.height() - 1) * source.width()
                + sx.min(source.width() - 1)) as usize];
            pixel.r = (pixel.r as f32 * 0.624) as u8;
            pixel.g = (pixel.g as f32 * 0.624) as u8;
            pixel.b = (pixel.b as f32 * 0.624) as u8;
        } else {
            let color = primary.mix(
                &secondary,
                (x as f32 / width as f32 * 0.8 + y as f32 / height as f32 * 0.2).clamp(0.0, 1.0),
            );
            *pixel = slint::Rgba8Pixel {
                r: color.red(),
                g: color.green(),
                b: color.blue(),
                a: color.alpha(),
            };
        }
        let center = (x as f32 + 0.5).clamp(radius, width as f32 - radius);
        let distance = (x as f32 + 0.5 - center).hypot(y as f32 + 0.5 - radius);
        pixel.a = (pixel.a as f32 * (radius - 0.5 - distance).clamp(0.0, 1.0)).round() as u8;
    }
    slint::Image::from_rgba8(output)
}
#[cfg(not(any(windows, target_os = "android")))]
use std::process::Command;
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
};

#[derive(Clone, Debug)]
struct Profile {
    name: String,
    email: String,
    status: i32,
    style: i32,
    palette: i32,
    primary: String,
    secondary: String,
    picture: Option<PathBuf>,
    has_picture: bool,
    background: Option<PathBuf>,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            name: "alex".into(),
            email: "alex@example.com".into(),
            status: 0,
            style: 1,
            palette: 0,
            primary: "#3066b8".into(),
            secondary: "#532bd4".into(),
            picture: None,
            has_picture: true,
            background: None,
        }
    }
}
fn valid_name(name: &str) -> bool {
    let length = name.chars().count();
    (1..=32).contains(&length)
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || "_.-".contains(c))
}
fn valid_display_name(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= 64 && !name.chars().any(char::is_control)
}
fn valid_email(value: &str) -> bool {
    !value.chars().any(char::is_whitespace)
        && value.split_once('@').is_some_and(|(name, host)| {
            !name.is_empty()
                && host.contains('.')
                && !host.starts_with('.')
                && !host.ends_with('.')
                && !host.contains('@')
        })
}
fn color(value: &str) -> Option<slint::Color> {
    let hex = value.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let rgb = u32::from_str_radix(hex, 16).ok()?;
    Some(slint::Color::from_rgb_u8(
        (rgb >> 16) as u8,
        (rgb >> 8) as u8,
        rgb as u8,
    ))
}
pub fn public_color(value: &str) -> slint::Color {
    color(value).unwrap_or_else(|| slint::Color::from_rgb_u8(48, 102, 184))
}
fn load(path: &Path) -> Profile {
    let mut p = Profile::default();
    let Ok(source) = std::fs::read(path) else {
        return p;
    };
    let Ok(v) = serde_json::from_slice::<Value>(&source) else {
        return p;
    };
    if let Some(name) = v["username"].as_str().filter(|v| valid_name(v)) {
        p.name = name.into();
    }
    if let Some(email) = v["email"].as_str().filter(|v| valid_email(v)) {
        p.email = email.into();
    }
    p.status = v["status"]
        .as_i64()
        .filter(|v| (0..=3).contains(v))
        .unwrap_or(0) as i32;
    p.style = v["style"]
        .as_i64()
        .filter(|v| (0..=2).contains(v))
        .unwrap_or(1) as i32;
    p.palette = v["palette"]
        .as_i64()
        .filter(|v| (-1..=6).contains(v))
        .unwrap_or(0) as i32;
    if let Some(value) = v["primary"].as_str().filter(|v| color(v).is_some()) {
        p.primary = value.into();
    }
    if let Some(value) = v["secondary"].as_str().filter(|v| color(v).is_some()) {
        p.secondary = value.into();
    }
    p.has_picture = v["has_picture"].as_bool().unwrap_or(true);
    p.picture = v["picture"].as_str().map(PathBuf::from);
    p.background = v["background"].as_str().map(PathBuf::from);
    p
}
fn save(profile: &Profile, path: &Path) -> std::io::Result<()> {
    let value = json!({ "username": profile.name, "email": profile.email, "status": profile.status,
        "style": profile.style, "palette": profile.palette, "primary": profile.primary, "secondary": profile.secondary,
        "picture": profile.picture, "has_picture": profile.has_picture, "background": profile.background });
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, serde_json::to_vec_pretty(&value)?)?;
    std::fs::rename(temporary, path)
}
struct State {
    profile: Profile,
    path: PathBuf,
    avatar: slint::Image,
    small_avatar: slint::Image,
    background: slint::Image,
    picker: slint::Timer,
    busy: bool,
    feedback: String,
    appearance_published: Option<(i32, String, String)>,
}
impl State {
    fn publish(&self, app: &AppWindow) {
        app.set_profile_preview_name(self.profile.name.clone().into());
        app.set_profile_initial(
            self.profile
                .name
                .chars()
                .next()
                .unwrap_or('A')
                .to_uppercase()
                .to_string()
                .into(),
        );
        app.set_profile_email(self.profile.email.clone().into());
        app.set_profile_picture(self.avatar.clone());
        app.set_profile_small_picture(if self.profile.has_picture { self.small_avatar.clone() } else { slint::Image::default() });
        app.set_profile_has_picture(self.profile.has_picture);
        app.set_profile_background_picture(self.background.clone());
        app.set_profile_style(self.profile.style);
        app.set_profile_palette(self.profile.palette);
        app.set_profile_status(self.profile.status);
        app.set_profile_custom_primary(color(&self.profile.primary).unwrap());
        app.set_profile_custom_secondary(color(&self.profile.secondary).unwrap());
        app.set_profile_picker_busy(self.busy);
        app.set_profile_feedback(self.feedback.clone().into());
    }
    fn commit(&mut self, app: &AppWindow) {
        self.feedback = match save(&self.profile, &self.path) {
            Ok(()) => String::new(),
            Err(_) => "Changes apply for this session, but the profile could not be saved.".into(),
        };
        self.publish(app);
        let appearance = (self.profile.style, color_hex(app.get_profile_primary()), color_hex(app.get_profile_secondary()));
        if self.appearance_published.as_ref() != Some(&appearance) {
            app.invoke_profile_sync_appearance(appearance.0, appearance.1.clone().into(), appearance.2.clone().into());
            self.appearance_published = Some(appearance);
        }
    }
}
#[derive(Clone, Copy)]
enum Picker {
    Picture,
    Background,
}
enum Picked {
    Image {
        path: PathBuf,
        #[cfg(target_os = "android")]
        _import: std::sync::Arc<crate::import_lease::ImportLease>,
    },
}
fn dialog(args: &[String], fallback: &[String]) -> Result<Option<String>, String> {
    #[cfg(target_os = "android")]
    {
        let _ = (args, fallback);
        return crate::native::pick("image/*").map(|p| p.map(|p| p.to_string_lossy().into_owned()));
    }
    #[cfg(windows)]
    {
        let _ = (args, fallback);
        return Ok(rfd::FileDialog::new()
            .set_title("Choose a profile image")
            .add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp", "gif"])
            .pick_file()
            .map(|p| p.to_string_lossy().into_owned()));
    }
    #[cfg(not(any(windows, target_os = "android")))]
    {
        let output = Command::new("zenity")
            .args(args)
            .output()
            .or_else(|_| Command::new("kdialog").args(fallback).output())
            .map_err(|_| "Install zenity or kdialog to open the native chooser.")?;
        match output.status.code() {
            Some(0) => Ok(Some(
                String::from_utf8_lossy(&output.stdout)
                    .trim_end_matches(['\r', '\n'])
                    .into(),
            )),
            Some(1) => Ok(None),
            _ => Err("The native chooser could not open.".into()),
        }
    }
}
fn color_hex(value: slint::Color) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        value.red(),
        value.green(),
        value.blue()
    )
}
fn validate_draft(app: &AppWindow) -> bool {
    let valid = color(&app.get_profile_draft_primary_hex()).is_some()
        && (app.get_profile_style() != 1
            || color(&app.get_profile_draft_secondary_hex()).is_some());
    app.set_profile_color_error(
        if valid {
            ""
        } else {
            "Enter a hex color such as #3066b8."
        }
        .into(),
    );
    valid
}
fn choose(kind: Picker) -> Result<Option<Picked>, String> {
    match kind {
        Picker::Picture | Picker::Background => {
            let title = match kind {
                Picker::Picture => "Choose your profile picture",
                _ => "Choose your profile background",
            };
            let Some(path) = dialog(
                &[
                    "--file-selection".into(),
                    format!("--title={title}"),
                    "--file-filter=Images | *.png *.jpg *.jpeg *.webp *.bmp *.svg".into(),
                ],
                &[
                    "--getopenfilename".into(),
                    ".".into(),
                    "*.png *.jpg *.jpeg *.webp *.bmp *.svg".into(),
                    "--title".into(),
                    title.into(),
                ],
            )?
            else {
                return Ok(None);
            };
            let path = PathBuf::from(path);
            #[cfg(target_os = "android")]
            let import = crate::import_lease::ImportLease::claim(&path)?;
            let metadata =
                std::fs::metadata(&path).map_err(|_| "That picture is no longer available.")?;
            if !metadata.is_file() || metadata.len() > 25 * 1024 * 1024 {
                return Err("Choose an image smaller than 25 MB.".into());
            }
            Ok(Some(Picked::Image {
                path,
                #[cfg(target_os = "android")]
                _import: import,
            }))
        }
    }
}
fn start_picker(app: &AppWindow, shared: &Rc<RefCell<State>>, kind: Picker) {
    let mut state = shared.borrow_mut();
    if state.busy {
        return;
    }
    state.busy = true;
    state.feedback = "Choose your profile image…".into();
    state.publish(app);
    drop(state);
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(choose(kind));
    });
    let state_weak = Rc::downgrade(shared);
    let app_weak = app.as_weak();
    shared.borrow().picker.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(50),
        move || {
            let Ok(result) = receiver.try_recv() else {
                return;
            };
            let (Some(shared), Some(app)) = (state_weak.upgrade(), app_weak.upgrade()) else {
                return;
            };
            let mut state = shared.borrow_mut();
            state.picker.stop();
            state.busy = false;
            match result {
                Ok(Some(Picked::Image {
                    path,
                    #[cfg(target_os = "android")]
                    _import,
                })) => {
                    let directory = state.path.parent().unwrap_or(Path::new(".")).join("images");
                    let saved = screenshare::profile_images::persist(&path, &directory, matches!(kind, Picker::Background));
                    match saved.and_then(|path| screenshare::profile_images::load(&path).map(|image| (path, image))) {
                    Ok((path, image)) => {
                        match kind {
                            Picker::Picture => {
                                state.small_avatar = small_avatar(&image);
                                state.avatar = image;
                                state.profile.picture = Some(path.clone());
                                state.profile.has_picture = true;
                            }
                            _ => {
                                state.background = image;
                                state.profile.background = Some(path.clone());
                                state.profile.style = 2;
                            }
                        }
                        state.commit(&app);
                        app.invoke_profile_sync_image(path.to_string_lossy().into_owned().into(), matches!(kind, Picker::Background));
                    }
                    Err(error) => {
                        state.feedback = error;
                        state.publish(&app);
                    }
                    }
                },
                Ok(None) => {
                    state.feedback.clear();
                    state.publish(&app);
                }
                Err(error) => {
                    state.feedback = error;
                    state.publish(&app);
                }
            }
        },
    );
}

pub fn setup(app: &AppWindow) {
    setup_at(app, crate::config_dir().join("screenshare/profile.json"));
}
pub fn setup_at(app: &AppWindow, path: PathBuf) {
    setup_account(app, path, None);
}
pub fn setup_account(
    app: &AppWindow,
    path: PathBuf,
    user: Option<&screenshare::network::models::User>,
) {
    let circles = RefCell::new(Vec::<(slint::Image, slint::Image)>::new());
    app.global::<ProfileRendering>().on_circle(move |source| {
        if let Some((_, image)) = circles.borrow().iter().find(|(key, _)| key == &source) {
            return image.clone();
        }
        let image = circle_picture(source.clone());
        let mut cache = circles.borrow_mut();
        if cache.len() >= 12 {
            cache.remove(0);
        }
        cache.push((source, image.clone()));
        image
    });
    app.global::<ProfileRendering>().on_swatch(circle_swatch);
    app.global::<ProfileRendering>().on_pill(pill_background);
    app.global::<ProfileRendering>().set_ready(true);
    let mut profile = load(&path);
    if let Some(user) = user {
        profile.name = user.display_name.clone();
        profile.email.clear();
        profile.has_picture = profile.picture.is_some();
        if let Some(style) = user.pill_style {
            profile.style = style.clamp(0, 2);
            profile.palette = -1;
            if let Some(value) = &user.accent_color { if color(value).is_some() { profile.primary = value.clone(); } }
            if let Some(value) = &user.pill_secondary_color { if color(value).is_some() { profile.secondary = value.clone(); } }
        }
    }
    let mut feedback = String::new();
    let avatar = profile
        .picture
        .as_ref()
        .and_then(|path| screenshare::profile_images::load(path).ok())
        .unwrap_or_else(|| {
            if profile.picture.is_some() {
                feedback = "Saved profile picture is missing; using the default picture.".into();
            }
            app.get_profile_picture()
        });
    let loaded_background = profile
        .background
        .as_ref()
        .and_then(|path| screenshare::profile_images::load(path).ok());
    if profile.style == 2 && loaded_background.is_none() && user.is_none_or(|u| u.banner_storage_id.is_none()) {
        profile.style = 1;
        profile.background = None;
        feedback = "Saved background is missing or unreadable; using a gradient.".into();
    }
    let background = loaded_background.unwrap_or_default();
    app.set_profile_name(profile.name.clone().into());
    app.set_profile_name_count(profile.name.chars().count() as i32);
    let state = Rc::new(RefCell::new(State {
        profile,
        path,
        small_avatar: small_avatar(&avatar),
        avatar,
        background,
        picker: slint::Timer::default(),
        busy: false,
        feedback,
        appearance_published: None,
    }));
    state.borrow().publish(app);
    if let Some(user) = user {
        let state = state.borrow();
        if user.pill_style.is_none() {
            app.invoke_profile_sync_appearance(state.profile.style, color_hex(app.get_profile_primary()).into(), color_hex(app.get_profile_secondary()).into());
            if user.banner_storage_id.is_none() {
                if let Some(path) = &state.profile.background { app.invoke_profile_sync_image(path.to_string_lossy().into_owned().into(), true); }
            }
        }
        if user.pill_style.is_none() && user.avatar_storage_id.is_none() {
            if let Some(path) = &state.profile.picture { app.invoke_profile_sync_image(path.to_string_lossy().into_owned().into(), false); }
        }
    }
    let weak = app.as_weak();
    let images = state.clone();
    app.on_profile_image_loaded(move |path, banner| {
        let Some(app) = weak.upgrade() else { return };
        let mut state = images.borrow_mut();
        let path = if path.is_empty() {
            None
        } else {
            let directory = state.path.parent().unwrap_or(Path::new(".")).join("images");
            match screenshare::profile_images::persist(Path::new(path.as_str()), &directory, banner) {
                Ok(path) => Some(path),
                Err(error) => {
                    state.feedback = error;
                    state.publish(&app);
                    return;
                }
            }
        };
        let decoded = path.as_ref().and_then(|p| screenshare::profile_images::load(p).ok());
        if banner {
            state.background = decoded.unwrap_or_default();
            state.profile.background = path;
        } else {
            state.profile.has_picture = decoded.is_some();
            state.avatar = decoded.unwrap_or_default();
            state.small_avatar = small_avatar(&state.avatar);
            state.profile.picture = path;
        }
        state.feedback = match save(&state.profile, &state.path) {
            Ok(()) => String::new(),
            Err(_) => "Profile image is available, but the profile could not be saved.".into(),
        };
        state.publish(&app);
    });
    let weak = app.as_weak();
    let shared = state.clone();
    app.on_profile_name_edited(move |value| {
        let Some(app) = weak.upgrade() else { return };
        let valid = valid_display_name(&value);
        app.set_profile_name_count(value.chars().count() as i32);
        app.set_profile_name_valid(valid);
        let mut state = shared.borrow_mut();
        if valid {
            state.profile.name = value.to_string();
            state.commit(&app);
            app.invoke_profile_sync_name(value);
        } else {
            state.feedback = "Use a display name of 1–64 characters.".into();
            state.publish(&app);
        }
    });
    let weak = app.as_weak();
    let shared = state.clone();
    app.on_profile_remove_picture(move || {
        if let Some(app) = weak.upgrade() {
            let mut state = shared.borrow_mut();
            state.profile.picture = None;
            state.profile.has_picture = false;
            state.avatar = slint::Image::default();
            state.small_avatar = slint::Image::default();
            state.commit(&app);
            app.invoke_profile_sync_remove_picture();
        }
    });
    let weak = app.as_weak();
    let shared = state.clone();
    app.on_profile_choose_picture(move || {
        if let Some(app) = weak.upgrade() {
            start_picker(&app, &shared, Picker::Picture);
        }
    });
    let weak = app.as_weak();
    let shared = state.clone();
    app.on_profile_choose_background(move || {
        if let Some(app) = weak.upgrade() {
            start_picker(&app, &shared, Picker::Background);
        }
    });
    let weak = app.as_weak();
    app.on_profile_choose_color(move || {
        if let Some(app) = weak.upgrade() {
            let primary = app.get_profile_primary();
            let secondary = app.get_profile_secondary();
            app.set_profile_draft_primary(primary);
            app.set_profile_draft_secondary(secondary);
            app.set_profile_draft_primary_hex(color_hex(primary).into());
            app.set_profile_draft_secondary_hex(color_hex(secondary).into());
            app.set_profile_color_error("".into());
            app.set_profile_color_dialog(true);
        }
    });
    let weak = app.as_weak();
    app.on_profile_color_edited(move |index, value| {
        let Some(app) = weak.upgrade() else { return };
        if index == 0 {
            app.set_profile_draft_primary_hex(value.clone());
            if let Some(color) = color(&value) {
                app.set_profile_draft_primary(color);
            }
        } else if index == 1 {
            app.set_profile_draft_secondary_hex(value.clone());
            if let Some(color) = color(&value) {
                app.set_profile_draft_secondary(color);
            }
        }
        validate_draft(&app);
    });
    let weak = app.as_weak();
    app.on_profile_channel_edited(move |index, channel, value| {
        let Some(app) = weak.upgrade() else { return };
        if !(0..=1).contains(&index) || !(0..=2).contains(&channel) || !value.is_finite() {
            return;
        }
        let current = if index == 0 {
            app.get_profile_draft_primary()
        } else {
            app.get_profile_draft_secondary()
        };
        let mut channels = [current.red(), current.green(), current.blue()];
        channels[channel as usize] = value.round().clamp(0.0, 255.0) as u8;
        let value = slint::Color::from_rgb_u8(channels[0], channels[1], channels[2]);
        if index == 0 {
            app.set_profile_draft_primary(value);
            app.set_profile_draft_primary_hex(color_hex(value).into());
        } else {
            app.set_profile_draft_secondary(value);
            app.set_profile_draft_secondary_hex(color_hex(value).into());
        }
        validate_draft(&app);
    });
    let weak = app.as_weak();
    let shared = state.clone();
    app.on_profile_colors_applied(move || {
        let Some(app) = weak.upgrade() else { return };
        if !app.get_profile_color_dialog() || !validate_draft(&app) {
            return;
        }
        let mut state = shared.borrow_mut();
        state.profile.primary = color_hex(app.get_profile_draft_primary());
        if state.profile.style == 1 {
            state.profile.secondary = color_hex(app.get_profile_draft_secondary());
        }
        state.profile.palette = -1;
        state.commit(&app);
        app.set_profile_color_dialog(false);
    });
    let weak = app.as_weak();
    let shared = state.clone();
    app.on_profile_select_style(move |style| {
        let Some(app) = weak.upgrade() else { return };
        if !(0..=2).contains(&style) {
            return;
        }
        if style == 2 && shared.borrow().profile.background.is_none() {
            start_picker(&app, &shared, Picker::Background);
        } else {
            let mut state = shared.borrow_mut();
            state.profile.style = style;
            state.commit(&app);
        }
    });
    let weak = app.as_weak();
    let shared = state.clone();
    app.on_profile_select_palette(move |index| {
        if let Some(app) = weak.upgrade() {
            let presets = [
                ("#3066b8", "#532bd4"),
                ("#7444e5", "#c19bff"),
                ("#f154ca", "#ffc3e2"),
                ("#ff9235", "#ffd55c"),
                ("#06d6a0", "#a2ef92"),
                ("#00aadf", "#8ceeff"),
                ("#a140e8", "#ee89ff"),
            ];
            let Some((primary, secondary)) = presets.get(index as usize) else {
                return;
            };
            let mut state = shared.borrow_mut();
            state.profile.palette = index;
            state.profile.primary = (*primary).into();
            state.profile.secondary = (*secondary).into();
            state.commit(&app);
        }
    });
    let weak = app.as_weak();
    let shared = state.clone();
    app.on_profile_select_status(move |status| {
        if let Some(app) = weak.upgrade() {
            if (0..=3).contains(&status) {
                let mut state = shared.borrow_mut();
                state.profile.status = status;
                state.commit(&app);
                app.invoke_profile_sync_presence(status);
            }
        }
    });
    let weak = app.as_weak();
    let shared = state;
    app.on_profile_email_edited(move |value| {
        if let Some(app) = weak.upgrade() {
            let value = value.trim();
            if !valid_email(value) {
                app.set_profile_account_error("Enter a valid email address.".into());
                return;
            }
            let mut state = shared.borrow_mut();
            state.profile.email = value.into();
            state.commit(&app);
            app.set_profile_account_dialog("".into());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    mod rendered {
        slint::slint! {
            import { ProfilePill, ProfileSwatch } from "../ui/profile.slint";
            export { ProfileRendering } from "../ui/profile.slint";
            export component SwatchHarness inherits Window {
                background: #101010;
                ProfileSwatch { x: 8px; y: 8px; width: 38px; height: 38px; primary: #a140e8; gradient: false; selected: true; }
            }
            export component Harness inherits Window {
                background: #101010;
                ProfilePill { x: 10px; y: 10px; width: 220px; height: 72px;
                    name: "socir"; style: 1; primary: #a140e8; secondary: #ef70ff;
                }
            }
        }
    }
    #[test]
    fn gradient_pill_renders_rounded_in_actual_software_ui() {
        use slint::platform::{
            software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
            Platform, WindowAdapter,
        };
        use std::rc::Rc;
        struct Headless(Rc<MinimalSoftwareWindow>);
        impl Platform for Headless {
            fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
                Ok(self.0.clone())
            }
        }
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let app = rendered::Harness::new().unwrap();
        let renderer = app.global::<rendered::ProfileRendering>();
        renderer.on_pill(pill_background);
        renderer.set_ready(true);
        window.set_size(slint::LogicalSize::new(240.0, 92.0));
        app.show().unwrap();
        let mut pixels = vec![slint::Rgb8Pixel::default(); 240 * 92];
        assert!(window.draw_if_needed(|renderer| {
            renderer.render(&mut pixels, 240);
        }));
        let background = slint::Rgb8Pixel {
            r: 16,
            g: 16,
            b: 16,
        };
        for (x, y) in [(10, 10), (229, 10), (10, 81), (229, 81)] {
            assert_eq!(
                pixels[y * 240 + x],
                background,
                "gradient must not fill the pill corners"
            );
        }
        assert_ne!(pixels[46 * 240 + 180], background);
    }
    #[test]
    fn social_selected_swatch_has_no_white_outline_in_actual_renderer() {
        use slint::platform::{software_renderer::{MinimalSoftwareWindow, RepaintBufferType},Platform,WindowAdapter};
        struct Headless(Rc<MinimalSoftwareWindow>);
        impl Platform for Headless { fn create_window_adapter(&self)->Result<Rc<dyn WindowAdapter>,slint::PlatformError>{Ok(self.0.clone())} }
        let window=MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let app=rendered::SwatchHarness::new().unwrap();
        let renderer=app.global::<rendered::ProfileRendering>();renderer.on_swatch(circle_swatch);renderer.set_ready(true);
        window.set_size(slint::LogicalSize::new(54.0,54.0));app.show().unwrap();
        let mut pixels=vec![slint::Rgb8Pixel::default();54*54];
        assert!(window.draw_if_needed(|r|{ r.render(&mut pixels,54); }));
        assert_eq!(pixels[27*54+27],slint::Rgb8Pixel{r:161,g:64,b:232});
        assert!(pixels.iter().all(|p| !(p.r>210 && p.g>210 && p.b>210)),"Selected color must contain no white border pixels");
    }
    #[test]
    fn software_gradient_pill_and_swatch_have_alpha_masked_corners() {
        let primary = slint::Color::from_rgb_u8(120, 40, 220);
        let secondary = slint::Color::from_rgb_u8(240, 120, 255);
        let pill = pill_background(slint::Image::default(), primary, secondary, 220.0, 72.0)
            .to_rgba8()
            .unwrap();
        assert_eq!(pill.as_slice()[0].a, 0);
        assert_eq!(pill.as_slice()[219].a, 0);
        assert_eq!(pill.as_slice()[36 * 220 + 110].a, 255);
        let circle = circle_swatch(primary, secondary).to_rgba8().unwrap();
        assert_eq!(circle.as_slice()[0].a, 0);
        assert_eq!(circle.as_slice()[63].a, 0);
        assert_eq!(circle.as_slice()[32 * 64 + 32].a, 255);
    }
    #[test]
    fn profile_round_trip_and_validation() {
        let path =
            std::env::temp_dir().join(format!("flint-profile-test-{}.json", std::process::id()));
        let profile = Profile {
            name: "new_name".into(),
            status: 2,
            style: 0,
            palette: -1,
            has_picture: false,
            ..Profile::default()
        };
        save(&profile, &path).unwrap();
        let loaded = load(&path);
        assert_eq!(loaded.name, "new_name");
        assert_eq!(loaded.status, 2);
        assert!(!loaded.has_picture);
        assert_eq!(loaded.palette, -1);
        std::fs::write(
            &path,
            "{\"username\":\"\",\"status\":100,\"primary\":\"invalid\"}",
        )
        .unwrap();
        let loaded = load(&path);
        assert_eq!(loaded.name, "alex");
        assert_eq!(loaded.status, 0);
        assert!(color(&loaded.primary).is_some());
        std::fs::remove_file(path).unwrap();
        assert!(valid_name(&"a".repeat(32)));
        assert!(!valid_name(&"a".repeat(33)));
        assert!(!valid_name("bad name"));
        assert!(valid_email("alex@example.com"));
        assert!(!valid_email("invalid@"));
    }
    #[test]
    fn hex_colors_round_trip() {
        assert_eq!(color_hex(color("#aabbcc").unwrap()), "#aabbcc");
        assert_eq!(color_hex(color("#000000").unwrap()), "#000000");
        assert!(color("#aabb").is_none());
        assert!(color("#ggbbcc").is_none());
    }
}
