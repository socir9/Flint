use super::{endpoints::Endpoints, models::*, vault::SecretStore};
use futures_util::StreamExt;
use reqwest::{
    cookie::{CookieStore, Jar},
    header, Client, Method, StatusCode, Url,
};
use secrecy::{ExposeSecret, SecretString};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    fmt,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use tokio::sync::{Mutex, Semaphore};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

#[path = "file_transfer.rs"]
mod file_transfer;
#[path = "multipart.rs"]
mod multipart;
#[path = "resumable_download.rs"]
mod resumable_download;
#[path = "ram_playback.rs"]
mod ram_playback;
#[path = "fingerprint.rs"]
mod fingerprint;
pub use ram_playback::{RamPlayback, is_ram_playback, clear_playback_cache};
#[cfg(test)]
#[path = "transfer_tests.rs"]
mod transfer_tests;
#[cfg(test)]
#[path = "upload_completion_tests.rs"]
mod upload_completion_tests;
pub use file_transfer::DownloadedFile;

const JSON_LIMIT: usize = 4 * 1024 * 1024;
type DownloadCallback = Arc<dyn Fn(u64, Option<u64>) + Send + Sync>;
#[derive(Clone)]
struct DownloadObserver {
    cancel: CancellationToken,
    callback: DownloadCallback,
}
struct BodyReadOptions {
    limit: usize,
    download: Option<DownloadObserver>,
}
pub struct UploadFile<'a> {
    pub path: &'a std::path::Path,
    pub content_type: &'a str,
    pub purpose: &'a str,
    pub scope: Option<Scope>,
}
/// One user-selected transfer. Keep this value across an explicit retry, and
/// drop it on discard/account change. Never serialize presigned storage fields.
#[derive(Default)]
pub struct UploadAttempt {
    binding: Option<(u64, Value)>,
    prepare_started: bool,
    prepared: Option<PreparedUpload>,
    stored: bool,
    complete_started: bool,
    multipart: Option<Uuid>,
    multipart_nonce: Option<Uuid>,
    journal_directory: Option<std::path::PathBuf>,
    journal: Option<std::path::PathBuf>,
    part_digests: Option<(u64, Vec<String>)>,
}
impl UploadAttempt {
    pub fn set_journal_directory(&mut self, directory: std::path::PathBuf) {
        self.journal_directory = Some(directory);
    }
}
#[derive(Debug, Clone)]
pub struct ApiError {
    pub status: u16,
    pub code: String,
    pub message: String,
    pub retry_after_seconds: Option<u64>,
}
impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}
impl std::error::Error for ApiError {}
impl ApiError {
    pub fn local(code: &str, message: &str) -> Self {
        Self {
            status: 0,
            code: code.into(),
            message: message.into(),
            retry_after_seconds: None,
        }
    }
    pub fn cancelled() -> Self {
        Self::local("cancelled", "The operation was cancelled")
    }
}

pub fn validate_registration_input(
    username: &str,
    password: &str,
    display_name: &str,
) -> Result<(), ApiError> {
    if !(3..=32).contains(&username.len())
        || !username
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'.')
    {
        return Err(ApiError::local(
            "validation_failed",
            "Use 3–32 letters, numbers, underscores or dots for your username.",
        ));
    }
    if display_name.trim().is_empty() || display_name.chars().count() > 64 {
        return Err(ApiError::local(
            "validation_failed",
            "Enter a display name with 1–64 characters.",
        ));
    }
    if password.chars().count() < 8 || password.len() > 1024 {
        return Err(ApiError::local(
            "weak_password",
            "Use a password with at least 8 characters and at most 1024 UTF-8 bytes.",
        ));
    }
    if password
        .to_lowercase()
        .contains(&username.to_ascii_lowercase())
    {
        return Err(ApiError::local(
            "weak_password",
            "Your password must not contain your username, even with different capitalization.",
        ));
    }
    Ok(())
}

fn authentication_error(path: &str, code: &str, value: &Value) -> Option<&'static str> {
    if !matches!(path, "auth/register" | "auth/login") {
        return None;
    }
    match code {
        "username_unavailable" => Some("This username is already taken. Choose another username."),
        "invalid_credentials" => Some("The username or password is incorrect."),
        "weak_password" => Some(
            match value
                .pointer("/error/details/reason")
                .and_then(Value::as_str)
            {
                Some("password_contains_username") => {
                    "Your password must not contain your username, even with different capitalization."
                }
                _ => "Use a password with at least 8 characters. Do not include your username.",
            },
        ),
        "validation_failed" => {
            let field = value
                .pointer("/error/details")
                .and_then(Value::as_array)
                .and_then(|items| items.first())
                .and_then(|item| item.get("location"))
                .and_then(Value::as_array)
                .and_then(|location| location.last())
                .and_then(Value::as_str);
            Some(match field {
                Some("password") => {
                    "Use a password with at least 8 characters and at most 1024 UTF-8 bytes."
                }
                Some("username") => {
                    "Use 3–32 letters, numbers, underscores or dots for your username."
                }
                Some("display_name") => "Enter a display name with 1–64 characters.",
                _ => {
                    "Check your account details. Passwords need at least 8 characters and must not contain your username."
                }
            })
        }
        _ => None,
    }
}

fn relationship_error(path: &str, code: &str, status: StatusCode) -> Option<&'static str> {
    if path != "friends/requests" && !path.starts_with("friends/requests/") {
        return None;
    }
    Some(match code {
        "self_relationship" => "You cannot send a friend request to your own account.",
        "already_friends" => "You are already friends. Open your friend list.",
        "friend_request_pending" => {
            "A friend request is already pending. Check incoming and outgoing requests."
        }
        "friend_request_not_pending" => {
            "This request was already answered. Refresh the request list."
        }
        "friend_request_not_found" => {
            "This request is no longer available. Refresh the request list."
        }
        "relationship_blocked" => "This friendship is unavailable. Check your blocked users.",
        "user_not_found" => {
            "This account is no longer available. Search again before sending a request."
        }
        _ => match status {
            StatusCode::UNAUTHORIZED => {
                "Your session expired. Sign in again before managing friend requests."
            }
            StatusCode::FORBIDDEN => {
                "You do not have permission to respond to this friend request."
            }
            StatusCode::TOO_MANY_REQUESTS => "Please wait before sending another friend request.",
            StatusCode::CONFLICT => {
                "The request changed. Refresh incoming and outgoing requests before trying again."
            }
            StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY => {
                "Check the selected account before sending the friend request."
            }
            status if status.is_server_error() => {
                "Friend requests are temporarily unavailable. Try again shortly."
            }
            _ => {
                "The friend request could not be completed. Refresh the request list and try again."
            }
        },
    })
}

#[cfg(test)]
mod registration_tests {
    use super::*;

    #[test]
    fn registration_checks_the_actual_password_and_username_constraints() {
        assert!(validate_registration_input("river", "abcdefg", "River").is_err());
        assert!(validate_registration_input("river", "abcdefgh", "River").is_ok());
        assert!(validate_registration_input("river", "ąąąąąąą", "River").is_err());
        assert!(validate_registration_input("river", "ąąąąąąąą", "River").is_ok());
        assert!(validate_registration_input("river", "A RIVER flows at dusk", "River").is_err());
        assert!(
            validate_registration_input("two words", "calm bright constellation", "River").is_err()
        );
        assert!(validate_registration_input("river", "calm bright constellation", " ").is_err());
        assert!(validate_registration_input("river", "calm bright constellation", "River").is_ok());
    }

    #[test]
    fn friend_request_failures_use_contract_codes_without_echoed_server_data() {
        for (code, expected) in [
            ("friend_request_pending", "already pending"),
            ("friend_request_not_pending", "already answered"),
            ("friend_request_not_found", "no longer available"),
            ("already_friends", "already friends"),
            ("self_relationship", "your own account"),
        ] {
            let message =
                relationship_error("friends/requests", code, StatusCode::CONFLICT).unwrap();
            assert!(message.contains(expected), "Wrong fixed message for {code}");
        }
        assert!(relationship_error(
            "friends/requests/opaque/accept",
            "friend_request_not_pending",
            StatusCode::CONFLICT
        )
        .is_some());
        assert!(
            relationship_error("messages", "friend_request_pending", StatusCode::CONFLICT)
                .is_none()
        );
        assert_eq!(
            relationship_error(
                "friends/requests",
                "unrecognized",
                StatusCode::SERVICE_UNAVAILABLE
            ),
            Some("Friend requests are temporarily unavailable. Try again shortly.")
        );
    }

    #[test]
    fn actionable_auth_errors_never_display_server_echoed_input() {
        let value = json!({"error":{"message":"untrusted secret echo","details":[{"location":["body","password"],"message":"secret echo","input":"sensitive input"}]}});
        let message = authentication_error("auth/register", "validation_failed", &value).unwrap();
        assert!(message.contains("8"));
        assert!(!message.contains("echo") && !message.contains("sensitive"));
        assert!(authentication_error("messages", "validation_failed", &value).is_none());
        assert!(authentication_error("auth/register", "arbitrary_code", &value).is_none());
    }
}
struct AuthState {
    token: Option<SecretString>,
    jar: Arc<Jar>,
    cookies: HashMap<String, String>,
    expires: Option<chrono::DateTime<chrono::Utc>>,
    access_expires: Option<chrono::DateTime<chrono::Utc>>,
    cancel: CancellationToken,
}
impl Default for AuthState {
    fn default() -> Self {
        Self {
            token: None,
            jar: Arc::new(Jar::default()),
            cookies: HashMap::new(),
            expires: None,
            access_expires: None,
            cancel: CancellationToken::new(),
        }
    }
}
#[derive(Serialize, Deserialize)]
struct SavedSession {
    cookies: HashMap<String, String>,
    expires: chrono::DateTime<chrono::Utc>,
}
#[derive(Deserialize)]
struct AuthResponse {
    access_token: String,
    session: Value,
    expires_in: Option<i64>,
}
#[derive(Clone)]
pub struct ApiClient {
    pub endpoints: Endpoints,
    http: Client,
    file_http: Client,
    requests: Arc<Semaphore>,
    revocation_requests: Arc<Semaphore>,
    file_requests: Arc<Semaphore>,
    playback_requests: Arc<Semaphore>,
    state: Arc<Mutex<AuthState>>,
    refresh_gate: Arc<Mutex<()>>,
    persist_gate: Arc<Mutex<()>>,
    epoch: Arc<AtomicU64>,
    vault: Arc<dyn SecretStore>,
    pub persistence_error: Arc<Mutex<Option<String>>>,
    bound_epoch: Option<u64>,
}

