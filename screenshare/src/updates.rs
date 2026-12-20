//! Independent signed updater; the helper verifies packages and owns rollback.
use crate::AppWindow;
use slint::ComponentHandle;
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    time::Duration,
};

#[derive(Debug, PartialEq)]
pub enum CheckResult {
    Current,
    Available(String),
}
pub trait UpdateChecker: Send + Sync {
    fn check(&self, installed: &str) -> Result<CheckResult, String>;
    fn install(&self, _approve_commit: &dyn Fn() -> bool) -> Result<(), String> {
        Err("This update checker does not support installation.".into())
    }
}
#[derive(Clone)]
struct Stage {
    version: String,
    id: uuid::Uuid,
    rollback: Option<uuid::Uuid>,
}
struct NativeChecker {
    helper: PathBuf,
    install: PathBuf,
    store: PathBuf,
    #[cfg(target_os = "linux")]
    profile_name: String,
    stage: Mutex<Option<Stage>>,
}

#[cfg(target_os = "linux")]
pub fn linux_update_profile() -> Result<(String, PathBuf), String> {
    let xdg = std::env::var_os("XDG_DATA_HOME");
    let home = std::env::var_os("HOME");
    let data = orbitchat_update_core::pacman::update_data_home(
        xdg.as_deref().map(std::path::Path::new),
        home.as_deref().map(std::path::Path::new),
    )
    .ok_or("Missing Linux private data directory")?;
    let name = std::env::var("ORBITCHAT_PROFILE").unwrap_or_else(|_| "default".into());
    let api = screenshare::network::endpoints::Endpoints::from_environment()?.api;
    let directory = orbitchat_update_core::pacman::scoped_profile_directory(&data, &name, &api)
        .map_err(|error| error.to_string())?;
    Ok((name, directory))
}

pub fn ensure_profile_directories(profile: &std::path::Path) -> Result<(), String> {
    // Fresh accounts may lack ~/.local/share. Open every component without following links.
    let ancestors: Vec<_> = profile.ancestors().filter(|path| path.parent().is_some()).collect();
    for ancestor in ancestors.into_iter().rev() {
        orbitchat_update_core::release_fs::open(ancestor, true).map_err(|error| error.to_string())?;
    }
    Ok(())
}

