mod common;
use orbitchat_update_core::{
    Error,
    install::{self, FailureNotice, Phase, PortableTransaction},
};
use std::{
    io::{Cursor, Write},
    path::Path,
};
fn installation(root: &Path, name: &str, version: &str) -> std::path::PathBuf {
    let path = root.join(name);
    std::fs::create_dir(&path).unwrap();
    std::fs::write(
        path.join("orbitchat.exe"),
        format!("native fixture {version}"),
    )
    .unwrap();
    std::fs::write(
        path.join("orbitchat-update.exe"),
        b"independent helper fixture",
    )
    .unwrap();
    install::write_marker(&path, version.parse().unwrap()).unwrap();
    path
}
fn package(path: &Path) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let [app, helper] =
        orbitchat_update_core::layout::windows_names(|name| path.join(name).is_file());
    for name in [app, helper, "native-install.json"] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(&std::fs::read(path.join(name)).unwrap())
            .unwrap();
    }
    zip.finish().unwrap().into_inner()
}
#[tokio::test]
async fn preparation_from_store_checks_floor_and_bytes_before_creating_a_transaction() {
    let temp = tempfile::tempdir().unwrap();
    let old = installation(temp.path(), "app", "0.1.0");
    let new = installation(temp.path(), "release", "0.2.0");
    let bytes = package(&new);
    let (store, staged, trust) = common::staged(temp.path(), bytes.clone()).await;
    let path = temp
        .path()
        .join("updates")
        .join(staged.id.to_string())
        .join("package");
    let mut bad = bytes.clone();
    bad[0] ^= 1;
    std::fs::write(&path, bad).unwrap();
    let prepare = || PortableTransaction::prepare_from_store(&store, staged.id, &old, &trust);
    assert_eq!(prepare().err().unwrap().code, "hash");
    std::fs::write(path, bytes).unwrap();
    let transaction = prepare().unwrap();
    assert_eq!(transaction.state(), Phase::Prepared);
    drop(transaction);
    store.raise_floor(&"0.3.0".parse().unwrap()).unwrap();
    assert_eq!(prepare().err().unwrap().code, "downgrade");
    assert_eq!(
        std::fs::read(old.join("orbitchat.exe")).unwrap(),
        b"native fixture 0.1.0"
    );
}

