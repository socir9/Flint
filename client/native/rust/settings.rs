use std::{
    cell::RefCell,
    collections::BTreeMap,
    path::PathBuf,
    rc::Rc,
    sync::{Arc, Condvar, Mutex},
    thread,
};

use crate::{OrbitChat, Theme};
use orbitchat::preferences::{Preferences, ThemeChoice};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

#[derive(Default)]
struct PendingSaves {
    values: BTreeMap<PathBuf, Preferences>,
    closed: bool,
}
#[derive(Clone, Default)]
struct SaveQueue(Arc<(Mutex<PendingSaves>, Condvar)>);
impl SaveQueue {
    fn save(&self, value: Preferences, destination: PathBuf) -> Result<(), &'static str> {
        let (pending, ready) = self.0.as_ref();
        let mut pending = pending
            .lock()
            .map_err(|_| "Preference writer unavailable")?;
        if pending.closed {
            return Err("Preference writer is closed");
        }
        // Replace only this captured account destination. The worker never
        // holds this lock during filesystem I/O, so UI callbacks do not wait
        // for disk writes or a bounded command queue to drain.
        pending.values.insert(destination, value);
        ready.notify_one();
        Ok(())
    }
    fn next(&self) -> Option<(PathBuf, Preferences)> {
        let (pending, ready) = self.0.as_ref();
        let mut pending = pending.lock().unwrap_or_else(|poison| poison.into_inner());
        loop {
            if let Some(value) = pending.values.pop_first() {
                return Some(value);
            }
            if pending.closed {
                return None;
            }
            pending = ready
                .wait(pending)
                .unwrap_or_else(|poison| poison.into_inner());
        }
    }
    fn close(&self) {
        let (pending, ready) = self.0.as_ref();
        pending
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .closed = true;
        ready.notify_all();
    }
}
pub struct SettingsWriter(Option<SaveQueue>, Option<thread::JoinHandle<()>>);
impl Drop for SettingsWriter {
    fn drop(&mut self) {
        if let Some(sender) = self.0.take() {
            sender.close();
        }
        // Runtime ownership ends after the Slint event loop exits. Preserve
        // this final durability barrier without blocking interactive edits.
        if let Some(worker) = self.1.take() {
            let _ = worker.join();
        }
    }
}

pub(crate) fn device_index(model: ModelRc<crate::NavRow>, id: &str) -> i32 {
    (0..model.row_count())
        .find(|i| model.row_data(*i).is_some_and(|row| row.id == id))
        .map(|i| i as i32)
        .unwrap_or(if id.is_empty() { 0 } else { -1 })
}
pub fn apply(app: &OrbitChat, preferences: &Preferences) {
    let theme = app.global::<Theme>();
    theme.set_light(preferences.theme == ThemeChoice::Light);
    theme.set_navy(preferences.theme == ThemeChoice::Navy);
    theme.set_scale(preferences.text_scale);
    app.set_clock_24h(preferences.clock_24h);
    app.set_notification_sound(preferences.notification_sound);
    app.set_recent_reaction_glyphs(ModelRc::new(VecModel::from(
        preferences
            .recent_reactions
            .iter()
            .map(|glyph| glyph.as_str().into())
            .collect::<Vec<_>>(),
    )));
    app.invoke_recent_reactions_changed();
    app.set_do_not_disturb(preferences.do_not_disturb);
    app.set_close_to_tray(preferences.close_to_tray);
    app.set_desktop_notifications(preferences.desktop_notifications);
    app.set_input_device(preferences.input_device.clone().unwrap_or_default().into());
    app.set_output_device(preferences.output_device.clone().unwrap_or_default().into());
    app.set_camera_device(preferences.camera_device.clone().unwrap_or_default().into());
    app.set_input_device_index(device_index(
        app.get_input_devices(),
        app.get_input_device().as_str(),
    ));
    app.set_output_device_index(device_index(
        app.get_output_devices(),
        app.get_output_device().as_str(),
    ));
    app.set_camera_device_index(device_index(
        app.get_camera_devices(),
        app.get_camera_device().as_str(),
    ));
    app.set_input_volume(preferences.input_volume);
    app.set_output_volume(preferences.output_volume);
    app.set_camera_quality(preferences.camera_quality.clone().into());
    app.set_screen_quality(preferences.screen_quality.clone().into());
    app.set_screen_video_bitrate(preferences.screen_video_bitrate_kbps as i32);
    app.set_screen_source_preference(preferences.screen_source_preference.clone().into());
    app.set_video_codec(preferences.video_codec.clone().into());
    app.set_audio_bitrate(preferences.audio_bitrate as i32);
    app.set_noise_suppression(preferences.noise_suppression);
    app.set_receive_quality(preferences.receive_quality.clone().into());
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
    let _ = preferences;
    app.set_dialog_read_only(false);
    app.set_dialog_kind("settings".into());
    app.set_dialog_title("".into());
    app.set_settings_open(true);
    app.set_error("".into());
    app.invoke_ptt_reset();
    app.invoke_media_action("refresh-codecs".into(), "".into(), "".into());
    app.set_dialog_actions(Default::default());
    app.set_dialog_rows(Default::default());
    if matches!(app.get_settings_section().as_str(), "voice" | "screen") {
        app.invoke_media_action("refresh-settings-devices".into(), "".into(), "".into());
    }
    if app.get_settings_section() == "profile" {
        if app.get_authenticated() {
            app.invoke_action("profile".into());
        } else {
            app.set_settings_section("appearance".into());
        }
    }
}

