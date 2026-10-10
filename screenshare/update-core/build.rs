use base64::{Engine, engine::general_purpose::STANDARD};
use std::{env, fs, path::PathBuf};
#[path = "src/strict_json.rs"]
mod strict_json;
fn main() {
    println!("cargo:rerun-if-env-changed=ORBITCHAT_UPDATE_TRUST_FILE");
    let path = env::var_os("ORBITCHAT_UPDATE_TRUST_FILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("update-trust.json"));
    println!("cargo:rerun-if-changed={}", path.display());
    let bytes = fs::read(&path).expect("Public update trust file cannot be read");
    assert!(
        bytes.len() <= 65536,
        "Public update trust exceeds its bound"
    );
    let value = serde_json::from_slice::<strict_json::StrictJson>(&bytes)
        .expect("Public update trust is not unambiguous JSON")
        .0;
    let object = value
        .as_object()
        .expect("Public update trust must be an object");
    assert!(
        object.keys().all(|key| matches!(
            key.as_str(),
            "profile" | "source" | "keys" | "windowsPublisher"
        )),
        "Only public trust fields may be embedded"
    );
    let profile = match object.get("profile") {
        None => "development",
        Some(value) => value
            .as_str()
            .expect("Public trust profile must be a string"),
    };
    assert!(
        matches!(
            profile,
            "development" | "fixture" | "production" | "private-self-signed"
        ),
        "Unknown public trust profile"
    );
    if let Some(source) = object.get("source").filter(|value| !value.is_null()) {
        let source = url::Url::parse(source.as_str().expect("Public source must be a URL"))
            .expect("Invalid public feed URL");
        assert!(
            source.scheme() == "https"
                && source.username().is_empty()
                && source.password().is_none()
                && source.query().is_none()
                && source.fragment().is_none(),
            "Public HTTPS source must not contain credentials/query/fragment"
        );
        assert!(
            profile != "development",
            "Development updates must remain disabled"
        );
    }
    if let Some(publisher) = object
        .get("windowsPublisher")
        .filter(|value| !value.is_null())
    {
        let publisher = publisher
            .as_object()
            .expect("Public publisher must be an object");
        assert!(
            publisher
                .keys()
                .all(|key| matches!(key.as_str(), "name" | "thumbprints" | "requireTimestamp")),
            "Only public publisher fields may be embedded"
        );
        let name = publisher
            .get("name")
            .and_then(|value| value.as_str())
            .expect("Public publisher name missing");
        assert!(
            !name.is_empty()
                && name.len() <= 256
                && name.trim() == name
                && !name.chars().any(char::is_control),
            "Invalid public publisher name"
        );
        let thumbs = publisher
            .get("thumbprints")
            .and_then(|value| value.as_array())
            .expect("Public publisher roster missing");
        assert!(
            !thumbs.is_empty()
                && thumbs.len() <= 8
                && thumbs
                    .iter()
                    .all(|value| value.as_str().is_some_and(|thumb| thumb.len() == 40
                        && thumb.bytes().all(|byte| byte.is_ascii_hexdigit()))),
            "Invalid public publisher roster"
        );
        let timestamp = publisher
            .get("requireTimestamp")
            .and_then(|value| value.as_bool());
        assert!(
            timestamp.is_some() && (profile == "private-self-signed" || timestamp == Some(true)),
            "Production requires timestamp policy"
        );
    }
    let keys = object
        .get("keys")
        .and_then(serde_json::Value::as_object)
        .expect("Public update keys must be an object");
    assert!(
        keys.len() <= 16,
        "Public update key roster exceeds its bound"
    );
    assert!(
        profile != "development" || keys.is_empty(),
        "Development update keys must remain disabled"
    );
    if profile != "development" {
        assert!(
            !keys.is_empty() && object.get("source").is_some_and(|value| value.is_string()),
            "Release profile requires public source/keys"
        );
    }
    if matches!(profile, "production" | "private-self-signed") {
        assert!(
            object
                .get("windowsPublisher")
                .is_some_and(|value| value.is_object()),
            "Production publisher missing"
        );
    }
    for key in keys.values() {
        let der = key
            .as_str()
            .and_then(|key| STANDARD.decode(key).ok())
            .expect("Update key must be public Ed25519 SPKI");
        assert!(
            der.len() == 44
                && der[..12]
                    == [
                        0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0
                    ],
            "Private keys or non-Ed25519 SPKI must not be embedded"
        );
    }
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    fs::write(
        output.join("update-trust.json"),
        serde_json::to_vec(&value).unwrap(),
    )
    .expect("Public trust output cannot be written");
}