#[tokio::test]
async fn verified_package_replaces_complete_tree_and_preserves_previous() {
    let temp = tempfile::tempdir().unwrap();
    let old = installation(temp.path(), "app", "0.1.0");
    let new = installation(temp.path(), "release", "0.2.0");
    let (store, staged, trust) = common::staged(temp.path(), package(&new)).await;
    let transaction = PortableTransaction::prepare(&staged, &old, &trust).unwrap();
    let helper = transaction.stage_helper().unwrap();
    assert!(!transaction.helper_ready(42).unwrap());
    transaction.acknowledge_helper(42).unwrap();
    assert!(transaction.helper_ready(42).unwrap());
    assert!(!transaction.helper_ready(43).unwrap());
    assert_eq!(
        std::fs::read(helper).unwrap(),
        b"independent helper fixture"
    );
    let path = transaction.path().to_path_buf();
    drop(transaction);
    let mut transaction = PortableTransaction::open(&path, &trust).unwrap();
    assert_eq!(
        transaction
            .apply(&trust, &store, |root| {
                assert_eq!(
                    std::fs::read_to_string(root.join("orbitchat.exe")).unwrap(),
                    "native fixture 0.2.0"
                );
                Ok(())
            })
            .unwrap(),
        Phase::Complete
    );
    assert_eq!(
        std::fs::read_to_string(path.join("old/orbitchat.exe")).unwrap(),
        "native fixture 0.1.0"
    );
    drop(transaction);
    assert_eq!(
        PortableTransaction::open(&path, &trust)
            .unwrap()
            .recover()
            .unwrap(),
        Phase::Complete
    );
}
#[tokio::test]
async fn one_installation_is_exclusive_across_independent_profile_stores() {
    let temp = tempfile::tempdir().unwrap();
    let old = installation(temp.path(), "app", "0.1.0");
    let new = installation(temp.path(), "release", "0.2.0");
    let (_store_a, stage_a, trust) = common::staged(temp.path(), package(&new)).await;
    let other = tempfile::tempdir().unwrap();
    let (_store_b, stage_b, trust_b) = common::staged(other.path(), package(&new)).await;
    let first = PortableTransaction::prepare(&stage_a, &old, &trust).unwrap();
    assert!(
        PortableTransaction::prepare(&stage_b, &old, &trust_b).is_err(),
        "different profile stores must not replace one installation concurrently"
    );
    let path = first.path().to_path_buf();
    assert!(
        PortableTransaction::open(&path, &trust).is_err(),
        "handoff must wait for its preparing owner to release the installation"
    );
    drop(first);
    assert!(PortableTransaction::open(&path, &trust).is_ok());
}
#[tokio::test]
async fn failed_health_rolls_back_without_lowering_observed_floor() {
    let temp = tempfile::tempdir().unwrap();
    let old = installation(temp.path(), "app", "0.1.0");
    let new = installation(temp.path(), "release", "0.2.0");
    let (store, staged, trust) = common::staged(temp.path(), package(&new)).await;
    let mut transaction = PortableTransaction::prepare(&staged, &old, &trust).unwrap();
    assert_eq!(
        transaction
            .apply(&trust, &store, |_| Err(Error::new(
                "startup",
                "Deliberate failed startup"
            )))
            .unwrap(),
        Phase::RolledBack
    );
    assert_eq!(
        std::fs::read_to_string(old.join("orbitchat.exe")).unwrap(),
        "native fixture 0.1.0"
    );
    assert_eq!(
        std::fs::read_to_string(transaction.path().join("failed/orbitchat.exe")).unwrap(),
        "native fixture 0.2.0"
    );
    assert_eq!(store.floor().unwrap().unwrap().to_string(), "0.2.0");
    assert_eq!(
        PortableTransaction::last_failure_for_install(&old, &trust, &"0.1.0".parse().unwrap())
            .unwrap(),
        Some(FailureNotice {
            version: "0.2.0".parse().unwrap(),
            code: "startup".into(),
            phase: Phase::Starting,
        }),
        "read-only failure lookup must work while the transaction still holds its lock"
    );
}
#[cfg(windows)]
#[tokio::test]
async fn held_windows_file_restores_previous_without_completing_or_removing_it() {
    use std::os::windows::fs::OpenOptionsExt;
    let temp = tempfile::tempdir().unwrap();
    let old = installation(temp.path(), "app", "0.1.0");
    let new = installation(temp.path(), "release", "0.2.0");
    let (store, stage, trust) = common::staged(temp.path(), package(&new)).await;
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(3)
        .open(old.join("orbitchat.exe"))
        .unwrap();
    let mut transaction = PortableTransaction::prepare(&stage, &old, &trust).unwrap();
    let phase = transaction
        .apply(&trust, &store, |_| {
            panic!("A locked package must not become the new installation")
        })
        .unwrap();
    assert_eq!(phase, Phase::RolledBack);
    assert_eq!(
        std::fs::read_to_string(old.join("orbitchat.exe")).unwrap(),
        "native fixture 0.1.0"
    );
    drop(held);
}
#[tokio::test]
async fn startup_acknowledgment_is_bound_to_phase_nonce_pid_version_and_trust() {
    let temp = tempfile::tempdir().unwrap();
    let old = installation(temp.path(), "app", "0.1.0");
    let new = installation(temp.path(), "release", "0.2.0");
    let (store, stage, trust) = common::staged(temp.path(), package(&new)).await;
    let mut transaction = PortableTransaction::prepare(&stage, &old, &trust).unwrap();
    let path = transaction.path().to_path_buf();
    assert!(PortableTransaction::startup_nonce_at(&path).is_err());
    let version = "0.2.0".parse().unwrap();
    let identity = "a".repeat(64);
    assert_eq!(transaction.apply(&trust,&store,|_| {
        let nonce=PortableTransaction::startup_nonce_at(&path)?;
        let mut receipt=serde_json::json!({"schema":1,"pid":42,"nonce":nonce.to_string(),"version":"0.2.0","update_trust_identity":identity});
        for field in ["nonce","version","update_trust_identity"] {
            let saved=receipt[field].clone();receipt[field]=serde_json::json!("wrong");
            std::fs::write(path.join("startup-ready.json"),serde_json::to_vec(&receipt).unwrap()).unwrap();
            assert!(!PortableTransaction::startup_ready_at(&path,42,&version,&identity)?);receipt[field]=saved;
        }
        std::fs::write(path.join("startup-ready.json"),serde_json::to_vec(&receipt).unwrap()).unwrap();
        assert!(!PortableTransaction::startup_ready_at(&path,43,&version,&identity)?);
        assert!(PortableTransaction::startup_ready_at(&path,42,&version,&identity)?);
        Err(Error::new("startup","Deliberate real-startup failure after detached health succeeds"))
    }).unwrap(),Phase::RolledBack);
    assert!(path.join("failure.json").is_file());
}
#[tokio::test]
async fn interruption_after_each_directory_rename_restores_previous() {
    for after_new in [false, true] {
        let temp = tempfile::tempdir().unwrap();
        let old = installation(temp.path(), "app", "0.1.0");
        let new = installation(temp.path(), "release", "0.2.0");
        let (_store, staged, trust) = common::staged(temp.path(), package(&new)).await;
        let transaction = PortableTransaction::prepare(&staged, &old, &trust).unwrap();
        let path = transaction.path().to_path_buf();
        drop(transaction);
        std::fs::rename(&old, path.join("old")).unwrap();
        if after_new {
            std::fs::rename(path.join("new"), &old).unwrap();
        }
        assert_eq!(
            PortableTransaction::open(&path, &trust)
                .unwrap()
                .recover()
                .unwrap(),
            Phase::RolledBack
        );
        assert_eq!(
            std::fs::read_to_string(old.join("orbitchat.exe")).unwrap(),
            "native fixture 0.1.0"
        );
    }
}
#[tokio::test]
async fn discovery_recovers_only_recognized_matching_transactions() {
    let temp = tempfile::tempdir().unwrap();
    let old = installation(temp.path(), "app", "0.1.0");
    let new = installation(temp.path(), "release", "0.2.0");
    let (_store, stage, trust) = common::staged(temp.path(), package(&new)).await;
    let transaction = PortableTransaction::prepare(&stage, &old, &trust).unwrap();
    transaction.acknowledge_helper(42).unwrap();
    let path = transaction.path().to_path_buf();
    assert!(PortableTransaction::interrupted_for_install(&old, &trust).is_err());
    drop(transaction);
    assert_eq!(
        PortableTransaction::interrupted_for_install(&old, &trust).unwrap(),
        Some(path.clone())
    );
    let copy = PortableTransaction::open(&path, &trust)
        .unwrap()
        .stage_recovery_helper()
        .unwrap();
    assert_eq!(std::fs::read(copy).unwrap(), b"independent helper fixture");
    std::fs::rename(&old, path.join("old")).unwrap();
    std::fs::rename(path.join("new"), &old).unwrap();
    let unknown = temp.path().join(".orbitchat-update-operator-data");
    std::fs::create_dir(&unknown).unwrap();
    std::fs::write(unknown.join("keep"), b"operator").unwrap();
    let report = PortableTransaction::recover_for_install(&old, &trust).unwrap();
    assert_eq!(report.len(), 1);
    assert_eq!(report[0].1, Phase::RolledBack);
    assert_eq!(std::fs::read(unknown.join("keep")).unwrap(), b"operator");
    assert_eq!(
        std::fs::read_to_string(old.join("orbitchat.exe")).unwrap(),
        "native fixture 0.1.0"
    );
}

