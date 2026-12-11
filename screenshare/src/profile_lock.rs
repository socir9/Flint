//! One running client per profile and API endpoint; credentials stay in the vault.
use std::{fs, io, path::Path};
pub struct ProfileLock(fs::File);
impl ProfileLock {
    #[cfg(target_os = "linux")]
    pub fn acquire_updater(path: &Path) -> io::Result<Self> {
        use orbitchat_update_core::release_fs;
        use std::os::unix::fs::MetadataExt;

        crate::updates::ensure_profile_directories(path).map_err(io::Error::other)?;
        let directory = release_fs::open(path, false).map_err(io::Error::other)?;
        let file = directory
            .open_with("profile.lock", release_fs::options().read(true).write(true).create(true))?
            .into_std();
        let metadata = file.metadata()?;
        if !metadata.is_file() || metadata.nlink() != 1 {
            return Err(io::Error::other("Invalid updater profile lock"));
        }
        file.try_lock()
            .map_err(|_| io::Error::other("This updater profile is already open."))?;
        Ok(Self(file))
    }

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

    #[cfg(target_os = "linux")]
    #[test]
    fn updater_lock_never_creates_directories_through_an_ancestor_symlink() {
        let root = tempfile::tempdir().unwrap();
        let outside = root.path().join("unrelated");
        fs::create_dir(&outside).unwrap();
        let link = root.path().join("redirect");
        std::os::unix::fs::symlink(&outside, &link).unwrap();
        assert!(ProfileLock::acquire_updater(&link.join("profile")).is_err());
        assert!(!outside.join("profile").exists());
    }
}
