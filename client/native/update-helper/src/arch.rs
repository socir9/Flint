use orbitchat_update_core::{Error, Result, pacman::Manager};
use std::{path::Path, process::Command, time::Duration};
pub struct Pacman;
impl Manager for Pacman {
    fn installed(&mut self) -> Result<semver::Version> {
        let owner = crate::process::output(
            Command::new("/usr/bin/pacman").args(["-Qoq", "--", "/usr/bin/orbitchat-rust"]),
            Duration::from_secs(30),
        )?;
        if String::from_utf8_lossy(&owner).trim() != "orbitchat-rust" {
            return Err(Error::new(
                "package",
                "Native executable is not owned by orbitchat-rust",
            ));
        }
        let bytes = crate::process::output(
            Command::new("/usr/bin/pacman").args(["-Q", "--", "orbitchat-rust"]),
            Duration::from_secs(30),
        )?;
        let text = std::str::from_utf8(&bytes)
            .map_err(|_| Error::new("package", "Invalid package manager output"))?;
        let fields: Vec<_> = text.split_whitespace().collect();
        if fields.len() != 2 || fields[0] != "orbitchat-rust" {
            return Err(Error::new(
                "package",
                "Unexpected installed package identity",
            ));
        }
        let (version, _revision) = fields[1]
            .rsplit_once('-')
            .ok_or_else(|| Error::new("package", "Invalid package revision"))?;
        version
            .parse()
            .map_err(|_| Error::new("package", "Unsupported installed package version"))
    }
    fn install(&mut self, package: &Path) -> Result<()> {
        // Preserve dependency/signature/lock policy. Once mutation starts, wait.
        crate::process::output_wait(
            Command::new("/usr/bin/pacman")
                .args(["-U", "--noconfirm", "--noprogressbar", "--"])
                .arg(package),
        )?;
        Ok(())
    }
    fn health(&mut self, version: &semver::Version) -> Result<()> {
        crate::process::health(Path::new("/usr/bin/orbitchat-rust"), version)?;
        let bytes = crate::process::output(
            Command::new("/usr/bin/orbitchat-update").arg("--build-info"),
            Duration::from_secs(30),
        )?;
        let value: serde_json::Value = serde_json::from_slice(&bytes)
            .map_err(|_| Error::new("startup", "Invalid updater helper identity"))?;
        if value["name"] != "OrbitChat native updater"
            || value["runtime"] != "Rust"
            || value["javascript_runtime"] != false
        {
            return Err(Error::new("startup", "Invalid updater helper runtime"));
        }
        Ok(())
    }
}
