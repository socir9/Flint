use std::{cell::RefCell, rc::Rc, sync::mpsc, thread};

use crate::{OrbitChat, Theme};
use orbitchat::preferences::{Preferences, ThemeChoice};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

enum WriteCommand {
    Save(Box<Preferences>, std::path::PathBuf),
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
    app.set_ptt_enabled(preferences.push_to_talk);
    app.set_ptt_key_name(preferences.ptt_shortcut.key.clone().into());
    app.set_ptt_control(preferences.ptt_shortcut.control);
    app.set_ptt_shift(preferences.ptt_shortcut.shift);
    app.set_ptt_alt(preferences.ptt_shortcut.alt);
    app.set_ptt_meta(preferences.ptt_shortcut.meta);
    app.set_notification_rules_data(
        serde_json::to_string(&preferences.notification_rules)
            .expect("notification rules")
            .into(),
    );
}

pub fn open(app: &OrbitChat, preferences: &Preferences) {
    app.set_dialog_read_only(false);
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
            "Notification rules",
            "Toggle push to talk",
            "Push-to-talk shortcut",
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
    destination: &Rc<RefCell<std::path::PathBuf>>,
) {
    let mut value = preferences.borrow_mut();
    if notification_change(app, &mut value, action) {
        apply(app, &value);
        notification_rule(app, &value);
        if sender
            .try_send(WriteCommand::Save(
                Box::new(value.clone()),
                destination.borrow().clone(),
            ))
            .is_err()
        {
            app.set_error("Preference save queue is busy. Try again.".into());
        }
        return;
    }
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
        "Toggle push to talk" => value.push_to_talk = !value.push_to_talk,
        "Save PTT shortcut" => {
            let key = app.get_field_value().to_string().to_ascii_lowercase();
            let mods = app.get_second_value().to_string().to_ascii_lowercase();
            if !mods
                .split('+')
                .all(|m| matches!(m.trim(), "" | "none" | "ctrl" | "shift" | "alt" | "meta"))
            {
                app.set_error("Use none or ctrl+shift+alt+meta modifiers.".into());
                return;
            }
            let shortcut = orbitchat::ptt::Shortcut {
                key,
                control: mods.contains("ctrl"),
                shift: mods.contains("shift"),
                alt: mods.contains("alt"),
                meta: mods.contains("meta"),
            };
            if !shortcut.valid() {
                app.set_error("Use a letter, digit, space or F1–F12 for PTT.".into());
                return;
            }
            app.invoke_ptt_reset();
            value.ptt_shortcut = shortcut;
        }
        _ => return,
    }
    apply(app, &value);
    if show || (app.get_dialog_kind() == "settings" && !app.get_dialog_title().is_empty()) {
        open(app, &value);
    }
    if sender
        .try_send(WriteCommand::Save(
            Box::new(value.clone()),
            destination.borrow().clone(),
        ))
        .is_err()
    {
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
    let destination = Rc::new(RefCell::new(path.clone()));
    let current = Rc::new(RefCell::new(String::new()));
    let accounts = Rc::new(RefCell::new(std::collections::HashMap::new()));
    let state = preferences.clone();
    let selected = destination.clone();
    let weak = app.as_weak();
    app.on_preference_account(move |id| {
        let id = id.to_string();
        if !id.is_empty() && id.parse::<uuid::Uuid>().is_err() {
            return;
        }
        if *current.borrow() == id {
            return;
        }
        accounts
            .borrow_mut()
            .insert(current.borrow().clone(), state.borrow().clone());
        let account_path = if id.is_empty() {
            path.clone()
        } else {
            path.with_file_name(format!("preferences-{id}.json"))
        };
        let value = accounts
            .borrow()
            .get(&id)
            .cloned()
            .unwrap_or_else(|| Preferences::load(&account_path).unwrap_or_default());
        *state.borrow_mut() = value.clone();
        *selected.borrow_mut() = account_path;
        *current.borrow_mut() = id;
        if let Some(app) = weak.upgrade() {
            apply(&app, &value);
        }
    });
    let (sender, receiver) = mpsc::sync_channel::<WriteCommand>(16);
    let weak = app.as_weak();
    let worker = thread::spawn(move || {
        for command in receiver {
            let WriteCommand::Save(value, path) = command else {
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
            app.invoke_ptt_reset();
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
    let selected = destination.clone();
    app.on_preference_command(move |action| {
        let Some(app) = weak.upgrade() else { return };
        if action=="Notification rules"{notification_targets(&app);return;}
        if let Some(target)=action.strip_prefix("notification-target:"){
            if target=="global"||orbitchat::notification_policy::valid_target(target){app.set_notification_target(target.into());notification_rule(&app,&state.borrow());}
            return;
        }
        if action=="Push-to-talk shortcut" {
            app.set_dialog_kind("ptt-settings".into());app.set_dialog_title("Push-to-talk shortcut".into());
            app.set_dialog_description("PTT works while this window is focused. Typing and open dialogs never transmit. Focus loss, logout and call end release it.".into());
            app.set_field_label("Physical key: letter, digit, space, F1–F12".into());app.set_field_value(state.borrow().ptt_shortcut.key.clone().into());
            let shortcut=&state.borrow().ptt_shortcut;
            let modifiers=[("ctrl",shortcut.control),("shift",shortcut.shift),("alt",shortcut.alt),("meta",shortcut.meta)].into_iter().filter_map(|(name,enabled)|enabled.then_some(name)).collect::<Vec<_>>().join("+");
            app.set_second_label("Modifiers: none, ctrl, shift, alt, meta".into());app.set_second_value(if modifiers.is_empty(){"none".into()}else{modifiers.into()});
            app.set_dialog_actions(ModelRc::new(VecModel::from(vec!["Save PTT shortcut".into()])));return;
        }
        if action == "About OrbitChat" {
            app.set_dialog_kind("about".into());
            app.set_dialog_title("About OrbitChat".into());
            app.set_dialog_description(format!("OrbitChat {}\nNative desktop client built with Rust and Slint 1.18.1.\n\nGPU rendering: FemtoVG / WGPU (Direct3D, Vulkan). Software rendering is an explicit alternative.\n\nCopyright © 2026 Michał. All rights reserved.\nSlint attribution: https://slint.dev", env!("CARGO_PKG_VERSION")).into());
            app.set_dialog_actions(Default::default());
            return;
        }
        change_preference(&app,&state,&channel,&action,true,&selected);
    });
    let state = preferences.clone();
    let channel = sender.clone();
    let weak = app.as_weak();
    let selected = destination.clone();
    app.on_preference_quiet_command(move |action| {
        if let Some(app) = weak.upgrade() {
            change_preference(&app, &state, &channel, &action, false, &selected);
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
        let _ = channel.try_send(WriteCommand::Save(
            Box::new(value.clone()),
            destination.borrow().clone(),
        ));
    });
    let weak = app.as_weak();
    app.on_dialog_action(move |action| {
        if let Some(app) = weak.upgrade()
            && !crate::updater::dialog_action(&app, &action)
        {
            app.invoke_preference_command(action);
        }
    });
    Ok(SettingsWriter(Some(sender), Some(worker)))
}

pub fn notification_allowed(
    app: &OrbitChat,
    scope: Option<orbitchat::network::models::Scope>,
    server: Option<uuid::Uuid>,
    mention: bool,
) -> bool {
    use orbitchat::network::models::Scope;
    let policy: orbitchat::notification_policy::Policy =
        serde_json::from_str(app.get_notification_rules_data().as_str()).unwrap_or_default();
    let key = scope
        .map(|s| {
            format!(
                "{}:{}",
                if matches!(s, Scope::Channel(_)) {
                    "channel"
                } else {
                    "dm"
                },
                s.id()
            )
        })
        .unwrap_or_default();
    let server = server.map(|s| format!("server:{s}"));
    match policy.mode_for(
        &key,
        server.as_deref(),
        chrono::Utc::now().timestamp_millis(),
    ) {
        orbitchat::notification_policy::Mode::All => true,
        orbitchat::notification_policy::Mode::Mentions => mention,
        orbitchat::notification_policy::Mode::None => false,
    }
}
fn notification_targets(app: &OrbitChat) {
    app.set_dialog_read_only(false);
    use slint::Model;
    let mut rows = vec![crate::NavRow {
        id: "global".into(),
        title: "Default for all conversations".into(),
        ..Default::default()
    }];
    rows.extend(app.get_servers().iter().map(|s| crate::NavRow {
        id: format!("server:{}", s.id).into(),
        title: s.title,
        subtitle: "Community".into(),
        ..Default::default()
    }));
    rows.extend(
        app.get_navigation()
            .iter()
            .filter(|s| !s.category)
            .map(|s| crate::NavRow {
                id: format!(
                    "{}:{}",
                    if app.get_server_id().is_empty() {
                        "dm"
                    } else {
                        "channel"
                    },
                    s.id
                )
                .into(),
                title: s.title,
                subtitle: if app.get_server_id().is_empty() {
                    "Direct messages"
                } else {
                    "Channel"
                }
                .into(),
                ..Default::default()
            }),
    );
    app.set_dialog_kind("notification-rules".into());
    app.set_dialog_title("Notification rules".into());
    app.set_dialog_description("Choose a default, community or conversation. These rules apply to sounds and desktop notices. Desktop notices contain no private message text.".into());
    app.set_field_label("".into());
    app.set_second_label("".into());
    app.set_dialog_rows(ModelRc::new(VecModel::from(rows)));
    app.set_dialog_actions(Default::default());
    app.invoke_focus_dialog();
}
fn notification_rule(app: &OrbitChat, prefs: &Preferences) {
    app.set_dialog_read_only(false);
    let key = app.get_notification_target();
    let mode = if key == "global" {
        Some(prefs.notification_rules.mode)
    } else {
        prefs
            .notification_rules
            .overrides
            .get(key.as_str())
            .copied()
    };
    let mute = prefs
        .notification_rules
        .mutes
        .get(key.as_str())
        .map(|m| match m.until {
            None => "Muted until you unmute".to_owned(),
            Some(until) if until > chrono::Utc::now().timestamp_millis() => {
                "Temporarily muted".into()
            }
            _ => "Mute expired".into(),
        })
        .unwrap_or_else(|| "Not muted".into());
    app.set_dialog_kind("notification-rule".into());
    app.set_dialog_title("Notification rule".into());
    app.set_dialog_description(
        format!(
            "Mode: {} · {mute}",
            match mode {
                Some(orbitchat::notification_policy::Mode::All) => "all messages",
                Some(orbitchat::notification_policy::Mode::Mentions) => "mentions",
                Some(orbitchat::notification_policy::Mode::None) => "none",
                None => "inherited",
            }
        )
        .into(),
    );
    app.set_dialog_rows(Default::default());
    app.set_field_label("".into());
    app.set_second_label("".into());
    let mut actions = vec![
        "Notify for all messages".into(),
        "Notify for mentions".into(),
        "Disable this source".into(),
    ];
    if key != "global" {
        actions.extend(
            [
                "Inherit notification mode",
                "Mute for one hour",
                "Mute for eight hours",
                "Mute until unmuted",
                "Unmute",
            ]
            .map(SharedString::from),
        );
    }
    app.set_dialog_actions(ModelRc::new(VecModel::from(actions)));
    app.invoke_focus_dialog();
}
fn notification_change(app: &OrbitChat, prefs: &mut Preferences, action: &str) -> bool {
    use orbitchat::notification_policy::{Mode, Mute};
    if app.get_dialog_kind() != "notification-rule" {
        return false;
    }
    let key = app.get_notification_target().to_string();
    let mode = match action {
        "Notify for all messages" => Some(Mode::All),
        "Notify for mentions" => Some(Mode::Mentions),
        "Disable this source" => Some(Mode::None),
        _ => None,
    };
    if let Some(mode) = mode {
        if key == "global" {
            prefs.notification_rules.mode = mode;
        } else {
            if prefs.notification_rules.overrides.len() >= 100
                && !prefs.notification_rules.overrides.contains_key(&key)
            {
                app.set_error("The notification rule limit is 100 sources.".into());
                return true;
            }
            prefs.notification_rules.overrides.insert(key, mode);
        }
        return true;
    }
    match action {
        "Inherit notification mode" => {
            prefs.notification_rules.overrides.remove(&key);
        }
        "Unmute" => {
            prefs.notification_rules.mutes.remove(&key);
        }
        "Mute for one hour" | "Mute for eight hours" | "Mute until unmuted" => {
            if prefs.notification_rules.mutes.len() >= 100
                && !prefs.notification_rules.mutes.contains_key(&key)
            {
                app.set_error("The mute limit is 100 sources.".into());
                return true;
            }
            let until = match action {
                "Mute until unmuted" => None,
                "Mute for one hour" => Some(chrono::Utc::now().timestamp_millis() + 3600000),
                _ => Some(chrono::Utc::now().timestamp_millis() + 8 * 3600000),
            };
            prefs.notification_rules.mutes.insert(key, Mute { until });
        }
        _ => return false,
    }
    true
}