/// Captured old-account credentials used only for best-effort server revocation.
/// Local memory is invalidated before this value is returned. The UI adapter
/// must check local_error() before reporting protected-storage sign-out success.
pub struct PendingLogout {
    api: ApiClient,
    all: bool,
    local_error: Option<ApiError>,
}
impl PendingLogout {
    pub fn local_error(&self) -> Option<&ApiError> {
        self.local_error.as_ref()
    }

    pub async fn revoke(self) -> Result<(), ApiError> {
        let remote = self.api.revoke_captured_session(self.all).await;
        match self.local_error {
            Some(error) => Err(error),
            None => remote,
        }
    }
}

// A detached refresh may rotate the old server cookie, but must never restore it
// to the signed-out profile or touch a replacement account's credential store.
struct RevocationVault;
impl SecretStore for RevocationVault {
    fn read(&self) -> Result<Option<String>, String> {
        Ok(None)
    }
    fn write(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn clear(&self) -> Result<(), String> {
        Ok(())
    }
}

impl ApiClient {
    pub fn new(endpoints: Endpoints, vault: Arc<dyn SecretStore>) -> Result<Self, ApiError> {
        let http = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .user_agent("OrbitChat-Rust/0.1")
            .build()
            .map_err(|_| ApiError::local("transport", "Could not initialize HTTPS"))?;
        // File operations have progress/idle deadlines, not a total duration
        // proportional to neither size nor the user's connection speed.
        let file_http = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .user_agent("OrbitChat-Rust/0.1")
            .build()
            .map_err(|_| ApiError::local("transport", "Could not initialize file HTTPS"))?;
        Ok(Self {
            endpoints,
            http,
            file_http,
            requests: Arc::new(Semaphore::new(6)),
            revocation_requests: Arc::new(Semaphore::new(2)),
            file_requests: Arc::new(Semaphore::new(2)),
            playback_requests: Arc::new(Semaphore::new(2)),
            state: Arc::new(Mutex::new(AuthState::default())),
            refresh_gate: Arc::new(Mutex::new(())),
            persist_gate: Arc::new(Mutex::new(())),
            epoch: Arc::new(AtomicU64::new(0)),
            vault,
            persistence_error: Arc::new(Mutex::new(None)),
            bound_epoch: None,
        })
    }
    pub fn epoch(&self) -> u64 {
        self.epoch.load(Ordering::SeqCst)
    }
    /// Keep every continuation of an operation on the session which started it.
    pub fn scoped(&self, epoch: u64) -> Self {
        let mut scoped = self.clone();
        scoped.bound_epoch = Some(self.bound_epoch.unwrap_or(epoch));
        scoped
    }
    /// Share authentication/epoch/cancellation, reserve a bounded HTTP pool for
    /// a client work class. Create once per class, not once per request.
    pub fn with_request_limit(&self, limit: usize) -> Self {
        assert!(limit > 0);
        let mut client = self.clone();
        client.requests = Arc::new(Semaphore::new(limit));
        client
    }
    fn operation_epoch(&self) -> Result<u64, ApiError> {
        let epoch = self.bound_epoch.unwrap_or_else(|| self.epoch());
        if epoch != self.epoch() {
            return Err(ApiError::cancelled());
        }
        Ok(epoch)
    }
    pub async fn cancel_token(&self) -> CancellationToken {
        let state = self.state.lock().await;
        if self.operation_epoch().is_err() {
            let cancelled = CancellationToken::new();
            cancelled.cancel();
            return cancelled;
        }
        state.cancel.clone()
    }
    pub async fn access_token(&self) -> Result<String, ApiError> {
        let state = self.state.lock().await;
        self.operation_epoch()?;
        state
            .token
            .as_ref()
            .map(|t| t.expose_secret().to_owned())
            .ok_or_else(|| ApiError::local("unauthenticated", "Sign in first"))
    }
    pub async fn invalidate(&self) {
        let _ = self.invalidate_epoch(self.bound_epoch).await;
    }
    async fn invalidate_epoch(&self, expected: Option<u64>) -> Result<u64, ApiError> {
        let mut state = self.state.lock().await;
        if expected.is_some_and(|epoch| epoch != self.epoch()) {
            return Err(ApiError::cancelled());
        }
        let epoch = self.epoch.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
        state.cancel.cancel();
        *state = AuthState::default();
        drop(state);
        let _serial = self.persist_gate.lock().await;
        if epoch != self.epoch() {
            return Err(ApiError::cancelled());
        }
        let vault = self.vault.clone();
        let cleared = tokio::task::spawn_blocking(move || vault.clear())
            .await
            .ok()
            .and_then(Result::ok);
        if epoch != self.epoch() {
            return Err(ApiError::cancelled());
        }
        if cleared.is_none() {
            *self.persistence_error.lock().await =
                Some("Protected session could not be cleared".into());
        }
        Ok(epoch)
    }
    async fn persist(&self, epoch: u64) -> Result<(), ApiError> {
        let _serial = self.persist_gate.lock().await;
        if epoch != self.epoch() {
            return Err(ApiError::cancelled());
        }
        let state = self.state.lock().await;
        let snapshot = state.expires.map(|expires| SavedSession {
            cookies: state.cookies.clone(),
            expires,
        });
        drop(state);
        let Some(snapshot) = snapshot else {
            return Ok(());
        };
        if snapshot.cookies.is_empty() {
            *self.persistence_error.lock().await = Some(
                "The server did not provide a refresh cookie, so Remember me cannot save this sign-in.".into(),
            );
            return Ok(());
        }
        let encoded = serde_json::to_string(&snapshot)
            .map_err(|_| ApiError::local("storage", "Could not encode protected session"))?;
        let vault = self.vault.clone();
        let saved = tokio::task::spawn_blocking(move || vault.write(&encoded)).await;
        *self.persistence_error.lock().await = match saved {
            Ok(Ok(())) => None,
            Ok(Err(reason)) => Some(reason),
            Err(_) => Some(
                "Protected storage worker failed; sign-in is kept for this session only".into(),
            ),
        };
        if epoch != self.epoch() {
            return Err(ApiError::cancelled());
        }
        Ok(())
    }
    pub async fn retry_protected_storage(&self) -> Result<(), ApiError> {
        let epoch = self.operation_epoch()?;
        if self.state.lock().await.token.is_none() {
            return Err(ApiError::local("unauthenticated", "Sign in first"));
        }
        self.persist(epoch).await?;
        if let Some(reason) = self.persistence_error.lock().await.clone() {
            return Err(ApiError::local("storage", &reason));
        }
        Ok(())
    }
    /// A desktop may start before networking is ready. Preserve the saved
    /// refresh session and retry transient errors; never retry rejected sessions.
    pub async fn restore_with_retry(&self) -> Result<Option<User>, ApiError> {
        let epoch = self.operation_epoch()?;
        for attempt in 0..3 {
            let result = self.restore().await;
            let retry = result.as_ref().err().is_some_and(|error|
                error.code == "network" || error.status == 429 || error.status >= 500);
            if !retry || attempt == 2 { return result; }
            if self.epoch() != epoch { return Err(ApiError::cancelled()); }
            tokio::time::sleep(Duration::from_secs(1 + attempt * 2)).await;
            if self.epoch() != epoch { return Err(ApiError::cancelled()); }
        }
        unreachable!()
    }
    async fn load_saved_session(&self) -> Result<bool, ApiError> {
        let epoch = self.operation_epoch()?;
        let vault = self.vault.clone();
        let read = tokio::task::spawn_blocking(move || vault.read()).await;
        if epoch != self.epoch() {
            return Err(ApiError::cancelled());
        }
        let encoded = match read {
            Ok(Ok(value)) => value,
            failed => {
                *self.persistence_error.lock().await = Some(match failed {
                    Ok(Err(reason)) => reason,
                    _ => "Protected storage worker failed; sign in for this session".into(),
                });
                return Ok(false);
            }
        };
        let Some(encoded) = encoded else {
            return Ok(false);
        };
        let saved: SavedSession = match serde_json::from_str(&encoded) {
            Ok(saved) => saved,
            Err(_) => {
                let cleared_epoch = self.invalidate_epoch(Some(epoch)).await?;
                if cleared_epoch != self.epoch() {
                    return Err(ApiError::cancelled());
                }
                *self.persistence_error.lock().await = Some(
                    "The saved protected session was invalid and has been cleared. Sign in again."
                        .into(),
                );
                return Ok(false);
            }
        };
        if saved.expires <= chrono::Utc::now() {
            self.invalidate_epoch(Some(epoch)).await?;
            return Ok(false);
        }
        if epoch != self.epoch() {
            return Err(ApiError::cancelled());
        }
        let mut state = self.state.lock().await;
        let auth_url = self.endpoints.api.join("auth/refresh").unwrap();
        if epoch != self.epoch() {
            return Err(ApiError::cancelled());
        }
        for (name, cookie) in &saved.cookies {
            if !["orbitchat_refresh", "__Host-orbitchat_refresh"].contains(&name.as_str()) {
                return Err(ApiError::local(
                    "storage",
                    "Protected session cookie is invalid",
                ));
            }
            state.jar.add_cookie_str(cookie, &auth_url);
        }
        state.cookies = saved.cookies;
        state.expires = Some(saved.expires);
        drop(state);
        Ok(true)
    }
    pub async fn restore(&self) -> Result<Option<User>, ApiError> {
        let epoch = self.operation_epoch()?;
        if !self.load_saved_session().await? { return Ok(None); }
        match self.refresh(epoch, None).await {
            Ok(()) => self.scoped(epoch).get("users/me").await.map(Some),
            Err(error) if error.status == 401 => Ok(None),
            Err(error) => Err(error),
        }
    }
    pub async fn authenticate(
        &self,
        username: &str,
        password: &str,
        display_name: Option<&str>,
    ) -> Result<User, ApiError> {
        if let Some(name) = display_name {
            validate_registration_input(username, password, name)?;
        }
        self.operation_epoch()?;
        let epoch = self.invalidate_epoch(self.bound_epoch).await?;
        let mut body =
            json!({"username":username,"password":password,"device_name":"OrbitChat Rust"});
        let endpoint = if let Some(name) = display_name {
            body["display_name"] = name.into();
            "auth/register"
        } else {
            "auth/login"
        };
        let response: AuthResponse = self
            .raw_json(Method::POST, endpoint, Some(body), None, epoch, JSON_LIMIT)
            .await?;
        self.accept_auth(response, epoch).await?;
        self.scoped(epoch).get("users/me").await
    }
    async fn accept_auth(&self, response: AuthResponse, epoch: u64) -> Result<(), ApiError> {
        let mut state = self.state.lock().await;
        if epoch != self.epoch() {
            return Err(ApiError::cancelled());
        }
        state.token = Some(SecretString::from(response.access_token));
        state.access_expires = Some(
            chrono::Utc::now()
                + chrono::Duration::seconds(response.expires_in.unwrap_or(600).clamp(1, 86400)),
        );
        state.expires = response
            .session
            .get("expires_at")
            .and_then(Value::as_str)
            .and_then(|v| v.parse().ok());
        drop(state);
        self.persist(epoch).await
    }
    async fn refresh(&self, epoch: u64, previous: Option<String>) -> Result<(), ApiError> {
        let _single = self.refresh_gate.lock().await;
        if epoch != self.epoch() {
            return Err(ApiError::cancelled());
        }
        if let Some(previous) = previous {
            let state = self.state.lock().await;
            if state
                .token
                .as_ref()
                .is_some_and(|t| t.expose_secret() != previous)
            {
                return Ok(());
            }
        }
        let response: Result<AuthResponse, ApiError> = self
            .raw_json(Method::POST, "auth/refresh", None, None, epoch, JSON_LIMIT)
            .await;
        let response = match response {
            Ok(response) => response,
            Err(error) => {
                if error.status == 401 {
                    self.invalidate_epoch(Some(epoch)).await?;
                }
                return Err(error);
            }
        };
        self.accept_auth(response, epoch).await
    }
    /// Cancel the live session and make restart restoration impossible, without
    /// waiting for refresh/revocation HTTP. Only local persistence is awaited.
    pub async fn begin_logout(&self, all: bool) -> Result<PendingLogout, ApiError> {
        let expected = self.operation_epoch()?;
        let (mut captured, epoch) = {
            let mut state = self.state.lock().await;
            if expected != self.epoch() {
                return Err(ApiError::cancelled());
            }
            state.cancel.cancel();
            let captured = std::mem::take(&mut *state);
            let epoch = self.epoch.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
            (captured, epoch)
        };
        captured.cancel = CancellationToken::new();
        let mut detached = self.clone();
        // All logout cycles share two background HTTP slots. They must never
        // occupy the active account's six slots, including during refresh.
        detached.requests = self.revocation_requests.clone();
        detached.state = Arc::new(Mutex::new(captured));
        detached.epoch = Arc::new(AtomicU64::new(0));
        detached.bound_epoch = None;
        detached.refresh_gate = Arc::new(Mutex::new(()));
        detached.persist_gate = Arc::new(Mutex::new(()));
        detached.persistence_error = Arc::new(Mutex::new(None));
        detached.vault = Arc::new(RevocationVault);

        // A persistence write already in progress must finish before clearing.
        // A newer login owns its own clearing; an old logout must not erase it.
        let _serial = self.persist_gate.lock().await;
        let local_error = if self.epoch() == epoch {
            let vault = self.vault.clone();
            let cleared = tokio::task::spawn_blocking(move || {
                let deletion = vault.clear();
                // ProfileVault can durably tombstone a locked provider. Verify
                // that protection, and also detect a provider's silent no-op.
                match vault.read() {
                    Ok(None) => Ok(()),
                    _ => Err(deletion
                        .err()
                        .unwrap_or_else(|| "Saved sign-in is still available".into())),
                }
            })
            .await;
            if matches!(cleared, Ok(Ok(()))) {
                None
            } else {
                Some(ApiError::local("storage", "Signed out of this session, but saved sign-in could not be cleared. Turn off Remember me and retry signing out."))
            }
        } else {
            None
        };
        if self.epoch() == epoch {
            *self.persistence_error.lock().await = local_error.as_ref().map(ToString::to_string);
        }
        Ok(PendingLogout {
            api: detached,
            all,
            local_error,
        })
    }

