mod common;
use orbitchat_update_core::{
    Error,
    install::{self, Phase, PortableTransaction},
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
    for name in [
        "orbitchat.exe",
        "orbitchat-update.exe",
        "native-install.json",
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(&std::fs::read(path.join(name)).unwrap())
            .unwrap();
    }
    zip.finish().unwrap().into_inner()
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
