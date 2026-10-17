//! One Arc per selected private copy. Clones in drafts and queued/active transfers
//! share the lease; the final drop schedules deletion off the UI thread in Java.
use std::path::{Path, PathBuf};
/// The static manager remains available during Activity recreation.
pub fn root() -> Result<PathBuf, String> {
    crate::native::request("importRoot", "").map(PathBuf::from)
}
#[derive(Debug, PartialEq, Eq)]
pub struct ImportLease(PathBuf);
impl ImportLease {
    pub fn claim(path: &Path) -> Result<std::sync::Arc<Self>, String> {
        crate::native::request("importClaim", &path.to_string_lossy())?;
        Ok(std::sync::Arc::new(Self(path.to_owned())))
    }
}
impl Drop for ImportLease {
    fn drop(&mut self) {
        // If Activity is unavailable, startup reconciliation handles the durable
        // metadata. Never fall back to deleting an arbitrary caller-supplied path.
        if let Err(_error) = crate::native::request("importRelease", &self.0.to_string_lossy()) {
            crate::diagnostics::record("import_release_deferred", &[]);
        }
    }
}
