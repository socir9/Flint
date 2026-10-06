mod common;
use base64::{Engine, engine::general_purpose::STANDARD};
use orbitchat_update_core::config::{self, Profile};
use serde_json::json;

fn valid(profile: &str) -> serde_json::Value {
    let key = &common::trust("https://updates.example/native/").keys["fixture"];
    json!({"profile":profile,"source":"https://updates.example/native/","keys":{"release-key":STANDARD.encode(key)},
        "windowsPublisher":{"name":"OrbitChat","thumbprints":["A".repeat(40)],"requireTimestamp":true}})
}

#[test]
fn disabled_development_and_explicit_fixture_are_distinct() {
    let disabled = config::parse_public(br#"{"source":null,"keys":{}}"#).unwrap();
    assert_eq!(disabled.profile, Profile::Development);
    assert!(disabled.trust().unwrap().is_none());
    let fixture = config::parse_public(&serde_json::to_vec(&valid("fixture")).unwrap()).unwrap();
    assert_eq!(fixture.profile, Profile::Fixture);
    assert!(fixture.trust().unwrap().is_some());
}

#[test]
fn production_requires_complete_public_authority_without_weakening_https() {
    assert!(config::parse_public(&serde_json::to_vec(&valid("production")).unwrap()).is_ok());
    for mutation in ["keys", "publisher", "timestamp", "http", "credential"] {
        let mut value = valid("production");
        match mutation {
            "keys" => value["keys"] = json!({}),
            "publisher" => value
                .as_object_mut()
                .unwrap()
                .remove("windowsPublisher")
                .map(|_| ())
                .unwrap(),
            "timestamp" => value["windowsPublisher"]["requireTimestamp"] = json!(false),
            "http" => value["source"] = json!("http://localhost/native/"),
            _ => value["privateKey"] = json!("NEVER-EMBED-THIS"),
        }
        let result = config::parse_public(&serde_json::to_vec(&value).unwrap());
        assert!(result.is_err(), "{mutation}");
        assert!(
            !result
                .err()
                .unwrap()
                .to_string()
                .contains("NEVER-EMBED-THIS")
        );
    }
}
