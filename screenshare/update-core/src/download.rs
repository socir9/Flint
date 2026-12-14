use crate::{
    Error, Result, fs,
    manifest::{self, Artifact, Distribution, Trust, VerifiedRelease},
    store::Store,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use cap_fs_ext::DirExt;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256, Sha512};
use std::{
    io::{Read, Seek, SeekFrom, Write},
    time::Duration,
};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

// Explicit private headless installer acceptance only. Default interactive
// clients never set this: URL/key/certificate/hash policy remains unchanged.
static INSTALLER_FIXTURE_HOST: std::sync::OnceLock<String> = std::sync::OnceLock::new();

pub fn installer_fixture_resolution(
    profile: crate::config::Profile,
    source: &str,
) -> Result<(String, std::net::SocketAddr)> {
    if profile != crate::config::Profile::PrivateSelfSigned {
        return Err(Error::new(
            "fixture",
            "Only explicit private releases permit installer fixture transport",
        ));
    }
    let url = url::Url::parse(source)
        .map_err(|_| Error::new("fixture", "Invalid reviewed fixture source"))?;
    if url.scheme() != "https"
        || url.host_str() != Some("ghostdrive.zapto.org")
        || url.port_or_known_default() != Some(443)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(Error::new(
            "fixture",
            "Installer acceptance requires the reviewed Ghostdrive HTTPS source",
        ));
    }
    Ok((
        "ghostdrive.zapto.org".into(),
        std::net::SocketAddr::from(([127, 0, 0, 1], 48443)),
    ))
}

/// Only the explicit installed-app headless test CLI enables this. Production
/// profile is rejected, TLS verification and immutable public trust stay active.
pub fn enable_installer_fixture_transport() -> Result<()> {
    let cfg = crate::config::public()?;
    let (host, _) = installer_fixture_resolution(
        cfg.profile,
        cfg.source
            .as_deref()
            .ok_or_else(|| Error::new("fixture", "No reviewed source"))?,
    )?;
    INSTALLER_FIXTURE_HOST
        .set(host)
        .map_err(|_| Error::new("fixture", "Fixture transport already initialized"))
}