    pub async fn logout(&self, all: bool) -> Result<(), ApiError> {
        self.begin_logout(all).await?.revoke().await
    }

    async fn revoke_captured_session(&self, all: bool) -> Result<(), ApiError> {
        let epoch = self.operation_epoch()?;
        // This API owns only captured old credentials and a non-persistent vault.
        // Expired access can still be renewed to revoke that server session.
        if let Err(error) = self.scoped(epoch).realtime_token(false).await {
            if error.code == "cancelled" {
                return Err(error);
            }
            if self.epoch() == epoch {
                self.invalidate_epoch(Some(epoch)).await?;
            }
            return Err(ApiError::local(
                "logout",
                "Signed out locally; server revocation could not be confirmed",
            ));
        }
        let url = self
            .endpoints
            .api
            .join(if all {
                "auth/logout-all"
            } else {
                "auth/logout"
            })
            .map_err(|_| ApiError::local("endpoint", "Invalid logout endpoint"))?;
        let state = self.state.lock().await;
        if epoch != self.epoch() {
            return Err(ApiError::cancelled());
        }
        let token = state
            .token
            .as_ref()
            .map(|token| token.expose_secret().to_owned());
        let cookie = state.jar.cookies(&url);
        drop(state);
        self.invalidate_epoch(Some(epoch)).await?;
        let mut request = self
            .http
            .post(url)
            .header(header::ORIGIN, "orbitchat://app");
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
        if let Some(cookie) = cookie {
            request = request.header(header::COOKIE, cookie);
        }
        // This direct send follows detached invalidation, so only acquire its
        // budget here; normal epoch/cancellation checks would reject it.
        let _permit = self
            .requests
            .acquire()
            .await
            .map_err(|_| ApiError::cancelled())?;
        let response = request.send().await.map_err(|_| {
            ApiError::local(
                "logout",
                "Signed out locally; server revocation could not be confirmed",
            )
        })?;
        if !response.status().is_success() {
            return Err(ApiError::local(
                "logout",
                "Signed out locally; server revocation was rejected",
            ));
        }
        Ok(())
    }
    pub async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, ApiError> {
        self.request(Method::GET, path, None, None).await
    }
    pub async fn mutate<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<T, ApiError> {
        self.request(method, path, body, None).await
    }
    pub async fn request<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
        nonce: Option<Uuid>,
    ) -> Result<T, ApiError> {
        let epoch = self.operation_epoch()?;
        let token = self.scoped(epoch).access_token().await.ok();
        let result = self
            .raw_json(method.clone(), path, body.clone(), nonce, epoch, JSON_LIMIT)
            .await;
        // An explicit auth rejection happens before the backend mutation. Retry
        // once after single-flight renewal, never after an ambiguous transport/5xx failure.
        if result.as_ref().is_err_and(|e: &ApiError| e.status == 401) {
            self.refresh(epoch, token).await?;
            self.raw_json(method, path, body, nonce, epoch, JSON_LIMIT)
                .await
        } else {
            result
        }
    }
    async fn raw_json<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
        nonce: Option<Uuid>,
        epoch: u64,
        limit: usize,
    ) -> Result<T, ApiError> {
        let bytes = self
            .raw_bytes(method, path, body, nonce, epoch, limit)
            .await?;
        let value = if bytes.is_empty() {
            b"null".as_slice()
        } else {
            &bytes
        };
        serde_json::from_slice(value).map_err(|error| {
            let detail = error.to_string();
            let missing = if detail.starts_with("missing field ") {
                detail.split(" at line").next().unwrap_or("schema mismatch")
            } else {
                "schema mismatch"
            };
            ApiError::local(
                "protocol",
                &format!(
                    "Invalid server data for {}: {missing}",
                    path.split('?').next().unwrap_or("API")
                ),
            )
        })
    }
    pub async fn download(&self, id: Uuid, limit: usize) -> Result<Vec<u8>, ApiError> {
        self.download_body(id, limit, None).await
    }
    /// Reports bytes actually received from the authenticated full-body API GET.
    /// Cancellation drops the HTTP body; no storage URL or partial request is used.
    pub async fn download_with_progress(
        &self,
        id: Uuid,
        limit: usize,
        cancel: CancellationToken,
        progress: DownloadCallback,
    ) -> Result<Vec<u8>, ApiError> {
        if cancel.is_cancelled() {
            return Err(ApiError::cancelled());
        }
        let observer = DownloadObserver {
            cancel: cancel.clone(),
            callback: progress,
        };
        tokio::select! {
            biased;
            _ = cancel.cancelled() => Err(ApiError::cancelled()),
            result = self.download_body(id, limit, Some(observer)) => result,
        }
    }
    async fn download_body(
        &self,
        id: Uuid,
        limit: usize,
        observer: Option<DownloadObserver>,
    ) -> Result<Vec<u8>, ApiError> {
        let epoch = self.operation_epoch()?;
        let previous = self
            .state
            .lock()
            .await
            .token
            .as_ref()
            .map(|token| token.expose_secret().to_owned());
        let path = format!("uploads/{id}/content");
        let result = self
            .raw_bytes_read(
                Method::GET,
                &path,
                None,
                None,
                epoch,
                BodyReadOptions {
                    limit,
                    download: observer.clone(),
                },
            )
            .await;
        if result.as_ref().is_err_and(|error| error.status == 401) {
            self.refresh(epoch, previous).await?;
            self.raw_bytes_read(
                Method::GET,
                &path,
                None,
                None,
                epoch,
                BodyReadOptions {
                    limit,
                    download: observer,
                },
            )
            .await
        } else {
            result
        }
    }
    /// Reconnects renew expiring access credentials through the same single-flight gate as REST.
    pub async fn realtime_token(&self, renew: bool) -> Result<String, ApiError> {
        let epoch = self.operation_epoch()?;
        let state = self.state.lock().await;
        let previous = state
            .token
            .as_ref()
            .map(|token| token.expose_secret().to_owned());
        let expired = state
            .access_expires
            .is_some_and(|expires| expires <= chrono::Utc::now() + chrono::Duration::seconds(30));
        drop(state);
        if renew || expired {
            self.refresh(epoch, previous).await?;
        }
        self.scoped(epoch).access_token().await
    }
    async fn raw_bytes(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
        nonce: Option<Uuid>,
        epoch: u64,
        limit: usize,
    ) -> Result<Vec<u8>, ApiError> {
        self.raw_bytes_read(
            method,
            path,
            body,
            nonce,
            epoch,
            BodyReadOptions {
                limit,
                download: None,
            },
        )
        .await
    }
    async fn raw_bytes_read(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
        nonce: Option<Uuid>,
        epoch: u64,
        options: BodyReadOptions,
    ) -> Result<Vec<u8>, ApiError> {
        let BodyReadOptions { limit, download } = options;
        let file_transfer::AuthenticatedResponse {
            response,
            cancel,
            _permit,
        } = self
            .open_response(
                method,
                path,
                body,
                nonce,
                epoch,
                download.is_some()
                    || (path.starts_with("uploads/")
                        && (path.ends_with("/content") || path.ends_with("/complete"))),
            )
            .await?;
        let status = response.status();
        // Error envelopes remain bounded JSON, never file progress.
        let limit = if download.is_some() && !status.is_success() {
            JSON_LIMIT
        } else {
            limit
        };
        if response
            .content_length()
            .is_some_and(|size| size > limit as u64)
        {
            return Err(ApiError::local(
                "size",
                "Server response exceeds the size limit",
            ));
        }
        let total = response.content_length();
        // Error response bytes are not media progress and a retried 401 never
        // creates a false 0->error-length->0 progress sequence.
        let observer = download.filter(|_| status == StatusCode::OK);
        if let Some(observer) = &observer {
            if observer.cancel.is_cancelled() || epoch != self.epoch() {
                return Err(ApiError::cancelled());
            }
            (observer.callback)(0, total);
        }
        let mut stream = response.bytes_stream();
        // MediaAssets has reserved exactly this bound from authorized metadata.
        // Preallocation avoids body-buffer growth/copies beyond that reservation.
        let mut bytes = if observer.is_some() {
            Vec::with_capacity(limit)
        } else {
            Vec::new()
        };
        let mut last_progress = Instant::now();
        loop {
            let chunk = tokio::select! {_ = cancel.cancelled()=>return Err(ApiError::cancelled()),chunk=tokio::time::timeout(Duration::from_secs(30), stream.next())=>chunk.map_err(|_|ApiError::local("network", "The download stopped making progress"))?};
            let Some(chunk) = chunk else { break };
            let chunk =
                chunk.map_err(|_| ApiError::local("network", "The download was interrupted"))?;
            if bytes.len().saturating_add(chunk.len()) > limit {
                return Err(ApiError::local(
                    "size",
                    "Server response exceeds the size limit",
                ));
            }
            bytes.extend_from_slice(&chunk);
            if let Some(observer) = &observer {
                if observer.cancel.is_cancelled() || epoch != self.epoch() {
                    return Err(ApiError::cancelled());
                }
                if last_progress.elapsed() >= Duration::from_millis(80) {
                    (observer.callback)(bytes.len() as u64, total);
                    last_progress = Instant::now();
                }
            }
        }
        if epoch != self.epoch() {
            return Err(ApiError::cancelled());
        }
        if !status.is_success() {
            return Err(response_error(status, path, &bytes));
        }
        if let Some(observer) = &observer {
            if observer.cancel.is_cancelled() {
                return Err(ApiError::cancelled());
            }
            (observer.callback)(bytes.len() as u64, total);
        }
        Ok(bytes)
    }
    pub async fn send_message(
        &self,
        scope: Scope,
        content: &str,
        nonce: Uuid,
        reply: Option<Uuid>,
        attachments: &[Uuid],
    ) -> Result<Message, ApiError> {
        self.request(Method::POST,&format!("{}/messages",scope.path()),Some(json!({"content":if content.is_empty(){Value::Null}else{content.into()},"client_nonce":nonce,"reply_to_id":reply,"attachment_ids":attachments})),Some(nonce)).await
    }
    pub async fn upload_file(
        &self,
        path: &std::path::Path,
        content_type: &str,
        purpose: &str,
        scope: Option<Scope>,
        cancel: CancellationToken,
    ) -> Result<Upload, ApiError> {
        self.upload_file_observed(
            path,
            content_type,
            purpose,
            scope,
            cancel,
            Arc::new(|_, _| {}),
        )
        .await
    }
    pub async fn upload_file_observed(
        &self,
        path: &std::path::Path,
        content_type: &str,
        purpose: &str,
        scope: Option<Scope>,
        cancel: CancellationToken,
        progress: Arc<dyn Fn(u64, u64) + Send + Sync>,
    ) -> Result<Upload, ApiError> {
        self.resume_upload(
            UploadFile {
                path,
                content_type,
                purpose,
                scope,
            },
            &mut UploadAttempt::default(),
            cancel,
            progress,
        )
        .await
    }
    pub async fn resume_upload(
        &self,
        source: UploadFile<'_>,
        attempt: &mut UploadAttempt,
        cancel: CancellationToken,
        progress: Arc<dyn Fn(u64, u64) + Send + Sync>,
    ) -> Result<Upload, ApiError> {
        let api = self.scoped(self.operation_epoch()?);
        let session = api.cancel_token().await;
        if cancel.is_cancelled() {
            return Err(ApiError::cancelled());
        }
        tokio::select! {
            _=cancel.cancelled()=>Err(ApiError::cancelled()),
            _=session.cancelled()=>Err(ApiError::cancelled()),
            result=api.upload_attempt(source,attempt,cancel.clone(),progress)=>result,
        }
    }
    async fn upload_attempt(
        &self,
        source: UploadFile<'_>,
        attempt: &mut UploadAttempt,
        cancel: CancellationToken,
        progress: Arc<dyn Fn(u64, u64) + Send + Sync>,
    ) -> Result<Upload, ApiError> {
        use futures_util::TryStreamExt;
        use tokio::io::{AsyncReadExt, AsyncSeekExt};
        let UploadFile {
            path,
            content_type,
            purpose,
            scope,
        } = source;
        let epoch = self.operation_epoch()?;
        if attempt
            .binding
            .as_ref()
            .is_some_and(|(owner, _)| *owner != epoch)
        {
            return Err(ApiError::local(
                "upload_session",
                "Transfer belongs to a previous session",
            ));
        }
        if !tokio::fs::metadata(path)
            .await
            .map_err(|_| ApiError::local("file", "Could not inspect selected file"))?
            .is_file()
        {
            return Err(ApiError::local("file", "Select a regular file"));
        }
        let mut file = tokio::fs::File::open(path)
            .await
            .map_err(|_| ApiError::local("file", "Could not open selected file"))?;
        let metadata = file
            .metadata()
            .await
            .map_err(|_| ApiError::local("file", "Could not inspect selected file"))?;
        if !metadata.is_file() {
            return Err(ApiError::local("file", "Select a regular file"));
        }
        let size = metadata.len();
        if size == 0 && purpose != "attachment" {
            return Err(ApiError::local("size", "The selected file is empty"));
        }
        let requested_part_size=64u64*1024*1024;
        let digest_part_size=requested_part_size.max(size.div_ceil(10000).div_ceil(1024*1024)*1024*1024);
        let mut fingerprint=fingerprint::Fingerprint::new(digest_part_size);
        let mut buffer = vec![0; 65536];
        let mut remaining = size;
        while remaining > 0 {
            if cancel.is_cancelled() || self.epoch() != epoch {
                return Err(ApiError::cancelled());
            }
            let capacity = remaining.min(buffer.len() as u64) as usize;
            let count = file
                .read(&mut buffer[..capacity])
                .await
                .map_err(|_| ApiError::local("file", "File read failed"))?;
            if count == 0 {
                return Err(ApiError::local(
                    "upload_changed",
                    "The selected file changed while preparing the upload",
                ));
            }
            fingerprint.update(&buffer[..count]);
            remaining -= count as u64;
        }
        if file
            .metadata()
            .await
            .map_err(|_| ApiError::local("file", "Could not inspect selected file"))?
            .len()
            != size
        {
            return Err(ApiError::local(
                "upload_changed",
                "The selected file changed while preparing the upload",
            ));
        }
        file.rewind()
            .await
            .map_err(|_| ApiError::local("file", "Could not rewind selected file"))?;
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| ApiError::local("file", "Invalid selected filename"))?;
        let (checksum,part_digests)=fingerprint.finish();
        let mut body = scope.map(Scope::target).unwrap_or_else(|| json!({}));
        body["filename"] = filename.into();
        body["content_type"] = content_type.into();
        body["size"] = size.into();
        body["checksum_sha256"] = checksum.into();
        body["purpose"] = purpose.into();
        if attempt
            .binding
            .as_ref()
            .is_some_and(|(_, binding)| *binding != body)
        {
            return Err(ApiError::local(
                "upload_changed",
                "The selected file or destination changed; discard this attempt before selecting again",
            ));
        }
        attempt.binding = Some((epoch, body.clone()));
        if purpose == "attachment" && size >= 16 * 1024 * 1024 {
            body["part_size"]=requested_part_size.into();
            attempt.part_digests=Some((digest_part_size,part_digests));
            match self.multipart_upload(path, size, body.clone(), attempt, cancel.clone(), progress.clone()).await {
                Err(error) if error.code == "multipart_unsupported" && size <= 5*1024*1024*1024 => {
                    body.as_object_mut().unwrap().remove("part_size");
                },
                outcome => return outcome,
            }
        }
        if attempt.prepared.is_none() {
            if attempt.prepare_started {
                // The server currently has no prepare idempotency key. A lost
                // response is ambiguous, so an automatic second POST is unsafe.
                return Err(ApiError::local(
                    "upload_prepare_unconfirmed",
                    "Upload preparation was not confirmed. Discard this attempt before selecting again",
                ));
            }
            attempt.prepare_started = true;
            attempt.prepared = Some(
                self.mutate(Method::POST, "uploads/prepare", Some(body))
                    .await?,
            );
        }
        let prepared = attempt.prepared.as_ref().unwrap().clone();
        let url = Url::parse(&prepared.upload_url)
            .map_err(|_| ApiError::local("storage_origin", "Invalid storage URL"))?;
        if prepared.upload_method != "POST"
            || url.origin() != self.endpoints.storage_origin.origin()
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err(ApiError::local(
                "storage_origin",
                "Upload URL is outside the configured storage origin",
            ));
        }
        if !attempt.stored {
            let mut transferred = 0u64;
            let (activity, receiver) = tokio::sync::watch::channel(tokio::time::Instant::now());
            let stream = tokio_util::io::ReaderStream::with_capacity(file.take(size), 65536)
                .inspect_ok(move |chunk| {
                    transferred += chunk.len() as u64;
                    activity.send_replace(tokio::time::Instant::now());
                    progress(transferred, size);
                });
            let part = reqwest::multipart::Part::stream_with_length(
                reqwest::Body::wrap_stream(stream),
                size,
            )
            .file_name(filename.to_owned())
            .mime_str(content_type)
            .map_err(|_| ApiError::local("mime", "Unsupported media type"))?;
            let mut form = reqwest::multipart::Form::new();
            for (key, value) in prepared.upload_fields {
                form = form.text(key, value);
            }
            form = form.part("file", part);
            let session_cancel = self.cancel_token().await;
            let response = tokio::select! {
                biased;
                _=cancel.cancelled()=>return Err(ApiError::cancelled()),
                _=session_cancel.cancelled()=>return Err(ApiError::cancelled()),
                _=file_transfer::upload_idle(receiver, Duration::from_secs(30))=>return Err(ApiError::local("upload_stalled", "The upload stopped making progress; retry when the connection is available")),
                value=self.file_http.post(url).multipart(form).send()=>value.map_err(|_|ApiError::local("upload","Storage upload failed"))?
            };
            if !response.status().is_success() {
                return Err(ApiError::local("upload", "Storage rejected the file"));
            }
            if self.epoch() != epoch || cancel.is_cancelled() {
                return Err(ApiError::cancelled());
            }
            attempt.stored = true;
        }
        let session_cancel = self.cancel_token().await;
        // A transport error or cancellation after sending POST is ambiguous.
        // Reconcile the known upload on an explicit retry; never repeat complete.
        let mut upload: Upload = if attempt.complete_started {
            self.get(&format!("uploads/{}", prepared.id)).await?
        } else {
            attempt.complete_started = true;
            self.mutate(
                Method::POST,
                &format!("uploads/{}/complete", prepared.id),
                Some(json!({})),
            )
            .await?
        };
        for _ in 0..60 {
            match upload.state.as_str() {
                "ready" => return Ok(upload),
                "rejected" | "deleted" => {
                    return Err(ApiError::local(
                        "scan",
                        "The upload was rejected by server validation",
                    ));
                }
                _ => {}
            }
            tokio::select! {_=cancel.cancelled()=>return Err(ApiError::cancelled()),_=session_cancel.cancelled()=>return Err(ApiError::cancelled()),_=tokio::time::sleep(Duration::from_secs(1))=>{}}
            upload = self.get(&format!("uploads/{}", upload.id)).await?;
        }
        Err(ApiError::local(
            "scan_pending",
            "Server validation is still pending; check the upload before retrying",
        ))
    }
    pub async fn media_token(
        &self,
        id: Uuid,
        kind: &str,
        sources: &[&str],
    ) -> Result<MediaToken, ApiError> {
        self.media_token_with_codecs(id, kind, sources, None).await
    }
    pub async fn media_token_with_codecs(
        &self,
        id: Uuid,
        kind: &str,
        sources: &[&str],
        codecs: Option<&[String]>,
    ) -> Result<MediaToken, ApiError> {
        let mut request = json!({"resource_type":kind,"resource_id":id,"publish_sources":sources});
        if let Some(codecs) = codecs {
            request["video_receive_codecs"] = json!(codecs);
        }
        let token: MediaToken = match self
            .mutate(Method::POST, "media/token", Some(request))
            .await
        {
            Err(error)
                if codecs.is_some() && error.status == 422 && error.code == "validation_failed" =>
            {
                self.mutate(
                    Method::POST,
                    "media/token",
                    Some(json!({"resource_type":kind,"resource_id":id,"publish_sources":sources})),
                )
                .await?
            }
            result => result?,
        };
        let url = Url::parse(&token.server_url)
            .map_err(|_| ApiError::local("media_origin", "Invalid media origin"))?;
        if url.origin() != self.endpoints.media_origin.origin()
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err(ApiError::local(
                "media_origin",
                "Media server is outside the configured allowlist",
            ));
        }
        Ok(token)
    }
}

