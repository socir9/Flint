use std::{cell::RefCell, rc::Rc, sync::mpsc, thread};

use crate::{OrbitChat, Theme};
use orbitchat::preferences::{Preferences, ThemeChoice};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

enum WriteCommand {
    Save(Preferences),
    Stop,
}

pub struct SettingsWriter(
    Option<mpsc::SyncSender<WriteCommand>>,
    Option<thread::JoinHandle<()>>,
);

impl Drop for SettingsWriter {
    fn drop(&mut self) {
        if let Some(sender) = self.0.take() {
            let _ = sender.send(WriteCommand::Stop);
        }
        if let Some(worker) = self.1.take() {
            let _ = worker.join();
        }
    }
}

pub fn apply(app: &OrbitChat, preferences: &Preferences) {
    let theme = app.global::<Theme>();
    theme.set_light(preferences.theme == ThemeChoice::Light);
    theme.set_navy(preferences.theme == ThemeChoice::Navy);
    theme.set_scale(preferences.text_scale);
    app.set_clock_24h(preferences.clock_24h);
    app.set_notification_sound(preferences.notification_sound);
    app.set_do_not_disturb(preferences.do_not_disturb);
    app.set_close_to_tray(preferences.close_to_tray);
    app.set_desktop_notifications(preferences.desktop_notifications);
    app.set_input_device(preferences.input_device.clone().unwrap_or_default().into());
    app.set_output_device(preferences.output_device.clone().unwrap_or_default().into());
    app.set_camera_device(preferences.camera_device.clone().unwrap_or_default().into());
}

pub fn open(app: &OrbitChat, preferences: &Preferences) {
    app.set_dialog_kind("settings".into());
    app.set_dialog_title("Appearance and preferences".into());
    app.set_dialog_description(
        format!(
            "Theme: {:?} · Clock: {} · Text: {:.0}%\nSound: {} · Do not disturb: {} · Close to tray: {}\nDesktop notifications: {}",
            preferences.theme,
            if preferences.clock_24h {
                "24-hour"
            } else {
                "12-hour"
            },
            preferences.text_scale * 100.,
            if preferences.notification_sound { "on" } else { "off" },
            if preferences.do_not_disturb { "on" } else { "off" },
            if preferences.close_to_tray { "on" } else { "off" },
            if preferences.desktop_notifications { "on" } else { "off" },
        )
        .into(),
    );
    app.set_dialog_rows(Default::default());
    app.set_field_label("".into());
    app.set_second_label("".into());
    app.set_dialog_actions(ModelRc::new(VecModel::from(
        [
            "Dark",
            "Light",
            "Navy",
            "Toggle 24-hour clock",
            "Larger text",
            "Smaller text",
            "Toggle notification sound",
            "Toggle do not disturb",
            "Toggle close to tray",
            "Toggle desktop notifications",
            "About OrbitChat",
        ]
        .map(SharedString::from)
        .to_vec(),
    )));
}

fn change_preference(
    app: &OrbitChat,
    preferences: &Rc<RefCell<Preferences>>,
    sender: &mpsc::SyncSender<WriteCommand>,
    action: &str,
    show: bool,
) {
    let mut value = preferences.borrow_mut();
    match action {
        "Dark" => value.theme = ThemeChoice::Dark,
        "Light" => value.theme = ThemeChoice::Light,
        "Navy" => value.theme = ThemeChoice::Navy,
        "Toggle 24-hour clock" => value.clock_24h = !value.clock_24h,
        "Larger text" => value.text_scale = (value.text_scale + 0.1).min(1.35),
        "Smaller text" => value.text_scale = (value.text_scale - 0.1).max(0.9),
        "Toggle notification sound" => value.notification_sound = !value.notification_sound,
        "Toggle do not disturb" => value.do_not_disturb = !value.do_not_disturb,
        "Toggle close to tray" => value.close_to_tray = !value.close_to_tray,
        "Toggle desktop notifications" => {
            value.desktop_notifications = !value.desktop_notifications
        }
        _ => return,
    }
    apply(app, &value);
    if show || (app.get_dialog_kind() == "settings" && !app.get_dialog_title().is_empty()) {
        open(app, &value);
    }
    if sender.try_send(WriteCommand::Save(value.clone())).is_err() {
        app.set_error("Preference save queue is busy. Try again.".into());
    }
}

