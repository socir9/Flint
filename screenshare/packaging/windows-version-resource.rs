//! Build-owned Windows VERSIONINFO, compiled before packaging/signing without credentials.
use std::{env, fs, path::PathBuf, process::Command};

pub fn compile(
    binary: &str,
    description: &str,
    source_relative_to_manifest: &str,
) -> Result<(), String> {
    // file!() is relative to the workspace when a member includes this module.
    // Cargo interprets rerun-if-changed relative to the member, so using file!()
    // duplicated update-helper/ and made every invocation dirty (even on Linux).
    let manifest = PathBuf::from(
        env::var_os("CARGO_MANIFEST_DIR").ok_or("Cargo manifest directory is required")?,
    );
    let watched_source = manifest
        .join(source_relative_to_manifest)
        .canonicalize()
        .map_err(|error| format!("Cannot locate shared version resource source: {error}"))?;
    println!("cargo:rerun-if-changed={}", watched_source.display());
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return Ok(());
    }
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return Err(
            "Windows VERSIONINFO requires the supported MSVC target and Windows SDK".into(),
        );
    }
    for variable in [
        "ORBITCHAT_WINDOWS_RC",
        "PATH",
        "WindowsSdkDir",
        "WindowsSDKVersion",
        "WindowsSdkVerBinPath",
        "ProgramFiles(x86)",
    ] {
        println!("cargo:rerun-if-env-changed={variable}");
    }
    let version = env::var("CARGO_PKG_VERSION").map_err(|error| error.to_string())?;
    let output = PathBuf::from(env::var_os("OUT_DIR").ok_or("Cargo OUT_DIR is required")?);
    let source = output.join(format!("{binary}-version.rc"));
    let resource = output.join(format!("{binary}-version.res"));
    let filename = match binary {
        "screenshare" => "Flint.exe",
        "orbitchat-update" => "Flint-update.exe",
        _ => return Err("Unknown desktop executable".into()),
    };
    let mut contents = version_info(&version, filename, description)?;
    if binary == "screenshare" {
        let icon = manifest.join("assets/flint.ico").canonicalize()
            .map_err(|error| format!("Cannot locate Flint application icon: {error}"))?;
        println!("cargo:rerun-if-changed={}", icon.display());
        let icon = icon.to_string_lossy().replace('\\', "\\\\");
        contents.push_str(&format!("\n1 ICON \"{icon}\"\n"));
    }
    fs::write(&source, contents)
    .map_err(|error| error.to_string())?;
    let compiler = resource_compiler()?;
    let status = Command::new(&compiler)
        .arg("/nologo")
        .arg("/fo")
        .arg(&resource)
        .arg(&source)
        .status()
        .map_err(|error| format!("Cannot execute {}: {error}", compiler.display()))?;
    if !status.success() {
        return Err(format!("Windows resource compilation failed: {status}"));
    }
    println!("cargo:rustc-link-arg-bin={binary}={}", resource.display());
    Ok(())
}