#[tokio::test]
async fn unarmed_prepared_update_waits_for_later_but_armed_and_later_phases_recover() {
    let temp = tempfile::tempdir().unwrap();
    let old = installation(temp.path(), "app", "0.1.0");
    let new = installation(temp.path(), "release", "0.2.0");
    let (_store, stage, trust) = common::staged(temp.path(), package(&new)).await;
    let transaction = PortableTransaction::prepare(&stage, &old, &trust).unwrap();
    let path = transaction.path().to_path_buf();
    assert!(!path.join("helper-ready.json").exists());
    assert_eq!(
        PortableTransaction::interrupted_for_install(&old, &trust).unwrap(),
        None,
        "a preparation still owned by the app has not armed restart"
    );
    drop(transaction);
    assert_eq!(
        PortableTransaction::interrupted_for_install(&old, &trust).unwrap(),
        None,
        "Later must not trigger a recovery restart on the next app startup"
    );
    for phase in ["moving-old", "installing", "starting", "rolling-back"] {
        edit_failure_json(&path.join("journal.json"), |journal| {
            journal["phase"] = serde_json::json!(phase);
        });
        assert_eq!(
            PortableTransaction::interrupted_for_install(&old, &trust).unwrap(),
            Some(path.clone()),
            "{phase} must remain discoverable without a readiness marker"
        );
    }
    edit_failure_json(&path.join("journal.json"), |journal| {
        journal["phase"] = serde_json::json!("prepared");
    });
    let transaction = PortableTransaction::open(&path, &trust).unwrap();
    transaction.acknowledge_helper(42).unwrap();
    drop(transaction);
    assert_eq!(
        PortableTransaction::interrupted_for_install(&old, &trust).unwrap(),
        Some(path.clone()),
        "an acknowledged apply handoff remains recoverable before its first rename"
    );
    assert_eq!(
        std::fs::read_to_string(old.join("orbitchat.exe")).unwrap(),
        "native fixture 0.1.0"
    );
}

