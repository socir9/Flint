//! Deterministic application fonts without installing anything in the host OS.
use std::io;

const FONTS: [(&str, &[u8], &str); 4] = [
    (
        "Inter.ttf",
        include_bytes!("../assets/fonts/Inter.ttf"),
        "29160a80ff49ddcab2c97711247e08b1fab27a484a329ce8b813d820dc559031",
    ),
    (
        "NotoColorEmoji.ttf",
        include_bytes!("../assets/fonts/NotoColorEmoji.ttf"),
        "5e72895db9ed7de10e7fe38d82cd48c447c17fbb56dda4b6d9bc331e2dcfdfa8",
    ),
    (
        "NotoEmoji.ttf",
        include_bytes!("../assets/fonts/NotoEmoji.ttf"),
        "de6c18832938afc99caf132b39d6a30a19bac7f2e812e28db2535b4608d27551",
    ),
    (
        "NotoSansJP.ttf",
        include_bytes!("../assets/fonts/NotoSansJP.ttf"),
        "c2f3b4d463500a2ddcd3849cded1fceeb9fd6d1c32e6cbecd568453ba50fc68f",
    ),
];

fn extract() -> io::Result<tempfile::TempDir> {
    let directory = tempfile::Builder::new()
        .prefix("orbitchat-native-fonts-")
        .tempdir()?;
    for (name, bytes, _) in FONTS {
        std::fs::write(directory.path().join(name), bytes)?;
    }
    Ok(directory)
}

/// Prepare the supported Slint primary/fallback font chain from embedded bytes.
/// The returned guard owns all temporary files and removes them at process exit.
///
/// # Safety
/// Must be called only once, at the beginning of `main`, before creating a
/// platform, UI, runtime or worker thread. It changes this process's environment.
pub unsafe fn prepare_before_threads(color_glyphs: bool) -> io::Result<tempfile::TempDir> {
    let directory = extract()?;
    // FemtoVG renders color bitmap glyphs. Slint's software renderer uses
    // outlines only, so retain the outline fallback for offscreen/software use.
    let mut paths = Vec::new();
    if color_glyphs {
        paths.push(directory.path().join("NotoColorEmoji.ttf"));
    }
    paths.extend([
        directory.path().join("NotoEmoji.ttf"),
        directory.path().join("NotoSansJP.ttf"),
    ]);
    let fallbacks = std::env::join_paths(paths).map_err(io::Error::other)?;
    // SAFETY: the caller guarantees this happens before any application threads.
    unsafe {
        std::env::set_var("SLINT_DEFAULT_FONT", directory.path().join("Inter.ttf"));
        std::env::set_var("SLINT_FONT_PATH", fallbacks);
    }
    Ok(directory)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    #[test]
    fn embedded_fonts_match_verified_sources_and_owned_files_are_cleaned_up() {
        let directory = extract().unwrap();
        let path = directory.path().to_owned();
        for (name, embedded, expected) in FONTS {
            assert_eq!(format!("{:x}", Sha256::digest(embedded)), expected);
            let written = std::fs::read(path.join(name)).unwrap();
            assert_eq!(written.len(), embedded.len());
            assert_eq!(format!("{:x}", Sha256::digest(&written)), expected);
        }
        drop(directory);
        assert!(
            !path.exists(),
            "only the owned temporary font directory must be removed"
        );
    }
}
