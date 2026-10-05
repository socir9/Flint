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
    assert_eq!(
        PortableTransaction::open(&path, &trust)
            .unwrap()
            .recover()
            .unwrap(),
        Phase::Complete
    );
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