#[tokio::test]
async fn explicit_recovery_can_retire_a_prepared_update_without_handoff() {
    let temp = tempfile::tempdir().unwrap();
    let old = installation(temp.path(), "app", "0.1.0");
    let new = installation(temp.path(), "release", "0.2.0");
    let (_store, stage, trust) = common::staged(temp.path(), package(&new)).await;
    let transaction = PortableTransaction::prepare(&stage, &old, &trust).unwrap();
    let path = transaction.path().to_path_buf();
    drop(transaction);
    assert_eq!(
        PortableTransaction::recover_for_install(&old, &trust).unwrap(),
        vec![(path.clone(), Phase::RolledBack)]
    );
    assert!(path.join("new/orbitchat.exe").is_file());
    assert_eq!(
        std::fs::read_to_string(old.join("orbitchat.exe")).unwrap(),
        "native fixture 0.1.0"
    );
}

#[tokio::test]
async fn terminal_history_is_not_reopened_reported_or_rewritten() {
    for terminal in [Phase::Complete, Phase::RolledBack] {
        for archive_state in ["intact", "missing", "tampered"] {
            let temp = tempfile::tempdir().unwrap();
            let old = installation(temp.path(), "app", "0.1.0");
            let new = installation(temp.path(), "release", "0.2.0");
            let (store, stage, trust) = common::staged(temp.path(), package(&new)).await;
            let mut transaction = PortableTransaction::prepare(&stage, &old, &trust).unwrap();
            let path = transaction.path().to_path_buf();
            let phase = if terminal == Phase::Complete {
                transaction.apply(&trust, &store, |_| Ok(())).unwrap()
            } else {
                transaction.recover().unwrap()
            };
            assert_eq!(phase, terminal);
            drop(transaction);
            match archive_state {
                "missing" => std::fs::remove_file(path.join("package")).unwrap(),
                "tampered" => std::fs::write(path.join("package"), b"retained evidence").unwrap(),
                _ => {}
            }
            let journal = std::fs::read(path.join("journal.json")).unwrap();
            let metadata = std::fs::read(path.join("metadata-sync.json")).ok();
            let current = std::fs::read(old.join("orbitchat.exe")).unwrap();
            let archive = std::fs::read(path.join("package")).ok();
            assert!(
                PortableTransaction::recover_for_install(&old, &trust)
                    .unwrap()
                    .is_empty(),
                "terminal {terminal:?}/{archive_state} must not become recovery work"
            );
            assert_eq!(std::fs::read(path.join("journal.json")).unwrap(), journal);
            assert_eq!(
                std::fs::read(path.join("metadata-sync.json")).ok(),
                metadata
            );
            assert_eq!(std::fs::read(path.join("package")).ok(), archive);
            assert_eq!(std::fs::read(old.join("orbitchat.exe")).unwrap(), current);
            assert!(
                path.join(if terminal == Phase::Complete {
                    "old"
                } else {
                    "new"
                })
                .is_dir()
            );
        }
    }
}

#[tokio::test]
async fn terminal_history_does_not_hide_pending_recovery_or_its_lock() {
    let temp = tempfile::tempdir().unwrap();
    let old = installation(temp.path(), "app", "0.1.0");
    let new = installation(temp.path(), "release", "0.2.0");
    let (_store, stage, trust) = common::staged(temp.path(), package(&new)).await;
    let mut history = PortableTransaction::prepare(&stage, &old, &trust).unwrap();
    history.recover().unwrap();
    let history_path = history.path().to_path_buf();
    drop(history);
    std::fs::remove_file(history_path.join("package")).unwrap();
    let historical_journal = std::fs::read(history_path.join("journal.json")).unwrap();
    let pending = PortableTransaction::prepare(&stage, &old, &trust).unwrap();
    let pending_path = pending.path().to_path_buf();
    assert_eq!(
        PortableTransaction::recover_for_install(&old, &trust)
            .unwrap_err()
            .code,
        "busy"
    );
    drop(pending);
    std::fs::rename(&old, pending_path.join("old")).unwrap();
    std::fs::rename(pending_path.join("new"), &old).unwrap();
    assert_eq!(
        PortableTransaction::recover_for_install(&old, &trust).unwrap(),
        vec![(pending_path.clone(), Phase::RolledBack)]
    );
    assert_eq!(
        std::fs::read_to_string(old.join("orbitchat.exe")).unwrap(),
        "native fixture 0.1.0"
    );
    assert!(pending_path.join("failed/orbitchat.exe").exists());
    assert_eq!(
        std::fs::read(history_path.join("journal.json")).unwrap(),
        historical_journal
    );
    assert!(!history_path.join("package").exists());
}

