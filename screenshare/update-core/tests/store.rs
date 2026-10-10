mod common;
use common::*;
use orbitchat_update_core::{
    manifest::{self, Availability},
    store::Store,
};
use serde_json::json;
#[test]
fn observed_floor_is_durable_monotonic_and_locked() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("updates");
    let store = Store::open(&path).unwrap();
    assert!(Store::open(&path).is_err());
    let current = "0.1.0".parse().unwrap();
    assert_eq!(
        store
            .observe(
                &current,
                &release("https://updates.invalid/native/", b"zip")
            )
            .unwrap(),
        Availability::Available
    );
    store.raise_floor(&current).unwrap();
    drop(store);
    let store = Store::open(&path).unwrap();
    assert_eq!(store.floor().unwrap().unwrap().to_string(), "0.2.0");
    let mut old = payload("https://updates.invalid/native/", b"zip");
    old["releaseVersion"] = json!("0.1.1");
    let old =
        manifest::verify(&sign(old), &trust("https://updates.invalid/native/"), now()).unwrap();
    assert_eq!(store.observe(&current, &old).unwrap_err().code, "downgrade");
}
#[test]
fn corrupt_floor_fails_closed_and_incompatible_observation_is_retained() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("updates");
    let store = Store::open(&path).unwrap();
    assert_eq!(
        store
            .observe(
                &"0.0.9".parse().unwrap(),
                &release("https://updates.invalid/native/", b"zip")
            )
            .unwrap(),
        Availability::Incompatible
    );
    assert_eq!(store.floor().unwrap().unwrap().to_string(), "0.2.0");
    drop(store);
    std::fs::write(path.join("version-floor.json"), b"broken").unwrap();
    assert!(Store::open(&path).unwrap().floor().is_err());
}
#[test]
fn redirected_store_is_rejected_without_modifying_target() {
    let temp = tempfile::tempdir().unwrap();
    let target = temp.path().join("target");
    std::fs::create_dir(&target).unwrap();
    let link = temp.path().join("redirect");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&target, &link).unwrap();
    #[cfg(windows)]
    {
        // Junctions do not require the symbolic-link privilege. Both paths are
        // owned test directories; PowerShell never deletes or moves a target.
        let output=std::process::Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-Command","New-Item -ItemType Junction -Path $env:OC_TEST_LINK -Target $env:OC_TEST_TARGET | Out-Null"]).env("OC_TEST_LINK",&link).env("OC_TEST_TARGET",&target).output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    assert!(Store::open(&link).is_err());
    assert_eq!(std::fs::read_dir(&target).unwrap().count(), 0);
    #[cfg(windows)]
    std::fs::remove_dir(&link).unwrap();
    #[cfg(unix)]
    std::fs::remove_file(&link).unwrap();
}
