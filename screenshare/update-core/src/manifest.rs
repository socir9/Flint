use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_MANIFEST: usize = 256 * 1024;
pub const MAX_ARTIFACT: u64 = 2 * 1024 * 1024 * 1024;
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Distribution {
    #[serde(rename = "windows-zip")]
    WindowsZip,
    #[serde(rename = "linux-pacman")]
    LinuxPacman,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Artifact {
    pub url: String,
    pub size: u64,
    pub sha256: String,
    pub sha512: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Payload {
    pub schema_version: u32,
    pub release_version: semver::Version,
    pub minimum_supported_version: semver::Version,
    pub published_at: chrono::DateTime<chrono::Utc>,
    pub expires_at: chrono::DateTime<chrono::Utc>,
    pub channel: String,
    pub artifacts: BTreeMap<Distribution, Artifact>,
}
#[derive(Clone, Debug)]
pub struct Trust {
    pub source: url::Url,
    pub keys: BTreeMap<String, Vec<u8>>,
    pub allow_loopback_http: bool,
}
#[derive(Debug, Clone)]
pub struct VerifiedRelease {
    pub(crate) payload: Payload,
    pub(crate) envelope: Vec<u8>,
}
impl VerifiedRelease {
    pub fn payload(&self) -> &Payload {
        &self.payload
    }
    pub fn envelope(&self) -> &[u8] {
        &self.envelope
    }
}
/// Protocol v2 has integer-only JSON numbers. Sorting is explicit and does not
/// depend on serde_json's optional preserve_order feature.
pub fn canonical_json(value: &serde_json::Value) -> Result<Vec<u8>> {
    fn write(value: &serde_json::Value, out: &mut String) -> Result<()> {
        use serde_json::Value;
        match value {
            Value::Object(values) => {
                out.push('{');
                let sorted: BTreeMap<_, _> = values.iter().collect();
                for (i, (key, value)) in sorted.into_iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(
                        &serde_json::to_string(key)
                            .map_err(|e| Error::new("json", e.to_string()))?,
                    );
                    out.push(':');
                    write(value, out)?;
                }
                out.push('}');
            }
            Value::Array(values) => {
                out.push('[');
                for (i, value) in values.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write(value, out)?;
                }
                out.push(']');
            }
            Value::Number(number) if number.as_u64().is_none_or(|n| n > 9_007_199_254_740_991) => {
                return Err(Error::new(
                    "invalid-schema",
                    "Manifest numbers must be nonnegative safe integers",
                ));
            }
            _ => out.push_str(
                &serde_json::to_string(value).map_err(|e| Error::new("json", e.to_string()))?,
            ),
        }
        Ok(())
    }
    let mut out = String::new();
    write(value, &mut out)?;
    Ok(out.into_bytes())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Envelope {
    key_id: String,
    payload: serde_json::Value,
    signature: String,
}

impl Trust {
    pub fn source(&self) -> Result<url::Url> {
        let mut source = self.source.clone();
        validate_url(&source, self.allow_loopback_http)?;
        if !source.path().ends_with('/') {
            source.set_path(&format!("{}/", source.path()));
        }
        Ok(source)
    }
    pub fn artifact_url(&self, value: &str) -> Result<url::Url> {
        if value.len() > 2048 {
            return Err(Error::new("invalid-artifact-url", "Update URL is too long"));
        }
        let url = url::Url::parse(value)
            .map_err(|_| Error::new("invalid-artifact-url", "Invalid update URL"))?;
        validate_url(&url, self.allow_loopback_http)?;
        let source = self.source()?;
        if url.origin() != source.origin() || !url.path().starts_with(source.path()) {
            return Err(Error::new(
                "invalid-artifact-url",
                "Update URL is outside the trusted feed",
            ));
        }
        Ok(url)
    }
}

fn validate_url(url: &url::Url, loopback: bool) -> Result<()> {
    let local = matches!(url.host_str(), Some("127.0.0.1" | "[::1]" | "localhost"));
    if !(url.scheme() == "https" || (loopback && local && url.scheme() == "http"))
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.path().contains('%')
    {
        return Err(Error::new(
            "invalid-artifact-url",
            "Update URL violates the source policy",
        ));
    }
    Ok(())
}

pub(crate) fn base64_exact(value: &str, size: usize) -> Result<Vec<u8>> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let bytes = STANDARD
        .decode(value)
        .map_err(|_| Error::new("encoding", "Invalid base64"))?;
    if bytes.len() != size || STANDARD.encode(&bytes) != value {
        return Err(Error::new(
            "encoding",
            "Noncanonical base64 or incorrect length",
        ));
    }
    Ok(bytes)
}

