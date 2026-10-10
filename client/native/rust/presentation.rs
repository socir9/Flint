use crate::{AttachmentRow, MessageRow, NavRow, OrbitChat, ReactionRow};
use orbitchat::{
    application::{Application, Command, Dialog, Update, Workspace},
    network::{
        api::ApiClient,
        models::{Scope, initials},
    },
};
use slint::winit_030::WinitWindowAccessor;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::sync::Arc;
use uuid::Uuid;

#[cfg(test)]
#[path = "ui019_tests.rs"]
mod ui019_tests;

pub struct Presentation {
    pub application: Application,
    pub runtime: tokio::runtime::Runtime,
}
pub fn start(app: &OrbitChat) -> Result<Presentation, Box<dyn std::error::Error>> {
    let endpoints = orbitchat::network::endpoints::Endpoints::from_environment()?;
    let root = orbitchat::profile::current()?;
    let namespace = if std::env::var("ORBITCHAT_PROFILE")
        .unwrap_or_else(|_| "default".into())
        .eq_ignore_ascii_case("default")
    {
        endpoints.api.to_string()
    } else {
        format!("{}|{}", endpoints.api, root.display())
    };
    let vault = orbitchat::network::vault::SystemVault::for_profile(namespace, root.clone());
    let api = Arc::new(ApiClient::new(endpoints, vault)?);
    start_with_storage(app, api, Some(root.join("drafts.json")))
}
pub fn start_with_api(
    app: &OrbitChat,
    api: Arc<ApiClient>,
) -> Result<Presentation, Box<dyn std::error::Error>> {
    start_with_storage(app, api, None)
}
fn start_with_storage(
    app: &OrbitChat,
    api: Arc<ApiClient>,
    path: Option<std::path::PathBuf>,
) -> Result<Presentation, Box<dyn std::error::Error>> {
    let drafts = path
        .as_ref()
        .map(|p| orbitchat::drafts::DraftStore::load(p))
        .transpose()?
        .unwrap_or_default();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    let weak = app.as_weak();
    let current = api.clone();
    let latest = Arc::new(std::sync::Mutex::new(None::<Box<Workspace>>));
    let queued = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let _enter = runtime.enter();
    let application = Application::start_with_drafts(api.clone(), drafts, path, move |update| {
        if let Update::Workspace(state) = update {
            if let Ok(mut slot) = latest.lock() {
                *slot = Some(state);
            }
            if queued.swap(true, std::sync::atomic::Ordering::SeqCst) {
                return;
            }
            let latest = latest.clone();
            let queued = queued.clone();
            let api = current.clone();
            let _ = weak.upgrade_in_event_loop(move |app| {
                queued.store(false, std::sync::atomic::Ordering::SeqCst);
                if let Ok(mut slot) = latest.lock()
                    && let Some(state) = slot.take()
                    && (state.user.is_none() || state.epoch == api.epoch())
                {
                    workspace(&app, &state);
                    request_images(&app, &state);
                }
            });
            return;
        }
        let api = current.clone();
        let epoch = api.epoch();
        let _ = weak.upgrade_in_event_loop(move |app| {
            if api.epoch() != epoch {
                return;
            }
            match update {
                Update::Workspace(state) => {
                    if state.user.is_none() || state.epoch == api.epoch() {
                        workspace(&app, &state);
                        request_images(&app, &state);
                    }
                }
                Update::Dialog(value) => dialog(&app, value),
                Update::ReactionUsed { user, epoch, emoji } => {
                    if app.get_authenticated() && app.get_session_key() == format!("{user}:{epoch}")
                    {
                        app.invoke_record_reaction(emoji.into());
                    }
                }
                Update::Sent {
                    user,
                    epoch,
                    scope,
                    content,
                } => sent(&app, user, epoch, scope, &content),
                Update::CloseDialog => {
                    // An already dismissed popup (or a later inline editor)
                    // must not lose focus when an old action finishes.
                    if !app.get_dialog_title().is_empty() {
                        app.set_dialog_title("".into());
                        app.invoke_focus_composer();
                    }
                }
                Update::Error(error) => {
                    app.set_friend_search_pending(false);
                    app.set_error(error.into());
                }
                Update::Media { action, id, kind } => {
                    app.invoke_media_action(action.into(), id.to_string().into(), kind.into())
                }
                Update::MediaJoin {
                    resource,
                    call,
                    epoch,
                } => {
                    if epoch != api.epoch() || !app.get_authenticated() {
                        return;
                    }
                    app.set_call_attempt_id(call.to_string().into());
                    app.invoke_media_action(
                        "join".into(),
                        resource.to_string().into(),
                        "direct_call".into(),
                    );
                }
                Update::Download { .. } | Update::ProfileImage { .. } => {}
                Update::Notification {
                    epoch,
                    message,
                    scope,
                    server,
                    mention,
                } => {
                    if !crate::settings::notification_allowed(&app, scope, server, mention) {
                        return;
                    }
                    notify(&app, epoch, api.epoch());
                    if epoch == api.epoch()
                        && app.get_authenticated()
                        && app.get_desktop_notifications()
                        && !app.get_do_not_disturb()
                    {
                        app.invoke_desktop_notification(
                            message.to_string().into(),
                            epoch.to_string().into(),
                        );
                    }
                }
            }
        });
    });
    drop(_enter);
    let visible = application.view_visible.clone();
    let sender = application.commands.clone();
    let weak = app.as_weak();
    app.on_view_state_changed(move || {
        let Some(app) = weak.upgrade() else { return };
        let focused = app.window().is_visible()
            && app
                .window()
                .with_winit_window(|w| w.has_focus())
                .unwrap_or(true);
        let shown = focused
            && app.get_authenticated()
            && (app.get_dialog_title().is_empty()
                || app.get_dialog_kind() == "search"
                || app.get_reaction_panel_visible())
            && !(app.get_media_open() && !app.get_media_inline())
            && !app.get_settings_open()
            && !app.get_emoji_open();
        visible.store(shown, std::sync::atomic::Ordering::SeqCst);
        if shown
            && let Some(Command::Scoped { scope, epoch, .. }) =
                scoped_command(&app, Command::Draft(String::new()))
        {
            let _ = sender.try_send(Command::ReadVisible { scope, epoch });
        }
    });
    let sender = application.commands.clone();
    let weak = app.as_weak();
    app.on_authenticate(move |username, password, display, register| {
        if let Some(app) = weak.upgrade() {
            if register
                && let Err(error) = orbitchat::network::api::validate_registration_input(
                    &username, &password, &display,
                )
            {
                app.set_error(error.message.into());
                app.set_busy(false);
                return;
            }
            app.set_busy(true);
            app.set_error("".into());
            app.set_login_password("".into());
        }
        let _ = sender.try_send(Command::Login {
            username: username.to_string(),
            password: password.to_string(),
            display: register.then(|| display.to_string()),
        });
    });
    let sender = application.commands.clone();
    let activity = app.as_weak();
    app.on_select_server(move |value| {
        if let Some(app) = activity.upgrade() {
            if app.get_friends_page() || app.get_reaction_panel_visible() {
                app.invoke_close_dialog();
            }
            app.invoke_update_action("work-started".into());
        }
        let id = value.parse().ok();
        let _ = sender.try_send(Command::SelectServer(id));
    });
    let sender = application.commands.clone();
    app.on_open_call_target(move |resource, direct, server| {
        if let Ok(resource) = resource.parse() {
            let _ = sender.try_send(Command::OpenCall {
                resource,
                direct,
                server: server.parse().ok(),
            });
        }
    });
    let weak = app.as_weak();
    let sender = application.commands.clone();
    app.on_select_scope(move |value| {
        if let Some(app) = weak.upgrade() {
            if app.get_friends_page() || app.get_reaction_panel_visible() {
                app.invoke_close_dialog();
            }
            app.invoke_update_action("work-started".into());
        }
        if let Ok(id) = value.parse() {
            let scope = if weak
                .upgrade()
                .is_some_and(|app| !app.get_server_id().is_empty())
            {
                Scope::Channel(id)
            } else {
                Scope::Conversation(id)
            };
            let _ = sender.try_send(Command::SelectScope(scope));
        }
    });
    let sender = application.commands.clone();
    let weak = app.as_weak();
    app.on_send(move |content| {
        let Some(app) = weak.upgrade() else { return };
        let Some(command) = scoped_command(&app, Command::Send(content.to_string())) else {
            return;
        };
        app.invoke_update_action("work-started".into());
        app.set_busy(true);
        if sender.try_send(command).is_err() {
            app.set_busy(false);
            app.set_error("Message could not be queued. Your draft was preserved.".into());
        }
    });
    let sender = application.draft_changes.clone();
    let weak = app.as_weak();
    app.on_draft_changed(move |value| {
        if !value.is_empty()
            && let Some(app) = weak.upgrade()
        {
            app.invoke_update_action("work-started".into());
        }
        if let Some(app) = weak.upgrade()
            && let Some(command) = scoped_command(&app, Command::Draft(value.to_string()))
        {
            let _ = sender.send_replace(Some(command));
        }
    });
    let sender = application.commands.clone();
    app.on_load_earlier(move || {
        let _ = sender.try_send(Command::Earlier);
    });
    let sender = application.commands.clone();
    let weak = app.as_weak();
    app.on_message_action(move |id, action| {
        if let Some(app) = weak.upgrade()
            && let Ok(message) = id.parse()
            && let Some(command) = scoped_command(
                &app,
                Command::MessageAction {
                    message,
                    action: action.to_string(),
                },
            )
            && sender.try_send(command).is_err()
        {
            app.set_error("Message action could not be queued. Try again.".into());
        }
    });
    let sender = application.commands.clone();
    let weak = app.as_weak();
    app.on_save_message_edit(move |id, content| {
        let Some(app) = weak.upgrade() else { return };
        if app.get_message_edit_busy() || app.get_message_edit_id() != id {
            return;
        }
        if let Ok(message) = id.parse()
            && let Some(command) = scoped_command(
                &app,
                Command::EditMessage {
                    message,
                    content: content.to_string(),
                },
            )
        {
            app.set_message_edit_busy(true);
            app.set_message_edit_error("".into());
            if sender.try_send(command).is_err() {
                app.set_message_edit_busy(false);
                app.set_message_edit_error(
                    "Edit could not be queued. Your changes were preserved.".into(),
                );
            }
        }
    });
    let sender = application.commands.clone();
    let weak = app.as_weak();
    app.on_action(move |value| {
        if let Some(app) = weak.upgrade() {
            if matches!(value.as_str(), "friends" | "settings" | "profile")
                && (app.get_friends_page() || app.get_reaction_panel_visible())
            {
                app.invoke_close_dialog();
            }
            if matches!(
                value.as_str(),
                "accept-call" | "decline-call" | "leave-call"
            ) {
                app.set_ringtone_dismissed_call(app.get_incoming_call_id());
            }
            app.invoke_update_action("work-started".into());
            if matches!(
                value.as_str(),
                "leave-call" | "toggle-microphone" | "toggle-camera" | "screen-share"
            ) {
                // Local media controls must not queue behind unrelated REST
                // requests. Leave still reaches the application actor below
                // for direct-call server signaling; local cleanup is immediate.
                app.invoke_media_action(value.clone(), "".into(), "".into());
                if value != "leave-call" {
                    return;
                }
                app.set_direct_call_active(false);
            }
        }
        if matches!(
            value.as_str(),
            "settings" | "audio-devices" | "camera-devices"
        ) {
            if let Some(app) = weak.upgrade() {
                if value != "settings" {
                    app.set_settings_section("voice".into());
                }
                app.invoke_preference_open();
            }
        } else {
            if value == "profile"
                && let Some(app) = weak.upgrade()
            {
                app.set_settings_open(true);
                app.set_settings_section("profile".into());
                app.invoke_ptt_reset();
            }
            let _ = sender.try_send(Command::Action(value.to_string()));
        }
    });
    let sender = application.commands.clone();
    let weak = app.as_weak();
    app.on_retry_protected_storage(move || {
        let Some(app) = weak.upgrade() else { return };
        let Some((user, epoch)) = app
            .get_session_key()
            .split_once(':')
            .and_then(|(u, e)| Some((u.parse().ok()?, e.parse().ok()?)))
        else {
            return;
        };
        let _ = sender.try_send(Command::RetryProtectedStorage { user, epoch });
    });
    let sender = application.commands.clone();
    let weak = app.as_weak();
    app.on_friend_search_changed(move |value| {
        let Some(app) = weak.upgrade() else { return };
        app.set_dialog_rows(Default::default());
        app.set_friend_search_term("".into());
        app.set_friend_search_pending(!value.trim().is_empty());
        app.set_error("".into());
        let session = app.get_session_key();
        let weak = app.as_weak();
        let sender = sender.clone();
        slint::Timer::single_shot(std::time::Duration::from_millis(300), move || {
            let Some(app) = weak.upgrade() else { return };
            if app.get_session_key() != session
                || app.get_dialog_kind() != "user-search"
                || app.get_dialog_title().is_empty()
                || app.get_field_value() != value
            {
                return;
            }
            let _ = sender.try_send(Command::DialogAction {
                action: "Search".into(),
                field: value.to_string(),
                second: String::new(),
            });
        });
    });
    bind_message_search(app, application.commands.clone());
    let sender = application.commands.clone();
    let weak = app.as_weak();
    app.on_settings_profile_action(move |action| {
        let Some(app) = weak.upgrade() else { return };
        app.invoke_update_action("work-started".into());
        if !app.get_authenticated() || app.get_dialog_kind() != "profile" { return; }
        if action == "Save profile" && (app.get_field_value().trim().is_empty() || app.get_field_value().chars().count()>64 || app.get_second_value().chars().count()>500) {
            app.set_error("Use a display name of 1–64 characters and an about section of at most 500 characters.".into());
            return;
        }
        let _ = sender.try_send(Command::DialogAction {
            action:action.to_string(),field:app.get_field_value().to_string(),second:app.get_second_value().to_string(),
        });
    });
    let sender = application.commands.clone();
    let weak = app.as_weak();
    app.on_dialog_action(move |action| {
        if let Some(app) = weak.upgrade() {
            if crate::updater::dialog_action(&app, &action) {
                return;
            }
            if media_dialog_action(&app, action.clone()) {
                return;
            }
            if app.get_dialog_kind() == "audio-devices" && action == "Refresh devices" {
                app.invoke_media_action("audio-devices".into(), "".into(), "".into());
                return;
            }
            if matches!(
                app.get_dialog_kind().as_str(),
                "settings" | "about" | "ptt-settings" | "notification-rule" | "notification-rules"
            ) {
                app.invoke_preference_command(action);
            } else if app.get_dialog_kind() == "audio-devices" {
                app.invoke_media_action(action, "".into(), "".into());
            } else {
                let command = Command::DialogAction {
                    action: action.to_string(),
                    field: app.get_field_value().to_string(),
                    second: app.get_second_value().to_string(),
                };
                let command = if matches!(
                    app.get_dialog_kind().as_str(),
                    "message"
                        | "delete-message"
                        | "moderator-delete"
                        | "react-message"
                        | "message-source"
                ) {
                    scoped_command(&app, command)
                } else {
                    Some(command)
                };
                if let Some(command) = command
                    && sender.try_send(command).is_err()
                {
                    app.set_error(
                        "Action could not be queued. Your changes were preserved.".into(),
                    );
                }
            }
        }
    });
    let sender = application.commands.clone();
    let weak = app.as_weak();
    app.on_dialog_row(move |value| {
        if let Some(app) = weak.upgrade()
            && app.get_dialog_kind() == "notification-rules"
        {
            app.invoke_preference_command(format!("notification-target:{value}").into());
            return;
        }
        if let Some(app) = weak.upgrade() {
            if matches!(app.get_dialog_kind().as_str(), "search" | "pins")
                && app.get_history_focus() == value
            {
                app.invoke_reveal_history_target();
            }
            if app.get_dialog_kind() == "screen-picker" {
                app.invoke_media_action("share-source".into(), value, "screen".into());
                return;
            }
            if app.get_dialog_kind() == "audio-devices" {
                app.invoke_media_action("select-device".into(), value, "audio".into());
                return;
            }
            if app.get_dialog_kind() == "camera-devices" {
                app.invoke_media_action("select-camera".into(), value, "camera".into());
                return;
            }
        }
        if let Ok(id) = value.parse() {
            let _ = sender.try_send(Command::DialogRow(id));
        }
    });
    let sender = application.commands.clone();
    let weak = app.as_weak();
    app.on_request_action(move |id, action| {
        let Some(app) = weak.upgrade() else { return };
        if app.get_dialog_kind() != "requests"
            || app.get_busy()
            || !matches!(action.as_str(), "Accept" | "Decline")
        {
            return;
        }
        app.set_busy(true);
        app.set_error("".into());
        if sender
            .try_send(Command::DialogAction {
                action: action.to_string(),
                field: id.to_string(),
                second: String::new(),
            })
            .is_err()
        {
            app.set_busy(false);
            app.set_error("Request action could not be queued. Try again.".into());
        }
    });
    let sender = application.commands.clone();
    app.on_home_action(move |value| {
        let _ = sender.try_send(Command::Action(format!("open-dm:{value}")));
    });
    let _ = application.commands.try_send(Command::Restore);
    Ok(Presentation {
        application,
        runtime,
    })
}
fn bind_message_search(app: &OrbitChat, sender: tokio::sync::mpsc::Sender<Command>) {
    let revision = std::rc::Rc::new(std::cell::Cell::new(0u64));
    let cancelled_revision = revision.clone();
    let cancel = sender.clone();
    app.on_message_search_cancelled(move |close| {
        cancelled_revision.set(cancelled_revision.get().wrapping_add(1));
        let _ = cancel.try_send(Command::CancelMessageSearch { close });
    });
    let weak = app.as_weak();
    app.on_message_search_changed(move |value| {
        let Some(app) = weak.upgrade() else { return };
        if app.get_dialog_kind() != "search" || app.get_dialog_title().is_empty() {
            return;
        }
        app.invoke_message_search_cancelled(false);
        let request_revision = revision.get();
        app.set_dialog_rows(Default::default());
        app.set_dialog_actions(Default::default());
        app.set_message_search_pending(!value.trim().is_empty());
        app.set_dialog_description(if value.trim().is_empty() {
            "Type to find messages in this conversation.".into()
        } else {
            "".into()
        });
        app.set_error("".into());
        let session = app.get_session_key();
        let scope = app.get_scope_id();
        let weak = app.as_weak();
        let sender = sender.clone();
        let revision = revision.clone();
        slint::Timer::single_shot(std::time::Duration::from_millis(250), move || {
            let Some(app) = weak.upgrade() else { return };
            if revision.get() != request_revision
                || app.get_session_key() != session
                || app.get_scope_id() != scope
                || app.get_dialog_kind() != "search"
                || app.get_dialog_title().is_empty()
                || app.get_field_value() != value
            {
                return;
            }
            if let Some(command) = scoped_command(&app, Command::MessageSearch(value.to_string()))
                && sender.try_send(command).is_err()
            {
                app.set_message_search_pending(false);
                app.set_dialog_description("Search is busy. Type again to retry.".into());
            }
        });
    });
}