fn response_error(status: StatusCode, path: &str, bytes: &[u8]) -> ApiError {
    let value: Value = serde_json::from_slice(bytes).unwrap_or(Value::Null);
    let code = value
        .pointer("/error/code")
        .and_then(Value::as_str)
        .filter(|v| v.len() <= 80 && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or("request_failed");
    ApiError {
        status: status.as_u16(),
        code: code.into(),
        retry_after_seconds: value
            .pointer("/error/details/retry_after_seconds")
            .and_then(Value::as_u64)
            .filter(|s| *s <= 21600),
        message: authentication_error(path, code, &value)
            .or_else(|| relationship_error(path, code, status))
            .or_else(|| file_transfer::transfer_error(path, code))
            .map(str::to_owned)
            .unwrap_or_else(|| {
                match status {
                    StatusCode::UNAUTHORIZED => "Session expired; sign in again",
                    StatusCode::FORBIDDEN => "You do not have permission for this action",
                    StatusCode::TOO_MANY_REQUESTS => "Please wait before trying again",
                    StatusCode::CONFLICT => "This action conflicts with the current server state",
                    _ => "The server rejected the request",
                }
                .to_owned()
                    + " ("
                    + path.split('?').next().unwrap_or("API")
                    + ")"
            }),
    }
}

#[cfg(test)]
mod session_boundary_tests {
    use super::super::vault::MemoryVault;
    use super::*;

    async fn replace_session(api: &ApiClient, token: &str) {
        api.invalidate_epoch(None).await.unwrap();
        api.state.lock().await.token = Some(SecretString::from(token.to_owned()));
    }

    async fn blocked_background_logouts_leave_replacement_requests_available(expired: bool) {
        use axum::{
            routing::{get, post},
            Router,
        };
        use std::sync::atomic::AtomicUsize;

        const BACKGROUND_LIMIT: usize = 2;
        const LOGOUTS: usize = 6;
        let release = Arc::new(Semaphore::new(0));
        let active = Arc::new(AtomicUsize::new(0));
        let peak = Arc::new(AtomicUsize::new(0));
        let (entered, mut entries) = tokio::sync::mpsc::unbounded_channel();
        let handler = {
            let release = release.clone();
            let active = active.clone();
            let peak = peak.clone();
            move |refresh: bool, headers: axum::http::HeaderMap| {
                let release = release.clone();
                let active = active.clone();
                let peak = peak.clone();
                let entered = entered.clone();
                async move {
                    struct Active(Arc<AtomicUsize>);
                    impl Drop for Active {
                        fn drop(&mut self) {
                            self.0.fetch_sub(1, Ordering::SeqCst);
                        }
                    }
                    let count = active.fetch_add(1, Ordering::SeqCst) + 1;
                    let _active = Active(active);
                    peak.fetch_max(count, Ordering::SeqCst);
                    assert!(!headers
                        .values()
                        .any(|v| v.to_str().unwrap_or("").contains("owned-current")));
                    if refresh == expired {
                        entered.send(()).unwrap();
                        release.acquire().await.unwrap().forget();
                    }
                    if refresh {
                        axum::Json(json!({"access_token":"owned-renewed-old", "expires_in":900,
                            "session":{"expires_at":"2099-01-01T00:00:00Z"}}))
                        .into_response()
                    } else {
                        StatusCode::NO_CONTENT.into_response()
                    }
                }
            }
        };
        use axum::response::IntoResponse;
        let refresh = handler.clone();
        let logout = handler.clone();
        let app = Router::new()
            .route("/api/v1/auth/refresh", post(move |headers| refresh(true, headers)))
            .route("/api/v1/auth/logout", post(move |headers| logout(false, headers)))
            .route("/api/v1/auth/logout-all", post(move |headers| handler(false, headers)))
            .route("/api/v1/auth/login", post(|| async {
                ([("set-cookie", "orbitchat_refresh=owned-current-cookie; Path=/api/v1/auth; Max-Age=3600")],
                    axum::Json(json!({"access_token":"owned-current-access", "expires_in":900,
                        "session":{"expires_at":"2099-01-01T00:00:00Z"}})))
            }))
            .route("/api/v1/users/me", get(|headers: axum::http::HeaderMap| async move {
                assert_eq!(headers["authorization"], "Bearer owned-current-access");
                axum::Json(User { id: Uuid::nil(), username: "owned".into(), ..Default::default() })
            }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        let vault = Arc::new(MemoryVault::default());
        let api = ApiClient::new(
            Endpoints::new(&format!("http://{address}/api/v1/"), true).unwrap(),
            vault.clone(),
        )
        .unwrap();
        let (polled, mut polls) = tokio::sync::mpsc::unbounded_channel();
        let mut workers = Vec::new();
        let mut budgets = Vec::new();
        for index in 0..LOGOUTS {
            replace_session(&api, &format!("owned-old-{index}")).await;
            if expired {
                api.state.lock().await.access_expires = chrono::DateTime::from_timestamp(0, 0);
            }
            let cancel = api.cancel_token().await;
            let pending = api.begin_logout(index % 2 == 0).await.unwrap();
            assert!(cancel.is_cancelled());
            assert!(pending.local_error().is_none());
            budgets.push(pending.api.requests.clone());
            let polled = polled.clone();
            workers.push(tokio::spawn(async move {
                let mut revoke = Box::pin(pending.revoke());
                assert!(futures_util::poll!(revoke.as_mut()).is_pending());
                polled.send(()).unwrap();
                revoke.await
            }));
        }
        for _ in 0..LOGOUTS {
            tokio::time::timeout(Duration::from_secs(2), polls.recv())
                .await
                .unwrap()
                .unwrap();
        }
        for _ in 0..BACKGROUND_LIMIT {
            tokio::time::timeout(Duration::from_secs(2), entries.recv())
                .await
                .unwrap()
                .unwrap();
        }
        assert_eq!(
            api.requests.available_permits(),
            6,
            "old logouts must not occupy active-account slots"
        );
        assert!(!Arc::ptr_eq(&budgets[0], &api.requests));
        assert!(
            budgets
                .iter()
                .all(|budget| Arc::ptr_eq(budget, &budgets[0])),
            "logout cycles must share a bounded background budget"
        );
        assert_eq!(
            budgets[0].available_permits(),
            0,
            "both refresh and final revocation must hold the background budget"
        );

        // All old responses remain gated: login and normal API must finish now.
        tokio::time::timeout(
            Duration::from_secs(2),
            api.authenticate("owned", "owned-test-password", None),
        )
        .await
        .unwrap()
        .unwrap();
        let current_epoch = api.epoch();
        let current_cancel = api.cancel_token().await;
        let saved = vault.read().unwrap();
        assert!(saved.as_deref().unwrap().contains("owned-current-cookie"));
        tokio::time::timeout(Duration::from_secs(2), api.get::<User>("users/me"))
            .await
            .unwrap()
            .unwrap();
        release.add_permits(LOGOUTS);
        for worker in workers {
            tokio::time::timeout(Duration::from_secs(2), worker)
                .await
                .unwrap()
                .unwrap()
                .unwrap();
        }
        assert!(peak.load(Ordering::SeqCst) <= BACKGROUND_LIMIT);
        assert_eq!(budgets[0].available_permits(), BACKGROUND_LIMIT);
        assert_eq!(api.requests.available_permits(), 6);
        assert_eq!(api.epoch(), current_epoch);
        assert!(!current_cancel.is_cancelled());
        assert_eq!(api.access_token().await.unwrap(), "owned-current-access");
        assert_eq!(vault.read().unwrap(), saved);
        server.abort();
    }

    #[tokio::test]
    async fn blocked_background_refreshes_do_not_starve_a_replacement_account() {
        blocked_background_logouts_leave_replacement_requests_available(true).await;
    }

    #[tokio::test]
    async fn blocked_background_revocations_share_a_separate_bounded_budget() {
        blocked_background_logouts_leave_replacement_requests_available(false).await;
    }

    #[tokio::test]
    async fn concurrent_mutations_refresh_once_after_a_rejected_access_token() {
        use axum::{routing::any, routing::post, Router};
        let refreshes = Arc::new(AtomicU64::new(0));
        let mutations = Arc::new(AtomicU64::new(0));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let refreshed = refreshes.clone();
        let applied = mutations.clone();
        let app = Router::new()
            .route("/api/v1/auth/refresh", post(move || {
                let refreshes = refreshed.clone();
                async move {
                    refreshes.fetch_add(1, Ordering::SeqCst);
                    axum::Json(json!({"access_token":"synthetic-renewed-session", "expires_in":900, "session":{}}))
                }
            }))
            .route("/api/v1/mutation", any(move |headers: axum::http::HeaderMap| {
                let mutations = applied.clone();
                async move {
                    if headers.get("authorization").and_then(|v| v.to_str().ok()) != Some("Bearer synthetic-renewed-session") {
                        return (StatusCode::UNAUTHORIZED, axum::Json(json!({"error":{"code":"invalid_access_token"}})));
                    }
                    mutations.fetch_add(1, Ordering::SeqCst);
                    (StatusCode::OK, axum::Json(json!({"applied":true})))
                }
            }));
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap(); });
        let api = ApiClient::new(
            Endpoints::new(&format!("http://{address}/api/v1/"), true).unwrap(),
            Arc::new(MemoryVault::default()),
        ).unwrap();
        replace_session(&api, "synthetic-expired-session").await;
        let results = futures_util::future::join_all(
            [Method::PATCH, Method::DELETE, Method::PUT, Method::POST]
                .into_iter().map(|method| api.mutate::<Value>(method, "mutation", None)),
        ).await;
        for result in results { assert_eq!(result.unwrap()["applied"], true); }
        assert_eq!(refreshes.load(Ordering::SeqCst), 1);
        assert_eq!(mutations.load(Ordering::SeqCst), 4);
        server.abort();
    }

    #[tokio::test]
    async fn mutation_server_failure_is_not_automatically_replayed() {
        use axum::{routing::post, Router};
        let attempts = Arc::new(AtomicU64::new(0));
        let observed = attempts.clone();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let app = Router::new().route("/api/v1/mutation", post(move || {
            let attempts = observed.clone();
            async move {
                attempts.fetch_add(1, Ordering::SeqCst);
                (StatusCode::SERVICE_UNAVAILABLE, axum::Json(json!({"error":{"code":"unavailable"}})))
            }
        }));
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap(); });
        let api = ApiClient::new(
            Endpoints::new(&format!("http://{address}/api/v1/"), true).unwrap(),
            Arc::new(MemoryVault::default()),
        ).unwrap();
        replace_session(&api, "synthetic-session").await;
        assert_eq!(api.mutate::<Value>(Method::POST, "mutation", None).await.unwrap_err().status, 503);
        assert_eq!(attempts.load(Ordering::SeqCst), 1);
        server.abort();
    }

    #[tokio::test]
    async fn logout_cancels_and_forgets_the_session_before_remote_refresh_completes() {
        use axum::{routing::post, Router};
        let entered = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        let request_entered = entered.clone();
        let request_release = release.clone();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let app = Router::new()
            .route(
                "/api/v1/auth/refresh",
                post(move || {
                    let entered = request_entered.clone();
                    let release = request_release.clone();
                    async move {
                        entered.notify_one();
                        release.notified().await;
                        axum::Json(
                            json!({"access_token":"owned-revocation-token", "expires_in":900,
                        "session":{"expires_at":"2099-01-01T00:00:00Z"}}),
                        )
                    }
                }),
            )
            .route(
                "/api/v1/auth/logout",
                post(|| async { StatusCode::NO_CONTENT }),
            );
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        let vault = Arc::new(MemoryVault::default());
        let api = ApiClient::new(
            Endpoints::new(&format!("http://{address}/api/v1/"), true).unwrap(),
            vault.clone(),
        )
        .unwrap();
        replace_session(&api, "owned-expired-access").await;
        vault.write("owned-persistent-refresh").unwrap();
        {
            let mut state = api.state.lock().await;
            state.access_expires = chrono::DateTime::from_timestamp(0, 0);
            state.cookies.insert(
                "orbitchat_refresh".into(),
                "orbitchat_refresh=owned-old-cookie; Path=/api/v1/auth".into(),
            );
            state.jar.add_cookie_str(
                "orbitchat_refresh=owned-old-cookie; Path=/api/v1/auth",
                &api.endpoints.api.join("auth/refresh").unwrap(),
            );
        }
        let old = api.scoped(api.epoch());
        let old_cancel = old.cancel_token().await;
        let logout = tokio::spawn(async move { old.logout(false).await });
        tokio::time::timeout(Duration::from_secs(2), entered.notified())
            .await
            .unwrap();

        // Remote renewal is deliberately blocked. Local sign-out must already
        // prevent both restart restoration and old-account continuations.
        assert!(
            vault.read().unwrap().is_none(),
            "logout must forget saved credentials before waiting for refresh"
        );
        assert!(old_cancel.is_cancelled());
        assert_eq!(
            api.access_token().await.unwrap_err().code,
            "unauthenticated"
        );
        assert!(
            !logout.is_finished(),
            "the fixture must still hold remote revocation"
        );
        let restarted = ApiClient::new(api.endpoints.clone(), vault.clone()).unwrap();
        assert!(restarted.restore().await.unwrap().is_none());
        // An old refresh finishing after a new login cannot save its cookies or
        // invalidate the replacement account, even when that response is durable.
        replace_session(&api, "owned-replacement-access").await;
        vault.write("owned-replacement-refresh").unwrap();
        release.notify_one();
        logout.await.unwrap().unwrap();
        assert_eq!(
            api.access_token().await.unwrap(),
            "owned-replacement-access"
        );
        assert_eq!(
            vault.read().unwrap().as_deref(),
            Some("owned-replacement-refresh")
        );
        server.abort();
    }

    #[tokio::test]
    async fn local_logout_reports_a_provider_that_silently_keeps_saved_credentials() {
        struct RetainingVault;
        impl SecretStore for RetainingVault {
            fn read(&self) -> Result<Option<String>, String> {
                Ok(Some("owned-saved-session".into()))
            }
            fn write(&self, _: &str) -> Result<(), String> {
                Ok(())
            }
            fn clear(&self) -> Result<(), String> {
                Ok(())
            }
        }
        let api = ApiClient::new(
            Endpoints::new("http://127.0.0.1:9/api/v1/", true).unwrap(),
            Arc::new(RetainingVault),
        )
        .unwrap();
        let old_cancel = api.cancel_token().await;
        let pending = api.begin_logout(false).await.unwrap();
        assert_eq!(pending.local_error().unwrap().code, "storage");
        assert!(old_cancel.is_cancelled());
        assert_eq!(
            api.access_token().await.unwrap_err().code,
            "unauthenticated"
        );
    }

    #[tokio::test]
    async fn local_logout_clears_after_an_inflight_persistence_write() {
        struct GatedVault {
            value: std::sync::Mutex<Option<String>>,
            entered: tokio::sync::Notify,
            release: (std::sync::Mutex<bool>, std::sync::Condvar),
        }
        impl SecretStore for GatedVault {
            fn read(&self) -> Result<Option<String>, String> {
                Ok(self.value.lock().unwrap().clone())
            }
            fn write(&self, value: &str) -> Result<(), String> {
                self.entered.notify_one();
                let (released, changed) = &self.release;
                let mut ready = released.lock().unwrap();
                while !*ready {
                    let result = changed.wait_timeout(ready, Duration::from_secs(5)).unwrap();
                    ready = result.0;
                    if result.1.timed_out() {
                        return Err("Owned persistence fixture was not released".into());
                    }
                }
                *self.value.lock().unwrap() = Some(value.into());
                Ok(())
            }
            fn clear(&self) -> Result<(), String> {
                *self.value.lock().unwrap() = None;
                Ok(())
            }
        }
        let vault = Arc::new(GatedVault {
            value: std::sync::Mutex::new(Some("owned-previous-cookie".into())),
            entered: tokio::sync::Notify::new(),
            release: (std::sync::Mutex::new(false), std::sync::Condvar::new()),
        });
        let api = ApiClient::new(
            Endpoints::new("http://127.0.0.1:9/api/v1/", true).unwrap(),
            vault.clone(),
        )
        .unwrap();
        {
            let mut state = api.state.lock().await;
            state.token = Some(SecretString::from("owned-access"));
            state.expires = Some("2099-01-01T00:00:00Z".parse().unwrap());
            state
                .cookies
                .insert("orbitchat_refresh".into(), "owned-cookie".into());
        }
        let saving_api = api.clone();
        let saving = tokio::spawn(async move { saving_api.retry_protected_storage().await });
        tokio::time::timeout(Duration::from_secs(2), vault.entered.notified())
            .await
            .unwrap();
        let cancel = api.cancel_token().await;
        let signing_out = api.clone();
        let logout = tokio::spawn(async move { signing_out.begin_logout(false).await });
        tokio::time::timeout(Duration::from_secs(2), cancel.cancelled())
            .await
            .unwrap();
        assert_eq!(
            api.access_token().await.unwrap_err().code,
            "unauthenticated"
        );
        *vault.release.0.lock().unwrap() = true;
        vault.release.1.notify_one();
        assert_eq!(saving.await.unwrap().unwrap_err().code, "cancelled");
        assert!(logout.await.unwrap().unwrap().local_error().is_none());
        assert!(
            vault.read().unwrap().is_none(),
            "a delayed save must not resurrect the session"
        );
    }

    #[tokio::test]
    async fn logout_refreshes_expired_access_before_revoking_the_session() {
        use axum::{routing::post, Router};
        let revocations = Arc::new(AtomicU64::new(0));
        let observed = revocations.clone();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let app = Router::new()
            .route("/api/v1/auth/refresh", post(|| async {
                axum::Json(json!({"access_token":"synthetic-renewed-session", "expires_in":900, "session":{}}))
            }))
            .route("/api/v1/auth/logout", post(move |headers: axum::http::HeaderMap| {
                let revocations = observed.clone();
                async move {
                    if headers.get("authorization").and_then(|v| v.to_str().ok()) == Some("Bearer synthetic-renewed-session") {
                        revocations.fetch_add(1, Ordering::SeqCst);
                        StatusCode::NO_CONTENT
                    } else { StatusCode::UNAUTHORIZED }
                }
            }));
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap(); });
        let api = ApiClient::new(
            Endpoints::new(&format!("http://{address}/api/v1/"), true).unwrap(),
            Arc::new(MemoryVault::default()),
        ).unwrap();
        replace_session(&api, "synthetic-expired-session").await;
        api.state.lock().await.access_expires = Some(chrono::Utc::now() - chrono::Duration::seconds(1));
        api.logout(false).await.unwrap();
        assert_eq!(revocations.load(Ordering::SeqCst), 1);
        assert_eq!(api.access_token().await.unwrap_err().code, "unauthenticated");
        server.abort();
    }

    #[tokio::test]
    async fn logout_reports_unconfirmed_revocation_but_still_clears_local_session() {
        use axum::{routing::post, Router};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let app = Router::new().route("/api/v1/auth/logout", post(|| async { StatusCode::UNAUTHORIZED }));
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap(); });
        let api = ApiClient::new(
            Endpoints::new(&format!("http://{address}/api/v1/"), true).unwrap(),
            Arc::new(MemoryVault::default()),
        ).unwrap();
        replace_session(&api, "synthetic-rejected-session").await;
        assert_eq!(api.logout(false).await.unwrap_err().code, "logout");
        assert_eq!(api.access_token().await.unwrap_err().code, "unauthenticated");
        server.abort();
    }

    #[tokio::test]
    async fn delayed_old_logout_does_not_revoke_or_read_the_replacement_session() {
        let api = ApiClient::new(
            Endpoints::new("http://127.0.0.1:9/api/v1/", true).unwrap(),
            Arc::new(MemoryVault::default()),
        )
        .unwrap();
        replace_session(&api, "synthetic-old-session").await;
        let old = api.scoped(api.epoch());
        let (release, delayed) = tokio::sync::oneshot::channel();
        let logout = tokio::spawn(async move {
            delayed.await.unwrap();
            old.logout(false).await
        });
        replace_session(&api, "synthetic-replacement-session").await;
        let replacement_epoch = api.epoch();
        release.send(()).unwrap();
        assert_eq!(logout.await.unwrap().unwrap_err().code, "cancelled");
        assert_eq!(api.epoch(), replacement_epoch);
        assert_eq!(
            api.access_token().await.unwrap(),
            "synthetic-replacement-session"
        );
    }

    #[tokio::test]
    async fn an_inflight_old_logout_uses_only_captured_old_credentials() {
        use axum::{routing::post, Router};
        let entered = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        let old_only = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let received = old_only.clone();
        let request_entered = entered.clone();
        let request_release = release.clone();
        let app = Router::new().route(
            "/api/v1/auth/logout",
            post(move |headers: axum::http::HeaderMap| {
                let received = received.clone();
                let entered = request_entered.clone();
                let release = request_release.clone();
                async move {
                    received.store(
                        headers
                            .get("authorization")
                            .and_then(|value| value.to_str().ok())
                            == Some("Bearer synthetic-old-session"),
                        Ordering::SeqCst,
                    );
                    entered.notify_one();
                    release.notified().await;
                    StatusCode::NO_CONTENT
                }
            }),
        );
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        let api = ApiClient::new(
            Endpoints::new(&format!("http://{address}/api/v1/"), true).unwrap(),
            Arc::new(MemoryVault::default()),
        )
        .unwrap();
        replace_session(&api, "synthetic-old-session").await;
        let old = api.scoped(api.epoch());
        let logout = tokio::spawn(async move { old.logout(false).await });
        tokio::time::timeout(Duration::from_secs(5), entered.notified())
            .await
            .unwrap();
        replace_session(&api, "synthetic-new-session").await;
        let replacement_epoch = api.epoch();
        release.notify_one();
        logout.await.unwrap().unwrap();
        assert!(old_only.load(Ordering::SeqCst));
        assert_eq!(api.epoch(), replacement_epoch);
        assert_eq!(api.access_token().await.unwrap(), "synthetic-new-session");
        server.abort();
    }

    #[tokio::test]
    async fn a_multirequest_continuation_never_transmits_replacement_credentials() {
        use axum::{routing::get, Router};
        let calls = Arc::new(AtomicU64::new(0));
        let observed = calls.clone();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let app = Router::new().route(
            "/api/v1/step",
            get(move || {
                let calls = observed.clone();
                async move {
                    calls.fetch_add(1, Ordering::SeqCst);
                    axum::Json(json!({"ok":true}))
                }
            }),
        );
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        let api = ApiClient::new(
            Endpoints::new(&format!("http://{address}/api/v1/"), true).unwrap(),
            Arc::new(MemoryVault::default()),
        )
        .unwrap();
        replace_session(&api, "synthetic-first-session").await;
        let command = api.scoped(api.epoch());
        let _: Value = command.get("step").await.unwrap();
        replace_session(&api, "synthetic-second-session").await;
        assert_eq!(command.access_token().await.unwrap_err().code, "cancelled");
        assert!(command.cancel_token().await.is_cancelled());
        assert_eq!(
            command.get::<Value>("step").await.unwrap_err().code,
            "cancelled"
        );
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        server.abort();
    }

    #[tokio::test]
    async fn saturated_file_slots_leave_text_request_slots_available() {
        use axum::{routing::get, Router};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let app = Router::new().route(
            "/api/v1/text",
            get(|| async { axum::Json(json!({"available":true})) }),
        );
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        let api = ApiClient::new(
            Endpoints::new(&format!("http://{address}/api/v1/"), true).unwrap(),
            Arc::new(MemoryVault::default()),
        )
        .unwrap();
        let _all_files = api
            .file_requests
            .clone()
            .acquire_many_owned(2)
            .await
            .unwrap();
        let result = tokio::time::timeout(Duration::from_secs(5), api.get::<Value>("text"))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(result["available"], true);
        server.abort();
    }

    #[tokio::test]
    async fn account_replacement_during_storage_prevents_upload_completion() {
        use axum::{routing::post, Router};
        let entered = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        let complete = Arc::new(AtomicU64::new(0));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let observed = complete.clone();
        let storage_entered = entered.clone();
        let storage_release = release.clone();
        let app = Router::new()
            .route("/api/v1/uploads/prepare", post(move || async move { axum::Json(json!({"id":Uuid::nil(),"upload_url":format!("http://{address}/storage"),"upload_method":"POST","upload_fields":{}})) }))
            .route("/storage", post(move || { let entered=storage_entered.clone(); let release=storage_release.clone(); async move { entered.notify_one(); release.notified().await; StatusCode::NO_CONTENT } }))
            .route("/api/v1/uploads/{id}/complete", post(move || { let calls=observed.clone(); async move { calls.fetch_add(1, Ordering::SeqCst); axum::Json(json!({})) } }));
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        let api = ApiClient::new(
            Endpoints::new(&format!("http://{address}/api/v1/"), true).unwrap(),
            Arc::new(MemoryVault::default()),
        )
        .unwrap();
        replace_session(&api, "synthetic-original-session").await;
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("fixture.bin");
        std::fs::write(&path, b"owned fixture").unwrap();
        let uploading = api.clone();
        let upload = tokio::spawn(async move {
            uploading
                .upload_file(
                    &path,
                    "application/octet-stream",
                    "attachment",
                    None,
                    CancellationToken::new(),
                )
                .await
        });
        tokio::time::timeout(Duration::from_secs(5), entered.notified())
            .await
            .unwrap();
        replace_session(&api, "synthetic-new-session").await;
        release.notify_one();
        assert_eq!(upload.await.unwrap().err().unwrap().code, "cancelled");
        assert_eq!(complete.load(Ordering::SeqCst), 0);
        assert_eq!(api.access_token().await.unwrap(), "synthetic-new-session");
        server.abort();
    }
}