#[tokio::test]
async fn untrusted_pending_journals_and_archives_never_mutate_the_installation() {
    for case in ["package", "signature", "schema", "target"] {
        let temp = tempfile::tempdir().unwrap();
        let old = installation(temp.path(), "app", "0.1.0");
        let new = installation(temp.path(), "release", "0.2.0");
        let (_store, stage, trust) = common::staged(temp.path(), package(&new)).await;
        let pending = PortableTransaction::prepare(&stage, &old, &trust).unwrap();
        let path = pending.path().to_path_buf();
        drop(pending);
        match case {
            "package" => std::fs::write(path.join("package"), b"tampered").unwrap(),
            "signature" => edit_failure_json(&path.join("manifest.json"), |value| {
                value["payload"]["releaseVersion"] = serde_json::json!("9.9.9");
            }),
            "schema" => edit_failure_json(&path.join("journal.json"), |value| {
                value["schema"] = serde_json::json!(2);
            }),
            "target" => edit_failure_json(&path.join("journal.json"), |value| {
                value["install_name"] = serde_json::json!("../app");
            }),
            _ => unreachable!(),
        }
        let journal = std::fs::read(path.join("journal.json")).unwrap();
        assert!(PortableTransaction::open(&path, &trust).is_err(), "{case}");
        assert!(
            PortableTransaction::recover_for_install(&old, &trust)
                .unwrap()
                .is_empty(),
            "{case}"
        );
        assert_eq!(std::fs::read(path.join("journal.json")).unwrap(), journal);
        assert_eq!(
            std::fs::read_to_string(old.join("orbitchat.exe")).unwrap(),
            "native fixture 0.1.0"
        );
        assert!(path.join("new/orbitchat.exe").is_file());
        assert!(!path.join("old").exists());
    }
}

#[tokio::test]
async fn terminal_phase_hint_cannot_authorize_a_changed_current_installation() {
    let temp = tempfile::tempdir().unwrap();
    let old = installation(temp.path(), "app", "0.1.0");
    let new = installation(temp.path(), "release", "0.2.0");
    let (_store, stage, trust) = common::staged(temp.path(), package(&new)).await;
    let pending = PortableTransaction::prepare(&stage, &old, &trust).unwrap();
    let path = pending.path().to_path_buf();
    drop(pending);
    edit_failure_json(&path.join("journal.json"), |value| {
        value["phase"] = serde_json::json!("complete");
    });
    std::fs::write(old.join("orbitchat.exe"), b"untrusted current executable").unwrap();
    assert!(
        PortableTransaction::recover_for_install(&old, &trust)
            .unwrap()
            .is_empty()
    );
    assert!(PortableTransaction::prepare(&stage, &old, &trust).is_err());
    assert_eq!(
        std::fs::read(old.join("orbitchat.exe")).unwrap(),
        b"untrusted current executable"
    );
    assert!(path.join("new/orbitchat.exe").is_file());
}

#[test]
fn malformed_or_foreign_terminal_journals_cannot_trigger_current_metadata_work() {
    for case in ["schema", "target", "other-installation", "unknown-field"] {
        let temp = tempfile::tempdir().unwrap();
        let app = installation(temp.path(), "app", "0.1.0");
        let path = failure_fixture(temp.path(), "0.2.0");
        edit_failure_json(&path.join("journal.json"), |value| {
            value["phase"] = serde_json::json!("complete");
            match case {
                "schema" => value["schema"] = serde_json::json!(2),
                "target" => value["install_name"] = serde_json::json!("../app"),
                "other-installation" => value["install_name"] = serde_json::json!("other"),
                "unknown-field" => value["unexpected"] = serde_json::json!(true),
                _ => unreachable!(),
            }
        });
        let journal = std::fs::read(path.join("journal.json")).unwrap();
        assert!(
            PortableTransaction::recover_for_install(
                &app,
                &common::trust("https://updates.example/native/")
            )
            .unwrap()
            .is_empty(),
            "{case}"
        );
        assert!(
            !temp.path().join(".orbitchat-install.lock").exists(),
            "{case}"
        );
        assert_eq!(std::fs::read(path.join("journal.json")).unwrap(), journal);
        assert!(!path.join("metadata-sync.json").exists());
        assert_eq!(
            std::fs::read_to_string(app.join("orbitchat.exe")).unwrap(),
            "native fixture 0.1.0"
        );
    }
}

