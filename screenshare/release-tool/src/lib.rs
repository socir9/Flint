//! Local release authority reuses the native updater's signed schema.
use base64::{Engine, engine::general_purpose::STANDARD};
use cap_fs_ext::DirExt;
use cap_std::fs::Dir;
use ed25519_dalek::{Signer, SigningKey, pkcs8::EncodePublicKey};
use orbitchat_update_core::{
    Error, Result, archive, authority,
    config::{self, Configuration, Profile},
    manifest::{self, Artifact, Distribution, Payload},
};
use sha2::{Digest, Sha256, Sha512};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Seek, Write},
    path::Path,
};

pub fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
/// Private stable feeds need a practical renewal window; public/fixture policy stays unchanged.
pub fn default_validity_hours(profile: Profile) -> i64 {
    if profile == Profile::PrivateSelfSigned {
        720
    } else {
        24
    }
}
fn error(message: &'static str) -> Error {
    Error::new("publication", message)
}
fn filename(path: &Path) -> Result<String> {
    let name = path
        .file_name()
        .and_then(|p| p.to_str())
        .ok_or_else(|| error("Package has no safe filename"))?;
    if name.is_empty()
        || name.len() > 180
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        || name.starts_with('.')
    {
        return Err(error("Unsafe publication filename"));
    }
    Ok(name.into())
}
fn hashes(path: &Path) -> Result<(u64, String, String)> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file()
        || meta.file_type().is_symlink()
        || meta.len() == 0
        || meta.len() > manifest::MAX_ARTIFACT
    {
        return Err(error("Unsafe publication package"));
    }
    let mut file = fs::File::open(path)?;
    let mut size = 0;
    let mut a = Sha256::new();
    let mut b = Sha512::new();
    let mut buffer = [0; 65536];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        size += n as u64;
        if size > meta.len() {
            return Err(error("Package changed during hashing"));
        }
        a.update(&buffer[..n]);
        b.update(&buffer[..n]);
    }
    if size != meta.len() {
        return Err(error("Package was truncated"));
    }
    Ok((
        size,
        format!("{:x}", a.finalize()),
        STANDARD.encode(b.finalize()),
    ))
}
// Verify and sign an owned snapshot, never a source pathname reopened after validation.
fn freeze(path: &Path) -> Result<(tempfile::TempDir, std::path::PathBuf)> {
    let name = filename(path)?;
    let parent = orbitchat_update_core::release_fs::open(
        path.parent()
            .ok_or_else(|| error("Package parent missing"))?,
        false,
    )?;
    orbitchat_update_core::release_fs::check(&parent, &name, false)?;
    let mut input = parent.open_with(
        &name,
        orbitchat_update_core::release_fs::options().read(true),
    )?;
    freeze_reader(&mut input, &name)
}
fn freeze_reader(
    input: &mut impl Read,
    name: &str,
) -> Result<(tempfile::TempDir, std::path::PathBuf)> {
    let temporary = tempfile::tempdir()?;
    let snapshot = temporary.path().join(name);
    let mut output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&snapshot)?;
    let size = std::io::copy(
        &mut Read::by_ref(input).take(manifest::MAX_ARTIFACT + 1),
        &mut output,
    )?;
    if size == 0 || size > manifest::MAX_ARTIFACT {
        return Err(error("Publication package exceeds bound"));
    }
    output.sync_all()?;
    Ok((temporary, snapshot))
}
fn build_identity(bytes: &[u8], config: &Configuration, version: &semver::Version) -> Result<()> {
    if bytes.len() > 65536 {
        return Err(error("Build identity exceeds bound"));
    }
    let value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|_| error("Invalid build identity"))?;
    for (field, name) in [
        ("application", "OrbitChat"),
        ("helper", "OrbitChat native updater"),
    ] {
        let identity = &value[field];
        if identity["name"] != name
            || identity["runtime"] != "Rust"
            || identity["version"] != version.to_string()
            || identity["update_profile"] != config.profile.as_str()
            || identity["update_trust_identity"] != config.identity()?
        {
            return Err(error(
                "Packaged native version/profile/trust identity mismatch",
            ));
        }
        if matches!(
            config.profile,
            Profile::Production | Profile::PrivateSelfSigned
        ) {
            let public = config::parse_public(
                &serde_json::to_vec(&identity["update_trust_public"])
                    .map_err(|_| error("Packaged public trust invalid"))?,
            )?;
            if public.identity()? != config.identity()? {
                return Err(error("Actual packaged public trust mismatch"));
            }
        }
    }
    Ok(())
}
pub fn verify_windows_package_publisher(
    path: &Path,
    policy: &config::WindowsPublisher,
) -> Result<()> {
    verify_windows_package_publisher_for_profile(path, policy, Profile::Production)
}
pub fn verify_windows_package_publisher_for_profile(
    path: &Path,
    policy: &config::WindowsPublisher,
    profile: Profile,
) -> Result<()> {
    if !matches!(profile, Profile::Production | Profile::PrivateSelfSigned) {
        return Err(error(
            "Authenticode package verification requires an explicit signed release profile",
        ));
    }
    let mut zip =
        zip::ZipArchive::new(fs::File::open(path)?).map_err(|_| error("Invalid native ZIP"))?;
    let temporary = tempfile::tempdir()?;
    let names =
        orbitchat_update_core::layout::windows_names(|name| zip.file_names().any(|n| n.is_ok_and(|n| n == name)));
    for name in names {
        let entry = zip
            .by_name(name)
            .map_err(|_| error("Native executable missing"))?;
        if entry.size() > 512 * 1024 * 1024 {
            return Err(error("Native executable exceeds verification bound"));
        }
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(temporary.path().join(name))?;
        let expected = entry.size();
        let size = std::io::copy(&mut entry.take(512 * 1024 * 1024 + 1), &mut file)?;
        if size != expected || size > 512 * 1024 * 1024 {
            return Err(error(
                "Native executable changed or exceeds verification bound",
            ));
        }
        file.sync_all()?;
        drop(file);
        authority::verify_windows_file_for_profile(&temporary.path().join(name), policy, profile)?;
    }
    Ok(())
}
fn package(
    config: &Configuration,
    path: &Path,
    distribution: Distribution,
    version: &semver::Version,
) -> Result<()> {
    let inventory = archive::inspect(fs::File::open(path)?, distribution)?;
    if distribution == Distribution::WindowsZip {
        let mut zip =
            zip::ZipArchive::new(fs::File::open(path)?).map_err(|_| error("Invalid native ZIP"))?;
        let mut marker = Vec::new();
        let mut identity = Vec::new();
        zip.by_name("build-identity.json")
            .map_err(|_| error("Actual build identity missing"))?
            .take(65537)
            .read_to_end(&mut identity)?;
        build_identity(&identity, config, version)?;
        zip.by_name("native-install.json")
            .map_err(|_| error("Native inventory missing"))?
            .take(4 * 1024 * 1024 + 1)
            .read_to_end(&mut marker)?;
        if marker.len() > 4 * 1024 * 1024 {
            return Err(error("Native inventory exceeds bound"));
        }
        let value: serde_json::Value =
            serde_json::from_slice(&marker).map_err(|_| error("Invalid native inventory"))?;
        if value["runtime"] != "Rust"
            || value["name"] != "OrbitChat"
            || value["version"] != version.to_string()
        {
            return Err(error("Native package version/identity mismatch"));
        }
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Marker {
            schema: u32,
            name: String,
            runtime: String,
            version: String,
            files: Vec<archive::Entry>,
        }
        let marker: Marker =
            serde_json::from_slice(&marker).map_err(|_| error("Invalid owned-file inventory"))?;
        if marker.schema != 1
            || marker.name != "OrbitChat"
            || marker.runtime != "Rust"
            || marker.version != version.to_string()
        {
            return Err(error("Native inventory identity mismatch"));
        }
        let mut expected = BTreeMap::new();
        for entry in marker.files {
            if expected
                .insert(entry.path.clone(), (entry.size, entry.sha256))
                .is_some()
            {
                return Err(error("Duplicate owned inventory file"));
            }
        }
        let actual: BTreeMap<_, _> = inventory
            .files
            .iter()
            .filter(|entry| entry.path != "native-install.json")
            .map(|entry| (entry.path.clone(), (entry.size, entry.sha256.clone())))
            .collect();
        if expected != actual
            || !orbitchat_update_core::layout::windows_names(|name| expected.contains_key(name))
                .into_iter()
                .all(|name| expected.contains_key(name))
        {
            return Err(error("Native owned-file integrity mismatch"));
        }
        if matches!(
            config.profile,
            Profile::Production | Profile::PrivateSelfSigned
        ) {
            verify_windows_package_publisher_for_profile(
                path,
                config
                    .windows_publisher
                    .as_ref()
                    .ok_or_else(|| error("Production Windows publisher unavailable"))?,
                config.profile,
            )?;
        }
    } else {
        let decoder = zstd::Decoder::new(fs::File::open(path)?)?;
        let mut tar = tar::Archive::new(decoder);
        let mut identity = None;
        let mut pkginfo = None;
        for entry in tar.entries()? {
            let entry = entry?;
            let name = entry.path()?.to_string_lossy().into_owned();
            if name == "usr/share/orbitchat-rust/build-identity.json"
                || name == "usr/share/flint-chat/build-identity.json"
                || name == ".PKGINFO"
            {
                let mut bytes = Vec::new();
                entry.take(65537).read_to_end(&mut bytes)?;
                if bytes.len() > 65536 {
                    return Err(error("Arch identity exceeds bound"));
                }
                if name == ".PKGINFO" {
                    pkginfo = Some(bytes);
                } else {
                    if identity.as_ref().is_some_and(|prior| prior != &bytes) {
                        return Err(error("Conflicting Arch build identities"));
                    }
                    identity = Some(bytes);
                }
            }
        }
        build_identity(
            &identity.ok_or_else(|| error("Actual Arch build identity missing"))?,
            config,
            version,
        )?;
        let info =
            String::from_utf8(pkginfo.ok_or_else(|| error("Arch package metadata missing"))?)
                .map_err(|_| error("Invalid Arch metadata"))?;
        let names: Vec<_> = info
            .lines()
            .filter_map(|line| line.strip_prefix("pkgname = "))
            .collect();
        let versions: Vec<_> = info
            .lines()
            .filter_map(|line| line.strip_prefix("pkgver = "))
            .collect();
        if (names != ["orbitchat-rust"] && names != ["flint-chat"])
            || versions.len() != 1
            || versions[0].rsplit_once('-').map(|(value, _)| value)
                != Some(version.to_string().as_str())
        {
            return Err(error("Arch package name/version mismatch"));
        }
    }
    Ok(())
}
pub struct ReleaseSpec<'a> {
    pub version: &'a semver::Version,
    pub minimum: &'a semver::Version,
    pub hours: i64,
}
pub fn create(
    config: &Configuration,
    key: &SigningKey,
    key_id: &str,
    spec: ReleaseSpec<'_>,
    windows: &Path,
    arch: Option<&Path>,
) -> Result<Vec<u8>> {
    create_platforms(config, key, key_id, spec, Some(windows), arch)
}
pub fn create_platforms(
    config: &Configuration,
    key: &SigningKey,
    key_id: &str,
    spec: ReleaseSpec<'_>,
    windows: Option<&Path>,
    arch: Option<&Path>,
) -> Result<Vec<u8>> {
    let ReleaseSpec {
        version,
        minimum,
        hours,
    } = spec;
    if config.profile == Profile::Development
        || hours <= 0
        || hours > 720
        || minimum.cmp_precedence(version).is_gt()
    {
        return Err(error("Invalid release authority/version/validity"));
    }
    let trust = config
        .trust()?
        .ok_or_else(|| error("Public release trust is unavailable"))?;
    let public = key
        .verifying_key()
        .to_public_key_der()
        .map_err(|_| error("Signing material is invalid"))?;
    if trust.keys.get(key_id).map(Vec::as_slice) != Some(public.as_bytes()) {
        return Err(error("Signing material does not match reviewed public key"));
    }
    if (windows.is_none() && arch.is_none())
        || (matches!(
            config.profile,
            Profile::Production | Profile::PrivateSelfSigned
        ) && (windows.is_none() || arch.is_none()))
    {
        return Err(error(
            "Signed release requires both native distributions; fixtures require an actual package",
        ));
    }
    let mut artifacts = BTreeMap::new();
    for (kind, path) in [
        (Distribution::WindowsZip, windows),
        (Distribution::LinuxPacman, arch),
    ] {
        if let Some(path) = path {
            let (_temporary, snapshot) = freeze(path)?;
            package(config, &snapshot, kind, version)?;
            let (size, sha256, sha512) = hashes(&snapshot)?;
            let url = trust
                .source()?
                .join(&format!("releases/{version}/{}", filename(path)?))
                .map_err(|_| error("Invalid immutable release URL"))?;
            trust.artifact_url(url.as_str())?;
            artifacts.insert(
                kind,
                Artifact {
                    url: url.into(),
                    size,
                    sha256,
                    sha512,
                },
            );
        }
    }
    let now = chrono::Utc::now();
    let payload = serde_json::to_value(Payload {
        schema_version: 2,
        release_version: version.clone(),
        minimum_supported_version: minimum.clone(),
        published_at: now,
        expires_at: now + chrono::Duration::hours(hours),
        channel: if version.pre.is_empty() {
            "stable"
        } else {
            "prerelease"
        }
        .into(),
        artifacts,
    })
    .map_err(|_| error("Invalid native metadata"))?;
    let signature = key.sign(&manifest::canonical_json(&payload)?);
    let bytes=serde_json::to_vec(&serde_json::json!({"keyId":key_id,"payload":payload,"signature":STANDARD.encode(signature.to_bytes())})).map_err(|_|error("Invalid signed metadata"))?;
    manifest::verify(&bytes, &trust, now)?;
    Ok(bytes)
}
fn open_root(path: &Path) -> Result<Dir> {
    orbitchat_update_core::release_fs::open(path, true)
}
fn historical(config: &Configuration, bytes: &[u8]) -> Result<manifest::VerifiedRelease> {
    if bytes.len() > manifest::MAX_MANIFEST {
        return Err(error("Historical manifest exceeds bound"));
    }
    let value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|_| error("Historical manifest corrupt"))?;
    let time = value["payload"]["publishedAt"]
        .as_str()
        .ok_or_else(|| error("Historical time missing"))?
        .parse::<chrono::DateTime<chrono::Utc>>()
        .map_err(|_| error("Historical time invalid"))?;
    manifest::verify(
        bytes,
        &config.trust()?.ok_or_else(|| error("No public trust"))?,
        time + chrono::Duration::seconds(1),
    )
}
pub fn refresh_manifest(
    config: &Configuration,
    key: &SigningKey,
    key_id: &str,
    previous: &[u8],
    hours: i64,
) -> Result<Vec<u8>> {
    if config.profile == Profile::Development || !(1..=720).contains(&hours) {
        return Err(error("Invalid rollback metadata authority/validity"));
    }
    let trust = config.trust()?.ok_or_else(|| error("No public trust"))?;
    let public = key
        .verifying_key()
        .to_public_key_der()
        .map_err(|_| error("Invalid signing material"))?;
    if trust.keys.get(key_id).map(Vec::as_slice) != Some(public.as_bytes()) {
        return Err(error("Signing material does not match public trust"));
    }
    let prior = historical(config, previous)?;
    // Use the prior key until an installed bridge release already trusts the new key.
    let envelope: serde_json::Value =
        serde_json::from_slice(previous).map_err(|_| error("Historical manifest corrupt"))?;
    if envelope["keyId"] != key_id {
        return Err(error("Rollback renewal requires the retained signing key"));
    }
    let mut payload = prior.payload().clone();
    let now = chrono::Utc::now();
    if now < payload.published_at {
        return Err(error("Rollback renewal clock regression"));
    }
    payload.published_at = now;
    payload.expires_at = now + chrono::Duration::hours(hours);
    let payload = serde_json::to_value(payload).map_err(|_| error("Invalid renewed metadata"))?;
    let signature = key.sign(&manifest::canonical_json(&payload)?);
    let signed=serde_json::to_vec(&serde_json::json!({"keyId":key_id,"payload":payload,"signature":STANDARD.encode(signature.to_bytes())})).map_err(|_|error("Invalid renewed envelope"))?;
    manifest::verify(&signed, &trust, now)?;
    Ok(signed)
}
pub fn publish_rollback(
    config: &Configuration,
    signed: &[u8],
    path: &Path,
    expected: &str,
) -> Result<()> {
    if config.profile == Profile::Development {
        return Err(error("Development publication disabled"));
    }
    let trust = config.trust()?.ok_or_else(|| error("No public trust"))?;
    let release = manifest::verify(signed, &trust, chrono::Utc::now())?;
    let root = open_root(path)?;
    let lock = root
        .open_with(
            ".publication.lock",
            orbitchat_update_core::release_fs::options()
                .read(true)
                .write(true)
                .create(true),
        )?
        .into_std();
    lock.try_lock()
        .map_err(|_| error("Another publisher owns the feed"))?;
    let releases = root.open_dir_nofollow("releases")?;
    let dir = releases.open_dir_nofollow(release.payload().release_version.to_string())?;
    let old = read(&dir, "native-update-manifest.json")?
        .ok_or_else(|| error("Retained rollback metadata missing"))?;
    if sha256(&old) != expected {
        return Err(error("Stale rollback metadata compare-and-swap guard"));
    }
    let previous = historical(config, &old)?;
    let old_envelope: serde_json::Value =
        serde_json::from_slice(&old).map_err(|_| error("Prior rollback envelope invalid"))?;
    let new_envelope: serde_json::Value =
        serde_json::from_slice(signed).map_err(|_| error("Renewed rollback envelope invalid"))?;
    if old_envelope["keyId"] != new_envelope["keyId"] {
        return Err(error("Rollback renewal requires the retained signing key"));
    }
    let mut before =
        serde_json::to_value(previous.payload()).map_err(|_| error("Invalid prior metadata"))?;
    let mut after =
        serde_json::to_value(release.payload()).map_err(|_| error("Invalid renewal metadata"))?;
    for field in ["publishedAt", "expiresAt"] {
        before.as_object_mut().unwrap().remove(field);
        after.as_object_mut().unwrap().remove(field);
    }
    if before != after || release.payload().published_at < previous.payload().published_at {
        return Err(error("Rollback renewal may only refresh signed times"));
    }
    let pointer = format!(".manifest-{}", uuid::Uuid::new_v4());
    write_new(&dir, &pointer, signed)?;
    dir.rename(&pointer, &dir, "native-update-manifest.json")?;
    orbitchat_update_core::release_fs::sync(&dir)?;
    Ok(())
}
/// Renew only the signed current metadata; never rebuild or replace immutable objects.
pub fn publish_current(
    config: &Configuration,
    signed: &[u8],
    path: &Path,
    expected: &str,
) -> Result<()> {
    if config.profile == Profile::Development {
        return Err(error("Development publication disabled"));
    }
    let trust = config.trust()?.ok_or_else(|| error("No public trust"))?;
    let release = manifest::verify(signed, &trust, chrono::Utc::now())?;
    let root = open_root(path)?;
    let lock = root
        .open_with(
            ".publication.lock",
            orbitchat_update_core::release_fs::options()
                .read(true)
                .write(true)
                .create(true),
        )?
        .into_std();
    lock.try_lock()
        .map_err(|_| error("Another publisher owns the feed"))?;
    let old = read(&root, "native-update-manifest.json")?
        .ok_or_else(|| error("Current metadata missing"))?;
    if sha256(&old) != expected {
        return Err(error("Stale current metadata compare-and-swap guard"));
    }
    let previous = historical(config, &old)?;
    let old_envelope: serde_json::Value =
        serde_json::from_slice(&old).map_err(|_| error("Prior envelope invalid"))?;
    let new_envelope: serde_json::Value =
        serde_json::from_slice(signed).map_err(|_| error("Renewed envelope invalid"))?;
    let mut before =
        serde_json::to_value(previous.payload()).map_err(|_| error("Invalid prior metadata"))?;
    let mut after =
        serde_json::to_value(release.payload()).map_err(|_| error("Invalid renewed metadata"))?;
    for field in ["publishedAt", "expiresAt"] {
        before.as_object_mut().unwrap().remove(field);
        after.as_object_mut().unwrap().remove(field);
    }
    if before != after
        || old_envelope["keyId"] != new_envelope["keyId"]
        || release.payload().published_at < previous.payload().published_at
    {
        return Err(error(
            "Current renewal may only refresh signed times under the retained key",
        ));
    }
    let pointer = format!(".manifest-{}", uuid::Uuid::new_v4());
    write_new(&root, &pointer, signed)?;
    root.rename(&pointer, &root, "native-update-manifest.json")?;
    orbitchat_update_core::release_fs::sync(&root)?;
    Ok(())
}
fn read(dir: &Dir, name: &str) -> Result<Option<Vec<u8>>> {
    match dir.symlink_metadata(name) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
        Ok(meta) if !meta.is_file() || meta.file_type().is_symlink() => {
            Err(error("Publication object is not a regular file"))
        }
        Ok(meta) => {
            if meta.len() > manifest::MAX_MANIFEST as u64 {
                return Err(error("Publication metadata exceeds bound"));
            }
            orbitchat_update_core::release_fs::check(dir, name, false)?;
            let file = dir.open_with(
                name,
                orbitchat_update_core::release_fs::options().read(true),
            )?;
            let mut bytes = Vec::new();
            file.take(manifest::MAX_MANIFEST as u64 + 1)
                .read_to_end(&mut bytes)?;
            if bytes.len() > manifest::MAX_MANIFEST {
                return Err(error("Publication metadata exceeds bound"));
            }
            Ok(Some(bytes))
        }
    }
}
fn copy_verified(dir: &Dir, name: &str, path: &Path, expected: &Artifact) -> Result<()> {
    let mut input = fs::File::open(path)?;
    if dir.symlink_metadata(name).is_ok() {
        return Err(error("Immutable artifact already exists"));
    }
    let mut output = dir.open_with(
        name,
        orbitchat_update_core::release_fs::options()
            .write(true)
            .create_new(true),
    )?;
    let mut size = 0;
    let mut a = Sha256::new();
    let mut b = Sha512::new();
    let mut buf = [0; 65536];
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        size += n as u64;
        if size > expected.size {
            return Err(error("Artifact changed during publication"));
        }
        a.update(&buf[..n]);
        b.update(&buf[..n]);
        output.write_all(&buf[..n])?;
    }
    output.sync_all()?;
    if size != expected.size
        || format!("{:x}", a.finalize()) != expected.sha256
        || STANDARD.encode(b.finalize()) != expected.sha512
    {
        return Err(error("Artifact changed after signing"));
    }
    Ok(())
}
fn write_new(dir: &Dir, name: &str, bytes: &[u8]) -> Result<()> {
    let mut file = dir.open_with(
        name,
        orbitchat_update_core::release_fs::options()
            .write(true)
            .create_new(true),
    )?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

pub fn publish(
    config: &Configuration,
    signed: &[u8],
    windows: &Path,
    arch: Option<&Path>,
    root: &Path,
    expected_current: Option<&str>,
) -> Result<()> {
    publish_platforms(config, signed, Some(windows), arch, root, expected_current)
}
pub fn publish_platforms(
    config: &Configuration,
    signed: &[u8],
    windows: Option<&Path>,
    arch: Option<&Path>,
    root: &Path,
    expected_current: Option<&str>,
) -> Result<()> {
    if config.profile == Profile::Development {
        return Err(error("Development publication disabled"));
    }
    let trust = config
        .trust()?
        .ok_or_else(|| error("No reviewed release trust"))?;
    let release = manifest::verify(signed, &trust, chrono::Utc::now())?;
    if (windows.is_none() && arch.is_none())
        || (matches!(
            config.profile,
            Profile::Production | Profile::PrivateSelfSigned
        ) && (windows.is_none() || arch.is_none()))
    {
        return Err(error(
            "Signed release requires both native distributions; fixtures require an actual package",
        ));
    }
    let expected_set: std::collections::BTreeSet<_> = [
        (Distribution::WindowsZip, windows),
        (Distribution::LinuxPacman, arch),
    ]
    .into_iter()
    .filter_map(|(kind, path)| path.map(|_| kind))
    .collect();
    if expected_set != release.payload().artifacts.keys().copied().collect() {
        return Err(error("Signed/native distribution set mismatch"));
    }
    let root = open_root(root)?;
    let lock = root
        .open_with(
            ".publication.lock",
            orbitchat_update_core::release_fs::options()
                .read(true)
                .write(true)
                .create(true),
        )?
        .into_std();
    lock.try_lock()
        .map_err(|_| error("Another publisher owns the feed"))?;
    let old = read(&root, "native-update-manifest.json")?;
    let mut installed_publisher = None;
    match (&old, expected_current) {
        (Some(old), Some(expected)) if sha256(old) == expected => {}
        (None, None) => {}
        _ => return Err(error("Stale publication compare-and-swap guard")),
    }
    if let Some(old) = old {
        let value: serde_json::Value =
            serde_json::from_slice(&old).map_err(|_| error("Previous signed metadata corrupt"))?;
        let time = value["payload"]["publishedAt"]
            .as_str()
            .ok_or_else(|| error("Previous metadata time missing"))?
            .parse::<chrono::DateTime<chrono::Utc>>()
            .map_err(|_| error("Previous metadata time invalid"))?;
        let previous = manifest::verify(&old, &trust, time + chrono::Duration::seconds(1))?;
        let retained = root
            .open_dir_nofollow("releases")?
            .open_dir_nofollow(previous.payload().release_version.to_string())?;
        let rollback = read(&retained, "native-update-manifest.json")?
            .ok_or_else(|| error("Retained rollback metadata missing"))?;
        let rollback = manifest::verify(&rollback, &trust, chrono::Utc::now())
            .map_err(|_| error("Refresh signed rollback metadata before advancing the feed"))?;
        if rollback.payload().release_version != previous.payload().release_version
            || serde_json::to_value(&rollback.payload().artifacts).unwrap()
                != serde_json::to_value(&previous.payload().artifacts).unwrap()
        {
            return Err(error(
                "Retained rollback artifacts differ from previous release",
            ));
        }
        if matches!(
            config.profile,
            Profile::Production | Profile::PrivateSelfSigned
        ) {
            let envelope: serde_json::Value =
                serde_json::from_slice(signed).map_err(|_| error("Invalid envelope"))?;
            let id = envelope["keyId"]
                .as_str()
                .ok_or_else(|| error("Signing key identifier missing"))?;
            let artifact = previous
                .payload()
                .artifacts
                .get(&Distribution::WindowsZip)
                .ok_or_else(|| error("Previous native Windows package missing"))?;
            let url = trust.artifact_url(&artifact.url)?;
            let name = url
                .path_segments()
                .and_then(|mut parts| parts.next_back())
                .ok_or_else(|| error("Previous package filename missing"))?;
            orbitchat_update_core::release_fs::check(&retained, name, false)?;
            let mut file = retained
                .open_with(
                    name,
                    orbitchat_update_core::release_fs::options().read(true),
                )?
                .into_std();
            let mut hash = Sha256::new();
            let mut size = 0;
            let mut buf = [0; 65536];
            loop {
                let n = file.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                size += n as u64;
                if size > artifact.size {
                    return Err(error("Retained package exceeds bound"));
                }
                hash.update(&buf[..n]);
            }
            if size != artifact.size || format!("{:x}", hash.finalize()) != artifact.sha256 {
                return Err(error("Retained package hash mismatch"));
            }
            file.rewind()?;
            let mut archive =
                zip::ZipArchive::new(file).map_err(|_| error("Retained native archive invalid"))?;
            let mut identity = Vec::new();
            archive
                .by_name("build-identity.json")
                .map_err(|_| error("Retained build identity missing"))?
                .take(65537)
                .read_to_end(&mut identity)?;
            if identity.len() > 65536 {
                return Err(error("Retained build identity exceeds bound"));
            }
            let identity: serde_json::Value = serde_json::from_slice(&identity)
                .map_err(|_| error("Retained build identity invalid"))?;
            for role in ["application", "helper"] {
                let prior = config::parse_public(
                    &serde_json::to_vec(&identity[role]["update_trust_public"])
                        .map_err(|_| error("Retained public trust invalid"))?,
                )?;
                if prior.profile != config.profile {
                    return Err(error(
                        "Installed clients cannot change signed release trust profiles",
                    ));
                }
                if role == "application" {
                    installed_publisher = Some(
                        prior
                            .windows_publisher
                            .clone()
                            .ok_or_else(|| error("Installed Windows publisher policy missing"))?,
                    );
                }
                if prior.trust()?.and_then(|prior| prior.keys.get(id).cloned())
                    != trust.keys.get(id).cloned()
                {
                    return Err(error(
                        "Installed clients need a bridge release before signing-key rotation",
                    ));
                }
            }
        }
        if release
            .payload()
            .release_version
            .cmp_precedence(&previous.payload().release_version)
            .is_le()
            || release.payload().published_at < previous.payload().published_at
        {
            return Err(error("Publication downgrade/replay rejected"));
        }
    }
    root.create_dir_all("releases")?;
    let releases = root.open_dir_nofollow("releases")?;
    let version = release.payload().release_version.to_string();
    let existing = releases.symlink_metadata(&version).is_ok();
    let pending = if existing {
        version.clone()
    } else {
        format!(".pending-{}", uuid::Uuid::new_v4())
    };
    if !existing {
        releases.create_dir(&pending)?;
    }
    let stage = releases.open_dir_nofollow(&pending)?;
    if existing {
        if read(&stage, "native-update-manifest.json")?.as_deref() != Some(signed) {
            return Err(error("Immutable release manifest differs"));
        }
        let mut expected_names = vec!["native-update-manifest.json".to_owned()];
        for (kind, path) in [
            (Distribution::WindowsZip, windows),
            (Distribution::LinuxPacman, arch),
        ] {
            if let Some(path) = path {
                let name = filename(path)?;
                let artifact = release
                    .payload()
                    .artifacts
                    .get(&kind)
                    .ok_or_else(|| error("Distribution missing"))?;
                orbitchat_update_core::release_fs::check(&stage, &name, false)?;
                let mut input = stage.open_with(
                    &name,
                    orbitchat_update_core::release_fs::options().read(true),
                )?;
                let mut a = Sha256::new();
                let mut b = Sha512::new();
                let mut size = 0;
                let mut buf = [0; 65536];
                loop {
                    let n = input.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    size += n as u64;
                    if size > artifact.size {
                        return Err(error("Existing immutable artifact exceeds bound"));
                    }
                    a.update(&buf[..n]);
                    b.update(&buf[..n]);
                }
                if size != artifact.size
                    || format!("{:x}", a.finalize()) != artifact.sha256
                    || STANDARD.encode(b.finalize()) != artifact.sha512
                {
                    return Err(error("Existing immutable artifact differs"));
                }
                input.rewind()?;
                let (_temporary, snapshot) = freeze_reader(&mut input, &name)?;
                let (size, sha256, sha512) = hashes(&snapshot)?;
                if (size, sha256, sha512)
                    != (
                        artifact.size,
                        artifact.sha256.clone(),
                        artifact.sha512.clone(),
                    )
                {
                    return Err(error("Immutable artifact changed during resume"));
                }
                package(config, &snapshot, kind, &release.payload().release_version)?;
                if kind == Distribution::WindowsZip
                    && let Some(policy) = &installed_publisher
                {
                    verify_windows_package_publisher_for_profile(&snapshot, policy, config.profile).map_err(|_| {
                        error("Installed clients need a bridge release before certificate rotation")
                    })?;
                }
                let expected_url = trust
                    .source()?
                    .join(&format!("releases/{version}/{name}"))
                    .map_err(|_| error("Invalid immutable URL"))?;
                if artifact.url != expected_url.as_str() {
                    return Err(error("Existing immutable URL differs"));
                }
                expected_names.push(name);
            }
        }
        expected_names.sort();
        let mut actual_names = stage
            .entries()?
            .map(|item| item.map(|entry| entry.file_name().to_string_lossy().into_owned()))
            .collect::<std::io::Result<Vec<_>>>()?;
        actual_names.sort();
        if actual_names != expected_names {
            return Err(error("Unexpected immutable release file set"));
        }
    } else {
        for (kind, path) in [
            (Distribution::WindowsZip, windows),
            (Distribution::LinuxPacman, arch),
        ] {
            if let Some(path) = path {
                let (_temporary, snapshot) = freeze(path)?;
                package(config, &snapshot, kind, &release.payload().release_version)?;
                if kind == Distribution::WindowsZip
                    && let Some(policy) = &installed_publisher
                {
                    verify_windows_package_publisher_for_profile(&snapshot, policy, config.profile).map_err(|_| {
                        error("Installed clients need a bridge release before certificate rotation")
                    })?;
                }
                let expected = release
                    .payload()
                    .artifacts
                    .get(&kind)
                    .ok_or_else(|| error("Signed distribution missing"))?;
                let name = filename(path)?;
                let expected_url = trust
                    .source()?
                    .join(&format!("releases/{version}/{name}"))
                    .map_err(|_| error("Invalid immutable URL"))?;
                if expected.url != expected_url.as_str() {
                    return Err(error("Signed artifact URL substitution rejected"));
                }
                copy_verified(&stage, &name, &snapshot, expected)?;
            }
        }
        write_new(&stage, "native-update-manifest.json", signed)?;
        orbitchat_update_core::release_fs::sync(&stage)?;
        drop(stage);
        releases
            .rename(&pending, &releases, &version)
            .map_err(|e| {
                Error::new(
                    "publication",
                    format!("Immutable release rename failed: {e}"),
                )
            })?;
        orbitchat_update_core::release_fs::sync(&releases)?;
    }
    let pointer = format!(".manifest-{}", uuid::Uuid::new_v4());
    write_new(&root, &pointer, signed)?;
    root.rename(&pointer, &root, "native-update-manifest.json")
        .map_err(|e| Error::new("publication", format!("Signed pointer rename failed: {e}")))?;
    orbitchat_update_core::release_fs::sync(&root)?;
    Ok(())
}
