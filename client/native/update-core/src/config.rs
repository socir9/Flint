use crate::{Error, Result, manifest::Trust};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use std::collections::BTreeMap;
/// Public trust is part of the reviewed binary, never an environment override or
/// a downloaded key. No production source is configured in this migration PR.
pub fn embedded() -> Result<Option<Trust>> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Config {
        source: Option<String>,
        keys: BTreeMap<String, String>,
    }
    let config: Config = serde_json::from_str(include_str!("../update-trust.json"))
        .map_err(|e| Error::new("trust", e.to_string()))?;
    let Some(source) = config.source else {
        return Ok(None);
    };
    if config.keys.is_empty() {
        return Err(Error::new("trust", "Native feed has no trusted public key"));
    }
    let keys = config
        .keys
        .into_iter()
        .map(|(name, key)| {
            STANDARD
                .decode(key)
                .map(|key| (name, key))
                .map_err(|_| Error::new("trust", "Invalid embedded public key"))
        })
        .collect::<Result<_>>()?;
    let trust = Trust {
        source: source
            .parse()
            .map_err(|_| Error::new("trust", "Invalid embedded feed"))?,
        keys,
        allow_loopback_http: false,
    };
    trust.source()?;
    Ok(Some(trust))
}