#[cfg(test)]
mod codec_contract_tests {
    use super::*;
    use crate::network::vault::MemoryVault;
    use axum::{routing::post, Router};
    use std::sync::{atomic::{AtomicUsize, Ordering}, Arc};

    #[tokio::test]
    async fn issue167_voice_and_listen_requests_do_not_add_camera_or_screen() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        let requests = seen.clone();
        let scope = Uuid::new_v4();
        let router = Router::new().route("/api/v1/media/token", post(move |axum::Json(body): axum::Json<Value>| {
            let requests = requests.clone();
            async move {
                requests.lock().unwrap().push(body["publish_sources"].clone());
                (StatusCode::CREATED, axum::Json(json!({"server_url":format!("ws://{address}"),"participant_token":"fixture-not-a-jwt","room_name":"fixture","resource_id":scope,"resource_type":"voice_channel","publish_sources":body["publish_sources"]})))
            }
        }));
        let server = tokio::spawn(async move {
            axum::serve(listener, router).await.unwrap();
        });
        let api = ApiClient::new(
            Endpoints::new(&format!("http://{address}/api/v1/"), true).unwrap(),
            Arc::new(MemoryVault::default()),
        )
        .unwrap();
        api.media_token(scope, "voice_channel", &["microphone"])
            .await
            .unwrap();
        api.media_token(scope, "voice_channel", &[]).await.unwrap();
        assert_eq!(
            *seen.lock().unwrap(),
            vec![json!(["microphone"]), json!([])]
        );
        server.abort();
    }

    #[tokio::test]
    async fn old_backend_rejects_optional_capabilities_then_legacy_token_stays_origin_checked() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let attempts = Arc::new(AtomicUsize::new(0));
        let observed = attempts.clone();
        let scope = Uuid::new_v4();
        let app = Router::new().route("/api/v1/media/token", post(move |axum::Json(body): axum::Json<Value>| {
            let observed = observed.clone();
            async move {
                observed.fetch_add(1, Ordering::SeqCst);
                if body.get("video_receive_codecs").is_some() {
                    (StatusCode::UNPROCESSABLE_ENTITY, axum::Json(json!({"error":{"code":"validation_failed"}})))
                } else {
                    assert_eq!(body["publish_sources"], json!(["screen_share"]));
                    (StatusCode::CREATED, axum::Json(json!({"server_url":format!("ws://{address}"),"participant_token":"fixture-token-not-a-jwt","room_name":"fixture","resource_id":scope,"resource_type":"direct_call","publish_sources":["screen_share"]})))
                }
            }
        }));
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap(); });
        let api = ApiClient::new(Endpoints::new(&format!("http://{address}/api/v1/"), true).unwrap(), Arc::new(MemoryVault::default())).unwrap();
        let token = api.media_token_with_codecs(scope, "direct_call", &["screen_share"], Some(&["h264".into(), "av1".into()])).await.unwrap();
        assert_eq!(attempts.load(Ordering::SeqCst), 2);
        assert_eq!(token.resource_id, scope);
        assert_eq!(token.server_url, format!("ws://{address}"));
        server.abort();
    }
}

