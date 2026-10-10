//! One running client per profile and API endpoint; credentials stay in the vault.
use std::{fs, io, path::Path};
pub struct ProfileLock(fs::File);
#[cfg(target_os = "linux")]
pub fn updater_profile_directory() -> io::Result<std::path::PathBuf> {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".local/share"))
        })
        .ok_or_else(|| io::Error::other("Missing Linux private data directory"))?;
    Ok(data.join("orbitchat-native/profiles/default"))
}
impl ProfileLock {
    pub fn acquire(path: &Path) -> io::Result<Self> {
        fs::create_dir_all(path)?;
        if fs::symlink_metadata(path)?.file_type().is_symlink() {
            return Err(io::Error::other("Profile must not be a symbolic link."));
        }
        let lock = path.join("profile.lock");
        if fs::symlink_metadata(&lock).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(io::Error::other(
                "Profile lock must not be a symbolic link.",
            ));
        }
        let file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock)?;
        file.try_lock()
            .map_err(|_| io::Error::other("This ScreenShare profile is already open."))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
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
    fn profile_is_exclusive_and_released() {
        let temp = tempfile::tempdir().unwrap();
        let lock = ProfileLock::acquire(temp.path()).unwrap();
        assert!(ProfileLock::acquire(temp.path()).is_err());
        drop(lock);
        assert!(ProfileLock::acquire(temp.path()).is_ok());
    }
}
