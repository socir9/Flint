//! Windows installer entry points reuse the updater's trust and managed marker.
use orbitchat_update_core::{Error, Result, authority, config, install, release_fs};
use std::{
    fs::File,
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Component, Path, PathBuf},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, ERROR_INVALID_PARAMETER, GetLastError, HANDLE, INVALID_HANDLE_VALUE,
        WAIT_OBJECT_0,
    },
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        },
        Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
            QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
        },
    },
    UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE},
};

#[derive(Debug, PartialEq, Eq)]
enum Action {
    Preflight,
    Clean,
}
fn canonical_argument(path: &Path) -> bool {
    path.is_absolute()
        && !path
            .components()
            .any(|part| matches!(part, Component::CurDir | Component::ParentDir))
}
fn arguments(args: &[String]) -> Result<(Action, PathBuf, PathBuf)> {
    if args.len() != 3 {
        return Err(Error::new(
            "arguments",
            "Installer requires action, runtime root and signed caller",
        ));
    }
    let action = match args[0].as_str() {
        "installer-preflight" => Action::Preflight,
        "installer-clean" => Action::Clean,
        _ => return Err(Error::new("arguments", "Unknown installer action")),
    };
    let root = PathBuf::from(&args[1]);
    let caller = PathBuf::from(&args[2]);
    if !canonical_argument(&root)
        || root.file_name().and_then(|name| name.to_str()) != Some("runtime")
        || !canonical_argument(&caller)
        || caller.starts_with(&root)
    {
        return Err(Error::new(
            "unsafe-path",
            "Expected canonical runtime directory and external signed installer",
        ));
    }
    Ok((action, root, caller))
}

/// Called directly by the signed Inno Setup process while it holds the parent lock.
/// The caller argument is GetModuleFileNameW(0)'s actual running signed image,
/// including a signed Inno temporary self-copy. No shell intermediary is allowed.
pub fn run(args: &[String]) -> Result<()> {
    let (action, root, caller_path) = arguments(args)?;
    let configuration = config::public()?;
    if !matches!(
        configuration.profile,
        config::Profile::Production | config::Profile::PrivateSelfSigned
    ) {
        return Err(Error::new(
            "authority",
            "Installer requires an explicitly signed production or private release helper",
        ));
    }
    let policy = configuration
        .windows_publisher
        .as_ref()
        .ok_or_else(|| Error::new("authority", "Installer publisher policy is unavailable"))?;
    // No trust is imported here. Private verification includes exact per-user
    // Root/TrustedPublisher trust and the same leaf policy as the runtime.
    let verify = |file: &LockedExecutable| {
        authority::verify_windows_file_for_profile(&file.path, policy, configuration.profile)
            .map_err(|error| {
                let instruction = if configuration.profile == config::Profile::PrivateSelfSigned {
                    "Install only the supplied public CER in CurrentUser Root and TrustedPublisher after checking this identity."
                } else { "Use an OS-trusted public release matching this publisher policy." };
                Error::new(error.code, format!("{} Expected publisher subject: {}; certificate thumbprint(s): {}. {}", error.message, policy.name, policy.thumbprints.join(", "), instruction))
            })
    };
    let helper = LockedExecutable::open(&std::env::current_exe()?)?;
    verify(&helper)?;
    let caller = LockedExecutable::open(&caller_path)?;
    let parent = invoking_parent(&caller.path)?;
    verify(&caller)?;
    let installation = install::inspect_install_destination(&root)?;
    let canonical_root = root
        .parent()
        .ok_or_else(|| Error::new("unsafe-path", "Missing runtime parent"))?
        .canonicalize()?
        .join("runtime");
    if caller.path.starts_with(&canonical_root) || helper.path.starts_with(&canonical_root) {
        return Err(Error::new(
            "installer",
            "Signed installer and independent helper must execute outside the runtime",
        ));
    }
    if let Some(installation) = installation {
        let [app, updater] = orbitchat_update_core::layout::installed(&root);
        let app = LockedExecutable::open(&root.join(app))?;
        let updater = LockedExecutable::open(&root.join(updater))?;
        if helper.path == updater.path {
            return Err(Error::new(
                "installer",
                "Installer lifecycle must use an independent temporary helper",
            ));
        }
        verify(&app)?;
        verify(&updater)?;
        installation.revalidate()?;
        stop_runtime(&root, Duration::from_secs(10))?;
        installation.revalidate()?;
        drop((app, updater));
        if action == Action::Clean {
            installation.remove_owned()?;
        }
    } else if action == Action::Clean {
        return Err(Error::new(
            "installation",
            "Unmanaged or missing runtime cannot be uninstalled",
        ));
    }
    // Hold the verified exact caller process and files until all work completes.
    drop((helper, caller, parent));
    println!(
        "{}",
        serde_json::json!({"status": if action == Action::Clean {"installer-cleaned"} else {"installer-ready"}})
    );
    Ok(())
}

