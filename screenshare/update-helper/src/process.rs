use orbitchat_update_core::{Error, Result};
use std::{
    io::Read,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[path = "handoff.rs"]
pub mod handoff;

pub fn hidden(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    #[cfg(not(windows))]
    let _ = command;
}
/// An independent helper must not inherit the coordinator's response pipes.
/// Windows otherwise keeps EOF open while that helper waits for the app to exit.
pub fn prevent_stdio_inheritance() -> Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
        for handle in [
            std::io::stdout().as_raw_handle(),
            std::io::stderr().as_raw_handle(),
        ] {
            if unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) } == 0 {
                return Err(std::io::Error::last_os_error().into());
            }
        }
    }
    Ok(())
}
/// Only the already-supported renderer choice can cross an update restart.
pub fn restart_arguments(args: &[String]) -> Result<&[String]> {
    match args {
        [] => Ok(args),
        [flag, value] if flag == "--renderer" && matches!(value.as_str(), "gpu" | "software") => {
            Ok(args)
        }
        [flag, path]
            if matches!(flag.as_str(), "--fixture-update" | "--fixture-recovered")
                && matches!(
                    orbitchat_update_core::config::profile()?,
                    orbitchat_update_core::config::Profile::Fixture
                        | orbitchat_update_core::config::Profile::PrivateSelfSigned
                )
                && Path::new(path).is_absolute()
                && path.len() <= 2048 =>
        {
            Ok(args)
        }
        _ => Err(Error::new(
            "arguments",
            "Unsupported native restart arguments",
        )),
    }
}
pub fn user_profile(name: &str) -> Result<&str> {
    if name.is_empty()
        || name.len() > 40
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
    {
        return Err(Error::new("profile", "Invalid update restart profile"));
    }
    Ok(name)
}
#[cfg(target_os = "linux")]
pub fn authenticated_user(uid: u32, claimed_gid: Option<u32>) -> Result<(u32, u32)> {
    let account = account_identity(uid, claimed_gid)?;
    Ok((account.uid, account.gid))
}
#[cfg(target_os = "linux")]
struct Account {
    uid: u32,
    gid: u32,
    login: String,
    home: std::path::PathBuf,
}
#[cfg(target_os = "linux")]
fn account_identity(uid: u32, claimed_gid: Option<u32>) -> Result<Account> {
    let bytes = output(
        Command::new("/usr/bin/getent").args(["passwd", &uid.to_string()]),
        Duration::from_secs(15),
    )?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| Error::new("privilege", "Invalid invoking account identity"))?;
    let lines: Vec<_> = text.lines().collect();
    if lines.len() != 1 {
        return Err(Error::new(
            "privilege",
            "Ambiguous invoking account identity",
        ));
    }
    let fields: Vec<_> = lines[0].split(':').collect();
    if fields.len() != 7 || fields[2].parse::<u32>().ok() != Some(uid) {
        return Err(Error::new(
            "privilege",
            "Invoking account does not match authenticated UID",
        ));
    }
    let gid = fields[3]
        .parse()
        .map_err(|_| Error::new("privilege", "Invalid invoking account group"))?;
    if claimed_gid.is_some_and(|claim| claim != gid) {
        return Err(Error::new(
            "privilege",
            "Restart group does not match authenticated account",
        ));
    }
    if fields[0].is_empty()
        || fields[0].len() > 64
        || !fields[0]
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
    {
        return Err(Error::new("context", "Invalid invoking account login"));
    }
    let home = std::path::PathBuf::from(fields[5]);
    owned_context_path(&home, uid, ContextKind::Directory, false)?;
    Ok(Account {
        uid,
        gid,
        login: fields[0].into(),
        home,
    })
}
#[cfg(target_os = "linux")]
#[derive(Clone, Copy)]
enum ContextKind {
    Directory,
    File,
    Socket,
}
#[cfg(target_os = "linux")]
fn owned_context_path(path: &Path, uid: u32, kind: ContextKind, private: bool) -> Result<()> {
    use std::os::unix::fs::{FileTypeExt, MetadataExt};
    use std::path::Component;
    if !path.is_absolute() || path.as_os_str().len() > 2048 {
        return Err(Error::new("context", "Invalid user context path"));
    }
    let mut current = std::path::PathBuf::from("/");
    let components: Vec<_> = path
        .components()
        .filter(|c| !matches!(c, Component::RootDir))
        .collect();
    if components.is_empty() {
        return Err(Error::new(
            "context",
            "User context cannot use filesystem root",
        ));
    }
    if components
        .iter()
        .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(Error::new("context", "Noncanonical user context path"));
    }
    let mut last_owned = false;
    for (index, component) in components.iter().enumerate() {
        let Component::Normal(name) = component else {
            return Err(Error::new("context", "Noncanonical user context path"));
        };
        current.push(name);
        let metadata = match std::fs::symlink_metadata(&current) {
            Ok(m) => m,
            Err(e)
                if e.kind() == std::io::ErrorKind::NotFound
                    && matches!(kind, ContextKind::Directory)
                    && last_owned =>
            {
                return Ok(());
            }
            Err(_) => return Err(Error::new("context", "User context path is unavailable")),
        };
        if metadata.file_type().is_symlink() {
            return Err(Error::new(
                "context",
                "Redirected user context path rejected",
            ));
        }
        last_owned = metadata.uid() == uid;
        if index + 1 == components.len() {
            let correct = match kind {
                ContextKind::Directory => metadata.is_dir(),
                ContextKind::File => metadata.is_file(),
                ContextKind::Socket => metadata.file_type().is_socket(),
            };
            if !correct
                || !last_owned
                // Session socket DAC commonly permits everyone; the enclosing
                // authenticated mode-700 runtime directory is its access boundary.
                || (!matches!(kind,ContextKind::Socket) && metadata.mode() & 0o002 != 0)
                || (private && metadata.mode() & 0o077 != 0)
            {
                return Err(Error::new(
                    "context",
                    "User context ownership or permissions are invalid",
                ));
            }
        } else if !metadata.is_dir() {
            return Err(Error::new("context", "Invalid user context ancestor"));
        }
    }
    Ok(())
}
#[cfg(target_os = "linux")]
const USER_ENVIRONMENT: &[&str] = &[
    "XDG_DATA_HOME",
    "XDG_CONFIG_HOME",
    "XDG_CACHE_HOME",
    "XDG_STATE_HOME",
    "XDG_RUNTIME_DIR",
    "DBUS_SESSION_BUS_ADDRESS",
    "DISPLAY",
    "XAUTHORITY",
    "WAYLAND_DISPLAY",
    "LANG",
    "LC_ALL",
    "ORBITCHAT_PROFILE",
    "ORBITCHAT_DEVELOPMENT",
    "ORBITCHAT_API_BASE_URL",
    "ORBITCHAT_MEDIA_URL",
    "ORBITCHAT_STORAGE_URL",
];
#[cfg(target_os = "linux")]
fn validate_restart_context(context: &orbitchat_update_core::pacman::RestartContext) -> Result<()> {
    let account = account_identity(context.uid, Some(context.gid))?;
    if context.schema != 1
        || context.login != account.login
        || context.home != account.home
        || context.environment.len() > USER_ENVIRONMENT.len()
    {
        return Err(Error::new("context", "Restart context account changed"));
    }
    user_profile(&context.profile)?;
    for (key, value) in &context.environment {
        if !USER_ENVIRONMENT.contains(&key.as_str())
            || value.len() > 2048
            || value.bytes().any(|b| b == 0 || b < 0x20)
        {
            return Err(Error::new(
                "context",
                "Unsupported user restart environment",
            ));
        }
        match key.as_str() {
            "XDG_DATA_HOME" | "XDG_CONFIG_HOME" | "XDG_CACHE_HOME" | "XDG_STATE_HOME" => {
                owned_context_path(Path::new(value), context.uid, ContextKind::Directory, false)?
            }
            "XDG_RUNTIME_DIR" => {
                owned_context_path(Path::new(value), context.uid, ContextKind::Directory, true)?
            }
            "XAUTHORITY" => {
                owned_context_path(Path::new(value), context.uid, ContextKind::File, true)?
            }
            "DISPLAY" => {
                let display = value.strip_prefix(':').ok_or_else(|| {
                    Error::new("context", "Only local user displays may be restored")
                })?;
                let pieces: Vec<_> = display.split('.').collect();
                if pieces.len() > 2
                    || pieces.iter().any(|p| {
                        p.is_empty() || p.len() > 5 || !p.bytes().all(|b| b.is_ascii_digit())
                    })
                {
                    return Err(Error::new("context", "Invalid user display"));
                }
            }
            "WAYLAND_DISPLAY" => {
                let runtime = context.environment.get("XDG_RUNTIME_DIR").ok_or_else(|| {
                    Error::new("context", "Wayland requires private user runtime directory")
                })?;
                owned_context_path(
                    Path::new(runtime),
                    context.uid,
                    ContextKind::Directory,
                    true,
                )?;
                if value.is_empty()
                    || value.len() > 64
                    || value == "."
                    || value == ".."
                    || !value
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
                {
                    return Err(Error::new("context", "Invalid user Wayland socket"));
                }
                owned_context_path(
                    &Path::new(runtime).join(value),
                    context.uid,
                    ContextKind::Socket,
                    false,
                )?;
            }
            "DBUS_SESSION_BUS_ADDRESS" => {
                let runtime = context.environment.get("XDG_RUNTIME_DIR").ok_or_else(|| {
                    Error::new(
                        "context",
                        "Session bus requires private user runtime directory",
                    )
                })?;
                owned_context_path(
                    Path::new(runtime),
                    context.uid,
                    ContextKind::Directory,
                    true,
                )?;
                let address = value.strip_prefix("unix:path=").ok_or_else(|| {
                    Error::new("context", "Only an owned local session bus may be restored")
                })?;
                let parts: Vec<_> = address.split(',').collect();
                if parts.len() > 2
                    || (parts.len() == 2
                        && parts[1].strip_prefix("guid=").is_none_or(|g| {
                            g.len() != 32 || !g.bytes().all(|b| b.is_ascii_hexdigit())
                        }))
                {
                    return Err(Error::new("context", "Invalid session bus address"));
                }
                let socket = Path::new(parts[0]);
                if !socket.starts_with(Path::new(runtime)) || parts[0].contains('%') {
                    return Err(Error::new(
                        "context",
                        "Session bus leaves owned runtime directory",
                    ));
                }
                owned_context_path(socket, context.uid, ContextKind::Socket, false)?;
            }
            "ORBITCHAT_PROFILE" if value != &context.profile => {
                return Err(Error::new("context", "User profile changed during capture"));
            }
            "ORBITCHAT_DEVELOPMENT" if value != "1" => {
                return Err(Error::new("context", "Invalid development origin context"));
            }
            "LANG" | "LC_ALL"
                if value.is_empty()
                    || value.len() > 64
                    || !value
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._@-".contains(&b)) =>
            {
                return Err(Error::new("context", "Invalid user locale"));
            }
            _ => {}
        }
    }
    if context.expected_profile_directory()? != context.profile_directory {
        return Err(Error::new(
            "context",
            "Actual user profile directory differs from handoff",
        ));
    }
    owned_context_path(
        &context.profile_directory,
        context.uid,
        ContextKind::Directory,
        true,
    )?;
    Ok(())
}
#[cfg(target_os = "linux")]
fn restart_context_from_values(
    uid: u32,
    profile: &str,
    directory: &Path,
    mut values: std::collections::BTreeMap<String, String>,
) -> Result<orbitchat_update_core::pacman::RestartContext> {
    let account = account_identity(uid, None)?;
    values.retain(|key, _| USER_ENVIRONMENT.contains(&key.as_str()));
    if values.get("XDG_DATA_HOME").is_some_and(|value| !Path::new(value).is_absolute()) {
        values.remove("XDG_DATA_HOME");
    }
    if values
        .get("ORBITCHAT_PROFILE")
        .map(String::as_str)
        .unwrap_or("default")
        != profile
    {
        return Err(Error::new(
            "context",
            "Invoking profile does not match handoff",
        ));
    }
    let context = orbitchat_update_core::pacman::RestartContext {
        schema: 1,
        uid: account.uid,
        gid: account.gid,
        home: account.home,
        login: account.login,
        profile: profile.into(),
        profile_directory: directory.into(),
        environment: values,
        owner_pid: 0,
        owner_generation: (0, 0, 0),
    };
    validate_restart_context(&context)?;
    Ok(context)
}
#[cfg(target_os = "linux")]
pub fn capture_restart_context(
    pid: u32,
    uid: u32,
    profile: &str,
    directory: &Path,
) -> Result<orbitchat_update_core::pacman::RestartContext> {
    use std::os::unix::fs::MetadataExt;
    let proc = std::path::PathBuf::from(format!("/proc/{pid}"));
    let before = std::fs::metadata(&proc)?;
    let generation = (before.ino(), before.ctime(), before.ctime_nsec());
    if before.uid() != uid {
        return Err(Error::new(
            "context",
            "Invoking process belongs to another user",
        ));
    }
    let context = if std::fs::metadata("/proc/self")?.uid() == uid {
        read_invoking_context(pid, uid, profile, directory)?
    } else {
        let account = account_identity(uid, None)?;
        let mut command = Command::new("/usr/bin/setpriv");
        command
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", &account.home)
            .env("USER", &account.login)
            .env("LOGNAME", &account.login)
            .env("DISABLE_TELEMETRY", "1")
            .current_dir(&account.home)
            .args([
                "--reuid",
                &uid.to_string(),
                "--regid",
                &account.gid.to_string(),
                "--init-groups",
                "--",
                "/usr/bin/orbitchat-update",
                "capture-context",
                &pid.to_string(),
                &uid.to_string(),
                profile,
            ])
            .arg(directory);
        let bytes = output(&mut command, Duration::from_secs(20))?;
        if bytes.len() > 16384 {
            return Err(Error::new("context", "Allowed user context exceeds bound"));
        }
        serde_json::from_slice(&bytes)
            .map_err(|_| Error::new("context", "Invalid allowed user context record"))?
    };
    let after = std::fs::metadata(&proc)?;
    if after.uid() != uid
        || (after.ino(), after.ctime(), after.ctime_nsec()) != generation
        || context.owner_pid != pid
        || context.owner_generation != generation
        || context.uid != uid
        || context.profile != profile
        || context.profile_directory != directory
    {
        return Err(Error::new(
            "context",
            "Invoking process changed during context delegation",
        ));
    }
    validate_restart_context(&context)?;
    Ok(context)
}
#[cfg(target_os = "linux")]
pub fn read_invoking_context(
    pid: u32,
    uid: u32,
    profile: &str,
    directory: &Path,
) -> Result<orbitchat_update_core::pacman::RestartContext> {
    use std::os::unix::fs::MetadataExt;
    if std::fs::metadata("/proc/self")?.uid() != uid {
        return Err(Error::new(
            "context",
            "Context reader must run as invoking user",
        ));
    }
    capture_context_for_image(
        pid,
        uid,
        profile,
        directory,
        Path::new("/usr/bin/orbitchat-rust"),
        Some(Path::new("/usr/bin/flint")),
    )
}
// Packaging installs Flint and the legacy name as separate regular files. Accept
// only that explicit alias, with identical bytes and the live installed inode.
// A copied binary elsewhere, a replaced executable, or an unrelated PID fails.
#[cfg(target_os = "linux")]
fn invoking_image_matches(image: &Path, expected: &Path, alias: Option<&Path>) -> Result<bool> {
    use std::os::unix::fs::MetadataExt;
    let actual = std::fs::read_link(image)?;
    let expected = expected.canonicalize()?;
    let installed = if actual == expected {
        expected.clone()
    } else if let Some(alias) = alias {
        if actual != alias || alias.canonicalize()? != alias {
            return Ok(false);
        }
        alias.to_path_buf()
    } else {
        return Ok(false);
    };
    let mut live = std::fs::File::open(image)?;
    let current = std::fs::File::open(&installed)?;
    let live_meta = live.metadata()?;
    let current_meta = current.metadata()?;
    if !current_meta.is_file()
        || (live_meta.dev(), live_meta.ino()) != (current_meta.dev(), current_meta.ino())
    {
        return Ok(false);
    }
    if installed == expected {
        return Ok(true);
    }
    let mut legacy = std::fs::File::open(expected)?;
    if live_meta.len() != legacy.metadata()?.len() {
        return Ok(false);
    }
    let mut left = [0u8; 65536];
    let mut right = [0u8; 65536];
    let mut remaining = live_meta.len();
    while remaining > 0 {
        let count = remaining.min(left.len() as u64) as usize;
        live.read_exact(&mut left[..count])?;
        legacy.read_exact(&mut right[..count])?;
        if left[..count] != right[..count] {
            return Ok(false);
        }
        remaining -= count as u64;
    }
    Ok(true)
}
#[cfg(target_os = "linux")]
fn capture_context_for_image(
    pid: u32,
    uid: u32,
    profile: &str,
    directory: &Path,
    expected: &Path,
    alias: Option<&Path>,
) -> Result<orbitchat_update_core::pacman::RestartContext> {
    use std::os::unix::fs::MetadataExt;
    let proc = std::path::PathBuf::from(format!("/proc/{pid}"));
    let before = std::fs::metadata(&proc)?;
    let identity = (before.ino(), before.ctime(), before.ctime_nsec());
    if before.uid() != uid || !invoking_image_matches(&proc.join("exe"), expected, alias)? {
        return Err(Error::new(
            "context",
            "Restart context does not belong to invoking app",
        ));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(proc.join("environ"))?
        .take(262145)
        .read_to_end(&mut bytes)?;
    if bytes.len() > 262144 {
        bytes.fill(0);
        return Err(Error::new(
            "context",
            "Invoking environment exceeds its bound",
        ));
    }
    let parsed = (|| -> Result<std::collections::BTreeMap<String, String>> {
        let mut values = std::collections::BTreeMap::new();
        for entry in bytes.split(|b| *b == 0) {
            let Some(index) = entry.iter().position(|b| *b == b'=') else {
                continue;
            };
            let Ok(key) = std::str::from_utf8(&entry[..index]) else {
                continue;
            };
            if !USER_ENVIRONMENT.contains(&key) {
                continue;
            }
            let value = String::from_utf8(entry[index + 1..].to_vec())
                .map_err(|_| Error::new("context", "Invalid allowed user environment"))?;
            if values.insert(key.to_string(), value).is_some() {
                return Err(Error::new("context", "Duplicate allowed user context"));
            }
        }
        Ok(values)
    })();
    bytes.fill(0);
    let values = parsed?;
    let after = std::fs::metadata(&proc)?;
    if after.uid() != uid
        || (after.ino(), after.ctime(), after.ctime_nsec()) != identity
        || !invoking_image_matches(&proc.join("exe"), expected, alias)?
    {
        return Err(Error::new(
            "context",
            "Invoking app changed during context capture",
        ));
    }
    let mut context = restart_context_from_values(uid, profile, directory, values)?;
    context.owner_pid = pid;
    context.owner_generation = identity;
    Ok(context)
}
#[cfg(target_os = "linux")]
pub fn wait_context_owner_ready(
    context: &orbitchat_update_core::pacman::RestartContext,
    ready: impl FnOnce() -> Result<()>,
) -> Result<()> {
    use std::os::unix::fs::MetadataExt;
    let process = std::path::PathBuf::from(format!("/proc/{}", context.owner_pid));
    let metadata = std::fs::metadata(&process)?;
    if metadata.uid() != context.uid
        || (metadata.ino(), metadata.ctime(), metadata.ctime_nsec()) != context.owner_generation
    {
        return Err(Error::new(
            "context",
            "Invoking owner no longer matches captured process",
        ));
    }
    ready()?;
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        match std::fs::metadata(&process) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e.into()),
            Ok(m) if (m.ino(), m.ctime(), m.ctime_nsec()) != context.owner_generation => {
                return Ok(());
            }
            Ok(_) => {}
        }
        if Instant::now() >= deadline {
            return Err(Error::new(
                "busy",
                "OrbitChat did not exit; installation preserved",
            ));
        }
        thread::sleep(Duration::from_millis(50));
    }
}
#[cfg(target_os = "linux")]
pub fn restart_command(context: &orbitchat_update_core::pacman::RestartContext) -> Result<Command> {
    validate_restart_context(context)?;
    let mut command = Command::new("/usr/bin/setpriv");
    command
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", &context.home)
        .env("USER", &context.login)
        .env("LOGNAME", &context.login)
        .env("DISABLE_TELEMETRY", "1")
        .envs(&context.environment)
        .env("ORBITCHAT_PROFILE", &context.profile)
        .current_dir(&context.home)
        .args([
            "--reuid",
            &context.uid.to_string(),
            "--regid",
            &context.gid.to_string(),
            "--init-groups",
            "--",
        ]);
    Ok(command)
}
/// Every child is owned by this invocation; only its own timed-out child can be
/// killed. Capture is bounded and no shell or inherited stdin is used.
pub fn output(command: &mut Command, timeout: Duration) -> Result<Vec<u8>> {
    run_output(command, Some(timeout))
}
/// Package-manager mutation must not be killed on an arbitrary health timeout.
pub fn output_wait(command: &mut Command) -> Result<Vec<u8>> {
    run_output(command, None)
}
fn bounded_read(mut reader: impl Read) -> std::io::Result<(Vec<u8>, bool)> {
    let mut bytes = Vec::new();
    let mut buffer = [0; 4096];
    let mut truncated = false;
    loop {
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        let keep = count.min((64 * 1024usize).saturating_sub(bytes.len()));
        bytes.extend_from_slice(&buffer[..keep]);
        truncated |= keep < count;
    }
    Ok((bytes, truncated))
}
fn run_output(command: &mut Command, timeout: Option<Duration>) -> Result<Vec<u8>> {
    hidden(command);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn()?;
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let out = thread::spawn(move || bounded_read(stdout));
    let err = thread::spawn(move || bounded_read(stderr));
    let deadline = timeout.map(|timeout| Instant::now() + timeout);
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = out.join();
            let _ = err.join();
            return Err(Error::new("timeout", "Native updater child timed out"));
        }
        thread::sleep(Duration::from_millis(25));
    };
    let (stdout, out_truncated) = out
        .join()
        .map_err(|_| Error::new("process", "Output reader panicked"))??;
    let (stderr, err_truncated) = err
        .join()
        .map_err(|_| Error::new("process", "Error reader panicked"))??;
    if !status.success() {
        return Err(Error::new(
            "startup",
            format!(
                "Native command failed ({status}): {}",
                String::from_utf8_lossy(&stderr)
            ),
        ));
    }
    if out_truncated || err_truncated {
        return Err(Error::new(
            "process",
            "Native command output exceeded limit",
        ));
    }
    Ok(stdout)
}
pub fn health(binary: &Path, version: &semver::Version) -> Result<()> {
    let bytes = output(
        Command::new(binary).arg("--build-info"),
        Duration::from_secs(30),
    )?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| {
        Error::new(
            "startup",
            "New native binary returned invalid build identity",
        )
    })?;
    if value["name"] != "OrbitChat"
        || value["runtime"] != "Rust"
        || value["version"] != version.to_string()
        || value["javascript_runtime"] != false
    {
        return Err(Error::new(
            "startup",
            "Native package build identity mismatch",
        ));
    }
    output(
        Command::new(binary).arg("--verify-ui"),
        Duration::from_secs(45),
    )?;
    output(
        Command::new(binary).arg("--verify-media"),
        Duration::from_secs(60),
    )?;
    Ok(())
}
/// Inspect both binaries before either can become the installed package. Public
/// trust may rotate, but a package must have one coherent compiled identity.
pub fn package_identity(root: &Path, version: &semver::Version) -> Result<String> {
    let app = root.join(if cfg!(windows) {
        "orbitchat.exe"
    } else {
        "orbitchat-rust"
    });
    let helper = root.join(if cfg!(windows) {
        "orbitchat-update.exe"
    } else {
        "orbitchat-update"
    });
    let identity = |binary: &Path, name: &str| -> Result<serde_json::Value> {
        let bytes = output(
            Command::new(binary).arg("--build-info"),
            Duration::from_secs(30),
        )?;
        let value: serde_json::Value = serde_json::from_slice(&bytes)
            .map_err(|_| Error::new("startup", "Invalid native package build identity"))?;
        if value["name"] != name
            || value["runtime"] != "Rust"
            || value["version"] != version.to_string()
            || value["javascript_runtime"] != false
            || !matches!(
                value["update_profile"].as_str(),
                Some("fixture" | "production" | "private-self-signed")
            )
            || value["update_trust_identity"]
                .as_str()
                .is_none_or(|s| s.len() != 64 || !s.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err(Error::new(
                "startup",
                "Native package/helper version or trust identity mismatch",
            ));
        }
        Ok(value)
    };
    let app_info = identity(&app, "OrbitChat")?;
    let helper_info = identity(&helper, "OrbitChat native updater")?;
    if app_info["update_profile"] != helper_info["update_profile"]
        || app_info["update_trust_identity"] != helper_info["update_trust_identity"]
        || (matches!(
            orbitchat_update_core::config::profile()?,
            orbitchat_update_core::config::Profile::Production
                | orbitchat_update_core::config::Profile::PrivateSelfSigned
        ) && app_info["update_profile"] != orbitchat_update_core::config::profile()?.as_str())
    {
        return Err(Error::new(
            "startup",
            "App and helper have different compiled update trust",
        ));
    }
    Ok(app_info["update_trust_identity"]
        .as_str()
        .unwrap()
        .to_string())
}
pub fn package_health(root: &Path, version: &semver::Version) -> Result<String> {
    let identity = package_identity(root, version)?;
    health(
        &root.join(if cfg!(windows) {
            "orbitchat.exe"
        } else {
            "orbitchat-rust"
        }),
        version,
    )?;
    Ok(identity)
}
/// Keep the owned real app alive until it has acquired its profile and reported
/// usable startup. A timeout/failure kills only this child before rollback.
pub fn start_and_confirm(
    path: &Path,
    root: &Path,
    args: &[String],
    version: &semver::Version,
    identity: &str,
) -> Result<()> {
    let nonce = orbitchat_update_core::install::PortableTransaction::startup_nonce_at(path)?;
    let mut command = Command::new(root.join(if cfg!(windows) {
        "orbitchat.exe"
    } else {
        "orbitchat-rust"
    }));
    command
        .current_dir(path)
        .arg("--update-startup")
        .arg(path)
        .arg(nonce.to_string())
        .args(restart_arguments(args)?);
    hidden(&mut command);
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let result = (|| {
        let deadline = Instant::now() + Duration::from_secs(90);
        loop {
            if child.try_wait()?.is_some() {
                return Err(Error::new(
                    "startup",
                    "New application exited before usable startup",
                ));
            }
            if orbitchat_update_core::install::PortableTransaction::startup_ready_at(
                path,
                child.id(),
                version,
                identity,
            )? {
                if matches!(
                    orbitchat_update_core::config::profile()?,
                    orbitchat_update_core::config::Profile::Fixture
                        | orbitchat_update_core::config::Profile::PrivateSelfSigned
                ) && args.first().is_some_and(|a| a.starts_with("--fixture-"))
                {
                    let exit = loop {
                        if let Some(status) = child.try_wait()? {
                            break status;
                        }
                        if Instant::now() >= deadline {
                            return Err(Error::new(
                                "startup",
                                "Fixture app did not exit after its bounded lifecycle",
                            ));
                        }
                        thread::sleep(Duration::from_millis(25));
                    };
                    orbitchat_update_core::install::PortableTransaction::record_fixture_exit_at(
                        path,
                        child.id(),
                        version,
                        exit.code(),
                    )?;
                    if !exit.success() {
                        return Err(Error::new(
                            "startup",
                            "Fixture app exited unsuccessfully after readiness",
                        ));
                    }
                }
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(Error::new(
                    "startup",
                    "New application did not acknowledge usable startup",
                ));
            }
            thread::sleep(Duration::from_millis(50));
        }
    })();
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}
#[cfg(windows)]
pub fn wait_owner(pid: u32, expected: &Path) -> Result<()> {
    wait_owner_ready(pid, expected, || Ok(()))
}
#[cfg(target_os = "linux")]
pub fn wait_owner_ready(
    pid: u32,
    expected: &Path,
    ready: impl FnOnce() -> Result<()>,
) -> Result<()> {
    let process = std::path::PathBuf::from(format!("/proc/{pid}"));
    let image = process.join("exe");
    let expected = expected.canonicalize()?;
    let metadata = std::fs::metadata(&process)?;
    use std::os::unix::fs::MetadataExt;
    let identity = (metadata.ino(), metadata.ctime(), metadata.ctime_nsec());
    if std::fs::read_link(&image)? != expected {
        return Err(Error::new(
            "process",
            "Owner PID belongs to a different binary",
        ));
    }
    ready()?;
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        match std::fs::metadata(&process) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e.into()),
            Ok(meta) if (meta.ino(), meta.ctime(), meta.ctime_nsec()) != identity => return Ok(()),
            Ok(_) => {}
        }
        // A recycled PID or exec into another program is no longer our owner.
        if std::fs::read_link(&image).ok().as_ref() != Some(&expected) {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(Error::new(
                "busy",
                "OrbitChat did not exit; installation was preserved",
            ));
        }
        thread::sleep(Duration::from_millis(50));
    }
}
#[cfg(target_os = "linux")]
pub fn start_user_and_confirm(
    context: &orbitchat_update_core::pacman::RestartContext,
    args: &[String],
    version: &semver::Version,
    identity: &str,
) -> Result<()> {
    let nonce = uuid::Uuid::new_v4();
    let mut command = restart_command(context)?;
    command
        .arg("/usr/bin/orbitchat-rust")
        .arg("--update-ready")
        .arg(nonce.to_string())
        .args(restart_arguments(args)?);
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let stdout = child.stdout.take().unwrap();
    let (send, receive) = std::sync::mpsc::sync_channel(1);
    thread::spawn(move || {
        use std::io::BufRead;
        let mut bytes = Vec::new();
        let result = std::io::BufReader::new(stdout)
            .take(4097)
            .read_until(b'\n', &mut bytes)
            .map(|_| bytes)
            .map_err(|e| Error::new("startup", e.to_string()));
        let _ = send.send(result);
    });
    let result = (|| {
        let deadline = Instant::now() + Duration::from_secs(90);
        loop {
            if child.try_wait()?.is_some() {
                return Err(Error::new(
                    "startup",
                    "New application exited before usable startup",
                ));
            }
            if let Ok(bytes) = receive.try_recv() {
                let bytes = bytes?;
                if bytes.len() > 4096 {
                    return Err(Error::new("startup", "Oversized startup receipt"));
                }
                let value: serde_json::Value = serde_json::from_slice(&bytes)
                    .map_err(|_| Error::new("startup", "Invalid actual startup receipt"))?;
                if value["schema"] != 1
                    || value["pid"] != child.id()
                    || value["nonce"] != nonce.to_string()
                    || value["version"] != version.to_string()
                    || value["update_trust_identity"] != identity
                    || value["user_profile"] != context.profile
                    || value["profile_directory"].as_str() != context.profile_directory.to_str()
                {
                    return Err(Error::new(
                        "startup",
                        "Actual startup receipt identity mismatch",
                    ));
                }
                use std::os::unix::fs::MetadataExt;
                let metadata = std::fs::metadata(format!("/proc/{}", child.id()))?;
                if metadata.uid() != context.uid || metadata.gid() != context.gid {
                    return Err(Error::new(
                        "startup",
                        "Actual application did not drop updater privileges",
                    ));
                }
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(Error::new(
                    "startup",
                    "New application did not acknowledge usable startup",
                ));
            }
            thread::sleep(Duration::from_millis(50));
        }
    })();
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}
#[cfg(windows)]
fn owner_image_matches(actual: &Path, expected: &Path) -> Result<bool> {
    let actual = actual.canonicalize()?;
    let expected = expected.canonicalize()?;
    if actual == expected {
        return Ok(true);
    }
    // Installed Windows launchers are copies of the same signed application.
    // Accept only those exact aliases in the verified installation directory;
    // a matching basename or bytes elsewhere must never authorize a process.
    if expected.file_name().and_then(|name| name.to_str()) != Some("orbitchat.exe")
        || actual.parent() != expected.parent()
        || !matches!(
            actual.file_name().and_then(|name| name.to_str()),
            Some("Flint.exe" | "ScreenShare.exe")
        )
    {
        return Ok(false);
    }
    let mut actual = std::fs::File::open(actual)?;
    let mut expected = std::fs::File::open(expected)?;
    let metadata = actual.metadata()?;
    if !metadata.is_file() || metadata.len() != expected.metadata()?.len() {
        return Ok(false);
    }
    let mut remaining = metadata.len();
    let (mut left, mut right) = ([0u8; 65536], [0u8; 65536]);
    while remaining > 0 {
        let count = remaining.min(left.len() as u64) as usize;
        actual.read_exact(&mut left[..count])?;
        expected.read_exact(&mut right[..count])?;
        if left[..count] != right[..count] {
            return Ok(false);
        }
        remaining -= count as u64;
    }
    Ok(true)
}
#[cfg(windows)]
pub fn wait_owner_ready(
    pid: u32,
    expected: &Path,
    ready: impl FnOnce() -> Result<()>,
) -> Result<()> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, ERROR_INVALID_PARAMETER, GetLastError, WAIT_OBJECT_0},
        System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
            QueryFullProcessImageNameW, WaitForSingleObject,
        },
    };
    // Open a stable process handle and verify its image before waiting. PID
    // recycling therefore cannot make us wait for or terminate another process.
    unsafe {
        let process = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            pid,
        );
        if process.is_null() {
            return if GetLastError() == ERROR_INVALID_PARAMETER {
                ready()
            } else {
                Err(Error::new("process", "Cannot open updater owner process"))
            };
        }
        let result = (|| {
            let mut buffer = vec![0u16; 32768];
            let mut size = buffer.len() as u32;
            if QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut size) == 0 {
                return Err(Error::new("process", "Cannot verify owner process image"));
            }
            let actual =
                std::path::PathBuf::from(String::from_utf16_lossy(&buffer[..size as usize]));
            if !owner_image_matches(&actual, expected)? {
                return Err(Error::new(
                    "process",
                    "Owner PID belongs to a different binary",
                ));
            }
            ready()?;
            if WaitForSingleObject(process, 120_000) != WAIT_OBJECT_0 {
                return Err(Error::new(
                    "busy",
                    "OrbitChat did not exit; installation was preserved",
                ));
            }
            Ok(())
        })();
        CloseHandle(process);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn renderer_choice_survives_restart_without_accepting_other_commands() {
        for mode in ["gpu", "software"] {
            let args = vec!["--renderer".to_string(), mode.to_string()];
            let mut command = Command::new("owned-native-fixture");
            command.args(restart_arguments(&args).unwrap());
            assert_eq!(
                command
                    .get_args()
                    .map(|arg| arg.to_str().unwrap())
                    .collect::<Vec<_>>(),
                vec!["--renderer", mode]
            );
        }
        assert!(restart_arguments(&[]).is_ok());
        assert!(restart_arguments(&["--verify-api".into(), "outside".into()]).is_err());
    }
    #[test]
    fn explicit_private_or_fixture_headless_restart_is_bounded() {
        let temporary = tempfile::tempdir().unwrap();
        let path = temporary
            .path()
            .join("acceptance.json")
            .to_string_lossy()
            .into_owned();
        let allowed = match orbitchat_update_core::config::profile().unwrap() {
            orbitchat_update_core::config::Profile::Fixture
            | orbitchat_update_core::config::Profile::PrivateSelfSigned => true,
            orbitchat_update_core::config::Profile::Development
            | orbitchat_update_core::config::Profile::Production => false,
        };
        for flag in ["--fixture-update", "--fixture-recovered"] {
            assert_eq!(
                restart_arguments(&[flag.into(), path.clone()]).is_ok(),
                allowed
            );
            assert!(restart_arguments(&[flag.into(), "relative.json".into()]).is_err());
            assert!(
                restart_arguments(&[flag.into(), format!("{path}{}", "x".repeat(2048))]).is_err()
            );
            assert!(restart_arguments(&[flag.into(), path.clone(), "extra".into()]).is_err());
        }
        assert!(restart_arguments(&["--fixture-other".into(), path]).is_err());
    }
    #[test]
    fn restart_profile_is_bounded_and_cannot_be_a_path_or_environment_assignment() {
        for valid in ["default", "Team_2", "work-profile"] {
            assert_eq!(user_profile(valid).unwrap(), valid);
        }
        for invalid in [
            "",
            "../profile",
            "user/profile",
            "name=value",
            "two profiles",
            &"a".repeat(41),
        ] {
            assert!(user_profile(invalid).is_err());
        }
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn authenticated_account_group_rejects_caller_supplied_privileges() {
        use std::os::unix::fs::MetadataExt;
        let uid = std::fs::metadata("/proc/self").unwrap().uid();
        let (_, gid) = authenticated_user(uid, None).unwrap();
        authenticated_user(uid, Some(gid)).unwrap();
        let forged = if gid == 0 { 1 } else { 0 };
        assert_eq!(
            authenticated_user(uid, Some(forged)).unwrap_err().code,
            "privilege"
        );
        assert!(authenticated_user(u32::MAX, None).is_err());
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn linux_launcher_alias_identity_regression() {
        let temp = tempfile::tempdir().unwrap();
        let legacy = temp.path().join("orbitchat-rust");
        let alias = temp.path().join("flint");
        let elsewhere = temp.path().join("copied-flint");
        for path in [&legacy, &alias, &elsewhere] {
            std::fs::copy("/usr/bin/sleep", path).unwrap();
        }
        struct Child(std::process::Child);
        impl Drop for Child {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }
        let spawn = |path: &Path| Child(Command::new(path).arg("30").spawn().unwrap());
        let from_menu = spawn(&alias);
        let image = std::path::PathBuf::from(format!("/proc/{}/exe", from_menu.0.id()));
        assert!(
            !invoking_image_matches(&image, &legacy, None).unwrap(),
            "Legacy single-name guard reproduces the menu-launch rejection"
        );
        assert!(invoking_image_matches(&image, &legacy, Some(&alias)).unwrap());
        let old_name = spawn(&legacy);
        assert!(
            invoking_image_matches(
                Path::new(&format!("/proc/{}/exe", old_name.0.id())),
                &legacy,
                Some(&alias)
            )
            .unwrap()
        );
        let copied = spawn(&elsewhere);
        assert!(
            !invoking_image_matches(
                Path::new(&format!("/proc/{}/exe", copied.0.id())),
                &legacy,
                Some(&alias)
            )
            .unwrap(),
            "Equal bytes outside the installed paths are not authorized"
        );
        // Simulate an external package update while the previous app is running.
        let retired = temp.path().join("retired-flint");
        std::fs::rename(&alias, &retired).unwrap();
        std::fs::copy(&legacy, &alias).unwrap();
        assert!(!invoking_image_matches(&image, &legacy, Some(&alias)).unwrap());
        drop(old_name);
        std::fs::remove_file(&legacy).unwrap();
        let mut different = std::fs::read(&alias).unwrap();
        *different.last_mut().unwrap() ^= 1;
        std::fs::write(&legacy, different).unwrap();
        let mismatched = spawn(&alias);
        assert!(
            !invoking_image_matches(
                Path::new(&format!("/proc/{}/exe", mismatched.0.id())),
                &legacy,
                Some(&alias)
            )
            .unwrap(),
            "The allowed alias must match the packaged legacy executable"
        );
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn unprivileged_context_reader_probe() {
        let Some(pid) = std::env::var_os("ORBITCHAT_CONTEXT_PROBE_PID") else {
            return;
        };
        use std::os::unix::fs::MetadataExt;
        let uid = std::fs::metadata("/proc/self").unwrap().uid();
        let directory = std::path::PathBuf::from(
            std::env::var_os("ORBITCHAT_CONTEXT_PROBE_DIRECTORY").unwrap(),
        );
        let context = capture_context_for_image(
            pid.to_str().unwrap().parse().unwrap(),
            uid,
            "named-profile",
            &directory,
            Path::new("/usr/bin/python"),
            None,
        )
        .unwrap();
        println!("{}", serde_json::to_string(&context).unwrap());
    }
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "Requires a fresh owned Docker guest with ORBITCHAT_ISOLATED_UPDATER=1"]
    fn real_user_restart_discards_root_home_and_privileged_environment() {
        assert!(Path::new("/.dockerenv").is_file());
        assert_eq!(std::env::var("ORBITCHAT_ISOLATED_UPDATER").unwrap(), "1");
        let login = format!(
            "orbi-ctx-{}",
            &uuid::Uuid::new_v4().simple().to_string()[..8]
        );
        output(
            Command::new("/usr/bin/useradd").args(["--create-home", "--user-group", &login]),
            Duration::from_secs(15),
        )
        .unwrap();
        let record = output(
            Command::new("/usr/bin/getent").args(["passwd", &login]),
            Duration::from_secs(15),
        )
        .unwrap();
        let fields: Vec<_> = std::str::from_utf8(&record)
            .unwrap()
            .trim()
            .split(':')
            .collect();
        let uid: u32 = fields[2].parse().unwrap();
        let gid: u32 = fields[3].parse().unwrap();
        let home = std::path::PathBuf::from(fields[5]);
        let mut baseline = Command::new("/usr/bin/setpriv");
        baseline.args(["--reuid",&uid.to_string(),"--regid",&gid.to_string(),"--init-groups","--","/usr/bin/python","-c","import os,json;print(json.dumps({'uid':os.getuid(),'gid':os.getgid(),'home':os.environ['HOME']}))"]).env("HOME","/root");
        let bad: serde_json::Value =
            serde_json::from_slice(&output(&mut baseline, Duration::from_secs(15)).unwrap())
                .unwrap();
        assert_eq!(bad["uid"], uid);
        assert_eq!(
            bad["home"], "/root",
            "Old setpriv path must reproduce lost HOME"
        );
        use sha2::{Digest, Sha256};
        let directory = home
            .join(".local/share/orbitchat-native/profiles/named-profile")
            .join(format!(
                "{:x}",
                Sha256::digest(b"https://ghostdrive.zapto.org/api/v1/")
            ));
        output(
            Command::new("/usr/bin/runuser")
                .args(["-u", &login, "--", "/usr/bin/mkdir", "-p"])
                .arg(&directory),
            Duration::from_secs(15),
        )
        .unwrap();
        output(
            Command::new("/usr/bin/runuser")
                .args(["-u", &login, "--", "/usr/bin/chmod", "700"])
                .arg(&directory),
            Duration::from_secs(15),
        )
        .unwrap();
        let context = restart_context_from_values(
            uid,
            "named-profile",
            &directory,
            std::collections::BTreeMap::from([
                ("ORBITCHAT_PROFILE".into(), "named-profile".into()),
                ("ROOT_PRIVATE_SENTINEL".into(), "must-not-serialize".into()),
                ("LD_PRELOAD".into(), "must-not-serialize".into()),
            ]),
        )
        .unwrap();
        assert!(
            !serde_json::to_string(&context)
                .unwrap()
                .contains("must-not-serialize")
        );
        let mut fixed = restart_command(&context).unwrap();
        fixed.args(["/usr/bin/python","-c","import os,json;print(json.dumps({'uid':os.getuid(),'gid':os.getgid(),'home':os.environ['HOME'],'profile':os.environ['ORBITCHAT_PROFILE'],'root_var':'ROOT_PRIVATE_SENTINEL' in os.environ}))"]);
        let good: serde_json::Value =
            serde_json::from_slice(&output(&mut fixed, Duration::from_secs(15)).unwrap()).unwrap();
        assert_eq!(good["uid"], uid);
        assert_eq!(good["gid"], gid);
        assert_eq!(good["home"], home.to_str().unwrap());
        assert_eq!(good["profile"], "named-profile");
        assert_eq!(good["root_var"], false);
        let runtime = home.join("fixture-runtime");
        output(
            Command::new("/usr/bin/runuser")
                .args(["-u", &login, "--", "/usr/bin/mkdir", "-p"])
                .arg(&runtime),
            Duration::from_secs(15),
        )
        .unwrap();
        output(
            Command::new("/usr/bin/runuser")
                .args(["-u", &login, "--", "/usr/bin/chmod", "700"])
                .arg(&runtime),
            Duration::from_secs(15),
        )
        .unwrap();
        let bus = output(
            Command::new("/usr/bin/runuser")
                .args([
                    "-u",
                    &login,
                    "--",
                    "/usr/bin/dbus-daemon",
                    "--session",
                    "--fork",
                ])
                .arg(format!(
                    "--address=unix:path={}",
                    runtime.join("bus").display()
                ))
                .args(["--print-address", "--print-pid"]),
            Duration::from_secs(15),
        )
        .unwrap();
        let bus_lines: Vec<_> = std::str::from_utf8(&bus).unwrap().lines().collect();
        let bus_pid: u32 = bus_lines[1].parse().unwrap();
        use std::os::unix::fs::MetadataExt;
        assert_eq!(
            std::fs::metadata(runtime.join("bus")).unwrap().mode() & 0o777,
            0o777,
            "Real private session bus uses a world-writable socket inode"
        );
        let wayland = std::os::unix::net::UnixListener::bind(runtime.join("wayland-0")).unwrap();
        let authority = home.join("fixture-xauthority");
        std::fs::write(&authority, b"synthetic fixture; no real auth cookie").unwrap();
        for path in [
            runtime.join("bus"),
            runtime.join("wayland-0"),
            authority.clone(),
        ] {
            output(
                Command::new("/usr/bin/chown")
                    .arg(format!("{uid}:{gid}"))
                    .arg(&path),
                Duration::from_secs(15),
            )
            .unwrap();
        }
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&authority, std::fs::Permissions::from_mode(0o600)).unwrap();
        let mut values = context.environment.clone();
        values.extend([
            (
                "XDG_RUNTIME_DIR".into(),
                runtime.to_string_lossy().into_owned(),
            ),
            (
                "DBUS_SESSION_BUS_ADDRESS".into(),
                format!("unix:path={}", runtime.join("bus").display()),
            ),
            ("WAYLAND_DISPLAY".into(), "wayland-0".into()),
            ("DISPLAY".into(), ":98".into()),
            (
                "XAUTHORITY".into(),
                authority.to_string_lossy().into_owned(),
            ),
        ]);
        let session =
            restart_context_from_values(uid, "named-profile", &directory, values).unwrap();
        let encoded = serde_json::to_vec(&session).unwrap();
        let saved: orbitchat_update_core::pacman::RestartContext =
            serde_json::from_slice(&encoded).unwrap();
        assert_eq!(saved.environment["DISPLAY"], ":98");
        assert_eq!(saved.profile_directory, directory);
        std::fs::set_permissions(&runtime, std::fs::Permissions::from_mode(0o777)).unwrap();
        assert!(
            validate_restart_context(&saved).is_err(),
            "A world-accessible runtime directory must still be rejected"
        );
        std::fs::set_permissions(&runtime, std::fs::Permissions::from_mode(0o700)).unwrap();
        let mut probe = restart_command(&session).unwrap();
        probe.args(["/usr/bin/python", "-c", "import time;time.sleep(30)"]);
        let mut child = probe
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        thread::sleep(Duration::from_millis(100));
        let mut reader = restart_command(&session).unwrap();
        reader
            .arg(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "process::tests::unprivileged_context_reader_probe",
                "--nocapture",
            ])
            .env("ORBITCHAT_CONTEXT_PROBE_PID", child.id().to_string())
            .env("ORBITCHAT_CONTEXT_PROBE_DIRECTORY", &directory);
        let captured = output(&mut reader, Duration::from_secs(15));
        child.kill().unwrap();
        child.wait().unwrap();
        let captured = captured.unwrap();
        let line = std::str::from_utf8(&captured)
            .unwrap()
            .lines()
            .find(|line| line.starts_with('{'))
            .unwrap();
        let captured: orbitchat_update_core::pacman::RestartContext =
            serde_json::from_str(line).unwrap();
        assert_eq!(captured.environment, saved.environment);
        assert_eq!(captured.home, home);
        output(
            Command::new("/usr/bin/kill").args(["-TERM", &bus_pid.to_string()]),
            Duration::from_secs(15),
        )
        .unwrap();
        drop(wayland);
        output(
            Command::new("/usr/bin/userdel").args(["--remove", &login]),
            Duration::from_secs(15),
        )
        .unwrap();
    }
    fn fixture(root: &Path) -> std::path::PathBuf {
        let source = root.join("fixture.rs");
        let profile = match orbitchat_update_core::config::profile().unwrap() {
            orbitchat_update_core::config::Profile::Development => "fixture",
            profile => profile.as_str(),
        };
        std::fs::write(&source,r#"
fn main(){
 let args:Vec<_>=std::env::args().collect();let root=std::env::current_exe().unwrap().parent().unwrap().to_path_buf();
 match args.get(1).map(String::as_str){
  Some("--build-info")=>{
   let helper=std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy().contains("orbitchat-update");
   let name=if helper{"OrbitChat native updater"}else{"OrbitChat"};
   let version=if helper && root.join("wrong-helper-version").exists(){"0.1.0"}else{"0.2.0"};
   let trust=if helper && root.join("wrong-helper-trust").exists(){"b"}else{"a"}.repeat(64);
   let profile=if (helper && root.join("wrong-helper-profile").exists()) || root.join("wrong-package-profile").exists(){if "@PROFILE@"=="fixture"{"production"}else{"fixture"}}else{"@PROFILE@"};
   println!("{{\"name\":\"{name}\",\"runtime\":\"Rust\",\"version\":\"{version}\",\"javascript_runtime\":false,\"update_profile\":\"{profile}\",\"update_trust_identity\":\"{trust}\"}}");
  },
  Some("--verify-ui")=>{},
  Some("--verify-media")=>if root.join("fail-media").exists(){std::process::exit(9)},
  Some("--sleep")=>std::thread::sleep(std::time::Duration::from_secs(5)),
  Some("--background")=>{
   if args.get(2).map(String::as_str)==Some("isolated") {
    #[cfg(windows)] {
     use std::os::windows::io::AsRawHandle;
     #[link(name="kernel32")] unsafe extern "system" {fn SetHandleInformation(handle:*mut std::ffi::c_void,mask:u32,flags:u32)->i32;}
     for handle in [std::io::stdout().as_raw_handle(),std::io::stderr().as_raw_handle()] {assert_ne!(unsafe{SetHandleInformation(handle,1,0)},0);}
    }
   }
   let mut command=std::process::Command::new(std::env::current_exe().unwrap());
   command.arg("--sleep").stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
   #[cfg(windows)] {use std::os::windows::process::CommandExt;command.creation_flags(0x08000000);}
   command.spawn().unwrap();println!("ready");
  },
  Some("--flood")=>{for _ in 0..64{print!("{}","x".repeat(4096));}},
  _=>std::process::exit(8)
 }
}
"#.replace("@PROFILE@",profile)).unwrap();
        let binary = root.join(if cfg!(windows) {
            "fixture.exe"
        } else {
            "fixture"
        });
        output(
            Command::new("rustc")
                .arg("--edition=2024")
                .arg(&source)
                .arg("-o")
                .arg(&binary),
            Duration::from_secs(60),
        )
        .unwrap();
        binary
    }
    #[test]
    fn real_native_child_identity_startup_failure_and_timeout() {
        let temp = tempfile::tempdir().unwrap();
        let binary = fixture(temp.path());
        health(&binary, &"0.2.0".parse().unwrap()).unwrap();
        assert!(health(&binary, &"0.3.0".parse().unwrap()).is_err());
        assert_eq!(
            output(Command::new(&binary).arg("--flood"), Duration::from_secs(3))
                .unwrap_err()
                .code,
            "process"
        );
        std::fs::write(temp.path().join("fail-media"), b"owned failure flag").unwrap();
        assert!(health(&binary, &"0.2.0".parse().unwrap()).is_err());
        let started = Instant::now();
        assert_eq!(
            output(
                Command::new(&binary).arg("--sleep"),
                Duration::from_millis(100)
            )
            .unwrap_err()
            .code,
            "timeout"
        );
        assert!(started.elapsed() < Duration::from_secs(3));
        #[cfg(windows)]
        {
            let mut command = Command::new(&binary);
            command.arg("--sleep");
            hidden(&mut command);
            let mut child = command.spawn().unwrap();
            let wrong = temp.path().join("wrong.exe");
            std::fs::write(&wrong, b"different image").unwrap();
            assert!(wait_owner(child.id(), &wrong).is_err());
            assert!(child.try_wait().unwrap().is_none());
            let mut acknowledged = false;
            wait_owner_ready(child.id(), &binary, || {
                acknowledged = true;
                child.kill().unwrap();
                Ok(())
            })
            .unwrap();
            assert!(acknowledged);
            child.wait().unwrap();
        }
    }
    #[test]
    fn candidate_helper_version_and_trust_must_match_the_application() {
        let temp = tempfile::tempdir().unwrap();
        let binary = fixture(temp.path());
        let app = temp.path().join(if cfg!(windows) {
            "orbitchat.exe"
        } else {
            "orbitchat-rust"
        });
        let helper = temp.path().join(if cfg!(windows) {
            "orbitchat-update.exe"
        } else {
            "orbitchat-update"
        });
        std::fs::copy(&binary, &app).unwrap();
        std::fs::copy(&binary, &helper).unwrap();
        package_health(temp.path(), &"0.2.0".parse().unwrap()).unwrap();
        std::fs::write(temp.path().join("wrong-helper-version"), b"owned fixture").unwrap();
        assert!(package_health(temp.path(), &"0.2.0".parse().unwrap()).is_err());
        std::fs::remove_file(temp.path().join("wrong-helper-version")).unwrap();
        std::fs::write(temp.path().join("wrong-helper-trust"), b"owned fixture").unwrap();
        assert!(package_health(temp.path(), &"0.2.0".parse().unwrap()).is_err());
        std::fs::remove_file(temp.path().join("wrong-helper-trust")).unwrap();
        std::fs::write(temp.path().join("wrong-helper-profile"), b"owned fixture").unwrap();
        assert!(package_health(temp.path(), &"0.2.0".parse().unwrap()).is_err());
        std::fs::remove_file(temp.path().join("wrong-helper-profile")).unwrap();
        if matches!(
            orbitchat_update_core::config::profile().unwrap(),
            orbitchat_update_core::config::Profile::Production
                | orbitchat_update_core::config::Profile::PrivateSelfSigned
        ) {
            std::fs::write(temp.path().join("wrong-package-profile"), b"owned fixture").unwrap();
            assert!(package_health(temp.path(), &"0.2.0".parse().unwrap()).is_err());
        }
    }
    #[cfg(windows)]
    #[test]
    fn windows_updater_owner_accepts_identical_installed_launcher_aliases() {
        let temp = tempfile::tempdir().unwrap();
        let binary = fixture(temp.path());
        let canonical = temp.path().join("orbitchat.exe");
        std::fs::copy(&binary, &canonical).unwrap();
        for name in ["Flint.exe", "ScreenShare.exe"] {
            let alias = temp.path().join(name);
            std::fs::copy(&binary, &alias).unwrap();
            let mut command = Command::new(&alias);
            command.arg("--sleep");
            hidden(&mut command);
            let mut child = command.spawn().unwrap();
            let mut acknowledged = false;
            let result = wait_owner_ready(child.id(), &canonical, || {
                acknowledged = true;
                child.kill()?;
                Ok(())
            });
            // Always stop our fixture, including when the regression fails.
            let _ = child.kill();
            child.wait().unwrap();
            assert!(result.is_ok(), "{name}: {result:?}");
            assert!(acknowledged);
        }
    }
    #[cfg(windows)]
    #[test]
    fn windows_updater_owner_rejects_untrusted_launcher_aliases() {
        let temp = tempfile::tempdir().unwrap();
        let binary = fixture(temp.path());
        let canonical = temp.path().join("orbitchat.exe");
        std::fs::copy(&binary, &canonical).unwrap();
        let outside = temp.path().join("outside");
        std::fs::create_dir(&outside).unwrap();
        for alias in [
            temp.path().join("unknown.exe"),
            outside.join("Flint.exe"),
            temp.path().join("Flint.exe"),
        ] {
            std::fs::copy(&binary, &alias).unwrap();
            if alias == temp.path().join("Flint.exe") {
                use std::io::Write;
                std::fs::OpenOptions::new()
                    .append(true)
                    .open(&alias)
                    .unwrap()
                    .write_all(b"changed")
                    .unwrap();
            }
            let mut command = Command::new(&alias);
            command.arg("--sleep");
            hidden(&mut command);
            let mut child = command.spawn().unwrap();
            let mut acknowledged = false;
            let result = wait_owner_ready(child.id(), &canonical, || {
                acknowledged = true;
                Ok(())
            });
            assert!(child.try_wait().unwrap().is_none());
            child.kill().unwrap();
            child.wait().unwrap();
            assert!(result.is_err(), "unexpected accepted alias: {alias:?}");
            assert!(!acknowledged);
        }
    }
    #[cfg(windows)]
    #[test]
    fn independent_helper_does_not_keep_coordinator_response_pipes_open() {
        let temp = tempfile::tempdir().unwrap();
        let binary = fixture(temp.path());
        let started = Instant::now();
        let result = output(
            Command::new(&binary).args(["--background", "isolated"]),
            Duration::from_secs(2),
        )
        .unwrap();
        assert_eq!(result, b"ready\n");
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "A detached child must not keep its parent's capture pipes alive"
        );
    }
}
