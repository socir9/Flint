//! Session cookies are encrypted by Android Keystore; preferences hold no keys.
use std::sync::{Arc, Mutex};
pub trait SecretStore: Send + Sync {
    fn read(&self) -> Result<Option<String>, String>;
    fn write(&self, value: &str) -> Result<(), String>;
    fn clear(&self) -> Result<(), String>;
}
pub struct SystemVault;
impl SystemVault {
    pub fn for_profile(_: String, _: std::path::PathBuf) -> Arc<dyn SecretStore> {
        Arc::new(Self)
    }
}
impl SecretStore for SystemVault {
    fn read(&self) -> Result<Option<String>, String> {
        crate::native::request("sessionRead", "")
            .map(|s| (!s.is_empty()).then_some(s))
            .map_err(|_| "Android protected session could not be read. Sign in again.".into())
    }
    fn write(&self, value: &str) -> Result<(), String> {
        crate::native::request("sessionWrite", value)
            .map(|_| ())
            .map_err(|_| "Android protected session could not be saved.".into())
    }
    fn clear(&self) -> Result<(), String> {
        crate::native::request("sessionClear", "")
            .map(|_| ())
            .map_err(|_| "Android protected session could not be cleared.".into())
    }
}
#[derive(Default)]
pub struct MemoryVault(Mutex<Option<String>>);
impl SecretStore for MemoryVault {
    fn read(&self) -> Result<Option<String>, String> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn write(&self, value: &str) -> Result<(), String> {
        *self.0.lock().unwrap() = Some(value.into());
        Ok(())
    }
    fn clear(&self) -> Result<(), String> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}
