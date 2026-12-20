//! Keep legacy pairs available for the transition release and rollback.
//! Never select a helper independently from the application it authenticates.
use std::path::Path;

pub const WINDOWS: [&str; 2] = ["Flint.exe", "Flint-update.exe"];
pub const WINDOWS_LEGACY: [&str; 2] = ["orbitchat.exe", "orbitchat-update.exe"];
pub const LINUX: [&str; 2] = ["flint", "flint-update"];
pub const LINUX_LEGACY: [&str; 2] = ["orbitchat-rust", "orbitchat-update"];

pub fn windows_names(has: impl Fn(&str) -> bool) -> [&'static str; 2] {
    // Older releases already contained a Flint.exe alias.
    if has(WINDOWS[1]) {
        WINDOWS
    } else {
        WINDOWS_LEGACY
    }
}

pub fn installed(root: &Path) -> [&'static str; 2] {
    if cfg!(windows) {
        windows_names(|name| root.join(name).is_file())
    } else if root.join(LINUX[1]).is_file() {
        LINUX
    } else {
        LINUX_LEGACY
    }
}

#[test]
fn legacy_alias_does_not_change_the_verified_pair() {
    assert_eq!(windows_names(|name| name == "Flint.exe"), WINDOWS_LEGACY);
    assert_eq!(windows_names(|name| WINDOWS.contains(&name)), WINDOWS);
}
