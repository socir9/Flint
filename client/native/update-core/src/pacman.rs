//! Root-owned, signed package handoff. pacman retains dependency/signature/lock
//! policy; this module never deletes its lock or writes installed files directly.
use crate::{
    Error, Result, archive,
    download::{self, Staged},
    fs,
    manifest::{self, Availability, Distribution, Trust, VerifiedRelease},
};
use cap_std::fs::{Dir, MetadataExt};
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
use uuid::Uuid;

pub trait Manager {
    fn installed(&mut self) -> Result<semver::Version>;
    fn install(&mut self, package: &Path) -> Result<()>;
    fn health(&mut self, version: &semver::Version) -> Result<()>;
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    Prepared,
    Installing,
    Checking,
    Complete,
    RollingBack,
    RolledBack,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Journal {
    schema: u32,
    previous: semver::Version,
    next: semver::Version,
    phase: Phase,
}
pub struct Transaction {
    dir: Dir,
    path: PathBuf,
    journal: Journal,
    _lock: std::fs::File,
}
fn manager_lock(root: &Dir) -> Result<std::fs::File> {
    let file = root
        .open_with(
            "manager.lock",
            fs::options().read(true).write(true).create(true),
        )?
        .into_std();
    file.try_lock()
        .map_err(|_| Error::new("busy", "Another native pacman transaction is active"))?;
    Ok(file)
}
fn package_version(file: &mut std::fs::File, release: &VerifiedRelease) -> Result<()> {
    file.seek(SeekFrom::Start(0))?;
    let inventory = archive::inspect(&mut *file, Distribution::LinuxPacman)?;
    for required in [
        ".PKGINFO",
        "usr/bin/orbitchat-rust",
        "usr/bin/orbitchat-update",
    ] {
        if !inventory.files.iter().any(|file| file.path == required) {
            return Err(Error::new("package", "Incomplete native pacman package"));
        }
    }
    file.seek(SeekFrom::Start(0))?;
    let mut archive = tar::Archive::new(zstd::stream::read::Decoder::new(&mut *file)?);
    for entry in archive.entries()? {
        let entry = entry?;
        if entry.path_bytes().as_ref() != b".PKGINFO" {
            continue;
        }
        let mut text = String::new();
        entry.take(64 * 1024 + 1).read_to_string(&mut text)?;
        if text.len() > 64 * 1024 {
            return Err(Error::new("package", "Oversized pacman metadata"));
        }
        let one = |key: &str| -> Result<&str> {
            let values: Vec<_> = text
                .lines()
                .filter_map(|line| line.split_once(" = "))
                .filter(|(k, _)| *k == key)
                .map(|(_, v)| v)
                .collect();
            if values.len() != 1 {
                return Err(Error::new("package", "Ambiguous pacman metadata"));
            }
            Ok(values[0])
        };
        let version = one("pkgver")?;
        let (base, revision) = version
            .rsplit_once('-')
            .ok_or_else(|| Error::new("package", "Missing pacman revision"))?;
        if one("pkgname")? != "orbitchat-rust"
            || one("arch")? != "x86_64"
            || base != release.payload().release_version.to_string()
            || revision.is_empty()
            || !revision.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        {
            return Err(Error::new(
                "package",
                "Pacman package identity/version disagrees with signed metadata",
            ));
        }
        return Ok(());
    }
    Err(Error::new("package", "Missing pacman package metadata"))
}
fn verify_stored(dir: &Dir, stem: &str, trust: &Trust, fresh: bool) -> Result<VerifiedRelease> {
    let bytes = fs::read_file(dir, format!("{stem}.json"), manifest::MAX_MANIFEST as u64)?;
    let now = if fresh {
        chrono::Utc::now()
    } else {
        let value: serde_json::Value =
            serde_json::from_slice(&bytes).map_err(|e| Error::new("journal", e.to_string()))?;
        value["payload"]["publishedAt"]
            .as_str()
            .ok_or_else(|| Error::new("journal", "Missing publication timestamp"))?
            .parse()
            .map_err(|_| Error::new("journal", "Invalid publication timestamp"))?
    };
    let release = manifest::verify(&bytes, trust, now)?;
    let artifact = release
        .payload()
        .artifacts
        .get(&Distribution::LinuxPacman)
        .ok_or_else(|| Error::new("distribution", "Missing pacman artifact"))?;
    fs::check_entry(dir, format!("{stem}.pkg.tar.zst"), false)?;
    let mut file = dir
        .open_with(format!("{stem}.pkg.tar.zst"), fs::options().read(true))?
        .into_std();
    download::check_hashes(&mut file, artifact)?;
    package_version(&mut file, &release)?;
    Ok(release)
}
fn copy_stage(dir: &Dir, stem: &str, stage: &Staged, trust: &Trust) -> Result<()> {
    if stage.distribution != Distribution::LinuxPacman {
        return Err(Error::new(
            "distribution",
            "Arch handoff requires pacman artifacts",
        ));
    }
    fs::atomic_write(dir, &format!("{stem}.json"), stage.release.envelope())?;
    let source = stage.open_verified_package()?;
    let size = source.metadata()?.len();
    let mut target = dir.open_with(
        format!("{stem}.pkg.tar.zst"),
        fs::options().write(true).create_new(true),
    )?;
    if std::io::copy(&mut source.take(size + 1), &mut target)? != size {
        return Err(Error::new("size", "Staged package changed while copying"));
    }
    target.sync_all()?;
    drop(target);
    verify_stored(dir, stem, trust, true)?;
    Ok(())
}
fn root_owned(dir: &Dir) -> Result<()> {
    let meta = dir.dir_metadata()?;
    if meta.uid() != 0 || meta.mode() & 0o022 != 0 {
        return Err(Error::new(
            "privilege",
            "Arch update transaction must be owned by root and not writable by other users",
        ));
    }
    Ok(())
}
impl Transaction {
    pub fn prepare(
        candidate: &Staged,
        rollback: &Staged,
        state_root: &Path,
        trust: &Trust,
        manager: &mut dyn Manager,
    ) -> Result<Self> {
        let installed = manager.installed()?;
        let next = manifest::verify(candidate.release.envelope(), trust, chrono::Utc::now())?;
        let previous = manifest::verify(rollback.release.envelope(), trust, chrono::Utc::now())?;
        if manifest::availability(&installed, &next) != Availability::Available
            || previous.payload().release_version != installed
        {
            return Err(Error::new(
                "rollback",
                "A signed rollback package matching the installed version is required",
            ));
        }
        let root = fs::open_root(state_root, true)?;
        root_owned(&root)?;
        let lock = manager_lock(&root)?;
        let name = Uuid::new_v4().to_string();
        let dir = fs::create_dir(&root, &name)?;
        root_owned(&dir)?;
        copy_stage(&dir, "next", candidate, trust)?;
        copy_stage(&dir, "previous", rollback, trust)?;
        let transaction = Self {
            dir,
            path: state_root.join(name),
            journal: Journal {
                schema: 1,
                previous: installed,
                next: next.payload().release_version.clone(),
                phase: Phase::Prepared,
            },
            _lock: lock,
        };
        transaction.save()?;
        Ok(transaction)
    }
    pub fn path(&self) -> &Path {
        &self.path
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
    pub fn open(path: &Path, trust: &Trust) -> Result<Self> {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| Error::new("journal", "Missing transaction UUID"))?;
        Uuid::parse_str(name).map_err(|_| Error::new("journal", "Invalid transaction UUID"))?;
        let dir = fs::open_root(path, false)?;
        root_owned(&dir)?;
        let root = fs::open_root(
            path.parent()
                .ok_or_else(|| Error::new("journal", "Missing transaction parent"))?,
            false,
        )?;
        root_owned(&root)?;
        let lock = manager_lock(&root)?;
        let journal: Journal = serde_json::from_slice(&fs::read_file(&dir, "journal.json", 4096)?)
            .map_err(|e| Error::new("journal", e.to_string()))?;
        let next = verify_stored(&dir, "next", trust, false)?;
        let previous = verify_stored(&dir, "previous", trust, false)?;
        if journal.schema != 1
            || journal.next != next.payload().release_version
            || journal.previous != previous.payload().release_version
        {
            return Err(Error::new(
                "journal",
                "Package versions disagree with the update journal",
            ));
        }
        Ok(Self {
            dir,
            path: path.into(),
            journal,
            _lock: lock,
        })
    }
    pub fn apply(&mut self, trust: &Trust, manager: &mut dyn Manager) -> Result<Phase> {
        if self.journal.phase != Phase::Prepared || manager.installed()? != self.journal.previous {
            return Err(Error::new(
                "journal",
                "Installation changed; recover or prepare a fresh transaction",
            ));
        }
        verify_stored(&self.dir, "next", trust, true)?;
        verify_stored(&self.dir, "previous", trust, true)?;
        self.phase(Phase::Installing)?;
        if manager
            .install(&self.path.join("next.pkg.tar.zst"))
            .is_err()
        {
            return self.recover(trust, manager);
        }
        self.phase(Phase::Checking)?;
        if manager.installed()? != self.journal.next || manager.health(&self.journal.next).is_err()
        {
            return self.recover(trust, manager);
        }
        self.phase(Phase::Complete)?;
        Ok(Phase::Complete)
    }
    pub fn recover(&mut self, trust: &Trust, manager: &mut dyn Manager) -> Result<Phase> {
        if matches!(self.journal.phase, Phase::Complete | Phase::RolledBack) {
            return Ok(self.journal.phase);
        }
        let installed = manager.installed()?;
        if installed != self.journal.previous && installed != self.journal.next {
            return Err(Error::new(
                "rollback",
                "Another package version was installed; preserved for operator recovery",
            ));
        }
        verify_stored(&self.dir, "previous", trust, false)?;
        self.phase(Phase::RollingBack)?;
        manager.install(&self.path.join("previous.pkg.tar.zst"))?;
        if manager.installed()? != self.journal.previous {
            return Err(Error::new(
                "rollback",
                "Package manager did not restore the previous version",
            ));
        }
        manager.health(&self.journal.previous)?;
        self.phase(Phase::RolledBack)?;
        Ok(Phase::RolledBack)
    }
}
