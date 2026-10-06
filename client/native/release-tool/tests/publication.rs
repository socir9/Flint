use base64::{Engine, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signer, SigningKey, pkcs8::EncodePublicKey};
use orbitchat_update_core::config;
use serde_json::json;
use std::{fs, io::Write};

#[test]
fn private_stable_default_uses_the_existing_inclusive_thirty_day_limit() {
    assert_eq!(
        orbitchat_release::default_validity_hours(config::Profile::PrivateSelfSigned),
        720
    );
    assert_eq!(
        orbitchat_release::default_validity_hours(config::Profile::Production),
        24
    );
    assert_eq!(
        orbitchat_release::default_validity_hours(config::Profile::Fixture),
        24
    );
}

#[test]
fn current_refresh_preserves_version_objects_and_rejects_stale_cas() {
    let temp = tempfile::tempdir().unwrap();
    let (cfg, key, package) = fixture(temp.path());
    let feed = temp.path().join("feed");
    let signed = orbitchat_release::create(
        &cfg,
        &key,
        "fixture",
        orbitchat_release::ReleaseSpec {
            version: &"0.1.1".parse().unwrap(),
            minimum: &"0.1.0".parse().unwrap(),
            hours: 24,
        },
        &package,
        None,
    )
    .unwrap();
    orbitchat_release::publish(&cfg, &signed, &package, None, &feed, None).unwrap();
    let renewed = orbitchat_release::refresh_manifest(&cfg, &key, "fixture", &signed, 720).unwrap();
    assert!(orbitchat_release::refresh_manifest(&cfg, &key, "fixture", &signed, 721).is_err());
    let prior: serde_json::Value = serde_json::from_slice(&signed).unwrap();
    let after: serde_json::Value = serde_json::from_slice(&renewed).unwrap();
    assert_eq!(
        prior["payload"]["releaseVersion"],
        after["payload"]["releaseVersion"]
    );
    assert_eq!(prior["payload"]["artifacts"], after["payload"]["artifacts"]);
    let immutable = fs::read(feed.join("releases/0.1.1/native.zip")).unwrap();
    assert!(orbitchat_release::publish_current(&cfg, &renewed, &feed, &"0".repeat(64)).is_err());
    assert_eq!(
        fs::read(feed.join("native-update-manifest.json")).unwrap(),
        signed
    );
    orbitchat_release::publish_current(&cfg, &renewed, &feed, &orbitchat_release::sha256(&signed))
        .unwrap();
    assert_eq!(
        fs::read(feed.join("native-update-manifest.json")).unwrap(),
        renewed
    );
    assert_eq!(
        fs::read(feed.join("releases/0.1.1/native.zip")).unwrap(),
        immutable
    );
    assert_eq!(
        fs::read(feed.join("releases/0.1.1/native-update-manifest.json")).unwrap(),
        signed
    );
}