#[cfg(test)]
mod restoration_tests {
    use super::*;
    #[cfg(not(target_os = "linux"))]
    use crate::network::vault::MemoryVault;
    use axum::{
        routing::{get, post},
        Router,
    };

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn saved_secure_cookie_is_reloaded_without_login_preferences() {
        let profile = tempfile::tempdir().unwrap();
        let endpoint = "https://owned.invalid/api/v1/";
        let vault = crate::network::vault::SystemVault::for_profile(endpoint.into(), profile.path().into());
        let saved = SavedSession {
            cookies: HashMap::from([("__Host-orbitchat_refresh".into(),
                "__Host-orbitchat_refresh=owned-fixture; HttpOnly; Max-Age=2592000; Path=/; SameSite=none; Secure".into())]),
            expires: chrono::Utc::now() + chrono::Duration::days(30),
        };
        vault.write(&serde_json::to_string(&saved).unwrap()).unwrap();
        assert!(!profile.path().join("login.json").exists());
        let api = ApiClient::new(Endpoints::new(endpoint, false).unwrap(), vault.clone()).unwrap();
        assert!(api.load_saved_session().await.unwrap());
        let state = api.state.lock().await;
        assert_eq!(state.jar.cookies(&Url::parse("https://owned.invalid/api/v1/auth/refresh").unwrap()).unwrap(),
            "__Host-orbitchat_refresh=owned-fixture");
        assert!(state.jar.cookies(&Url::parse("http://owned.invalid/api/v1/auth/refresh").unwrap()).is_none());
        assert!(state.token.is_none(), "restoration still requires server authentication");
        drop(state);
        vault.clear().unwrap();
        let restarted = ApiClient::new(Endpoints::new(endpoint, false).unwrap(), vault).unwrap();
        assert!(!restarted.load_saved_session().await.unwrap());
    }

