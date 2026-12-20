//! Reconcile the verified existing Inno display name/version; never create registration.
use crate::{Error, Result};
use std::{path::Path, ptr};
use windows_sys::Win32::{Foundation::ERROR_FILE_NOT_FOUND, System::Registry::*};
pub const INNO_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{06A61DE5-408C-46E3-8688-98F6C342A80A}_is1";
fn fail() -> Error {
    Error::new(
        "installation-metadata",
        "Existing Inno registration is foreign, ambiguous or invalid; metadata preserved",
    )
}
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}
struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}
fn read(key: &Key, name: &str) -> Result<String> {
    let mut kind = 0;
    let mut bytes = 0;
    let name = wide(name);
    if unsafe {
        RegQueryValueExW(
            key.0,
            name.as_ptr(),
            ptr::null(),
            &mut kind,
            ptr::null_mut(),
            &mut bytes,
        )
    } != 0
        || kind != REG_SZ
        || !(2..=32768).contains(&bytes)
        || bytes % 2 != 0
    {
        return Err(fail());
    }
    let mut value = vec![0u16; (bytes / 2) as usize];
    if unsafe {
        RegQueryValueExW(
            key.0,
            name.as_ptr(),
            ptr::null(),
            &mut kind,
            value.as_mut_ptr().cast(),
            &mut bytes,
        )
    } != 0
        || kind != REG_SZ
        || bytes as usize != value.len() * 2
        || value.last() != Some(&0)
        || value[..value.len() - 1].contains(&0)
    {
        return Err(fail());
    }
    String::from_utf16(&value[..value.len() - 1]).map_err(|_| fail())
}
fn same_path(left: &Path, right: &Path) -> Result<bool> {
    Ok(left
        .canonicalize()?
        .to_string_lossy()
        .eq_ignore_ascii_case(&right.canonicalize()?.to_string_lossy()))
}
fn update_existing(
    key_path: &str,
    root: &Path,
    publisher: &str,
    version: &semver::Version,
) -> Result<bool> {
    let mut raw = ptr::null_mut();
    let result = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            wide(key_path).as_ptr(),
            0,
            KEY_QUERY_VALUE | KEY_SET_VALUE | KEY_WOW64_64KEY,
            &mut raw,
        )
    };
    if result == ERROR_FILE_NOT_FOUND {
        return Ok(false);
    }
    if result != 0 {
        return Err(fail());
    }
    let key = Key(raw);
    if !matches!(read(&key, "DisplayName")?.as_str(), "OrbitChat" | "Flint")
        || read(&key, "Publisher")? != publisher
        || !same_path(Path::new(&read(&key, "InstallLocation")?), root)?
        || read(&key, "DisplayVersion")?
            .parse::<semver::Version>()
            .is_err()
    {
        return Err(fail());
    }
    let uninstall = root.join("uninstall");
    crate::fs::open_root(&uninstall, false)?;
    let executables = std::fs::read_dir(&uninstall)?
        .filter_map(|p| p.ok())
        .filter(|p| {
            p.file_name()
                .to_string_lossy()
                .to_ascii_lowercase()
                .ends_with(".exe")
        })
        .collect::<Vec<_>>();
    if executables.len() != 1 {
        return Err(fail());
    }
    let executable = executables[0].path();
    let file_name = executables[0].file_name().to_string_lossy().into_owned();
    if file_name.len() != 12
        || !file_name.starts_with("unins")
        || !file_name.ends_with(".exe")
        || !file_name[5..8].bytes().all(|b| b.is_ascii_digit())
    {
        return Err(fail());
    }
    let metadata = std::fs::symlink_metadata(&executable)?;
    use std::os::windows::fs::MetadataExt;
    if !metadata.is_file() || metadata.file_attributes() & 0x400 != 0 {
        return Err(fail());
    }
    let registered = read(&key, "UninstallString")?;
    let registered = if registered.starts_with('"') && registered.ends_with('"') {
        &registered[1..registered.len() - 1]
    } else {
        registered.as_str()
    };
    if registered.contains('"') || !same_path(Path::new(registered), &executable)? {
        return Err(fail());
    }
    let value = wide(&version.to_string());
    if unsafe {
        RegSetValueExW(
            key.0,
            wide("DisplayVersion").as_ptr(),
            0,
            REG_SZ,
            value.as_ptr().cast(),
            (value.len() * 2) as u32,
        )
    } != 0
    {
        return Err(fail());
    }
    if read(&key, "DisplayVersion")? != version.to_string() {
        return Err(fail());
    }
    let value = wide("Flint");
    if unsafe {
        RegSetValueExW(
            key.0,
            wide("DisplayName").as_ptr(),
            0,
            REG_SZ,
            value.as_ptr().cast(),
            (value.len() * 2) as u32,
        )
    } != 0 || read(&key, "DisplayName")? != "Flint" {
        return Err(fail());
    }
    let runtime = root.join("runtime");
    let executable = runtime.join(crate::layout::installed(&runtime)[0]);
    let icon = format!("\"{}\",0", executable.display());
    let value = wide(&icon);
    if unsafe { RegSetValueExW(key.0, wide("DisplayIcon").as_ptr(), 0, REG_SZ,
        value.as_ptr().cast(), (value.len() * 2) as u32) } != 0
        || read(&key, "DisplayIcon")? != icon
    { return Err(fail()); }
    if key_path == INNO_KEY { sync_existing_shortcuts(&executable)?; }
    Ok(true)
}

