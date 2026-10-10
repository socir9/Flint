//! Reviewed public trust is embedded at build time; no runtime feed/key override.
use crate::{
    Error, Result,
    manifest::{self, Trust},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use ed25519_dalek::{VerifyingKey, pkcs8::DecodePublicKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Profile {
    #[default]
    Development,
    Fixture,
    Production,
    PrivateSelfSigned,
}
impl Profile {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Development => "development",
            Self::Fixture => "fixture",
            Self::Production => "production",
            Self::PrivateSelfSigned => "private-self-signed",
        }
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WindowsPublisher {
    pub name: String,
    pub thumbprints: Vec<String>,
    pub require_timestamp: bool,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Configuration {
    #[serde(default)]
    pub profile: Profile,
    pub source: Option<String>,
    pub keys: BTreeMap<String, String>,
    #[serde(default)]
    pub windows_publisher: Option<WindowsPublisher>,
}
impl Configuration {
    pub fn trust(&self) -> Result<Option<Trust>> {
        let Some(source) = &self.source else {
            return Ok(None);
        };
        let keys = self
            .keys
            .iter()
            .map(|(name, key)| {
                STANDARD
                    .decode(key)
                    .map(|der| (name.clone(), der))
                    .map_err(|_| Error::new("trust", "Invalid public update key"))
            })
            .collect::<Result<_>>()?;
        let trust = Trust {
            source: source
                .parse()
                .map_err(|_| Error::new("trust", "Invalid public feed"))?,
            keys,
            allow_loopback_http: false,
        };
        trust.source()?;
        Ok(Some(trust))
    }
    pub fn identity(&self) -> Result<String> {
        let value =
            serde_json::to_value(self).map_err(|_| Error::new("trust", "Invalid public trust"))?;
        Ok(format!(
            "{:x}",
            Sha256::digest(manifest::canonical_json(&value)?)
        ))
    }
}
pub fn parse_public(bytes: &[u8]) -> Result<Configuration> {
    if bytes.len() > 65536 {
        return Err(Error::new("trust", "Public trust exceeds its bound"));
    }
    let strict: crate::strict_json::StrictJson =
        serde_json::from_slice(bytes).map_err(|_| Error::new("trust", "Malformed public trust"))?;
    let mut config: Configuration = serde_json::from_value(strict.0)
        .map_err(|_| Error::new("trust", "Unsupported public trust fields"))?;
    if config.keys.len() > 16 {
        return Err(Error::new("trust", "Too many public update keys"));
    }
    for (name, key) in &config.keys {
        if name.is_empty()
            || name.len() > 64
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        {
            return Err(Error::new("trust", "Invalid public key identifier"));
        }
        let der = STANDARD
            .decode(key)
            .map_err(|_| Error::new("trust", "Invalid public update key"))?;
        let public = VerifyingKey::from_public_key_der(&der)
            .map_err(|_| Error::new("trust", "Update key must be public Ed25519 SPKI"))?;
        if public.is_weak() || der.len() != 44 || STANDARD.encode(&der) != *key {
            return Err(Error::new("trust", "Invalid public update key"));
        }
    }
    match config.profile {
        Profile::Development if config.source.is_some() || !config.keys.is_empty() => {
            return Err(Error::new(
                "trust",
                "Development updates remain disabled; select an explicit release profile",
            ));
        }
        Profile::Production | Profile::PrivateSelfSigned | Profile::Fixture
            if config.source.is_none() || config.keys.is_empty() =>
        {
            return Err(Error::new(
                "trust",
                "Release profile requires a public feed and trusted keys",
            ));
        }
        _ => {}
    }
    if matches!(
        config.profile,
        Profile::Production | Profile::PrivateSelfSigned
    ) {
        let publisher = config
            .windows_publisher
            .as_mut()
            .ok_or_else(|| Error::new("trust", "Release requires Windows publisher policy"))?;
        if publisher.name.trim() != publisher.name
            || publisher.name.is_empty()
            || publisher.name.len() > 256
            || publisher.name.chars().any(char::is_control)
            || (config.profile == Profile::Production && !publisher.require_timestamp)
            || publisher.thumbprints.is_empty()
            || publisher.thumbprints.len() > 8
        {
            return Err(Error::new("trust", "Invalid release publisher policy"));
        }
        for thumbprint in &mut publisher.thumbprints {
            if thumbprint.len() != 40 || !thumbprint.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(Error::new("trust", "Invalid publisher thumbprint"));
            }
            *thumbprint = thumbprint.to_ascii_uppercase();
        }
        publisher.thumbprints.sort();
        publisher.thumbprints.dedup();
    }
    config.trust()?;
    Ok(config)
}
pub fn public() -> Result<Configuration> {
    parse_public(include_bytes!(concat!(
        env!("OUT_DIR"),
        "/update-trust.json"
    )))
}
pub fn embedded() -> Result<Option<Trust>> {
    public()?.trust()
}
pub fn profile() -> Result<Profile> {
    Ok(public()?.profile)
}
pub fn identity() -> Result<String> {
    public()?.identity()
}
