#![cfg(target_os = "linux")]
#[path = "../../update-core/tests/common/mod.rs"]
mod common;
use axum::{Router, routing::get};
use orbitchat_update::{arch::Pacman, process};
use orbitchat_update_core::{
    manifest::{self, Distribution, Trust},
    pacman::{Manager, Phase, Transaction},
    store::Store,
};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

fn command(command: &mut Command) -> Vec<u8> {
    process::output(command, Duration::from_secs(90)).unwrap()
}
fn fixture_package(root: &Path, version: &str, fail: bool) -> PathBuf {
    let build = root.join(version);
    std::fs::create_dir(&build).unwrap();
    for (name, identity) in [("app", "OrbitChat"), ("helper", "OrbitChat native updater")] {
        let info =
            json!({"name":identity,"runtime":"Rust","javascript_runtime":false,"version":version,"update_profile":"fixture","update_trust_identity":"a".repeat(64)})
                .to_string();
        let source = format!(
            r#"fn main(){{let args:Vec<_>=std::env::args().collect();match args.get(1).map(String::as_str){{Some("--build-info")=>println!("{{}}",{info:?}),Some("--verify-ui")=>{{}},Some("--verify-media")=>{{if {fail}{{std::process::exit(9)}}}},_=>std::process::exit(8)}}}}"#
        );
        let file = build.join(format!("{name}.rs"));
        std::fs::write(&file, source).unwrap();
        command(
            Command::new("rustc")
                .arg("--edition=2024")
                .arg(&file)
                .arg("-o")
                .arg(build.join(name)),
        );
    }
    let sums = ["app", "helper"]
        .map(|name| {
            format!(
                "'{:x}'",
                Sha256::digest(std::fs::read(build.join(name)).unwrap())
            )
        })
        .join(" ");
    let pkgbuild = format!(
        r#"pkgname=orbitchat-rust
pkgver={version}
pkgrel=1
pkgdesc='Owned native updater fixture; no physical devices'
arch=('x86_64')
license=('custom')
depends=('glibc' 'gcc-libs')
options=('!debug' '!strip')
source=('app' 'helper')
sha256sums=({sums})
package() {{
 install -Dm755 "$srcdir/app" "$pkgdir/usr/bin/orbitchat-rust"
 install -Dm755 "$srcdir/helper" "$pkgdir/usr/bin/orbitchat-update"
}}
"#
    );
    std::fs::write(build.join("PKGBUILD"), pkgbuild).unwrap();
    assert!(
        build
            .canonicalize()
            .unwrap()
            .starts_with(root.canonicalize().unwrap())
    );
    command(
        Command::new("chown")
            .args(["-R", "nobody:nobody"])
            .arg(&build),
    );
    command(
        Command::new("runuser")
            .args(["-u", "nobody", "--", "makepkg", "--noconfirm", "--nodeps"])
            .current_dir(&build),
    );
    let packages: Vec<_> = std::fs::read_dir(&build)
        .unwrap()
        .map(|p| p.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".pkg.tar.zst"))
        .collect();
    assert_eq!(packages.len(), 1);
    packages[0].clone()
}
fn release(
    source: &str,
    name: &str,
    version: &str,
    data: &[u8],
    trust: &Trust,
) -> manifest::VerifiedRelease {
    let mut payload = common::payload(source, data);
    let now = chrono::Utc::now();
    payload["releaseVersion"] = json!(version);
    payload["minimumSupportedVersion"] = json!("0.0.1");
    payload["publishedAt"] = json!((now - chrono::Duration::minutes(1)).to_rfc3339());
    payload["expiresAt"] = json!((now + chrono::Duration::days(1)).to_rfc3339());
    let mut artifact = payload["artifacts"]["windows-zip"].take();
    artifact["url"] = json!(format!("{source}{name}"));
    payload["artifacts"] = json!({"linux-pacman":artifact});
    manifest::verify(&common::sign(payload), trust, now).unwrap()
}
struct OwnedPackage;
impl Drop for OwnedPackage {
    fn drop(&mut self) {
        let result = Command::new("/usr/bin/pacman")
            .args(["-R", "--noconfirm", "--", "orbitchat-rust"])
            .output();
        if let Ok(result) = result {
            eprintln!("owned fixture uninstall: {}", result.status);
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "Requires a fresh owned Arch Docker container with ORBITCHAT_ISOLATED_UPDATER=1"]
async fn actual_pacman_install_start_rollback_interruption_and_uninstall() {
    assert!(Path::new("/.dockerenv").is_file());
    assert_eq!(std::env::var("ORBITCHAT_ISOLATED_UPDATER").unwrap(), "1");
    assert!(
        !Command::new("/usr/bin/pacman")
            .args(["-Q", "orbitchat-rust"])
            .output()
            .unwrap()
            .status
            .success(),
        "Refuse to replace an existing operator package"
    );
    let temp = tempfile::tempdir().unwrap();
    std::fs::set_permissions(temp.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
    let paths = [
        fixture_package(temp.path(), "0.1.0", false),
        fixture_package(temp.path(), "0.2.0", false),
        fixture_package(temp.path(), "0.3.0", true),
    ];
    let data: Vec<_> = paths.iter().map(|p| std::fs::read(p).unwrap()).collect();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let source = format!("http://{}/native/", listener.local_addr().unwrap());
    let trust = common::trust(&source);
    let releases: Vec<_> = data
        .iter()
        .enumerate()
        .map(|(i, bytes)| {
            release(
                &source,
                &format!("{i}.pkg.tar.zst"),
                &format!("0.{}.0", i + 1),
                bytes,
                &trust,
            )
        })
        .collect();
    let mut router = Router::new();
    for (i, bytes) in data.into_iter().enumerate() {
        router = router.route(
            &format!("/native/{i}.pkg.tar.zst"),
            get(move || {
                let bytes = bytes.clone();
                async move { bytes }
            }),
        );
    }
    let old_manifest = releases[0].envelope().to_vec();
    router = router.route(
        "/native/releases/0.1.0/native-update-manifest.json",
        get(move || {
            let bytes = old_manifest.clone();
            async move { bytes }
        }),
    );
    let server = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    let store_path = temp.path().join("updates");
    let store = Store::open(&store_path).unwrap();
    let cancel = tokio_util::sync::CancellationToken::new();
    let old = "0.1.0".parse().unwrap();
    let next = "0.2.0".parse().unwrap();
    let candidate = store
        .download(
            &old,
            &releases[1],
            Distribution::LinuxPacman,
            &trust,
            &cancel,
        )
        .await
        .unwrap();
    let rollback_manifest = orbitchat_update_core::download::fetch_rollback(&trust, &old, &cancel)
        .await
        .unwrap();
    let rollback = store
        .download_rollback(&old, &rollback_manifest, &trust, &cancel)
        .await
        .unwrap();
    assert!(
        store
            .staged(rollback.id, &trust, chrono::Utc::now())
            .is_err()
    );
    assert!(
        store
            .rollback_stage(rollback.id, &trust, chrono::Utc::now(), &next)
            .is_err()
    );
    store
        .rollback_stage(rollback.id, &trust, chrono::Utc::now(), &old)
        .unwrap();
    let mut manager = Pacman;
    manager.install(&paths[0]).unwrap();
    let cleanup = OwnedPackage;
    manager.health(&old).unwrap();
    println!(
        "VERIFY: makepkg produced three native fixture packages; actual pacman installed and started 0.1.0"
    );
    let state = temp.path().join("root-state");
    let mut transaction =
        Transaction::prepare(&candidate, &rollback, &state, &trust, &mut manager).unwrap();
    let transaction_path = transaction.path().to_path_buf();
    assert!(
        Transaction::open(&transaction_path, &trust).is_err(),
        "Root transaction lock must be exclusive"
    );
    transaction.validate_prepared(&trust, &mut manager).unwrap();
    // A user can defer a prepared update past either signed expiry. Preflight
    // must reject it while the owner is alive and before pacman changes anything.
    for stem in ["next", "previous"] {
        let manifest_path = transaction_path.join(format!("{stem}.json"));
        let original = std::fs::read(&manifest_path).unwrap();
        let mut envelope: serde_json::Value = serde_json::from_slice(&original).unwrap();
        let now = chrono::Utc::now();
        envelope["payload"]["publishedAt"] = json!((now - chrono::Duration::days(2)).to_rfc3339());
        envelope["payload"]["expiresAt"] = json!((now - chrono::Duration::days(1)).to_rfc3339());
        std::fs::write(&manifest_path, common::sign(envelope["payload"].take())).unwrap();
        assert_eq!(
            transaction
                .validate_prepared(&trust, &mut manager)
                .unwrap_err()
                .code,
            "expired"
        );
        assert_eq!(transaction.state(), Phase::Prepared);
        assert_eq!(manager.installed().unwrap(), old);
        std::fs::write(&manifest_path, original).unwrap();
    }
    transaction.acknowledge_helper(42).unwrap();
    transaction.clear_helper_ready(43).unwrap();
    assert!(Transaction::helper_ready_at(&transaction_path, 42).unwrap());
    transaction.clear_helper_ready(42).unwrap();
    assert!(!Transaction::helper_ready_at(&transaction_path, 42).unwrap());
    assert_eq!(transaction.state(), Phase::Prepared);
    transaction.validate_prepared(&trust, &mut manager).unwrap();
    assert_eq!(
        transaction.apply(&trust, &mut manager).unwrap(),
        Phase::Complete
    );
    drop(transaction);
    assert_eq!(manager.installed().unwrap(), next);
    assert_eq!(
        Transaction::open(&transaction_path, &trust)
            .unwrap()
            .recover(&trust, &mut manager)
            .unwrap(),
        Phase::Complete
    );
    println!("VERIFY: signed 0.2.0 package installed, native UI/media fixture commands passed");
    let broken = store
        .download(
            &next,
            &releases[2],
            Distribution::LinuxPacman,
            &trust,
            &cancel,
        )
        .await
        .unwrap();
    assert!(
        Transaction::prepare(&broken, &rollback, &state, &trust, &mut manager).is_err(),
        "Mismatched rollback cannot install"
    );
    let mut transaction =
        Transaction::prepare(&broken, &candidate, &state, &trust, &mut manager).unwrap();
    assert_eq!(
        transaction.apply(&trust, &mut manager).unwrap(),
        Phase::RolledBack
    );
    drop(transaction);
    assert_eq!(manager.installed().unwrap(), next);
    assert_eq!(store.floor().unwrap().unwrap().to_string(), "0.3.0");
    println!(
        "VERIFY: actual failed 0.3.0 media startup caused pacman rollback to 0.2.0; floor stayed 0.3.0"
    );
    let transaction =
        Transaction::prepare(&broken, &candidate, &state, &trust, &mut manager).unwrap();
    let transaction_path = transaction.path().to_path_buf();
    manager
        .install(&transaction_path.join("next.pkg.tar.zst"))
        .unwrap();
    drop(transaction);
    assert_eq!(
        Transaction::open(&transaction_path, &trust)
            .unwrap()
            .recover(&trust, &mut manager)
            .unwrap(),
        Phase::RolledBack
    );
    assert_eq!(manager.installed().unwrap(), next);
    println!(
        "VERIFY: interruption after pacman mutation recovered from durable root-owned journal"
    );
    server.abort();
    drop(store);
    drop(cleanup);
    assert!(!Path::new("/usr/bin/orbitchat-rust").exists());
    assert!(!Path::new("/usr/bin/orbitchat-update").exists());
    assert!(
        !Command::new("/usr/bin/pacman")
            .args(["-Q", "orbitchat-rust"])
            .output()
            .unwrap()
            .status
            .success()
    );
    println!(
        "PASS: actual pacman install/start/rollback/recovery/uninstall; no host devices, no signature-policy override"
    );
}
