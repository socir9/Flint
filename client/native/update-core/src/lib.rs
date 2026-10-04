//! Signed native update verification and bounded filesystem transactions.
pub mod archive;
pub mod config;
pub mod download;
mod fs;
pub mod install;
pub mod manifest;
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
