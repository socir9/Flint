use crate::{native, AppWindow, ChatAudio};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::{
    cell::RefCell,
    sync::{Mutex, OnceLock},
    time::Duration,
};

thread_local! { static SCREEN: RefCell<Option<slint::Image>> = const { RefCell::new(None) }; }
static HUB: OnceLock<Mutex<Option<std::sync::Arc<crate::backend::Hub>>>> = OnceLock::new();
pub fn end_call(id: &str) {
    let hub = HUB.get().and_then(|slot| slot.lock().ok()?.clone());
    if let Some(hub) = hub {
        hub.end_android_call(id);
    }
}
static APP: OnceLock<Mutex<Option<slint::Weak<AppWindow>>>> = OnceLock::new();
pub fn screen_frame() -> Option<slint::Image> {
    SCREEN.with(|frame| frame.borrow().clone())
}
pub fn back() {
    let weak = APP.get().and_then(|app| app.lock().ok()?.clone());
    if let Some(weak) = weak {
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(app) = weak.upgrade() {
                app.invoke_mobile_back();
            }
        });
    }
}

fn devices(app: &AppWindow) {
    let data: serde_json::Value = native::request("devices", "")
        .ok()
        .and_then(|value| serde_json::from_str(&value).ok())
        .unwrap_or_default();
    app.set_monitors(ModelRc::new(VecModel::from(vec![
        "This phone's screen".into()
    ])));
    app.set_monitor_ids(ModelRc::new(VecModel::from(vec!["android-display".into()])));
    for key in ["microphones", "cameras"] {
        let entries = data[key].as_array().cloned().unwrap_or_default();
        let mut labels = vec![if key == "cameras" {
            "System default camera".into()
        } else {
            "System default microphone".into()
        }];
        let mut ids = vec!["".into()];
        for entry in entries {
            labels.push(entry["name"].as_str().unwrap_or("Device").into());
            ids.push(entry["id"].as_str().unwrap_or("").into());
        }
        if key == "cameras" {
            app.set_cameras(ModelRc::new(VecModel::from(labels)));
            app.set_camera_ids(ModelRc::new(VecModel::from(ids)));
        } else {
            app.set_microphones(ModelRc::new(VecModel::from(labels)));
            app.set_microphone_ids(ModelRc::new(VecModel::from(ids)));
        }
    }
    app.set_device_status("Android manages the active screen and audio route.".into());
}

fn save_devices(app: &AppWindow) {
    let path = crate::config_dir().join("flint/mobile-devices.json");
    let device = app.get_microphone_ids().row_data(app.get_microphone_index().max(0) as usize).unwrap_or_default();
    let data = serde_json::json!({"microphone":app.get_microphone_index(),"microphone_id":device.as_str(),"camera":app.get_camera_index()});
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let temp = path.with_extension("tmp");
    if std::fs::write(&temp, data.to_string())
        .and_then(|_| std::fs::rename(temp, path))
        .is_err()
    {
        app.set_device_status("Device choice could not be saved.".into());
    }
    if let Err(error) = native::request("audioRoute", device.as_str()) {
        app.set_device_status(error.into());
    }
}

pub fn run() -> Result<(), slint::PlatformError> {
    #[cfg(feature = "ui-preview")]
    return crate::ui_preview::run();
    #[cfg(not(feature = "ui-preview"))]
    run_authenticated()
}

