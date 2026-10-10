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

#[test]
fn private_self_signed_requires_explicit_pinned_authority_and_allows_no_tsa() {
    let mut value = valid("private-self-signed");
    value["windowsPublisher"]["requireTimestamp"] = json!(false);
    let private = config::parse_public(&serde_json::to_vec(&value).unwrap()).unwrap();
    assert_eq!(private.profile.as_str(), "private-self-signed");
    assert!(private.trust().unwrap().is_some());
    assert!(!private.windows_publisher.unwrap().require_timestamp);
}

#[test]
fn private_self_signed_rejects_incomplete_or_unpinned_public_policy() {
    for mutation in [
        "keys",
        "publisher",
        "source",
        "http",
        "name",
        "thumbprints",
        "thumbprint",
        "private-key",
        "blanket-self-signed",
    ] {
        let mut value = valid("private-self-signed");
        value["windowsPublisher"]["requireTimestamp"] = json!(false);
        match mutation {
            "keys" => value["keys"] = json!({}),
            "publisher" => value["windowsPublisher"] = json!(null),
            "source" => value["source"] = json!(null),
            "http" => value["source"] = json!("http://localhost/native/"),
            "name" => value["windowsPublisher"]["name"] = json!(" OrbitChat"),
            "thumbprints" => value["windowsPublisher"]["thumbprints"] = json!([]),
            "thumbprint" => value["windowsPublisher"]["thumbprints"] = json!(["A".repeat(39)]),
            "private-key" => value["privateKey"] = json!("NEVER-EMBED-THIS"),
            _ => value["windowsPublisher"]["allowSelfSigned"] = json!(true),
        }
        assert!(
            config::parse_public(&serde_json::to_vec(&value).unwrap()).is_err(),
            "{mutation}"
        );
    }
}

#[test]
fn production_rejects_private_profile_overrides() {
    for field in ["allowSelfSigned", "privateSelfSigned", "privateKey"] {
        let mut value = valid("production");
        value[field] = json!(true);
        assert!(config::parse_public(&serde_json::to_vec(&value).unwrap()).is_err());
        let mut value = valid("production");
        value["windowsPublisher"][field] = json!(true);
        assert!(config::parse_public(&serde_json::to_vec(&value).unwrap()).is_err());
    }
}
