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
    collections::BTreeMap,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
use uuid::Uuid;

/// Only allowlisted user/session values survive the privileged package handoff.
/// This record stays in the root-owned private transaction, never in artifacts.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestartContext {
    pub schema: u32,
    pub uid: u32,
    pub gid: u32,
    pub login: String,
    pub home: PathBuf,
    pub profile: String,
    pub profile_directory: PathBuf,
    pub environment: BTreeMap<String, String>,
    pub owner_pid: u32,
    pub owner_generation: (u64, i64, i64),
}
impl RestartContext {
    pub fn expected_profile_directory(&self) -> Result<PathBuf> {
        let development = self
            .environment
            .get("ORBITCHAT_DEVELOPMENT")
            .map(String::as_str)
            == Some("1");
        let api = self
            .environment
            .get("ORBITCHAT_API_BASE_URL")
            .map(String::as_str)
            .unwrap_or(if development {
                "http://127.0.0.1:8000/api/v1/"
            } else {
                "https://ghostdrive.zapto.org/api/v1/"
            });
        let url: url::Url = api
            .parse()
            .map_err(|_| Error::new("context", "Invalid user API origin"))?;
        let loopback = matches!(url.host(), Some(url::Host::Domain("localhost")))
            || matches!(url.host(),Some(url::Host::Ipv4(ip)) if ip.is_loopback())
            || matches!(url.host(),Some(url::Host::Ipv6(ip)) if ip.is_loopback());
        if !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
            || url.path() != "/api/v1/"
            || !(url.scheme() == "https" || (development && loopback && url.scheme() == "http"))
        {
            return Err(Error::new("context", "Unsafe user API origin"));
        }
        for (name, secure, insecure) in [
            ("ORBITCHAT_MEDIA_URL", "wss", "ws"),
            ("ORBITCHAT_STORAGE_URL", "https", "http"),
        ] {
            if let Some(value) = self.environment.get(name) {
                let origin: url::Url = value
                    .parse()
                    .map_err(|_| Error::new("context", "Invalid user service origin"))?;
                let local = matches!(origin.host(), Some(url::Host::Domain("localhost")))
                    || matches!(origin.host(),Some(url::Host::Ipv4(ip)) if ip.is_loopback())
                    || matches!(origin.host(),Some(url::Host::Ipv6(ip)) if ip.is_loopback());
                if !origin.username().is_empty()
                    || origin.password().is_some()
                    || origin.query().is_some()
                    || origin.fragment().is_some()
                    || origin.path() != "/"
                    || !(origin.scheme() == secure
                        || (development && local && origin.scheme() == insecure))
                {
                    return Err(Error::new("context", "Unsafe user service origin"));
                }
            }
        }
        let base = update_data_home(
            self.environment.get("XDG_DATA_HOME").map(Path::new),
            Some(&self.home),
        )
        .ok_or_else(|| Error::new("context", "Missing Linux private data directory"))?;
        scoped_profile_directory(&base, &self.profile, &url)
    }
}

pub fn update_data_home(xdg: Option<&Path>, home: Option<&Path>) -> Option<PathBuf> {
    xdg.filter(|path| path.is_absolute())
        .map(Path::to_path_buf)
        .or_else(|| home.filter(|path| path.is_absolute()).map(|path| path.join(".local/share")))
}

#[cfg(test)]
#[test]
fn updater_data_home_follows_xdg_absolute_path_rule() {
    let home = Path::new("/home/tester");
    for xdg in [None, Some(Path::new("")), Some(Path::new("relative/data"))] {
        assert_eq!(update_data_home(xdg, Some(home)), Some(home.join(".local/share")));
    }
    let absolute = Path::new("/run/user/data");
    assert_eq!(update_data_home(Some(absolute), None).as_deref(), Some(absolute));
    assert_eq!(update_data_home(Some(Path::new("relative")), None), None);
}

pub fn scoped_profile_directory(data: &Path, profile: &str, api: &url::Url) -> Result<PathBuf> {
    use sha2::{Digest, Sha256};
    if !data.is_absolute()
        || profile.is_empty()
        || profile.len() > 40
        || !profile
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(Error::new("context", "Invalid updater profile path"));
    }
    Ok(data
        .join("orbitchat-native/profiles")
        .join(profile.to_ascii_lowercase())
        .join(format!("{:x}", Sha256::digest(api.as_str().as_bytes()))))
}

#[cfg(test)]
#[test]
fn updater_profiles_are_isolated_by_api_and_name() {
    let data = Path::new("/var/lib/flint-test");
    let production = url::Url::parse("https://ghostdrive.zapto.org/api/v1/").unwrap();
    let local = url::Url::parse("http://127.0.0.1:8000/api/v1/").unwrap();
    let production_path = scoped_profile_directory(data, "Alice", &production).unwrap();
    assert_eq!(
        production_path.parent(),
        Some(Path::new("/var/lib/flint-test/orbitchat-native/profiles/alice"))
    );
    assert_ne!(production_path, scoped_profile_directory(data, "Alice", &local).unwrap());
    assert_ne!(production_path, scoped_profile_directory(data, "Bob", &production).unwrap());
    assert!(scoped_profile_directory(data, "../escape", &production).is_err());
}

