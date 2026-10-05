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
    collections::BTreeMap,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use uuid::Uuid;

const MARKER: &str = "native-install.json";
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
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Journal {
    schema: u32,
    install_name: String,
    previous_version: semver::Version,
    phase: Phase,
    previous: Inventory,
}
pub struct PortableTransaction {
    parent: Dir,
    dir: Dir,
    path: PathBuf,
    journal: Journal,
    new_inventory: Inventory,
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
fn marker(dir: &Dir) -> Result<InstallMarker> {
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
    let actual = snapshot(dir)?;
    let expected = Inventory {
        files: marker.files.clone(),
        bytes: 0,
    };
    let mut actual = content(&actual);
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
    Ok(marker)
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
    pub fn prepare(staged: &Staged, install: &Path, trust: &Trust) -> Result<Self> {
        if staged.distribution != Distribution::WindowsZip {
            return Err(Error::new(
                "distribution",
                "Portable transaction requires a Windows ZIP",
            ));
        }
        let release = manifest::verify(staged.release.envelope(), trust, chrono::Utc::now())?;
        let install_dir = fs::open_root(install, false)?;
        let previous_marker = marker(&install_dir)?;
        if manifest::availability(&previous_marker.version, &release)
            != manifest::Availability::Available
        {
            return Err(Error::new(
                "unavailable",
                "Installation is not eligible for this update",
            ));
        }
        let previous = snapshot(&install_dir)?;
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
        let name = format!(".orbitchat-update-{}", Uuid::new_v4());
        let dir = fs::create_dir(&parent, &name)?;
        fs::atomic_write(&dir, "manifest.json", release.envelope())?;
        let mut source = staged.open_verified_package()?;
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
        if candidate_marker.version != release.payload().release_version
            || !new_inventory
                .files
                .iter()
                .any(|f| f.path == "orbitchat.exe")
            || !new_inventory
                .files
                .iter()
                .any(|f| f.path == "orbitchat-update.exe")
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
            },
            new_inventory,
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
        for name in [
            "orbitchat-update.exe",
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
                if name == "orbitchat-update.exe" {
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
        Ok(self.path.join("orbitchat-update.exe"))
    }
    pub fn install_path(&self) -> PathBuf {
        self.path.parent().unwrap().join(&self.journal.install_name)
    }
    pub fn state(&self) -> Phase {
        self.journal.phase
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
        match self.dir.symlink_metadata("helper-ready.json") {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e.into()),
            Ok(_) => {
                let value: serde_json::Value =
                    serde_json::from_slice(&fs::read_file(&self.dir, "helper-ready.json", 1024)?)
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
        let current_marker = marker(&current)?;
        if store.observe(&current_marker.version, &release)? != manifest::Availability::Available {
            return Err(Error::new("unavailable", "Update is no longer eligible"));
        }
        if !matches(&current, &self.journal.previous)?
            || !matches(&self.dir.open_dir_nofollow("new")?, &self.new_inventory)?
        {
            return Err(Error::new(
                "installation",
                "Installation changed before handoff",
            ));
        }
        drop(current);
        self.phase(Phase::MovingOld)?;
        self.parent
            .rename(&self.journal.install_name, &self.dir, "old")?;
        fs::sync_dir(&self.parent)?;
        fs::sync_dir(&self.dir)?;
        self.phase(Phase::Installing)?;
        if let Err(error) = self
            .dir
            .rename("new", &self.parent, &self.journal.install_name)
        {
            self.recover()?;
            return Err(error.into());
        }
        fs::sync_dir(&self.parent)?;
        fs::sync_dir(&self.dir)?;
        self.phase(Phase::Starting)?;
        if health(&self.install_path()).is_err() {
            return self.recover();
        }
        self.phase(Phase::Complete)?;
        Ok(Phase::Complete)
    }
    pub fn recover(&mut self) -> Result<Phase> {
        if matches!(self.journal.phase, Phase::Complete | Phase::RolledBack) {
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
        Ok(Phase::RolledBack)
    }
}
