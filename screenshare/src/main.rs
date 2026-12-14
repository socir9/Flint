#![cfg_attr(windows, windows_subsystem = "windows")]

use slint::ComponentHandle;
use std::{collections::HashMap, path::PathBuf};

slint::include_modules!();

mod backend;
mod call_video;
#[cfg(test)]
#[path = "../android/src/mobile_downloads.rs"]
mod android_downloads;
#[cfg(test)]
#[path = "../tests/support/android_save_boundary.rs"]
mod native;
pub mod call_sounds;
mod capture;
pub mod chat;
mod message_selection;
mod devices;
pub mod login;
mod notifications;
pub mod process;
pub mod profile;
mod profile_lock;
mod startup;
#[cfg(windows)]
mod windows_file_drop;
mod theme_maker;
mod appearance;
mod sidebar_image;
pub mod updates;
pub use screenshare::{diagnostics, network};

fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            directories::BaseDirs::new()
                .map(|dirs| dirs.config_dir().to_path_buf())
                .unwrap_or_else(std::env::temp_dir)
        })
}

fn color_from_hex(value: &str) -> Option<slint::Color> {
    let value = value.trim().strip_prefix('#')?;
    if value.len() != 6 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let rgb = u32::from_str_radix(value, 16).ok()?;
    Some(slint::Color::from_rgb_u8(
        (rgb >> 16) as u8,
        (rgb >> 8) as u8,
        rgb as u8,
    ))
}

fn read_palette(path: &std::path::Path) -> Result<[slint::Color; 6], String> {
    let source = std::fs::read_to_string(path)
        .map_err(|_| format!("Matugen palette not found at {}.", path.display()))?;
    let mut entries: HashMap<String, String> = HashMap::new();
    for line in source.lines() {
        if let Some((key, value)) = line.split_once('=') {
            entries.insert(key.trim().to_string(), value.trim().to_string());
        } else if let Some(rest) = line.trim().strip_prefix("@define-color ") {
            if let Some((key, value)) = rest.split_once(char::is_whitespace) {
                entries.insert(
                    key.trim().to_string(),
                    value.trim().trim_end_matches(';').to_string(),
                );
            }
        }
    }
    let keys = if entries.contains_key("window_bg_color") {
        [
            "window_bg_color",
            "card_bg_color",
            "window_fg_color",
            "view_fg_color",
            "accent_bg_color",
            "accent_fg_color",
        ]
    } else {
        [
            "background",
            "surface",
            "text",
            "muted",
            "accent",
            "on_accent",
        ]
    };
    let colors: Vec<_> = keys
        .iter()
        .map(|key| {
            entries
                .get(*key)
                .and_then(|value| color_from_hex(value))
                .ok_or_else(|| format!("Missing or invalid Matugen color: {key}."))
        })
        .collect::<Result<_, _>>()?;
    colors
        .try_into()
        .map_err(|_| "Matugen palette must contain six colors.".to_string())
}

fn palette_path() -> PathBuf {
    if let Some(path) =
        std::env::var_os("FLINT_THEME").or_else(|| std::env::var_os("SHAREVIEW_THEME"))
    {
        return path.into();
    }
    let system_palette = config_dir().join("gtk-4.0/dank-colors.css");
    if system_palette.is_file() {
        return system_palette;
    }
    config_dir().join("screenshare/colors.conf")
}