impl NativeChecker {
    fn new() -> Result<Self, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let install = exe
            .parent()
            .ok_or("Missing application directory")?
            .to_path_buf();
        #[cfg(target_os = "linux")]
        let (profile_name, profile) = linux_update_profile()?;
        #[cfg(not(target_os = "linux"))]
        let profile = if cfg!(windows) {
            std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
        } else {
            std::env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .or_else(|| {
                    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
                })
        }
        .ok_or("Private application data directory is unavailable")?
        .join("orbitchat-native/profiles/default");
        ensure_profile_directories(&profile)?;
        Ok(Self {
            helper: install.join(orbitchat_update_core::layout::installed(&install)[1]),
            install,
            store: profile.join("updates"),
            #[cfg(target_os = "linux")]
            profile_name,
            stage: Mutex::new(None),
        })
    }
    fn command(&self, action: &str, elevated: bool) -> Result<Command, String> {
        #[cfg(windows)]
        orbitchat_update_core::authority::verify_windows_package(&self.install)
            .map_err(|e| e.to_string())?;
        let mut command = if cfg!(target_os = "linux") && elevated {
            if self.helper != std::path::Path::new("/usr/bin/flint-update")
                && self.helper != std::path::Path::new("/usr/bin/orbitchat-update") {
                return Err("Install the managed Linux package before applying updates.".into());
            }
            let mut cmd = Command::new("/usr/bin/pkexec");
            cmd.arg(&self.helper);
            cmd
        } else {
            Command::new(&self.helper)
        };
        command
            .arg(action)
            .arg(&self.store)
            .current_dir(self.install.parent().ok_or("Missing installation parent")?);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        Ok(command)
    }
    fn reply(&self, command: &mut Command) -> Result<serde_json::Value, String> {
        let output = command
            .stdin(Stdio::null())
            .output()
            .map_err(|_| "The independent update helper could not start.")?;
        if output.stdout.len() > 65536 || output.stderr.len() > 65536 {
            return Err("Unexpected update helper output.".into());
        }
        if !output.status.success() {
            return Err(helper_error(&output.stderr));
        }
        serde_json::from_slice(&output.stdout).map_err(|_| "Invalid update helper response.".into())
    }
}
fn helper_error(bytes: &[u8]) -> String {
    serde_json::from_slice::<serde_json::Value>(bytes)
        .ok()
        .and_then(|v| v["message"].as_str().map(str::to_owned))
        .filter(|s| s.len() <= 1024)
        .unwrap_or_else(|| "The signed update could not be verified or installed.".into())
}
fn checked_reply(
    value: &serde_json::Value,
    installed: &str,
) -> Result<(CheckResult, Option<Stage>), String> {
    match value["status"].as_str() {
        Some("up-to-date") => Ok((CheckResult::Current, None)),
        Some("downloaded") => {
            let version = value["version"].as_str().ok_or("Missing update version")?;
            let next: semver::Version = version.parse().map_err(|_| "Invalid update version")?;
            let current: semver::Version =
                installed.parse().map_err(|_| "Invalid installed version")?;
            if !next.cmp_precedence(&current).is_gt() {
                return Err("Update must be newer than the installed version.".into());
            }
            let id = value["stage"]
                .as_str()
                .ok_or("Missing verified update stage")?
                .parse()
                .map_err(|_| "Invalid verified update stage")?;
            let rollback = value["rollback"]
                .as_str()
                .map(str::parse)
                .transpose()
                .map_err(|_| "Invalid rollback stage")?;
            Ok((
                CheckResult::Available(version.into()),
                Some(Stage { version: version.into(), id, rollback }),
            ))
        }
        Some("incompatible") => Err("This release requires a different installed version.".into()),
        Some("source-unavailable") => Err("No trusted update source is configured.".into()),
        _ => Err("Unexpected update helper response.".into()),
    }
}
// A background download may be hours old. Only a fresh helper response
// confirming the same release can reuse it. Preparation verifies it again.
fn latest_stage(
    installed: &str,
    cached: Option<Stage>,
    mut helper: impl FnMut(&str) -> Result<serde_json::Value, String>,
) -> Result<(CheckResult, Option<Stage>), String> {
    if let Some(stage) = cached {
        let latest = helper("check")?;
        match latest["status"].as_str() {
            Some("available") => {
                let version = latest["version"].as_str().ok_or("Missing update version")?;
                if version == stage.version
                    && (!cfg!(target_os = "linux") || stage.rollback.is_some())
                {
                    return Ok((CheckResult::Available(stage.version.clone()), Some(stage)));
                }
            }
            Some("up-to-date" | "source-unavailable" | "incompatible") => {
                return checked_reply(&latest, installed);
            }
            _ => return Err("Unexpected update helper response.".into()),
        }
    }
    checked_reply(&helper("download")?, installed)
}