    #[tokio::test]
    async fn remembered_session_refreshes_and_revocation_and_expiry_clear_the_vault() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let revoked = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let observed = revoked.clone();
        let expires = chrono::Utc::now() + chrono::Duration::hours(1);
        let app = Router::new()
            .route("/api/v1/auth/refresh", post(move |headers: axum::http::HeaderMap| {
                let observed = observed.clone();
                async move {
                    assert!(headers.get("cookie").unwrap().to_str().unwrap().contains("orbitchat_refresh=owned-fixture"));
                    if observed.load(Ordering::Acquire) {
                        (StatusCode::UNAUTHORIZED, axum::Json(json!({"error":{"code":"session_revoked"}})))
                    } else {
                        (StatusCode::OK, axum::Json(json!({"access_token":"owned-new-access", "expires_in":900, "session":{"expires_at":expires}})))
                    }
                }
            }))
            .route("/api/v1/users/me", get(|headers: axum::http::HeaderMap| async move {
                assert_eq!(headers.get("authorization").unwrap(), "Bearer owned-new-access");
                axum::Json(json!({"id":Uuid::nil(),"username":"fixture","display_name":"Fixture","avatar_storage_id":null}))
            }));
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        #[cfg(target_os = "linux")]
        let profile = tempfile::tempdir().unwrap();
        #[cfg(target_os = "linux")]
        let vault = crate::network::vault::SystemVault::for_profile(format!("http://{address}/api/v1/"), profile.path().into());
        #[cfg(not(target_os = "linux"))]
        let vault = Arc::new(MemoryVault::default());
        let encoded = serde_json::to_string(&SavedSession {
            cookies: HashMap::from([(
                "orbitchat_refresh".into(),
                "orbitchat_refresh=owned-fixture; Path=/api/v1/auth".into(),
            )]),
            expires,
        })
        .unwrap();
        vault.write(&encoded).unwrap();
        let make = || {
            ApiClient::new(
                Endpoints::new(&format!("http://{address}/api/v1/"), true).unwrap(),
                vault.clone(),
            )
            .unwrap()
        };
        assert_eq!(make().restore().await.unwrap().unwrap().username, "fixture");
        assert!(
            !vault.read().unwrap().unwrap().contains("owned-new-access"),
            "access token stays in memory"
        );
        revoked.store(true, Ordering::Release);
        assert!(make().restore().await.unwrap().is_none());
        assert!(vault.read().unwrap().is_none());
        let expired = SavedSession {
            cookies: HashMap::new(),
            expires: chrono::Utc::now() - chrono::Duration::seconds(1),
        };
        vault
            .write(&serde_json::to_string(&expired).unwrap())
            .unwrap();
        assert!(make().restore().await.unwrap().is_none());
        assert!(vault.read().unwrap().is_none());
        server.abort();
    }
}
