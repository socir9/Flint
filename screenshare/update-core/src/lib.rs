//! Signed native update verification and bounded filesystem transactions.
pub mod archive;
pub mod authority;
pub mod config;
pub mod download;
mod fs;
pub mod install;
pub mod layout;
pub mod manifest;
#[cfg(windows)]
pub mod windows_metadata;
/// Reuse the same no-follow/permission boundary for publication, not a second
/// path-based filesystem implementation.
pub mod release_fs {
    use crate::Result;
    pub fn open(path: &std::path::Path, create: bool) -> Result<cap_std::fs::Dir> {
        crate::fs::open_root(path, create)
    }
    pub fn sync(dir: &cap_std::fs::Dir) -> Result<()> {
        crate::fs::sync_dir(dir)
    }
    pub fn options() -> cap_std::fs::OpenOptions {
        crate::fs::options()
    }
    pub fn check(dir: &cap_std::fs::Dir, name: &str, directory: bool) -> Result<()> {
        crate::fs::check_entry(dir, name, directory)
    }
}
#[cfg(target_os = "linux")]
pub mod pacman;
pub mod store;
mod strict_json;

#[derive(Debug)]
pub struct Error {
    pub code: &'static str,
    pub message: String,
}
impl Error {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}
impl std::error::Error for Error {}
impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::new("io", error.to_string())
    }
}
pub type Result<T> = std::result::Result<T, Error>;
