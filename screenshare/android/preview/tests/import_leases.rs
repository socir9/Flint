use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
#[path = "../../src/import_lease.rs"]
mod import_lease;
mod native {
    use super::*;
    pub static CLAIMS: AtomicUsize = AtomicUsize::new(0);
    pub static RELEASES: AtomicUsize = AtomicUsize::new(0);
    pub fn request(action: &str, path: &str) -> Result<String, String> {
        if action == "importRoot" {
            assert_eq!(path, "");
            return Ok("/owned/private/imports".into());
        }
        assert_eq!(path, "/owned/private/imports/fixture/file.bin");
        match action {
            "importClaim" => {
                CLAIMS.fetch_add(1, Ordering::SeqCst);
            }
            "importRelease" => {
                RELEASES.fetch_add(1, Ordering::SeqCst);
            }
            _ => panic!("wrong ownership action"),
        };
        Ok("OK".into())
    }
}
mod diagnostics {
    pub fn record(_: &str, _: &[()]) {}
}
#[test]
fn removing_draft_never_releases_the_active_transfer_source() {
    assert_eq!(
        import_lease::root().unwrap(),
        std::path::PathBuf::from("/owned/private/imports")
    );
    let draft = import_lease::ImportLease::claim(std::path::Path::new(
        "/owned/private/imports/fixture/file.bin",
    ))
    .unwrap();
    let transfer = Arc::clone(&draft);
    drop(draft);
    assert_eq!(native::RELEASES.load(Ordering::SeqCst), 0);
    let retry = Arc::clone(&transfer);
    drop(transfer);
    assert_eq!(native::RELEASES.load(Ordering::SeqCst), 0);
    drop(retry);
    assert_eq!(native::RELEASES.load(Ordering::SeqCst), 1);
    assert_eq!(native::CLAIMS.load(Ordering::SeqCst), 1);
}
