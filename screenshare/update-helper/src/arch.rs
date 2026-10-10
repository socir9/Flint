use orbitchat_update_core::{Error, Result, pacman::Manager};
use std::{path::Path, process::Command, time::Duration};
pub struct Pacman;
impl Manager for Pacman {
    fn candidate_health(&mut self, root: &Path, version: &semver::Version) -> Result<()> {
        crate::process::package_identity(root, version)?;
        Ok(())
    }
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
        crate::process::package_health(Path::new("/usr/bin"), version)?;
        Ok(())
    }
}
pub struct LifecyclePacman {
    pub context: orbitchat_update_core::pacman::RestartContext,
    pub args: Vec<String>,
    pub previous: semver::Version,
}
impl Manager for LifecyclePacman {
    fn candidate_health(&mut self, root: &Path, version: &semver::Version) -> Result<()> {
        Pacman.candidate_health(root, version)
    }
    fn installed(&mut self) -> Result<semver::Version> {
        Pacman.installed()
    }
    fn install(&mut self, package: &Path) -> Result<()> {
        Pacman.install(package)
    }
    fn health(&mut self, version: &semver::Version) -> Result<()> {
        // Executable identity is inspected under the package authority. Usable
        // UI startup happens only after dropping to the captured user context.
        let identity = crate::process::package_identity(Path::new("/usr/bin"), version)?;
        let mut args = self.args.clone();
        if version == &self.previous
            && matches!(
                orbitchat_update_core::config::profile()?,
                orbitchat_update_core::config::Profile::Fixture
                    | orbitchat_update_core::config::Profile::PrivateSelfSigned
            )
            && args.first().map(String::as_str) == Some("--fixture-update")
        {
            args[0] = "--fixture-recovered".into();
        }
        crate::process::start_user_and_confirm(&self.context, &args, version, &identity)
    }
}
