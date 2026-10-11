//! Headless previews render in memory; opt in to saved artifacts for visual QA.
pub fn save(name: impl AsRef<std::path::Path>, bytes: &[u8]) -> std::io::Result<()> {
    let Some(directory) = std::env::var_os("FLINT_PREVIEW_ARTIFACTS") else {
        return Ok(());
    };
    let directory = std::path::PathBuf::from(directory);
    std::fs::create_dir_all(&directory)?;
    let name = name.as_ref().file_name().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "snapshot filename missing",
        )
    })?;
    std::fs::write(directory.join(name), bytes)
}
