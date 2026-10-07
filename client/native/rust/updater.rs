//! Slint controller for the independent Rust updater. No browser/runtime bridge.
use crate::OrbitChat;
#[cfg(feature = "desktop")]
use slint::ComponentHandle;

pub fn dialog_action(app: &OrbitChat, action: &str) -> bool {
    if app.get_dialog_kind() != "update-confirm" {
        return false;
    }
    match action {
        "Install and restart" => app.invoke_update_action("confirm".into()),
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
    pub(crate) trait Runner: Send + Sync {
        fn run(&self, request: Request, cancel: CancellationToken) -> Pending;
    }
    #[derive(Clone, Debug)]
    pub(crate) enum Request {
        Check,
        Download,
        Install {
            stage: Uuid,
            rollback: Option<Uuid>,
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
        Busy,
    }
    pub struct Binding {
        cancel: CancellationToken,
        restart: Arc<std::sync::atomic::AtomicBool>,
        automatic_timers: Vec<slint::Timer>,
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
                let installing = matches!(request, Request::Install { .. });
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
                            .arg(install)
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
                    Request::Install { stage, rollback } => {
                        if cfg!(windows) {
                            command
                                .arg("handoff-windows")
                                .arg(&store)
                                .arg(stage.to_string())
                                .arg(install)
                                .arg(pid.to_string())
                                .args(restart_args);
                        } else {
                            command
                                .arg("handoff-arch")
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
                }
                if isolated_installer_feed && !installing {
                    command.arg("--isolated-installer-feed");
                }
                #[cfg(windows)]
                command.creation_flags(0x08000000);
                command
                    .stdin(std::process::Stdio::null())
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
                let operation = async {
                    // Readers stop at the hard bound; overflow aborts our helper
                    // instead of allocating its complete output first.
                    let (out, err) =
                        tokio::try_join!(bounded_output(stdout), bounded_output(stderr))?;
                    Ok::<_, String>((child.wait().await.map_err(|e| e.to_string())?, out, err))
                };
                let result = tokio::select! {biased;_=cancel.cancelled()=>Err("Update cancelled. Partial staging is retained safely.".into()),result=tokio::time::timeout(Duration::from_secs(20*60),operation)=>result.map_err(|_|"Update operation timed out; installation recovery data was retained.".to_string()).and_then(|r|r)};
                let (status, out, err) = match result {
                    Ok(value) => value,
                    Err(error) => {
                        if !installing {
                            let _ = child.kill().await;
                        }
                        return Err(error);
                    }
                };
                if out.len() > 65536 || err.len() > 65536 {
                    return Err("Unexpected updater output.".into());
                }
                if !status.success() {
                    let error: serde_json::Value = serde_json::from_slice(&err).unwrap_or_default();
                    return Err(error["message"].as_str().unwrap_or("Native update failed. Existing files and recovery evidence were retained.").into());
                }
                serde_json::from_slice(&out).map_err(|_| "Invalid native updater response.".into())
            })
        }
    }
    fn ready_to_restart(app: &OrbitChat) -> bool {
        !app.get_busy()
            && !app.get_dialog_busy()
            && !app.get_recording()
            && !app.get_mic_test_active()
            && !app.get_uploading()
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
        present(
            app,
            "Updates have not been checked.",
            "Check for updates",
            false,
            false,
        );
        let state = Arc::new(Mutex::new(State::Idle));
        let active = Arc::new(Mutex::new(None::<CancellationToken>));
        let cancel = CancellationToken::new();
        let lifetime = cancel.clone();
        let handle = runtime.handle().clone();
        let weak = app.as_weak();
        app.on_update_action(move |action|{
            let Some(app)=weak.upgrade()else{return};
            if action=="cancel" {if app.get_update_cancellable() && let Some(active)=active.lock().unwrap().as_ref(){active.cancel();}return;}
            if action=="back" {app.invoke_preference_command("About OrbitChat".into());return;}
            let automatic=action=="automatic" || action=="automatic-download";
            let mut current=state.lock().unwrap();
            let request=match (&*current,action.as_str()) {
                (State::Busy,_)=>return,
                (State::Ready{..},"primary")=>{
                    if !ready_to_restart(&app){present(&app,"Finish the call, recording, upload or draft before installing.","Install…",false,false);return;}
                    app.set_dialog_kind("update-confirm".into());app.set_dialog_title("Install native update".into());
                    app.set_dialog_description("OrbitChat will close and restart. Send or copy any unsent drafts in other conversations first. The verified previous version is retained for recovery.".into());
                    app.set_dialog_actions(slint::ModelRc::new(slint::VecModel::from(vec!["Install and restart".into(),"Back".into()])));return;
                }
                (State::Ready{stage,rollback},"confirm") if app.get_dialog_kind()=="update-confirm"=>{
                    if !ready_to_restart(&app){app.invoke_preference_command("About OrbitChat".into());present(&app,"Finish active work before installing.","Install…",false,false);return;}
                    Request::Install{stage:*stage,rollback:*rollback}
                }
                (State::Available,"primary")=>Request::Download,
                (State::Idle,"primary")=>Request::Check,
                (State::Idle|State::Available,"automatic")=>Request::Check,
                (State::Available,"automatic-download")=>Request::Download,
                _=>return,
            };
            let installing=matches!(request,Request::Install{..});
            if installing {app.invoke_preference_command("About OrbitChat".into());}
            *current=State::Busy;drop(current);
            present(&app,match request{Request::Check=>"Checking signed update metadata…",Request::Download=>"Downloading and verifying native packages…",Request::Install{..}=>"Preparing verified installation…",#[cfg(windows)] Request::Recovery=>"Preparing verified installation…"},"Please wait",true,!installing);
            let token=lifetime.child_token();*active.lock().unwrap()=Some(token.clone());
            let future=runner.run(request,token);let weak=app.as_weak();let state=state.clone();let active=active.clone();
            handle.spawn(async move{
                let result=future.await;
                let _=weak.upgrade_in_event_loop(move|app|{
                    *active.lock().unwrap()=None;let mut state=state.lock().unwrap();
                    let mut restart=false;
                    let mut automatic_download=false;
                    match result {
                        Ok(reply)=>match reply.status.as_str(){
                            "available"=>{*state=State::Available;present(&app,&format!("Verified native update {} is available.",reply.version.unwrap_or_default()),"Download",false,false);automatic_download=automatic;}
                            "downloaded"=>{
                                if let Some(stage)=reply.stage {
                                    if cfg!(target_os="linux") && reply.rollback.is_none(){*state=State::Available;present(&app,&format!("Package verified. Installation needs a signed rollback package. {}",reply.rollback_error.unwrap_or_default()),"Retry download",false,false);}
                                    else{*state=State::Ready{stage,rollback:reply.rollback};present(&app,&format!("OrbitChat {} is ready to install. Installation requires confirmation.",reply.version.unwrap_or_default()),"Install…",false,false);}
                                }else{*state=State::Idle;present(&app,"Updater returned no verified package.","Check again",false,false);}
                            }
                            "prepared"|"complete"|"installed"=>{*state=State::Idle;present(&app,"Verified update prepared. Restart OrbitChat to continue.","Check again",false,false);restart=installing&&ready_to_restart(&app);}
                            "rolled-back"=>{*state=State::Idle;present(&app,"Update startup failed. The previous version was restored.","Check again",false,false);}
                            "source-unavailable"=>{*state=State::Idle;present(&app,"No trusted native update source is configured in this build.","Check again",false,false);}
                            "up-to-date"=>{*state=State::Idle;present(&app,"OrbitChat is up to date.","Check again",false,false);}
                            "incompatible"=>{*state=State::Idle;present(&app,"This update cannot upgrade the installed version.","Check again",false,false);}
                            _=>{*state=State::Idle;present(&app,"Unsupported updater response.","Check again",false,false);}
                        },
                        Err(error)=>{if automatic{eprintln!("Background update operation failed: {error}");}*state=State::Idle;present(&app,&error,"Retry",false,false);}
                    }
                    drop(state);
                    if automatic_download{app.invoke_update_action("automatic-download".into());}
                    if restart{app.invoke_update_exit();}
                });
            });
        });
        Binding {
            cancel,
            restart: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            automatic_timers: Vec::new(),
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
        let mut binding = bind(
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
        let pump = |condition: &dyn Fn() -> bool| -> Result<(), Box<dyn std::error::Error>> {
            let deadline = std::time::Instant::now() + Duration::from_secs(150);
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
            for expected in ["Download", "Install…"] {
                app.invoke_update_action("primary".into());
                pump(&|| !app.get_update_busy())?;
                receipt(
                    if expected == "Download" {
                        "checked"
                    } else {
                        "downloaded"
                    },
                    app.get_update_status().as_str(),
                )?;
                if app.get_update_button() != expected {
                    if config.expect_failure {
                        receipt("expected-failure", app.get_update_status().as_str())?;
                        break;
                    }
                    return Err(format!("Actual helper failed: {}", app.get_update_status()).into());
                }
            }
            if app.get_update_button() == "Install…" {
                app.invoke_update_action("primary".into());
                if app.get_dialog_kind() != "update-confirm" {
                    return Err("Actual confirmation dialog was not shown".into());
                }
                receipt("confirmed", "actual confirmation callback")?;
                app.invoke_update_action("confirm".into());
                pump(&|| quit.load(std::sync::atomic::Ordering::SeqCst) || !app.get_update_busy())?;
                if !quit.load(std::sync::atomic::Ordering::SeqCst) && !config.expect_failure {
                    return Err(format!(
                        "Actual handoff did not request shutdown: {}",
                        app.get_update_status()
                    )
                    .into());
                }
            }
        } else {
            // Keep the genuine process alive long enough for helper confirmation;
            // then exercise its normal presentation shutdown without host devices.
            let until = std::time::Instant::now() + Duration::from_secs(3);
            pump(&|| std::time::Instant::now() >= until)?;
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
    pub fn verify() -> Result<(), Box<dyn std::error::Error>> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        struct Fixture {
            requests: Arc<AtomicUsize>,
            slow: bool,
        }
        impl Runner for Fixture {
            fn run(&self, request: Request, cancel: CancellationToken) -> Pending {
                self.requests.fetch_add(1, Ordering::SeqCst);
                let slow = self.slow;
                Box::pin(async move {
                    tokio::select! {_=cancel.cancelled()=>return Err("Fixture update cancelled; staging preserved.".into()),_=tokio::time::sleep(Duration::from_millis(if slow{5000}else{40}))=>{}}
                    let value = match request {
                        Request::Check => {
                            serde_json::json!({"status":"available","version":"0.2.0"})
                        }
                        Request::Download => {
                            serde_json::json!({"status":"downloaded","stage":Uuid::from_u128(1),"rollback":Uuid::from_u128(2),"version":"0.2.0"})
                        }
                        Request::Install { stage, rollback } => {
                            assert_eq!(stage, Uuid::from_u128(1));
                            assert_eq!(rollback, Some(Uuid::from_u128(2)));
                            serde_json::json!({"status":"prepared"})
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
        let calls = Arc::new(AtomicUsize::new(0));
        let initial_binding = bind(
            &app,
            &runtime,
            Arc::new(Fixture {
                requests: calls.clone(),
                slow: false,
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
            pump(&|| app.get_update_button() == "Install…")?;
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
        assert_eq!(app.get_update_button(), "Download");
        crate::headless::capture_window_views(&window, &output, "available")?;
        app.invoke_update_action("primary".into());
        pump(&|| !app.get_update_busy())?;
        assert_eq!(app.get_update_button(), "Install…");
        crate::headless::capture_window_views(&window, &output, "ready")?;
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
        assert_eq!(calls.load(Ordering::SeqCst), 2);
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
        app.invoke_update_action("primary".into());
        assert_eq!(app.get_dialog_kind(), "update-confirm");
        assert_eq!(exits.get(), 0);
        crate::headless::capture_window_views(&window, &output, "confirm")?;
        app.invoke_dialog_action("Back".into());
        assert_about();
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        app.invoke_update_action("primary".into());
        app.invoke_dialog_action("Install and restart".into());
        pump(&|| exits.get() == 1)?;
        assert_eq!(calls.load(Ordering::SeqCst), 3);
        drop(binding);
        let binding = bind(
            &app,
            &runtime,
            Arc::new(Fixture {
                requests: calls.clone(),
                slow: true,
            }),
        );
        app.invoke_update_action("primary".into());
        app.invoke_update_action("cancel".into());
        pump(&|| !app.get_update_busy())?;
        assert!(app.get_update_status().contains("cancelled"));
        assert_eq!(exits.get(), 1);
        drop(binding);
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
        app.hide()?;
        drop(writer);
        println!(
            "PASS: actual Slint updater check/download/confirmation/cancellation/work guards and independent disabled-feed helper; fixture handoff only; screenshots {}",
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