impl UpdateChecker for NativeChecker {
    fn check(&self, installed: &str) -> Result<CheckResult, String> {
        let cached = self
            .stage
            .lock()
            .map_err(|_| "Update state is unavailable")?
            .take();
        let (result, stage) = latest_stage(installed, cached, |action| {
            self.reply(self.command(action, false)?.arg(installed))
        })?;
        *self
            .stage
            .lock()
            .map_err(|_| "Update state is unavailable")? = stage;
        Ok(result)
    }
    fn install(&self, approve_commit: &dyn Fn() -> bool) -> Result<(), String> {
        let stage = self
            .stage
            .lock()
            .map_err(|_| "Update state is unavailable")?
            .take()
            .ok_or("Scan and verify an update before installing it.")?;
        let mut restart = if cfg!(windows) {
            // Keep the prepared transaction in the verifier until handoff.
            // The independent apply process still opens and verifies it afresh.
            let mut command = self.command("handoff-staged-windows", true)?;
            command.arg(stage.id.to_string()).arg(&self.install);
            command
        } else {
            let mut prepare = self.command("prepare-arch", true)?;
            let rollback = stage
                .rollback
                .ok_or("A verified Linux rollback package is required.")?;
            prepare
                .arg(stage.id.to_string())
                .arg(rollback.to_string())
                .arg(std::process::id().to_string());
            #[cfg(target_os = "linux")]
            prepare.arg(&self.profile_name);
            let reply = self.reply(&mut prepare)?;
            if reply["status"] != "prepared" {
                return Err("Update installation was not prepared.".into());
            }
            let transaction = reply["transaction"]
                .as_str()
                .ok_or("Missing update transaction")?;
            let mut command = self.command("handoff-prepared-arch", true)?;
            command.arg(transaction);
            command
        };
        restart.arg(std::process::id().to_string());
        #[cfg(target_os = "linux")]
        restart.arg(&self.profile_name);
        restart
            .arg("--controlled-handoff")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = restart
            .spawn()
            .map_err(|_| "The safe restart helper could not start.")?;
        let result = (|| {
            let mut reader = BufReader::new(
                child
                    .stdout
                    .take()
                    .ok_or("Missing updater output")?
                    .take(65537),
            );
            let mut committed = false;
            let mut final_reply = false;
            let mut total = 0usize;
            loop {
                let mut line = Vec::new();
                let length = reader
                    .read_until(b'\n', &mut line)
                    .map_err(|e| e.to_string())?;
                if length == 0 {
                    break;
                }
                total += length;
                if total > 65536 || length > 8192 || final_reply {
                    return Err("Unexpected restart helper output.".into());
                }
                let value: serde_json::Value =
                    serde_json::from_slice(&line).map_err(|_| "Invalid restart helper response")?;
                match value["status"].as_str() {
                    Some("handoff-ready") if !committed => {
                        let approved = approve_commit();
                        let mut input = child
                            .stdin
                            .take()
                            .ok_or("Missing restart decision channel")?;
                        input
                            .write_all(if approved { b"commit\n" } else { b"cancel\n" })
                            .map_err(|e| e.to_string())?;
                        drop(input);
                        if !approved {
                            return Err(
                                "Restart cancelled because the application could not safely close."
                                    .into(),
                            );
                        }
                        committed = true;
                    }
                    Some("prepared") if committed => final_reply = true,
                    _ => {
                        return Err(
                            "Restart helper did not confirm the explicit restart decision.".into(),
                        )
                    }
                }
            }
            if !child.wait().map_err(|e| e.to_string())?.success() || !committed || !final_reply {
                return Err("The safe restart handoff did not complete.".into());
            }
            Ok(())
        })();
        if result.is_err() {
            let _ = child.kill();
            let _ = child.wait();
        }
        result
    }
}
struct Unavailable(String);
impl UpdateChecker for Unavailable {
    fn check(&self, _: &str) -> Result<CheckResult, String> {
        Err(self.0.clone())
    }
}
enum Message {
    Checked(Result<CheckResult, String>),
    Commit(mpsc::SyncSender<bool>),
    Installed(Result<(), String>),
}
pub struct Runtime {
    _timer: slint::Timer,
    _automatic: Vec<slint::Timer>,
    restarting: Arc<AtomicBool>,
}
impl Runtime {
    pub fn restart_requested(&self) -> bool {
        self.restarting.load(Ordering::SeqCst)
    }
}
pub fn setup(app: &AppWindow) -> Runtime {
    setup_with_activity_guard(app, Arc::new(|| false), None)
}
pub fn setup_with_activity_guard(
    app: &AppWindow,
    activity: Arc<dyn Fn() -> bool + Send + Sync>,
    unavailable: Option<String>,
) -> Runtime {
    let checker: Arc<dyn UpdateChecker> = match unavailable.map_or_else(NativeChecker::new, Err) {
        Ok(checker) => Arc::new(checker),
        Err(error) => {
            let status = format!("Native updates unavailable: {error}");
            app.set_updates_status(status.clone().into());
            return setup_with_checker_and_activity_guard(app, Arc::new(Unavailable(status)), activity);
        }
    };
    let mut runtime = setup_with_checker_and_activity_guard(app, checker, activity);
    // Give the first window time to paint. Verification runs off the UI thread.
    let first_check = Duration::from_secs(2);
    for (mode, delay) in [
        (slint::TimerMode::SingleShot, first_check),
        (slint::TimerMode::Repeated, Duration::from_secs(6 * 60 * 60)),
    ] {
        let timer = slint::Timer::default();
        let weak = app.as_weak();
        timer.start(mode, delay, move || {
            if let Some(app) = weak.upgrade() {
                if !app.get_updates_ready()
                    && !app.get_updates_scanning()
                    && !app.get_updates_restarting()
                {
                    app.invoke_updates_scan();
                }
            }
        });
        runtime._automatic.push(timer);
    }
    runtime
}
pub fn setup_with_checker(app: &AppWindow, checker: Arc<dyn UpdateChecker>) -> Runtime {
    setup_with_checker_and_activity_guard(app, checker, Arc::new(|| false))
}
fn blocked(app: &AppWindow, activity: &dyn Fn() -> bool) -> Option<&'static str> {
    if app.get_call_active() {
        Some("Update ready. Choose Update now after the call to install and restart.")
    } else if activity() {
        Some("Finish the active transfer before installing and restarting.")
    } else {
        None
    }
}

