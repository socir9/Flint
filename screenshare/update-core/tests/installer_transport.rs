use orbitchat_update_core::{
    config::Profile,
    download::{installer_fixture_request_url, installer_fixture_resolution},
};

#[test]
fn isolated_installer_transport_is_explicit_private_tls_loopback_only() {
    let (host, address) = installer_fixture_resolution(
        Profile::PrivateSelfSigned,
        "https://ghostdrive.zapto.org/native/",
    )
    .unwrap();
    assert_eq!(host, "ghostdrive.zapto.org");
    assert!(address.ip().is_loopback());
    assert_eq!(address.port(), 48443);
    let original =
        url::Url::parse("https://ghostdrive.zapto.org/native/releases/0.1.1/package.zip").unwrap();
    let target = installer_fixture_request_url(Profile::PrivateSelfSigned, &original).unwrap();
    assert_eq!(
        target.as_str(),
        "https://ghostdrive.zapto.org:48443/native/releases/0.1.1/package.zip"
    );
    assert_eq!(original.port_or_known_default(), Some(443));
    assert!(installer_fixture_request_url(Profile::Production, &original).is_err());
    for profile in [Profile::Production, Profile::Development, Profile::Fixture] {
        assert!(
            installer_fixture_resolution(profile, "https://ghostdrive.zapto.org/native/").is_err()
        );
    }
    assert!(
        installer_fixture_resolution(
            Profile::PrivateSelfSigned,
            "http://ghostdrive.zapto.org/native/"
        )
        .is_err()
    );
    assert!(
        installer_fixture_resolution(Profile::PrivateSelfSigned, "https://other.invalid/native/")
            .is_err()
    );
    assert!(
        installer_fixture_resolution(
            Profile::PrivateSelfSigned,
            "https://ghostdrive.zapto.org:8443/native/"
        )
        .is_err()
    );
}
