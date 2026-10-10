use orbitchat_update_core::install::{self, inspect_install_destination};
use std::path::{Path, PathBuf};

fn managed(parent: &Path) -> PathBuf {
    let root = parent.join("runtime");
    std::fs::create_dir_all(root.join("lib/new-version")).unwrap();
    std::fs::write(root.join("orbitchat.exe"), b"application N+1").unwrap();
    std::fs::write(root.join("orbitchat-update.exe"), b"helper N+1").unwrap();
    std::fs::write(
        root.join("lib/new-version/current.dll"),
        b"current dependency",
    )
    .unwrap();
    install::write_marker(&root, "0.2.0".parse().unwrap()).unwrap();
    root
}

#[test]
fn cleanup_uses_current_marker_and_preserves_sibling_profiles_and_uninstaller() {
    let temp = tempfile::tempdir().unwrap();
    let root = managed(temp.path());
    std::fs::create_dir(temp.path().join("profile")).unwrap();
    std::fs::write(temp.path().join("profile/preferences.json"), b"user state").unwrap();
    std::fs::write(temp.path().join("unins000.exe"), b"outside runtime").unwrap();
    let installation = inspect_install_destination(&root).unwrap().unwrap();
    assert_eq!(installation.version().to_string(), "0.2.0");
    installation.remove_owned().unwrap();
    assert!(!root.exists());
    assert_eq!(
        std::fs::read(temp.path().join("profile/preferences.json")).unwrap(),
        b"user state"
    );
    assert_eq!(
        std::fs::read(temp.path().join("unins000.exe")).unwrap(),
        b"outside runtime"
    );
}

#[test]
fn unknown_file_or_empty_directory_rejects_cleanup_before_mutation() {
    for unknown in ["operator.txt", "operator-directory"] {
        let temp = tempfile::tempdir().unwrap();
        let root = managed(temp.path());
        if unknown.ends_with(".txt") {
            std::fs::write(root.join(unknown), b"unowned").unwrap();
        } else {
            std::fs::create_dir(root.join(unknown)).unwrap();
        }
        assert!(inspect_install_destination(&root).is_err());
        assert!(root.join("orbitchat.exe").exists());
        assert!(root.join("native-install.json").exists());
        assert!(root.join(unknown).exists());
    }
}

#[test]
fn inspection_is_rechecked_before_removal_and_preserves_changed_namespace() {
    let temp = tempfile::tempdir().unwrap();
    let root = managed(temp.path());
    let installation = inspect_install_destination(&root).unwrap().unwrap();
    std::fs::write(root.join("new-user-data"), b"arrived after inspection").unwrap();
    assert!(installation.remove_owned().is_err());
    assert!(root.join("orbitchat.exe").exists());
    assert!(root.join("new-user-data").exists());
}

#[test]
fn fresh_destination_requires_existing_canonical_parent_and_creates_nothing() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("runtime");
    assert!(inspect_install_destination(&root).unwrap().is_none());
    assert!(!root.exists());
    assert!(inspect_install_destination(&temp.path().join("missing/runtime")).is_err());
    assert!(inspect_install_destination(Path::new("relative/runtime")).is_err());
    assert!(inspect_install_destination(&temp.path().join("../runtime")).is_err());
}

#[test]
fn changed_owned_file_and_unmanaged_directory_are_rejected() {
    let temp = tempfile::tempdir().unwrap();
    let root = managed(temp.path());
    std::fs::write(root.join("lib/new-version/current.dll"), b"tampered").unwrap();
    assert!(inspect_install_destination(&root).is_err());
    std::fs::remove_file(root.join("native-install.json")).unwrap();
    assert!(inspect_install_destination(&root).is_err());
}

#[test]
fn held_parent_lock_does_not_need_to_be_reacquired_by_lifecycle() {
    let temp = tempfile::tempdir().unwrap();
    let root = managed(temp.path());
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(temp.path().join(".orbitchat-install.lock"))
        .unwrap();
    lock.try_lock().unwrap();
    inspect_install_destination(&root)
        .unwrap()
        .unwrap()
        .remove_owned()
        .unwrap();
    assert!(!root.exists());
}

#[test]
fn marker_traversal_duplicate_and_reserved_names_cannot_authorize_removal() {
    for invalid in ["../outside", "lib/../../outside", "CON", "orbitchat.exe/"] {
        let temp = tempfile::tempdir().unwrap();
        let root = managed(temp.path());
        let marker_path = root.join("native-install.json");
        let mut marker: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&marker_path).unwrap()).unwrap();
        marker["files"][0]["path"] = invalid.into();
        std::fs::write(marker_path, serde_json::to_vec(&marker).unwrap()).unwrap();
        assert!(inspect_install_destination(&root).is_err(), "{invalid}");
        assert!(root.join("orbitchat.exe").exists());
    }
}

#[test]
fn hardlinked_owned_file_is_rejected_and_its_outside_alias_is_preserved() {
    let temp = tempfile::tempdir().unwrap();
    let root = managed(temp.path());
    let outside = temp.path().join("outside-hardlink");
    std::fs::hard_link(root.join("orbitchat.exe"), &outside).unwrap();
    assert!(inspect_install_destination(&root).is_err());
    assert_eq!(std::fs::read(outside).unwrap(), b"application N+1");
    assert!(root.join("native-install.json").exists());
}

#[cfg(windows)]
#[test]
fn locked_payload_file_rejects_removal_before_other_owned_files_are_deleted() {
    use std::os::windows::fs::OpenOptionsExt;
    let temp = tempfile::tempdir().unwrap();
    let root = managed(temp.path());
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(3)
        .open(root.join("orbitchat.exe"))
        .unwrap();
    assert!(
        inspect_install_destination(&root)
            .unwrap()
            .unwrap()
            .remove_owned()
            .is_err()
    );
    assert_eq!(
        std::fs::read(root.join("lib/new-version/current.dll")).unwrap(),
        b"current dependency"
    );
    assert!(root.join("native-install.json").exists());
    drop(held);
    inspect_install_destination(&root)
        .unwrap()
        .unwrap()
        .remove_owned()
        .unwrap();
    assert!(!root.exists());
}

#[cfg(windows)]
#[test]
fn root_and_nested_junctions_never_authorize_outside_file_removal() {
    fn junction(link: &Path, destination: &Path) {
        use std::os::windows::process::CommandExt;
        let output = std::process::Command::new("powershell.exe")
            .creation_flags(0x08000000)
            .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command",
                "New-Item -ItemType Junction -Path $env:ORBITCHAT_TEST_LINK -Target $env:ORBITCHAT_TEST_TARGET -ErrorAction Stop | Out-Null"])
            .env("ORBITCHAT_TEST_LINK", link).env("ORBITCHAT_TEST_TARGET", destination)
            .output().unwrap();
        assert!(
            output.status.success(),
            "junction fixture failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let temp = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("sentinel"), b"preserve outside").unwrap();
    let link = temp.path().join("runtime");
    junction(&link, outside.path());
    assert!(inspect_install_destination(&link).is_err());
    std::fs::remove_dir(&link).unwrap();
    let root = managed(temp.path());
    junction(&root.join("lib/redirect"), outside.path());
    assert!(inspect_install_destination(&root).is_err());
    assert_eq!(
        std::fs::read(outside.path().join("sentinel")).unwrap(),
        b"preserve outside"
    );
    assert!(root.join("orbitchat.exe").exists());
    std::fs::remove_dir(root.join("lib/redirect")).unwrap();
}
