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
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(15 * 60))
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
        let response = tokio::select! {biased; _=cancel.cancelled()=>return Err(Error::new("cancelled","Update cancelled")),r=client.get(url.clone()).send()=>r.map_err(|e|Error::new("network",e.to_string()))?};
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
        let mut file = self
            .dir
            .open_with("package", fs::options().read(true))?
            .into_std();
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
impl Store {
    pub async fn download(
        &self,
        current: &semver::Version,
        release: &VerifiedRelease,
        distribution: Distribution,
        trust: &Trust,
        cancel: &CancellationToken,
    ) -> Result<Staged> {
        self.download_intent(
            Intent::Update(current),
            release,
            distribution,
            trust,
            cancel,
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
        self.download_intent(
            Intent::Rollback(installed),
            release,
            Distribution::LinuxPacman,
            trust,
            cancel,
        )
        .await
    }
    async fn download_intent(
        &self,
        intent: Intent<'_>,
        release: &VerifiedRelease,
        distribution: Distribution,
        trust: &Trust,
        cancel: &CancellationToken,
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
        let staged = self.staged_inner(id, trust, now, false)?;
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
    fn staged_inner(
        &self,
        id: Uuid,
        trust: &Trust,
        now: chrono::DateTime<chrono::Utc>,
        enforce_floor: bool,
    ) -> Result<Staged> {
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
        staged.open_verified_package()?;
        Ok(staged)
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
}
