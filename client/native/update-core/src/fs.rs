//! Filesystem capability boundary shared by staging and installation recovery.
use crate::{Error, Result};
use cap_fs_ext::{DirExt, FollowSymlinks, OpenOptionsFollowExt};
use cap_std::fs::{Dir, OpenOptions};
use std::{
    io::{Read, Write},
    path::{Component, Path, PathBuf},
};

pub(crate) fn is_redirect(meta: &cap_std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use cap_std::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    meta.file_type().is_symlink()
}
pub(crate) fn check_entry(dir: &Dir, name: impl AsRef<Path>, directory: bool) -> Result<()> {
    let meta = dir.symlink_metadata(name)?;
    if is_redirect(&meta)
        || (if directory {
            !meta.is_dir()
        } else {
            !meta.is_file()
        })
    {
        return Err(Error::new(
            "unsafe-path",
            "Update path is not a regular owned file/directory",
        ));
    }
    Ok(())
}
/// Walk from the volume root, opening every component without following links.
/// No caller-controlled path is resolved again after obtaining its capability.
pub(crate) fn open_root(path: &Path, create: bool) -> Result<Dir> {
    if !path.is_absolute() {
        return Err(Error::new("unsafe-path", "Absolute update path required"));
    }
    let components: Vec<_> = path.components().collect();
    let mut anchor = PathBuf::new();
    let mut names = Vec::new();
    for component in components {
        match component {
            Component::Prefix(_) | Component::RootDir if names.is_empty() => anchor.push(component),
            Component::Normal(name) => names.push(name),
            _ => return Err(Error::new("unsafe-path", "Noncanonical update path")),
        }
    }
    if names.is_empty() {
        return Err(Error::new(
            "unsafe-path",
            "Volume root is not an update directory",
        ));
    }
    let mut dir = Dir::open_ambient_dir(anchor, cap_std::ambient_authority())?;
    for (i, name) in names.iter().enumerate() {
        if create && i + 1 == names.len() {
            match dir.create_dir(name) {
                Ok(()) => private_dir(&dir, Path::new(name))?,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e.into()),
            }
        }
        check_entry(&dir, name, true)?;
        dir = dir.open_dir_nofollow(name)?;
        if is_redirect(&dir.dir_metadata()?) {
            return Err(Error::new("unsafe-path", "Reparse directory rejected"));
        }
    }
    Ok(dir)
}
pub(crate) fn private_dir(dir: &Dir, name: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use cap_std::fs::PermissionsExt;
        dir.set_permissions(name, cap_std::fs::Permissions::from_mode(0o700))?;
    }
    #[cfg(not(unix))]
    let _ = (dir, name);
    Ok(())
}
pub(crate) fn create_dir(dir: &Dir, name: &str) -> Result<Dir> {
    dir.create_dir(name)?;
    private_dir(dir, Path::new(name))?;
    Ok(dir.open_dir_nofollow(name)?)
}
pub(crate) fn options() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.follow(FollowSymlinks::No);
    #[cfg(unix)]
    {
        use cap_std::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options
}
pub(crate) fn read_file(dir: &Dir, name: impl AsRef<Path>, limit: u64) -> Result<Vec<u8>> {
    let name = name.as_ref();
    check_entry(dir, name, false)?;
    let file = dir.open_with(name, options().read(true))?;
    let meta = file.metadata()?;
    if is_redirect(&meta) || !meta.is_file() || meta.len() > limit {
        return Err(Error::new(
            "unsafe-path",
            "Invalid or oversized update file",
        ));
    }
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(Error::new("too-large", "Update file grew beyond its limit"));
    }
    Ok(bytes)
}
pub(crate) fn sync_dir(dir: &Dir) -> Result<()> {
    #[cfg(unix)]
    // Dir's Linux capability can be O_PATH, which cannot be fsynced. Open a
    // readable directory handle relative to that capability before syncing.
    dir.open_with(".", options().read(true))?.sync_all()?;
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}
pub(crate) fn atomic_write(dir: &Dir, name: &str, bytes: &[u8]) -> Result<()> {
    match dir.symlink_metadata(name) {
        Ok(_) => check_entry(dir, name, false)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    let temporary = format!(".write-{}", uuid::Uuid::new_v4());
    let mut file = dir.open_with(&temporary, options().write(true).create_new(true))?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    dir.rename(&temporary, dir, name)?;
    sync_dir(dir)
}