fn resource_compiler() -> Result<PathBuf, String> {
    if let Some(explicit) = env::var_os("ORBITCHAT_WINDOWS_RC") {
        let path = PathBuf::from(explicit);
        return path
            .is_file()
            .then_some(path)
            .ok_or_else(|| "ORBITCHAT_WINDOWS_RC must name an existing Windows SDK rc.exe".into());
    }
    if let Some(path) = env::var_os("PATH") {
        if let Some(compiler) = env::split_paths(&path)
            .map(|directory| directory.join("rc.exe"))
            .find(|candidate| candidate.is_file())
        {
        return Ok(compiler);
        }
    }
    let host_arch = match env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        _ => "x86",
    };
    if let Some(directory) = env::var_os("WindowsSdkVerBinPath") {
        let candidate = PathBuf::from(directory).join(host_arch).join("rc.exe");
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    let sdk = env::var_os("WindowsSdkDir").map(PathBuf::from).or_else(|| {
        env::var_os("ProgramFiles(x86)")
            .map(|directory| PathBuf::from(directory).join("Windows Kits/10"))
    });
    if let Some(sdk) = sdk {
        let bin = sdk.join("bin");
        if let Ok(version) = env::var("WindowsSDKVersion") {
            let candidate = bin
                .join(version.trim_end_matches(['\\', '/']))
                .join(host_arch)
                .join("rc.exe");
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
        let mut versions: Vec<_> = fs::read_dir(&bin)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .collect();
        versions.sort_by_cached_key(|path| {
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .split('.')
                .map(|part| part.parse::<u32>().unwrap_or(0))
                .collect::<Vec<_>>()
        });
        for directory in versions.into_iter().rev() {
            let candidate = directory.join(host_arch).join("rc.exe");
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
        let candidate = bin.join(host_arch).join("rc.exe");
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err("Install the Windows SDK or set ORBITCHAT_WINDOWS_RC to its rc.exe".into())
}

fn version_info(version: &str, filename: &str, description: &str) -> Result<String, String> {
    if !version
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || b".+-".contains(&byte))
    {
        return Err("Version contains invalid resource characters".into());
    }
    let core = version.split(['-', '+']).next().unwrap_or_default();
    let parts: Vec<_> = core.split('.').collect();
    if parts.len() != 3 {
        return Err("Windows version requires three SemVer components".into());
    }
    let numeric: Vec<_> = parts
        .iter()
        .map(|part| {
            let value = part
                .parse::<u16>()
                .map_err(|_| "Windows version components must fit unsigned 16-bit fields")?;
            if value.to_string() != *part {
                return Err("Windows version components must use canonical decimal notation");
            }
            Ok(value)
        })
        .collect::<Result<_, _>>()?;
    let numeric = format!("{},{},{},0", numeric[0], numeric[1], numeric[2]);
    let quoted = |value: &str| -> Result<String, String> {
        if value.contains(['\0', '\r', '\n']) {
            return Err("Resource strings cannot contain control characters".into());
        }
        Ok(value.replace('\\', "\\\\").replace('"', "\\\""))
    };
    let filename = quoted(filename)?;
    let description = quoted(description)?;
    Ok(format!(
        r#"1 VERSIONINFO
FILEVERSION {numeric}
PRODUCTVERSION {numeric}
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904B0"
        BEGIN
            VALUE "FileDescription", "{description}\0"
            VALUE "FileVersion", "{version}\0"
            VALUE "OriginalFilename", "{filename}\0"
            VALUE "ProductName", "Flint\0"
            VALUE "ProductVersion", "{version}\0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x0409, 1200
    END
END
"#
    ))
}

#[cfg(test)]
mod tests {
    use super::version_info;

    #[test]
    fn stable_version_has_numeric_and_display_versions() {
        let resource = version_info("0.1.1", "orbitchat.exe", "OrbitChat desktop client").unwrap();
        assert!(resource.contains("FILEVERSION 0,1,1,0"));
        assert!(resource.contains("PRODUCTVERSION 0,1,1,0"));
        assert!(resource.contains("VALUE \"FileVersion\", \"0.1.1\\0\""));
        assert!(resource.contains("VALUE \"ProductVersion\", \"0.1.1\\0\""));
        assert!(resource.contains("VALUE \"OriginalFilename\", \"orbitchat.exe\\0\""));
    }

    #[test]
    fn helper_keeps_its_description_and_semver_display_suffix() {
        let resource = version_info(
            "2.3.4-rc.1+build.7",
            "orbitchat-update.exe",
            "OrbitChat native updater",
        )
        .unwrap();
        assert!(resource.contains("FILEVERSION 2,3,4,0"));
        assert!(resource.contains("VALUE \"ProductVersion\", \"2.3.4-rc.1+build.7\\0\""));
        assert!(resource.contains("VALUE \"FileDescription\", \"OrbitChat native updater\\0\""));
    }

    #[test]
    fn refuses_invalid_or_unrepresentable_version_fields() {
        for version in [
            "1.2",
            "1.2.3.4",
            "01.2.3",
            "1.2.65536",
            "1.2.3\"",
            "1.2.3\n",
        ] {
            assert!(
                version_info(version, "orbitchat.exe", "OrbitChat").is_err(),
                "{version:?}"
            );
        }
    }
}