#[tokio::test]
async fn cancelled_handoff_clears_only_its_own_receipt_and_keeps_preparation() {
    let temp = tempfile::tempdir().unwrap();
    let old = installation(temp.path(), "app", "0.1.0");
    let new = installation(temp.path(), "release", "0.2.0");
    let (_store, stage, trust) = common::staged(temp.path(), package(&new)).await;
    let transaction = PortableTransaction::prepare(&stage, &old, &trust).unwrap();
    let path = transaction.path().to_path_buf();
    let journal = std::fs::read(path.join("journal.json")).unwrap();
    transaction.acknowledge_helper(42).unwrap();
    transaction.clear_helper_ready(43).unwrap();
    assert!(transaction.helper_ready(42).unwrap());
    transaction.clear_helper_ready(42).unwrap();
    assert!(!transaction.helper_ready(42).unwrap());
    transaction.clear_helper_ready(42).unwrap();
    assert_eq!(std::fs::read(path.join("journal.json")).unwrap(), journal);
    assert!(path.join("new/orbitchat.exe").is_file());
    assert!(path.join("package").is_file());
    drop(transaction);
    assert!(
        PortableTransaction::interrupted_for_install(&old, &trust)
            .unwrap()
            .is_none()
    );
}
#[tokio::test]
async fn modified_or_unowned_installation_is_preserved() {
    let temp = tempfile::tempdir().unwrap();
    let old = installation(temp.path(), "app", "0.1.0");
    let new = installation(temp.path(), "release", "0.2.0");
    let (store, staged, trust) = common::staged(temp.path(), package(&new)).await;
    std::fs::write(old.join("operator.txt"), b"keep me").unwrap();
    assert!(PortableTransaction::prepare(&staged, &old, &trust).is_err());
    assert_eq!(std::fs::read(old.join("operator.txt")).unwrap(), b"keep me");
    std::fs::remove_file(old.join("operator.txt")).unwrap();
    let mut transaction = PortableTransaction::prepare(&staged, &old, &trust).unwrap();
    std::fs::write(transaction.path().join("new/orbitchat.exe"), b"tampered").unwrap();
    assert!(transaction.apply(&trust, &store, |_| Ok(())).is_err());
    assert_eq!(
        std::fs::read_to_string(old.join("orbitchat.exe")).unwrap(),
        "native fixture 0.1.0"
    );
}

fn failure_fixture(root: &Path, version: &str) -> std::path::PathBuf {
    let path = root.join(format!(".orbitchat-update-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&path).unwrap();
    let journal = serde_json::json!({
        "schema": 1, "install_name": "app", "previous_version": "0.1.0",
        "phase": "rolled-back", "previous": {"files": [], "bytes": 0}
    });
    std::fs::write(
        path.join("journal.json"),
        serde_json::to_vec(&journal).unwrap(),
    )
    .unwrap();
    std::fs::write(
        path.join("failure.json"),
        br#"{"schema":1,"code":"io","phase":"moving-old"}"#,
    )
    .unwrap();
    let mut payload = common::payload("https://updates.example/native/", b"no package is needed");
    payload["releaseVersion"] = serde_json::json!(version);
    payload["minimumSupportedVersion"] = serde_json::json!("0.0.1");
    payload["publishedAt"] = serde_json::json!("2020-01-01T00:00:00Z");
    payload["expiresAt"] = serde_json::json!("2020-01-02T00:00:00Z");
    std::fs::write(path.join("manifest.json"), common::sign(payload)).unwrap();
    path
}

fn edit_failure_json(path: &Path, edit: impl FnOnce(&mut serde_json::Value)) {
    let mut value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    edit(&mut value);
    std::fs::write(path, serde_json::to_vec(&value).unwrap()).unwrap();
}

#[test]
fn failure_notice_reads_historical_signed_metadata_without_package_or_mutations() {
    let temp = tempfile::tempdir().unwrap();
    let app = temp.path().join("app");
    let path = failure_fixture(temp.path(), "0.2.0");
    let before: Vec<_> = ["journal.json", "failure.json", "manifest.json"]
        .map(|name| (name, std::fs::read(path.join(name)).unwrap()))
        .into();
    let trust = common::trust("https://updates.example/native/");
    let notice =
        PortableTransaction::last_failure_for_install(&app, &trust, &"0.1.0".parse().unwrap())
            .unwrap()
            .unwrap();
    assert_eq!(
        notice,
        FailureNotice {
            version: "0.2.0".parse().unwrap(),
            code: "io".into(),
            phase: Phase::MovingOld,
        }
    );
    assert!(
        !app.exists(),
        "informational lookup must not create an installation"
    );
    assert!(!temp.path().join(".orbitchat-install.lock").exists());
    assert!(!path.join("package").exists());
    assert_eq!(std::fs::read_dir(&path).unwrap().count(), 3);
    for (name, bytes) in before {
        assert_eq!(std::fs::read(path.join(name)).unwrap(), bytes);
    }
}

#[test]
fn failure_notice_selects_latest_failure_time_not_highest_release_version() {
    let temp = tempfile::tempdir().unwrap();
    let older = failure_fixture(temp.path(), "0.3.0");
    let newer = failure_fixture(temp.path(), "0.2.0");
    for (path, seconds) in [(&older, 1_000), (&newer, 2_000)] {
        std::fs::OpenOptions::new()
            .write(true)
            .open(path.join("failure.json"))
            .unwrap()
            .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds))
            .unwrap();
    }
    let notice = PortableTransaction::last_failure_for_install(
        &temp.path().join("app"),
        &common::trust("https://updates.example/native/"),
        &"0.1.0".parse().unwrap(),
    )
    .unwrap()
    .unwrap();
    assert_eq!(notice.version, "0.2.0".parse().unwrap());
    assert!(older.exists() && newer.exists());
}

