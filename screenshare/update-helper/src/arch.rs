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
            Command::new("/usr/bin/pacman").args(["-Qoq", "--"]).arg(crate::process::application_path(Path::new("/usr/bin"))),
            Duration::from_secs(30),
        )?;
        let owner = std::str::from_utf8(&owner)
            .map_err(|_| Error::new("package", "Invalid package owner output"))?
            .trim();
        if !matches!(owner, "flint-chat" | "orbitchat-rust") {
            return Err(Error::new(
                "package",
                "Native executable is not owned by a supported Flint package",
            ));
        }
        let bytes = crate::process::output(
            Command::new("/usr/bin/pacman").args(["-Q", "--", owner]),
            Duration::from_secs(30),
        )?;
        let text = std::str::from_utf8(&bytes)
            .map_err(|_| Error::new("package", "Invalid package manager output"))?;
        let fields: Vec<_> = text.split_whitespace().collect();
        if fields.len() != 2 || fields[0] != owner {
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
        let target = crate::process::output(
            Command::new("/usr/bin/pacman").args(["-Qqp", "--"]).arg(package),
            Duration::from_secs(30),
        )?;
        let target = std::str::from_utf8(&target)
            .map_err(|_| Error::new("package", "Invalid package identity"))?
            .trim();
        let counterpart = match target {
            "flint-chat" => "orbitchat-rust",
            "orbitchat-rust" => "flint-chat",
            _ => return Err(Error::new("package", "Unsupported native package identity")),
        };
        let replacing = crate::process::output(
            Command::new("/usr/bin/pacman").args(["-Qq", "--", counterpart]),
            Duration::from_secs(30),
        ).is_ok_and(|name| String::from_utf8_lossy(&name).trim() == counterpart);
        let mut command = Command::new("/usr/bin/pacman");
        command.args(["-U", "--noconfirm", "--noprogressbar"]);
        if replacing {
            // Answer only the package-conflict question for the signed native
            // name transition; dependencies, signatures and locking stay native.
            command.arg("--ask=4");
        }
        // Preserve dependency/signature/lock policy. Once mutation starts, wait.
        crate::process::output_wait(
            command.arg("--").arg(package),
        )?;
        Ok(())
    }
    fn health(&mut self, version: &semver::Version) -> Result<()> {
        crate::process::package_health(Path::new("/usr/bin"), version)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires an explicitly owned disposable Arch package database"]
    fn owned_flint_package_migration_and_rollback() {
        assert_eq!(std::env::var("FLINT_OWNED_PACKAGE_MIGRATION").as_deref(), Ok("1"));
        assert!(Path::new("/.dockerenv").exists());
        let mut manager = Pacman;
        let previous = Path::new("/tmp/flint-owned-migration/previous.pkg.tar.zst");
        let next = Path::new("/tmp/flint-owned-migration/next.pkg.tar.zst");
        manager.install(next).unwrap();
        assert_eq!(manager.installed().unwrap(), semver::Version::new(0, 2, 4));
        assert!(crate::process::output(Command::new("pacman").args(["-Qq", "flint-chat"]), Duration::from_secs(5)).is_ok());
        let legacy = crate::process::output(Command::new("pacman").args(["-Qq", "orbitchat-rust"]), Duration::from_secs(5)).unwrap_or_default();
        // Pacman can resolve a virtual provides name to flint-chat.
        assert_ne!(String::from_utf8_lossy(&legacy).trim(), "orbitchat-rust");
        manager.install(previous).unwrap();
        assert_eq!(manager.installed().unwrap(), semver::Version::new(0, 2, 4));
        manager.install(next).unwrap();
        assert_eq!(manager.installed().unwrap(), semver::Version::new(0, 2, 4));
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