pub fn media_dialog_action(app: &OrbitChat, action: SharedString) -> bool {
    if matches!(
        app.get_dialog_kind().as_str(),
        "voice-preview" | "media-upload"
    ) {
        app.invoke_media_action(action, "".into(), "".into());
        true
    } else {
        false
    }
}
pub fn notify(app: &OrbitChat, event_epoch: u64, current_epoch: u64) {
    if event_epoch == current_epoch
        && app.get_authenticated()
        && app.get_notification_sound()
        && !app.get_do_not_disturb()
    {
        app.invoke_media_action("notify".into(), "".into(), "".into());
    }
}
pub(crate) fn sent(app: &OrbitChat, user: Uuid, epoch: u64, scope: Scope, submitted: &str) {
    if app.get_session_key() != format!("{user}:{epoch}")
        || app.get_scope_id() != scope.id().to_string()
        || app.get_server_id().is_empty() != matches!(scope, Scope::Conversation(_))
    {
        return;
    }
    let current = app.get_draft();
    let next = if submitted.is_empty() {
        current.as_str()
    } else {
        current.strip_prefix(submitted).unwrap_or(current.as_str())
    };
    if next != current.as_str() {
        app.set_draft(next.into());
        // The actor's successful send cleared its durable draft. Save the
        // exact new tail with the existing account/destination watch fence.
        app.invoke_draft_changed(next.into());
    }
}

