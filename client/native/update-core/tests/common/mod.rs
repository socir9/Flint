#![allow(dead_code)]
use base64::{Engine, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signer, SigningKey, pkcs8::EncodePublicKey};
use orbitchat_update_core::manifest::{self, Trust};
use serde_json::{Value, json};
use sha2::{Digest, Sha256, Sha512};
use std::collections::BTreeMap;
pub fn now() -> chrono::DateTime<chrono::Utc> {
    "2026-10-05T00:00:00Z".parse().unwrap()
}
pub fn trust(source: &str) -> Trust {
    let key = SigningKey::from_bytes(&[42; 32]);
    Trust {
        source: source.parse().unwrap(),
        keys: BTreeMap::from([(
            "fixture".into(),
            key.verifying_key()
                .to_public_key_der()
                .unwrap()
                .as_bytes()
                .to_vec(),
        )]),
        allow_loopback_http: true,
    }
}
pub fn payload(source: &str, data: &[u8]) -> Value {
    json!({"schemaVersion":2,"releaseVersion":"0.2.0","minimumSupportedVersion":"0.1.0","publishedAt":"2026-10-05T00:00:00Z","expiresAt":"2026-10-06T00:00:00Z","channel":"stable","artifacts":{"windows-zip":{"url":format!("{source}test.zip"),"size":data.len(),"sha256":format!("{:x}",Sha256::digest(data)),"sha512":STANDARD.encode(Sha512::digest(data))}}})
}
pub fn sign(payload: Value) -> Vec<u8> {
    let key = SigningKey::from_bytes(&[42; 32]);
    let signature = key.sign(&manifest::canonical_json(&payload).unwrap());
    serde_json::to_vec(&json!({"keyId":"fixture","payload":payload,"signature":STANDARD.encode(signature.to_bytes())})).unwrap()
}
pub fn release(source: &str, data: &[u8]) -> manifest::VerifiedRelease {
    manifest::verify(&sign(payload(source, data)), &trust(source), now()).unwrap()
}
