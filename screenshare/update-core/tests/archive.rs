use orbitchat_update_core::{archive, manifest::Distribution};
use std::io::{Cursor, Write};
fn zip(names: &[&str]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for name in names {
        zip.start_file(
            *name,
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored),
        )
        .unwrap();
        zip.write_all(b"owned fixture").unwrap();
    }
    zip.finish().unwrap().into_inner()
}
#[test]
fn real_zip_crc_corruption_paths_and_case_collisions() {
    let valid = zip(&["orbitchat.exe", "licenses/NOTICE.txt"]);
    assert_eq!(
        archive::inspect(Cursor::new(&valid), Distribution::WindowsZip)
            .unwrap()
            .files
            .len(),
        2
    );
    assert!(archive::inspect(Cursor::new(b"invalid"), Distribution::WindowsZip).is_err());
    let mut corrupt = valid;
    let position = corrupt
        .windows(13)
        .position(|p| p == b"owned fixture")
        .unwrap();
    corrupt[position] ^= 1;
    assert!(archive::inspect(Cursor::new(corrupt), Distribution::WindowsZip).is_err());
    for name in [
        "../escape",
        "/absolute",
        "C:/drive",
        "dir\\escape",
        "file:stream",
        "CON",
        "a/../b",
        "file.",
        "file ",
        "a//b",
    ] {
        assert!(
            archive::inspect(Cursor::new(zip(&[name])), Distribution::WindowsZip).is_err(),
            "{name}"
        );
    }
    assert!(
        archive::inspect(
            Cursor::new(zip(&["A.dll", "a.dll"])),
            Distribution::WindowsZip
        )
        .is_err()
    );
}
#[test]
fn zip_symlink_is_rejected() {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.add_symlink(
        "redirect",
        "outside",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    assert!(
        archive::inspect(
            Cursor::new(zip.finish().unwrap().into_inner()),
            Distribution::WindowsZip
        )
        .is_err()
    );
}

// Build an archive whose Local File Header name differs from the Central
// Directory name, the "zip cloaking" shape from GHSA-m665-v7pm-7grj.
fn zip_with_local_alias(central: &str, local_prefix: &str) -> Vec<u8> {
    let local = format!(
        "{local_prefix}{}",
        "x".repeat(central.len().saturating_sub(local_prefix.len()))
    );
    assert_eq!(central.len(), local.len());
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(
        central,
        zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored),
    )
    .unwrap();
    zip.write_all(b"owned fixture").unwrap();
    let mut bytes = zip.finish().unwrap().into_inner();
    let header = bytes.windows(4).position(|w| w == b"PK\x03\x04").unwrap();
    let name_len = u16::from_le_bytes([bytes[header + 26], bytes[header + 27]]) as usize;
    assert_eq!(name_len, local.len());
    bytes[header + 30..header + 30 + name_len].copy_from_slice(local.as_bytes());
    bytes
}

