//! Linux session persistence without a desktop keyring. The key and ciphertext
//! are private to the OS user; this does not protect against that user's malware.
use super::SecretStore;
use ring::{
    aead,
    rand::{SecureRandom, SystemRandom},
};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};

const ERROR: &str = "Flint could not access its saved session. Check the app profile's file permissions and sign in again.";
const INVALID: &str = "The saved Flint session is unreadable. Sign in again to replace it.";
const MAGIC: &[u8] = b"FLINT-SESSION-1\0";
const LIMIT: usize = 64 * 1024;

pub struct LocalVault {
    directory: PathBuf,
    endpoint: String,
}
impl LocalVault {
    pub fn new(endpoint: String, profile: &Path) -> Self {
        let namespace = format!("{:x}", Sha256::digest(endpoint.as_bytes()));
        Self {
            directory: profile.join("sessions").join(namespace),
            endpoint,
        }
    }
    fn directory(&self) -> Result<(), String> {
        // Check each private directory before using it; never follow symlinks.
        let parent = self.directory.parent().ok_or(ERROR)?;
        for path in [parent, self.directory.as_path()] {
            let mut builder = fs::DirBuilder::new();
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
            match builder.create(path) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(_) => return Err(ERROR.into()),
            }
            let meta = fs::symlink_metadata(path).map_err(|_| ERROR)?;
            if !meta.is_dir() || meta.uid() != unsafe { libc::geteuid() } {
                return Err(ERROR.into());
            }
            fs::set_permissions(path, fs::Permissions::from_mode(0o700)).map_err(|_| ERROR)?;
        }
        Ok(())
    }
    fn read_private(&self, name: &str, limit: usize) -> Result<Option<Vec<u8>>, String> {
        let mut file = match OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(self.directory.join(name))
        {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(ERROR.into()),
        };
        let meta = file.metadata().map_err(|_| ERROR)?;
        if !meta.is_file()
            || meta.uid() != unsafe { libc::geteuid() }
            || meta.nlink() != 1
            || meta.len() > limit as u64
        {
            return Err(INVALID.into());
        }
        file.set_permissions(fs::Permissions::from_mode(0o600))
            .map_err(|_| ERROR)?;
        let mut bytes = Vec::new();
        (&mut file)
            .take((limit + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| ERROR)?;
        if bytes.len() > limit {
            return Err(INVALID.into());
        }
        Ok(Some(bytes))
    }
    fn key(&self, create: bool) -> Result<aead::LessSafeKey, String> {
        let key = match self.read_private("key", 32)? {
            Some(key) => key,
            None if create => {
                let mut key = [0; 32];
                SystemRandom::new().fill(&mut key).map_err(|_| ERROR)?;
                let mut temp =
                    tempfile::NamedTempFile::new_in(&self.directory).map_err(|_| ERROR)?;
                temp.as_file()
                    .set_permissions(fs::Permissions::from_mode(0o600))
                    .map_err(|_| ERROR)?;
                temp.write_all(&key).map_err(|_| ERROR)?;
                temp.as_file().sync_all().map_err(|_| ERROR)?;
                match temp.persist_noclobber(self.directory.join("key")) {
                    Ok(_) => {}
                    Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => {}
                    Err(_) => return Err(ERROR.into()),
                }
                File::open(&self.directory)
                    .and_then(|f| f.sync_all())
                    .map_err(|_| ERROR)?;
                self.read_private("key", 32)?.ok_or(INVALID)?
            }
            None => return Err(INVALID.into()),
        };
        aead::UnboundKey::new(&aead::AES_256_GCM, &key)
            .map(aead::LessSafeKey::new)
            .map_err(|_| INVALID.into())
    }
}
impl SecretStore for LocalVault {
    fn read(&self) -> Result<Option<String>, String> {
        self.directory()?;
        let Some(bytes) = self.read_private("session", LIMIT + 128)? else {
            return Ok(None);
        };
        if !bytes.starts_with(MAGIC) || bytes.len() < MAGIC.len() + 12 + aead::AES_256_GCM.tag_len()
        {
            return Err(INVALID.into());
        }
        let key = self.key(false)?;
        let nonce: [u8; 12] = bytes[MAGIC.len()..MAGIC.len() + 12]
            .try_into()
            .map_err(|_| INVALID)?;
        let mut ciphertext = bytes[MAGIC.len() + 12..].to_vec();
        let plain = key
            .open_in_place(
                aead::Nonce::assume_unique_for_key(nonce),
                aead::Aad::from(self.endpoint.as_bytes()),
                &mut ciphertext,
            )
            .map_err(|_| INVALID)?;
        String::from_utf8(plain.to_vec())
            .map(Some)
            .map_err(|_| INVALID.into())
    }
    fn write(&self, value: &str) -> Result<(), String> {
        if value.len() > LIMIT {
            return Err(INVALID.into());
        }
        self.directory()?;
        let key = self.key(true)?;
        let mut nonce = [0; 12];
        SystemRandom::new().fill(&mut nonce).map_err(|_| ERROR)?;
        let mut ciphertext = value.as_bytes().to_vec();
        key.seal_in_place_append_tag(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::from(self.endpoint.as_bytes()),
            &mut ciphertext,
        )
        .map_err(|_| ERROR)?;
        let mut temp = tempfile::NamedTempFile::new_in(&self.directory).map_err(|_| ERROR)?;
        temp.as_file()
            .set_permissions(fs::Permissions::from_mode(0o600))
            .map_err(|_| ERROR)?;
        temp.write_all(MAGIC)
            .and_then(|_| temp.write_all(&nonce))
            .and_then(|_| temp.write_all(&ciphertext))
            .map_err(|_| ERROR)?;
        temp.as_file().sync_all().map_err(|_| ERROR)?;
        temp.persist(self.directory.join("session"))
            .map_err(|_| ERROR)?;
        File::open(&self.directory)
            .and_then(|f| f.sync_all())
            .map_err(|_| ERROR.into())
    }
    fn clear(&self) -> Result<(), String> {
        self.directory()?;
        match fs::remove_file(self.directory.join("session")) {
            Ok(()) => File::open(&self.directory)
                .and_then(|f| f.sync_all())
                .map_err(|_| ERROR.into()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(ERROR.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn session_survives_restart_and_rotation_then_logout_removes_it() {
        let root = tempfile::tempdir().unwrap();
        let vault = LocalVault::new("https://owned.invalid/".into(), root.path());
        assert_eq!(vault.read().unwrap(), None);
        vault.write("owned-refresh-cookie").unwrap();
        let first = fs::read(vault.directory.join("session")).unwrap();
        assert!(!first.windows(20).any(|w| w == b"owned-refresh-cookie"));
        let reopened = LocalVault::new(vault.endpoint.clone(), root.path());
        assert_eq!(
            reopened.read().unwrap().as_deref(),
            Some("owned-refresh-cookie")
        );
        reopened.write("owned-rotated-cookie").unwrap();
        assert_ne!(first, fs::read(vault.directory.join("session")).unwrap());
        assert_eq!(
            reopened.read().unwrap().as_deref(),
            Some("owned-rotated-cookie")
        );
        assert!(
            LocalVault::new("https://other.invalid/".into(), root.path())
                .read()
                .unwrap()
                .is_none()
        );
        for name in ["key", "session"] {
            assert_eq!(
                fs::metadata(vault.directory.join(name)).unwrap().mode() & 0o777,
                0o600
            );
        }
        assert_eq!(
            fs::metadata(&vault.directory).unwrap().mode() & 0o777,
            0o700
        );
        reopened.clear().unwrap();
        assert!(vault.read().unwrap().is_none());
    }
    #[test]
    fn tampered_or_missing_key_cannot_restore_and_secret_paths_are_not_followed() {
        let root = tempfile::tempdir().unwrap();
        let vault = LocalVault::new("owned".into(), root.path());
        vault.write("owned-secret").unwrap();
        let path = vault.directory.join("session");
        let mut bytes = fs::read(&path).unwrap();
        *bytes.last_mut().unwrap() ^= 1;
        fs::write(&path, bytes).unwrap();
        assert!(vault.read().is_err());
        vault.write("owned-secret").unwrap();
        fs::remove_file(vault.directory.join("key")).unwrap();
        assert!(vault.read().is_err());
        assert!(!vault.directory.join("key").exists());
        vault.clear().unwrap();
        let victim = root.path().join("victim");
        fs::write(&victim, "unchanged").unwrap();
        std::os::unix::fs::symlink(&victim, vault.directory.join("key")).unwrap();
        assert!(vault.write("new-secret").is_err());
        assert_eq!(fs::read_to_string(victim).unwrap(), "unchanged");
    }
}
