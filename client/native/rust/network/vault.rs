use std::sync::{Arc, Mutex};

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
}
impl SecretStore for SystemVault {
    fn read(&self) -> Result<Option<String>, String> {
        let entry = keyring::Entry::new("OrbitChat Rust", &self.endpoint)
            .map_err(|_| "Protected storage unavailable")?;
        match entry.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err("Protected storage unavailable".into()),
        }
    }
    fn write(&self, value: &str) -> Result<(), String> {
        keyring::Entry::new("OrbitChat Rust", &self.endpoint)
            .and_then(|entry| entry.set_password(value))
            .map_err(|_| "Could not save protected session".into())
    }
    fn clear(&self) -> Result<(), String> {
        match keyring::Entry::new("OrbitChat Rust", &self.endpoint)
            .and_then(|entry| entry.delete_credential())
        {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err("Could not clear protected session".into()),
        }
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