#[cfg(feature = "desktop")]
pub fn bind(app: &OrbitChat) -> Result<SettingsWriter, Box<dyn std::error::Error>> {
    bind_with_path(app, Preferences::path()?)
}

pub fn bind_with_path(
    app: &OrbitChat,
    path: std::path::PathBuf,
) -> Result<SettingsWriter, Box<dyn std::error::Error>> {
    crate::editor::bind(app);
    let initial = match Preferences::load(&path) {
        Ok(value) => value,
        Err(_) => {
            app.set_error(
                "Preferences could not be read. The existing file has been preserved.".into(),
            );
            Preferences::default()
        }
    };
    apply(app, &initial);
    let preferences = Rc::new(RefCell::new(initial));
    let (sender, receiver) = mpsc::sync_channel::<WriteCommand>(16);
    let weak = app.as_weak();
    let worker = thread::spawn(move || {
        for command in receiver {
            let WriteCommand::Save(value) = command else {
                break;
            };
            if value.save(&path).is_err() {
                let _ = weak.upgrade_in_event_loop(|app| {
                    app.set_error(
                        "Could not save preferences. Check the application data directory.".into(),
                    )
                });
            }
        }
    });
    let weak = app.as_weak();
    let state = preferences.clone();
    app.on_preference_open(move || {
        if let Some(app) = weak.upgrade() {
            open(&app, &state.borrow());
            app.invoke_focus_dialog();
        }
    });
    let weak = app.as_weak();
    app.on_action(move |action| {
        if action == "settings"
            && let Some(app) = weak.upgrade()
        {
            app.invoke_preference_open();
        }
    });
    let weak = app.as_weak();
    app.on_close_dialog(move || {
        if let Some(app) = weak.upgrade() {
            if app.get_dialog_kind() == "audio-devices" {
                app.invoke_media_action("close-devices".into(), "".into(), "".into());
            }
            if app.get_dialog_kind() == "voice-preview" {
                app.invoke_media_action("Cancel recording".into(), "".into(), "".into());
            }
            if app.get_dialog_kind() == "media-upload" {
                app.invoke_media_action("Cancel upload".into(), "".into(), "".into());
            }
            app.set_dialog_title("".into());
            app.invoke_focus_composer();
        }
    });
    let weak = app.as_weak();
    let channel = sender.clone();
    let state = preferences.clone();
    app.on_preference_command(move |action| {
        let Some(app) = weak.upgrade() else { return };
        if action == "About OrbitChat" {
            app.set_dialog_kind("about".into());
            app.set_dialog_title("About OrbitChat".into());
            app.set_dialog_description(format!("OrbitChat {}\nNative desktop client built with Rust and Slint 1.18.1.\n\nGPU rendering: FemtoVG / WGPU (Direct3D, Vulkan). Software rendering is an explicit alternative.\n\nCopyright © 2026 Michał. All rights reserved.\nSlint attribution: https://slint.dev\n\nAutomatic native updates are not configured. No update is installed without verification.", env!("CARGO_PKG_VERSION")).into());
            app.set_dialog_actions(Default::default());
            return;
        }
        change_preference(&app,&state,&channel,&action,true);
    });
    let state = preferences.clone();
    let channel = sender.clone();
    let weak = app.as_weak();
    app.on_preference_quiet_command(move |action| {
        if let Some(app) = weak.upgrade() {
            change_preference(&app, &state, &channel, &action, false);
        }
    });
    let state = preferences;
    let channel = sender.clone();
    let weak = app.as_weak();
    app.on_preference_device(move |kind, id| {
        let mut value = state.borrow_mut();
        let id = (!id.is_empty()).then(|| id.to_string());
        match kind.as_str() {
            "input" => value.input_device = id,
            "output" => value.output_device = id,
            "camera" => value.camera_device = id,
            _ => return,
        }
        if let Some(app) = weak.upgrade() {
            apply(&app, &value);
        }
        let _ = channel.try_send(WriteCommand::Save(value.clone()));
    });
    let weak = app.as_weak();
    app.on_dialog_action(move |action| {
        if let Some(app) = weak.upgrade() {
            app.invoke_preference_command(action);
        }
    });
    Ok(SettingsWriter(Some(sender), Some(worker)))
}
