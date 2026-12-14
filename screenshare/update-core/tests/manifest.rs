mod common;
use common::*;
use orbitchat_update_core::manifest::{self, Availability};
use serde_json::{Value, json};
const SOURCE: &str = "https://updates.example.invalid/native/";
#[test]
fn exact_thirty_days_is_accepted_but_longer_expired_and_unsigned_are_rejected() {
    let mut value = payload(SOURCE, b"zip");
    value["expiresAt"] = json!((now() + chrono::Duration::days(30)).to_rfc3339());
    let signed = sign(value.clone());
    assert!(manifest::verify(&signed, &trust(SOURCE), now()).is_ok());
    value["expiresAt"] =
        json!((now() + chrono::Duration::days(30) + chrono::Duration::seconds(1)).to_rfc3339());
    assert!(manifest::verify(&sign(value.clone()), &trust(SOURCE), now()).is_err());
    value["expiresAt"] = json!(now().to_rfc3339());
    assert!(manifest::verify(&sign(value), &trust(SOURCE), now()).is_err());
    let mut unsigned: Value = serde_json::from_slice(&signed).unwrap();
    unsigned["signature"] = json!("");
    assert!(
        manifest::verify(
            &serde_json::to_vec(&unsigned).unwrap(),
            &trust(SOURCE),
            now()
        )
        .is_err()
    );
}
#[test]
fn tampering_unknown_key_duplicate_keys_and_bad_encoding_are_rejected() {
    let signed = sign(payload(SOURCE, b"zip"));
    let mut v: Value = serde_json::from_slice(&signed).unwrap();
    v["payload"]["releaseVersion"] = json!("9.0.0");
    assert_eq!(
        manifest::verify(&serde_json::to_vec(&v).unwrap(), &trust(SOURCE), now())
            .unwrap_err()
            .code,
        "invalid-signature"
    );
    v["keyId"] = json!("attacker");
    assert_eq!(
        manifest::verify(&serde_json::to_vec(&v).unwrap(), &trust(SOURCE), now())
            .unwrap_err()
            .code,
        "unknown-key"
    );
    let duplicate = String::from_utf8(signed).unwrap().replace(
        "\"schemaVersion\":2",
        "\"schemaVersion\":2,\"schemaVersion\":2",
    );
    assert_eq!(
        manifest::verify(duplicate.as_bytes(), &trust(SOURCE), now())
            .unwrap_err()
            .code,
        "invalid-json"
    );
    v["keyId"] = json!("fixture");
    v["signature"] = json!("AQ==");
    assert!(manifest::verify(&serde_json::to_vec(&v).unwrap(), &trust(SOURCE), now()).is_err());
    assert!(
        manifest::verify(
            &vec![b' '; manifest::MAX_MANIFEST + 1],
            &trust(SOURCE),
            now()
        )
        .is_err()
    );
}
#[test]
fn signed_invalid_schema_expiry_channel_and_urls_are_rejected() {
    for (field, value) in [
        ("schemaVersion", json!(1)),
        ("expiresAt", json!("2026-10-04T00:00:00Z")),
        ("expiresAt", json!("2027-01-01T00:00:00Z")),
        ("publishedAt", json!("2026-10-05T00:06:00Z")),
        ("channel", json!("prerelease")),
        ("minimumSupportedVersion", json!("0.3.0")),
        ("unexpected", json!(true)),
    ] {
        let mut v = payload(SOURCE, b"zip");
        v[field] = value;
        assert!(
            manifest::verify(&sign(v), &trust(SOURCE), now()).is_err(),
            "{field}"
        );
    }
    for url in [
        "https://evil.invalid/native/a.zip",
        "http://updates.example.invalid/native/a.zip",
        "https://updates.example.invalid/out/a.zip",
        "https://user:secret@updates.example.invalid/native/a.zip",
        "https://updates.example.invalid/native/a.zip?token=x",
        "https://updates.example.invalid/native/a.zip#x",
        "https://updates.example.invalid/native/%2fother.zip",
    ] {
        let mut v = payload(SOURCE, b"zip");
        v["artifacts"]["windows-zip"]["url"] = json!(url);
        assert!(
            manifest::verify(&sign(v), &trust(SOURCE), now()).is_err(),
            "{url}"
        );
    }
}
#[test]
fn weak_or_malformed_public_keys_are_rejected() {
    let mut trusted = trust(SOURCE);
    // Valid Ed25519 SPKI prefix with the identity point (small order).
    let mut identity = vec![
        0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
    ];
    identity.extend([1]);
    identity.extend([0; 31]);
    trusted.keys.insert("fixture".into(), identity);
    assert!(manifest::verify(&sign(payload(SOURCE, b"zip")), &trusted, now()).is_err());
    trusted.keys.insert("fixture".into(), vec![0; 44]);
    assert!(manifest::verify(&sign(payload(SOURCE, b"zip")), &trusted, now()).is_err());
}
#[test]
fn version_precedence_and_minimum_are_preserved() {
    let release = release(SOURCE, b"zip");
    for (version, expected) in [
        ("0.0.9", Availability::Incompatible),
        ("0.1.0", Availability::Available),
        ("0.2.0+build", Availability::UpToDate),
        ("0.3.0", Availability::UpToDate),
    ] {
        assert_eq!(
            manifest::availability(&version.parse().unwrap(), &release),
            expected
        );
    }
}
#[test]
fn canonical_json_has_stable_nested_order_and_unicode() {
    let v: Value = serde_json::from_str(r#"{"z":[3,{"b":"日本語","a":"x\n\""}],"a":1}"#).unwrap();
    assert_eq!(
        String::from_utf8(manifest::canonical_json(&v).unwrap()).unwrap(),
        "{\"a\":1,\"z\":[3,{\"a\":\"x\\n\\\"\",\"b\":\"日本語\"}]}"
    );
}
#[test]
fn independently_signed_node_crypto_fixture_is_accepted() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let fixture: Value = serde_json::from_str(include_str!("fixtures/ed25519-node.json")).unwrap();
    let mut trusted = trust(SOURCE);
    trusted.keys.insert(
        "node-fixture".into(),
        STANDARD
            .decode(fixture["publicKeySpki"].as_str().unwrap())
            .unwrap(),
    );
    let bytes = serde_json::to_vec(&fixture["envelope"]).unwrap();
    assert!(manifest::verify(&bytes, &trusted, now()).is_ok());
}