fn fixture(temp: &std::path::Path) -> (config::Configuration, SigningKey, std::path::PathBuf) {
    let mut seed = [0; 32];
    getrandom::fill(&mut seed).unwrap();
    let key = SigningKey::from_bytes(&seed);
    let cfg=config::parse_public(&serde_json::to_vec(&json!({"profile":"fixture","source":"https://localhost/native/","keys":{"fixture":STANDARD.encode(key.verifying_key().to_public_key_der().unwrap().as_bytes())}})).unwrap()).unwrap();
    let path = temp.join("native.zip");
    let mut archive = zip::ZipWriter::new(fs::File::create(&path).unwrap());
    for name in ["orbitchat.exe", "orbitchat-update.exe"] {
        archive
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        archive
            .write_all(b"MZ only unit-test package data, never executed")
            .unwrap();
    }
    let data = b"MZ only unit-test package data, never executed";
    let identity = serde_json::to_vec(&json!({"application":{"name":"OrbitChat","runtime":"Rust","version":"0.1.1","update_profile":"fixture","update_trust_identity":cfg.identity().unwrap()},"helper":{"name":"OrbitChat native updater","runtime":"Rust","version":"0.1.1","update_profile":"fixture","update_trust_identity":cfg.identity().unwrap()}})).unwrap();
    archive
        .start_file(
            "build-identity.json",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
    archive.write_all(&identity).unwrap();
    let mut files:Vec<serde_json::Value>=["orbitchat.exe","orbitchat-update.exe"].map(|path|json!({"path":path,"size":data.len(),"sha256":orbitchat_release::sha256(data),"executable":false})).into();
    files.push(json!({"path":"build-identity.json","size":identity.len(),"sha256":orbitchat_release::sha256(&identity),"executable":false}));
    archive
        .start_file(
            "native-install.json",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
    archive.write_all(&serde_json::to_vec(&json!({"schema":1,"name":"OrbitChat","runtime":"Rust","version":"0.1.1","files":files})).unwrap()).unwrap();
    archive.finish().unwrap();
    (cfg, key, path)
}

#[test]
fn immutable_objects_precede_signed_pointer_and_stale_writer_cannot_win() {
    let temp = tempfile::tempdir().unwrap();
    let (cfg, key, package) = fixture(temp.path());
    let feed = temp.path().join("feed");
    let manifest = orbitchat_release::create(
        &cfg,
        &key,
        "fixture",
        orbitchat_release::ReleaseSpec {
            version: &"0.1.1".parse().unwrap(),
            minimum: &"0.1.0".parse().unwrap(),
            hours: 24,
        },
        &package,
        None,
    )
    .unwrap();
    orbitchat_release::publish(&cfg, &manifest, &package, None, &feed, None).unwrap();
    let current = fs::read(feed.join("native-update-manifest.json")).unwrap();
    assert_eq!(current, manifest);
    assert!(feed.join("releases/0.1.1/native.zip").is_file());
    let before = current.clone();
    assert!(orbitchat_release::publish(&cfg, &manifest, &package, None, &feed, None).is_err());
    assert_eq!(
        fs::read(feed.join("native-update-manifest.json")).unwrap(),
        before
    );
    fs::write(&package, b"changed after signing").unwrap();
    assert!(
        orbitchat_release::publish(
            &cfg,
            &manifest,
            &package,
            None,
            &feed,
            Some(&orbitchat_release::sha256(&before))
        )
        .is_err()
    );
    assert_eq!(
        fs::read(feed.join("native-update-manifest.json")).unwrap(),
        before
    );
}

#[test]
fn production_authority_rejects_fixture_packages_and_missing_second_platform() {
    let temp = tempfile::tempdir().unwrap();
    let (mut cfg, key, package) = fixture(temp.path());
    cfg.profile = config::Profile::Production;
    cfg.windows_publisher = Some(config::WindowsPublisher {
        name: "OrbitChat".into(),
        thumbprints: vec!["A".repeat(40)],
        require_timestamp: true,
    });
    assert!(
        orbitchat_release::create(
            &cfg,
            &key,
            "fixture",
            orbitchat_release::ReleaseSpec {
                version: &"0.1.1".parse().unwrap(),
                minimum: &"0.1.0".parse().unwrap(),
                hours: 24
            },
            &package,
            None
        )
        .is_err()
    );
    let invalid_arch = temp.path().join("not-used.pkg.tar.zst");
    let error = orbitchat_release::create(
        &cfg,
        &key,
        "fixture",
        orbitchat_release::ReleaseSpec {
            version: &"0.1.1".parse().unwrap(),
            minimum: &"0.1.0".parse().unwrap(),
            hours: 24,
        },
        &package,
        Some(&invalid_arch),
    )
    .unwrap_err();
    assert!(
        error.message.contains("profile/trust identity"),
        "{}",
        error.message
    );
}

#[test]
fn private_release_requires_both_platforms_before_opening_packages() {
    let temp = tempfile::tempdir().unwrap();
    let (mut cfg, key, _) = fixture(temp.path());
    cfg.profile = config::Profile::PrivateSelfSigned;
    cfg.windows_publisher = Some(config::WindowsPublisher {
        name: "OrbitChat Private Release".into(),
        thumbprints: vec!["A".repeat(40)],
        require_timestamp: false,
    });
    let missing = temp.path().join("missing.zip");
    let error = orbitchat_release::create(
        &cfg,
        &key,
        "fixture",
        orbitchat_release::ReleaseSpec {
            version: &"0.1.1".parse().unwrap(),
            minimum: &"0.1.0".parse().unwrap(),
            hours: 24,
        },
        &missing,
        None,
    )
    .unwrap_err();
    assert!(
        error.to_string().contains("both native distributions"),
        "{error}"
    );
}

#[test]
fn private_publication_cannot_promote_a_single_fixture_platform() {
    let temp = tempfile::tempdir().unwrap();
    let (mut cfg, key, package) = fixture(temp.path());
    let signed = orbitchat_release::create(
        &cfg,
        &key,
        "fixture",
        orbitchat_release::ReleaseSpec {
            version: &"0.1.1".parse().unwrap(),
            minimum: &"0.1.0".parse().unwrap(),
            hours: 24,
        },
        &package,
        None,
    )
    .unwrap();
    cfg.profile = config::Profile::PrivateSelfSigned;
    cfg.windows_publisher = Some(config::WindowsPublisher {
        name: "OrbitChat Private Release".into(),
        thumbprints: vec!["A".repeat(40)],
        require_timestamp: false,
    });
    let feed = temp.path().join("feed");
    let error = orbitchat_release::publish(&cfg, &signed, &package, None, &feed, None).unwrap_err();
    assert!(
        error.to_string().contains("both native distributions"),
        "{error}"
    );
    assert!(!feed.exists());
    assert!(
        orbitchat_release::verify_windows_package_publisher_for_profile(
            &package,
            cfg.windows_publisher.as_ref().unwrap(),
            config::Profile::PrivateSelfSigned,
        )
        .is_err()
    );
    assert!(
        orbitchat_release::verify_windows_package_publisher_for_profile(
            &package,
            cfg.windows_publisher.as_ref().unwrap(),
            config::Profile::Fixture,
        )
        .is_err()
    );
}

#[cfg(windows)]
#[test]
#[ignore = "Requires an actual private signed PE and exact public Root/TrustedPublisher certificates"]
fn real_private_package_requires_current_and_prior_certificate_rosters() {
    let file = std::path::PathBuf::from(
        std::env::var_os("ORBITCHAT_PRIVATE_AUTHENTICODE_FIXTURE_FILE").unwrap(),
    );
    let thumbprint = std::env::var("ORBITCHAT_PRIVATE_AUTHENTICODE_FIXTURE_THUMBPRINT").unwrap();
    let temp = tempfile::tempdir().unwrap();
    let zip = temp.path().join("private-policy.zip");
    let mut archive = zip::ZipWriter::new(fs::File::create(&zip).unwrap());
    for name in ["orbitchat.exe", "orbitchat-update.exe"] {
        archive
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::copy(&mut fs::File::open(&file).unwrap(), &mut archive).unwrap();
    }
    archive.finish().unwrap();
    let mut prior = config::WindowsPublisher {
        name: "OrbitChat Private Release".into(),
        thumbprints: vec![thumbprint],
        require_timestamp: false,
    };
    let mut overlap = prior.clone();
    overlap.thumbprints.push("A".repeat(40));
    for policy in [&prior, &overlap] {
        orbitchat_release::verify_windows_package_publisher_for_profile(
            &zip,
            policy,
            config::Profile::PrivateSelfSigned,
        )
        .unwrap();
    }
    prior.thumbprints = vec!["A".repeat(40)];
    assert!(
        orbitchat_release::verify_windows_package_publisher_for_profile(
            &zip,
            &prior,
            config::Profile::PrivateSelfSigned
        )
        .is_err()
    );
    assert!(orbitchat_release::verify_windows_package_publisher(&zip, &overlap).is_err());
}

#[test]
fn publication_lock_and_linked_feed_preserve_current_pointer() {
    let temp = tempfile::tempdir().unwrap();
    let (cfg, key, package) = fixture(temp.path());
    let feed = temp.path().join("feed");
    let manifest = orbitchat_release::create(
        &cfg,
        &key,
        "fixture",
        orbitchat_release::ReleaseSpec {
            version: &"0.1.1".parse().unwrap(),
            minimum: &"0.1.0".parse().unwrap(),
            hours: 24,
        },
        &package,
        None,
    )
    .unwrap();
    std::fs::create_dir(&feed).unwrap();
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(feed.join(".publication.lock"))
        .unwrap();
    lock.try_lock().unwrap();
    assert!(orbitchat_release::publish(&cfg, &manifest, &package, None, &feed, None).is_err());
    assert!(!feed.join("native-update-manifest.json").exists());
    drop(lock);
    #[cfg(unix)]
    {
        let link = temp.path().join("redirect");
        std::os::unix::fs::symlink(&feed, &link).unwrap();
        assert!(orbitchat_release::publish(&cfg, &manifest, &package, None, &link, None).is_err());
    }
}

#[test]
fn completed_immutable_release_resumes_after_missing_pointer_but_never_changes_bytes() {
    let temp = tempfile::tempdir().unwrap();
    let (cfg, key, package) = fixture(temp.path());
    let feed = temp.path().join("feed");
    let signed = orbitchat_release::create(
        &cfg,
        &key,
        "fixture",
        orbitchat_release::ReleaseSpec {
            version: &"0.1.1".parse().unwrap(),
            minimum: &"0.1.0".parse().unwrap(),
            hours: 24,
        },
        &package,
        None,
    )
    .unwrap();
    orbitchat_release::publish(&cfg, &signed, &package, None, &feed, None).unwrap();
    fs::remove_file(feed.join("native-update-manifest.json")).unwrap();
    orbitchat_release::publish(&cfg, &signed, &package, None, &feed, None).unwrap();
    assert_eq!(
        fs::read(feed.join("native-update-manifest.json")).unwrap(),
        signed
    );
    fs::remove_file(feed.join("native-update-manifest.json")).unwrap();
    fs::write(
        feed.join("releases/0.1.1/native.zip"),
        b"tampered incomplete publication",
    )
    .unwrap();
    assert!(orbitchat_release::publish(&cfg, &signed, &package, None, &feed, None).is_err());
    assert!(!feed.join("native-update-manifest.json").exists());
}

#[test]
fn expired_rollback_metadata_renews_only_times_under_cas_and_retained_key() {
    let temp = tempfile::tempdir().unwrap();
    let (cfg, key, package) = fixture(temp.path());
    let feed = temp.path().join("feed");
    let signed = orbitchat_release::create(
        &cfg,
        &key,
        "fixture",
        orbitchat_release::ReleaseSpec {
            version: &"0.1.1".parse().unwrap(),
            minimum: &"0.1.0".parse().unwrap(),
            hours: 24,
        },
        &package,
        None,
    )
    .unwrap();
    orbitchat_release::publish(&cfg, &signed, &package, None, &feed, None).unwrap();
    let mut expired: serde_json::Value = serde_json::from_slice(&signed).unwrap();
    expired["payload"]["publishedAt"] = json!(chrono::Utc::now() - chrono::Duration::hours(48));
    expired["payload"]["expiresAt"] = json!(chrono::Utc::now() - chrono::Duration::hours(24));
    expired["signature"] = json!(
        STANDARD.encode(
            key.sign(
                &orbitchat_update_core::manifest::canonical_json(&expired["payload"]).unwrap()
            )
            .to_bytes()
        )
    );
    let expired = serde_json::to_vec(&expired).unwrap();
    assert!(
        orbitchat_update_core::manifest::verify(
            &expired,
            &cfg.trust().unwrap().unwrap(),
            chrono::Utc::now()
        )
        .is_err()
    );
    let location = feed.join("releases/0.1.1/native-update-manifest.json");
    fs::write(&location, &expired).unwrap();
    let renewed = orbitchat_release::refresh_manifest(&cfg, &key, "fixture", &expired, 24).unwrap();
    let before: serde_json::Value = serde_json::from_slice(&expired).unwrap();
    let after: serde_json::Value = serde_json::from_slice(&renewed).unwrap();
    assert_eq!(
        before["payload"]["artifacts"],
        after["payload"]["artifacts"]
    );
    assert!(orbitchat_release::publish_rollback(&cfg, &renewed, &feed, &"0".repeat(64)).is_err());
    orbitchat_release::publish_rollback(
        &cfg,
        &renewed,
        &feed,
        &orbitchat_release::sha256(&expired),
    )
    .unwrap();
    assert_eq!(fs::read(location).unwrap(), renewed);
    assert_eq!(
        fs::read(feed.join("native-update-manifest.json")).unwrap(),
        signed
    );
}

#[cfg(windows)]
#[test]
fn real_os_signed_fixture_obeys_both_certificate_rosters() {
    // These are copies of a real Microsoft SDK signature, never executed and
    // never described as signed OrbitChat release executables.
    let root = std::path::PathBuf::from(std::env::var_os("ProgramFiles(x86)").unwrap())
        .join("Windows Kits/10/bin");
    let mut files: Vec<_> = fs::read_dir(root)
        .unwrap()
        .filter_map(|entry| {
            entry
                .ok()
                .map(|entry| entry.path().join("x64/signtool.exe"))
        })
        .filter(|path| path.is_file())
        .collect();
    files.sort();
    let file = files
        .pop()
        .expect("Microsoft SDK signed verification fixture required");
    let system = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap());
    let output=std::process::Command::new(system.join("System32/WindowsPowerShell/v1.0/powershell.exe")).args(["-NoLogo","-NoProfile","-NonInteractive","-Command","(Get-AuthenticodeSignature -LiteralPath $env:ORBITCHAT_AUTHENTICODE_FIXTURE).SignerCertificate.Thumbprint"]).env("ORBITCHAT_AUTHENTICODE_FIXTURE",&file).env("PSModulePath",system.join("System32/WindowsPowerShell/v1.0/Modules")).output().unwrap();
    assert!(output.status.success());
    let thumb = String::from_utf8(output.stdout).unwrap().trim().to_owned();
    assert_eq!(thumb.len(), 40);
    let temp = tempfile::tempdir().unwrap();
    let zip = temp.path().join("sdk-certificate-policy.zip");
    let mut archive = zip::ZipWriter::new(fs::File::create(&zip).unwrap());
    for name in ["orbitchat.exe", "orbitchat-update.exe"] {
        archive
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::copy(&mut fs::File::open(&file).unwrap(), &mut archive).unwrap();
    }
    archive.finish().unwrap();
    let mut prior = config::WindowsPublisher {
        name: "Microsoft Corporation".into(),
        thumbprints: vec![thumb.clone()],
        require_timestamp: true,
    };
    let mut overlap = prior.clone();
    overlap.thumbprints.push("A".repeat(40));
    orbitchat_release::verify_windows_package_publisher(&zip, &overlap).unwrap();
    orbitchat_release::verify_windows_package_publisher(&zip, &prior).unwrap();
    prior.thumbprints = vec!["A".repeat(40)];
    assert!(orbitchat_release::verify_windows_package_publisher(&zip, &prior).is_err());
}