pub trait Manager {
    fn installed(&mut self) -> Result<semver::Version>;
    fn install(&mut self, package: &Path) -> Result<()>;
    fn health(&mut self, version: &semver::Version) -> Result<()>;
    fn candidate_health(&mut self, _root: &Path, _version: &semver::Version) -> Result<()> {
        Ok(())
    }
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
        let package_name = one("pkgname")?;
        if !matches!(package_name, "flint-chat" | "orbitchat-rust")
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
        if package_name == "flint-chat"
            && ["usr/bin/flint", "usr/bin/flint-update"]
                .iter()
                .any(|required| !inventory.files.iter().any(|file| file.path == *required))
        {
            return Err(Error::new("package", "Flint entrypoints are missing"));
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
    pub fn save_restart_context(&self, context: &RestartContext) -> Result<()> {
        let bytes = serde_json::to_vec(context)
            .map_err(|_| Error::new("context", "Invalid restart context"))?;
        if bytes.len() > 16384 {
            return Err(Error::new("context", "Restart context exceeds its bound"));
        }
        fs::atomic_write(&self.dir, "restart-context.json", &bytes)
    }
    pub fn restart_context(&self) -> Result<RestartContext> {
        fs::check_entry(&self.dir, "restart-context.json", false)?;
        let metadata = self.dir.symlink_metadata("restart-context.json")?;
        if metadata.uid() != 0 || metadata.mode() & 0o077 != 0 {
            return Err(Error::new(
                "context",
                "Restart context is not protected by root",
            ));
        }
        serde_json::from_slice(&fs::read_file(&self.dir, "restart-context.json", 16384)?)
            .map_err(|_| Error::new("context", "Invalid saved restart context"))
    }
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
        let candidate_root = fs::create_dir(&dir, "candidate")?;
        let package = dir
            .open_with("next.pkg.tar.zst", fs::options().read(true))?
            .into_std();
        archive::scan(package, Distribution::LinuxPacman, Some(&candidate_root))?;
        manager.candidate_health(
            &state_root.join(&name).join("candidate/usr/bin"),
            &next.payload().release_version,
        )?;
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
    pub fn previous_version(&self) -> semver::Version {
        self.journal.previous.clone()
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
    pub fn helper_ready_at(path: &Path, pid: u32) -> Result<bool> {
        let dir = fs::open_root(path, false)?;
        root_owned(&dir)?;
        match dir.symlink_metadata("helper-ready.json") {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e.into()),
            Ok(_) => {
                let value: serde_json::Value =
                    serde_json::from_slice(&fs::read_file(&dir, "helper-ready.json", 1024)?)
                        .map_err(|_| Error::new("handoff", "Invalid helper receipt"))?;
                Ok(value["schema"] == 1 && value["pid"] == pid)
            }
        }
    }
    /// Remove only the receipt belonging to a confirmed stopped gated helper.
    /// The transaction's exclusive lock is held; packages/journal stay intact.
    pub fn clear_helper_ready(&self, pid: u32) -> Result<()> {
        if self.journal.phase != Phase::Prepared {
            return Err(Error::new(
                "handoff",
                "Cannot disarm an applied transaction",
            ));
        }
        if Self::helper_ready_at(&self.path, pid)? {
            self.dir.remove_file("helper-ready.json")?;
            fs::sync_dir(&self.dir)?;
        }
        Ok(())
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
    /// Revalidate a deferred preparation before the UI authorizes exit. Apply
    /// repeats this check so freshness is never inferred from a prior preflight.
    pub fn validate_prepared(&self, trust: &Trust, manager: &mut dyn Manager) -> Result<()> {
        if self.journal.phase != Phase::Prepared || manager.installed()? != self.journal.previous {
            return Err(Error::new(
                "journal",
                "Installation changed; recover or prepare a fresh transaction",
            ));
        }
        let next = verify_stored(&self.dir, "next", trust, true)?;
        let previous = verify_stored(&self.dir, "previous", trust, true)?;
        if next.payload().release_version != self.journal.next
            || previous.payload().release_version != self.journal.previous
            || manifest::availability(&self.journal.previous, &next) != Availability::Available
        {
            return Err(Error::new(
                "handoff",
                "Prepared package versions are no longer eligible",
            ));
        }
        Ok(())
    }
    pub fn apply(&mut self, trust: &Trust, manager: &mut dyn Manager) -> Result<Phase> {
        self.validate_prepared(trust, manager)?;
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
