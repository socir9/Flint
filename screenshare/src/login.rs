use crate::AppWindow;
use slint::ComponentHandle;
use std::{
    path::PathBuf,
    sync::{mpsc, Arc},
    time::Duration,
};

/// Implement with an account service. Called on a worker, never the UI thread.
pub trait LoginBackend: Send + Sync {
    fn retained_session(&self) -> bool {
        false
    }
    fn login(&self, identifier: &str, password: &str) -> Result<(), String>;
    /// Return a backend-issued session credential after successful login, never a password.
    fn remembered_session(&self, _identifier: &str) -> Result<Option<String>, String> {
        Ok(None)
    }
    /// Validate a saved session with the account service before entering the app.
    fn restore_session(&self, _identifier: &str, _session: &str) -> Result<(), String> {
        Err("Saved sign-in is unavailable. Please log in again.".into())
    }
    fn restore_without_marker(&self) -> bool { false }
    /// Discover saved server sessions independently of the UI preference marker.
    fn restore_on_startup(&self, identifier: &str, marker: Option<&str>) -> Result<bool, String> {
        match marker {
            Some(marker) => self.restore_session(identifier, marker).map(|()| true),
            None => Ok(false),
        }
    }
    fn register(&self, _username: &str, _password: &str) -> Result<(), String> {
        Err("Registration is not connected to an account service yet.".into())
    }
    fn set_remember(&self, _remember: bool) {}
    /// Return only after local cancellation and protected-storage sign-out.
    /// Server revocation must not delay this boundary.
    fn logout(&self) -> Result<(), String> {
        Ok(())
    }
    fn poll_feedback(&self) -> Option<String> {
        None
    }
    fn current_name(&self) -> Option<String> {
        None
    }
}
struct Demo;
impl LoginBackend for Demo {
    fn login(&self, _: &str, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn register(&self, _: &str, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn remembered_session(&self, _: &str) -> Result<Option<String>, String> {
        // This marker restores local demo access; it is not online authentication.
        Ok(Some("flint-local-demo-v1".into()))
    }
    fn restore_session(&self, identifier: &str, session: &str) -> Result<(), String> {
        if !identifier.trim().is_empty()
            && (session == "flint-local-demo-v1" || session == "shareview-local-demo-v1")
        {
            Ok(())
        } else {
            Err("Saved sign-in expired. Please log in again.".into())
        }
    }
}
enum Event {
    Login {
        result: Result<(), String>,
        warning: Option<String>,
    },
    Restored(Result<bool, String>),
    Registered {
        username: String,
        result: Result<(), String>,
    },
}
pub struct Runtime {
    _timer: slint::Timer,
}
fn save_preferences(
    path: &std::path::Path,
    remember: bool,
    identifier: &str,
    session: Option<&str>,
) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    let value = serde_json::json!({"remember": remember, "identifier": if remember { identifier } else { "" }, "session": if remember { session } else { None }});
    let temporary = path.with_extension("json.tmp");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let result = (|| -> std::io::Result<()> {
        let mut file = options.open(&temporary)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        }
        file.write_all(&serde_json::to_vec_pretty(&value)?)?;
        file.sync_all()?;
        std::fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(temporary);
    }
    result
}

fn validate(identifier: &str, password: &str) -> Result<(), String> {
    if identifier.trim().is_empty() {
        return Err("Enter your username.".into());
    }
    if password.is_empty() {
        return Err("Enter your password.".into());
    }
    Ok(())
}
fn validate_registration(username: &str, password: &str) -> Result<(), String> {
    if !(2..=32).contains(&username.len())
        || !username
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
    {
        return Err(
            "Use a username of 2–32 letters, numbers, dots, underscores or hyphens.".into(),
        );
    }
    if password.chars().count() < 8 {
        return Err("Use a password with at least 8 characters.".into());
    }
    Ok(())
}
fn clear_registration_passwords(app: &AppWindow) {
    app.set_register_password("".into());
    app.set_register_reveal(false);
}
pub fn setup(app: &AppWindow, path: PathBuf) -> Runtime {
    let runtime = setup_with_backend(app, path, Arc::new(Demo));
    app.set_login_demo(true);
    if !app.get_login_busy() {
        app.set_login_status(
            "Demo login: enter any username and password to explore the app.".into(),
        );
    }
    runtime
}
pub fn setup_with_backend(
    app: &AppWindow,
    path: PathBuf,
    backend: Arc<dyn LoginBackend>,
) -> Runtime {
    app.set_login_password("".into());
    app.set_login_reveal(false);
    app.set_login_busy(false);
    app.set_login_demo(false);
    app.set_register_visible(false);
    clear_registration_passwords(app);
    app.set_login_identifier("".into());
    app.set_login_remember(true);
    let mut remembered = None;
    if let Some(saved) = std::fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
    {
        app.set_login_remember(saved["remember"].as_bool().unwrap_or(true));
        if app.get_login_remember() {
            let identifier = saved["identifier"].as_str().unwrap_or("");
            app.set_login_identifier(identifier.into());
            if !identifier.trim().is_empty() {
                if let Some(session) = saved["session"].as_str().filter(|s| !s.is_empty()) {
                    remembered = Some((identifier.to_owned(), session.to_owned()));
                }
            }
        } else {
            app.set_login_identifier("".into());
        }
    }
    app.set_login_visible(true);
    app.set_login_status("".into());
    let (sender, receiver) = mpsc::channel();
    backend.set_remember(app.get_login_remember());
    if backend.retained_session()
        || (app.get_login_remember() && (remembered.is_some() || backend.restore_without_marker()))
    {
        let identifier = app.get_login_identifier().to_string();
        let session = remembered.map(|(_, marker)| marker);
        app.set_login_busy(true);
        app.set_login_status("Signing you in…".into());
        let backend = backend.clone();
        let sender = sender.clone();
        std::thread::spawn(move || {
            let result = backend.restore_on_startup(&identifier, session.as_deref());
            // The authenticated adapter preserves sessions on transient errors
            // and erases expired/revoked credentials itself.
            let _ = sender.send(Event::Restored(result));
        });
    }
    let weak = app.as_weak();
    let logout_path = path.clone();
    let logout_backend = backend.clone();
    app.on_login_signed_out(move || {
        let Some(app) = weak.upgrade() else { return };
        if app.get_login_busy() {
            return;
        }
        let logout_result = logout_backend.logout();
        if logout_result.is_err() {
            // A failed provider must not silently auto-restore on next startup.
            // Preserve the warning even if the nonsecret preference write works.
            app.set_login_remember(false);
        }
        app.invoke_session_cleared();
        app.invoke_call_ended();
        app.invoke_media_dismissed();
        app.set_call_open(false);
        app.set_chat_friend_open(false);
        app.set_profile_color_dialog(false);
        app.set_profile_account_dialog("".into());
        app.set_login_password("".into());
        app.set_login_reveal(false);
        clear_registration_passwords(&app);
        app.set_register_visible(false);
        app.set_chat_media_epoch(app.get_chat_media_epoch().wrapping_add(1));
        app.set_page(0);
        app.set_login_visible(true);
        #[cfg(not(target_os = "android"))]
        app.set_remember_warning("".into());
        match save_preferences(
            &logout_path,
            app.get_login_remember(),
            app.get_login_identifier().as_str(),
            None,
        ) {
            Ok(()) => app.set_login_status("You have been signed out.".into()),
            Err(error) => {
                // Removing the previous preference also removes remembered access.
                let removed = std::fs::remove_file(&logout_path);
                app.set_login_status(if removed.is_ok() {
                    "You have been signed out.".into()
                } else {
                    format!("Signed out, but could not clear saved sign-in: {error}").into()
                });
            }
        }
        if let Err(error) = logout_result {
            app.set_login_status(error.into());
        }
    });
    let login_sender = sender.clone();
    let login_backend = backend.clone();
    let weak = app.as_weak();
    let login_path = path.clone();
    app.on_login_submitted(move || {
        let Some(app) = weak.upgrade() else { return };
        if !app.get_login_visible() || app.get_register_visible() || app.get_login_busy() {
            return;
        }
        let identifier = app.get_login_identifier().trim().to_owned();
        let password = app.get_login_password().to_string();
        if let Err(error) = validate(&identifier, &password) {
            app.set_login_status(error.into());
            return;
        }
        app.set_login_identifier(identifier.clone().into());
        app.set_login_busy(true);
        app.set_login_status("".into());
        app.set_login_password("".into());
        app.set_login_reveal(false);
        let remember = app.get_login_remember();
        login_backend.set_remember(remember);
        let sender = login_sender.clone();
        let backend = login_backend.clone();
        let path = login_path.clone();
        std::thread::spawn(move || {
            let result = backend.login(&identifier, &password);
            let mut warning = None;
            if result.is_ok() {
                let session = if remember {
                    match backend.remembered_session(&identifier) {
                        Ok(session) => session,
                        Err(error) => {
                            warning =
                                Some(format!("Remember me could not save your session: {error}"));
                            None
                        }
                    }
                } else {
                    None
                };
                if let Err(error) =
                    save_preferences(&path, remember, &identifier, session.as_deref())
                {
                    warning = Some(format!("Could not save your login preference: {error}"));
                }
            }
            let _ = sender.send(Event::Login { result, warning });
        });
    });
    let weak = app.as_weak();
    app.on_login_recovery(move || {
        if let Some(app) = weak.upgrade() {
            app.set_login_status(
                "Password recovery will be available when the account service is connected.".into(),
            );
        }
    });
    let weak = app.as_weak();
    app.on_login_signup(move || {
        if let Some(app) = weak.upgrade() {
            if app.get_login_busy() || !app.get_login_visible() {
                return;
            }
            app.set_login_password("".into());
            app.set_login_reveal(false);
            clear_registration_passwords(&app);
            app.set_register_visible(true);
            app.set_login_status(
                if app.get_login_demo() {
                    "Demo registration creates a local profile; no online account is created."
                } else {
                    ""
                }
                .into(),
            );
        }
    });
    let weak = app.as_weak();
    app.on_register_back(move || {
        if let Some(app) = weak.upgrade() {
            if app.get_login_busy() {
                return;
            }
            clear_registration_passwords(&app);
            app.set_register_visible(false);
            app.set_login_status(
                if app.get_login_demo() {
                    "Demo login: enter any username and password to explore the app."
                } else {
                    ""
                }
                .into(),
            );
        }
    });
    let weak = app.as_weak();
    let register_backend = backend.clone();
    app.on_register_submitted(move || {
        let Some(app) = weak.upgrade() else { return };
        if !app.get_login_visible() || !app.get_register_visible() || app.get_login_busy() {
            return;
        }
        let username = app.get_register_username().trim().to_owned();
        let password = app.get_register_password().to_string();
        let validation = if app.get_login_demo() {
            validate_registration(&username, &password)
        } else {
            screenshare::network::api::validate_registration_input(&username, &password, &username)
                .map_err(|e| e.to_string())
        };
        if let Err(error) = validation {
            app.set_login_status(error.into());
            return;
        }
        app.set_login_busy(true);
        app.set_login_status("".into());
        clear_registration_passwords(&app);
        let sender = sender.clone();
        let backend = register_backend.clone();
        std::thread::spawn(move || {
            let result = backend.register(&username, &password);
            let _ = sender.send(Event::Registered { username, result });
        });
    });
    let weak = app.as_weak();
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(50),
        move || {
            let Some(app) = weak.upgrade() else { return };
            for event in receiver.try_iter() {
                app.set_login_busy(false);
                match event {
                    Event::Registered { username, result } => match result {
                        Ok(()) => {
                            app.invoke_profile_name_edited(username.clone().into());
                            app.set_login_identifier(username.into());
                            app.set_register_visible(false);
                            app.set_login_status(
                                if app.get_login_demo() {
                                    "Demo profile created. Log in to continue."
                                } else {
                                    "Account created. Log in to continue."
                                }
                                .into(),
                            );
                        }
                        Err(error) => app.set_login_status(error.into()),
                    },
                    Event::Login { result, warning } => match result {
                        Ok(()) => {
                            if let Some(name) = backend.current_name() {
                                app.set_profile_name(name.into());
                            }
                            #[cfg(not(target_os = "android"))]
                            app.set_remember_warning(warning.unwrap_or_default().into());
                            #[cfg(target_os = "android")]
                            let _ = warning;
                            app.invoke_session_ready();
                            app.set_login_visible(false);
                            app.set_chat_media_epoch(app.get_chat_media_epoch().wrapping_add(1));
                            app.set_page(0);
                            app.set_login_status("".into());
                        }
                        Err(error) => app.set_login_status(error.into()),
                    },
                    Event::Restored(result) => match result {
                        Ok(false) => app.set_login_status("".into()),
                        Ok(true) => {
                            if let Some(name) = backend.current_name() {
                                app.set_profile_name(name.into());
                            }
                            app.invoke_session_ready();
                            app.set_login_visible(false);
                            app.set_chat_media_epoch(app.get_chat_media_epoch().wrapping_add(1));
                            app.set_page(0);
                            app.set_login_status("".into());
                        }
                        Err(error) => app.set_login_status(error.into()),
                    },
                }
            }
            if let Some(feedback) = backend.poll_feedback() {
                app.set_login_status(feedback.into());
            }
        },
    );
    Runtime { _timer: timer }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registration_validates_username_and_password() {
        assert!(validate_registration("blender", "password").is_ok());
        assert!(validate_registration("blender", " password ").is_ok());
        for (username, password) in [
            ("", "password"),
            ("bad name", "password"),
            ("blender", "short"),
            ("blender", ""),
        ] {
            assert!(validate_registration(username, password).is_err());
        }
    }
}
