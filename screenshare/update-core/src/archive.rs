use crate::{download::Staged, fs, manifest::Distribution, Error, Result};
use cap_fs_ext::DirExt;
use cap_std::fs::Dir;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    io::{Read, Seek, Write},
    path::{Path, PathBuf},
};

const MAX_FILES: usize = 20_000;
const MAX_FILE: u64 = 1024 * 1024 * 1024;
const MAX_UNPACKED: u64 = 8 * 1024 * 1024 * 1024;

fn flint_icon_entry(path: &str, directory: bool) -> bool {
    const RASTER_SIZES: &[&str] = &[
        "16x16", "32x32", "48x48", "64x64", "128x128", "256x256", "512x512",
    ];
    if directory && matches!(path, "usr/share/icons" | "usr/share/icons/hicolor") {
        return true;
    }
    let Some(relative) = path.strip_prefix("usr/share/icons/hicolor/") else {
        return false;
    };
    if directory {
        let size = relative.strip_suffix("/apps").unwrap_or(relative);
        return size == "scalable" || RASTER_SIZES.contains(&size);
    }
    let Some((size, file)) = relative.split_once('/') else {
        return false;
    };
    (size == "scalable" && file == "apps/flint.svg")
        || (RASTER_SIZES.contains(&size) && file == "apps/flint.png")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub path: String,
    pub size: u64,
    pub sha256: String,
    pub executable: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Inventory {
    pub files: Vec<Entry>,
    pub bytes: u64,
}

fn archive_error(error: impl std::fmt::Display) -> Error {
    Error::new("archive", error.to_string())
}
pub(crate) fn safe_path(value: &str) -> Result<PathBuf> {
    let value = value.strip_suffix('/').unwrap_or(value);
    if value.is_empty()
        || value.len() > 2048
        || !value.is_ascii()
        || value
            .bytes()
            .any(|b| b < 32 || b == 127 || b"\\:<>\"|?*".contains(&b))
    {
        return Err(archive_error("Unsafe archive path"));
    }
    for part in value.split('/') {
        let base = part
            .split('.')
            .next()
            .unwrap_or_default()
            .to_ascii_uppercase();
        let reserved = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || ((base.starts_with("COM") || base.starts_with("LPT"))
                && base.len() == 4
                && (b'1'..=b'9').contains(&base.as_bytes()[3]));
        if part.is_empty()
            || part == "."
            || part == ".."
            || part.len() > 200
            || part.ends_with(['.', ' '])
            || reserved
        {
            return Err(archive_error(
                "Archive path has an ambiguous or reserved component",
            ));
        }
    }
    Ok(PathBuf::from(value))
}
pub(crate) fn parent_dir(root: &Dir, path: &Path) -> Result<(Dir, String)> {
    let parts: Vec<_> = path.iter().collect();
    let mut dir = root.try_clone()?;
    for part in &parts[..parts.len() - 1] {
        match dir.create_dir(part) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.into()),
        }
        fs::check_entry(&dir, part, true)?;
        dir = dir.open_dir_nofollow(part)?;
    }
    Ok((dir, parts.last().unwrap().to_string_lossy().into_owned()))
}
struct Scanner<'a> {
    destination: Option<&'a Dir>,
    seen: BTreeSet<String>,
    inventory: Inventory,
}
impl Scanner<'_> {
    fn entry(
        &mut self,
        name: &str,
        directory: bool,
        size: u64,
        executable: bool,
        reader: &mut dyn Read,
    ) -> Result<()> {
        let path = safe_path(name)?;
        let normalized = name.trim_end_matches('/').to_ascii_lowercase();
        if !self.seen.insert(normalized)
            || self.seen.len() > MAX_FILES
            || size > MAX_FILE
            || self
                .inventory
                .bytes
                .checked_add(size)
                .is_none_or(|n| n > MAX_UNPACKED)
        {
            return Err(archive_error(
                "Duplicate archive path or extraction limit exceeded",
            ));
        }
        let mut file = if let Some(root) = self.destination {
            let (parent, name) = parent_dir(root, &path)?;
            if directory {
                match parent.create_dir(&name) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                        fs::check_entry(&parent, &name, true)?
                    }
                    Err(e) => return Err(e.into()),
                };
                None
            } else {
                Some(parent.open_with(&name, fs::options().write(true).create_new(true))?)
            }
        } else {
            None
        };
        if directory {
            if size != 0 {
                return Err(archive_error("Archive directory contains data"));
            }
            return Ok(());
        }
        let mut buffer = [0; 64 * 1024];
        let mut read = 0;
        let mut hash = Sha256::new();
        loop {
            let n = reader.read(&mut buffer).map_err(archive_error)?;
            if n == 0 {
                break;
            }
            read += n as u64;
            if read > size {
                return Err(archive_error("Expanded file exceeds declared size"));
            }
            hash.update(&buffer[..n]);
            if let Some(file) = file.as_mut() {
                file.write_all(&buffer[..n])?;
            }
        }
        if read != size {
            return Err(archive_error("Truncated archive member"));
        }
        if let Some(file) = file {
            file.sync_all()?;
            #[cfg(unix)]
            {
                use cap_std::fs::PermissionsExt;
                file.set_permissions(cap_std::fs::Permissions::from_mode(if executable {
                    0o755
                } else {
                    0o644
                }))?;
            }
        }
        self.inventory.bytes += size;
        self.inventory.files.push(Entry {
            path: name.trim_end_matches('/').into(),
            size,
            sha256: format!("{:x}", hash.finalize()),
            executable,
        });
        Ok(())
    }
}
pub(crate) fn scan<R: Read + Seek>(
    reader: R,
    distribution: Distribution,
    destination: Option<&Dir>,
) -> Result<Inventory> {
    let mut scanner = Scanner {
        destination,
        seen: BTreeSet::new(),
        inventory: Inventory {
            files: Vec::new(),
            bytes: 0,
        },
    };
    match distribution {
        Distribution::WindowsZip => {
            let mut archive = zip::ZipArchive::new(reader).map_err(archive_error)?;
            if archive.len() > MAX_FILES {
                return Err(archive_error("Too many archive entries"));
            }
            for index in 0..archive.len() {
                let mut entry = archive.by_index(index).map_err(archive_error)?;
                // Names come from the central directory only; local headers are
                // never used for paths (GHSA-m665-v7pm-7grj).
                let mode = entry.unix_mode().unwrap_or(0);
                let kind = mode & 0o170000;
                if entry.encrypted()
                    || entry.is_symlink()
                    || !matches!(kind, 0 | 0o100000 | 0o040000)
                    || mode & 0o6000 != 0
                {
                    return Err(archive_error(
                        "Archive links, special files or privileged modes are forbidden",
                    ));
                }
                let name = entry.name().map_err(archive_error)?.into_owned();
                scanner.entry(
                    &name,
                    entry.is_dir(),
                    entry.size(),
                    mode & 0o111 != 0,
                    &mut entry,
                )?;
            }
        }
        Distribution::LinuxPacman => {
            let decoder = zstd::stream::read::Decoder::new(reader).map_err(archive_error)?;
            let mut archive = tar::Archive::new(decoder);
            for entry in archive.entries().map_err(archive_error)? {
                let mut entry = entry.map_err(archive_error)?;
                let kind = entry.header().entry_type();
                if !(kind.is_file() || kind.is_dir()) || entry.header().mode()? & 0o6000 != 0 {
                    return Err(archive_error(
                        "Pacman archive links, hooks or special files are forbidden",
                    ));
                }
                let name = std::str::from_utf8(&entry.path_bytes())
                    .map_err(archive_error)?
                    .to_string();
                let path = name.trim_end_matches('/');
                let allowed = matches!(
                    path,
                    ".PKGINFO"
                        | ".BUILDINFO"
                        | ".MTREE"
                        | "usr"
                        | "usr/bin"
                        | "usr/share"
                        | "usr/share/applications"
                        | "usr/share/licenses"
                        | "usr/share/orbitchat-rust"
                        | "usr/share/flint-chat"
                ) || matches!(
                    path,
                    "usr/bin/orbitchat-rust"
                        | "usr/bin/flint"
                        | "usr/bin/flint-update"
                        | "usr/bin/orbitchat-update"
                        | "usr/share/applications/orbitchat-rust.desktop"
                        | "usr/share/applications/flint.desktop"
                        | "usr/share/licenses/orbitchat-rust"
                        | "usr/share/licenses/flint-chat"
                        | "usr/share/orbitchat-rust/build-identity.json"
                        | "usr/share/flint-chat/build-identity.json"
                ) || path.starts_with("usr/share/licenses/orbitchat-rust/")
                    || path.starts_with("usr/share/licenses/flint-chat/")
                    || flint_icon_entry(path, kind.is_dir());
                if !allowed {
                    return Err(archive_error(
                        "Pacman package writes outside OrbitChat's owned paths",
                    ));
                }
                scanner.entry(
                    &name,
                    kind.is_dir(),
                    entry.size(),
                    entry.header().mode()? & 0o111 != 0,
                    &mut entry,
                )?;
            }
        }
    }
    if scanner.inventory.files.is_empty() {
        return Err(archive_error("Empty native package"));
    }
    Ok(scanner.inventory)
}
/// Parse every member and its checksum without extraction (no path-based unpack).
pub fn inspect<R: Read + Seek>(reader: R, distribution: Distribution) -> Result<Inventory> {
    scan(reader, distribution, None)
}
impl Staged {
    /// The candidate becomes usable only after all entries and both artifact
    /// hashes pass. An interrupted candidate is retained and cannot be reused.
    pub fn extract(&self) -> Result<Inventory> {
        let reader = self.open_verified_package()?;
        let candidate = fs::create_dir(&self.dir, "candidate")?;
        let inventory = scan(reader, self.distribution, Some(&candidate))?;
        fs::atomic_write(
            &self.dir,
            "inventory.json",
            &serde_json::to_vec(&inventory).map_err(archive_error)?,
        )?;
        fs::sync_dir(&candidate)?;
        Ok(inventory)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    // Build an archive whose Local File Header name differs from the Central
    // Directory name, the "zip cloaking" shape from GHSA-m665-v7pm-7grj.
    fn dual_header_zip(central: &str, local_prefix: &str) -> (Vec<u8>, String) {
        let local = format!(
            "{local_prefix}{}",
            "x".repeat(central.len().saturating_sub(local_prefix.len()))
        );
        assert_eq!(central.len(), local.len());
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file(
                central,
                zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Stored),
            )
            .unwrap();
        writer.write_all(b"payload").unwrap();
        let mut bytes = writer.finish().unwrap().into_inner();
        let header = bytes.windows(4).position(|w| w == b"PK\x03\x04").unwrap();
        let name_len = u16::from_le_bytes([bytes[header + 26], bytes[header + 27]]) as usize;
        assert_eq!(name_len, local.len());
        bytes[header + 30..header + 30 + name_len].copy_from_slice(local.as_bytes());
        (bytes, local)
    }

    #[test]
    fn extraction_writes_the_central_directory_name() {
        let temp = tempfile::tempdir().unwrap();
        let root = Dir::open_ambient_dir(temp.path(), cap_std::ambient_authority()).unwrap();
        let (bytes, local) = dual_header_zip("safe.txt", "evil");
        let inventory = scan(Cursor::new(bytes), Distribution::WindowsZip, Some(&root)).unwrap();
        assert_eq!(inventory.files[0].path, "safe.txt");
        assert_eq!(
            std::fs::read(temp.path().join("safe.txt")).unwrap(),
            b"payload".to_vec()
        );
        assert!(!temp.path().join(local).exists());
    }

    #[test]
    fn extraction_rejects_unsafe_central_directory_name() {
        let temp = tempfile::tempdir().unwrap();
        let root = Dir::open_ambient_dir(temp.path(), cap_std::ambient_authority()).unwrap();
        let (bytes, _) = dual_header_zip("../escape.txt", "benign");
        assert!(scan(Cursor::new(bytes), Distribution::WindowsZip, Some(&root)).is_err());
        assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 0);
    }
}