#[test]
fn failure_notice_ignores_unrelated_untrusted_and_malformed_records() {
    for case in [
        "other-installation",
        "completed",
        "prepared",
        "journal-schema",
        "prior-version",
        "missing-failure",
        "bad-failure-json",
        "unknown-code",
        "long-code",
        "invalid-phase",
        "failure-schema",
        "failure-extra-field",
        "invalid-signature",
        "same-target",
        "same-target-build",
        "older-target",
        "bad-journal-json",
        "bad-manifest-json",
        "missing-manifest",
        "unknown-directory",
        "non-directory",
        "oversized-failure",
        "oversized-manifest",
        "oversized-journal",
    ] {
        let temp = tempfile::tempdir().unwrap();
        let version = match case {
            "same-target" => "0.1.0",
            "same-target-build" => "0.1.0+new",
            "older-target" => "0.0.9",
            _ => "0.2.0",
        };
        let path = failure_fixture(temp.path(), version);
        match case {
            "other-installation" => edit_failure_json(&path.join("journal.json"), |v| {
                v["install_name"] = serde_json::json!("other-app");
            }),
            "completed" | "prepared" => edit_failure_json(&path.join("journal.json"), |v| {
                v["phase"] = serde_json::json!(if case == "completed" {
                    "complete"
                } else {
                    "prepared"
                });
            }),
            "journal-schema" => edit_failure_json(&path.join("journal.json"), |v| {
                v["schema"] = serde_json::json!(2);
            }),
            "prior-version" => edit_failure_json(&path.join("journal.json"), |v| {
                v["previous_version"] = serde_json::json!("0.0.8");
            }),
            "missing-failure" => std::fs::remove_file(path.join("failure.json")).unwrap(),
            "bad-failure-json" => std::fs::write(path.join("failure.json"), b"{").unwrap(),
            "unknown-code" | "long-code" => edit_failure_json(&path.join("failure.json"), |v| {
                v["code"] = serde_json::json!(if case == "long-code" {
                    "io".repeat(100)
                } else {
                    "C:/Users/private/error detail".into()
                });
            }),
            "invalid-phase" => edit_failure_json(&path.join("failure.json"), |v| {
                v["phase"] = serde_json::json!("arbitrary system message");
            }),
            "failure-schema" => edit_failure_json(&path.join("failure.json"), |v| {
                v["schema"] = serde_json::json!(2);
            }),
            "failure-extra-field" => edit_failure_json(&path.join("failure.json"), |v| {
                v["message"] = serde_json::json!("private detail");
            }),
            "invalid-signature" => edit_failure_json(&path.join("manifest.json"), |v| {
                v["payload"]["releaseVersion"] = serde_json::json!("9.9.9");
            }),
            "bad-journal-json" => std::fs::write(path.join("journal.json"), b"{").unwrap(),
            "bad-manifest-json" => std::fs::write(path.join("manifest.json"), b"{").unwrap(),
            "missing-manifest" => std::fs::remove_file(path.join("manifest.json")).unwrap(),
            "unknown-directory" => {
                std::fs::rename(&path, temp.path().join(".orbitchat-update-operator-data"))
                    .unwrap();
            }
            "non-directory" => {
                std::fs::rename(&path, temp.path().join("saved-evidence")).unwrap();
                std::fs::write(&path, b"operator file").unwrap();
            }
            "oversized-failure" => {
                std::fs::write(path.join("failure.json"), vec![b' '; 4097]).unwrap();
            }
            "oversized-manifest" => {
                std::fs::write(path.join("manifest.json"), vec![b' '; 256 * 1024 + 1]).unwrap();
            }
            "oversized-journal" => {
                std::fs::write(path.join("journal.json"), vec![b' '; 8 * 1024 * 1024 + 1]).unwrap();
            }
            "same-target" | "same-target-build" | "older-target" => {}
            _ => unreachable!(),
        }
        assert_eq!(
            PortableTransaction::last_failure_for_install(
                &temp.path().join("app"),
                &common::trust("https://updates.example/native/"),
                &"0.1.0".parse().unwrap(),
            )
            .unwrap(),
            None,
            "must ignore {case}"
        );
        assert!(
            std::fs::read_dir(temp.path()).unwrap().next().is_some(),
            "retain {case}"
        );
        assert!(!temp.path().join(".orbitchat-install.lock").exists());
    }
}

