//! Slint controller for the independent Rust updater. No browser/runtime bridge.
use crate::OrbitChat;
#[cfg(feature = "desktop")]
use slint::ComponentHandle;

pub fn dialog_action(app: &OrbitChat, action: &str) -> bool {
    if app.get_dialog_kind() != "update-confirm" {
        return false;
    }
    match action {
        "Restart now" | "Install and restart" => app.invoke_update_action("confirm".into()),
        "Back" => app.invoke_update_action("back".into()),
        _ => {}
    }
    true
}

#[cfg(feature = "desktop")]
mod controller {
    use super::*;
    use serde::Deserialize;
    use std::{
        future::Future,
        path::PathBuf,
        pin::Pin,
        sync::{Arc, Mutex},
        time::Duration,
    };
    use tokio_util::sync::CancellationToken;
    use uuid::Uuid;
    type Response = Result<Reply, String>;
    type Pending = Pin<Box<dyn Future<Output = Response> + Send>>;
    type ProgressSink = Arc<dyn Fn(ProgressEvent) + Send + Sync>;
    #[derive(Debug, Deserialize)]
    pub(crate) struct ProgressEvent {
        phase: String,
        received: Option<u64>,
        total: Option<u64>,
        #[serde(skip)]
        restart_decision: Option<tokio::sync::oneshot::Sender<bool>>,
    }
    impl ProgressEvent {
        fn validate(&self) -> Result<(), String> {
            match (self.phase.as_str(), self.received, self.total) {
                ("downloading" | "rollback", Some(received), Some(total))
                    if total > 0 && total <= 2 * 1024 * 1024 * 1024 && received <= total =>
                {
                    Ok(())
                }
                ("checking" | "verifying" | "preparing" | "restarting", None, None) => Ok(()),
                _ => Err("Invalid updater progress.".into()),
            }
        }
        fn show(&self, app: &OrbitChat) {
            let step = match self.phase.as_str() {
                "checking" => "Checking signed update metadata",
                "downloading" => "Downloading update",
                "rollback" => "Downloading recovery package",
                "verifying" => "Verifying package and signatures",
                "preparing" => "Preparing installation",
                "restarting" => "Preparing safe restart",
                _ => return,
            };
            app.set_update_progress_visible(true);
            app.set_update_progress_indeterminate(self.total.is_none());
            if let (Some(received), Some(total)) = (self.received, self.total) {
                app.set_update_progress(received as f32 / total as f32);
                app.set_update_progress_text(
                    format!(
                        "{step} · {:.1} / {:.1} MB",
                        received as f64 / 1_048_576.0,
                        total as f64 / 1_048_576.0
                    )
                    .into(),
                );
            } else {
                app.set_update_progress_text(step.into());
            }
        }
    }
    async fn read_reply(
        reader: impl tokio::io::AsyncRead + Unpin,
        progress: ProgressSink,
        control: Option<Box<dyn tokio::io::AsyncWrite + Send + Unpin>>,
    ) -> Result<Option<Reply>, String> {
        read_reply_with_commit(
            reader,
            progress,
            control,
            Arc::new(std::sync::atomic::AtomicBool::new(false)),
        )
        .await
    }
    async fn read_reply_with_commit(
        reader: impl tokio::io::AsyncRead + Unpin,
        progress: ProgressSink,
        mut control: Option<Box<dyn tokio::io::AsyncWrite + Send + Unpin>>,
        commit_sent: Arc<std::sync::atomic::AtomicBool>,
    ) -> Result<Option<Reply>, String> {
        use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
        const LIMIT: usize = 1024 * 1024;
        let mut reader = BufReader::new(reader.take(LIMIT as u64 + 1));
        let mut bytes = 0;
        let mut reply = None;
        let controlled = control.is_some();
        let mut committed = false;
        loop {
            let mut line = Vec::new();
            let length = reader
                .read_until(b'\n', &mut line)
                .await
                .map_err(|e| e.to_string())?;
            if length == 0 {
                break;
            }
            bytes += length;
            if bytes > LIMIT || length > 65536 {
                return Err("Unexpected updater output.".into());
            }
            if line.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            if reply.is_some() {
                return Err("Updater emitted data after its final response.".into());
            }
            let value: serde_json::Value =
                serde_json::from_slice(&line).map_err(|_| "Invalid native updater response.")?;
            if value["status"] == "handoff-ready" {
                let mut input = control
                    .take()
                    .ok_or("Unexpected updater handoff request.")?;
                let (decision, response) = tokio::sync::oneshot::channel();
                progress(ProgressEvent {
                    phase: "restarting".into(),
                    received: None,
                    total: None,
                    restart_decision: Some(decision),
                });
                let approved = tokio::time::timeout(Duration::from_secs(30), response)
                    .await
                    .ok()
                    .and_then(Result::ok)
                    .unwrap_or(false);
                input
                    .write_all(if approved { b"commit\n" } else { b"cancel\n" })
                    .await
                    .map_err(|e| e.to_string())?;
                // A full commit line authorizes the worker irreversibly.
                // A lost final reply must not restore an interactive UI.
                commit_sent.store(approved, std::sync::atomic::Ordering::SeqCst);
                input.shutdown().await.map_err(|e| e.to_string())?;
                committed = approved;
            } else if value["status"] == "progress" {
                let update: ProgressEvent =
                    serde_json::from_value(value).map_err(|_| "Invalid updater progress.")?;
                update.validate()?;
                progress(update);
            } else {
                if controlled && value["status"] == "prepared" && !committed {
                    return Err("Updater did not confirm the explicit restart decision.".into());
                }
                reply = Some(
                    serde_json::from_value(value)
                        .map_err(|_| "Invalid native updater response.")?,
                );
            }
        }
        Ok(reply)
    }
    pub(crate) trait Runner: Send + Sync {
        fn run(&self, request: Request, cancel: CancellationToken) -> Pending;
        fn run_with_progress(
            &self,
            request: Request,
            cancel: CancellationToken,
            _progress: ProgressSink,
        ) -> Pending {
            self.run(request, cancel)
        }
    }
    #[derive(Clone, Debug)]
    pub(crate) enum Request {
        Check,
        Download,
        Prepare {
            stage: Uuid,
            rollback: Option<Uuid>,
        },
        Restart {
            transaction: PathBuf,
        },
        #[cfg(windows)]
        Recovery,
    }
    #[derive(Debug, Deserialize)]
    pub(crate) struct Reply {
        status: String,
        #[serde(default)]
        version: Option<String>,
        #[serde(default)]
        stage: Option<Uuid>,
        #[serde(default)]
        rollback: Option<Uuid>,
        #[serde(default)]
        rollback_error: Option<String>,
        #[serde(default)]
        transaction: Option<PathBuf>,
    }
    #[derive(Clone, Default)]
    enum State {
        #[default]
        Idle,
        Available,
        Ready {
            stage: Uuid,
            rollback: Option<Uuid>,
        },
        RestartReady {
            transaction: PathBuf,
        },
        Failed,
        Busy,
    }
    pub struct Binding {
        cancel: CancellationToken,
        restart: Arc<std::sync::atomic::AtomicBool>,
        automatic_timers: Vec<slint::Timer>,
        work_guard: slint::Timer,
    }
    impl Binding {
        pub fn restart_requested(&self) -> bool {
            self.restart.load(std::sync::atomic::Ordering::SeqCst)
        }
        fn enable_automatic(&mut self, app: &OrbitChat, startup: Duration, periodic: Duration) {
            for (mode, duration) in [
                (slint::TimerMode::SingleShot, startup),
                (slint::TimerMode::Repeated, periodic),
            ] {
                let timer = slint::Timer::default();
                let weak = app.as_weak();
                timer.start(mode, duration, move || {
                    if let Some(app) = weak.upgrade() {
                        app.invoke_update_action("automatic".into());
                    }
                });
                self.automatic_timers.push(timer);
            }
        }
    }
    impl Drop for Binding {
        fn drop(&mut self) {
            self.cancel.cancel();
            self.work_guard.stop();
        }
    }
    struct NativeRunner {
        helper: PathBuf,
        store: PathBuf,
        install: PathBuf,
        pid: u32,
        restart_args: Vec<std::ffi::OsString>,
        user_profile: String,
        isolated_installer_feed: bool,
    }
    async fn bounded_output(
        mut reader: impl tokio::io::AsyncRead + Unpin,
    ) -> Result<Vec<u8>, String> {
        use tokio::io::AsyncReadExt;
        let mut bytes = Vec::new();
        let mut buffer = [0; 4096];
        loop {
            let count = reader.read(&mut buffer).await.map_err(|e| e.to_string())?;
            if count == 0 {
                return Ok(bytes);
            }
            if bytes.len() + count > 65536 {
                return Err("Unexpected updater output.".into());
            }
            bytes.extend_from_slice(&buffer[..count]);
        }
    }
    impl Runner for NativeRunner {
        fn run(&self, request: Request, cancel: CancellationToken) -> Pending {
            self.run_with_progress(request, cancel, Arc::new(|_| {}))
        }
        fn run_with_progress(
            &self,
            request: Request,
            cancel: CancellationToken,
            progress: ProgressSink,
        ) -> Pending {
            let helper = self.helper.clone();
            let store = self.store.clone();
            let install = self.install.clone();
            let pid = self.pid;
            let restart_args = self.restart_args.clone();
            let user_profile = self.user_profile.clone();
            let isolated_installer_feed = self.isolated_installer_feed;
            Box::pin(async move {
                #[cfg(windows)]
                if orbitchat_update_core::config::embedded()
                    .map_err(|e| e.to_string())?
                    .is_some()
                {
                    orbitchat_update_core::authority::verify_windows_package(&install)
                        .map_err(|e| e.to_string())?;
                }
                let restarting = matches!(request, Request::Restart { .. });
                let installing =
                    matches!(request, Request::Prepare { .. } | Request::Restart { .. });
                #[cfg(windows)]
                let installing = installing || matches!(request, Request::Recovery);
                let mut command = if cfg!(target_os = "linux") && installing {
                    if helper.as_path() != std::path::Path::new("/usr/bin/orbitchat-update") {
                        return Err(
                            "Install the native pacman package before using automatic updates."
                                .into(),
                        );
                    }
                    let mut command = tokio::process::Command::new("/usr/bin/pkexec");
                    command.arg(&helper);
                    command
                } else {
                    tokio::process::Command::new(&helper)
                };
                if let Some(parent) = store.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                match request {
                    #[cfg(windows)]
                    Request::Recovery => {
                        if !cfg!(windows) {
                            return Err("Automatic portable recovery requires Windows.".into());
                        }
                        command
                            .arg("handoff-recovery-windows")
                            .arg(&store)
                            .arg(&install)
                            .arg(pid.to_string())
                            .args(restart_args);
                    }
                    Request::Check => {
                        command
                            .arg("check")
                            .arg(&store)
                            .arg(env!("CARGO_PKG_VERSION"));
                    }
                    Request::Download => {
                        command
                            .arg("download")
                            .arg(&store)
                            .arg(env!("CARGO_PKG_VERSION"));
                    }
                    Request::Prepare { stage, rollback } => {
                        if cfg!(windows) {
                            command
                                .arg("prepare-windows")
                                .arg(&store)
                                .arg(stage.to_string())
                                .arg(&install)
                                .arg(pid.to_string())
                                .args(restart_args);
                        } else {
                            command
                                .arg("prepare-arch")
                                .arg(&store)
                                .arg(stage.to_string())
                                .arg(
                                    rollback
                                        .ok_or("A verified rollback package is required.")?
                                        .to_string(),
                                )
                                .arg(pid.to_string())
                                .arg(user_profile)
                                .args(restart_args);
                        }
                    }
                    Request::Restart { transaction } => {
                        command
                            .arg(if cfg!(windows) {
                                "handoff-prepared-windows"
                            } else {
                                "handoff-prepared-arch"
                            })
                            .arg(&store)
                            .arg(transaction);
                        if cfg!(windows) {
                            command.arg(&install);
                        }
                        command.arg(pid.to_string());
                        if !cfg!(windows) {
                            command.arg(user_profile);
                        }
                        command.args(restart_args);
                    }
                }
                if isolated_installer_feed && !installing {
                    command.arg("--isolated-installer-feed");
                }
                if restarting {
                    command.arg("--controlled-handoff");
                }
                command.arg("--progress");
                // A Windows shortcut may start us in the runtime directory.
                // Never let an updater child inherit a handle which pins it.
                if cfg!(windows) {
                    command.current_dir(install.parent().ok_or("Missing installation parent")?);
                }
                #[cfg(windows)]
                command.creation_flags(0x08000000);
                command
                    .stdin(if restarting {
                        std::process::Stdio::piped()
                    } else {
                        std::process::Stdio::null()
                    })
                    .kill_on_drop(!installing)
                    .env("DISABLE_TELEMETRY", "1");
                // Cancelling a download kills only our helper and leaves recoverable
                // staging. An elevated package transaction survives UI shutdown.
                command
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::piped());
                let mut child = command
                    .spawn()
                    .map_err(|e| format!("Native updater could not start: {e}"))?;
                let stdout = child.stdout.take().unwrap();
                let stderr = child.stderr.take().unwrap();
                let control = child
                    .stdin
                    .take()
                    .map(|input| Box::new(input) as Box<dyn tokio::io::AsyncWrite + Send + Unpin>);
                let commit_sent = Arc::new(std::sync::atomic::AtomicBool::new(false));
                let reader_commit = commit_sent.clone();
                let operation = async {
                    // Readers stop at the hard bound; overflow aborts our helper
                    // instead of allocating its complete output first.
                    // Preserve the process error even when an unsuccessful helper
                    // has no final stdout response.
                    let (out, err) = tokio::try_join!(
                        read_reply_with_commit(stdout, progress, control, reader_commit),
                        bounded_output(stderr)
                    )?;
                    Ok::<_, String>((child.wait().await.map_err(|e| e.to_string())?, out, err))
                };
                let result = tokio::select! {biased;_=cancel.cancelled()=>Err("Update cancelled. Partial staging is retained safely.".into()),result=tokio::time::timeout(Duration::from_secs(20*60),operation)=>result.map_err(|_|"Update operation timed out; installation recovery data was retained.".to_string()).and_then(|r|r)};
                if restarting && commit_sent.load(std::sync::atomic::Ordering::SeqCst) {
                    return serde_json::from_value(
                        serde_json::json!({"status":"restart-committed"}),
                    )
                    .map_err(|_| "Invalid committed restart state.".into());
                }
                let (status, out, err) = match result {
                    Ok(value) => value,
                    Err(error) => {
                        if !installing {
                            let _ = child.kill().await;
                        }
                        return Err(error);
                    }
                };
                if err.len() > 65536 {
                    return Err("Unexpected updater output.".into());
                }
                if !status.success() {
                    let error: serde_json::Value = serde_json::from_slice(&err).unwrap_or_default();
                    return Err(error["message"].as_str().unwrap_or("Native update failed. Existing files and recovery evidence were retained.").into());
                }
                out.ok_or_else(|| "Updater returned no final response.".into())
            })
        }
    }
    fn ready_to_restart(app: &OrbitChat) -> bool {
        !app.get_busy()
            && !app.get_dialog_busy()
            && !app.get_recording()
            && !app.get_mic_test_active()
            && !app.get_uploading()
            && !app.get_download_active()
            && !app.get_sharing_screen()
            && !app.get_media_open()
            && app.get_call_status() == "idle"
            && !app.get_direct_call_active()
            && app.get_draft().is_empty()
            && !app.get_has_attachments()
    }
    fn present(app: &OrbitChat, status: &str, button: &str, busy: bool, cancellable: bool) {
        app.set_update_status(status.into());
        app.set_update_button(button.into());
        app.set_update_busy(busy);
        app.set_update_cancellable(cancellable);
    }
    fn bind(
        app: &OrbitChat,
        runtime: &tokio::runtime::Runtime,
        runner: Arc<dyn Runner>,
    ) -> Binding {
        bind_with_failure(app, runtime, runner, None)
    }
    fn bind_with_failure(
        app: &OrbitChat,
        runtime: &tokio::runtime::Runtime,
        runner: Arc<dyn Runner>,
        failure: Option<String>,
    ) -> Binding {
        app.set_app_version(env!("CARGO_PKG_VERSION").into());
        app.set_update_progress_visible(false);
        app.set_update_restart_ready(false);
        app.set_update_restarting(false);
        present(
            app,
            failure
                .as_deref()
                .unwrap_or("Updates have not been checked."),
            if failure.is_some() {
                "Retry update"
            } else {
                "Check for updates"
            },
            false,
            false,
        );
        let state = Arc::new(Mutex::new(if failure.is_some() {
            State::Failed
        } else {
            State::Idle
        }));
        let active = Arc::new(Mutex::new(None::<CancellationToken>));
        let generation = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let cancel = CancellationToken::new();
        let lifetime = cancel.clone();
        // Only the primary action labelled "Update and restart" grants this
        // intent. Background checks/downloads never acquire it; interruptions
        // latch until a fresh explicit action, even if the work finishes early.
        let restart_intent = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let interrupted = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let work_guard = slint::Timer::default();
        let guard_intent = restart_intent.clone();
        let guard_interrupted = interrupted.clone();
        let guard_weak = app.as_weak();
        work_guard.start(slint::TimerMode::Repeated, Duration::from_millis(50), move || {
            if let Some(app) = guard_weak.upgrade()
                && guard_intent.load(std::sync::atomic::Ordering::SeqCst)
                && !app.get_update_restarting()
                && !ready_to_restart(&app)
            {
                guard_intent.store(false, std::sync::atomic::Ordering::SeqCst);
                guard_interrupted.store(true, std::sync::atomic::Ordering::SeqCst);
                app.set_update_status("Update paused because new work started. The current verification will finish safely; choose Update and restart again after finishing your work.".into());
            }
        });
        let handle = runtime.handle().clone();
        let weak = app.as_weak();
        app.on_update_action(move |action| {
            let Some(app) = weak.upgrade() else { return };
            if action == "work-started" {
                if restart_intent.load(std::sync::atomic::Ordering::SeqCst)
                    && !app.get_update_restarting()
                {
                    restart_intent.store(false, std::sync::atomic::Ordering::SeqCst);
                    interrupted.store(true, std::sync::atomic::Ordering::SeqCst);
                    app.set_update_status("Update paused because new work started. The current verification will finish safely; choose Update and restart again after finishing your work.".into());
                }
                return;
            }
            if action == "cancel" {
                if app.get_update_cancellable() && let Some(active) = active.lock().unwrap().as_ref() {
                    restart_intent.store(false, std::sync::atomic::Ordering::SeqCst);
                    active.cancel();
                }
                return;
            }
            if action == "later" {
                if matches!(*state.lock().unwrap(), State::RestartReady { .. }) {
                    app.invoke_settings_close();
                    app.set_dialog_title("".into());
                    app.set_dialog_kind("".into());
                }
                return;
            }
            if action == "back" { app.invoke_preference_command("About OrbitChat".into()); return; }
            let automatic = action == "automatic" || action == "automatic-download";
            let mut current = state.lock().unwrap();
            if matches!(*current, State::Busy) { return; }
            let continuing = action == "continue";
            if continuing && !restart_intent.load(std::sync::atomic::Ordering::SeqCst) { return; }
            let explicit_restart = action == "primary"
                && matches!(*current, State::Available | State::Ready { .. } | State::RestartReady { .. });
            if (explicit_restart || continuing) && !ready_to_restart(&app) {
                restart_intent.store(false, std::sync::atomic::Ordering::SeqCst);
                interrupted.store(true, std::sync::atomic::Ordering::SeqCst);
                present(&app, "Finish the call, recording, microphone test, upload, media preview or draft before updating and restarting.", "Update and restart", false, false);
                return;
            }
            let request = match (&*current, action.as_str()) {
                (State::Ready { stage, rollback }, "primary" | "continue") => {
                    Request::Prepare { stage: *stage, rollback: *rollback }
                }
                (State::RestartReady { transaction }, "primary" | "continue") => {
                    Request::Restart { transaction: transaction.clone() }
                }
                (State::Available, "primary") => Request::Download,
                (State::Idle | State::Failed, "primary") => Request::Check,
                (State::Idle | State::Available, "automatic") => Request::Check,
                (State::Available, "automatic-download") => Request::Download,
                _ => return,
            };
            if !continuing {
                restart_intent.store(explicit_restart, std::sync::atomic::Ordering::SeqCst);
                interrupted.store(false, std::sync::atomic::Ordering::SeqCst);
            }
            let preparing = matches!(request, Request::Prepare { .. });
            let restarting = matches!(request, Request::Restart { .. });
            let phase = match request {
                Request::Check => "checking", Request::Download => "downloading",
                Request::Prepare { .. } => "preparing", Request::Restart { .. } => "restarting",
                #[cfg(windows)] Request::Recovery => "preparing",
            };
            *current = State::Busy;
            drop(current);
            app.set_update_restart_ready(false);
            present(&app, if preparing { "Preparing the verified update. OrbitChat will restart automatically when it is safe." }
                else if restarting { "Preparing a verified restart…" } else { "Checking and downloading the signed update…" },
                "Please wait", true, !preparing && !restarting);
            ProgressEvent { phase: if phase == "downloading" { "checking" } else { phase }.into(), received: None, total: None, restart_decision: None }.show(&app);
            let token = lifetime.child_token();
            *active.lock().unwrap() = Some(token.clone());
            let id = generation.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
            let progress_generation = generation.clone();
            let progress_token = token.clone();
            let progress_weak = app.as_weak();
            let progress_intent = restart_intent.clone();
            let progress_interrupted = interrupted.clone();
            let progress: ProgressSink = Arc::new(move |mut event| {
                let generation = progress_generation.clone();
                let token = progress_token.clone();
                let intent = progress_intent.clone();
                let interrupted = progress_interrupted.clone();
                let _ = progress_weak.upgrade_in_event_loop(move |app| {
                    if !token.is_cancelled() && generation.load(std::sync::atomic::Ordering::SeqCst) == id && app.get_update_busy() {
                        if let Some(decision) = event.restart_decision.take() {
                            let approved = intent.load(std::sync::atomic::Ordering::SeqCst) && ready_to_restart(&app);
                            if !approved {
                                intent.store(false, std::sync::atomic::Ordering::SeqCst);
                                interrupted.store(true, std::sync::atomic::Ordering::SeqCst);
                            }
                            // The last UI guard and input freeze occur in one
                            // event before the helper receives permission to apply.
                            app.set_update_restarting(approved);
                            let _ = decision.send(approved);
                        }
                        event.show(&app);
                    }
                });
            });
            let future = runner.run_with_progress(request, token, progress);
            let weak = app.as_weak(); let state = state.clone(); let active = active.clone();
            let completion_lifetime = lifetime.clone();
            let completion_generation = generation.clone();
            let completion_intent = restart_intent.clone();
            let completion_interrupted = interrupted.clone();
            handle.spawn(async move {
                let result = future.await;
                let _ = weak.upgrade_in_event_loop(move |app| {
                    if completion_lifetime.is_cancelled() || completion_generation.load(std::sync::atomic::Ordering::SeqCst) != id { return; }
                    *active.lock().unwrap() = None;
                    let mut state = state.lock().unwrap();
                    app.set_update_progress_visible(false);
                    let mut restart = false;
                    let mut automatic_download = false;
                    let mut continue_update = false;
                    if completion_intent.load(std::sync::atomic::Ordering::SeqCst)
                        && !app.get_update_restarting() && !ready_to_restart(&app)
                    {
                        completion_intent.store(false, std::sync::atomic::Ordering::SeqCst);
                        completion_interrupted.store(true, std::sync::atomic::Ordering::SeqCst);
                    }
                    app.set_update_restarting(false);
                    match result {
                        Ok(reply) => match reply.status.as_str() {
                            "available" => {
                                *state = State::Available;
                                present(&app, &format!("OrbitChat {} is available. Choose Update and restart to download, verify and install it in one step. Running version: {}.", reply.version.unwrap_or_default(), env!("CARGO_PKG_VERSION")), "Update and restart", false, false);
                                automatic_download = automatic;
                            }
                            "downloaded" => {
                                if let Some(stage) = reply.stage {
                                    if cfg!(target_os = "linux") && reply.rollback.is_none() {
                                        *state = State::Available;
                                        present(&app, &format!("Package verified. Installation needs a signed rollback package. {}", reply.rollback_error.unwrap_or_default()), "Update and restart", false, false);
                                    } else {
                                        *state = State::Ready { stage, rollback: reply.rollback };
                                        present(&app, &format!("OrbitChat {} downloaded and verified. Choose Update and restart to install it and reopen OrbitChat.", reply.version.unwrap_or_default()), "Update and restart", false, false);
                                        continue_update = completion_intent.load(std::sync::atomic::Ordering::SeqCst);
                                    }
                                } else {
                                    *state = State::Idle;
                                    present(&app, "Updater returned no verified package.", "Check again", false, false);
                                }
                            }
                            "prepared" if preparing => {
                                if let Some(transaction) = reply.transaction.filter(|path| path.is_absolute() && !path.components().any(|part| matches!(part, std::path::Component::ParentDir))) {
                                    *state = State::RestartReady { transaction };
                                    app.set_update_restart_ready(true);
                                    app.set_update_progress_visible(true);
                                    app.set_update_progress_indeterminate(false);
                                    app.set_update_progress(1.0);
                                    app.set_update_progress_text("Installation prepared and verified".into());
                                    present(&app, "Update prepared and verified. Choose Update and restart to switch to the new version.", "Update and restart", false, false);
                                    continue_update = completion_intent.load(std::sync::atomic::Ordering::SeqCst);
                                } else {
                                    *state = State::Failed;
                                    present(&app, "Updater returned no valid prepared installation. OrbitChat remains open.", "Retry update", false, false);
                                }
                            }
                            "prepared" | "restart-committed" if restarting => {
                                // The coordinator commits only after the final
                                // UI decision; it has already disarmed on refusal.
                                restart = true;
                                *state = State::Idle;
                                present(&app, "Restarting to finish the update…", "Please wait", true, false);
                            }
                            "handoff-cancelled" if restarting => {
                                *state = State::Failed;
                                app.set_update_restart_ready(false);
                                present(&app, "Restart cancelled because new work started. The update has not been activated. Finish your work, then check again.", "Check again", false, false);
                            }
                            "rolled-back" => { *state = State::Failed; present(&app, "Update failed. The previous version was restored; the update was not installed.", "Retry update", false, false); }
                            "source-unavailable" => { *state = State::Idle; present(&app, "No trusted native update source is configured in this build.", "Check again", false, false); }
                            "up-to-date" => { *state = State::Idle; present(&app, &format!("OrbitChat {} is up to date.", env!("CARGO_PKG_VERSION")), "Check again", false, false); }
                            "incompatible" => { *state = State::Idle; present(&app, "This update cannot upgrade the installed version.", "Check again", false, false); }
                            _ => { *state = State::Failed; present(&app, "Unsupported updater response. Installation has not been confirmed.", "Retry update", false, false); }
                        },
                        Err(error) => {
                            if automatic { eprintln!("Background update operation failed: {error}"); }
                            *state = if restarting { State::Failed } else { State::Idle };
                            app.set_update_restart_ready(false);
                            present(&app, &error, if restarting { "Check again" } else { "Retry" }, false, false);
                        }
                    }
                    if completion_interrupted.load(std::sync::atomic::Ordering::SeqCst)
                        && matches!(*state, State::Ready { .. } | State::RestartReady { .. })
                    {
                        app.set_update_status("Update paused because new work started. Your work is unchanged. Finish it, then choose Update and restart again.".into());
                    }
                    if !continue_update {
                        completion_intent.store(false, std::sync::atomic::Ordering::SeqCst);
                    }
                    drop(state);
                    if automatic_download { app.invoke_update_action("automatic-download".into()); }
                    if continue_update { app.invoke_update_action("continue".into()); }
                    if restart { app.invoke_update_exit(); }
                });
            });
        });
        Binding {
            cancel,
            restart: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            automatic_timers: Vec::new(),
            work_guard,
        }
    }
    pub fn bind_native(
        app: &OrbitChat,
        runtime: &tokio::runtime::Runtime,
    ) -> Result<Binding, Box<dyn std::error::Error>> {
        let exe = std::env::current_exe()?;
        let install = exe
            .parent()
            .ok_or("No native installation directory")?
            .to_path_buf();
        let store = orbitchat::preferences::Preferences::path()?
            .parent()
            .ok_or("No updater state directory")?
            .join("updates");
        let helper = install.join(if cfg!(windows) {
            "orbitchat-update.exe"
        } else {
            "orbitchat-update"
        });
        let mut restart_args: Vec<_> = std::env::args_os().skip(1).collect();
        // A completed startup challenge is specific to its previous transaction;
        // only normal bounded renderer options can cross the next update.
        if restart_args
            .first()
            .is_some_and(|arg| arg == "--update-startup")
            && restart_args.len() >= 3
        {
            restart_args.drain(..3);
        }
        if restart_args
            .first()
            .is_some_and(|arg| arg == "--update-ready")
            && restart_args.len() >= 2
        {
            restart_args.drain(..2);
        }
        let restart = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let requested = restart.clone();
        app.on_update_exit(move || {
            requested.store(true, std::sync::atomic::Ordering::SeqCst);
            let _ = slint::quit_event_loop();
        });
        #[cfg(windows)]
        let failure = orbitchat_update_core::config::embedded()?.and_then(|trust| {
            let running = env!("CARGO_PKG_VERSION").parse().expect("Package version is SemVer");
            match orbitchat_update_core::install::PortableTransaction::last_failure_for_install(&install, &trust, &running) {
                Ok(Some(notice)) => Some(format!("Update to {} could not be installed. OrbitChat {} was restored. Close other OrbitChat instances and retry when ready.", notice.version, env!("CARGO_PKG_VERSION"))),
                Ok(None) => None,
                Err(_) => Some("Previous update status could not be read. Your current version remains active; check again when ready.".into()),
            }
        });
        #[cfg(not(windows))]
        let failure = None;
        let mut binding = bind_with_failure(
            app,
            runtime,
            Arc::new(NativeRunner {
                helper,
                store,
                install,
                pid: std::process::id(),
                restart_args,
                user_profile: std::env::var("ORBITCHAT_PROFILE")
                    .unwrap_or_else(|_| "default".into()),
                isolated_installer_feed: false,
            }),
            failure,
        );
        binding.restart = restart;
        if orbitchat_update_core::config::embedded()?.is_some() {
            binding.enable_automatic(
                app,
                Duration::from_secs(25),
                Duration::from_secs(6 * 60 * 60),
            );
        }
        Ok(binding)
    }
    #[cfg(windows)]
    pub fn recover_before_startup(
        install: &std::path::Path,
        store: &std::path::Path,
        args: Vec<std::ffi::OsString>,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        if !cfg!(windows) || orbitchat_update_core::config::embedded()?.is_none() {
            return Ok(false);
        }
        let runner = NativeRunner {
            helper: install.join("orbitchat-update.exe"),
            store: store.into(),
            install: install.into(),
            pid: std::process::id(),
            restart_args: args,
            user_profile: std::env::var("ORBITCHAT_PROFILE").unwrap_or_else(|_| "default".into()),
            isolated_installer_feed: false,
        };
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?;
        let reply = runtime
            .block_on(runner.run(Request::Recovery, CancellationToken::new()))
            .map_err(std::io::Error::other)?;
        match reply.status.as_str() {
            "no-recovery" => Ok(false),
            "recovery-prepared" => Ok(true),
            _ => Err("Unsupported interrupted-update recovery response".into()),
        }
    }
    /// Actual app/helper lifecycle using the software Slint platform. The only
    /// fixture override is UI/process evidence; feed and keys remain compiled.
    pub fn fixture_lifecycle(
        config_path: &std::path::Path,
        startup: Option<(PathBuf, Uuid)>,
        pipe_nonce: Option<Uuid>,
        recovered: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let trust_profile = orbitchat_update_core::config::profile()?;
        if !matches!(
            trust_profile,
            orbitchat_update_core::config::Profile::Fixture
                | orbitchat_update_core::config::Profile::PrivateSelfSigned
        ) {
            return Err("Offscreen update lifecycle requires compiled fixture trust".into());
        }
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Config {
            root: PathBuf,
            evidence: PathBuf,
            target_version: String,
            #[serde(default)]
            fail_startup_version: Option<String>,
            #[serde(default)]
            expect_failure: bool,
            #[serde(default)]
            startup_delay_ms: u64,
            #[serde(default)]
            isolated_installer_feed: bool,
        }
        if !config_path.is_absolute() || std::fs::metadata(config_path)?.len() > 4096 {
            return Err("Invalid owned fixture configuration".into());
        }
        let config: Config = serde_json::from_slice(&std::fs::read(config_path)?)?;
        if !config.root.is_absolute()
            || !config.evidence.is_absolute()
            || !config_path.starts_with(&config.root)
        {
            return Err("Fixture configuration must remain in its owned root".into());
        }
        if config.fail_startup_version.as_deref() == Some(env!("CARGO_PKG_VERSION")) {
            return Err("Deliberate fixture startup failure".into());
        }
        let user_profile = std::env::var("ORBITCHAT_PROFILE").unwrap_or_else(|_| "default".into());
        #[cfg(not(target_os = "linux"))]
        let profile_directory = orbitchat::profile::directory(
            &config.root,
            &user_profile,
            "http://127.0.0.1:9/api/v1/",
        )?;
        #[cfg(target_os = "linux")]
        let profile_directory = orbitchat::profile::current()?;
        let profile = orbitchat::profile::ProfileLock::acquire(&profile_directory)?;
        #[cfg(windows)]
        if startup.is_none() && pipe_nonce.is_none() {
            let exe = std::env::current_exe()?;
            let install = exe.parent().ok_or("Missing fixture installation")?;
            if recover_before_startup(
                install,
                &config.root.join("updates"),
                vec![
                    "--fixture-recovered".into(),
                    config_path.as_os_str().to_owned(),
                ],
            )? {
                drop(profile);
                return Ok(());
            }
        }
        let ((window, events), quit) = crate::headless::fixture_window()?;
        let app = OrbitChat::new()?;
        let settings =
            crate::settings::bind_with_path(&app, profile_directory.join("preferences.json"))?;
        let api = Arc::new(orbitchat::network::api::ApiClient::new(
            orbitchat::network::endpoints::Endpoints::new("http://127.0.0.1:9/api/v1/", true)?,
            Arc::new(orbitchat::network::vault::MemoryVault::default()),
        )?);
        let presentation = crate::presentation::start_with_api(&app, api)?;
        app.show()?;
        window.set_size(slint::PhysicalSize::new(1280, 800));
        std::fs::create_dir_all(&config.evidence)?;
        let identity = orbitchat_update_core::config::identity()?;
        while let Ok(event) = events.try_recv() {
            event();
        }
        slint::platform::update_timers_and_animations();
        let _ = window.take_snapshot()?;
        let receipt = |state: &str, status: &str| -> Result<(), Box<dyn std::error::Error>> {
            std::fs::write(
                config
                    .evidence
                    .join(format!("{}-{state}.json", env!("CARGO_PKG_VERSION"))),
                serde_json::to_vec(&serde_json::json!({
                    "fixture_trust":trust_profile==orbitchat_update_core::config::Profile::Fixture,"production_signature":false,"private_self_signed_profile":trust_profile==orbitchat_update_core::config::Profile::PrivateSelfSigned,"version":env!("CARGO_PKG_VERSION"),"pid":std::process::id(),"state":state,"status":status,"update_trust_identity":identity,"profile_lock_held":state!="exited","user_profile":user_profile,"profile_root":profile_directory
                }))?,
            )?;
            Ok(())
        };
        // The new app has initialized the real presentation and acquired the
        // same profile. The parent helper still owns installation serialization.
        if let Some((path, nonce)) = startup {
            receipt("booting", "real presentation and profile initialized")?;
            if config.startup_delay_ms > 10000 {
                return Err("Fixture startup delay exceeds bound".into());
            }
            std::thread::sleep(Duration::from_millis(config.startup_delay_ms));
            orbitchat_update_core::install::PortableTransaction::acknowledge_startup(
                &path,
                nonce,
                env!("CARGO_PKG_VERSION"),
                &identity,
            )?;
            receipt("ready", "actual offscreen Slint startup acknowledged")?;
        }
        if let Some(nonce) = pipe_nonce {
            receipt("booting", "real presentation and profile initialized")?;
            if config.startup_delay_ms > 10000 {
                return Err("Fixture startup delay exceeds bound".into());
            }
            std::thread::sleep(Duration::from_millis(config.startup_delay_ms));
            println!(
                "{}",
                serde_json::json!({"schema":1,"nonce":nonce,"pid":std::process::id(),"version":env!("CARGO_PKG_VERSION"),"update_trust_identity":identity,"user_profile":user_profile,"profile_directory":profile_directory})
            );
            receipt(
                "ready",
                "actual unprivileged offscreen Slint startup acknowledged",
            )?;
        }
        let exe = std::env::current_exe()?;
        let install = exe
            .parent()
            .ok_or("Missing fixture installation")?
            .to_path_buf();
        let helper = install.join(if cfg!(windows) {
            "orbitchat-update.exe"
        } else {
            "orbitchat-update"
        });
        let binding = bind(
            &app,
            &presentation.runtime,
            Arc::new(NativeRunner {
                helper,
                store: if cfg!(target_os = "linux") {
                    profile_directory.join("updates")
                } else {
                    config.root.join("updates")
                },
                install,
                pid: std::process::id(),
                restart_args: vec![
                    "--fixture-update".into(),
                    config_path.as_os_str().to_owned(),
                ],
                user_profile: user_profile.clone(),
                isolated_installer_feed: config.isolated_installer_feed,
            }),
        );
        let restart = binding.restart.clone();
        app.on_update_exit(move || {
            restart.store(true, std::sync::atomic::Ordering::SeqCst);
            let _ = slint::quit_event_loop();
        });
        let pump = |condition: &dyn Fn() -> bool,
                    timeout: Duration|
         -> Result<(), Box<dyn std::error::Error>> {
            let deadline = std::time::Instant::now() + timeout;
            loop {
                while let Ok(event) = events.try_recv() {
                    event();
                }
                slint::platform::update_timers_and_animations();
                if condition() {
                    return Ok(());
                }
                if std::time::Instant::now() >= deadline {
                    return Err(format!(
                        "Actual updater lifecycle timed out: {}",
                        app.get_update_status()
                    )
                    .into());
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        if !recovered && env!("CARGO_PKG_VERSION") != config.target_version {
            app.invoke_preference_command("About OrbitChat".into());
            app.invoke_update_action("primary".into());
            pump(&|| !app.get_update_busy(), Duration::from_secs(150))?;
            receipt("checked", app.get_update_status().as_str())?;
            if app.get_update_button() == "Update and restart" {
                if binding.restart_requested() {
                    return Err("Check-only action restarted the app without confirmation".into());
                }
                receipt(
                    "confirmed",
                    "one explicit Update and restart callback authorizes download, verification, preparation and controlled restart",
                )?;
                app.invoke_update_action("primary".into());
                // Keep the previous three 150-second operation budgets for
                // the complete chain rather than adding more user callbacks.
                pump(
                    &|| quit.load(std::sync::atomic::Ordering::SeqCst) || !app.get_update_busy(),
                    Duration::from_secs(3 * 150),
                )?;
            }
            if !quit.load(std::sync::atomic::Ordering::SeqCst) {
                if config.expect_failure {
                    receipt("expected-failure", app.get_update_status().as_str())?;
                } else {
                    return Err(format!(
                        "Actual update chain did not request shutdown: {}",
                        app.get_update_status()
                    )
                    .into());
                }
            }
        } else {
            // Keep the genuine process alive long enough for helper confirmation;
            // then exercise its normal presentation shutdown without host devices.
            let until = std::time::Instant::now() + Duration::from_secs(3);
            pump(
                &|| std::time::Instant::now() >= until,
                Duration::from_secs(150),
            )?;
        }
        let requested = binding.restart_requested();
        drop(binding);
        presentation
            .runtime
            .block_on(presentation.application.shutdown());
        app.hide()?;
        drop(settings);
        drop(profile);
        receipt(
            "exited",
            if requested {
                "update owner shutdown complete; profile released"
            } else {
                "fixture lifecycle shutdown complete"
            },
        )?;
        Ok(())
    }
    fn verify_progress_protocol(
        runtime: &tokio::runtime::Runtime,
    ) -> Result<(), Box<dyn std::error::Error>> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let seen = Arc::new(AtomicUsize::new(0));
        let count = seen.clone();
        let progress: ProgressSink = Arc::new(move |event| {
            assert_eq!((event.received, event.total), (Some(42), Some(100)));
            count.fetch_add(1, Ordering::SeqCst);
        });
        let stream = b"{\"status\":\"progress\",\"phase\":\"downloading\",\"received\":42,\"total\":100}\n{\"status\":\"available\",\"version\":\"0.2.0\"}\n";
        let reply = runtime
            .block_on(read_reply(stream.as_slice(), progress, None))?
            .ok_or("Missing final reply")?;
        assert_eq!(reply.status, "available");
        assert_eq!(seen.load(Ordering::SeqCst), 1);
        for invalid in [
            "{\"status\":\"progress\",\"phase\":\"downloading\",\"received\":101,\"total\":100}\n"
                .to_string(),
            "{\"status\":\"progress\",\"phase\":\"downloading\",\"received\":0,\"total\":0}\n"
                .to_string(),
            "{\"status\":\"progress\",\"phase\":\"arbitrary\"}\n".to_string(),
            "{\"status\":\"available\"}\n{\"status\":\"available\"}\n".to_string(),
            "x".repeat(65_537),
        ] {
            assert!(
                runtime
                    .block_on(read_reply(invalid.as_bytes(), Arc::new(|_| {}), None))
                    .is_err()
            );
        }
        assert!(
            runtime
                .block_on(read_reply(&b""[..], Arc::new(|_| {}), None))?
                .is_none()
        );
        for approved in [true, false] {
            let (write, mut read) = tokio::io::duplex(32);
            let sink: ProgressSink = Arc::new(move |mut event| {
                event
                    .restart_decision
                    .take()
                    .expect("Real handoff decision")
                    .send(approved)
                    .unwrap();
            });
            let stream = format!(
                "{{\"status\":\"handoff-ready\"}}\n{{\"status\":\"{}\"}}\n",
                if approved {
                    "prepared"
                } else {
                    "handoff-cancelled"
                }
            );
            let reply = runtime
                .block_on(read_reply(stream.as_bytes(), sink, Some(Box::new(write))))?
                .ok_or("Missing handoff response")?;
            assert_eq!(
                reply.status,
                if approved {
                    "prepared"
                } else {
                    "handoff-cancelled"
                }
            );
            let mut decision = Vec::new();
            runtime.block_on(tokio::io::AsyncReadExt::read_to_end(
                &mut read,
                &mut decision,
            ))?;
            assert_eq!(
                decision.as_slice(),
                if approved {
                    &b"commit\n"[..]
                } else {
                    &b"cancel\n"[..]
                }
            );
        }
        let (write, _read) = tokio::io::duplex(32);
        assert!(
            runtime
                .block_on(read_reply(
                    &b"{\"status\":\"prepared\"}\n"[..],
                    Arc::new(|_| {}),
                    Some(Box::new(write))
                ))
                .is_err()
        );
        // The coordinator can lose its final reply after accepting commit.
        // Preserve the irreversible decision even when later JSON is invalid.
        let (write, _read) = tokio::io::duplex(32);
        let committed = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let sink: ProgressSink = Arc::new(|mut event| {
            event.restart_decision.take().unwrap().send(true).unwrap();
        });
        assert!(
            runtime
                .block_on(read_reply_with_commit(
                    &b"{\"status\":\"handoff-ready\"}\nBROKEN FINAL RESPONSE\n"[..],
                    sink,
                    Some(Box::new(write)),
                    committed.clone()
                ))
                .is_err()
        );
        assert!(committed.load(Ordering::SeqCst));
        Ok(())
    }
    pub fn verify() -> Result<(), Box<dyn std::error::Error>> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        struct Fixture {
            requests: Arc<AtomicUsize>,
            slow: bool,
            download_continue: Arc<tokio::sync::Notify>,
            restart_continue: Arc<tokio::sync::Notify>,
        }
        impl Runner for Fixture {
            fn run(&self, request: Request, cancel: CancellationToken) -> Pending {
                self.run_with_progress(request, cancel, Arc::new(|_| {}))
            }
            fn run_with_progress(
                &self,
                request: Request,
                cancel: CancellationToken,
                progress: ProgressSink,
            ) -> Pending {
                self.requests.fetch_add(1, Ordering::SeqCst);
                let slow = self.slow;
                let download_continue = self.download_continue.clone();
                let restart_continue = self.restart_continue.clone();
                Box::pin(async move {
                    if matches!(request, Request::Download) {
                        progress(ProgressEvent {
                            phase: "downloading".into(),
                            received: Some(42),
                            total: Some(100),
                            restart_decision: None,
                        });
                        tokio::select! { _ = cancel.cancelled() => return Err("Fixture update cancelled; staging preserved.".into()), _ = download_continue.notified() => {} }
                    }
                    tokio::select! {_=cancel.cancelled()=>return Err("Fixture update cancelled; staging preserved.".into()),_=tokio::time::sleep(Duration::from_millis(if slow{5000}else{40}))=>{}}
                    let value = match request {
                        Request::Check => {
                            serde_json::json!({"status":"available","version":"0.2.0"})
                        }
                        Request::Download => {
                            serde_json::json!({"status":"downloaded","stage":Uuid::from_u128(1),"rollback":Uuid::from_u128(2),"version":"0.2.0"})
                        }
                        Request::Prepare { stage, rollback } => {
                            assert_eq!(stage, Uuid::from_u128(1));
                            assert_eq!(rollback, Some(Uuid::from_u128(2)));
                            serde_json::json!({"status":"prepared","transaction":std::env::temp_dir().join(".orbitchat-update-fixture")})
                        }
                        Request::Restart { transaction } => {
                            assert!(transaction.is_absolute());
                            restart_continue.notified().await;
                            let (decision, response) = tokio::sync::oneshot::channel();
                            progress(ProgressEvent {
                                phase: "restarting".into(),
                                received: None,
                                total: None,
                                restart_decision: Some(decision),
                            });
                            serde_json::json!({"status":if response.await.unwrap_or(false) {"prepared"} else {"handoff-cancelled"}})
                        }
                        #[cfg(windows)]
                        Request::Recovery => serde_json::json!({"status":"no-recovery"}),
                    };
                    Ok(serde_json::from_value(value).unwrap())
                })
            }
        }
        let (window, events) = crate::headless::test_window_with_queue()?;
        let app = OrbitChat::new()?;
        let temp = tempfile::tempdir()?;
        let writer = crate::settings::bind_with_path(&app, temp.path().join("preferences.json"))?;
        crate::headless::seed(&app);
        app.show()?;
        window.set_size(slint::PhysicalSize::new(1280, 800));
        let runtime = tokio::runtime::Runtime::new()?;
        verify_progress_protocol(&runtime)?;
        let download_continue = Arc::new(tokio::sync::Notify::new());
        let restart_continue = Arc::new(tokio::sync::Notify::new());
        let calls = Arc::new(AtomicUsize::new(0));
        let initial_binding = bind(
            &app,
            &runtime,
            Arc::new(Fixture {
                requests: calls.clone(),
                slow: false,
                download_continue: download_continue.clone(),
                restart_continue: restart_continue.clone(),
            }),
        );
        let exits = std::rc::Rc::new(std::cell::Cell::new(0));
        let counter = exits.clone();
        app.on_update_exit(move || counter.set(counter.get() + 1));
        let pump = |done: &dyn Fn() -> bool| -> Result<(), Box<dyn std::error::Error>> {
            let deadline = std::time::Instant::now() + Duration::from_secs(3);
            while std::time::Instant::now() < deadline {
                while let Ok(event) = events.try_recv() {
                    event();
                }
                slint::platform::update_timers_and_animations();
                if done() {
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err("Slint updater state did not settle".into())
        };
        let output = PathBuf::from("artifacts/updater-ui").join(Uuid::new_v4().to_string());
        std::fs::create_dir_all(&output)?;
        // Exercise the same scheduler/callback path used by normal Windows and Arch startup.
        drop(initial_binding);
        {
            struct AutomaticFixture {
                calls: Arc<AtomicUsize>,
            }
            impl Runner for AutomaticFixture {
                fn run(&self, request: Request, _cancel: CancellationToken) -> Pending {
                    let index = self.calls.fetch_add(1, Ordering::SeqCst);
                    Box::pin(async move {
                        match (index,request) {
                            (0,Request::Check)=>Err("Network unavailable".into()),
                            (1,Request::Check)=>Ok(serde_json::from_value(serde_json::json!({"status":"up-to-date"})).unwrap()),
                            (2|4,Request::Check)=>Ok(serde_json::from_value(serde_json::json!({"status":"available","version":"0.2.0"})).unwrap()),
                            (3,Request::Download)=>Err("Artifact verification failed".into()),
                            (5,Request::Download)=>Ok(serde_json::from_value(serde_json::json!({"status":"downloaded","stage":Uuid::from_u128(1),"rollback":Uuid::from_u128(2),"version":"0.2.0"})).unwrap()),
                            _=>panic!("Automatic updater installed, duplicated or reordered requests"),
                        }
                    })
                }
            }
            let mut automatic = bind(
                &app,
                &runtime,
                Arc::new(AutomaticFixture {
                    calls: calls.clone(),
                }),
            );
            automatic.enable_automatic(&app, Duration::from_millis(20), Duration::from_millis(100));
            pump(&|| calls.load(Ordering::SeqCst) == 6 && !app.get_update_busy())?;
            assert_eq!(
                calls.load(Ordering::SeqCst),
                6,
                "startup and periodic checks must retry quietly and chain only verified download"
            );
            assert!(
                app.get_dialog_title().is_empty(),
                "background updater must not open a modal"
            );
            assert_eq!(
                exits.get(),
                0,
                "automatic download must never install/restart"
            );
            assert!(app.get_update_status().contains("0.2.0"));
            assert_eq!(automatic.automatic_timers.len(), 2);
            assert!(automatic.automatic_timers[1].running());
        }
        calls.store(0, Ordering::SeqCst);
        let binding = bind(
            &app,
            &runtime,
            Arc::new(Fixture {
                requests: calls.clone(),
                slow: false,
                download_continue: download_continue.clone(),
                restart_continue: restart_continue.clone(),
            }),
        );
        app.invoke_preference_command("About OrbitChat".into());
        app.invoke_update_action("primary".into());
        app.invoke_update_action("primary".into());
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        app.invoke_close_dialog();
        pump(&|| !app.get_update_busy())?;
        assert!(
            app.get_dialog_title().is_empty(),
            "background check reopened the dialog"
        );
        app.invoke_preference_command("About OrbitChat".into());
        assert_eq!(app.get_update_button(), "Update and restart");
        crate::headless::capture_window_views(&window, &output, "available")?;
        let assert_about = || {
            assert!(app.get_settings_open());
            assert_eq!(app.get_settings_section(), "about");
            assert_eq!(app.get_dialog_kind(), "settings");
            assert!(app.get_dialog_title().is_empty());
        };
        app.set_draft("Keep this draft".into());
        app.invoke_update_action("primary".into());
        assert_about();
        assert_eq!(app.get_draft(), "Keep this draft");
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        app.set_draft("".into());
        app.set_busy(true);
        app.invoke_update_action("primary".into());
        assert_about();
        app.set_busy(false);
        app.set_recording(true);
        app.invoke_update_action("primary".into());
        assert_about();
        app.set_recording(false);
        app.set_mic_test_active(true);
        app.invoke_update_action("primary".into());
        assert_about();
        assert_eq!(
            exits.get(),
            0,
            "Pending mic test must block updater restart"
        );
        app.set_mic_test_active(false);
        app.set_uploading(true);
        app.invoke_update_action("primary".into());
        assert_about();
        app.set_uploading(false);
        app.set_sharing_screen(true);
        app.invoke_update_action("primary".into());
        assert_about();
        app.set_sharing_screen(false);
        app.set_media_open(true);
        app.invoke_update_action("primary".into());
        assert_about();
        app.set_media_open(false);
        app.set_call_status("connected".into());
        app.invoke_update_action("primary".into());
        assert_about();
        app.set_call_status("idle".into());
        app.set_direct_call_active(true);
        app.invoke_update_action("primary".into());
        assert_about();
        app.set_direct_call_active(false);
        app.set_has_attachments(true);
        app.invoke_update_action("primary".into());
        assert_about();
        app.set_has_attachments(false);
        app.set_dialog_busy(true);
        app.invoke_update_action("primary".into());
        assert_about();
        app.set_dialog_busy(false);
        assert_eq!(
            calls.load(Ordering::SeqCst),
            1,
            "Work guards must reject explicit restart intent before downloading"
        );
        app.invoke_update_action("primary".into());
        app.invoke_update_action("primary".into());
        pump(&|| app.get_update_progress() == 0.42)?;
        assert_eq!(
            calls.load(Ordering::SeqCst),
            2,
            "Repeated clicks must not duplicate the chain"
        );
        assert!(app.get_update_progress_visible());
        assert!(!app.get_update_progress_indeterminate());
        crate::headless::capture_window_views(&window, &output, "downloading")?;
        // A synchronous work transition must revoke intent while Busy even
        // when the activity finishes before polling or the next phase sees it.
        assert!(ready_to_restart(&app));
        app.invoke_update_action("work-started".into());
        assert!(
            ready_to_restart(&app),
            "This regression must keep all current work flags idle"
        );
        assert!(app.get_update_status().contains("new work"));
        download_continue.notify_one();
        pump(&|| !app.get_update_busy())?;
        assert_eq!(
            calls.load(Ordering::SeqCst),
            2,
            "Interrupted download must not prepare or retry automatically"
        );
        app.invoke_update_action("automatic".into());
        app.invoke_update_action("automatic-download".into());
        app.invoke_update_action("continue".into());
        assert_eq!(
            calls.load(Ordering::SeqCst),
            2,
            "Background actions must not revive revoked restart intent"
        );
        assert_eq!(app.get_update_button(), "Update and restart");
        assert!(app.get_update_status().contains("new work"));
        assert_eq!(exits.get(), 0);
        crate::headless::capture_window_views(&window, &output, "ready")?;
        // A downloaded package accepts one fresh intent, which normally
        // continues through preparation and restart without another click.
        app.invoke_update_action("primary".into());
        assert!(app.get_update_busy());
        assert!(app.get_update_progress_indeterminate());
        crate::headless::capture_window_views(&window, &output, "preparing")?;
        app.set_mic_test_active(true);
        pump(&|| app.get_update_restart_ready())?;
        assert!(!app.get_update_busy());
        assert_eq!(app.get_update_progress(), 1.0);
        assert_eq!(app.get_app_version(), env!("CARGO_PKG_VERSION"));
        assert_eq!(exits.get(), 0);
        assert_eq!(
            calls.load(Ordering::SeqCst),
            3,
            "New work during preparation must not hand off"
        );
        assert!(app.get_update_status().contains("new work"));
        app.set_mic_test_active(false);
        crate::headless::capture_window_views(&window, &output, "restart-ready")?;
        app.invoke_update_action("later".into());
        assert!(!app.get_settings_open());
        assert_eq!(exits.get(), 0);
        app.invoke_preference_command("About OrbitChat".into());
        assert_about();
        assert!(app.get_update_restart_ready());
        assert_eq!(calls.load(Ordering::SeqCst), 3);
        app.set_media_open(true);
        app.invoke_update_action("primary".into());
        assert_eq!(calls.load(Ordering::SeqCst), 3);
        assert_eq!(exits.get(), 0);
        app.set_media_open(false);
        app.invoke_update_action("primary".into());
        // Work that starts while the helper prepares its ACK revokes the
        // commit before the independent worker can mutate any installation.
        app.set_draft("New work during handoff".into());
        restart_continue.notify_one();
        pump(&|| !app.get_update_busy())?;
        assert_eq!(exits.get(), 0);
        assert!(app.get_update_status().contains("Restart cancelled"));
        assert!(!app.get_update_restart_ready());
        assert!(!app.get_update_restarting());
        app.set_draft("".into());
        // A fresh check/download/prepare replaces the retired handoff; there
        // is no retry against a poisoned staged helper.
        app.invoke_update_action("primary".into());
        pump(&|| !app.get_update_busy())?;
        assert_eq!(
            calls.load(Ordering::SeqCst),
            5,
            "Check alone must not carry restart consent"
        );
        download_continue.notify_one();
        restart_continue.notify_one();
        app.invoke_update_action("primary".into());
        pump(&|| exits.get() == 1)?;
        assert_eq!(
            calls.load(Ordering::SeqCst),
            8,
            "One explicit update click must download, prepare and restart exactly once"
        );
        drop(binding);
        calls.store(0, Ordering::SeqCst);
        let binding = bind(
            &app,
            &runtime,
            Arc::new(Fixture {
                requests: calls.clone(),
                slow: false,
                download_continue: download_continue.clone(),
                restart_continue: restart_continue.clone(),
            }),
        );
        app.invoke_update_action("primary".into());
        pump(&|| !app.get_update_busy())?;
        app.invoke_update_action("primary".into());
        pump(&|| app.get_update_progress() == 0.42)?;
        app.invoke_update_action("cancel".into());
        pump(&|| !app.get_update_busy())?;
        assert!(app.get_update_status().contains("cancelled"));
        assert_eq!(exits.get(), 1);
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        // Cancelling explicit intent must not arm the next background retry.
        app.invoke_update_action("automatic".into());
        pump(&|| calls.load(Ordering::SeqCst) == 4)?;
        download_continue.notify_one();
        pump(&|| !app.get_update_busy())?;
        assert_eq!(calls.load(Ordering::SeqCst), 4);
        assert_eq!(exits.get(), 1);
        assert_eq!(app.get_update_button(), "Update and restart");
        assert!(!app.get_update_restart_ready());
        drop(binding);
        // Failures in each chained phase, or unusable staging identifiers,
        // must stop at that phase and retire consent without requesting exit.
        struct FailureFixture {
            fail: &'static str,
            requests: Arc<Mutex<Vec<&'static str>>>,
        }
        impl Runner for FailureFixture {
            fn run(&self, request: Request, _cancel: CancellationToken) -> Pending {
                let phase = match request {
                    Request::Check => "checking",
                    Request::Download => "downloading",
                    Request::Prepare { .. } => "preparing",
                    Request::Restart { .. } => "restarting",
                    #[cfg(windows)]
                    Request::Recovery => "recovery",
                };
                self.requests.lock().unwrap().push(phase);
                let fail = self.fail;
                Box::pin(async move {
                    if phase == fail {
                        return Err(format!("Fixture {phase} failure; recovery preserved."));
                    }
                    let value = match phase {
                        "checking" => serde_json::json!({"status":"available","version":"0.2.0"}),
                        "downloading" if fail == "invalid-stage" => {
                            serde_json::json!({"status":"downloaded"})
                        }
                        "downloading" => {
                            serde_json::json!({"status":"downloaded","stage":Uuid::from_u128(1),"rollback":Uuid::from_u128(2),"version":"0.2.0"})
                        }
                        "preparing" if fail == "invalid-transaction" => {
                            serde_json::json!({"status":"prepared","transaction":"relative-transaction"})
                        }
                        "preparing" => {
                            serde_json::json!({"status":"prepared","transaction":std::env::temp_dir().join(".orbitchat-update-fixture")})
                        }
                        _ => panic!("Failed update chain advanced beyond its failure"),
                    };
                    Ok(serde_json::from_value(value).unwrap())
                })
            }
        }
        for fail in [
            "downloading",
            "preparing",
            "restarting",
            "invalid-stage",
            "invalid-transaction",
        ] {
            let requests = Arc::new(Mutex::new(Vec::new()));
            let binding = bind(
                &app,
                &runtime,
                Arc::new(FailureFixture {
                    fail,
                    requests: requests.clone(),
                }),
            );
            app.invoke_update_action("primary".into());
            pump(&|| !app.get_update_busy())?;
            app.invoke_update_action("primary".into());
            pump(&|| !app.get_update_busy())?;
            let expected: &[&str] = match fail {
                "downloading" | "invalid-stage" => &["checking", "downloading"],
                "preparing" | "invalid-transaction" => &["checking", "downloading", "preparing"],
                _ => &["checking", "downloading", "preparing", "restarting"],
            };
            assert_eq!(requests.lock().unwrap().as_slice(), expected);
            assert_eq!(exits.get(), 1, "Failed chain must not request exit");
            assert!(!app.get_update_restart_ready());
            assert!(!app.get_update_restarting());
            app.invoke_update_action("continue".into());
            assert_eq!(
                requests.lock().unwrap().as_slice(),
                expected,
                "Failed chain retained restart intent"
            );
            drop(binding);
        }
        // A retired binding may still return a queued progress/reply. Neither
        // may replace the new binding's state or acquire restart consent.
        struct RetiredFixture {
            release: Arc<tokio::sync::Notify>,
        }
        impl Runner for RetiredFixture {
            fn run(&self, request: Request, cancel: CancellationToken) -> Pending {
                self.run_with_progress(request, cancel, Arc::new(|_| {}))
            }
            fn run_with_progress(
                &self,
                request: Request,
                _cancel: CancellationToken,
                progress: ProgressSink,
            ) -> Pending {
                assert!(matches!(request, Request::Check));
                let release = self.release.clone();
                Box::pin(async move {
                    release.notified().await;
                    progress(ProgressEvent {
                        phase: "verifying".into(),
                        received: None,
                        total: None,
                        restart_decision: None,
                    });
                    Ok(serde_json::from_value(serde_json::json!({"status":"up-to-date"})).unwrap())
                })
            }
        }
        let release = Arc::new(tokio::sync::Notify::new());
        let retired = bind(
            &app,
            &runtime,
            Arc::new(RetiredFixture {
                release: release.clone(),
            }),
        );
        app.invoke_update_action("primary".into());
        drop(retired);
        let requests = Arc::new(Mutex::new(Vec::new()));
        let binding = bind(
            &app,
            &runtime,
            Arc::new(FailureFixture {
                fail: "downloading",
                requests: requests.clone(),
            }),
        );
        app.invoke_update_action("primary".into());
        pump(&|| !app.get_update_busy())?;
        let current_status = app.get_update_status();
        release.notify_one();
        let until = std::time::Instant::now() + Duration::from_millis(100);
        pump(&|| std::time::Instant::now() >= until)?;
        assert_eq!(
            app.get_update_status(),
            current_status,
            "Retired reply replaced current state"
        );
        assert_eq!(app.get_update_button(), "Update and restart");
        assert!(
            !app.get_update_progress_visible(),
            "Retired progress replaced current state"
        );
        assert_eq!(exits.get(), 1);
        drop(binding);
        for already_prepared in [false, true] {
            calls.store(0, Ordering::SeqCst);
            let binding = bind(
                &app,
                &runtime,
                Arc::new(Fixture {
                    requests: calls.clone(),
                    slow: false,
                    download_continue: download_continue.clone(),
                    restart_continue: restart_continue.clone(),
                }),
            );
            app.invoke_update_action("automatic".into());
            pump(&|| calls.load(Ordering::SeqCst) == 2)?;
            download_continue.notify_one();
            pump(&|| !app.get_update_busy())?;
            assert_eq!(calls.load(Ordering::SeqCst), 2);
            if already_prepared {
                app.invoke_update_action("primary".into());
                app.set_uploading(true);
                pump(&|| app.get_update_restart_ready())?;
                assert_eq!(calls.load(Ordering::SeqCst), 3);
                app.set_uploading(false);
            }
            let before = exits.get();
            restart_continue.notify_one();
            app.invoke_update_action("primary".into());
            pump(&|| exits.get() == before + 1)?;
            assert_eq!(
                calls.load(Ordering::SeqCst),
                4,
                "One explicit action must finish an already downloaded or prepared update without another download"
            );
            drop(binding);
        }
        let exe = std::env::current_exe()?;
        let helper = exe.with_file_name(if cfg!(windows) {
            "orbitchat-update.exe"
        } else {
            "orbitchat-update"
        });
        let mut command = std::process::Command::new(&helper);
        command.arg("--build-info");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let info = command.output()?;
        if !info.status.success() {
            return Err("Packaged native updater helper did not start".into());
        }
        let info: serde_json::Value = serde_json::from_slice(&info.stdout)?;
        if info["source_configured"] != false {
            return Err("This migration verification requires disabled production trust; no real feed was contacted".into());
        }
        let binding = bind(
            &app,
            &runtime,
            Arc::new(NativeRunner {
                helper,
                store: temp.path().join("updates"),
                install: temp.path().into(),
                pid: std::process::id(),
                restart_args: vec![],
                user_profile: "default".into(),
                isolated_installer_feed: false,
            }),
        );
        app.invoke_preference_command("About OrbitChat".into());
        app.invoke_update_action("primary".into());
        pump(&|| !app.get_update_busy())?;
        assert!(
            app.get_update_status()
                .contains("No trusted native update source")
        );
        assert!(!temp.path().join("updates").exists());
        crate::headless::capture_window_views(&window, &output, "disabled")?;
        drop(binding);
        // An audio modal opened before the last restart decision must also
        // freeze. Hit-test the real buttons; the handler never touches devices.
        let modal_actions = std::rc::Rc::new(std::cell::Cell::new(0));
        let counted = modal_actions.clone();
        app.on_dialog_action(move |_| counted.set(counted.get() + 1));
        app.on_close_dialog(|| {});
        app.set_settings_open(false);
        app.set_dialog_kind("audio-devices".into());
        app.set_dialog_title("Audio devices".into());
        app.set_dialog_description("Synthetic click guard; no microphone is opened.".into());
        app.set_dialog_actions(slint::ModelRc::new(slint::VecModel::from(vec![
            "Start local microphone test".into(),
        ])));
        app.set_dialog_rows(slint::ModelRc::default());
        app.set_field_label("".into());
        app.set_second_label("".into());
        app.set_dialog_busy(false);
        app.set_dialog_read_only(false);
        for frozen in [true, false] {
            app.set_update_restarting(frozen);
            let _ = window.take_snapshot()?;
            for y in (150..650).step_by(25) {
                for x in (380..880).step_by(25) {
                    for pressed in [true, false] {
                        let position = slint::LogicalPosition::new(x as f32, y as f32);
                        let button = slint::platform::PointerEventButton::Left;
                        window.dispatch_event(if pressed {
                            slint::platform::WindowEvent::PointerPressed { position, button }
                        } else {
                            slint::platform::WindowEvent::PointerReleased { position, button }
                        });
                    }
                }
            }
            if frozen {
                assert_eq!(
                    modal_actions.get(),
                    0,
                    "Modal action bypassed committed restart freeze"
                );
            } else {
                assert!(
                    modal_actions.get() > 0,
                    "Control button was never hit; freeze check would be vacuous"
                );
            }
        }
        app.hide()?;
        drop(writer);
        println!(
            "PASS: actual Slint updater single-intent download/prepare/restart, background download-only, interruption/cancellation/failure/lifetime/work guards, byte progress/version/later and independent disabled-feed helper; fixture handoff only; screenshots {}",
            output.display()
        );
        Ok(())
    }
}
#[cfg(feature = "desktop")]
pub use controller::bind_native;
#[cfg(feature = "desktop")]
pub use controller::fixture_lifecycle;
#[cfg(all(feature = "desktop", windows))]
pub use controller::recover_before_startup;
#[cfg(feature = "desktop")]
pub use controller::verify;
