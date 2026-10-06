#![cfg(windows)]
use orbitchat_update_core::{authority, config::WindowsPublisher};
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
