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