fn apply_palette(app: &AppWindow, colors: [slint::Color; 6]) {
    let theme = app.global::<Theme>();
    theme.set_custom_background(colors[0]);
    theme.set_custom_surface(colors[1]);
    theme.set_custom_text(colors[2]);
    theme.set_custom_muted(colors[3]);
    theme.set_custom_accent(colors[4]);
    theme.set_custom_on_accent(colors[5]);
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if startup::run_probe(&args)? {
        return Ok(());
    }
    let hub = backend::Hub::new(config_dir().join("screenshare")).map_err(std::io::Error::other)?;
    let _profile_lock = profile_lock::ProfileLock::acquire(&hub.profile)?;
    #[cfg(target_os = "linux")]
    let _updater_profile_lock = updates::linux_update_profile().and_then(|(_, directory)| {
        profile_lock::ProfileLock::acquire_updater(&directory).map_err(|error| error.to_string())
    });
    #[cfg(target_os = "linux")]
    let updater_unavailable = _updater_profile_lock.as_ref().err().cloned();
    #[cfg(not(target_os = "linux"))]
    let updater_unavailable: Option<String> = None;
    if let Some(error) = &updater_unavailable {
        if args.iter().any(|arg| arg == "--update-ready") {
            return Err(std::io::Error::other(error.clone()).into());
        }
    }
    diagnostics::initialize(&hub.profile)?;
    diagnostics::install_panic_hook();
    diagnostics::record(
        "client_started",
        &[("platform", diagnostics::Value::Code(std::env::consts::OS))],
    );
    if updates::recover_before_startup(&args).map_err(std::io::Error::other)? {
        hub.shutdown();
        return Ok(());
    }
    // The Qt backend forwards native file-manager drop events on Linux.
    #[cfg(target_os = "linux")]
    slint::BackendSelector::new().backend_name("qt".into()).select()?;
    let app = AppWindow::new()?;
    message_selection::setup(&app);
    devices::setup(&app);
    capture::setup(&app);
    let _chat = chat::setup_with_backend(&app, Box::new(backend::ChatAdapter::new(hub.clone())));
    #[cfg(windows)]
    windows_file_drop::setup(&app);
    let weak = app.as_weak();
    let download_hub = hub.clone();
    app.on_chat_fetch_attachment(move |id| {
        if let Some(app) = weak.upgrade() {
            if let Err(error) = download_hub.request_download(app.get_chat_active_id().as_str(), id) {
                app.set_chat_status(error.into());
            }
        }
    });
    let weak = app.as_weak();
    let extra_hub = hub.clone();
    app.on_chat_fetch_attachment_at(move |id, index| {
        if let Some(app) = weak.upgrade() {
            if let Err(error) = extra_hub.request_download_at(app.get_chat_active_id().as_str(), id, index) {
                app.set_chat_status(error.into());
            }
        }
    });
    hub.bind_profile_sync(&app);
    let weak=app.as_weak();
    let saving=hub.clone();
    app.on_chat_save_attachment_to(move |id,index,target| {
        if let Some(app)=weak.upgrade() {
            match saving.request_download_to(app.get_chat_active_id().as_str(),id,index,std::path::PathBuf::from(target.as_str())) {
                Ok(())=>app.set_chat_status("Downloading attachment…".into()),
                Err(error)=>app.set_chat_status(error.into()),
            }
        }
    });
    let sounds = call_sounds::settings::setup(&app, config_dir().join("screenshare/sounds.json"));
    notifications::setup(&app, sounds.preferences.clone());
    let _call_sounds = call_sounds::setup_with_preferences(&app, sounds.preferences.clone());
    let weak_hub = std::sync::Arc::downgrade(&hub);
    let _updates = updates::setup_with_activity_guard(
        &app,
        std::sync::Arc::new(move || weak_hub.upgrade().is_some_and(|hub| hub.pending_work())),
        updater_unavailable,
    );
    let weak = app.as_weak();
    let profile_hub = hub.clone();
    app.on_session_ready(move || {
        if let (Some(app), Some(user)) = (weak.upgrade(), profile_hub.current_user()) {
            profile::setup_account(
                &app,
                profile_hub
                    .profile
                    .join("profiles")
                    .join(user.id.to_string())
                    .join("profile.json"),
                Some(&user),
            );
            app.invoke_profile_sync_presence(app.get_profile_status());
            profile_hub.sync_self_images();
        }
    });
    let weak = app.as_weak();
    let profile_hub = hub.clone();
    let profile_timer = std::rc::Rc::new(slint::Timer::default());
    app.on_profile_sync_name(move |name| {
        let weak = weak.clone();
        let hub = profile_hub.clone();
        let epoch = hub.api.epoch();
        profile_timer.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_millis(400),
            move || {
                if hub.api.epoch() != epoch || !hub.session_alive() {
                    return;
                }
                if let Err(error) =
                    hub.update_profile(serde_json::json!({"display_name":name.as_str()}))
                {
                    if let Some(app) = weak.upgrade() {
                        app.set_profile_feedback(error.into());
                    }
                }
            },
        );
    });
    let weak = app.as_weak();
    let profile_hub = hub.clone();
    app.on_profile_sync_presence(move |status| {
        if let Err(error) = profile_hub.update_presence(status) {
            if let Some(app) = weak.upgrade() {
                app.set_profile_feedback(error.into());
            }
        }
    });
    let weak = app.as_weak();
    app.on_session_cleared(move || {
        if let Some(app) = weak.upgrade() {
            app.set_profile_name("".into());
            app.set_profile_email("".into());
            app.set_profile_has_picture(false);
            app.set_call_active(false);
            app.set_call_open(false);
        }
    });
    let _login = login::setup_with_backend(
        &app,
        config_dir().join("screenshare/login.json"),
        std::sync::Arc::new(backend::AuthAdapter(hub.clone())),
    );
    let session_timer = slint::Timer::default();
    let mut next_device_check = std::time::Instant::now();
    let mut last_audio_status = String::new();
    let weak = app.as_weak();
    let session_hub = hub.clone();
    session_timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(50),
        move || {
            let Some(app) = weak.upgrade() else { return };
            if !app.get_login_visible() && !session_hub.session_alive() {
                app.invoke_login_signed_out();
            }
            if let Some(rtc) = session_hub.rtc() {
                if let Err(error) = rtc.set_muted(app.get_call_muted()) {
                    app.set_calling_feedback(error.into());
                    app.set_call_muted(rtc.is_muted());
                }
                if std::time::Instant::now() >= next_device_check {
                    next_device_check =
                        std::time::Instant::now() + std::time::Duration::from_secs(2);
                    #[cfg(target_os = "linux")]
                    screenshare::audio_playback::refresh_output();
                    let device = app.get_microphone_preferred_id();
                    if let Err(error) = rtc.select_microphone(device.as_str()) {
                        app.set_calling_feedback(error.into());
                    }
                    let audio_status = rtc.audio_status.lock().unwrap().clone();
                    if !audio_status.is_empty() {
                        app.set_device_status(audio_status.clone().into());
                    }
                    // A failed capture or a device fallback must be visible on
                    // the call screen, not only inside Settings.
                    if audio_status != last_audio_status {
                        if !audio_status.is_empty() {
                            app.set_calling_feedback(audio_status.clone().into());
                        } else if app.get_calling_feedback() == last_audio_status {
                            app.set_calling_feedback("".into());
                        }
                        last_audio_status = audio_status;
                    }
                }
            }
        },
    );
    call_video::setup(&app, hub.clone());
    if let Ok(colors) = read_palette(&palette_path()) {
        apply_palette(&app, colors);
        app.global::<Theme>().set_matugen(true);
    }
    theme_maker::setup(&app, config_dir().join("screenshare/theme.json"));
    let _appearance = appearance::setup(&app, config_dir().join("screenshare"));
    let _sidebar = sidebar_image::setup(&app, config_dir().join("screenshare/sidebar-image.json"));
    let weak = app.as_weak();
    app.on_matugen_toggled(move || {
        let Some(app) = weak.upgrade() else { return };
        let theme = app.global::<Theme>();
        if theme.get_matugen() {
            app.global::<CustomTheme>().invoke_builtin_selected(0);
            app.set_theme_status("".into());
        } else {
            match read_palette(&palette_path()) {
                Ok(colors) => {
                    apply_palette(&app, colors);
                    app.global::<CustomTheme>().invoke_builtin_selected(2);
                    app.set_theme_status("".into());
                }
                Err(message) => app.set_theme_status(message.into()),
            }
        }
    });
    // Reload generated colors while enabled, without invoking Matugen itself.
    let timer = slint::Timer::default();
    let weak = app.as_weak();
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_secs(2),
        move || {
            let Some(app) = weak.upgrade() else { return };
            if app.global::<Theme>().get_matugen() {
                match read_palette(&palette_path()) {
                    Ok(colors) => {
                        apply_palette(&app, colors);
                        app.set_theme_status("".into());
                    }
                    Err(message) => app.set_theme_status(message.into()),
                }
            }
        },
    );
    app.show()?;
    updates::acknowledge_startup(&args).map_err(std::io::Error::other)?;
    let result = app.run();
    hub.shutdown();
    result?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_requires_all_six_valid_colors() {
        let path = std::env::temp_dir().join(format!("flint-palette-{}.conf", std::process::id()));
        std::fs::write(&path, "background=#121417\nsurface=#191b1f\ntext=#d8deea\nmuted=#919baa\naccent=#3066b8\non_accent=#ffffff\n").unwrap();
        let colors = read_palette(&path).unwrap();
        assert_eq!(colors[4], slint::Color::from_rgb_u8(0x30, 0x66, 0xb8));
        std::fs::write(&path, "background=#zzzzzz\n").unwrap();
        assert!(read_palette(&path).is_err());
        std::fs::remove_file(path).unwrap();
    }
}
