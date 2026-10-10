use std::sync::{Arc, Mutex};

/// Static categories only: a provider's Display/Debug message can contain the
/// account endpoint, a credential label, or even the secret being decoded.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum VaultFailure {
    #[cfg(target_os = "linux")]
    SessionBus,
    #[cfg(target_os = "linux")]
    Provider,
    #[cfg(target_os = "linux")]
    Locked,
    #[cfg(target_os = "linux")]
    NoDefaultCollection,
    #[cfg(target_os = "linux")]
    PromptDismissed,
    Denied,
    InvalidEntry,
    Ambiguous,
    Unavailable,
}

impl VaultFailure {
    fn code(self) -> &'static str {
        match self {
            #[cfg(target_os = "linux")]
            Self::SessionBus => "session_bus_unavailable",
            #[cfg(target_os = "linux")]
            Self::Provider => "secret_service_unavailable",
            #[cfg(target_os = "linux")]
            Self::Locked => "collection_locked",
            #[cfg(target_os = "linux")]
            Self::NoDefaultCollection => "default_collection_missing",
            #[cfg(target_os = "linux")]
            Self::PromptDismissed => "unlock_cancelled",
            Self::Denied => "access_denied",
            Self::InvalidEntry => "invalid_entry",
            Self::Ambiguous => "duplicate_entries",
            Self::Unavailable => "provider_failure",
        }
    }

    fn message(self) -> &'static str {
        match self {
            #[cfg(target_os = "linux")]
            Self::SessionBus => {
                "The desktop session D-Bus is unavailable. Start OrbitChat from your logged-in desktop session, then retry protected storage in Account settings."
            }
            #[cfg(target_os = "linux")]
            Self::Provider => {
                "No Secret Service keyring is available. Enable a provider such as GNOME Keyring or a compatible wallet in your desktop session, then retry in Account settings."
            }
            #[cfg(target_os = "linux")]
            Self::Locked => {
                "The system keyring is locked. Unlock it in your desktop password manager, then retry protected storage in Account settings."
            }
            #[cfg(target_os = "linux")]
            Self::NoDefaultCollection => {
                "The system keyring has no default collection. Create or choose a default login keyring in your password manager, then retry in Account settings."
            }
            #[cfg(target_os = "linux")]
            Self::PromptDismissed => {
                "The keyring unlock request was cancelled. Unlock your keyring, then retry protected storage in Account settings."
            }
            Self::Denied => {
                "The system denied access to protected storage. Allow OrbitChat in your password manager, then retry in Account settings."
            }
            Self::InvalidEntry => {
                "The saved protected session is not readable. Remove the OrbitChat session entry in your password manager, then retry in Account settings."
            }
            Self::Ambiguous => {
                "Multiple OrbitChat session entries match. Resolve the duplicate entries in your password manager, then retry in Account settings."
            }
            Self::Unavailable => {
                "Protected storage could not be accessed. Check your system password manager, then retry in Account settings. The diagnostic log contains a safe failure category."
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn linux_failure(error: &(dyn std::error::Error + 'static)) -> Option<VaultFailure> {
    use dbus_secret_service::Error;
    match error.downcast_ref::<Error>()? {
        Error::Locked => Some(VaultFailure::Locked),
        Error::NoResult => Some(VaultFailure::NoDefaultCollection),
        Error::Prompt => Some(VaultFailure::PromptDismissed),
        Error::Unavailable => Some(VaultFailure::Provider),
        Error::Dbus(error) => Some(match error.name() {
            Some(
                "org.freedesktop.DBus.Error.ServiceUnknown"
                | "org.freedesktop.DBus.Error.NameHasNoOwner",
            ) => VaultFailure::Provider,
            Some(
                "org.freedesktop.DBus.Error.BadAddress"
                | "org.freedesktop.DBus.Error.NoServer"
                | "org.freedesktop.DBus.Error.FileNotFound"
                | "org.freedesktop.DBus.Error.Disconnected",
            ) => VaultFailure::SessionBus,
            Some(
                "org.freedesktop.DBus.Error.AccessDenied" | "org.freedesktop.DBus.Error.AuthFailed",
            ) => VaultFailure::Denied,
            Some("org.freedesktop.Secret.Error.IsLocked") => VaultFailure::Locked,
            _ => VaultFailure::Unavailable,
        }),
        Error::UnsupportedSecretFormat | Error::Parse | Error::Crypto(_) => {
            Some(VaultFailure::InvalidEntry)
        }
        _ => Some(VaultFailure::Unavailable),
    }
}

fn classify(error: &keyring::Error) -> VaultFailure {
    #[cfg(target_os = "linux")]
    if let keyring::Error::PlatformFailure(source) | keyring::Error::NoStorageAccess(source) = error {
        if let Some(failure) = linux_failure(source.as_ref()) {
            return failure;
        }
    }
    match error {
        keyring::Error::NoStorageAccess(_) => VaultFailure::Denied,
        keyring::Error::BadEncoding(_)
        | keyring::Error::Invalid(_, _)
        | keyring::Error::TooLong(_, _) => VaultFailure::InvalidEntry,
        keyring::Error::Ambiguous(_) => VaultFailure::Ambiguous,
        _ => VaultFailure::Unavailable,
    }
}

fn failure(operation: &'static str, error: keyring::Error) -> String {
    let reason = classify(&error);
    crate::diagnostics::record(
        "protected_storage_failure",
        &[
            ("operation", crate::diagnostics::Value::Code(operation)),
            ("reason", crate::diagnostics::Value::Code(reason.code())),
        ],
    );
    reason.message().into()
}

pub trait SecretStore: Send + Sync {
    fn read(&self) -> Result<Option<String>, String>;
    fn write(&self, value: &str) -> Result<(), String>;
    fn clear(&self) -> Result<(), String>;
}

pub struct SystemVault {
    endpoint: String,
}
impl SystemVault {
    pub fn new(endpoint: String) -> Arc<Self> {
        Arc::new(Self { endpoint })
    }
    pub fn for_profile(endpoint: String, profile: std::path::PathBuf) -> Arc<dyn SecretStore> {
        Arc::new(ProfileVault::new(Self::new(endpoint), &profile))
    }
}

/// A nonsecret, profile-local logout tombstone prevents an old protected
/// refresh cookie from restoring a deliberately signed-out account when the
/// provider is locked/offline and physical deletion fails. Credentials remain
/// exclusively in the system store; only a successful new write removes it.
struct ProfileVault {
    store: Arc<dyn SecretStore>,
    marker: std::path::PathBuf,
}
impl ProfileVault {
    fn new(store: Arc<dyn SecretStore>, profile: &std::path::Path) -> Self {
        Self {
            store,
            marker: profile.join("session-signed-out"),
        }
    }
    fn signed_out(&self) -> Result<bool, String> {
        self.marker.try_exists().map_err(|_| {
            "Protected sign-in state could not be read; sign in for this session".into()
        })
    }
    fn mark_signed_out(&self) -> Result<(), String> {
        use std::io::Write;
        let directory = self
            .marker
            .parent()
            .ok_or("Protected sign-out state is unavailable")?;
        let write = || -> std::io::Result<()> {
            std::fs::create_dir_all(directory)?;
            let mut file = tempfile::NamedTempFile::new_in(directory)?;
            file.write_all(b"signed-out\n")?;
            file.as_file().sync_all()?;
            file.persist(&self.marker).map_err(|error| error.error)?;
            #[cfg(unix)]
            std::fs::File::open(directory)?.sync_all()?;
            Ok(())
        };
        write().map_err(|_| "Protected sign-out state could not be saved; retry signing out".into())
    }
}
impl SecretStore for ProfileVault {
    fn read(&self) -> Result<Option<String>, String> {
        if self.signed_out()? {
            Ok(None)
        } else {
            self.store.read()
        }
    }
    fn write(&self, value: &str) -> Result<(), String> {
        self.store.write(value)?;
        match std::fs::remove_file(&self.marker) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => {
                Err("Protected sign-in state could not be enabled; retry protected storage".into())
            }
        }
    }
    fn clear(&self) -> Result<(), String> {
        let marker = self.mark_signed_out();
        let deletion = self.store.clear();
        match deletion {
            Ok(()) => Ok(()),
            Err(error) => {
                marker?;
                Err(error)
            }
        }
    }
}
impl SecretStore for SystemVault {
    fn read(&self) -> Result<Option<String>, String> {
        let entry = keyring::Entry::new("OrbitChat Rust", &self.endpoint)
            .map_err(|error| failure("read", error))?;
        match entry.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(failure("read", error)),
        }
    }
    fn write(&self, value: &str) -> Result<(), String> {
        keyring::Entry::new("OrbitChat Rust", &self.endpoint)
            .and_then(|entry| entry.set_password(value))
            .map_err(|error| failure("write", error))
    }
    fn clear(&self) -> Result<(), String> {
        match keyring::Entry::new("OrbitChat Rust", &self.endpoint)
            .and_then(|entry| entry.delete_credential())
        {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(failure("clear", error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct UnavailableDelete(Arc<MemoryVault>);
    impl SecretStore for UnavailableDelete {
        fn read(&self) -> Result<Option<String>, String> {
            self.0.read()
        }
        fn write(&self, value: &str) -> Result<(), String> {
            self.0.write(value)
        }
        fn clear(&self) -> Result<(), String> {
            Err("Owned provider unavailable".into())
        }
    }
    #[test]
    fn logout_is_durable_even_when_the_protected_provider_cannot_delete() {
        let root = tempfile::tempdir().unwrap();
        let store = Arc::new(MemoryVault::default());
        store.write("owned-synthetic-session").unwrap();
        let vault = ProfileVault::new(Arc::new(UnavailableDelete(store.clone())), root.path());
        assert!(vault.clear().is_err());
        assert!(
            store.read().unwrap().is_some(),
            "Fixture must model a failed physical deletion"
        );
        let reopened = ProfileVault::new(Arc::new(UnavailableDelete(store)), root.path());
        assert!(
            reopened.read().unwrap().is_none(),
            "Logout was undone after application restart"
        );
        let marker = std::fs::read(root.path().join("session-signed-out")).unwrap();
        assert!(!String::from_utf8_lossy(&marker).contains("owned-synthetic-session"));
        reopened.write("owned-new-session").unwrap();
        assert!(reopened.read().unwrap().is_some());
        assert!(!root.path().join("session-signed-out").exists());
    }

    #[test]
    fn vault_error_messages_never_copy_provider_details_or_secret_bytes() {
        const PRIVATE: &str = "private-account-token-https://internal.example";
        for error in [
            keyring::Error::PlatformFailure(Box::new(std::io::Error::other(PRIVATE))),
            keyring::Error::NoStorageAccess(Box::new(std::io::Error::other(PRIVATE))),
            keyring::Error::BadEncoding(PRIVATE.as_bytes().to_vec()),
            keyring::Error::Invalid(PRIVATE.into(), PRIVATE.into()),
            keyring::Error::TooLong(PRIVATE.into(), 42),
            keyring::Error::Ambiguous(vec![]),
        ] {
            let reason = classify(&error);
            assert!(!reason.message().contains(PRIVATE));
            assert!(!reason.code().contains(PRIVATE));
            assert!(reason.message().contains("Account settings"));
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn secret_service_typed_failures_have_distinct_actionable_reasons() {
        use dbus_secret_service::Error;
        for (source, expected) in [
            (Error::Locked, VaultFailure::Locked),
            (Error::NoResult, VaultFailure::NoDefaultCollection),
            (Error::Prompt, VaultFailure::PromptDismissed),
            (Error::Unavailable, VaultFailure::Provider),
        ] {
            assert_eq!(
                classify(&keyring::Error::NoStorageAccess(Box::new(source))),
                expected
            );
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "requires an owned isolated session bus and restartable fixture keyring"]
    fn isolated_profile_keyring_restart_phase() {
        assert_eq!(
            std::env::var("ORBITCHAT_ISOLATED_PROTECTED_STORE").as_deref(),
            Ok("1")
        );
        let root =
            std::path::PathBuf::from(std::env::var_os("ORBITCHAT_PROTECTED_STORE_ROOT").unwrap());
        assert!(
            root.to_str()
                .unwrap()
                .starts_with("/tmp/orbitchat-keyring-013-")
        );
        let namespace = "OrbitChat owned profile restart fixture 013".to_string();
        let vault = SystemVault::for_profile(namespace.clone(), root.clone());
        match std::env::var("ORBITCHAT_PROTECTED_STORE_PHASE")
            .unwrap()
            .as_str()
        {
            "write" => {
                vault.write("owned-protected-refresh-cookie").unwrap();
            }
            "read" => {
                assert!(
                    vault
                        .read()
                        .unwrap()
                        .is_some_and(|value| value == "owned-protected-refresh-cookie")
                );
                assert!(
                    SystemVault::for_profile(namespace + "|other-profile", root.join("other"))
                        .read()
                        .unwrap()
                        .is_none()
                );
            }
            "blocked-clear" => {
                assert!(vault.clear().is_err());
                assert!(vault.read().unwrap().is_none());
            }
            "signed-out" => {
                assert!(vault.read().unwrap().is_none());
            }
            "clear" => {
                vault.clear().unwrap();
                assert!(SystemVault::new(namespace).read().unwrap().is_none());
            }
            _ => panic!("Invalid owned fixture phase"),
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "requires an owned isolated session bus and unlocked fixture keyring"]
    fn isolated_secret_service_roundtrip() {
        assert_eq!(
            std::env::var("ORBITCHAT_TEST_ISOLATED_KEYRING").as_deref(),
            Ok("1")
        );
        // The final local harness launches this in a disposable Docker home and
        // dbus-run-session, never against the operator's desktop keyring.
        let vault = SystemVault::new(format!(
            "orbitchat-isolated-fixture-{}",
            uuid::Uuid::new_v4()
        ));
        assert_eq!(vault.read().expect("fixture keyring read"), None);
        vault
            .write("synthetic-session-value")
            .expect("fixture keyring write");
        assert_eq!(
            vault.read().expect("fixture keyring read").as_deref(),
            Some("synthetic-session-value")
        );
        vault.clear().expect("fixture keyring clear");
        assert_eq!(vault.read().expect("fixture keyring read"), None);
    }
}

/// Explicit fixture store. Production always uses SystemVault, never this fallback.
#[derive(Default)]
pub struct MemoryVault(Mutex<Option<String>>);
impl SecretStore for MemoryVault {
    fn read(&self) -> Result<Option<String>, String> {
        self.0
            .lock()
            .map(|value| value.clone())
            .map_err(|_| "Fixture store unavailable".into())
    }
    fn write(&self, value: &str) -> Result<(), String> {
        *self.0.lock().map_err(|_| "Fixture store unavailable")? = Some(value.into());
        Ok(())
    }
    fn clear(&self) -> Result<(), String> {
        *self.0.lock().map_err(|_| "Fixture store unavailable")? = None;
        Ok(())
    }
}
