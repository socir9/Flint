//! Each named profile and API origin owns its session and local files.
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub fn directory(base: &Path, name: &str, endpoint: &str) -> io::Result<PathBuf> {
    if name.is_empty()
        || name.len() > 40
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(io::Error::other(
            "Profile name must contain 1–40 letters, digits, hyphens or underscores",
        ));
    }
    let origin = Sha256::digest(endpoint.as_bytes());
    Ok(base
        .join("profiles")
        .join(name.to_ascii_lowercase())
        .join(format!("{:x}", origin)))
}
pub fn current() -> io::Result<PathBuf> {
    let base = directories::ProjectDirs::from("", "", "orbitchat-native")
        .ok_or_else(|| io::Error::other("Application data unavailable"))?;
    let name = std::env::var("ORBITCHAT_PROFILE").unwrap_or_else(|_| "default".into());
    let endpoints =
        crate::network::endpoints::Endpoints::from_environment().map_err(io::Error::other)?;
    directory(base.data_local_dir(), &name, endpoints.api.as_str())
}
pub struct ProfileLock(fs::File);
impl ProfileLock {
    pub fn acquire(root: &Path) -> io::Result<Self> {
        fs::create_dir_all(root)?;
        let file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join("profile.lock"))?;
        file.try_lock()
            .map_err(|_| io::Error::other("This OrbitChat profile is already open"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(root, fs::Permissions::from_mode(0o700))?;
            file.set_permissions(fs::Permissions::from_mode(0o600))?;
        }
        Ok(Self(file))
    }
}
impl Drop for ProfileLock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_profile_is_exclusive_and_other_profiles_are_independent() {
        let dir = tempfile::tempdir().unwrap();
        let a = directory(dir.path(), "a", "https://one/api/v1/").unwrap();
        let b = directory(dir.path(), "b", "https://one/api/v1/").unwrap();
        assert_ne!(a, b);
        assert_ne!(
            a,
            directory(dir.path(), "a", "https://two/api/v1/").unwrap()
        );
        for name in ["../a", "a/b", "", "a:b"] {
            assert!(directory(dir.path(), name, "api").is_err());
        }
        let lock = ProfileLock::acquire(&a).unwrap();
        assert!(ProfileLock::acquire(&a).is_err());
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "profile::tests::subprocess_lock_probe",
                "--nocapture",
            ])
            .env("ORBITCHAT_OWNED_LOCK_PROBE", &a)
            .output()
            .unwrap();
        assert!(
            child.status.success(),
            "OS lock must reject another process: {}",
            String::from_utf8_lossy(&child.stdout)
        );
        let _other = ProfileLock::acquire(&b).unwrap();
        drop(lock);
        assert!(ProfileLock::acquire(&a).is_ok());
    }
    #[test]
    fn subprocess_lock_probe() {
        if let Some(root) = std::env::var_os("ORBITCHAT_OWNED_LOCK_PROBE") {
            assert!(ProfileLock::acquire(Path::new(&root)).is_err());
        }
    }
}