struct LockedExecutable {
    path: PathBuf,
    _file: File,
}
impl LockedExecutable {
    fn open(path: &Path) -> Result<Self> {
        if !canonical_argument(path) {
            return Err(Error::new(
                "unsafe-path",
                "Canonical executable path required",
            ));
        }
        let parent = release_fs::open(
            path.parent()
                .ok_or_else(|| Error::new("unsafe-path", "Executable parent unavailable"))?,
            false,
        )?;
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| Error::new("unsafe-path", "Executable name unavailable"))?;
        release_fs::check(&parent, name, false)?;
        // Keep a non-write/non-delete shared handle across verification and action.
        // OPEN_REPARSE_POINT ensures a replaced leaf cannot redirect this open.
        let file = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .custom_flags(0x00200000)
            .open(path)?;
        let metadata = file.metadata()?;
        if !metadata.is_file()
            || metadata.file_attributes() & 0x400 != 0
            || metadata.len() == 0
            || metadata.len() > 512 * 1024 * 1024
        {
            return Err(Error::new(
                "unsafe-path",
                "Unsafe signed installer/runtime executable",
            ));
        }
        Ok(Self {
            path: path.canonicalize()?,
            _file: file,
        })
    }
}

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
struct ProcessEntry {
    pid: u32,
    parent: u32,
    name: String,
}
fn process_entries() -> Result<Vec<ProcessEntry>> {
    unsafe {
        let raw = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if raw == INVALID_HANDLE_VALUE {
            return Err(Error::new(
                "process",
                "Cannot enumerate installation processes",
            ));
        }
        let snapshot = Handle(raw);
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut available = Process32FirstW(snapshot.0, &mut entry);
        let mut result = Vec::new();
        while available != 0 {
            if result.len() >= 100_000 {
                return Err(Error::new("process", "Process snapshot exceeds limit"));
            }
            let length = entry
                .szExeFile
                .iter()
                .position(|word| *word == 0)
                .unwrap_or(entry.szExeFile.len());
            result.push(ProcessEntry {
                pid: entry.th32ProcessID,
                parent: entry.th32ParentProcessID,
                name: String::from_utf16_lossy(&entry.szExeFile[..length]),
            });
            available = Process32NextW(snapshot.0, &mut entry);
        }
        if GetLastError() != 18 {
            return Err(Error::new(
                "process",
                "Incomplete installation process snapshot",
            ));
        }
        Ok(result)
    }
}
fn open_process(pid: u32, terminate: bool) -> Result<Option<Handle>> {
    unsafe {
        let handle = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION
                | PROCESS_SYNCHRONIZE
                | if terminate { PROCESS_TERMINATE } else { 0 },
            0,
            pid,
        );
        if handle.is_null() {
            if GetLastError() == ERROR_INVALID_PARAMETER {
                return Ok(None);
            }
            return Err(Error::new(
                "busy",
                "Cannot inspect a potentially installation-owned process; installation preserved",
            ));
        }
        Ok(Some(Handle(handle)))
    }
}
fn image(handle: &Handle) -> Result<PathBuf> {
    let mut buffer = vec![0u16; 32768];
    let mut length = buffer.len() as u32;
    if unsafe { QueryFullProcessImageNameW(handle.0, 0, buffer.as_mut_ptr(), &mut length) } == 0 {
        return Err(Error::new("process", "Cannot verify process executable"));
    }
    Ok(PathBuf::from(String::from_utf16_lossy(&buffer[..length as usize])).canonicalize()?)
}
fn invoking_parent(expected: &Path) -> Result<Handle> {
    let parent = process_entries()?
        .into_iter()
        .find(|entry| entry.pid == std::process::id())
        .ok_or_else(|| {
            Error::new(
                "process",
                "Installer helper process is absent from snapshot",
            )
        })?
        .parent;
    let handle = open_process(parent, false)?
        .ok_or_else(|| Error::new("process", "Signed invoking installer has already exited"))?;
    if image(&handle)? != expected {
        return Err(Error::new(
            "authority",
            "Caller path does not identify the actual signed installer parent",
        ));
    }
    Ok(handle)
}