#[cfg(not(feature = "ui-preview"))]
fn run_authenticated() -> Result<(), slint::PlatformError> {
    let _ = crate::diagnostics::initialize(&crate::config_dir().join("screenshare"));
    crate::diagnostics::install_panic_hook();
    crate::diagnostics::record(
        "client_started",
        &[("platform", crate::diagnostics::Value::Code("android"))],
    );
    let app = AppWindow::new()?;
    APP.get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap()
        .replace(app.as_weak());
    devices(&app);
    let saved: serde_json::Value =
        std::fs::read(crate::config_dir().join("flint/mobile-devices.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
    app.set_microphone_index((saved["microphone"].as_i64().unwrap_or(0) as i32).clamp(
        0,
        app.get_microphones().row_count().saturating_sub(1) as i32,
    ));
    if let Some(id) = saved["microphone_id"].as_str() {
        let index = app.get_microphone_ids().iter().position(|device| device.as_str() == id).unwrap_or(0);
        app.set_microphone_index(index as i32);
    }
    let microphone = app.get_microphone_ids().row_data(app.get_microphone_index().max(0) as usize).unwrap_or_default();
    if let Err(error) = native::request("audioRoute", microphone.as_str()) {
        app.set_device_status(error.into());
    }
    app.set_camera_index(
        (saved["camera"].as_i64().unwrap_or(0) as i32)
            .clamp(0, app.get_cameras().row_count().saturating_sub(1) as i32),
    );
    let weak = app.as_weak();
    app.on_refresh_devices(move || {
        if let Some(app) = weak.upgrade() {
            devices(&app);
        }
    });
    let weak = app.as_weak();
    app.on_microphone_selected(move |_| {
        if let Some(app) = weak.upgrade() {
            save_devices(&app);
        }
    });
    let weak = app.as_weak();
    app.on_monitor_selected(move |_| {
        if let Some(app) = weak.upgrade() {
            save_devices(&app);
        }
    });
    let weak = app.as_weak();
    app.on_camera_selected(move |_| {
        if let Some(app) = weak.upgrade() {
            save_devices(&app);
        }
    });
    crate::capture::setup(&app);
    let hub = {
        let mut slot = HUB.get_or_init(|| Mutex::new(None)).lock().unwrap();
        if slot.is_none() {
            *slot = Some(
                crate::backend::Hub::new(crate::config_dir().join("screenshare"))
                    .map_err(slint::PlatformError::from)?,
            );
        }
        slot.as_ref().unwrap().clone()
    };
    if let Some(rtc) = hub.rtc() {
        rtc.poll();
        app.set_call_muted(rtc.is_muted());
    }
    hub.bind_profile_sync(&app);
    let _chat = crate::chat::setup_with_backend(
        &app,
        Box::new(crate::backend::ChatAdapter::new(hub.clone())),
    );
    let download_hub = hub.clone();
    crate::attachment_actions::setup(&app, move |conversation, id, index| {
        download_hub.request_download_at(conversation, id, index)
    });
    let sounds =
        crate::call_sounds::settings::setup(&app, crate::config_dir().join("flint/sounds.json"));
    let _sounds = crate::call_sounds::setup_with_preferences(&app, sounds.preferences.clone());
    let preferences = sounds.preferences.clone();
    let weak = app.as_weak();
    app.on_chat_notification(move || {
        if let Some(app) = weak.upgrade() {
            if app.get_app_volume() > 0.0 {
                let path = crate::call_sounds::settings::selected(&preferences, 0);
                let _ = native::request(
                    "notification",
                    &serde_json::json!({"volume":app.get_app_volume(),"path":path}).to_string(),
                );
            }
        }
    });
    let _updates = crate::updates::setup(&app);
    let weak = app.as_weak();
    let account = hub.clone();
    app.on_session_ready(move || {
        if let (Some(app), Some(user)) = (weak.upgrade(), account.current_user()) {
            crate::profile::setup_account(
                &app,
                account
                    .profile
                    .join("profiles")
                    .join(user.id.to_string())
                    .join("profile.json"),
                Some(&user),
            );
            app.invoke_profile_sync_presence(app.get_profile_status());
            account.sync_self_images();
        }
    });
    let account = hub.clone();
    app.on_profile_sync_name(move |name| {
        let _ = account.update_profile(serde_json::json!({"display_name":name.as_str()}));
    });
    let account = hub.clone();
    app.on_profile_sync_presence(move |status| {
        let _ = account.update_presence(status);
    });
    let weak = app.as_weak();
    app.on_session_cleared(move || {
        if let Some(app) = weak.upgrade() {
            app.set_profile_name("".into());
            app.set_profile_email("".into());
            app.set_call_active(false);
            app.set_call_open(false);
        }
    });
    crate::theme_maker::setup(&app, crate::config_dir().join("flint/theme.json"));
    let _appearance = crate::appearance::setup(&app, crate::config_dir().join("flint"));
    let _login = crate::login::setup_with_backend(
        &app,
        crate::config_dir().join("screenshare/login.json"),
        std::sync::Arc::new(crate::backend::AuthAdapter(hub.clone())),
    );
    let weak = app.as_weak();
    app.on_matugen_toggled(move || {
        if let Some(app) = weak.upgrade() {
            app.set_theme_status(
                "Matugen is a desktop integration. Choose Dark, Light, or Custom on Android."
                    .into(),
            );
        }
    });
    let weak = app.as_weak();
    app.on_mobile_back(move || {
        let Some(app) = weak.upgrade() else { return };
        if app.get_incoming_preview() {
            app.set_incoming_preview(false);
        } else if !app.get_chat_reply_label().is_empty() {
            app.invoke_chat_cancel_reply();
        } else if app.global::<crate::CustomTheme>().get_opened() {
            app.global::<crate::CustomTheme>().invoke_dismissed();
        } else if app.get_mobile_emoji_open() {
            app.set_mobile_emoji_open(false);
        } else if app.get_mobile_drawer_open() {
            app.set_mobile_drawer_open(false);
        } else if app.get_media_fullscreen() {
            app.invoke_media_fullscreen_toggled(app.global::<ChatAudio>().get_path());
        } else if app.get_call_fullscreen() {
            app.invoke_call_fullscreen_toggled();
        } else if app.get_media_open() {
            app.invoke_media_dismissed();
        } else if app.get_call_open() {
            app.set_call_open(false);
        } else if app.get_chat_friend_open() {
            app.set_chat_friend_open(false);
        } else if app.get_peer_profile_open() {
            app.set_peer_profile_open(false);
        } else if app.get_profile_color_dialog() {
            app.set_profile_color_dialog(false);
        } else if !app.get_profile_account_dialog().is_empty() {
            app.set_profile_account_dialog("".into());
        } else if app.get_register_visible() {
            app.invoke_register_back();
        } else if app.get_page() != 0 {
            app.set_page(0);
        } else {
            let _ = native::request("background", "");
        }
    });
    let mute_hub = hub.clone();
    let weak = app.as_weak();
    app.on_call_mute_changed(move || {
        if let (Some(app), Some(rtc)) = (weak.upgrade(), mute_hub.rtc()) {
            if let Err(error) = rtc.set_muted_explicit(app.get_call_muted()) {
                app.set_calling_feedback(error.into());
                app.set_call_muted(rtc.is_muted());
            }
        }
    });
    let timer = slint::Timer::default();
    let weak = app.as_weak();
    let hub = hub.clone();
    let running_hub = hub.clone();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(100),
        move || {
            let Some(app) = weak.upgrade() else { return };
            app.set_media_pixel_ratio(app.window().scale_factor());
            if let Ok(value) = native::request("insets", "").and_then(|s| {
                serde_json::from_str::<serde_json::Value>(&s)
                    .map_err(|_| "Invalid Android insets".to_string())
            }) {
                app.set_mobile_safe_left(value["left"].as_f64().unwrap_or(0.0).max(0.0) as f32);
                app.set_mobile_safe_right(value["right"].as_f64().unwrap_or(0.0).max(0.0) as f32);
                app.set_mobile_safe_top(value["top"].as_f64().unwrap_or(0.0).max(0.0) as f32);
                app.set_mobile_safe_bottom(value["bottom"].as_f64().unwrap_or(0.0).max(0.0) as f32);
            }
            if !app.get_login_visible() && !hub.session_alive() {
                app.invoke_login_signed_out();
            }
            if let Some(rtc) = hub.rtc() {
                rtc.poll();
                if rtc.microphone_requires_user_action() {
                    app.set_call_muted(true);
                }
                if !app.get_call_active() {
                    app.set_call_muted(rtc.is_muted());
                } else if let Err(error) = rtc.set_muted(app.get_call_muted()) {
                    app.set_calling_feedback(error.into());
                    app.set_call_muted(rtc.is_muted());
                }
            }
            if let Ok(error) = native::request("lastError", "") {
                if !error.is_empty() {
                    app.set_calling_feedback(error.into());
                }
            }
        },
    );
    let video_timer = slint::Timer::default();
    let weak = app.as_weak();
    let video_hub = running_hub.clone();
    let mut last_video: Option<std::sync::Weak<crate::rtc::Rtc>> = None;
    video_timer.start(slint::TimerMode::Repeated, Duration::from_millis(16), move || {
        let Some(app) = weak.upgrade() else { return };
        if let Some(rtc) = video_hub.rtc() {
            let same = last_video.as_ref().and_then(|old|old.upgrade()).is_some_and(|old|std::sync::Arc::ptr_eq(&old,&rtc));
            if !same { app.set_call_remote_frame(slint::Image::default()); last_video=Some(std::sync::Arc::downgrade(&rtc)); }
            rtc.poll_video();
            if let Some(frame) = rtc.remote.lock().unwrap().take() { app.set_call_remote_frame(crate::backend::frame_image(frame)); }
        } else if last_video.take().is_some() { app.set_call_remote_frame(slint::Image::default()); }
    });
    let result = app.run();
    // NativeActivity recreation tears down this UI, not the process-owned call.
    APP.get().unwrap().lock().unwrap().take();
    result
}
