//! Portable installation transaction. Directory swaps keep the previous install
//! intact; recovery never merges trees or recursively deletes operator files.
use crate::{
    Error, Result,
    archive::{self, Entry, Inventory},
    download::Staged,
    fs,
    manifest::{self, Distribution, Trust},
};
use cap_fs_ext::DirExt;
use cap_std::fs::Dir;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Write},
    path::{Path, PathBuf},
};
use uuid::Uuid;

const MARKER: &str = "native-install.json";

#[cfg(windows)]
fn copy_metadata_helper(installed: &Dir, worker: &Dir, marker: &InstallMarker) -> Result<()> {
    let helper_name =
        crate::layout::windows_names(|name| marker.files.iter().any(|f| f.path == name))[1];
    for file in [
        helper_name,
        "msvcp140.dll",
        "vcruntime140.dll",
        "vcruntime140_1.dll",
    ] {
        let Some(expected) = marker.files.iter().find(|entry| entry.path == file) else {
            if file == helper_name {
                return Err(Error::new("metadata", "Metadata helper is missing"));
            }
            // Statically linked packages do not ship the optional CRT DLLs.
            continue;
        };
        let mut input = installed.open_with(file, fs::options().read(true))?;
        let mut output = worker.open_with(file, fs::options().write(true).create_new(true))?;
        std::io::copy(&mut input, &mut output)?;
        output.sync_all()?;
        let (size, hash) = hash_file(worker, file)?;
        if size != expected.size || hash != expected.sha256 {
            return Err(Error::new("metadata", "Metadata helper dependency changed"));
        }
    }
    fs::sync_dir(worker)
}

#[cfg(all(test, windows))]
#[test]
fn metadata_worker_stages_statically_linked_helper() {
    let fixture = tempfile::tempdir().unwrap();
    let installed_path = fixture.path().join("runtime");
    let worker_path = fixture.path().join("worker");
    std::fs::create_dir(&installed_path).unwrap();
    std::fs::create_dir(&worker_path).unwrap();
    let helper = b"standalone signed inventory fixture";
    std::fs::write(installed_path.join("orbitchat-update.exe"), helper).unwrap();
    let installed = fs::open_root(&installed_path, false).unwrap();
    let worker = fs::open_root(&worker_path, false).unwrap();
    let marker = InstallMarker {
        schema: 1,
        name: "OrbitChat".into(),
        runtime: "Rust".into(),
        version: "0.2.31".parse().unwrap(),
        files: vec![Entry {
            path: "orbitchat-update.exe".into(),
            size: helper.len() as u64,
            sha256: format!("{:x}", Sha256::digest(helper)),
            executable: true,
        }],
    };

    copy_metadata_helper(&installed, &worker, &marker).unwrap();

    assert_eq!(
        std::fs::read(worker_path.join("orbitchat-update.exe")).unwrap(),
        helper
    );
    assert_eq!(std::fs::read_dir(worker_path).unwrap().count(), 1);
}

/// A bounded installer inspection. The caller must hold the same parent
/// `.orbitchat-install.lock` used by the updater for the entire lifecycle.
/// This API deliberately does not acquire it again.
pub struct ManagedInstallation {
    parent: Dir,
    dir: Dir,
    path: PathBuf,
    name: String,
    marker: InstallMarker,
    directories: BTreeMap<String, Dir>,
}
impl ManagedInstallation {
    pub fn path(&self) -> &Path {
        &self.path
    }
    pub fn version(&self) -> &semver::Version {
        &self.marker.version
    }
    pub fn files(&self) -> &[Entry] {
        &self.marker.files
    }

    /// Recheck the held runtime capability immediately before any mutation.
    pub fn revalidate(&self) -> Result<()> {
        let current = installer_marker(&self.dir)?.0;
        if current.version != self.marker.version
            || content(&Inventory {
                files: current.files,
                bytes: 0,
            }) != content(&Inventory {
                files: self.marker.files.clone(),
                bytes: 0,
            })
        {
            return Err(Error::new(
                "installation",
                "Installation changed after inspection",
            ));
        }
        Ok(())
    }

    /// Remove only the current marker's files and their empty parent directories.
    /// Never recursively remove a tree or touch an installation sibling/profile.
    pub fn remove_owned(mut self) -> Result<()> {
        self.revalidate()?;
        #[cfg(windows)]
        let delete_guards = self.delete_guards()?;
        self.revalidate()?;
        for entry in &self.marker.files {
            let (directory, name) = installer_parent(&entry.path);
            let dir = if directory.is_empty() {
                &self.dir
            } else {
                self.directories.get(directory).ok_or_else(|| {
                    Error::new("installation", "Missing owned directory capability")
                })?
            };
            fs::check_entry(dir, name, false)?;
            dir.remove_file(name)?;
        }
        fs::check_entry(&self.dir, MARKER, false)?;
        self.dir.remove_file(MARKER)?;
        #[cfg(windows)]
        drop(delete_guards);
        let mut paths: Vec<_> = self.directories.keys().cloned().collect();
        paths.sort_by_key(|path| std::cmp::Reverse(path.matches('/').count()));
        for path in paths {
            // Windows directory handles deny deletion until the child is closed.
            drop(self.directories.remove(&path));
            let (parent, name) = installer_parent(&path);
            let dir = if parent.is_empty() {
                &self.dir
            } else {
                &self.directories[parent]
            };
            fs::check_entry(dir, name, true)?;
            dir.remove_dir(name)?;
        }
        fs::sync_dir(&self.dir)?;
        drop(self.directories);
        drop(self.dir);
        fs::check_entry(&self.parent, &self.name, true)?;
        self.parent.remove_dir(&self.name)?;
        fs::sync_dir(&self.parent)
    }

    #[cfg(windows)]
    fn delete_guards(&self) -> Result<Vec<cap_std::fs::File>> {
        use cap_std::fs::OpenOptionsExt;
        let mut guards = Vec::with_capacity(self.marker.files.len() + 1);
        for path in self
            .marker
            .files
            .iter()
            .map(|file| file.path.as_str())
            .chain(std::iter::once(MARKER))
        {
            let (directory, name) = installer_parent(path);
            let dir = if directory.is_empty() {
                &self.dir
            } else {
                &self.directories[directory]
            };
            fs::check_entry(dir, name, false)?;
            // Ask for DELETE access to every file before removing any of them.
            // Share READ+DELETE, withholding WRITE through the removal phase.
            // A non-delete-shared locked payload therefore fails without partial
            // removal. Capability options still reject redirected leaf paths.
            let mut options = fs::options();
            options
                .read(true)
                .access_mode(0x80000000 | 0x00010000)
                .share_mode(5);
            guards.push(dir.open_with(name, &options).map_err(|error| {
                Error::new(
                    "busy",
                    format!(
                        "Owned runtime file cannot be removed; installation preserved: {error}"
                    ),
                )
            })?);
        }
        Ok(guards)
    }
}