#[cfg(unix)]
#[test]
fn failure_notice_never_follows_journal_files_or_transaction_directory_links() {
    for leaf in [
        "journal.json",
        "failure.json",
        "manifest.json",
        "transaction",
    ] {
        let temp = tempfile::tempdir().unwrap();
        let external = tempfile::tempdir().unwrap();
        let path = failure_fixture(temp.path(), "0.2.0");
        if leaf == "transaction" {
            let external_path = external.path().join("transaction");
            std::fs::rename(&path, &external_path).unwrap();
            std::os::unix::fs::symlink(&external_path, &path).unwrap();
        } else {
            let external_file = external.path().join(leaf);
            std::fs::rename(path.join(leaf), &external_file).unwrap();
            std::os::unix::fs::symlink(&external_file, path.join(leaf)).unwrap();
        }
        assert_eq!(
            PortableTransaction::last_failure_for_install(
                &temp.path().join("app"),
                &common::trust("https://updates.example/native/"),
                &"0.1.0".parse().unwrap(),
            )
            .unwrap(),
            None,
            "must not follow {leaf}"
        );
    }
}

#[test]
fn failure_notice_limits_candidate_count_and_preserves_every_directory() {
    let temp = tempfile::tempdir().unwrap();
    for _ in 0..257 {
        std::fs::create_dir(
            temp.path()
                .join(format!(".orbitchat-update-{}", uuid::Uuid::new_v4())),
        )
        .unwrap();
    }
    let error = PortableTransaction::last_failure_for_install(
        &temp.path().join("app"),
        &common::trust("https://updates.example/native/"),
        &"0.1.0".parse().unwrap(),
    )
    .unwrap_err();
    assert_eq!(error.code, "journal");
    assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 257);
}

#[tokio::test]
async fn bridge_installs_flint_without_legacy_aliases_and_can_stage_next_helper() {
    let temp = tempfile::tempdir().unwrap();
    let old = installation(temp.path(), "app", "0.1.0");
    let new = temp.path().join("release");
    std::fs::create_dir(&new).unwrap();
    std::fs::write(new.join("Flint.exe"), b"Flint").unwrap();
    std::fs::write(new.join("Flint-update.exe"), b"new helper").unwrap();
    install::write_marker(&new, "0.2.0".parse().unwrap()).unwrap();
    let (store, staged, trust) = common::staged(temp.path(), package(&new)).await;
    let mut tx = PortableTransaction::prepare(&staged, &old, &trust).unwrap();
    assert!(tx.stage_helper().unwrap().ends_with("orbitchat-update.exe"));
    assert_eq!(
        tx.apply(&trust, &store, |_| Ok(())).unwrap(),
        Phase::Complete
    );
    assert!(!old.join("orbitchat.exe").exists());
    assert_eq!(std::fs::read(old.join("Flint.exe")).unwrap(), b"Flint");
    let helper = tx.stage_recovery_helper().unwrap();
    assert!(helper.ends_with("Flint-update.exe"));
    assert_eq!(std::fs::read(helper).unwrap(), b"new helper");
}