pub fn verify(
    bytes: &[u8],
    trust: &Trust,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<VerifiedRelease> {
    use ed25519_dalek::{Signature, VerifyingKey, pkcs8::DecodePublicKey};
    if bytes.len() > MAX_MANIFEST {
        return Err(Error::new("too-large", "Update manifest exceeds 256 KiB"));
    }
    trust.source()?;
    // StrictJson rejects duplicate keys at every nesting level before verification.
    let value: crate::strict_json::StrictJson =
        serde_json::from_slice(bytes).map_err(|e| Error::new("invalid-json", e.to_string()))?;
    let envelope: Envelope = serde_json::from_value(value.0)
        .map_err(|e| Error::new("invalid-envelope", e.to_string()))?;
    if envelope.key_id.is_empty()
        || envelope.key_id.len() > 64
        || !envelope
            .key_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return Err(Error::new("invalid-envelope", "Invalid key identifier"));
    }
    let key = trust
        .keys
        .get(&envelope.key_id)
        .ok_or_else(|| Error::new("unknown-key", "Untrusted update signing key"))?;
    let key = VerifyingKey::from_public_key_der(key)
        .map_err(|_| Error::new("unknown-key", "Invalid Ed25519 public key"))?;
    let signature = Signature::from_slice(&base64_exact(&envelope.signature, 64)?)
        .map_err(|_| Error::new("invalid-signature", "Invalid signature length"))?;
    key.verify_strict(&canonical_json(&envelope.payload)?, &signature)
        .map_err(|_| Error::new("invalid-signature", "Update signature verification failed"))?;
    let payload: Payload = serde_json::from_value(envelope.payload)
        .map_err(|e| Error::new("invalid-schema", e.to_string()))?;
    let invalid_version = payload.release_version.to_string().len() > 64
        || payload.minimum_supported_version.to_string().len() > 64
        || payload
            .minimum_supported_version
            .cmp_precedence(&payload.release_version)
            .is_gt();
    let channel_ok = match payload.channel.as_str() {
        "stable" => payload.release_version.pre.is_empty(),
        "prerelease" => !payload.release_version.pre.is_empty(),
        _ => false,
    };
    if payload.schema_version != 2 || payload.artifacts.is_empty() || invalid_version || !channel_ok
    {
        return Err(Error::new(
            "invalid-schema",
            "Unsupported native update schema, version or channel",
        ));
    }
    if payload.published_at > now + chrono::Duration::minutes(5)
        || payload.expires_at <= now
        || payload.expires_at <= payload.published_at
        || payload.expires_at - payload.published_at > chrono::Duration::days(30)
    {
        return Err(Error::new(
            "expired",
            "Update metadata is outside its validity window",
        ));
    }
    for artifact in payload.artifacts.values() {
        trust.artifact_url(&artifact.url)?;
        if artifact.size == 0
            || artifact.size > MAX_ARTIFACT
            || artifact.sha256.len() != 64
            || !artifact
                .sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(Error::new(
                "invalid-schema",
                "Invalid update size or SHA256",
            ));
        }
        base64_exact(&artifact.sha512, 64)?;
    }
    Ok(VerifiedRelease {
        payload,
        envelope: bytes.to_vec(),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Availability {
    Available,
    UpToDate,
    Incompatible,
}
pub fn availability(current: &semver::Version, release: &VerifiedRelease) -> Availability {
    if current
        .cmp_precedence(&release.payload.minimum_supported_version)
        .is_lt()
    {
        Availability::Incompatible
    } else if release
        .payload
        .release_version
        .cmp_precedence(current)
        .is_gt()
    {
        Availability::Available
    } else {
        Availability::UpToDate
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine, engine::general_purpose::STANDARD};
    use ed25519_dalek::{Signer, SigningKey, pkcs8::EncodePublicKey};
    #[test]
    fn valid_signed_native_release_is_accepted() {
        let key = SigningKey::from_bytes(&[42; 32]);
        let now: chrono::DateTime<chrono::Utc> = "2026-10-05T00:00:00Z".parse().unwrap();
        let payload = serde_json::json!({"schemaVersion":2,"releaseVersion":"0.2.0","minimumSupportedVersion":"0.1.0","publishedAt":"2026-10-05T00:00:00Z","expiresAt":"2026-10-06T00:00:00Z","channel":"stable","artifacts":{"windows-zip":{"url":"https://updates.example.invalid/native/test.zip","size":3,"sha256":"0".repeat(64),"sha512":STANDARD.encode([0;64])}}});
        let bytes = serde_json::to_vec(&payload).unwrap();
        let envelope=serde_json::to_vec(&serde_json::json!({"keyId":"fixture","payload":payload,"signature":STANDARD.encode(key.sign(&bytes).to_bytes())})).unwrap();
        let trust = Trust {
            source: "https://updates.example.invalid/native/".parse().unwrap(),
            keys: BTreeMap::from([(
                "fixture".into(),
                key.verifying_key()
                    .to_public_key_der()
                    .unwrap()
                    .as_bytes()
                    .to_vec(),
            )]),
            allow_loopback_http: false,
        };
        assert!(
            verify(&envelope, &trust, now).is_ok(),
            "valid signed fixture must be accepted"
        );
    }
}
