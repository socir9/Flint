use std::sync::{Arc, Mutex};

#[cfg(target_os = "linux")]
#[path = "local_vault.rs"]
mod local_vault;

#[cfg(windows)]
fn failure(_operation: &'static str, _error: keyring::Error) -> String {
    "Windows credential storage is unavailable. Sign in again or check your Windows account permissions.".into()
}

pub trait SecretStore: Send + Sync {
    fn read(&self) -> Result<Option<String>, String>;
    fn write(&self, value: &str) -> Result<(), String>;
    fn clear(&self) -> Result<(), String>;
}

pub struct SystemVault {
    #[cfg(windows)]
    endpoint: String,
}
impl SystemVault {
    #[cfg(windows)]
    pub fn new(endpoint: String) -> Arc<Self> {
        Arc::new(Self { endpoint })
    }
    pub fn for_profile(endpoint: String, profile: std::path::PathBuf) -> Arc<dyn SecretStore> {
        #[cfg(target_os = "linux")]
        let store: Arc<dyn SecretStore> =
            Arc::new(local_vault::LocalVault::new(endpoint, &profile));
        #[cfg(windows)]
        let store: Arc<dyn SecretStore> = Self::new(endpoint);
        Arc::new(ProfileVault::new(store, &profile))
    }
}

/// A nonsecret, profile-local logout tombstone prevents an old protected
/// refresh cookie from restoring a deliberately signed-out account when the
/// provider is locked/offline and physical deletion fails. Credentials remain
/// in the platform session store; only a successful new write removes it.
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
#[cfg(windows)]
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

    #[cfg(target_os = "linux")]
    #[test]
    fn local_profile_store_restores_without_a_keyring_and_stays_signed_out() {
        let root = tempfile::tempdir().unwrap();
        let store = SystemVault::for_profile("owned-endpoint".into(), root.path().into());
        store.write("owned-session").unwrap();
        let restarted = SystemVault::for_profile("owned-endpoint".into(), root.path().into());
        assert_eq!(restarted.read().unwrap().as_deref(), Some("owned-session"));
        restarted.clear().unwrap();
        assert!(store.read().unwrap().is_none());
        store.write("new-session").unwrap();
        assert_eq!(restarted.read().unwrap().as_deref(), Some("new-session"));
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