pub fn workspace(app: &OrbitChat, state: &Workspace) {
    let previous_focus = app.get_history_focus();
    let previous_scope = app.get_scope_id();
    let session = state
        .user
        .as_ref()
        .map(|user| format!("{}:{}", user.id, state.epoch))
        .unwrap_or_default();
    let account_changed = app.get_session_key() != session;
    if account_changed
        || previous_scope
            != state
                .scope
                .map(|scope| scope.id().to_string())
                .unwrap_or_default()
    {
        app.invoke_cancel_message_edit();
    }
    let images = if !session.is_empty() && !account_changed {
        existing_images(app)
    } else {
        UiImages::default()
    };
    if app.get_session_key() != session {
        app.invoke_ptt_reset();
        app.set_dialog_title("".into());
        app.set_dialog_description("".into());
        app.set_dialog_rows(Default::default());
        app.set_dialog_actions(Default::default());
        app.set_field_value("".into());
        app.set_second_value("".into());
        app.set_media_open(false);
        app.set_media_image(Default::default());
        app.set_call_video_image(Default::default());
        app.set_local_video_image(Default::default());
        app.set_call_video_visible(false);
        app.set_local_video_visible(false);
        app.set_call_status("idle".into());
        app.set_microphone_on(false);
        app.set_camera_on(false);
        app.set_sharing_screen(false);
        app.set_recording(false);
        app.set_uploading(false);
        app.invoke_preference_account(
            state
                .user
                .as_ref()
                .map(|u| u.id.to_string())
                .unwrap_or_default()
                .into(),
        );
    }
    app.set_session_key(session.into());
    app.set_authenticated(state.user.is_some());
    if state.user.is_none() && app.get_settings_section() == "profile" {
        app.set_settings_open(false);
        app.set_field_value("".into());
        app.set_second_value("".into());
    }
    app.set_busy(state.busy);
    app.set_error(state.error.clone().into());
    if !state.error.is_empty() {
        app.set_friend_search_pending(false);
    }
    app.set_session_warning(state.session_warning.clone().into());
    app.set_connection(state.connection.clone().into());
    if let Some(user) = &state.user {
        app.set_username(user.display_name.clone().into());
        app.set_user_initials(user.initials().into());
        let key = user
            .avatar_storage_id
            .map(|id| id.to_string())
            .unwrap_or_default();
        app.set_user_avatar(images.avatars.get(&key).cloned().unwrap_or_default());
        app.set_user_avatar_key(key.into());
    } else {
        app.set_username("".into());
        app.set_user_initials("".into());
        app.set_user_avatar(Default::default());
        app.set_user_avatar_key("".into());
    }
    app.set_server_id(
        state
            .server
            .map(|id| id.to_string())
            .unwrap_or_default()
            .into(),
    );
    app.set_scope_id(
        state
            .scope
            .map(|scope| scope.id().to_string())
            .unwrap_or_default()
            .into(),
    );
    let row = |id: Uuid, title: &str, subtitle: &str| NavRow {
        id: id.to_string().into(),
        title: title.into(),
        subtitle: subtitle.into(),
        initials: initials(title).into(),
        avatar_key: state
            .profiles
            .get(&id)
            .and_then(|user| user.avatar_storage_id)
            .map(|id| id.to_string())
            .unwrap_or_default()
            .into(),
        avatar: state
            .profiles
            .get(&id)
            .and_then(|user| user.avatar_storage_id)
            .and_then(|id| images.avatars.get(&id.to_string()))
            .cloned()
            .unwrap_or_default(),
        ..Default::default()
    };
    app.set_servers(ModelRc::new(VecModel::from(
        state
            .servers
            .iter()
            .map(|s| row(s.id, &s.name, ""))
            .collect::<Vec<_>>(),
    )));
    let navigation = if state.server.is_some() {
        let mut channels = state.channels.iter().collect::<Vec<_>>();
        channels.sort_by_key(|c| {
            let parent = c
                .category_id
                .and_then(|id| state.channels.iter().find(|p| p.id == id));
            (
                parent.map(|p| p.position).unwrap_or(c.position),
                usize::from(parent.is_some()),
                c.position,
            )
        });
        channels
            .into_iter()
            .filter(|c| {
                c.category_id
                    .is_none_or(|id| !state.collapsed_categories.contains(&id))
            })
            .map(|c| NavRow {
                category: c.kind == "category",
                unread: state
                    .unread
                    .get(&Scope::Channel(c.id))
                    .copied()
                    .unwrap_or_default()
                    .min(i32::MAX as u32) as i32,
                ..row(
                    c.id,
                    &if c.kind == "category" {
                        format!(
                            "{} {}",
                            if state.collapsed_categories.contains(&c.id) {
                                "+"
                            } else {
                                "−"
                            },
                            c.name
                        )
                    } else {
                        c.name.clone()
                    },
                    &c.kind,
                )
            })
            .collect::<Vec<_>>()
    } else {
        state
            .conversations
            .iter()
            .filter_map(|c| {
                c.participants
                    .iter()
                    .find(|u| Some(u.id) != state.user.as_ref().map(|u| u.id))
                    .map(|u| NavRow {
                        avatar_key: u
                            .avatar_storage_id
                            .map(|id| id.to_string())
                            .unwrap_or_default()
                            .into(),
                        avatar: u
                            .avatar_storage_id
                            .and_then(|id| images.avatars.get(&id.to_string()))
                            .cloned()
                            .unwrap_or_default(),
                        unread: state
                            .unread
                            .get(&Scope::Conversation(c.id))
                            .copied()
                            .unwrap_or_default()
                            .min(i32::MAX as u32) as i32,
                        ..row(c.id, &u.display_name, "")
                    })
            })
            .collect()
    };
    app.set_navigation(ModelRc::new(VecModel::from(navigation)));
    app.set_friends(ModelRc::new(VecModel::from(
        state
            .friends
            .iter()
            .map(|u| row(u.id, &u.display_name, "Friend"))
            .collect::<Vec<_>>(),
    )));
    app.set_members(ModelRc::new(VecModel::from(
        state
            .members
            .iter()
            .map(|u| row(u.id, &u.display_name, ""))
            .collect::<Vec<_>>(),
    )));
    let preferences = orbitchat::preferences::Preferences {
        clock_24h: app.get_clock_24h(),
        ..Default::default()
    };
    let focus = state
        .history_focus
        .and_then(|id| state.messages.iter().position(|row| row.id == id));
    let visible_messages = &state.messages;
    app.set_history_focus(
        focus
            .map(|index| state.messages[index].id.to_string())
            .unwrap_or_default()
            .into(),
    );
    let groups = message_groups(visible_messages);
    let messages = visible_messages
        .iter()
        .enumerate()
        .map(|(index, message)| {
            let user = message.author_id.and_then(|id| state.profiles.get(&id));
            let name = user.map(|u| u.display_name.as_str()).unwrap_or("OrbitChat");
            let reply = message
                .reply_to_id
                .and_then(|id| state.messages.iter().find(|m| m.id == id))
                .and_then(|m| m.content.as_deref())
                .unwrap_or_default();
            MessageRow {
                grouped: groups[index],
                reactions: reaction_rows(
                    message,
                    state.user.as_ref().map(|u| u.id),
                    &app.get_reaction_choices(),
                ),
                can_pin: state.scope.is_some_and(|scope| {
                    matches!(scope, Scope::Conversation(_))
                        || state.capabilities["manage_messages_channel_ids"]
                            .as_array()
                            .is_some_and(|ids| {
                                ids.iter()
                                    .any(|id| id.as_str() == Some(scope.id().to_string().as_str()))
                            })
                }),
                deleted: message.is_deleted || message.deleted_at.is_some(),
                attachments: ModelRc::new(VecModel::from(
                    message
                        .attachments
                        .iter()
                        .map(|attachment| AttachmentRow {
                            id: attachment.upload_id.to_string().into(),
                            filename: attachment.filename.clone().into(),
                            content_type: attachment.content_type.clone().into(),
                            kind: if attachment.content_type.starts_with("image/") {
                                "image"
                            } else if attachment.content_type.starts_with("video/") {
                                "video"
                            } else if attachment.content_type.starts_with("audio/") {
                                "audio"
                            } else {
                                "file"
                            }
                            .into(),
                            size: format_attachment_size(attachment.size).into(),
                            scan_notice: attachment_scan_notice(&attachment.scan_status).into(),
                            poster: images
                                .thumbnails
                                .get(&attachment.upload_id.to_string())
                                .cloned()
                                .unwrap_or_default(),
                            preview_state: images
                                .states
                                .get(&attachment.upload_id.to_string())
                                .cloned()
                                .unwrap_or_default(),
                            preview_progress: images
                                .progress
                                .get(&attachment.upload_id.to_string())
                                .map(|value| value.0)
                                .unwrap_or(-1.),
                            preview_text: images
                                .progress
                                .get(&attachment.upload_id.to_string())
                                .map(|value| value.1.clone())
                                .unwrap_or_default(),
                        })
                        .collect::<Vec<_>>(),
                )),
                id: message.id.to_string().into(),
                author: name.into(),
                initials: initials(name).into(),
                avatar_key: user
                    .and_then(|user| user.avatar_storage_id)
                    .map(|id| id.to_string())
                    .unwrap_or_default()
                    .into(),
                avatar: user
                    .and_then(|user| user.avatar_storage_id)
                    .and_then(|id| images.avatars.get(&id.to_string()))
                    .cloned()
                    .unwrap_or_default(),
                thumbnail_key: message
                    .attachments
                    .iter()
                    .find(|attachment| attachment.content_type.starts_with("image/"))
                    .map(|attachment| attachment.upload_id.to_string())
                    .unwrap_or_default()
                    .into(),
                thumbnail: message
                    .attachments
                    .iter()
                    .find(|attachment| attachment.content_type.starts_with("image/"))
                    .and_then(|attachment| images.thumbnails.get(&attachment.upload_id.to_string()))
                    .cloned()
                    .unwrap_or_default(),
                thumbnail_state: message
                    .attachments
                    .iter()
                    .find(|attachment| attachment.content_type.starts_with("image/"))
                    .and_then(|attachment| images.states.get(&attachment.upload_id.to_string()))
                    .cloned()
                    .unwrap_or_default(),
                time: preferences
                    .format_time(
                        message
                            .created_at
                            .with_timezone(&chrono::Local)
                            .fixed_offset(),
                    )
                    .into(),
                content: if message.is_deleted || message.deleted_at.is_some() {
                    "Message deleted".into()
                } else {
                    message.content.clone().unwrap_or_default().into()
                },
                reply: reply.into(),
                status: if message.is_pinned {
                    "Pinned".into()
                } else {
                    "".into()
                },
                own: message.author_id == state.user.as_ref().map(|u| u.id),
            }
        })
        .collect::<Vec<_>>();
    sync_message_rows(
        app,
        messages,
        account_changed || previous_scope != app.get_scope_id(),
    );
    app.set_history_focus_index(focus.map_or(-1, |index| index as i32));
    if focus.is_some()
        && (previous_focus != app.get_history_focus() || previous_scope != app.get_scope_id())
    {
        app.invoke_reveal_history_target();
    }
    // A send/refresh response can precede the watched Draft command. Never
    // replace unacknowledged keystrokes in the same account and destination.
    // Scope changes restore only the new destination's durable draft.
    if account_changed
        || previous_scope != app.get_scope_id()
        || app.get_draft() == app.get_acknowledged_draft()
        || app.get_draft().as_str() == state.draft
    {
        app.set_draft(state.draft.clone().into());
    }
    app.set_acknowledged_draft(state.draft.clone().into());
    app.set_reply_preview(
        state
            .reply
            .map(|id| id.to_string())
            .unwrap_or_default()
            .into(),
    );
    let channel = state
        .scope
        .and_then(|scope| state.channels.iter().find(|c| c.id == scope.id()));
    let voice = channel.is_some_and(|c| c.kind == "voice");
    app.set_voice_channel(voice);
    app.set_can_send(
        state.scope.is_some()
            && !voice
            && (state.server.is_none() || state.capabilities["timeout_until"].is_null()),
    );
    app.set_can_submit(app.get_can_send() && state.send_wait_seconds == 0);
    app.set_send_restriction(
        if state.server.is_some() && !state.capabilities["timeout_until"].is_null() {
            "You are timed out in this server.".into()
        } else if state.send_wait_seconds > 0 {
            format!("Slowmode: wait {} seconds", state.send_wait_seconds).into()
        } else {
            "".into()
        },
    );
    if previous_scope != app.get_scope_id() && app.get_dialog_title().is_empty() {
        app.invoke_focus_composer();
    }
    if previous_scope != app.get_scope_id() && app.get_media_inline() {
        app.invoke_media_action("close-player".into(), "".into(), "".into());
    }
    app.set_has_attachments(!state.uploads.is_empty());
    app.set_upload_summary(if state.uploads.is_empty() {
        "".into()
    } else {
        format!("{} attachment(s) ready", state.uploads.len()).into()
    });
    let title = channel
        .map(|c| c.name.clone())
        .or_else(|| {
            state
                .scope
                .and_then(|scope| state.conversations.iter().find(|c| c.id == scope.id()))
                .and_then(|c| {
                    c.participants
                        .iter()
                        .find(|u| Some(u.id) != state.user.as_ref().map(|u| u.id))
                })
                .map(|u| u.display_name.clone())
        })
        .unwrap_or_else(|| "Friends".into());
    app.set_conversation_title(title.into());
    app.set_sidebar_title(
        state
            .server
            .and_then(|id| state.servers.iter().find(|s| s.id == id))
            .map(|s| s.name.clone())
            .unwrap_or_else(|| "OrbitChat".into())
            .into(),
    );
    let mut actions = Vec::new();
    if state.server.is_some() {
        actions.extend(["Members", "Roles"].map(SharedString::from));
        for (capability, action) in [
            ("manage_channels", "Create text channel"),
            ("manage_channels", "Create voice channel"),
            ("manage_channels", "Create category"),
            ("manage_channels", "Manage channels"),
            ("create_invites", "Invites"),
            ("view_audit_log", "Audit log"),
            ("ban_members", "Bans"),
        ] {
            if state.capabilities[capability] == true {
                actions.push(action.into());
            }
        }
    }
    app.set_server_actions(ModelRc::new(VecModel::from(actions)));
    app.set_unread_total(
        state
            .unread
            .values()
            .fold(0u32, |a, n| a.saturating_add(*n))
            .min(i32::MAX as u32) as i32,
    );
    app.set_mention_total(
        state
            .mentions
            .values()
            .fold(0u32, |a, n| a.saturating_add(*n))
            .min(i32::MAX as u32) as i32,
    );
    app.set_typing_text(if state.typing.is_empty() {
        "".into()
    } else {
        format!(
            "{} typing…",
            state
                .typing
                .keys()
                .filter_map(|id| state.profiles.get(id))
                .map(|user| user.display_name.clone())
                .collect::<Vec<_>>()
                .join(", ")
        )
        .into()
    });
    let incoming = state.calls.iter().find(|call| {
        call.state == "ringing" && Some(call.caller_id) != state.user.as_ref().map(|u| u.id)
    });
    app.set_incoming_call_id(
        incoming
            .map(|call| call.call_id.to_string())
            .unwrap_or_default()
            .into(),
    );
    app.set_incoming_caller(
        incoming
            .and_then(|call| state.profiles.get(&call.caller_id))
            .map(|u| u.display_name.clone())
            .unwrap_or_else(|| {
                if incoming.is_some() {
                    "OrbitChat user".into()
                } else {
                    String::new()
                }
            })
            .into(),
    );
    app.set_direct_call_active(
        state
            .calls
            .iter()
            .any(|call| call.state == "accepted" || call.state == "ringing"),
    );
    let active_call = state
        .calls
        .iter()
        .find(|call| {
            call.call_id.to_string() == app.get_call_attempt_id().as_str()
                && matches!(call.state.as_str(), "ringing" | "accepted")
        })
        .or_else(|| {
            state.calls.iter().find(|call| {
                matches!(call.state.as_str(), "ringing" | "accepted")
                    && state.scope == Some(Scope::Conversation(call.conversation_id))
            })
        })
        .or_else(|| state.calls.iter().find(|call| call.state == "accepted"))
        .or_else(|| state.calls.iter().find(|call| call.state == "ringing"));
    app.set_direct_call_state(
        active_call
            .map(|call| call.state.as_str())
            .unwrap_or_default()
            .into(),
    );
    app.set_direct_call_scope_id(
        active_call
            .map(|call| call.conversation_id.to_string())
            .unwrap_or_default()
            .into(),
    );
    if app.get_call_status() == "idle"
        && let Some(call) = active_call
    {
        let title = state
            .conversations
            .iter()
            .find(|room| room.id == call.conversation_id)
            .and_then(|room| {
                room.participants
                    .iter()
                    .find(|person| Some(person.id) != state.user.as_ref().map(|u| u.id))
            })
            .map(|person| person.display_name.as_str())
            .unwrap_or("Voice call");
        app.set_call_title(title.into());
    }
}
#[derive(Default)]
struct UiImages {
    avatars: std::collections::BTreeMap<String, slint::Image>,
    thumbnails: std::collections::BTreeMap<String, slint::Image>,
    states: std::collections::BTreeMap<String, SharedString>,
    progress: std::collections::BTreeMap<String, (f32, SharedString)>,
}
fn existing_images(app: &OrbitChat) -> UiImages {
    let mut images = UiImages::default();
    if app.get_user_avatar().size().width > 0 {
        images
            .avatars
            .insert(app.get_user_avatar_key().to_string(), app.get_user_avatar());
    }
    for model in [app.get_navigation(), app.get_friends(), app.get_members()] {
        for row in model.iter() {
            if row.avatar.size().width > 0 {
                images
                    .avatars
                    .insert(row.avatar_key.to_string(), row.avatar);
            }
        }
    }
    for row in app.get_messages().iter() {
        for attachment in row.attachments.iter() {
            images.progress.insert(
                attachment.id.to_string(),
                (attachment.preview_progress, attachment.preview_text.clone()),
            );
            if attachment.poster.size().width > 0 {
                images
                    .thumbnails
                    .insert(attachment.id.to_string(), attachment.poster);
            }
            if images.states.len() < 128 && !attachment.preview_state.is_empty() {
                images
                    .states
                    .insert(attachment.id.to_string(), attachment.preview_state);
            }
        }
        if row.avatar.size().width > 0 {
            images
                .avatars
                .insert(row.avatar_key.to_string(), row.avatar);
        }
        if row.thumbnail.size().width > 0 {
            images
                .thumbnails
                .insert(row.thumbnail_key.to_string(), row.thumbnail);
        }
        if !row.thumbnail_key.is_empty() && images.states.len() < 128 {
            images
                .states
                .insert(row.thumbnail_key.to_string(), row.thumbnail_state);
        }
    }
    images.avatars = images.avatars.into_iter().take(32).collect();
    images.thumbnails = images.thumbnails.into_iter().take(32).collect();
    images
}
pub fn request_images(app: &OrbitChat, state: &Workspace) {
    if state.user.is_none() {
        return;
    }
    let images = existing_images(app);
    let mut requested = std::collections::HashSet::new();
    for attachment in state
        .messages
        .iter()
        .rev()
        .flat_map(|message| message.attachments.iter().rev())
        .filter(|attachment| attachment.content_type.starts_with("video/"))
        .filter(|attachment| {
            !images
                .thumbnails
                .contains_key(&attachment.upload_id.to_string())
        })
        .take(32)
    {
        app.invoke_media_action(
            "cache-video".into(),
            attachment.upload_id.to_string().into(),
            "".into(),
        );
    }
    for id in state
        .profiles
        .values()
        .filter_map(|user| user.avatar_storage_id)
        .chain(state.user.as_ref().and_then(|user| user.avatar_storage_id))
        .filter(|id| !images.avatars.contains_key(&id.to_string()))
        .chain(state.messages.iter().flat_map(|message| {
            message
                .attachments
                .iter()
                .filter(|attachment| attachment.content_type.starts_with("image/"))
                .map(|attachment| attachment.upload_id)
                .filter(|id| !images.thumbnails.contains_key(&id.to_string()))
        }))
    {
        let key = id.to_string();
        if requested.insert(id) {
            app.invoke_media_action("cache-image".into(), key.into(), "".into());
        }
        if requested.len() >= 32 {
            break;
        }
    }
}
pub fn dialog(app: &OrbitChat, value: Dialog) {
    if matches!(value.kind.as_str(), "inline-edit" | "inline-edit-result") {
        let Some(tag) = value.rows.first() else {
            return;
        };
        let session = format!(
            "{}:{}",
            tag["user"].as_str().unwrap_or_default(),
            tag["epoch"].as_u64().unwrap_or_default()
        );
        if app.get_session_key() != session
            || app.get_scope_id() != tag["scope"].as_str().unwrap_or_default()
        {
            return;
        }
        let id = tag["id"].as_str().unwrap_or_default();
        if value.kind == "inline-edit" {
            app.set_message_edit_scope(app.get_scope_id());
            app.set_message_edit_session(app.get_session_key());
            app.set_message_edit_id(id.into());
            app.set_message_edit_draft(value.field.into());
            app.set_message_edit_busy(false);
            app.set_message_edit_error("".into());
        } else if app.get_message_edit_id() == id {
            app.set_message_edit_busy(false);
            app.set_message_edit_error(value.description.clone().into());
            if value.description.is_empty() && app.get_message_edit_draft() == value.field {
                app.invoke_cancel_message_edit();
            }
        }
        return;
    }
    if value.kind == "react-message" {
        app.set_reaction_message_id(
            value
                .rows
                .first()
                .and_then(|row| row["id"].as_str())
                .unwrap_or_default()
                .into(),
        );
    }
    if value.kind == "search" {
        if value.preserve_fields
            && (app.get_dialog_title().is_empty()
                || app.get_dialog_kind() != "search"
                || app.get_field_value() != value.field)
        {
            return;
        }
        app.set_message_search_pending(false);
    }
    if value.kind == "user-search" {
        // Search replies must never overwrite newer input, re-open a dismissed
        // dialog or expose results for a different query.
        if value.preserve_fields
            && (app.get_dialog_title().is_empty()
                || app.get_dialog_kind() != "user-search"
                || app.get_field_value() != value.field)
        {
            return;
        }
        app.set_friend_search_pending(false);
        app.set_friend_search_term(if value.preserve_fields {
            value.field.clone().into()
        } else {
            "".into()
        });
    }
    // A delayed account response must not reopen a dismissed settings route or
    // overwrite a different section's form after the user has navigated away.
    if value.kind == "profile"
        && (!app.get_settings_open() || app.get_settings_section() != "profile")
    {
        return;
    }
    if value.preserve_fields
        && (app.get_dialog_title().is_empty() || app.get_dialog_kind() != value.kind)
    {
        return;
    }
    // Derive the fixed message menu from the same permission-filtered actions
    // used by the controller, without assuming their order or exposing attachments
    // as extra rows in the compact menu.
    let allowed =
        |action: &str| value.kind == "message" && value.actions.iter().any(|a| a == action);
    let pin_action = if allowed("Unpin") { "Unpin" } else { "Pin" };
    let delete_action = if allowed("Delete as moderator") {
        "Delete as moderator"
    } else {
        "Delete"
    };
    app.set_message_can_reply(allowed("Reply"));
    app.set_message_can_pin(allowed(pin_action));
    app.set_message_can_react(allowed("React"));
    app.set_message_can_edit(allowed("Edit"));
    app.set_message_can_delete(allowed(delete_action));
    app.set_message_can_source(allowed("View source"));
    app.set_message_pin_label(pin_action.into());
    app.set_message_delete_label(delete_action.into());
    app.set_dialog_read_only(value.read_only);
    app.set_dialog_title(value.title.into());
    app.set_dialog_kind(value.kind.into());
    app.set_dialog_description(value.description.into());
    app.set_field_label(value.field_label.into());
    if !value.preserve_fields {
        app.set_field_value(value.field.into());
    }
    app.set_second_label(value.second_label.into());
    if !value.preserve_fields {
        app.set_second_value(value.second.into());
    }
    app.set_dialog_actions(ModelRc::new(VecModel::from(
        value
            .actions
            .into_iter()
            .map(SharedString::from)
            .collect::<Vec<_>>(),
    )));
    app.set_dialog_rows(ModelRc::new(VecModel::from(
        value
            .rows
            .into_iter()
            .filter_map(|row| {
                let id = row
                    .get("id")
                    .or_else(|| row.get("message_id"))
                    .or_else(|| row.get("user").and_then(|u| u.get("id")))?
                    .as_str()?;
                let title = row
                    .get("excerpt")
                    .or_else(|| row.get("name"))
                    .or_else(|| row.get("display_name"))
                    .or_else(|| row.get("content"))
                    .or_else(|| row.get("action"))
                    .or_else(|| row.get("user").and_then(|u| u.get("display_name")))
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("Entry");
                Some(NavRow {
                    id: id.into(),
                    title: title.into(),
                    initials: initials(title).into(),
                    incoming_request: row["direction"] == "incoming" && row["state"] == "pending",
                    subtitle: if row.get("excerpt").is_some() {
                        let when = row["created_at"]
                            .as_str()
                            .and_then(|value| chrono::DateTime::parse_from_rfc3339(value).ok())
                            .map(|time| {
                                let local = time.with_timezone(&chrono::Local).fixed_offset();
                                let date = local.format("%d.%m.%Y").to_string();
                                let preferences = orbitchat::preferences::Preferences {
                                    clock_24h: app.get_clock_24h(),
                                    ..Default::default()
                                };
                                format!("{date} {}", preferences.format_time(local))
                            })
                            .unwrap_or_default();
                        [
                            row["author"]["display_name"]
                                .as_str()
                                .unwrap_or("Deleted user"),
                            row["scope_name"].as_str().unwrap_or("Conversation"),
                            when.as_str(),
                        ]
                        .into_iter()
                        .filter(|part| !part.is_empty())
                        .collect::<Vec<_>>()
                        .join(" · ")
                        .into()
                    } else if let Some(direction) = row["direction"].as_str() {
                        format!(
                            "{} · {}",
                            if direction == "incoming" {
                                "Incoming"
                            } else {
                                "Outgoing"
                            },
                            row["state"].as_str().unwrap_or("pending")
                        )
                        .into()
                    } else {
                        row.get("reason")
                            .or_else(|| row.get("state"))
                            .and_then(serde_json::Value::as_str)
                            .unwrap_or_default()
                            .into()
                    },
                    ..Default::default()
                })
            })
            .collect::<Vec<_>>(),
    )));
    if !value.preserve_fields {
        app.invoke_focus_dialog();
    }
}