fn change_preference(
    app: &OrbitChat,
    preferences: &Rc<RefCell<Preferences>>,
    sender: &SaveQueue,
    action: &str,
    show: bool,
    destination: &Rc<RefCell<std::path::PathBuf>>,
) {
    let mut value = preferences.borrow_mut();
    if notification_change(app, &mut value, action) {
        apply(app, &value);
        notification_rule(app, &value);
        if sender
            .save(value.clone(), destination.borrow().clone())
            .is_err()
        {
            app.set_error("Preferences could not be queued for saving. Try again.".into());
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
    if show && !app.get_settings_open() {
        open(app, &value);
    }
    if sender
        .save(value.clone(), destination.borrow().clone())
        .is_err()
    {
        app.set_error("Preferences could not be queued for saving. Try again.".into());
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
            app.set_device_selection_pending(false);
            apply(&app, &value);
        }
    });
    let sender = SaveQueue::default();
    let receiver = sender.clone();
    let weak = app.as_weak();
    let worker = thread::spawn(move || {
        while let Some((path, value)) = receiver.next() {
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
            if app.get_settings_open()
                && (app.get_dialog_title().is_empty() || app.get_dialog_kind() == "profile")
            {
                app.invoke_settings_close();
                return;
            }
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
    let close_state = preferences.clone();
    app.on_settings_close(move || {
        if let Some(app) = weak.upgrade() {
            app.invoke_media_action("close-devices".into(), "".into(), "".into());
            app.invoke_ptt_reset();
            app.set_settings_open(false);
            app.set_dialog_title("".into());
            app.set_dialog_kind("".into());
            apply(&app, &close_state.borrow());
            app.invoke_focus_composer();
        }
    });
    let weak = app.as_weak();
    app.on_settings_navigate(move |section| {
        if let Some(app) = weak.upgrade() {
            if !matches!(
                section.as_str(),
                "profile"
                    | "voice"
                    | "screen"
                    | "connection"
                    | "notifications"
                    | "appearance"
                    | "about"
            ) {
                return;
            }
            if section == "profile" && !app.get_authenticated() {
                return;
            }
            app.invoke_media_action("close-devices".into(), "".into(), "".into());
            app.invoke_ptt_reset();
            app.set_settings_section(section.clone());
            app.set_dialog_title("".into());
            app.set_dialog_kind("settings".into());
            app.set_error("".into());
            if section == "profile" {
                app.invoke_action("profile".into());
            }
            if section == "connection" || section == "screen" {
                app.invoke_media_action("refresh-codecs".into(), "".into(), "".into());
            }
            if section == "voice" || section == "screen" {
                app.invoke_media_action("refresh-settings-devices".into(), "".into(), "".into());
            }
        }
    });
    let weak = app.as_weak();
    let state = preferences.clone();
    let channel = sender.clone();
    let selected = destination.clone();
    app.on_record_reaction(move |glyph| {
        let Some(app) = weak.upgrade() else { return };
        let mut value = state.borrow_mut();
        if !value.record_reaction(&glyph) {
            return;
        }
        apply(&app, &value);
        if channel
            .save(value.clone(), selected.borrow().clone())
            .is_err()
        {
            app.set_error("Recent reactions could not be saved. Try again.".into());
        }
    });
    let weak = app.as_weak();
    let state = preferences.clone();
    let channel = sender.clone();
    let selected = destination.clone();
    app.on_preference_value(move |key, raw| {
        let Some(app) = weak.upgrade() else { return };
        let mut value = state.borrow_mut();
        let number = raw.parse::<f32>().ok().filter(|v| v.is_finite());
        let valid = match key.as_str() {
            "input-volume" | "output-volume" => number
                .filter(|v| (0.0..=1.0).contains(v))
                .map(|v| {
                    if key == "input-volume" {
                        value.input_volume = v
                    } else {
                        value.output_volume = v
                    }
                })
                .is_some(),
            "text-scale" => number
                .filter(|v| (0.9..=1.35).contains(v))
                .map(|v| value.text_scale = v)
                .is_some(),
            "camera-quality" if matches!(raw.as_str(), "360p" | "720p" | "1080p") => {
                value.camera_quality = raw.to_string();
                true
            }
            "screen-quality" if matches!(raw.as_str(), "720p" | "1080p" | "1080p60") => {
                value.screen_quality = raw.to_string();
                true
            }
            "screen-source-preference" if matches!(raw.as_str(), "ask" | "screen" | "window") => {
                value.screen_source_preference = raw.to_string();
                true
            }
            "video-codec" if matches!(raw.as_str(), "vp8" | "h264" | "vp9" | "av1" | "h265") => {
                value.video_codec = raw.to_string();
                true
            }
            "receive-quality" if matches!(raw.as_str(), "low" | "medium" | "high") => {
                value.receive_quality = raw.to_string();
                true
            }
            "screen-video-bitrate" => raw
                .parse::<u32>()
                .ok()
                .filter(|v| *v == 0 || (250..=50_000).contains(v))
                .map(|v| value.screen_video_bitrate_kbps = v)
                .is_some(),
            "audio-bitrate" => raw
                .parse::<u32>()
                .ok()
                .filter(|v| matches!(v, 16 | 32 | 64 | 96 | 128 | 192))
                .map(|v| value.audio_bitrate = v)
                .is_some(),
            "noise-suppression" => raw
                .parse::<bool>()
                .ok()
                .map(|enabled| value.noise_suppression = enabled)
                .is_some(),
            _ => false,
        };
        if !valid {
            app.set_error("That setting value is not supported.".into());
            return;
        }
        apply(&app, &value);
        app.invoke_media_action("apply-preferences".into(), "".into(), "".into());
        if channel
            .save(value.clone(), selected.borrow().clone())
            .is_err()
        {
            app.set_error("Preferences could not be queued for saving. Try again.".into());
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
            app.set_settings_section("about".into());
            app.set_settings_open(true);
            app.set_dialog_title("".into());
            app.set_dialog_kind("settings".into());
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
    let weak = app.as_weak();
    app.on_settings_save_ptt(move || {
        if let Some(app) = weak.upgrade() {
            let mods = [
                ("ctrl", app.get_ptt_control()),
                ("shift", app.get_ptt_shift()),
                ("alt", app.get_ptt_alt()),
                ("meta", app.get_ptt_meta()),
            ]
            .into_iter()
            .filter_map(|(name, enabled)| enabled.then_some(name))
            .collect::<Vec<_>>()
            .join("+");
            app.set_field_value(app.get_ptt_key_name());
            app.set_second_value(if mods.is_empty() {
                "none".into()
            } else {
                mods.into()
            });
            app.invoke_preference_command("Save PTT shortcut".into());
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
        if channel
            .save(value.clone(), destination.borrow().clone())
            .is_err()
            && let Some(app) = weak.upgrade()
        {
            app.set_error("Selected device could not be queued for saving. Try again.".into());
        }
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

#[cfg(test)]
mod persistence_tests {
    use super::*;

    #[test]
    fn slider_pressure_coalesces_per_account_and_drop_flushes_final_device_choices() {
        let directory = tempfile::tempdir().unwrap();
        let alice = directory.path().join("preferences-alice.json");
        let bob = directory.path().join("preferences-bob.json");
        let queue = SaveQueue::default();
        queue.save(Preferences::default(), alice.clone()).unwrap();
        let worker_queue = queue.clone();
        let (started, busy) = std::sync::mpsc::channel();
        let (release, stalled) = std::sync::mpsc::channel();
        let worker = thread::spawn(move || {
            // Hold an older snapshot in flight while the UI changes sliders
            // and switches accounts. No filesystem lock is held by SaveQueue.
            let (path, value) = worker_queue.next().unwrap();
            started.send(()).unwrap();
            stalled.recv().unwrap();
            value.save(&path).unwrap();
            while let Some((path, value)) = worker_queue.next() {
                value.save(&path).unwrap();
            }
        });
        busy.recv().unwrap();
        for index in 0..1000 {
            queue
                .save(
                    Preferences {
                        input_volume: index as f32 / 1000.,
                        input_device: Some(format!("alice-{index}")),
                        ..Default::default()
                    },
                    alice.clone(),
                )
                .unwrap();
            queue
                .save(
                    Preferences {
                        output_volume: 0.4,
                        output_device: Some(format!("bob-{index}")),
                        theme: ThemeChoice::Navy,
                        ..Default::default()
                    },
                    bob.clone(),
                )
                .unwrap();
        }
        assert_eq!(
            queue.0.0.lock().unwrap().values.len(),
            2,
            "queue must retain one latest snapshot for each captured destination"
        );
        let writer = SettingsWriter(Some(queue.clone()), Some(worker));
        release.send(()).unwrap();
        drop(writer);
        let alice_value = Preferences::load(&alice).unwrap();
        let bob_value = Preferences::load(&bob).unwrap();
        assert_eq!(alice_value.input_device.as_deref(), Some("alice-999"));
        assert!((alice_value.input_volume - 0.999).abs() < 0.0001);
        assert!(alice_value.output_device.is_none());
        assert_eq!(bob_value.output_device.as_deref(), Some("bob-999"));
        assert_eq!(bob_value.theme, ThemeChoice::Navy);
        assert!(bob_value.input_device.is_none());
        assert!(
            queue.save(Preferences::default(), alice).is_err(),
            "a closed writer must report rejection"
        );
    }
}