struct OwnedProcess {
    handle: Handle,
    pid: u32,
    path: PathBuf,
    helper: bool,
}
fn owned_processes(root: &Path) -> Result<Vec<OwnedProcess>> {
    let [app_name, helper_name] = orbitchat_update_core::layout::installed(root);
    let app = root.join(app_name).canonicalize()?;
    let helper = root.join(helper_name).canonicalize().ok();
    let mut owned = Vec::new();
    for entry in process_entries()? {
        // Names only bound enumeration work. Ownership is decided by the full
        // canonical image of a stable process handle, never by a global name.
        if !entry.name.eq_ignore_ascii_case(app_name)
            && !entry.name.eq_ignore_ascii_case(helper_name)
        {
            continue;
        }
        let Some(handle) = open_process(entry.pid, false)? else {
            continue;
        };
        if unsafe { WaitForSingleObject(handle.0, 0) } == WAIT_OBJECT_0 {
            continue;
        }
        let path = image(&handle)?;
        let is_helper = helper.as_ref() == Some(&path);
        if path == app || is_helper {
            if entry.pid == std::process::id() {
                return Err(Error::new(
                    "busy",
                    "Installer helper must execute outside the managed runtime",
                ));
            }
            owned.push(OwnedProcess {
                handle,
                pid: entry.pid,
                path,
                helper: is_helper,
            });
            if owned.len() > 64 {
                return Err(Error::new(
                    "busy",
                    "Owned process count exceeds the bounded installer limit",
                ));
            }
        }
    }
    Ok(owned)
}
fn exited(process: &OwnedProcess) -> bool {
    unsafe { WaitForSingleObject(process.handle.0, 0) == WAIT_OBJECT_0 }
}
unsafe extern "system" fn close_window(
    window: windows_sys::Win32::Foundation::HWND,
    parameter: isize,
) -> i32 {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(window, &mut pid);
    }
    if pid == parameter as u32 {
        unsafe {
            PostMessageW(window, WM_CLOSE, 0, 0);
        }
    }
    1
}
fn stop_runtime(root: &Path, grace: Duration) -> Result<()> {
    let owned = owned_processes(root)?;
    let deadline = Instant::now() + grace;
    // An active updater must finish safely; it is never force-terminated.
    while owned
        .iter()
        .any(|process| process.helper && !exited(process))
    {
        if Instant::now() >= deadline {
            return Err(Error::new(
                "busy",
                "Owned updater is active; installation preserved",
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    for process in owned
        .iter()
        .filter(|process| !process.helper && !exited(process))
    {
        unsafe {
            EnumWindows(Some(close_window), process.pid as isize);
        }
    }
    let deadline = Instant::now() + grace;
    while owned
        .iter()
        .any(|process| !process.helper && !exited(process))
    {
        if Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let forced_deadline = Instant::now() + Duration::from_secs(5);
    for process in owned
        .iter()
        .filter(|process| !process.helper && !exited(process))
    {
        // Reopening cannot reuse a PID unnoticed: the original stable handle
        // must still be live, and both handles must have the exact owned image.
        if image(&process.handle)? != process.path {
            return Err(Error::new("busy", "Owned application process changed"));
        }
        let Some(termination) = open_process(process.pid, true)? else {
            continue;
        };
        if exited(process) {
            continue;
        }
        if image(&termination)? != process.path {
            return Err(Error::new(
                "busy",
                "Owned application identity changed before stopping",
            ));
        }
        let remaining = forced_deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero()
            || unsafe { TerminateProcess(termination.0, 0) } == 0
            || unsafe {
                WaitForSingleObject(termination.0, remaining.as_millis().min(5_000) as u32)
            } != WAIT_OBJECT_0
        {
            return Err(Error::new(
                "busy",
                "Owned application did not stop; runtime preserved",
            ));
        }
    }
    if owned_processes(root)?
        .iter()
        .any(|process| !exited(process))
    {
        return Err(Error::new(
            "busy",
            "An owned process restarted during installer preflight",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installer_arguments_accept_only_exact_actions_and_three_arguments() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("runtime");
        let caller = temp.path().join("setup.exe");
        for (name, want) in [
            ("installer-preflight", Action::Preflight),
            ("installer-clean", Action::Clean),
        ] {
            let args = vec![
                name.into(),
                root.to_str().unwrap().into(),
                caller.to_str().unwrap().into(),
            ];
            assert_eq!(
                arguments(&args).unwrap(),
                (want, root.clone(), caller.clone())
            );
            let mut excessive = args.clone();
            excessive.push("ignored".into());
            assert!(arguments(&excessive).is_err());
        }
        assert!(arguments(&[]).is_err());
        assert!(
            arguments(&[
                "erase".into(),
                root.to_str().unwrap().into(),
                caller.to_str().unwrap().into()
            ])
            .is_err()
        );
    }

    #[test]
    fn runtime_boundary_and_executable_arguments_reject_aliases_and_ancestors() {
        let temp = tempfile::tempdir().unwrap();
        for root in [
            temp.path().to_owned(),
            temp.path().join("../runtime"),
            PathBuf::from("relative/runtime"),
        ] {
            assert!(
                arguments(&[
                    "installer-clean".into(),
                    root.to_str().unwrap().into(),
                    temp.path().join("unins000.exe").to_str().unwrap().into()
                ])
                .is_err()
            );
        }
        let root = temp.path().join("runtime");
        for caller in [
            PathBuf::from("relative.exe"),
            root.join("orbitchat.exe"),
            temp.path().join("../setup.exe"),
        ] {
            assert!(
                arguments(&[
                    "installer-clean".into(),
                    root.to_str().unwrap().into(),
                    caller.to_str().unwrap().into()
                ])
                .is_err()
            );
        }
    }

    #[test]
    fn development_or_fixture_helper_cannot_perform_installer_mutations() {
        if matches!(
            orbitchat_update_core::config::profile().unwrap(),
            orbitchat_update_core::config::Profile::Development
                | orbitchat_update_core::config::Profile::Fixture
        ) {
            let temp = tempfile::tempdir().unwrap();
            let root = temp.path().join("runtime");
            assert!(
                run(&[
                    "installer-preflight".into(),
                    root.to_str().unwrap().into(),
                    temp.path().join("setup.exe").to_str().unwrap().into()
                ])
                .is_err()
            );
            assert!(!root.exists());
        }
    }

    #[test]
    fn owned_child_fixture() {
        if std::env::var("ORBITCHAT_INSTALLER_CHILD").as_deref() == Ok("1") {
            std::thread::sleep(std::time::Duration::from_secs(30));
        }
    }

    fn child(path: &Path) -> std::process::Child {
        std::fs::copy(std::env::current_exe().unwrap(), path).unwrap();
        let mut command = std::process::Command::new(path);
        crate::process::hidden(&mut command);
        command
            .args([
                "--exact",
                "installer::tests::owned_child_fixture",
                "--nocapture",
            ])
            .env("ORBITCHAT_INSTALLER_CHILD", "1")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        command.spawn().unwrap()
    }

    #[test]
    fn shutdown_stops_only_owned_full_path_and_preserves_other_installation() {
        let temp = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let mut app = child(&temp.path().join("orbitchat.exe"));
        let mut unrelated = child(&outside.path().join("orbitchat.exe"));
        // Exercise a graceful wait longer than the subsequent forced-stop
        // budget, so that budget must start after graceful shutdown expires.
        let result = stop_runtime(temp.path(), std::time::Duration::from_millis(5_100));
        let app_exited = app.try_wait().unwrap().is_some();
        let unrelated_running = unrelated.try_wait().unwrap().is_none();
        // Test cleanup affects only the two processes this test itself created.
        if !app_exited {
            app.kill().unwrap();
        }
        unrelated.kill().unwrap();
        app.wait().unwrap();
        unrelated.wait().unwrap();
        assert!(result.is_ok(), "{result:?}");
        assert!(app_exited);
        assert!(unrelated_running);
    }

    #[test]
    fn active_owned_update_helper_blocks_shutdown_before_application_is_stopped() {
        let temp = tempfile::tempdir().unwrap();
        let mut app = child(&temp.path().join("orbitchat.exe"));
        let mut helper = child(&temp.path().join("orbitchat-update.exe"));
        let result = stop_runtime(temp.path(), std::time::Duration::from_millis(100));
        let app_running = app.try_wait().unwrap().is_none();
        let helper_running = helper.try_wait().unwrap().is_none();
        app.kill().unwrap();
        helper.kill().unwrap();
        app.wait().unwrap();
        helper.wait().unwrap();
        assert!(result.is_err());
        assert!(app_running && helper_running);
    }

    #[test]
    fn locked_executable_prevents_mutation_until_verification_guard_is_dropped() {
        let temp = tempfile::tempdir().unwrap();
        let executable = temp.path().join("setup.exe");
        std::fs::write(&executable, b"bounded executable fixture").unwrap();
        let guard = LockedExecutable::open(&executable).unwrap();
        assert!(
            std::fs::OpenOptions::new()
                .write(true)
                .open(&executable)
                .is_err()
        );
        assert!(std::fs::remove_file(&executable).is_err());
        drop(guard);
        std::fs::remove_file(&executable).unwrap();
    }

    #[test]
    fn caller_binding_uses_actual_parent_image_and_rejects_another_executable() {
        let entry = process_entries()
            .unwrap()
            .into_iter()
            .find(|entry| entry.pid == std::process::id())
            .unwrap();
        let parent = open_process(entry.parent, false).unwrap().unwrap();
        let parent_image = image(&parent).unwrap();
        assert!(invoking_parent(&parent_image).is_ok());
        assert!(
            invoking_parent(&std::env::current_exe().unwrap().canonicalize().unwrap()).is_err()
        );
    }
}