fn reaction_rows(
    message: &orbitchat::network::models::Message,
    user: Option<Uuid>,
    choices: &ModelRc<crate::EmojiChoice>,
) -> ModelRc<ReactionRow> {
    let rows = orbitchat::application::SUPPORTED_REACTIONS
        .into_iter()
        .filter_map(|emoji| {
            let users = message
                .reactions
                .iter()
                .filter(|reaction| reaction["emoji"].as_str() == Some(emoji))
                .filter_map(|reaction| reaction["user_id"].as_str()?.parse::<Uuid>().ok())
                .collect::<std::collections::HashSet<_>>();
            if users.is_empty() {
                return None;
            }
            Some(ReactionRow {
                emoji: emoji.into(),
                count: users.len().min(i32::MAX as usize) as i32,
                mine: user.is_some_and(|id| users.contains(&id)),
                picture: choices
                    .iter()
                    .find(|choice| choice.glyph == emoji)
                    .map(|choice| choice.picture)
                    .unwrap_or_default(),
            })
        })
        .collect::<Vec<_>>();
    ModelRc::new(VecModel::from(rows))
}

fn scoped_command(app: &OrbitChat, command: Command) -> Option<Command> {
    let session = app.get_session_key();
    let (user, epoch) = session.split_once(':')?;
    let id = app.get_scope_id().parse().ok()?;
    Some(Command::Scoped {
        user: user.parse().ok()?,
        epoch: epoch.parse().ok()?,
        scope: if app.get_server_id().is_empty() {
            Scope::Conversation(id)
        } else {
            Scope::Channel(id)
        },
        command: Box::new(command),
    })
}

