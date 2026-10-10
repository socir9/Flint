#![cfg(windows)]
use orbitchat_update_core::{
    authority,
    config::{Profile, WindowsPublisher},
};
#[test]
fn unsigned_real_process_and_missing_file_fail_closed() {
    let policy = WindowsPublisher {
        name: "OrbitChat".into(),
        thumbprints: vec!["A".repeat(40)],
        require_timestamp: true,
    };
    assert!(authority::verify_windows_file(&std::env::current_exe().unwrap(), &policy).is_err());
    assert!(
        authority::verify_windows_file(
            std::path::Path::new("Z:/missing-owned-release.exe"),
            &policy
        )
        .is_err()
    );
}

#[test]
fn real_os_trusted_sdk_signature_requires_its_exact_publisher() {
    let root = std::path::PathBuf::from(
        std::env::var_os("ProgramFiles(x86)").expect("Windows SDK installation root unavailable"),
    )
    .join("Windows Kits/10/bin");
    let mut candidates: Vec<_> = std::fs::read_dir(root)
        .expect("Install the Microsoft Windows SDK signed fixture")
        .filter_map(|entry| {
            entry
                .ok()
                .map(|entry| entry.path().join("x64/signtool.exe"))
        })
        .filter(|path| path.is_file())
        .collect();
    candidates.sort();
    let file = candidates
        .pop()
        .expect("Microsoft SDK signed-file fixture missing; this verification was not executed");
    let windows = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap());
    let powershell = windows.join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let output=std::process::Command::new(powershell).args(["-NoLogo","-NoProfile","-NonInteractive","-Command","(Get-AuthenticodeSignature -LiteralPath $env:ORBITCHAT_AUTHENTICODE_FIXTURE).SignerCertificate.Thumbprint"]).env("ORBITCHAT_AUTHENTICODE_FIXTURE",&file).env("PSModulePath",windows.join("System32/WindowsPowerShell/v1.0/Modules")).output().unwrap();
    assert!(
        output.status.success(),
        "Signed SDK fixture identity query failed"
    );
    let thumb = String::from_utf8(output.stdout).unwrap().trim().to_owned();
    assert_eq!(thumb.len(), 40, "No signed SDK fixture certificate");
    let mut policy = WindowsPublisher {
        name: "Microsoft Corporation".into(),
        thumbprints: vec![thumb],
        require_timestamp: true,
    };
    authority::verify_windows_file(&file, &policy).unwrap();
    policy.name = "OrbitChat".into();
    assert!(authority::verify_windows_file(&file, &policy).is_err());
}

#[test]
fn private_profile_never_bypasses_unsigned_files_or_unpinned_policy() {
    let file = std::env::current_exe().unwrap();
    let mut policy = WindowsPublisher {
        name: "OrbitChat Private Release".into(),
        thumbprints: vec!["A".repeat(40)],
        require_timestamp: false,
    };
    for profile in [
        Profile::PrivateSelfSigned,
        Profile::Fixture,
        Profile::Development,
    ] {
        assert!(authority::verify_windows_file_for_profile(&file, &policy, profile).is_err());
    }
    policy.thumbprints.clear();
    assert!(
        authority::verify_windows_file_for_profile(&file, &policy, Profile::PrivateSelfSigned)
            .is_err()
    );
    policy.thumbprints = vec!["A".repeat(39)];
    assert!(
        authority::verify_windows_file_for_profile(&file, &policy, Profile::PrivateSelfSigned)
            .is_err()
    );
}

fn private_fixture() -> (std::path::PathBuf, WindowsPublisher) {
    let file = std::path::PathBuf::from(
        std::env::var_os("ORBITCHAT_PRIVATE_AUTHENTICODE_FIXTURE_FILE")
            .expect("An actual privately Authenticode-signed PE fixture is required"),
    );
    let thumbprint = std::env::var("ORBITCHAT_PRIVATE_AUTHENTICODE_FIXTURE_THUMBPRINT")
        .expect("Actual private certificate thumbprint is required");
    (
        file,
        WindowsPublisher {
            name: "OrbitChat Private Release".into(),
            thumbprints: vec![thumbprint],
            require_timestamp: false,
        },
    )
}

#[test]
#[ignore = "Requires an actual private signed PE and exact public Root/TrustedPublisher certificates"]
fn real_private_self_signed_fixture_requires_exact_policy_and_digest() {
    let (file, policy) = private_fixture();
    authority::verify_windows_file_for_profile(&file, &policy, Profile::PrivateSelfSigned).unwrap();
    // Even trusted self-signed material cannot enter the public production path.
    let mut public = policy.clone();
    public.require_timestamp = true;
    assert!(authority::verify_windows_file(&file, &public).is_err());
    let mut wrong = policy.clone();
    wrong.name = "Unreviewed Publisher".into();
    assert!(
        authority::verify_windows_file_for_profile(&file, &wrong, Profile::PrivateSelfSigned)
            .is_err()
    );
    wrong = policy.clone();
    wrong.thumbprints = vec!["A".repeat(40)];
    assert!(
        authority::verify_windows_file_for_profile(&file, &wrong, Profile::PrivateSelfSigned)
            .is_err()
    );
    let mut timestamped = policy.clone();
    timestamped.require_timestamp = true;
    assert!(
        authority::verify_windows_file_for_profile(&file, &timestamped, Profile::PrivateSelfSigned)
            .is_err()
    );
    let mut bytes = std::fs::read(&file).unwrap();
    assert!(bytes.len() > 256);
    bytes[128] ^= 1;
    let temporary = tempfile::tempdir().unwrap();
    let tampered = temporary.path().join("tampered.exe");
    std::fs::write(&tampered, bytes).unwrap();
    assert!(
        authority::verify_windows_file_for_profile(&tampered, &policy, Profile::PrivateSelfSigned)
            .is_err()
    );
}

#[test]
#[ignore = "Requires removal of the owned certificate from Root or TrustedPublisher before execution"]
fn real_private_self_signed_fixture_without_explicit_store_trust_is_rejected() {
    let (file, policy) = private_fixture();
    assert!(
        authority::verify_windows_file_for_profile(&file, &policy, Profile::PrivateSelfSigned)
            .is_err()
    );
}