/// Inspect an existing strictly managed installation or a fresh missing child.
/// Every ancestor must already exist and be a canonical no-follow directory.
/// No directories/files are created and no parent lock is acquired here.
pub fn inspect_install_destination(path: &Path) -> Result<Option<ManagedInstallation>> {
    if !path.is_absolute()
        || path.components().any(|component| {
            matches!(
                component,
                std::path::Component::CurDir | std::path::Component::ParentDir
            )
        })
    {
        return Err(Error::new(
            "unsafe-path",
            "Absolute canonical installation path required",
        ));
    }
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| Error::new("unsafe-path", "Missing installation directory name"))?;
    archive::safe_path(name)?;
    let parent = fs::open_root(
        path.parent()
            .ok_or_else(|| Error::new("unsafe-path", "Missing installation parent"))?,
        false,
    )?;
    match parent.symlink_metadata(name) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
        Ok(_) => fs::check_entry(&parent, name, true)?,
    }
    let dir = parent.open_dir_nofollow(name)?;
    let (marker, directories) = installer_marker(&dir)?;
    Ok(Some(ManagedInstallation {
        parent,
        dir,
        path: path.to_owned(),
        name: name.to_owned(),
        marker,
        directories,
    }))
}

fn installer_parent(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}

fn installer_marker(dir: &Dir) -> Result<(InstallMarker, BTreeMap<String, Dir>)> {
    let marker = marker_header(dir)?;
    let mut owned = BTreeSet::new();
    let mut seen = BTreeSet::new();
    for entry in &marker.files {
        archive::safe_path(&entry.path)?;
        if entry.path == MARKER
            || !seen.insert(entry.path.to_ascii_lowercase())
            || entry.size > 1024 * 1024 * 1024
            || entry.sha256.len() != 64
            || !entry.sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return Err(Error::new(
                "installation",
                "Invalid or duplicate owned file",
            ));
        }
        let parts: Vec<_> = entry.path.split('/').collect();
        if parts.len() > 64 {
            return Err(Error::new(
                "installation",
                "Installation depth exceeds limit",
            ));
        }
        for end in 1..parts.len() {
            owned.insert(parts[..end].join("/"));
        }
        if owned.len() > 20_000 {
            return Err(Error::new(
                "installation",
                "Installation directories exceed limit",
            ));
        }
    }
    let mut directories = BTreeMap::new();
    let mut scanned = 0;
    installer_directories(dir, "", &owned, &mut directories, &mut scanned)?;
    // Reuse the updater's current marker/hash check after bounding the namespace.
    let validated = self::marker(dir)?;
    if validated.version != marker.version
        || content(&Inventory {
            files: validated.files,
            bytes: 0,
        }) != content(&Inventory {
            files: marker.files.clone(),
            bytes: 0,
        })
    {
        return Err(Error::new(
            "installation",
            "Installation marker changed during inspection",
        ));
    }
    Ok((marker, directories))
}