fn attachment_scan_notice(status: &str) -> &'static str {
    match status {
        "clean" => "",
        "not_scanned_size" => "Not scanned — file exceeds the scanner's supported size",
        "not_scanned" => "Not scanned for malware",
        "pending" => "Malware scan pending",
        _ => "Scan status unavailable",
    }
}

/// Keep Slint's row instances, input selection and scroll geometry alive during
/// workspace refreshes (typing, call ticks, read receipts and media progress).
/// Replacing the entire model caused ListView to estimate every row again,
/// transiently shrink content-height and mark an upward-scrolled view as tail.
pub(crate) fn sync_message_rows(app: &OrbitChat, rows: Vec<MessageRow>, reset: bool) {
    let model = app.get_messages();
    let Some(model) = model
        .as_any()
        .downcast_ref::<VecModel<MessageRow>>()
        .filter(|_| !reset)
    else {
        app.set_messages(ModelRc::new(VecModel::from(rows)));
        return;
    };
    let wanted: std::collections::HashSet<_> = rows.iter().map(|row| row.id.clone()).collect();
    for index in (0..model.row_count()).rev() {
        if model
            .row_data(index)
            .is_some_and(|row| !wanted.contains(&row.id))
        {
            model.remove(index);
        }
    }
    for (index, mut row) in rows.into_iter().enumerate() {
        if model
            .row_data(index)
            .is_none_or(|existing| existing.id != row.id)
        {
            if let Some(found) = (index..model.row_count())
                .find(|i| model.row_data(*i).is_some_and(|r| r.id == row.id))
            {
                model.remove(found);
            }
            model.insert(index, row);
            continue;
        }
        let existing = model.row_data(index).expect("existing message row");
        if existing.attachments.iter().eq(row.attachments.iter()) {
            row.attachments = existing.attachments.clone();
        }
        if existing.reactions.iter().eq(row.reactions.iter()) {
            row.reactions = existing.reactions.clone();
        }
        if existing != row {
            model.set_row_data(index, row);
        }
    }
}

