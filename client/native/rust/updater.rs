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
        Install { stage: Uuid, rollback: Option<Uuid> },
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
    }
    impl Runner for NativeRunner {
        fn run(&self, request: Request, cancel: CancellationToken) -> Pending {
            let helper = self.helper.clone();
            let store = self.store.clone();
            let install = self.install.clone();
            let pid = self.pid;
            let restart_args = self.restart_args.clone();
            Box::pin(async move {
                let installing = matches!(request, Request::Install { .. });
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
                                .arg("apply-arch")
                                .arg(&store)
                                .arg(stage.to_string())
                                .arg(
                                    rollback
                                        .ok_or("A verified rollback package is required.")?
                                        .to_string(),
                                );
                        }
                    }
                }
                #[cfg(windows)]
                command.creation_flags(0x08000000);
                command
                    .stdin(std::process::Stdio::null())
                    .kill_on_drop(!installing)
                    .env("DISABLE_TELEMETRY", "1");
                // Cancelling a download kills only our helper and leaves recoverable
                // staging. An elevated package transaction survives UI shutdown.
                let result = tokio::select! {biased;_=cancel.cancelled()=>return Err("Update cancelled. Partial staging is retained safely.".into()),result=tokio::time::timeout(Duration::from_secs(20*60),command.output())=>result.map_err(|_|"Update operation timed out; installation recovery data was retained.")?.map_err(|e|format!("Native updater could not start: {e}"))?};
                if result.stdout.len() > 65536 || result.stderr.len() > 65536 {
                    return Err("Unexpected updater output.".into());
                }
                if !result.status.success() {
                    let error: serde_json::Value =
                        serde_json::from_slice(&result.stderr).unwrap_or_default();
                    return Err(error["message"].as_str().unwrap_or("Native update failed. Existing files and recovery evidence were retained.").into());
                }
                serde_json::from_slice(&result.stdout)
                    .map_err(|_| "Invalid native updater response.".into())
            })
        }
    }
    fn ready_to_restart(app: &OrbitChat) -> bool {
        !app.get_busy()
            && !app.get_dialog_busy()
            && !app.get_recording()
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
                _=>return,
            };
            let installing=matches!(request,Request::Install{..});
            if installing {app.invoke_preference_command("About OrbitChat".into());}
            *current=State::Busy;drop(current);
            present(&app,match request{Request::Check=>"Checking signed update metadata…",Request::Download=>"Downloading and verifying native packages…",Request::Install{..}=>"Preparing verified installation…"},"Please wait",true,!installing);
            let token=lifetime.child_token();*active.lock().unwrap()=Some(token.clone());
            let future=runner.run(request,token);let weak=app.as_weak();let state=state.clone();let active=active.clone();
            handle.spawn(async move{
                let result=future.await;
                let _=weak.upgrade_in_event_loop(move|app|{
                    *active.lock().unwrap()=None;let mut state=state.lock().unwrap();
                    let mut restart=false;
                    match result {
                        Ok(reply)=>match reply.status.as_str(){
                            "available"=>{*state=State::Available;present(&app,&format!("Verified native update {} is available.",reply.version.unwrap_or_default()),"Download",false,false);}
                            "downloaded"=>{
                                if let Some(stage)=reply.stage {
                                    if cfg!(target_os="linux") && reply.rollback.is_none(){*state=State::Available;present(&app,&format!("Package verified. Installation needs a signed rollback package. {}",reply.rollback_error.unwrap_or_default()),"Retry download",false,false);}
                                    else{*state=State::Ready{stage,rollback:reply.rollback};present(&app,"Native package verified and ready. Installation requires confirmation.","Install…",false,false);}
                                }else{*state=State::Idle;present(&app,"Updater returned no verified package.","Check again",false,false);}
                            }
                            "prepared"|"complete"|"installed"=>{*state=State::Idle;present(&app,"Verified update prepared. Restart OrbitChat to continue.","Check again",false,false);restart=installing&&ready_to_restart(&app);}
                            "rolled-back"=>{*state=State::Idle;present(&app,"Update startup failed. The previous version was restored.","Check again",false,false);}
                            "source-unavailable"=>{*state=State::Idle;present(&app,"No trusted native update source is configured in this build.","Check again",false,false);}
                            "up-to-date"=>{*state=State::Idle;present(&app,"OrbitChat is up to date.","Check again",false,false);}
                            "incompatible"=>{*state=State::Idle;present(&app,"This update cannot upgrade the installed version.","Check again",false,false);}
                            _=>{*state=State::Idle;present(&app,"Unsupported updater response.","Check again",false,false);}
                        },
                        Err(error)=>{*state=State::Idle;present(&app,&error,"Retry",false,false);}
                    }
                    drop(state);if restart{app.invoke_update_exit();}
                });
            });
        });
        Binding { cancel }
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
        let restart_args: Vec<_> = std::env::args_os().skip(1).collect();
        #[cfg(target_os = "linux")]
        let (restart_path, restart_options, weak) = (exe, restart_args.clone(), app.as_weak());
        app.on_update_exit(move || {
            #[cfg(target_os = "linux")]
            if let Err(error) = std::process::Command::new(&restart_path)
                    .args(&restart_options)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn() {
                if let Some(app)=weak.upgrade(){app.set_update_status(format!("Update installed, but restart failed: {error}. The current window remains open.").into());}
                return;
            }
            let _ = slint::quit_event_loop();
        });
        Ok(bind(
            app,
            runtime,
            Arc::new(NativeRunner {
                helper,
                store,
                install,
                pid: std::process::id(),
                restart_args,
            }),
        ))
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
        let binding = bind(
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
        app.set_draft("Keep this draft".into());
        app.invoke_update_action("primary".into());
        assert_eq!(app.get_dialog_kind(), "about");
        assert_eq!(app.get_draft(), "Keep this draft");
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        app.set_draft("".into());
        app.set_busy(true);
        app.invoke_update_action("primary".into());
        assert_eq!(app.get_dialog_kind(), "about");
        app.set_busy(false);
        app.set_recording(true);
        app.invoke_update_action("primary".into());
        assert_eq!(app.get_dialog_kind(), "about");
        app.set_recording(false);
        app.invoke_update_action("primary".into());
        assert_eq!(app.get_dialog_kind(), "update-confirm");
        assert_eq!(exits.get(), 0);
        crate::headless::capture_window_views(&window, &output, "confirm")?;
        app.invoke_dialog_action("Back".into());
        assert_eq!(app.get_dialog_kind(), "about");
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
pub use controller::verify;