/// Preserve the reviewed HTTPS hostname (including TLS/SNI) while routing an
/// explicit private diagnostic to the reserved local acceptance port. Callers
/// must validate the original URL with Trust before using this transport URL.
pub fn installer_fixture_request_url(
    profile: crate::config::Profile,
    source: &url::Url,
) -> Result<url::Url> {
    installer_fixture_resolution(profile, source.as_str())?;
    let mut target = source.clone();
    target
        .set_port(Some(48443))
        .map_err(|_| Error::new("fixture", "Invalid fixture transport port"))?;
    Ok(target)
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StageMetadata {
    schema: u32,
    distribution: Distribution,
}
pub struct Staged {
    pub id: Uuid,
    pub release: VerifiedRelease,
    pub distribution: Distribution,
    pub(crate) dir: cap_std::fs::Dir,
}
#[derive(Debug, Serialize)]
pub struct Recovery {
    pub id: Uuid,
    pub ready: bool,
    pub reason: String,
}
fn client() -> Result<reqwest::Client> {
    let mut builder = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(15 * 60));
    if let Some(host) = INSTALLER_FIXTURE_HOST.get() {
        builder = builder.resolve(host, std::net::SocketAddr::from(([127, 0, 0, 1], 48443)));
    }
    builder
        .build()
        .map_err(|e| Error::new("network", e.to_string()))
}
async fn response(
    trust: &Trust,
    mut url: url::Url,
    cancel: &CancellationToken,
) -> Result<reqwest::Response> {
    let client = client()?;
    for redirects in 0..=3 {
        trust.artifact_url(url.as_str())?;
        let request_url = if INSTALLER_FIXTURE_HOST.get().is_some() {
            installer_fixture_request_url(crate::config::profile()?, &url)?
        } else {
            url.clone()
        };
        let response = tokio::select! {biased; _=cancel.cancelled()=>return Err(Error::new("cancelled","Update cancelled")),r=client.get(request_url).send()=>r.map_err(|e|Error::new("network",e.to_string()))?};
        if response.status().is_redirection() {
            if redirects == 3 {
                return Err(Error::new("redirect", "Too many update redirects"));
            }
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|h| h.to_str().ok())
                .ok_or_else(|| Error::new("redirect", "Missing update redirect location"))?;
            url = url
                .join(location)
                .map_err(|_| Error::new("redirect", "Invalid update redirect location"))?;
        } else if response.status() == reqwest::StatusCode::OK {
            return Ok(response);
        } else {
            return Err(Error::new(
                "network",
                format!("Update server returned {}", response.status()),
            ));
        }
    }
    unreachable!()
}
pub async fn fetch(trust: &Trust, cancel: &CancellationToken) -> Result<VerifiedRelease> {
    let url = trust
        .source()?
        .join("native-update-manifest.json")
        .map_err(|e| Error::new("source", e.to_string()))?;
    fetch_url(trust, url, cancel).await
}
/// Rollback metadata is independently signed and must remain fresh. Its static
/// feed location does not grant a lower release permission to install normally.
pub async fn fetch_rollback(
    trust: &Trust,
    installed: &semver::Version,
    cancel: &CancellationToken,
) -> Result<VerifiedRelease> {
    let version = installed.to_string();
    if version.len() > 64 {
        return Err(Error::new("version", "Installed version exceeds limit"));
    }
    let url = trust
        .source()?
        .join(&format!("releases/{version}/native-update-manifest.json"))
        .map_err(|e| Error::new("source", e.to_string()))?;
    let release = fetch_url(trust, url, cancel).await?;
    if &release.payload().release_version != installed {
        return Err(Error::new(
            "rollback",
            "Rollback feed returned another version",
        ));
    }
    Ok(release)
}
async fn fetch_url(
    trust: &Trust,
    url: url::Url,
    cancel: &CancellationToken,
) -> Result<VerifiedRelease> {
    let response = response(trust, url, cancel).await?;
    if response
        .content_length()
        .is_some_and(|n| n > manifest::MAX_MANIFEST as u64)
    {
        return Err(Error::new("too-large", "Manifest is too large"));
    }
    let mut stream = response.bytes_stream();
    let mut bytes = Vec::new();
    loop {
        let chunk = tokio::select! {biased;_=cancel.cancelled()=>return Err(Error::new("cancelled","Update cancelled")),r=stream.next()=>r};
        let Some(chunk) = chunk else { break };
        let chunk = chunk.map_err(|e| Error::new("network", e.to_string()))?;
        if bytes.len() + chunk.len() > manifest::MAX_MANIFEST {
            return Err(Error::new("too-large", "Manifest is too large"));
        }
        bytes.extend_from_slice(&chunk);
    }
    manifest::verify(&bytes, trust, chrono::Utc::now())
}
pub(crate) fn check_hashes(file: &mut std::fs::File, artifact: &Artifact) -> Result<()> {
    file.seek(SeekFrom::Start(0))?;
    if file.metadata()?.len() != artifact.size {
        return Err(Error::new("size", "Update package size mismatch"));
    }
    let mut sha256 = Sha256::new();
    let mut sha512 = Sha512::new();
    let mut size = 0;
    let mut buffer = [0; 64 * 1024];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        size += n as u64;
        if size > artifact.size {
            return Err(Error::new("size", "Update grew during verification"));
        }
        sha256.update(&buffer[..n]);
        sha512.update(&buffer[..n]);
    }
    if size != artifact.size {
        return Err(Error::new("size", "Update package is truncated"));
    }
    if format!("{:x}", sha256.finalize()) != artifact.sha256
        || STANDARD.encode(sha512.finalize()) != artifact.sha512
    {
        return Err(Error::new("hash", "Update package digest mismatch"));
    }
    file.seek(SeekFrom::Start(0))?;
    Ok(())
}
impl Staged {
    pub fn open_verified_package(&self) -> Result<std::fs::File> {
        fs::check_entry(&self.dir, "package", false)?;
        let mut options = fs::options();
        options.read(true);
        #[cfg(windows)]
        {
            use cap_std::fs::OpenOptionsExt;
            options.share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ);
        }
        let mut file = self.dir.open_with("package", &options)?.into_std();
        check_hashes(
            &mut file,
            &self.release.payload().artifacts[&self.distribution],
        )?;
        Ok(file)
    }
}
enum Intent<'a> {
    Update(&'a semver::Version),
    Rollback(&'a semver::Version),
}
/// Actual package bytes received against the signed package size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    pub received: u64,
    pub total: u64,
}
pub type ProgressCallback<'a> = &'a (dyn Fn(Progress) + Send + Sync);
impl Store {
    pub async fn download(
        &self,
        current: &semver::Version,
        release: &VerifiedRelease,
        distribution: Distribution,
        trust: &Trust,
        cancel: &CancellationToken,
    ) -> Result<Staged> {
        self.download_with_progress(current, release, distribution, trust, cancel, &|_| {})
            .await
    }
    pub async fn download_with_progress(
        &self,
        current: &semver::Version,
        release: &VerifiedRelease,
        distribution: Distribution,
        trust: &Trust,
        cancel: &CancellationToken,
        progress: ProgressCallback<'_>,
    ) -> Result<Staged> {
        self.download_intent(
            Intent::Update(current),
            release,
            distribution,
            trust,
            cancel,
            progress,
        )
        .await
    }
    pub async fn download_rollback(
        &self,
        installed: &semver::Version,
        release: &VerifiedRelease,
        trust: &Trust,
        cancel: &CancellationToken,
    ) -> Result<Staged> {
        self.download_rollback_with_progress(installed, release, trust, cancel, &|_| {})
            .await
    }
    pub async fn download_rollback_with_progress(
        &self,
        installed: &semver::Version,
        release: &VerifiedRelease,
        trust: &Trust,
        cancel: &CancellationToken,
        progress: ProgressCallback<'_>,
    ) -> Result<Staged> {
        self.download_intent(
            Intent::Rollback(installed),
            release,
            Distribution::LinuxPacman,
            trust,
            cancel,
            progress,
        )
        .await
    }
    // The freshly verified feed and version policy authorize reuse, never the
    // local manifest alone. Do not hash historical packages on every scan.
    fn cached_package(
        &self,
        release: &VerifiedRelease,
        distribution: Distribution,
    ) -> Option<Staged> {
        let mut attempts = 0;
        for entry in self.dir.entries().ok()?.take(256).flatten() {
            let name = entry.file_name();
            let Some(id) = name.to_str().and_then(|s| Uuid::parse_str(s).ok()) else {
                continue;
            };
            if name != id.to_string().as_str() || fs::check_entry(&self.dir, &name, true).is_err() {
                continue;
            }
            let Ok(dir) = self.dir.open_dir_nofollow(&name) else {
                continue;
            };
            if fs::read_file(&dir, "manifest.json", manifest::MAX_MANIFEST as u64)
                .as_deref()
                .ok()
                != Some(release.envelope())
            {
                continue;
            }
            let Ok(bytes) = fs::read_file(&dir, "stage.json", 1024) else {
                continue;
            };
            let Ok(meta) = serde_json::from_slice::<StageMetadata>(&bytes) else {
                continue;
            };
            if meta.schema != 1 || meta.distribution != distribution {
                continue;
            }
            let staged = Staged {
                id,
                release: release.clone(),
                distribution,
                dir,
            };
            if staged.open_verified_package().is_ok() {
                return Some(staged);
            }
            // Corrupt local copies must not amplify a scan without bound.
            attempts += 1;
            if attempts == 2 {
                break;
            }
        }
        None
    }