/// Update launcher paths and icons only for known existing shortcuts targeting this verified runtime.
/// Keep their arguments, application identity and all unrelated shortcuts intact.
fn sync_existing_shortcuts(executable: &Path) -> Result<()> {
    use std::io::Write;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    let script = r#"
$ErrorActionPreference='Stop'
[Console]::InputEncoding=[Text.UTF8Encoding]::new($false)
$app=[Console]::In.ReadToEnd() | ConvertFrom-Json
$runtime=Split-Path -Parent $app
$valid=@((Join-Path $runtime 'orbitchat.exe'),(Join-Path $runtime 'Flint.exe'),(Join-Path $runtime 'ScreenShare.exe'))
$programs=[Environment]::GetFolderPath('Programs')
$desktop=[Environment]::GetFolderPath('Desktop')
$roaming=[Environment]::GetFolderPath('ApplicationData')
$paths=@((Join-Path $programs 'OrbitChat\Flint.lnk'),(Join-Path $programs 'Flint\Flint.lnk'),(Join-Path $desktop 'Flint.lnk'),(Join-Path $roaming 'Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar\Flint.lnk'))
$shell=New-Object -ComObject WScript.Shell
foreach($path in $paths){
 if(-not [IO.File]::Exists($path)){continue}
 if(([IO.File]::GetAttributes($path) -band [IO.FileAttributes]::ReparsePoint) -ne 0){continue}
 $link=$shell.CreateShortcut($path)
 if($valid -notcontains $link.TargetPath){continue}
 $icon=$app+',0'
 if(($link.TargetPath -ne $app -or $link.IconLocation -ne $icon) -and [IO.File]::Exists($path)){
   $link.TargetPath=$app; $link.IconLocation=$icon; $link.Save()
 }
}
"#;
    let mut child = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(0x08000000)
        .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null())
        .spawn()?;
    child.stdin.take().ok_or_else(fail)?.write_all(
        serde_json::to_string(&executable.to_string_lossy()).map_err(|_| fail())?.as_bytes())?;
    if !child.wait()?.success() { return Err(fail()); }
    Ok(())
}
/// Caller holds the installation lock. Derive version from the currently validated tree,
/// never from a historical completed journal or a failed target release.
pub fn sync_display_version(runtime: &Path) -> Result<bool> {
    let public = crate::config::public()?;
    let publisher = public.windows_publisher.as_ref().ok_or_else(fail)?;
    sync_display_version_at(runtime, INNO_KEY, &publisher.name)
}