#[test]
fn dual_header_archive_uses_central_directory_name() {
    let inventory = archive::inspect(
        Cursor::new(zip_with_local_alias("safe.txt", "evil")),
        Distribution::WindowsZip,
    )
    .unwrap();
    assert_eq!(inventory.files.len(), 1);
    assert_eq!(inventory.files[0].path, "safe.txt");
    // A benign local name must not mask an unsafe central-directory path.
    assert!(
        archive::inspect(
            Cursor::new(zip_with_local_alias("../escape.txt", "benign")),
            Distribution::WindowsZip
        )
        .is_err()
    );
}
fn tar_entry(path: &str, kind: tar::EntryType) -> Vec<u8> {
    let mut tar = tar::Builder::new(Vec::new());
    let mut header = tar::Header::new_gnu();
    header.set_path(path).unwrap();
    header.set_mode(0o644);
    header.set_entry_type(kind);
    if kind.is_file() {
        header.set_size(3);
    } else {
        header.set_size(0);
        header.set_link_name("outside").unwrap();
    }
    header.set_cksum();
    tar.append(
        &header,
        if kind.is_file() {
            &b"bin"[..]
        } else {
            &b""[..]
        },
    )
    .unwrap();
    zstd::stream::encode_all(Cursor::new(tar.into_inner().unwrap()), 1).unwrap()
}
#[test]
fn pacman_archive_rejects_hooks_other_packages_and_links() {
    for path in ["usr/bin/flint", "usr/bin/flint-update", "usr/share/applications/flint.desktop", "usr/share/flint-chat/build-identity.json"] {
        assert!(archive::inspect(Cursor::new(tar_entry(path, tar::EntryType::Regular)), Distribution::LinuxPacman).is_ok());
    }
    assert!(
        archive::inspect(
            Cursor::new(tar_entry(
                "usr/share/orbitchat-rust/build-identity.json",
                tar::EntryType::Regular
            )),
            Distribution::LinuxPacman
        )
        .is_ok()
    );
    assert!(
        archive::inspect(
            Cursor::new(tar_entry("usr/bin/orbitchat-rust", tar::EntryType::Regular)),
            Distribution::LinuxPacman
        )
        .is_ok()
    );
    for (path, kind) in [
        (".INSTALL", tar::EntryType::Regular),
        ("usr/bin/other", tar::EntryType::Regular),
        ("usr/share/orbitchat-rust/other", tar::EntryType::Regular),
        ("usr/share/flint-chat/other", tar::EntryType::Regular),
        ("usr/bin/flint", tar::EntryType::Symlink),
        ("usr/bin/orbitchat-rust", tar::EntryType::Symlink),
        ("usr/bin/orbitchat-rust", tar::EntryType::Link),
    ] {
        assert!(
            archive::inspect(
                Cursor::new(tar_entry(path, kind)),
                Distribution::LinuxPacman
            )
            .is_err(),
            "{path}"
        );
    }
}

#[test]
fn pacman_archive_accepts_only_bundled_flint_icons() {
    let mut package = tar::Builder::new(Vec::new());
    let mut add = |path: &str, directory: bool| {
        let mut header = tar::Header::new_gnu();
        header.set_path(path).unwrap();
        header.set_mode(if directory { 0o755 } else { 0o644 });
        header.set_entry_type(if directory {
            tar::EntryType::Directory
        } else {
            tar::EntryType::Regular
        });
        header.set_size(if directory { 0 } else { 3 });
        header.set_cksum();
        package
            .append(&header, if directory { &b""[..] } else { &b"bin"[..] })
            .unwrap();
    };
    add("usr/bin/flint", false);
    for path in [
        "usr",
        "usr/share",
        "usr/share/icons",
        "usr/share/icons/hicolor",
    ] {
        add(path, true);
    }
    for size in [
        "16x16", "32x32", "48x48", "64x64", "128x128", "256x256", "512x512", "scalable",
    ] {
        let directory = format!("usr/share/icons/hicolor/{size}");
        add(&directory, true);
        add(&format!("{directory}/apps"), true);
        add(
            &format!(
                "{directory}/apps/flint.{}",
                if size == "scalable" { "svg" } else { "png" }
            ),
            false,
        );
    }
    let bytes = zstd::stream::encode_all(Cursor::new(package.into_inner().unwrap()), 1).unwrap();
    let inventory = archive::inspect(Cursor::new(bytes), Distribution::LinuxPacman).unwrap();
    assert_eq!(inventory.files.len(), 9);
    for path in [
        "usr/share/icons/hicolor/index.theme",
        "usr/share/icons/hicolor/48x48/apps/other.png",
        "usr/share/icons/hicolor/48x48/apps/flint.svg",
        "usr/share/icons/hicolor/scalable/apps/flint.png",
        "usr/share/icons/hicolor/9999x9999/apps/flint.png",
        "usr/share/icons/hicolor/48x48/status/flint.png",
        "usr/share/icons/hicolor/48x48/apps/flint.png/child",
    ] {
        assert!(
            archive::inspect(
                Cursor::new(tar_entry(path, tar::EntryType::Regular)),
                Distribution::LinuxPacman
            )
            .is_err(),
            "{path}"
        );
    }
    for kind in [
        tar::EntryType::Link,
        tar::EntryType::Symlink,
        tar::EntryType::Directory,
    ] {
        assert!(archive::inspect(
            Cursor::new(tar_entry(
                "usr/share/icons/hicolor/48x48/apps/flint.png",
                kind
            )),
            Distribution::LinuxPacman
        )
        .is_err());
    }
}