    async fn download_intent(
        &self,
        intent: Intent<'_>,
        release: &VerifiedRelease,
        distribution: Distribution,
        trust: &Trust,
        cancel: &CancellationToken,
        progress: ProgressCallback<'_>,
    ) -> Result<Staged> {
        // Reverify the envelope at the boundary; a stored release may have expired.
        let release = manifest::verify(release.envelope(), trust, chrono::Utc::now())?;
        match intent {
            Intent::Update(current)
                if self.observe(current, &release)? != manifest::Availability::Available =>
            {
                return Err(Error::new("unavailable", "No compatible newer release"));
            }
            Intent::Rollback(installed) => {
                if &release.payload().release_version != installed {
                    return Err(Error::new(
                        "rollback",
                        "Rollback package must match the installed version",
                    ));
                }
                self.raise_floor(installed)?;
            }
            _ => {}
        }
        let artifact = release
            .payload()
            .artifacts
            .get(&distribution)
            .ok_or_else(|| Error::new("distribution", "No package for this platform"))?;
        if !cancel.is_cancelled()
            && let Some(staged) = self.cached_package(&release, distribution)
        {
            if cancel.is_cancelled() {
                return Err(Error::new("cancelled", "Update cancelled"));
            }
            return Ok(staged);
        }
        let id = Uuid::new_v4();
        let dir = fs::create_dir(&self.dir, &id.to_string())?;
        fs::atomic_write(&dir, "manifest.json", release.envelope())?;
        fs::atomic_write(
            &dir,
            "stage.json",
            &serde_json::to_vec(&StageMetadata {
                schema: 1,
                distribution,
            })
            .map_err(|e| Error::new("stage", e.to_string()))?,
        )?;
        let mut file = dir
            .open_with(
                "package.part",
                fs::options().read(true).write(true).create_new(true),
            )?
            .into_std();
        let response = response(trust, trust.artifact_url(&artifact.url)?, cancel).await?;
        if response
            .content_length()
            .is_some_and(|size| size != artifact.size)
        {
            return Err(Error::new(
                "size",
                "Content-Length disagrees with signed size",
            ));
        }
        let mut received = 0;
        progress(Progress {
            received,
            total: artifact.size,
        });
        let mut stream = response.bytes_stream();
        loop {
            let chunk = tokio::select! {biased;_=cancel.cancelled()=>return Err(Error::new("cancelled","Update cancelled; partial package retained for recovery")),r=stream.next()=>r};
            let Some(chunk) = chunk else { break };
            let chunk = chunk.map_err(|e| Error::new("network", e.to_string()))?;
            received += chunk.len() as u64;
            if received > artifact.size {
                return Err(Error::new("size", "Update exceeds signed size"));
            }
            file.write_all(&chunk)?;
            progress(Progress {
                received,
                total: artifact.size,
            });
        }
        file.sync_all()?;
        check_hashes(&mut file, artifact)?;
        drop(file);
        dir.rename("package.part", &dir, "package")?;
        fs::sync_dir(&dir)?;
        Ok(Staged {
            id,
            release,
            distribution,
            dir,
        })
    }
    pub fn staged(
        &self,
        id: Uuid,
        trust: &Trust,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<Staged> {
        self.staged_inner(id, trust, now, true)
            .map(|(stage, _)| stage)
    }
    /// A below-floor package is usable only as the exact installed Linux
    /// rollback version, never as a new candidate or to lower the floor.
    pub fn rollback_stage(
        &self,
        id: Uuid,
        trust: &Trust,
        now: chrono::DateTime<chrono::Utc>,
        installed: &semver::Version,
    ) -> Result<Staged> {
        let (staged, _) = self.staged_inner(id, trust, now, false)?;
        if staged.distribution != Distribution::LinuxPacman
            || &staged.release.payload().release_version != installed
        {
            return Err(Error::new(
                "rollback",
                "Rollback package must match the installed Arch version",
            ));
        }
        Ok(staged)
    }
    pub(crate) fn staged_inner(
        &self,
        id: Uuid,
        trust: &Trust,
        now: chrono::DateTime<chrono::Utc>,
        enforce_floor: bool,
    ) -> Result<(Staged, std::fs::File)> {
        fs::check_entry(&self.dir, id.to_string(), true)?;
        let dir = self.dir.open_dir_nofollow(id.to_string())?;
        let release = manifest::verify(
            &fs::read_file(&dir, "manifest.json", manifest::MAX_MANIFEST as u64)?,
            trust,
            now,
        )?;
        let meta: StageMetadata = serde_json::from_slice(&fs::read_file(&dir, "stage.json", 1024)?)
            .map_err(|e| Error::new("stage", e.to_string()))?;
        if meta.schema != 1 || !release.payload().artifacts.contains_key(&meta.distribution) {
            return Err(Error::new("stage", "Invalid staged distribution"));
        }
        if enforce_floor
            && self.floor()?.is_some_and(|floor| {
                release
                    .payload()
                    .release_version
                    .cmp_precedence(&floor)
                    .is_lt()
            })
        {
            return Err(Error::new(
                "downgrade",
                "Staged update is below the version floor",
            ));
        }
        let staged = Staged {
            id,
            release,
            distribution: meta.distribution,
            dir,
        };
        let file = staged.open_verified_package()?;
        Ok((staged, file))
    }
    /// Interrupted/corrupt staging is never executable. Keep its evidence and
    /// retry in a fresh UUID directory; do not recursively delete unknown data.
    pub fn recover_staging(
        &self,
        trust: &Trust,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<Vec<Recovery>> {
        let mut result = Vec::new();
        for entry in self.dir.entries()? {
            let entry = entry?;
            let Some(id) = entry
                .file_name()
                .to_str()
                .and_then(|s| Uuid::parse_str(s).ok())
            else {
                continue;
            };
            if result.len() >= 256 {
                return Err(Error::new(
                    "stage",
                    "Too many staging records; evidence retained",
                ));
            }
            let status = self.staged(id, trust, now);
            result.push(Recovery {
                id,
                ready: status.is_ok(),
                reason: status
                    .err()
                    .map_or_else(|| "verified".into(), |e| e.code.into()),
            });
        }
        Ok(result)
    }
    /// Reclaim incomplete download bytes only after a signed manifest and exact
    /// owned metadata identify the directory. Unknown files/links are preserved.
    pub fn cleanup_partial_staging(&self, trust: &Trust) -> Result<Vec<Uuid>> {
        let mut removed = Vec::new();
        let mut scanned = 0;
        for entry in self.dir.entries()? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(id) = name.to_str().and_then(|s| Uuid::parse_str(s).ok()) else {
                continue;
            };
            scanned += 1;
            if scanned > 256 {
                return Err(Error::new(
                    "stage",
                    "Too many staging records; evidence retained",
                ));
            }
            if fs::check_entry(&self.dir, &name, true).is_err() {
                continue;
            }
            let dir = self.dir.open_dir_nofollow(&name)?;
            let owned = (|| -> Result<()> {
                for child in dir.entries()? {
                    let name = child?.file_name();
                    let Some(name) = name.to_str() else {
                        return Err(Error::new("stage", "Unknown staging contents"));
                    };
                    if !matches!(
                        name,
                        "manifest.json" | "stage.json" | "package.part" | "recovery.json"
                    ) {
                        return Err(Error::new("stage", "Unknown staging contents"));
                    }
                    fs::check_entry(&dir, name, false)?;
                }
                let stage: StageMetadata =
                    serde_json::from_slice(&fs::read_file(&dir, "stage.json", 1024)?)
                        .map_err(|_| Error::new("stage", "Invalid stage metadata"))?;
                if stage.schema != 1 {
                    return Err(Error::new("stage", "Invalid stage schema"));
                }
                let bytes = fs::read_file(&dir, "manifest.json", manifest::MAX_MANIFEST as u64)?;
                let value: serde_json::Value = serde_json::from_slice(&bytes)
                    .map_err(|_| Error::new("stage", "Invalid staged manifest"))?;
                let published = value["payload"]["publishedAt"]
                    .as_str()
                    .ok_or_else(|| Error::new("stage", "Missing signed publication date"))?
                    .parse()
                    .map_err(|_| Error::new("stage", "Invalid signed publication date"))?;
                let release = manifest::verify(&bytes, trust, published)?;
                if !release
                    .payload()
                    .artifacts
                    .contains_key(&stage.distribution)
                {
                    return Err(Error::new("stage", "Missing staged artifact"));
                }
                fs::check_entry(&dir, "package.part", false)?;
                Ok(())
            })();
            if owned.is_err() {
                continue;
            }
            let mut file = dir.open_with("package.part", fs::options().read(true))?;
            let size = file.metadata()?.len();
            if size > manifest::MAX_ARTIFACT {
                continue;
            }
            let mut digest = Sha256::new();
            let mut buffer = [0; 65536];
            let mut read = 0;
            loop {
                let count = file.read(&mut buffer)?;
                if count == 0 {
                    break;
                }
                read += count as u64;
                if read > manifest::MAX_ARTIFACT {
                    return Err(Error::new("stage", "Partial download exceeds bound"));
                }
                digest.update(&buffer[..count]);
            }
            drop(file);
            fs::atomic_write(&dir,"recovery.json",&serde_json::to_vec(&serde_json::json!({"schema":1,"id":id,"result":"recognized-partial-removed","bytes":read,"sha256":format!("{:x}",digest.finalize())})).map_err(|e|Error::new("stage",e.to_string()))?)?;
            dir.remove_file("package.part")?;
            fs::sync_dir(&dir)?;
            removed.push(id);
        }
        Ok(removed)
    }
}