fn sync_display_version_at(runtime: &Path, key_path: &str, publisher: &str) -> Result<bool> {
    if runtime
        .file_name()
        .and_then(|name| name.to_str())
        .is_none_or(|name| !name.eq_ignore_ascii_case("runtime"))
    {
        return Err(fail());
    }
    let Some(installation) = crate::install::inspect_install_destination(runtime)? else {
        return Err(fail());
    };
    // Inspection already validates the no-follow namespace and every marker
    // hash. There is no runtime mutation or handoff before this metadata-only
    // write; repeating the identical full-tree scan adds no trust boundary.
    // Lifecycle mutations still call ManagedInstallation::revalidate.
    let root = runtime.parent().ok_or_else(fail)?;
    update_existing(key_path, root, publisher, installation.version())
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fixture {
        key: Key,
        path: String,
        root: tempfile::TempDir,
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            unsafe {
                RegDeleteTreeW(HKEY_CURRENT_USER, wide(&self.path).as_ptr());
            }
        }
    }
    fn write(key: &Key, name: &str, value: &str) {
        let value = wide(value);
        assert_eq!(
            unsafe {
                RegSetValueExW(
                    key.0,
                    wide(name).as_ptr(),
                    0,
                    REG_SZ,
                    value.as_ptr().cast(),
                    (value.len() * 2) as u32,
                )
            },
            0
        )
    }
    fn fixture() -> Fixture {
        let path = format!(r"Software\OrbitChatMetadataTests\{}", uuid::Uuid::new_v4());
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir(root.path().join("uninstall")).unwrap();
        let uninstaller = root.path().join("uninstall/unins000.exe");
        std::fs::write(&uninstaller, b"Owned test fixture, never executed").unwrap();
        let mut raw = ptr::null_mut();
        assert_eq!(
            unsafe {
                RegCreateKeyExW(
                    HKEY_CURRENT_USER,
                    wide(&path).as_ptr(),
                    0,
                    ptr::null(),
                    0,
                    KEY_ALL_ACCESS | KEY_WOW64_64KEY,
                    ptr::null(),
                    &mut raw,
                    ptr::null_mut(),
                )
            },
            0
        );
        let key = Key(raw);
        for (name, value) in [
            ("DisplayName", "OrbitChat"),
            ("Publisher", "OrbitChat Private Release"),
            ("DisplayVersion", "0.1.0"),
            ("Sentinel", "preserve"),
        ] {
            write(&key, name, value)
        }
        write(&key, "InstallLocation", root.path().to_str().unwrap());
        write(
            &key,
            "UninstallString",
            &format!("\"{}\"", uninstaller.display()),
        );
        Fixture { key, path, root }
    }
    fn runtime(fixture: &Fixture) -> std::path::PathBuf {
        let runtime = fixture.root.path().join("runtime");
        std::fs::create_dir_all(runtime.join("lib")).unwrap();
        std::fs::write(
            runtime.join("orbitchat.exe"),
            b"current fixture application",
        )
        .unwrap();
        std::fs::write(
            runtime.join("orbitchat-update.exe"),
            b"current fixture helper",
        )
        .unwrap();
        std::fs::write(runtime.join("lib/media.dll"), b"current fixture dependency").unwrap();
        crate::install::write_marker(&runtime, "0.1.7".parse().unwrap()).unwrap();
        runtime
    }
    #[test]
    fn metadata_sync_uses_the_current_inspected_runtime_version() {
        let f = fixture();
        let runtime = runtime(&f);
        assert!(sync_display_version_at(&runtime, &f.path, "OrbitChat Private Release").unwrap());
        assert_eq!(read(&f.key, "DisplayVersion").unwrap(), "0.1.7");
        assert_eq!(read(&f.key, "DisplayName").unwrap(), "Flint");
        assert_eq!(read(&f.key, "Sentinel").unwrap(), "preserve");
    }
    #[test]
    fn metadata_sync_rejects_changed_or_unowned_runtime_before_registry_write() {
        for case in [
            "executable",
            "dependency",
            "marker",
            "unknown-file",
            "unknown-directory",
        ] {
            let f = fixture();
            let runtime = runtime(&f);
            match case {
                "executable" => std::fs::write(runtime.join("orbitchat.exe"), b"changed").unwrap(),
                "dependency" => std::fs::write(runtime.join("lib/media.dll"), b"changed").unwrap(),
                "marker" => std::fs::remove_file(runtime.join("native-install.json")).unwrap(),
                "unknown-file" => {
                    std::fs::write(runtime.join("operator.txt"), b"preserve").unwrap()
                }
                "unknown-directory" => std::fs::create_dir(runtime.join("operator")).unwrap(),
                _ => unreachable!(),
            }
            assert!(
                sync_display_version_at(&runtime, &f.path, "OrbitChat Private Release").is_err(),
                "{case}"
            );
            assert_eq!(read(&f.key, "DisplayVersion").unwrap(), "0.1.0", "{case}");
            assert_eq!(read(&f.key, "Sentinel").unwrap(), "preserve");
        }
    }
    #[test]
    fn legacy_name_migrates_and_flint_registration_accepts_updates_and_rollback() {
        let f = fixture();
        for version in ["0.1.1", "0.1.0"] {
            assert!(
                update_existing(
                    &f.path,
                    f.root.path(),
                    "OrbitChat Private Release",
                    &version.parse().unwrap()
                )
                .unwrap()
            );
            assert_eq!(read(&f.key, "DisplayVersion").unwrap(), version);
            assert_eq!(read(&f.key, "DisplayName").unwrap(), "Flint");
            assert_eq!(read(&f.key, "Sentinel").unwrap(), "preserve");
            assert_eq!(
                read(&f.key, "InstallLocation").unwrap(),
                f.root.path().to_str().unwrap()
            );
        }
    }
    #[test]
    fn missing_key_is_not_created() {
        let root = tempfile::tempdir().unwrap();
        let path = format!(r"Software\OrbitChatMetadataTests\{}", uuid::Uuid::new_v4());
        assert!(
            !update_existing(
                &path,
                root.path(),
                "OrbitChat Private Release",
                &"0.1.1".parse().unwrap()
            )
            .unwrap()
        );
    }
    #[test]
    fn portable_sibling_cannot_change_inno_metadata() {
        let f = fixture();
        let portable = f.root.path().join("portable");
        std::fs::create_dir(&portable).unwrap();
        assert!(sync_display_version(&portable).is_err());
        assert_eq!(read(&f.key, "DisplayVersion").unwrap(), "0.1.0");
    }
    #[test]
    fn foreign_and_ambiguous_registration_remain_untouched() {
        let f = fixture();
        write(&f.key, "DisplayName", "Foreign");
        assert!(
            update_existing(
                &f.path,
                f.root.path(),
                "OrbitChat Private Release",
                &"0.1.1".parse().unwrap()
            )
            .is_err()
        );
        assert_eq!(read(&f.key, "DisplayVersion").unwrap(), "0.1.0");
        write(&f.key, "DisplayName", "OrbitChat");
        std::fs::write(f.root.path().join("uninstall/foreign.exe"), b"preserve").unwrap();
        assert!(
            update_existing(
                &f.path,
                f.root.path(),
                "OrbitChat Private Release",
                &"0.1.1".parse().unwrap()
            )
            .is_err()
        );
        assert_eq!(read(&f.key, "Sentinel").unwrap(), "preserve");
    }
}