fn installer_directories(
    dir: &Dir,
    prefix: &str,
    owned: &BTreeSet<String>,
    directories: &mut BTreeMap<String, Dir>,
    scanned: &mut usize,
) -> Result<()> {
    for entry in dir.entries()? {
        *scanned += 1;
        if *scanned > 40_001 {
            return Err(Error::new(
                "installation",
                "Installation namespace exceeds limit",
            ));
        }
        let name = entry?
            .file_name()
            .into_string()
            .map_err(|_| Error::new("installation", "Non-Unicode installation path"))?;
        let path = format!("{prefix}{name}");
        archive::safe_path(&path)?;
        let metadata = dir.symlink_metadata(&name)?;
        if fs::is_redirect(&metadata) || (!metadata.is_dir() && !metadata.is_file()) {
            return Err(Error::new(
                "unsafe-path",
                "Installation contains a link/reparse or special file",
            ));
        }
        if metadata.is_dir() {
            if !owned.contains(&path) {
                return Err(Error::new(
                    "installation",
                    "Installation contains an unowned directory",
                ));
            }
            let child = dir.open_dir_nofollow(&name)?;
            installer_directories(&child, &format!("{path}/"), owned, directories, scanned)?;
            directories.insert(path, child);
        } else {
            let opened = dir.open_with(&name, fs::options().read(true))?;
            let metadata = opened.metadata()?;
            #[cfg(any(windows, unix))]
            let unique = {
                use cap_fs_ext::MetadataExt;
                metadata.nlink() == 1
            };
            #[cfg(not(any(windows, unix)))]
            let unique = false;
            if fs::is_redirect(&metadata) || !metadata.is_file() || !unique {
                return Err(Error::new(
                    "unsafe-path",
                    "Installation file is linked or has no unique identity",
                ));
            }
        }
    }
    Ok(())
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstallMarker {
    pub schema: u32,
    pub name: String,
    pub runtime: String,
    pub version: semver::Version,
    pub files: Vec<Entry>,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    Prepared,
    MovingOld,
    Installing,
    Starting,
    Complete,
    RollingBack,
    RolledBack,
}
/// Sanitized, informational evidence of a prior rolled-back update. The signed
/// release identifies the attempted version; the local code/phase are diagnostic
/// metadata and never authorize installation, recovery or execution.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct FailureNotice {
    pub version: semver::Version,
    pub code: String,
    pub phase: Phase,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FailureRecord {
    schema: u32,
    code: String,
    phase: Phase,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Journal {
    schema: u32,
    install_name: String,
    previous_version: semver::Version,
    phase: Phase,
    previous: Inventory,
    #[serde(default)]
    startup_nonce: Option<Uuid>,
}
pub struct PortableTransaction {
    parent: Dir,
    dir: Dir,
    path: PathBuf,
    journal: Journal,
    new_inventory: Inventory,
    _lock: std::fs::File,
}

fn installation_lock(parent: &Dir, _name: &str) -> Result<std::fs::File> {
    // One physical parent lock also covers Windows case/short-name aliases.
    // Installations sharing a parent serialize conservatively.
    let file = parent
        .open_with(
            ".orbitchat-install.lock",
            fs::options().read(true).write(true).create(true),
        )?
        .into_std();
    file.try_lock()
        .map_err(|_| Error::new("busy", "Another native updater owns this installation"))?;
    Ok(file)
}

fn hash_file(dir: &Dir, name: &str) -> Result<(u64, String)> {
    fs::check_entry(dir, name, false)?;
    let mut file = dir.open_with(name, fs::options().read(true))?;
    let size = file.metadata()?.len();
    if size > 1024 * 1024 * 1024 {
        return Err(Error::new(
            "installation",
            "Installation file exceeds limit",
        ));
    }
    let mut hash = Sha256::new();
    let mut buffer = [0; 64 * 1024];
    let mut read = 0;
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        read += n as u64;
        if read > size {
            return Err(Error::new(
                "installation",
                "Installation changed during inspection",
            ));
        }
        hash.update(&buffer[..n]);
    }
    if read != size {
        return Err(Error::new("installation", "Installation is truncated"));
    }
    Ok((size, format!("{:x}", hash.finalize())))
}
fn tree(dir: &Dir, prefix: &str, inventory: &mut Inventory) -> Result<()> {
    for entry in dir.entries()? {
        let name = entry?
            .file_name()
            .into_string()
            .map_err(|_| Error::new("installation", "Non-Unicode installation path"))?;
        let path = format!("{prefix}{name}");
        archive::safe_path(&path)?;
        let meta = dir.symlink_metadata(&name)?;
        if fs::is_redirect(&meta) {
            return Err(Error::new(
                "unsafe-path",
                "Installation contains a link/reparse point",
            ));
        }
        if meta.is_dir() {
            tree(
                &dir.open_dir_nofollow(&name)?,
                &format!("{path}/"),
                inventory,
            )?;
        } else if meta.is_file() {
            let (size, sha256) = hash_file(dir, &name)?;
            inventory.bytes += size;
            if inventory.files.len() >= 20_000 || inventory.bytes > 8 * 1024 * 1024 * 1024 {
                return Err(Error::new("installation", "Installation exceeds limits"));
            }
            inventory.files.push(Entry {
                path,
                size,
                sha256,
                executable: false,
            });
        } else {
            return Err(Error::new("unsafe-path", "Installation has special files"));
        }
    }
    Ok(())
}
fn snapshot(dir: &Dir) -> Result<Inventory> {
    let mut result = Inventory {
        files: Vec::new(),
        bytes: 0,
    };
    tree(dir, "", &mut result)?;
    result.files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(result)
}
fn content(inventory: &Inventory) -> BTreeMap<&str, (u64, &str)> {
    inventory
        .files
        .iter()
        .map(|f| (f.path.as_str(), (f.size, f.sha256.as_str())))
        .collect()
}
fn matches(dir: &Dir, expected: &Inventory) -> Result<bool> {
    Ok(content(&snapshot(dir)?) == content(expected))
}
fn marker_header(dir: &Dir) -> Result<InstallMarker> {
    let bytes = fs::read_file(dir, MARKER, 8 * 1024 * 1024)?;
    let marker: InstallMarker =
        serde_json::from_slice(&bytes).map_err(|e| Error::new("installation", e.to_string()))?;
    if marker.schema != 1
        || marker.name != "OrbitChat"
        || marker.runtime != "Rust"
        || marker.files.len() > 20_000
    {
        return Err(Error::new("installation", "Unmanaged native installation"));
    }
    Ok(marker)
}
fn marker(dir: &Dir) -> Result<InstallMarker> {
    Ok(checked_snapshot(dir)?.0)
}

// Keep the exact inventory that passed marker validation. A second walk
// here could otherwise journal a different tree. Handoff still checks afresh.
fn checked_snapshot(dir: &Dir) -> Result<(InstallMarker, Inventory)> {
    let marker = marker_header(dir)?;
    let inventory = snapshot(dir)?;
    let expected = Inventory {
        files: marker.files.clone(),
        bytes: 0,
    };
    let mut actual = content(&inventory);
    actual.remove(MARKER);
    if actual != content(&expected)
        || expected.files.iter().any(|entry| entry.path == MARKER)
        || content(&expected).len() != expected.files.len()
    {
        return Err(Error::new(
            "installation",
            "Installation has changed or contains unowned files",
        ));
    }
    Ok((marker, inventory))
}
/// Used by controlled package builders/tests; installed clients only read markers.
pub fn write_marker(path: &Path, version: semver::Version) -> Result<()> {
    let dir = fs::open_root(path, false)?;
    if dir.symlink_metadata(MARKER).is_ok() {
        return Err(Error::new(
            "installation",
            "Installation marker already exists",
        ));
    }
    let files = snapshot(&dir)?.files;
    let marker = InstallMarker {
        schema: 1,
        name: "OrbitChat".into(),
        runtime: "Rust".into(),
        version,
        files,
    };
    fs::atomic_write(
        &dir,
        MARKER,
        &serde_json::to_vec(&marker).map_err(|e| Error::new("installation", e.to_string()))?,
    )
}
fn exists(dir: &Dir, name: &str) -> Result<bool> {
    match dir.symlink_metadata(name) {
        Ok(_) => {
            fs::check_entry(dir, name, true)?;
            Ok(true)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

impl PortableTransaction {
    /// Read only bounded, no-follow metadata for this installation's most recent
    /// rollback. Expired signed manifests remain valid historical evidence. No
    /// package is opened or hashed, and no installation lock/file is created.
    pub fn last_failure_for_install(
        install: &Path,
        trust: &Trust,
        running: &semver::Version,
    ) -> Result<Option<FailureNotice>> {
        let parent_path = install
            .parent()
            .ok_or_else(|| Error::new("journal", "Missing installation parent"))?;
        let name = install
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| Error::new("journal", "Missing installation name"))?;
        if archive::safe_path(name)?.components().count() != 1
            || name.starts_with(".orbitchat-update-")
        {
            return Err(Error::new("journal", "Invalid transaction target"));
        }
        let parent = fs::open_root(parent_path, false)?;
        let mut latest: Option<(std::time::SystemTime, FailureNotice)> = None;
        let mut scanned = 0;
        for entry in parent.entries()? {
            let Ok(entry) = entry else { continue };
            let component = entry.file_name();
            let Some(component) = component.to_str() else {
                continue;
            };
            if component
                .strip_prefix(".orbitchat-update-")
                .and_then(|id| Uuid::parse_str(id).ok())
                .is_none()
            {
                continue;
            }
            scanned += 1;
            if scanned > 256 {
                return Err(Error::new(
                    "journal",
                    "Too many transaction directories; evidence retained",
                ));
            }
            if fs::check_entry(&parent, component, true).is_err() {
                continue;
            }
            let Ok(dir) = parent.open_dir_nofollow(component) else {
                continue;
            };
            let Ok((modified, notice)) = Self::read_failure_notice(&dir, name, trust, running)
            else {
                continue;
            };
            if latest.as_ref().is_none_or(|(prior, _)| modified > *prior) {
                latest = Some((modified, notice));
            }
        }
        Ok(latest.map(|(_, notice)| notice))
    }

    fn read_failure_notice(
        dir: &Dir,
        install_name: &str,
        trust: &Trust,
        running: &semver::Version,
    ) -> Result<(std::time::SystemTime, FailureNotice)> {
        if fs::is_redirect(&dir.dir_metadata()?) {
            return Err(Error::new(
                "unsafe-path",
                "Redirected transaction directory",
            ));
        }
        let journal: Journal =
            serde_json::from_slice(&fs::read_file(dir, "journal.json", 8 * 1024 * 1024)?)
                .map_err(|_| Error::new("journal", "Invalid transaction journal"))?;
        if journal.schema != 1
            || journal.install_name != install_name
            || journal.previous_version != *running
            || journal.phase != Phase::RolledBack
        {
            return Err(Error::new(
                "journal",
                "Unrelated or nonterminal transaction",
            ));
        }
        fs::check_entry(dir, "failure.json", false)?;
        let file = dir.open_with("failure.json", fs::options().read(true))?;
        let metadata = file.metadata()?;
        if fs::is_redirect(&metadata) || !metadata.is_file() || metadata.len() > 4096 {
            return Err(Error::new("journal", "Invalid failure record"));
        }
        let modified = metadata.modified()?.into_std();
        let mut bytes = Vec::new();
        file.take(4097).read_to_end(&mut bytes)?;
        if bytes.len() > 4096 {
            return Err(Error::new("journal", "Failure record exceeds its limit"));
        }
        let failure: FailureRecord = serde_json::from_slice(&bytes)
            .map_err(|_| Error::new("journal", "Invalid failure record"))?;
        // Accept known machine codes only, never arbitrary messages or paths.
        if failure.schema != 1
            || failure.code.len() > 64
            || !matches!(
                failure.code.as_str(),
                "archive"
                    | "authority"
                    | "busy"
                    | "context"
                    | "distribution"
                    | "expired"
                    | "handoff"
                    | "installation"
                    | "invalid-schema"
                    | "invalid-signature"
                    | "io"
                    | "journal"
                    | "metadata"
                    | "platform"
                    | "process"
                    | "rollback"
                    | "startup"
                    | "timeout"
                    | "too-large"
                    | "unavailable"
                    | "unknown-key"
                    | "unsafe-path"
                    | "version"
            )
        {
            return Err(Error::new("journal", "Unknown failure code or schema"));
        }
        let bytes = fs::read_file(dir, "manifest.json", manifest::MAX_MANIFEST as u64)?;
        let envelope: serde_json::Value = serde_json::from_slice(&bytes)
            .map_err(|_| Error::new("journal", "Invalid historical manifest"))?;
        let published = envelope["payload"]["publishedAt"]
            .as_str()
            .ok_or_else(|| Error::new("journal", "Missing publication timestamp"))?
            .parse()
            .map_err(|_| Error::new("journal", "Invalid publication timestamp"))?;
        let release = manifest::verify(&bytes, trust, published)?;
        if !release
            .payload()
            .release_version
            .cmp_precedence(running)
            .is_gt()
            || !release
                .payload()
                .artifacts
                .contains_key(&Distribution::WindowsZip)
        {
            return Err(Error::new("journal", "Unrelated historical release"));
        }
        Ok((
            modified,
            FailureNotice {
                version: release.payload().release_version.clone(),
                code: failure.code,
                phase: failure.phase,
            },
        ))
    }

    pub fn interrupted_for_install(install: &Path, trust: &Trust) -> Result<Option<PathBuf>> {
        let parent_path = install
            .parent()
            .ok_or_else(|| Error::new("journal", "Missing installation parent"))?;
        let name = install
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| Error::new("journal", "Missing installation name"))?;
        let parent = fs::open_root(parent_path, false)?;
        let mut found = None;
        let mut scanned = 0;
        for entry in parent.entries()? {
            let entry = entry?;
            let component = entry.file_name();
            let Some(component) = component.to_str() else {
                continue;
            };
            if component
                .strip_prefix(".orbitchat-update-")
                .and_then(|s| Uuid::parse_str(s).ok())
                .is_none()
            {
                continue;
            }
            scanned += 1;
            if scanned > 256 {
                return Err(Error::new(
                    "journal",
                    "Too many transaction directories; evidence retained",
                ));
            }
            if fs::check_entry(&parent, component, true).is_err() {
                continue;
            }
            let dir = parent.open_dir_nofollow(component)?;
            let journal = fs::read_file(&dir, "journal.json", 8 * 1024 * 1024)
                .ok()
                .and_then(|b| serde_json::from_slice::<Journal>(&b).ok());
            if journal.as_ref().is_none_or(|j| {
                j.install_name != name || matches!(j.phase, Phase::Complete | Phase::RolledBack)
            }) {
                continue;
            }
            // Preparing an update does not authorize a restart. Until an apply
            // helper acknowledges the handoff, Later leaves this stage idle.
            // Only a genuinely missing marker is idle; other inspection errors
            // retain the existing recovery/validation path.
            if journal.as_ref().is_some_and(|j| j.phase == Phase::Prepared)
                && matches!(
                    dir.symlink_metadata("helper-ready.json"),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound
                )
            {
                continue;
            }
            let path = parent_path.join(component);
            let transaction = match Self::open(&path, trust) {
                Ok(transaction) => transaction,
                Err(error) if error.code == "busy" => return Err(error),
                Err(_) => continue,
            };
            if found.replace(path).is_some() {
                return Err(Error::new(
                    "journal",
                    "Multiple interrupted installations; preserved for operator recovery",
                ));
            }
            drop(transaction);
        }
        Ok(found)
    }
    /// Recover only nonterminal UUID journals naming this one installation.
    /// Terminal history is evidence, not work: its archive need not still exist.
    /// Malformed, untrusted and operator directories are preserved; contention
    /// during recovery or current-install metadata reconciliation is fatal.
    pub fn recover_for_install(install: &Path, trust: &Trust) -> Result<Vec<(PathBuf, Phase)>> {
        let parent_path = install
            .parent()
            .ok_or_else(|| Error::new("journal", "Missing installation parent"))?;
        let install_name = install
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| Error::new("journal", "Missing installation name"))?;
        archive::safe_path(install_name)?;
        if install_name.starts_with(".orbitchat-update-") {
            return Err(Error::new("journal", "Invalid transaction target"));
        }
        let parent = fs::open_root(parent_path, false)?;
        let mut report = Vec::new();
        let mut scanned = 0;
        #[cfg(windows)]
        let mut terminal_history = false;
        for entry in parent.entries()? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            let Some(id) = name.strip_prefix(".orbitchat-update-") else {
                continue;
            };
            if Uuid::parse_str(id).is_err() {
                continue;
            }
            scanned += 1;
            if scanned > 256 {
                return Err(Error::new(
                    "journal",
                    "Too many transaction directories; all evidence retained",
                ));
            }
            if fs::check_entry(&parent, name, true).is_err() {
                continue;
            }
            let dir = parent.open_dir_nofollow(name)?;
            let journal = fs::read_file(&dir, "journal.json", 8 * 1024 * 1024)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Journal>(&bytes).ok());
            let Some(journal) = journal.filter(|j| j.schema == 1 && j.install_name == install_name)
            else {
                continue;
            };
            if matches!(journal.phase, Phase::Complete | Phase::RolledBack) {
                // This hint authorizes no tree changes or execution. In
                // particular, never derive the installed version from it.
                #[cfg(windows)]
                {
                    terminal_history = true;
                }
                continue;
            }
            let path = parent_path.join(name);
            let mut transaction = match Self::open(&path, trust) {
                Ok(t) => t,
                Err(error) if error.code == "busy" => return Err(error),
                Err(_) => continue,
            };
            let phase = transaction.recover()?;
            report.push((path, phase));
        }
        #[cfg(windows)]
        if terminal_history && report.is_empty() {
            // Completion can precede a crash during DisplayVersion sync. Repair
            // that once from the current fully inspected runtime, under the
            // same lock, without reopening or rewriting historical evidence.
            // A recovered pending transaction already performed this step.
            let _lock = installation_lock(&parent, install_name)?;
            if crate::windows_metadata::sync_display_version(install).is_err() {
                eprintln!(
                    "Installation metadata reconciliation rejected; runtime and history retained"
                );
            }
        }
        Ok(report)
    }
    /// Keep the verified package open across recovery and preparation. On
    /// Windows this handle denies writers and deletion until the copy is done.
    pub fn prepare_from_store(
        store: &crate::store::Store,
        id: Uuid,
        install: &Path,
        trust: &Trust,
    ) -> Result<Self> {
        let (staged, source) = store.staged_inner(id, trust, chrono::Utc::now(), true)?;
        Self::recover_for_install(install, trust)?;
        Self::prepare_open(&staged, source, install, trust)
    }

    pub fn prepare(staged: &Staged, install: &Path, trust: &Trust) -> Result<Self> {
        Self::prepare_open(staged, staged.open_verified_package()?, install, trust)
    }

    fn prepare_open(
        staged: &Staged,
        mut source: std::fs::File,
        install: &Path,
        trust: &Trust,
    ) -> Result<Self> {
        if staged.distribution != Distribution::WindowsZip {
            return Err(Error::new(
                "distribution",
                "Portable transaction requires a Windows ZIP",
            ));
        }
        let release = manifest::verify(staged.release.envelope(), trust, chrono::Utc::now())?;
        let install_dir = fs::open_root(install, false)?;
        let (previous_marker, previous) = checked_snapshot(&install_dir)?;
        if manifest::availability(&previous_marker.version, &release)
            != manifest::Availability::Available
        {
            return Err(Error::new(
                "unavailable",
                "Installation is not eligible for this update",
            ));
        }
        drop(install_dir);
        let parent_path = install
            .parent()
            .ok_or_else(|| Error::new("installation", "Installation parent required"))?;
        let parent = fs::open_root(parent_path, false)?;
        let install_name = install
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| Error::new("installation", "Installation basename required"))?
            .to_string();
        archive::safe_path(&install_name)?;
        let lock = installation_lock(&parent, &install_name)?;
        let name = format!(".orbitchat-update-{}", Uuid::new_v4());
        let dir = fs::create_dir(&parent, &name)?;
        fs::atomic_write(&dir, "manifest.json", release.envelope())?;
        let mut target = dir
            .open_with(
                "package",
                fs::options().read(true).write(true).create_new(true),
            )?
            .into_std();
        std::io::copy(&mut source, &mut target)?;
        target.flush()?;
        target.sync_all()?;
        crate::download::check_hashes(
            &mut target,
            &release.payload().artifacts[&Distribution::WindowsZip],
        )?;
        let candidate = fs::create_dir(&dir, "new")?;
        let new_inventory = archive::scan(target, Distribution::WindowsZip, Some(&candidate))?;
        let candidate_marker = marker(&candidate)?;
        let has = |name: &str| new_inventory.files.iter().any(|f| f.path == name);
        if candidate_marker.version != release.payload().release_version
            || !crate::layout::windows_names(has).into_iter().all(has)
        {
            return Err(Error::new(
                "installation",
                "Native package identity/version is invalid",
            ));
        }
        let transaction = Self {
            parent,
            dir,
            path: parent_path.join(name),
            journal: Journal {
                schema: 1,
                install_name,
                previous_version: previous_marker.version,
                phase: Phase::Prepared,
                previous,
                startup_nonce: None,
            },
            new_inventory,
            _lock: lock,
        };
        transaction.save()?;
        Ok(transaction)
    }
    fn save(&self) -> Result<()> {
        fs::atomic_write(
            &self.dir,
            "journal.json",
            &serde_json::to_vec(&self.journal).map_err(|e| Error::new("journal", e.to_string()))?,
        )
    }
    fn phase(&mut self, phase: Phase) -> Result<()> {
        self.journal.phase = phase;
        self.save()
    }
    pub fn path(&self) -> &Path {
        &self.path
    }
    pub fn release_version(&self, trust: &Trust) -> Result<semver::Version> {
        Ok(manifest::verify(
            &fs::read_file(&self.dir, "manifest.json", manifest::MAX_MANIFEST as u64)?,
            trust,
            chrono::Utc::now(),
        )?
        .payload()
        .release_version
        .clone())
    }
    /// Copy the already-installed independent helper plus its bounded CRT set,
    /// outside both directories being swapped. Every copy matches the recorded
    /// previous installation; helper launch cannot depend on a renamed DLL.
    pub fn stage_helper(&self) -> Result<PathBuf> {
        let installed = self.parent.open_dir_nofollow(&self.journal.install_name)?;
        let helper_name = crate::layout::windows_names(|name| {
            self.journal.previous.files.iter().any(|f| f.path == name)
        })[1];
        for name in [
            helper_name,
            "vcruntime140.dll",
            "vcruntime140_1.dll",
            "msvcp140.dll",
        ] {
            let Some(expected) = self
                .journal
                .previous
                .files
                .iter()
                .find(|entry| entry.path == name)
            else {
                if name == helper_name {
                    return Err(Error::new("handoff", "Native helper is missing"));
                }
                continue;
            };
            let (size, hash) = hash_file(&installed, name)?;
            if size != expected.size || hash != expected.sha256 {
                return Err(Error::new("handoff", "Installed helper dependency changed"));
            }
            let mut source = installed.open_with(name, fs::options().read(true))?;
            let mut output = self
                .dir
                .open_with(name, fs::options().write(true).create_new(true))?;
            std::io::copy(&mut source, &mut output)?;
            output.sync_all()?;
            let (size, hash) = hash_file(&self.dir, name)?;
            if size != expected.size || hash != expected.sha256 {
                return Err(Error::new("handoff", "Copied helper dependency changed"));
            }
        }
        fs::sync_dir(&self.dir)?;
        Ok(self.path.join(helper_name))
    }
    pub fn stage_recovery_helper(&self) -> Result<PathBuf> {
        let installed = self.parent.open_dir_nofollow(&self.journal.install_name)?;
        let (current, actual) = checked_snapshot(&installed)?;
        let files = content(&actual);
        if files != content(&self.journal.previous) && files != content(&self.new_inventory) {
            return Err(Error::new(
                "recovery",
                "Unrecognized installed contents; all trees preserved",
            ));
        }
        let name = format!(".recovery-{}", Uuid::new_v4());
        let dir = fs::create_dir(&self.dir, &name)?;
        let helper_name =
            crate::layout::windows_names(|name| current.files.iter().any(|f| f.path == name))[1];
        for file in [
            helper_name,
            "vcruntime140.dll",
            "vcruntime140_1.dll",
            "msvcp140.dll",
        ] {
            let Some(expected) = current.files.iter().find(|f| f.path == file) else {
                if file == helper_name {
                    return Err(Error::new("recovery", "Installed recovery helper missing"));
                }
                continue;
            };
            let mut source = installed.open_with(file, fs::options().read(true))?;
            let mut output = dir.open_with(file, fs::options().write(true).create_new(true))?;
            std::io::copy(&mut source, &mut output)?;
            output.sync_all()?;
            let (size, hash) = hash_file(&dir, file)?;
            if size != expected.size || hash != expected.sha256 {
                return Err(Error::new(
                    "recovery",
                    "Recovery helper changed during copying",
                ));
            }
        }
        fs::sync_dir(&dir)?;
        Ok(self.path.join(name).join(helper_name))
    }
    pub fn install_path(&self) -> PathBuf {
        self.path.parent().unwrap().join(&self.journal.install_name)
    }
    pub fn state(&self) -> Phase {
        self.journal.phase
    }
    pub fn startup_nonce(&self) -> Result<Uuid> {
        self.journal
            .startup_nonce
            .ok_or_else(|| Error::new("startup", "Transaction has no startup challenge"))
    }
    pub fn startup_nonce_at(path: &Path) -> Result<Uuid> {
        let dir = fs::open_root(path, false)?;
        let journal: Journal =
            serde_json::from_slice(&fs::read_file(&dir, "journal.json", 8 * 1024 * 1024)?)
                .map_err(|_| Error::new("startup", "Invalid startup transaction"))?;
        if journal.phase != Phase::Starting {
            return Err(Error::new("startup", "Transaction is not starting"));
        }
        journal
            .startup_nonce
            .ok_or_else(|| Error::new("startup", "Missing startup challenge"))
    }
    pub fn startup_ready_at(
        path: &Path,
        pid: u32,
        version: &semver::Version,
        identity: &str,
    ) -> Result<bool> {
        let dir = fs::open_root(path, false)?;
        match dir.symlink_metadata("startup-ready.json") {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e.into()),
            Ok(_) => {
                let value: serde_json::Value =
                    serde_json::from_slice(&fs::read_file(&dir, "startup-ready.json", 4096)?)
                        .map_err(|_| Error::new("startup", "Invalid startup acknowledgment"))?;
                Ok(value["schema"] == 1
                    && value["pid"] == pid
                    && value["nonce"] == Self::startup_nonce_at(path)?.to_string()
                    && value["version"] == version.to_string()
                    && value["update_trust_identity"] == identity)
            }
        }
    }
    pub fn startup_ready(&self, pid: u32, identity: &str) -> Result<bool> {
        match self.dir.symlink_metadata("startup-ready.json") {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e.into()),
            Ok(_) => {
                let value: serde_json::Value =
                    serde_json::from_slice(&fs::read_file(&self.dir, "startup-ready.json", 4096)?)
                        .map_err(|_| Error::new("startup", "Invalid startup acknowledgment"))?;
                Ok(value["schema"] == 1
                    && value["pid"] == pid
                    && value["nonce"] == self.startup_nonce()?.to_string()
                    && value["version"]
                        == marker(&self.parent.open_dir_nofollow(&self.journal.install_name)?)?
                            .version
                            .to_string()
                    && value["update_trust_identity"] == identity)
            }
        }
    }
    /// The child cannot acquire the installation lock held by its helper. It may
    /// only acknowledge the exact challenge after acquiring its profile and UI.
    pub fn acknowledge_startup(
        path: &Path,
        nonce: Uuid,
        version: &str,
        identity: &str,
    ) -> Result<()> {
        let dir = fs::open_root(path, false)?;
        let journal: Journal =
            serde_json::from_slice(&fs::read_file(&dir, "journal.json", 8 * 1024 * 1024)?)
                .map_err(|_| Error::new("startup", "Invalid startup transaction"))?;
        let target = path
            .parent()
            .ok_or_else(|| Error::new("startup", "Missing startup parent"))?
            .join(&journal.install_name);
        let component = archive::safe_path(&journal.install_name)?;
        if component.components().count() != 1
            || journal.phase != Phase::Starting
            || journal.startup_nonce != Some(nonce)
            || std::env::current_exe()?.parent() != Some(target.as_path())
            || marker(&fs::open_root(&target, false)?)?.version.to_string() != version
        {
            return Err(Error::new(
                "startup",
                "Startup acknowledgment does not belong to this installed process",
            ));
        }
        fs::atomic_write(&dir, "startup-ready.json", &serde_json::to_vec(&serde_json::json!({
            "schema":1,"pid":std::process::id(),"nonce":nonce,"version":version,"update_trust_identity":identity
        })).map_err(|e| Error::new("startup", e.to_string()))?)?;
        #[cfg(windows)]
        {
            // Confirm startup synchronously. Optional metadata repair includes
            // OS signature checks and must not block the first UI event.
            let path = path.to_owned();
            let worker = std::thread::Builder::new().spawn(move || {
                if let Err(error) = Self::launch_metadata_worker(&path, &target, &dir) {
                    let _ = fs::atomic_write(
                        &dir,
                        "metadata-sync.json",
                        &serde_json::to_vec(
                            &serde_json::json!({"status":"worker-not-started","code":error.code}),
                        )
                        .unwrap(),
                    );
                }
            });
            if worker.is_err() {
                eprintln!("Could not start installation metadata reconciliation");
            }
        }
        Ok(())
    }
    #[cfg(windows)]
    fn launch_metadata_worker(path: &Path, target: &Path, transaction: &Dir) -> Result<()> {
        use std::os::windows::process::CommandExt;
        crate::authority::verify_windows_package(target)?;
        let installed = fs::open_root(target, false)?;
        let marker = marker(&installed)?;
        let name = format!("metadata-helper-{}", Uuid::new_v4());
        let worker = fs::create_dir(transaction, &name)?;
        copy_metadata_helper(&installed, &worker, &marker)?;
        let result = worker
            .open_with("result.json", fs::options().write(true).create_new(true))?
            .into_std();
        let error = worker
            .open_with("error.json", fs::options().write(true).create_new(true))?
            .into_std();
        let helper =
            crate::layout::windows_names(|file| marker.files.iter().any(|f| f.path == file))[1];
        let child = std::process::Command::new(path.join(name).join(helper))
            .arg("metadata-windows")
            .arg(path)
            .creation_flags(0x08000000)
            .stdin(std::process::Stdio::null())
            .stdout(result)
            .stderr(error)
            .spawn()?;
        fs::atomic_write(
            transaction,
            "metadata-worker.json",
            &serde_json::to_vec(&serde_json::json!({"pid":child.id(),"version":marker.version}))
                .unwrap(),
        )?;
        Ok(())
    }
    /// Metadata-only worker survives a legacy helper's candidate fixture exit.
    /// It takes the same installation lock, then reconciles only a terminal journal.
    pub fn reconcile_terminal_metadata(path: &Path, trust: &Trust) -> Result<bool> {
        let transaction = Self::open(path, trust)?;
        if !matches!(
            transaction.journal.phase,
            Phase::Complete | Phase::RolledBack
        ) {
            return Ok(false);
        }
        transaction.reconcile_metadata();
        Ok(true)
    }
    pub fn acknowledge_helper(&self, pid: u32) -> Result<()> {
        fs::atomic_write(
            &self.dir,
            "helper-ready.json",
            &serde_json::to_vec(&serde_json::json!({"schema":1,"pid":pid}))
                .map_err(|e| Error::new("handoff", e.to_string()))?,
        )
    }
    pub fn helper_ready(&self, pid: u32) -> Result<bool> {
        Self::helper_ready_in(&self.dir, pid)
    }
    /// The coordinator calls this only after its gated child has been stopped
    /// and waited. Never clear another helper's receipt or mutate the journal.
    pub fn clear_helper_ready(&self, pid: u32) -> Result<()> {
        if self.journal.phase != Phase::Prepared {
            return Err(Error::new(
                "handoff",
                "Cannot disarm an applied transaction",
            ));
        }
        if self.helper_ready(pid)? {
            self.dir.remove_file("helper-ready.json")?;
            fs::sync_dir(&self.dir)?;
        }
        Ok(())
    }
    pub fn helper_ready_at(path: &Path, pid: u32) -> Result<bool> {
        Self::helper_ready_in(&fs::open_root(path, false)?, pid)
    }
    fn helper_ready_in(dir: &Dir, pid: u32) -> Result<bool> {
        match dir.symlink_metadata("helper-ready.json") {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e.into()),
            Ok(_) => {
                let value: serde_json::Value =
                    serde_json::from_slice(&fs::read_file(dir, "helper-ready.json", 1024)?)
                        .map_err(|e| Error::new("handoff", e.to_string()))?;
                Ok(value["schema"] == 1 && value["pid"] == pid)
            }
        }
    }
    /// Reopen only our UUID transaction namespace. Recovery can restore the old
    /// installation after metadata expires; installing still rechecks freshness.
    pub fn open(path: &Path, trust: &Trust) -> Result<Self> {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_prefix(".orbitchat-update-"))
            .ok_or_else(|| Error::new("journal", "Invalid transaction directory"))?;
        Uuid::parse_str(name)
            .map_err(|_| Error::new("journal", "Invalid transaction identifier"))?;
        let dir = fs::open_root(path, false)?;
        let parent = fs::open_root(
            path.parent()
                .ok_or_else(|| Error::new("journal", "Missing transaction parent"))?,
            false,
        )?;
        let journal: Journal =
            serde_json::from_slice(&fs::read_file(&dir, "journal.json", 8 * 1024 * 1024)?)
                .map_err(|e| Error::new("journal", e.to_string()))?;
        let component = archive::safe_path(&journal.install_name)?;
        if journal.schema != 1
            || component.components().count() != 1
            || journal.install_name.starts_with(".orbitchat-update-")
        {
            return Err(Error::new("journal", "Invalid transaction target"));
        }
        let lock = installation_lock(&parent, &journal.install_name)?;
        let bytes = fs::read_file(&dir, "manifest.json", manifest::MAX_MANIFEST as u64)?;
        let value: serde_json::Value =
            serde_json::from_slice(&bytes).map_err(|e| Error::new("journal", e.to_string()))?;
        let published = value["payload"]["publishedAt"]
            .as_str()
            .ok_or_else(|| Error::new("journal", "Missing publication timestamp"))?
            .parse()
            .map_err(|_| Error::new("journal", "Invalid publication timestamp"))?;
        let release = manifest::verify(&bytes, trust, published)?;
        let artifact = release
            .payload()
            .artifacts
            .get(&Distribution::WindowsZip)
            .ok_or_else(|| Error::new("distribution", "Missing Windows artifact"))?;
        let mut package = dir
            .open_with("package", fs::options().read(true))?
            .into_std();
        crate::download::check_hashes(&mut package, artifact)?;
        let new_inventory = archive::inspect(package, Distribution::WindowsZip)?;
        Ok(Self {
            parent,
            dir,
            path: path.into(),
            journal,
            new_inventory,
            _lock: lock,
        })
    }
    pub fn apply(
        &mut self,
        trust: &Trust,
        store: &crate::store::Store,
        mut health: impl FnMut(&Path) -> Result<()>,
    ) -> Result<Phase> {
        if self.journal.phase != Phase::Prepared {
            return Err(Error::new(
                "journal",
                "Recover the interrupted transaction before retrying",
            ));
        }
        let release = manifest::verify(
            &fs::read_file(&self.dir, "manifest.json", manifest::MAX_MANIFEST as u64)?,
            trust,
            chrono::Utc::now(),
        )?;
        let current = self.parent.open_dir_nofollow(&self.journal.install_name)?;
        let (current_marker, current_inventory) = checked_snapshot(&current)?;
        if store.observe(&current_marker.version, &release)? != manifest::Availability::Available {
            return Err(Error::new("unavailable", "Update is no longer eligible"));
        }
        if content(&current_inventory) != content(&self.journal.previous)
            || !matches(&self.dir.open_dir_nofollow("new")?, &self.new_inventory)?
        {
            return Err(Error::new(
                "installation",
                "Installation changed before handoff",
            ));
        }
        drop(current);
        self.phase(Phase::MovingOld)?;
        if let Err(error) = self
            .parent
            .rename(&self.journal.install_name, &self.dir, "old")
        {
            self.record_failure(&Error::from(error))?;
            return self.recover();
        }
        fs::sync_dir(&self.parent)?;
        fs::sync_dir(&self.dir)?;
        self.phase(Phase::Installing)?;
        if let Err(error) = self
            .dir
            .rename("new", &self.parent, &self.journal.install_name)
        {
            self.record_failure(&Error::from(error))?;
            return self.recover();
        }
        fs::sync_dir(&self.parent)?;
        fs::sync_dir(&self.dir)?;
        self.journal.startup_nonce = Some(Uuid::new_v4());
        self.phase(Phase::Starting)?;
        if let Err(error) = health(&self.install_path()) {
            self.record_failure(&error)?;
            return self.recover();
        }
        self.phase(Phase::Complete)?;
        self.reconcile_metadata();
        Ok(Phase::Complete)
    }
    pub fn record_failure(&self, error: &Error) -> Result<()> {
        fs::atomic_write(
            &self.dir,
            "failure.json",
            &serde_json::to_vec(
                &serde_json::json!({"schema":1,"code":error.code,"phase":self.journal.phase}),
            )
            .map_err(|e| Error::new("journal", e.to_string()))?,
        )
    }
    pub fn record_fixture_exit_at(
        path: &Path,
        pid: u32,
        version: &semver::Version,
        code: Option<i32>,
    ) -> Result<()> {
        let dir = fs::open_root(path, false)?;
        fs::atomic_write(&dir,"startup-exit.json",&serde_json::to_vec(&serde_json::json!({"schema":1,"pid":pid,"version":version,"exit_code":code,"fixture_trust":true,"production_signature":false})).map_err(|e|Error::new("startup",e.to_string()))?)
    }
    pub fn recover(&mut self) -> Result<Phase> {
        if matches!(self.journal.phase, Phase::Complete | Phase::RolledBack) {
            self.reconcile_metadata();
            return Ok(self.journal.phase);
        }
        self.phase(Phase::RollingBack)?;
        let old = exists(&self.dir, "old")?;
        let target = exists(&self.parent, &self.journal.install_name)?;
        if old {
            if !matches(&self.dir.open_dir_nofollow("old")?, &self.journal.previous)? {
                return Err(Error::new(
                    "rollback",
                    "Previous installation changed; preserved for operator recovery",
                ));
            }
            if target {
                if !matches(
                    &self.parent.open_dir_nofollow(&self.journal.install_name)?,
                    &self.new_inventory,
                )? {
                    return Err(Error::new(
                        "rollback",
                        "Unexpected target contents; both trees preserved",
                    ));
                }
                self.parent
                    .rename(&self.journal.install_name, &self.dir, "failed")?;
            }
            self.dir
                .rename("old", &self.parent, &self.journal.install_name)?;
        } else if !target
            || !matches(
                &self.parent.open_dir_nofollow(&self.journal.install_name)?,
                &self.journal.previous,
            )?
        {
            return Err(Error::new(
                "rollback",
                "Previous installation unavailable; no files removed",
            ));
        }
        fs::sync_dir(&self.parent)?;
        fs::sync_dir(&self.dir)?;
        self.phase(Phase::RolledBack)?;
        self.reconcile_metadata();
        Ok(Phase::RolledBack)
    }
    fn reconcile_metadata(&self) {
        #[cfg(windows)]
        {
            // A metadata-only rejection must not roll back a confirmed running candidate.
            let result = match crate::windows_metadata::sync_display_version(&self.install_path()) {
                Ok(true) => serde_json::json!({"status":"updated","phase":self.journal.phase}),
                Ok(false) => {
                    serde_json::json!({"status":"portable-no-registration","phase":self.journal.phase})
                }
                Err(error) => {
                    serde_json::json!({"status":"rejected","code":error.code,"phase":self.journal.phase})
                }
            };
            if fs::atomic_write(
                &self.dir,
                "metadata-sync.json",
                &serde_json::to_vec(&result).unwrap(),
            )
            .is_err()
            {
                eprintln!(
                    "Installation metadata result could not be persisted; runtime state retained"
                );
            }
        }
    }
}