pub fn setup_with_checker_and_activity_guard(
    app: &AppWindow,
    checker: Arc<dyn UpdateChecker>,
    activity: Arc<dyn Fn() -> bool + Send + Sync>,
) -> Runtime {
    let (sender, receiver) = mpsc::channel();
    let restarting = Arc::new(AtomicBool::new(false));
    let weak = app.as_weak();
    let scan_sender = sender.clone();
    let scan_checker = checker.clone();
    app.on_updates_scan(move || {
        let Some(app) = weak.upgrade() else { return };
        if app.get_updates_scanning() || app.get_updates_restarting() {
            return;
        }
        app.set_updates_scanning(true);
        app.set_updates_ready(false);
        app.set_updates_status("Checking signed metadata and verifying the update package…".into());
        let sender = scan_sender.clone();
        let checker = scan_checker.clone();
        std::thread::spawn(move || {
            let _ = sender.send(Message::Checked(checker.check(env!("CARGO_PKG_VERSION"))));
        });
    });
    let weak = app.as_weak();
    let install_activity = activity.clone();
    app.on_updates_install(move || {
        let Some(app) = weak.upgrade() else { return };
        if app.get_updates_installing() || app.get_updates_restarting() {
            return;
        }
        // Download and verify during a call. This click never authorizes a
        // restart, even if the call ends while the check is still running.
        if app.get_call_active() {
            if !app.get_updates_scanning() {
                app.invoke_updates_scan();
            }
            return;
        }
        if let Some(reason) = blocked(&app, &*install_activity) {
            app.set_updates_status(reason.into());
            return;
        }
        // Consent is for this check only. Join an in-flight automatic check
        // instead of starting a second download.
        app.set_updates_installing(true);
        if !app.get_updates_scanning() {
            app.invoke_updates_scan();
        }
    });
    let weak = app.as_weak();
    let committed = restarting.clone();
    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::Repeated, Duration::from_millis(50), move || {
        let Some(app) = weak.upgrade() else { return };
        for message in receiver.try_iter() {
            match message {
                Message::Checked(result) => {
                    let available = matches!(result, Ok(CheckResult::Available(_)));
                    app.set_updates_ready(available);
                    if !available || !app.get_updates_installing() {
                        app.set_updates_installing(false);
                        app.set_updates_scanning(false);
                        app.set_updates_status(match result {
                            Ok(CheckResult::Current) => format!("You're up to date. Version {} is installed.", env!("CARGO_PKG_VERSION")),
                            Ok(CheckResult::Available(version)) if app.get_call_active() =>
                                format!("Version {version} is verified. Choose Update now after the call to install and restart."),
                            Ok(CheckResult::Available(version)) => format!("Version {version} is verified and ready. Choose Update now to install and restart."),
                            Err(error) => error,
                        }.into());
                        continue;
                    }
                    if let Some(reason) = blocked(&app, &*activity) {
                        app.set_updates_installing(false);
                        app.set_updates_scanning(false);
                        app.set_updates_status(reason.into());
                        continue;
                    }
                    app.set_updates_status("Preparing verified installation and safe restart…".into());
                    let sender = sender.clone();
                    let checker = checker.clone();
                    std::thread::spawn(move || {
                        let result = checker.install(&|| {
                            let (decision, response) = mpsc::sync_channel(1);
                            sender.send(Message::Commit(decision)).is_ok()
                                && response.recv_timeout(Duration::from_secs(5)).unwrap_or(false)
                        });
                        let _ = sender.send(Message::Installed(result));
                    });
                }
                Message::Commit(decision) => {
                    let safe = blocked(&app, &*activity).is_none();
                    if safe {
                        app.set_updates_restarting(true);
                        committed.store(true, Ordering::SeqCst);
                    }
                    let _ = decision.send(safe);
                }
                Message::Installed(result) => {
                    app.set_updates_scanning(false);
                    app.set_updates_installing(false);
                    app.set_updates_ready(false);
                    if committed.load(Ordering::SeqCst) {
                        app.set_updates_status("Restarting to finish the verified update…".into());
                        let _ = slint::quit_event_loop();
                    } else if let Err(error) = result {
                        app.set_updates_status(error.into());
                    }
                }
            }
        }
    });
    Runtime {
        _timer: timer,
        _automatic: Vec::new(),
        restarting,
    }
}
/// Invoke after acquiring the actual profile and initializing a usable UI.
pub fn acknowledge_startup(args: &[String]) -> Result<(), String> {
    if let Some(index) = args.iter().position(|arg| arg == "--update-startup") {
        let path = args.get(index + 1).ok_or("Missing startup transaction")?;
        let nonce = args
            .get(index + 2)
            .ok_or("Missing startup challenge")?
            .parse()
            .map_err(|_| "Invalid startup challenge")?;
        let identity = orbitchat_update_core::config::identity().map_err(|e| e.to_string())?;
        orbitchat_update_core::install::PortableTransaction::acknowledge_startup(
            std::path::Path::new(path),
            nonce,
            env!("CARGO_PKG_VERSION"),
            &identity,
        )
        .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "linux")]
    if let Some(index) = args.iter().position(|arg| arg == "--update-ready") {
        let nonce: uuid::Uuid = args
            .get(index + 1)
            .ok_or("Missing Linux startup challenge")?
            .parse()
            .map_err(|_| "Invalid Linux startup challenge")?;
        let (profile, directory) = linux_update_profile()?;
        let identity = orbitchat_update_core::config::identity().map_err(|e| e.to_string())?;
        println!(
            "{}",
            serde_json::json!({"schema":1,"pid":std::process::id(),"nonce":nonce,"version":env!("CARGO_PKG_VERSION"),"update_trust_identity":identity,"user_profile":profile,"profile_directory":directory})
        );
        std::io::stdout().flush().map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Recover only a previously armed, signature-verified Windows transaction.
/// If true, the caller must release its profile/PID and return before showing UI.
/// Development binaries without the owned inventory do not start a helper.
pub fn recover_before_startup(args: &[String]) -> Result<bool, String> {
    #[cfg(windows)]
    {
        if args.iter().any(|arg| arg == "--update-startup") {
            return Ok(false);
        }
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let install = exe.parent().ok_or("Missing installation directory")?;
        if !install.join("native-install.json").is_file() {
            return Ok(false);
        }
        // Use the helper's exact journal discovery before starting any process.
        // On interruption the signed helper rechecks under its own lock.
        if let Some(trust) = orbitchat_update_core::config::embedded().map_err(|e| e.to_string())? {
            let pending = orbitchat_update_core::install::PortableTransaction::interrupted_for_install(
                install, &trust,
            ).map_err(|e| e.to_string())?;
            if pending.is_none() {
                return Ok(false);
            }
        }
        let checker = NativeChecker::new()?;
        let mut command = checker.command("handoff-recovery-windows", true)?;
        command
            .arg(install)
            .arg(std::process::id().to_string())
            .args(args.iter().skip(1));
        let reply = checker.reply(&mut command)?;
        return match reply["status"].as_str() {
            Some("no-recovery") => Ok(false),
            Some("recovery-prepared") => Ok(true),
            _ => Err("Unsupported interrupted-update recovery response.".into()),
        };
    }
    #[cfg(not(windows))]
    {
        let _ = args;
        Ok(false)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_unstaged_available_and_downgraded_replies() {
        for reply in [
            serde_json::json!({"status":"available","version":"0.3.0"}),
            serde_json::json!({"status":"downloaded","version":"0.1.14","stage":uuid::Uuid::new_v4()}),
            serde_json::json!({"status":"downloaded","version":"0.3.0","stage":"../arbitrary"}),
        ] {
            assert!(checked_reply(&reply, "0.2.0").is_err());
        }
    }
    #[test]
    fn update_now_skips_stale_stage_and_never_uses_it_after_a_failed_check() {
        let old = Stage {
            version: "0.2.1".into(),
            id: uuid::Uuid::new_v4(),
            rollback: Some(uuid::Uuid::new_v4()),
        };
        let latest_id = uuid::Uuid::new_v4();
        let mut actions = Vec::new();
        let (_, selected) = latest_stage("0.2.0", Some(old.clone()), |action| {
            actions.push(action.to_string());
            Ok(match action {
                "check" => serde_json::json!({"status":"available","version":"0.2.8"}),
                "download" => serde_json::json!({"status":"downloaded","version":"0.2.8","stage":latest_id}),
                _ => panic!("unexpected helper command"),
            })
        }).unwrap();
        assert_eq!(actions, ["check", "download"]);
        assert_eq!(selected.unwrap().id, latest_id);
        let (_, reused) = latest_stage("0.2.0", Some(old.clone()), |action| {
            assert_eq!(action, "check");
            Ok(serde_json::json!({"status":"available","version":"0.2.1"}))
        }).unwrap();
        assert_eq!(reused.unwrap().id, old.id);
        assert!(latest_stage("0.2.0", Some(old), |_| Err("offline".into())).is_err());
    }
    #[test]
    fn accepts_only_newer_verified_stage() {
        let stage = uuid::Uuid::new_v4();
        let (result, verified) = checked_reply(
            &serde_json::json!({"status":"downloaded","version":"0.3.0","stage":stage}),
            "0.2.0",
        )
        .unwrap();
        assert_eq!(result, CheckResult::Available("0.3.0".into()));
        assert_eq!(verified.unwrap().id, stage);
    }
    #[test]
    fn missing_startup_challenge_fails_closed() {
        assert!(acknowledge_startup(&["--update-startup".into(), "unused".into()]).is_err());
    }
    #[test]
    fn recovery_skips_nonce_bound_startup_and_development_test_binary() {
        assert!(!recover_before_startup(&[
            "--update-startup".into(),
            "unused".into(),
            uuid::Uuid::new_v4().to_string()
        ])
        .unwrap());
        assert!(!recover_before_startup(&[]).unwrap());
    }
}