fn format_attachment_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

fn message_groups(messages: &[orbitchat::network::models::Message]) -> Vec<bool> {
    let mut start = None;
    messages
        .iter()
        .enumerate()
        .map(|(index, message)| {
            let grouped = index > 0
                && message.author_id.is_some()
                && messages[index - 1].author_id == message.author_id
                && !messages[index - 1].is_deleted
                && !message.is_deleted
                && messages[index - 1].deleted_at.is_none()
                && message.deleted_at.is_none()
                && message.reply_to_id.is_none()
                && start.is_some_and(|time: chrono::DateTime<chrono::Utc>| {
                    let seconds = (message.created_at - time).num_seconds();
                    (0..300).contains(&seconds)
                        && time.date_naive() == message.created_at.date_naive()
                });
            if !grouped {
                start = Some(message.created_at);
            }
            grouped
        })
        .collect()
}

#[cfg(test)]
mod chat_layout_tests {
    use super::*;
    fn message(author: Option<uuid::Uuid>, seconds: i64) -> orbitchat::network::models::Message {
        serde_json::from_value(serde_json::json!({"id":uuid::Uuid::new_v4(),"author_id":author,
            "created_at":chrono::DateTime::from_timestamp(1_728_345_600 + seconds,0).unwrap(),"content":"Synthetic message"})).unwrap()
    }
    #[test]
    fn five_minute_groups_restart_from_the_group_start_and_break_on_authors_and_system_rows() {
        let a = uuid::Uuid::from_u128(1);
        let b = uuid::Uuid::from_u128(2);
        let rows = [
            message(Some(a), 0),
            message(Some(a), 299),
            message(Some(a), 300),
            message(Some(a), 301),
            message(Some(b), 302),
            message(Some(a), 303),
            message(None, 304),
            message(None, 305),
        ];
        assert_eq!(
            message_groups(&rows),
            vec![false, true, false, true, false, false, false, false]
        );
        let mut reply = message(Some(a), 1);
        reply.reply_to_id = Some(rows[0].id);
        assert_eq!(
            message_groups(&[rows[0].clone(), reply]),
            vec![false, false]
        );
    }
    #[test]
    fn deleted_and_reverse_timestamp_messages_never_extend_a_group() {
        let a = uuid::Uuid::from_u128(1);
        let mut deleted = message(Some(a), 2);
        deleted.is_deleted = true;
        assert_eq!(
            message_groups(&[
                message(Some(a), 1),
                deleted,
                message(Some(a), 3),
                message(Some(a), 0)
            ]),
            vec![false, false, false, false]
        );
    }
}
