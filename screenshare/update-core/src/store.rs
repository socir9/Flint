use crate::{
    Error, Result, fs,
    manifest::{self, VerifiedRelease},
};
use cap_std::fs::Dir;
use semver::Version;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Holding the store serializes floor and staging transactions across processes.
pub struct Store {
    pub(crate) dir: Dir,
    _lock: std::fs::File,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Floor {
    schema_version: u32,
    highest_release_version: Version,
}
impl Store {
    #[cfg(target_os = "linux")]
    pub fn owner_gid(&self) -> Result<u32> {
        use cap_std::fs::MetadataExt;
        Ok(self.dir.dir_metadata()?.gid())
    }
    /// Elevated Arch handoff only reads an already-created invoking user's
    /// store. It cannot create arbitrary root-owned files from a CLI argument.
    #[cfg(target_os = "linux")]
    pub fn open_for_handoff(path: &Path, uid: u32) -> Result<Self> {
        use cap_std::fs::MetadataExt;
        let dir = fs::open_root(path, false)?;
        if dir.dir_metadata()?.uid() != uid || dir.dir_metadata()?.mode() & 0o077 != 0 {
            return Err(Error::new(
                "unsafe-path",
                "Private update store must belong to the invoking user",
            ));
        }
        fs::check_entry(&dir, "store.lock", false)?;
        let lock = dir
            .open_with("store.lock", fs::options().read(true).write(true))?
            .into_std();
        lock.try_lock()
            .map_err(|_| Error::new("busy", "Another native updater owns this store"))?;
        Ok(Self { dir, _lock: lock })
    }
    pub fn open(path: &Path) -> Result<Self> {
        let dir = fs::open_root(path, true)?;
        let lock = dir
            .open_with(
                "store.lock",
                fs::options().read(true).write(true).create(true),
            )?
            .into_std();
        lock.try_lock()
            .map_err(|_| Error::new("busy", "Another native updater owns this store"))?;
        Ok(Self { dir, _lock: lock })
    }
    pub fn floor(&self) -> Result<Option<Version>> {
        match self.dir.symlink_metadata("version-floor.json") {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
            Ok(_) => {
                let bytes = fs::read_file(&self.dir, "version-floor.json", 4096)?;
                let floor: Floor = serde_json::from_slice(&bytes)
                    .map_err(|_| Error::new("floor", "Invalid persisted update version floor"))?;
                if floor.schema_version != 1 {
                    return Err(Error::new("floor", "Unsupported update floor schema"));
                }
                Ok(Some(floor.highest_release_version))
            }
        }
    }
    pub fn raise_floor(&self, version: &Version) -> Result<()> {
        if self
            .floor()?
            .as_ref()
            .is_some_and(|floor| !version.cmp_precedence(floor).is_gt())
        {
            return Ok(());
        }
        fs::atomic_write(
            &self.dir,
            "version-floor.json",
            &serde_json::to_vec(&Floor {
                schema_version: 1,
                highest_release_version: version.clone(),
            })
            .map_err(|e| Error::new("floor", e.to_string()))?,
        )
    }
    pub fn observe(
        &self,
        current: &Version,
        release: &VerifiedRelease,
    ) -> Result<manifest::Availability> {
        self.raise_floor(current)?;
        if self.floor()?.as_ref().is_some_and(|floor| {
            release
                .payload()
                .release_version
                .cmp_precedence(floor)
                .is_lt()
        }) {
            return Err(Error::new(
                "downgrade",
                "Signed update is below the highest observed release",
            ));
        }
        // Observation raises the floor even if this installation is incompatible.
        self.raise_floor(&release.payload().release_version)?;
        Ok(manifest::availability(current, release))
    }
}
