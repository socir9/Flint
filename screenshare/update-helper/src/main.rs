use orbitchat_update::process;
use orbitchat_update_core::{
    Error, Result, config, download,
    install::PortableTransaction,
    manifest::{Availability, Distribution},
    store::Store,
};
use std::path::Path;
mod progress;

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() {
    if let Err(error) = run(std::env::args().skip(1).collect()).await {
        eprintln!(
            "{}",
            serde_json::json!({"status":"error","code":error.code,"message":error.message})
        );
        std::process::exit(1);
    }
}
fn argument(args: &[String], index: usize) -> Result<&str> {
    args.get(index)
        .map(String::as_str)
        .ok_or_else(|| Error::new("arguments", "Missing native updater argument"))
}
async fn run(mut args: Vec<String>) -> Result<()> {
    let mut show_progress = false;
    let mut controlled_handoff = false;
    let mut await_commit = false;
    loop {
        let flag = match args.last().map(String::as_str) {
            Some("--progress") => &mut show_progress,
            Some("--controlled-handoff") => &mut controlled_handoff,
            Some("--await-commit") => &mut await_commit,
            _ => break,
        };
        if *flag {
            return Err(Error::new("arguments", "Duplicate updater control flag"));
        }
        *flag = true;
        args.pop();
    }
    let progress = progress::Reporter::new(show_progress);
    if args
        .last()
        .is_some_and(|value| value == "--isolated-installer-feed")
    {
        args.pop();
        if !matches!(argument(&args, 0)?, "check" | "download") {
            return Err(Error::new(
                "fixture",
                "Installer fixture transport only applies to check/download diagnostics",
            ));
        }
        orbitchat_update_core::download::enable_installer_fixture_transport()?;
    }
    let action = argument(&args, 0)?;
    if controlled_handoff
        != matches!(
            action,
            "handoff-staged-windows" | "handoff-prepared-windows" | "handoff-prepared-arch"
        )
        || (await_commit && !matches!(action, "apply-windows" | "finish-arch"))
    {
        return Err(Error::new(
            "handoff",
            "Invalid controlled handoff invocation",
        ));
    }
    if action.starts_with("installer-") {
        #[cfg(windows)]
        return orbitchat_update::installer::run(&args);
        #[cfg(not(windows))]
        return Err(Error::new(
            "platform",
            "Windows installer lifecycle is unavailable on this platform",
        ));
    }
    if action == "--build-info" {
        println!(
            "{}",
            serde_json::json!({"name":"OrbitChat native updater","version":env!("CARGO_PKG_VERSION"),"runtime":"Rust","javascript_runtime":false,"installer_lifecycle":cfg!(windows),"source_configured":config::embedded()?.is_some(),"update_profile":config::profile()?.as_str(),"update_trust_identity":config::identity()?,"update_trust_public":config::public()?})
        );
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    if action == "capture-context" {
        if args.len() != 5 {
            return Err(Error::new("context", "Invalid context reader arguments"));
        }
        let pid = argument(&args, 1)?
            .parse()
            .map_err(|_| Error::new("context", "Invalid invoking process"))?;
        let uid = argument(&args, 2)?
            .parse()
            .map_err(|_| Error::new("context", "Invalid invoking user"))?;
        let context = process::read_invoking_context(
            pid,
            uid,
            process::user_profile(argument(&args, 3)?)?,
            Path::new(argument(&args, 4)?),
        )?;
        println!(
            "{}",
            serde_json::to_string(&context)
                .map_err(|_| Error::new("context", "Invalid context output"))?
        );
        return Ok(());
    }
    let Some(trust) = config::embedded()? else {
        println!(
            "{}",
            serde_json::json!({"status":"source-unavailable","message":"No trusted native update source is configured in this build."})
        );
        return Ok(());
    };
    let store_path = Path::new(argument(&args, 1)?);
    match action {
        #[cfg(windows)]
        "metadata-windows" => {
            let path = Path::new(argument(&args, 1)?);
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(90);
            loop {
                match PortableTransaction::reconcile_terminal_metadata(path, &trust) {
                    Ok(true) => {
                        println!("{}", serde_json::json!({"status":"metadata-reconciled"}));
                        return Ok(());
                    }
                    Ok(false) if std::time::Instant::now() < deadline => {
                        std::thread::sleep(std::time::Duration::from_millis(100))
                    }
                    Ok(false) => {
                        return Err(Error::new(
                            "metadata-not-terminal",
                            "Metadata reconciliation timed out waiting for a terminal journal",
                        ));
                    }
                    Err(error) if error.code == "busy" && std::time::Instant::now() < deadline => {
                        std::thread::sleep(std::time::Duration::from_millis(100))
                    }
                    Err(error) => return Err(error),
                }
            }
        }
        "check" | "download" => {
            progress.phase("checking");
            let current: semver::Version = argument(&args, 2)?
                .parse()
                .map_err(|_| Error::new("version", "Invalid installed version"))?;
            let store = Store::open(store_path)?;
            store.cleanup_partial_staging(&trust)?;
            store.raise_floor(&current)?;
            let cancel = tokio_util::sync::CancellationToken::new();
            let release = download::fetch(&trust, &cancel).await?;
            let availability = store.observe(&current, &release)?;
            if action == "download" && availability == Availability::Available {
                let distribution = if cfg!(windows) {
                    Distribution::WindowsZip
                } else {
                    Distribution::LinuxPacman
                };
                let staged = store
                    .download_with_progress(
                        &current,
                        &release,
                        distribution,
                        &trust,
                        &cancel,
                        &|bytes| progress.bytes("downloading", bytes),
                    )
                    .await?;
                progress.phase("verifying");
                // Windows scans the full ZIP inside verify_windows_download,
                // using one pinned handle for inventory and signer checks.
                #[cfg(not(windows))]
                orbitchat_update_core::archive::inspect(
                    staged.open_verified_package()?,
                    distribution,
                )?;
                #[cfg(windows)]
                orbitchat_update_core::authority::verify_windows_download(&staged)?;
                let mut rollback_id = None;
                let mut rollback_error = None;
                if distribution == Distribution::LinuxPacman {
                    let rollback = async {
                        let release = download::fetch_rollback(&trust, &current, &cancel).await?;
                        let rollback = store
                            .download_rollback_with_progress(
                                &current,
                                &release,
                                &trust,
                                &cancel,
                                &|bytes| progress.bytes("rollback", bytes),
                            )
                            .await?;
                        progress.phase("verifying");
                        orbitchat_update_core::archive::inspect(
                            rollback.open_verified_package()?,
                            Distribution::LinuxPacman,
                        )?;
                        Ok::<_, Error>(rollback.id)
                    }
                    .await;
                    match rollback {
                        Ok(id) => rollback_id = Some(id),
                        Err(error) => rollback_error = Some(error.message),
                    }
                }
                println!(
                    "{}",
                    serde_json::json!({"status":"downloaded","stage":staged.id,"version":release.payload().release_version,"rollback":rollback_id,"rollback_error":rollback_error})
                );
            } else {
                println!(
                    "{}",
                    serde_json::json!({"status":match availability{Availability::Available=>"available",Availability::Incompatible=>"incompatible",Availability::UpToDate=>"up-to-date"},"version":release.payload().release_version})
                );
            }
        }
        #[cfg(target_os = "linux")]
        "apply-arch" | "prepare-arch" | "handoff-arch" | "handoff-prepared-arch" => {
            if action == "apply-arch" {
                return Err(Error::new(
                    "startup",
                    "Use the acknowledged independent handoff; completion requires actual application startup",
                ));
            }
            use orbitchat_update_core::pacman::{Manager, Transaction};
            progress.phase("preparing");
            let prepared = action == "handoff-prepared-arch";
            let owner_index = if prepared { 3 } else { 4 };
            let uid = std::env::var("PKEXEC_UID")
                .map_err(|_| Error::new("privilege", "Launch the installed helper through pkexec"))?
                .parse()
                .map_err(|_| Error::new("privilege", "Invalid invoking user"))?;
            let store = Store::open_for_handoff(store_path, uid)?;
            let owner_pid: u32 = argument(&args, owner_index)?
                .parse()
                .map_err(|_| Error::new("process", "Invalid owner PID"))?;
            let profile = process::user_profile(argument(&args, owner_index + 1)?)?;
            let context = process::capture_restart_context(
                owner_pid,
                uid,
                profile,
                store_path
                    .parent()
                    .ok_or_else(|| Error::new("context", "Missing profile directory"))?,
            )?;
            let mut manager = orbitchat_update::arch::Pacman;
            let mut transaction = if prepared {
                let path = Path::new(argument(&args, 2)?);
                if path.parent() != Some(Path::new("/var/lib/orbitchat-native-updates")) {
                    return Err(Error::new(
                        "handoff",
                        "Prepared Arch transaction must use the managed state directory",
                    ));
                }
                let transaction = Transaction::open(path, &trust)?;
                transaction.validate_prepared(&trust, &mut manager)?;
                let previous_context = transaction.restart_context()?;
                if previous_context.uid != uid
                    || previous_context.profile != profile
                    || previous_context.profile_directory != context.profile_directory
                {
                    return Err(Error::new(
                        "handoff",
                        "Prepared Arch transaction belongs to another user/profile",
                    ));
                }
                transaction
            } else {
                let installed = manager.installed()?;
                let candidate = store.staged(
                    argument(&args, 2)?
                        .parse()
                        .map_err(|_| Error::new("stage", "Invalid candidate identifier"))?,
                    &trust,
                    chrono_now(),
                )?;
                let rollback = store.rollback_stage(
                    argument(&args, 3)?
                        .parse()
                        .map_err(|_| Error::new("stage", "Invalid rollback identifier"))?,
                    &trust,
                    chrono_now(),
                    &installed,
                )?;
                Transaction::prepare(
                    &candidate,
                    &rollback,
                    Path::new("/var/lib/orbitchat-native-updates"),
                    &trust,
                    &mut manager,
                )?
            };
            transaction.save_restart_context(&context)?;
            if action == "prepare-arch" {
                println!(
                    "{}",
                    serde_json::json!({"status":"prepared","transaction":transaction.path()})
                );
                return Ok(());
            }
            if action == "handoff-arch" || prepared {
                progress.phase("restarting");
                use std::os::unix::fs::MetadataExt;
                let pid: u32 = argument(&args, owner_index)?
                    .parse()
                    .map_err(|_| Error::new("process", "Owner PID required"))?;
                if std::fs::metadata(format!("/proc/{pid}"))?.uid() != uid {
                    return Err(Error::new(
                        "process",
                        "Owner process does not belong to invoking user",
                    ));
                }
                let (_, gid) = process::authenticated_user(uid, None)?;
                let profile = process::user_profile(argument(&args, owner_index + 1)?)?;
                let restart = process::restart_arguments(&args[owner_index + 2..])?;
                let path = transaction.path().to_path_buf();
                let mut command = std::process::Command::new(std::env::current_exe()?);
                command
                    .arg("finish-arch")
                    .arg(store_path)
                    .arg(&path)
                    .arg(pid.to_string())
                    .arg(uid.to_string())
                    .arg(gid.to_string())
                    .arg(profile)
                    .args(restart);
                if controlled_handoff {
                    command.arg("--await-commit");
                }
                drop(transaction);
                drop(store);
                if controlled_handoff {
                    let committed = process::handoff::coordinate(
                        &mut command,
                        |pid| Transaction::helper_ready_at(&path, pid),
                        |pid| Transaction::open(&path, &trust)?.clear_helper_ready(pid),
                    )?;
                    println!(
                        "{}",
                        serde_json::json!({"status":if committed {"prepared"} else {"handoff-cancelled"},"transaction":path})
                    );
                    return Ok(());
                }
                let mut child = command
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()?;
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(90);
                loop {
                    if Transaction::helper_ready_at(&path, child.id())? {
                        break;
                    }
                    if child.try_wait()?.is_some() {
                        return Err(Error::new(
                            "handoff",
                            "Independent Arch updater exited before acknowledging; OrbitChat remains open",
                        ));
                    }
                    if std::time::Instant::now() >= deadline {
                        return Err(Error::new(
                            "handoff",
                            "Independent Arch updater did not acknowledge; OrbitChat remains open",
                        ));
                    }
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                println!(
                    "{}",
                    serde_json::json!({"status":"prepared","transaction":path})
                );
                return Ok(());
            }
            let phase = transaction.apply(&trust, &mut manager)?;
            println!(
                "{}",
                serde_json::json!({"status":phase,"transaction":transaction.path()})
            );
        }
        #[cfg(target_os = "linux")]
        "finish-arch" => {
            let uid: u32 = argument(&args, 4)?
                .parse()
                .map_err(|_| Error::new("privilege", "Invalid invoking user"))?;
            let gid: u32 = argument(&args, 5)?
                .parse()
                .map_err(|_| Error::new("privilege", "Invalid invoking group"))?;
            if std::env::var("PKEXEC_UID").ok().as_deref() != Some(&uid.to_string()) {
                return Err(Error::new(
                    "privilege",
                    "Independent helper has no authenticated invoking user",
                ));
            }
            process::authenticated_user(uid, Some(gid))?;
            let _store = Store::open_for_handoff(store_path, uid)?;
            let profile = process::user_profile(argument(&args, 6)?)?.to_string();
            use std::os::unix::fs::MetadataExt;
            let pid: u32 = argument(&args, 3)?
                .parse()
                .map_err(|_| Error::new("process", "Invalid owner PID"))?;
            if std::fs::metadata(format!("/proc/{pid}"))?.uid() != uid {
                return Err(Error::new(
                    "process",
                    "Owner process does not belong to authenticated update user",
                ));
            }
            let mut transaction = orbitchat_update_core::pacman::Transaction::open(
                Path::new(argument(&args, 2)?),
                &trust,
            )?;
            let context = transaction.restart_context()?;
            if context.uid != uid
                || context.gid != gid
                || context.profile != profile
                || context.profile_directory
                    != store_path
                        .parent()
                        .ok_or_else(|| Error::new("context", "Missing profile directory"))?
            {
                return Err(Error::new(
                    "context",
                    "Saved user context does not match handoff",
                ));
            }
            if context.owner_pid != pid {
                return Err(Error::new("context", "Saved owner process mismatch"));
            }
            if await_commit {
                transaction.validate_prepared(&trust, &mut orbitchat_update::arch::Pacman)?;
            }
            process::wait_context_owner_ready(&context, || {
                transaction.acknowledge_helper(std::process::id())?;
                if await_commit {
                    process::handoff::await_commit()?;
                }
                Ok(())
            })?;
            let mut manager = orbitchat_update::arch::LifecyclePacman {
                context,
                args: process::restart_arguments(&args[7..])?.to_vec(),
                previous: transaction.previous_version(),
            };
            let phase = match transaction.apply(&trust, &mut manager) {
                Ok(phase) => phase,
                // Time may advance between preflight and owner exit. Recovery
                // revalidates the signed previous package historically and
                // restarts it as the captured account, without weakening apply.
                Err(_) => transaction.recover(&trust, &mut manager)?,
            };
            println!(
                "{}",
                serde_json::json!({"status":phase,"transaction":transaction.path()})
            );
        }
        #[cfg(target_os = "linux")]
        "recover-arch" => {
            let uid: u32 = std::env::var("PKEXEC_UID")
                .map_err(|_| {
                    Error::new(
                        "privilege",
                        "Launch recovery through the installed pkexec helper",
                    )
                })?
                .parse()
                .map_err(|_| Error::new("privilege", "Invalid recovery user"))?;
            let _store = Store::open_for_handoff(store_path, uid)?;
            let (_, gid) = process::authenticated_user(uid, None)?;
            let id: uuid::Uuid = argument(&args, 2)?
                .parse()
                .map_err(|_| Error::new("stage", "Invalid recovery identifier"))?;
            let mut transaction = orbitchat_update_core::pacman::Transaction::open(
                &Path::new("/var/lib/orbitchat-native-updates").join(id.to_string()),
                &trust,
            )?;
            let context = transaction.restart_context()?;
            if context.uid != uid
                || context.gid != gid
                || context.profile != process::user_profile(argument(&args, 3)?)?
                || context.profile_directory
                    != store_path
                        .parent()
                        .ok_or_else(|| Error::new("context", "Missing recovery profile"))?
            {
                return Err(Error::new(
                    "context",
                    "Saved recovery context does not match authenticated user",
                ));
            }
            let mut manager = orbitchat_update::arch::LifecyclePacman {
                context,
                args: process::restart_arguments(&args[4..])?.to_vec(),
                previous: transaction.previous_version(),
            };
            println!(
                "{}",
                serde_json::json!({"status":transaction.recover(&trust,&mut manager)?})
            );
        }
        "recover-staging" => {
            let store = Store::open(store_path)?;
            println!(
                "{}",
                serde_json::to_string(&store.recover_staging(&trust, chrono_now())?)
                    .map_err(|e| Error::new("json", e.to_string()))?
            );
        }
        "prepare-windows"
        | "handoff-windows"
        | "handoff-staged-windows"
        | "handoff-prepared-windows" => {
            progress.phase("preparing");
            let store = Store::open(store_path)?;
            let install = Path::new(argument(&args, 3)?);
            let transaction = if action == "handoff-prepared-windows" {
                let transaction =
                    PortableTransaction::open(Path::new(argument(&args, 2)?), &trust)?;
                if transaction.install_path() != install
                    || transaction.state() != orbitchat_update_core::install::Phase::Prepared
                {
                    return Err(Error::new(
                        "handoff",
                        "Prepared installation no longer matches this application",
                    ));
                }
                transaction
            } else {
                let id = argument(&args, 2)?
                    .parse()
                    .map_err(|_| Error::new("stage", "Invalid stage identifier"))?;
                PortableTransaction::prepare_from_store(&store, id, install, &trust)?
            };
            let transaction_path = transaction.path().to_path_buf();
            let version = transaction.release_version(&trust)?;
            #[cfg(windows)]
            {
                progress.phase("verifying");
                let installed = transaction.install_path();
                let candidate = transaction.path().join("new");
                std::thread::scope(|scope| -> Result<()> {
                    use orbitchat_update_core::authority::verify_windows_package;
                    let old = std::thread::Builder::new()
                        .spawn_scoped(scope, || verify_windows_package(&installed))?;
                    let new = verify_windows_package(&candidate);
                    old.join()
                        .map_err(|_| Error::new("authority", "Installed verifier failed"))??;
                    new
                })?;
                process::package_health(&candidate, &version)?;
            }
            if action != "prepare-windows" {
                #[cfg(windows)]
                {
                    progress.phase("restarting");
                    let helper = transaction.stage_helper()?;
                    let pid = argument(&args, 4)?;
                    let restart_args = process::restart_arguments(&args[5..])?;
                    let mut command = std::process::Command::new(helper);
                    // Start-menu shortcuts use runtime as cwd. Inheriting that
                    // directory pins it on Windows and makes MovingOld fail.
                    command.current_dir(&transaction_path);
                    command.args([
                        "apply-windows",
                        argument(&args, 1)?,
                        transaction
                            .path()
                            .to_str()
                            .ok_or_else(|| Error::new("handoff", "Non-Unicode transaction path"))?,
                        pid,
                        "restart",
                    ]);
                    command.args(restart_args);
                    if controlled_handoff {
                        command.arg("--await-commit");
                    }
                    process::hidden(&mut command);
                    // The independent helper acquires the installation lock before
                    // acknowledging. Never wait while holding its lock ourselves.
                    drop(transaction);
                    process::prevent_stdio_inheritance()?;
                    if controlled_handoff {
                        let committed = process::handoff::coordinate(
                            &mut command,
                            |pid| PortableTransaction::helper_ready_at(&transaction_path, pid),
                            |pid| {
                                PortableTransaction::open(&transaction_path, &trust)?
                                    .clear_helper_ready(pid)
                            },
                        )?;
                        println!(
                            "{}",
                            serde_json::json!({"status":if committed {"prepared"} else {"handoff-cancelled"},"transaction":transaction_path,"version":version})
                        );
                        return Ok(());
                    }
                    let mut child = command
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .spawn()?;
                    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(90);
                    loop {
                        if PortableTransaction::helper_ready_at(&transaction_path, child.id())? {
                            break;
                        }
                        if child.try_wait()?.is_some() {
                            return Err(Error::new(
                                "handoff",
                                "Independent updater exited before acknowledging; OrbitChat remains open",
                            ));
                        }
                        if std::time::Instant::now() >= deadline {
                            return Err(Error::new(
                                "handoff",
                                "Independent updater did not acknowledge; OrbitChat remains open",
                            ));
                        }
                        std::thread::sleep(std::time::Duration::from_millis(50));
                    }
                }
                #[cfg(not(windows))]
                return Err(Error::new("platform", "Windows handoff requires Windows"));
            }
            println!(
                "{}",
                serde_json::json!({"status":"prepared","transaction":transaction_path,"version":version})
            );
        }
        "apply-windows" => {
            #[cfg(not(windows))]
            return Err(Error::new("platform", "Windows handoff requires Windows"));
            #[cfg(windows)]
            {
                let transaction_path = Path::new(argument(&args, 2)?);
                let mut transaction = PortableTransaction::open(transaction_path, &trust)?;
                let pid = argument(&args, 3)?
                    .parse()
                    .map_err(|_| Error::new("process", "Owner PID required"))?;
                process::wait_owner_ready(
                    pid,
                    &process::application_path(&transaction.install_path()),
                    || {
                        transaction.acknowledge_helper(std::process::id())?;
                        if await_commit {
                            process::handoff::await_commit()?;
                        }
                        Ok(())
                    },
                )?;
                let store = Store::open(store_path)?;
                let restart = args.get(4).map(String::as_str) == Some("restart");
                let restart_args = process::restart_arguments(&args[5.min(args.len())..])?;
                let applied = (|| {
                    let version = transaction.release_version(&trust)?;
                    orbitchat_update_core::authority::verify_windows_package(
                        &transaction.path().join("new"),
                    )?;
                    let identity =
                        process::package_health(&transaction.path().join("new"), &version)?;
                    transaction.apply(&trust, &store, |root| {
                        if !restart {
                            return Err(Error::new(
                                "startup",
                                "A real application restart is required to complete installation",
                            ));
                        }
                        process::start_and_confirm(
                            transaction_path,
                            root,
                            restart_args,
                            &version,
                            &identity,
                        )
                    })
                })();
                let phase = match applied {
                    Ok(phase) => phase,
                    Err(error) => {
                        transaction.record_failure(&error)?;
                        transaction.recover()?
                    }
                };
                // A failed candidate is stopped before rollback. Restart the
                // verified old package only after restoring its complete tree.
                if restart && phase == orbitchat_update_core::install::Phase::RolledBack {
                    let mut command = std::process::Command::new(
                        process::application_path(&transaction.install_path()),
                    );
                    let mut old_args = restart_args.to_vec();
                    if matches!(
                        config::profile()?,
                        config::Profile::Fixture | config::Profile::PrivateSelfSigned
                    ) && old_args.first().map(String::as_str) == Some("--fixture-update")
                    {
                        old_args[0] = "--fixture-recovered".into();
                    }
                    command.args(old_args);
                    process::hidden(&mut command);
                    command
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .spawn()?;
                }
                println!(
                    "{}",
                    serde_json::json!({"status":if phase==orbitchat_update_core::install::Phase::Complete{"installed"}else{"rolled-back"}})
                );
            }
        }
        "recover-windows" => {
            let mut transaction =
                PortableTransaction::open(Path::new(argument(&args, 2)?), &trust)?;
            println!("{}", serde_json::json!({"status":transaction.recover()?}));
        }
        "recover-windows-auto" => {
            println!(
                "{}",
                serde_json::json!({"recovered":PortableTransaction::recover_for_install(Path::new(argument(&args,2)?),&trust)?})
            );
        }
        #[cfg(windows)]
        "handoff-recovery-windows" => {
            let install = Path::new(argument(&args, 2)?);
            let Some(path) = PortableTransaction::interrupted_for_install(install, &trust)? else {
                println!("{}", serde_json::json!({"status":"no-recovery"}));
                return Ok(());
            };
            let transaction = PortableTransaction::open(&path, &trust)?;
            orbitchat_update_core::authority::verify_windows_package(install)?;
            let helper = transaction.stage_recovery_helper()?;
            let restart_args = process::restart_arguments(&args[4..])?;
            let mut command = std::process::Command::new(helper);
            command
                .current_dir(&path)
                .arg("recover-owner-windows")
                .arg(store_path)
                .arg(&path)
                .arg(argument(&args, 3)?)
                .args(restart_args);
            process::hidden(&mut command);
            drop(transaction);
            process::prevent_stdio_inheritance()?;
            let mut child = command
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()?;
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(90);
            loop {
                if PortableTransaction::helper_ready_at(&path, child.id())? {
                    break;
                }
                if child.try_wait()?.is_some() {
                    return Err(Error::new(
                        "recovery",
                        "Independent recovery helper exited before acknowledging",
                    ));
                }
                if std::time::Instant::now() >= deadline {
                    return Err(Error::new(
                        "recovery",
                        "Independent recovery helper did not acknowledge",
                    ));
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            println!(
                "{}",
                serde_json::json!({"status":"recovery-prepared","transaction":path})
            );
        }
        #[cfg(windows)]
        "recover-owner-windows" => {
            let mut transaction =
                PortableTransaction::open(Path::new(argument(&args, 2)?), &trust)?;
            let pid = argument(&args, 3)?
                .parse()
                .map_err(|_| Error::new("recovery", "Invalid owner PID"))?;
            process::wait_owner_ready(
                pid,
                &process::application_path(&transaction.install_path()),
                || transaction.acknowledge_helper(std::process::id()),
            )?;
            transaction.recover()?;
            orbitchat_update_core::authority::verify_windows_package(&transaction.install_path())?;
            let mut restart = process::restart_arguments(&args[4..])?.to_vec();
            if matches!(
                config::profile()?,
                config::Profile::Fixture | config::Profile::PrivateSelfSigned
            ) && restart.first().map(String::as_str) == Some("--fixture-update")
            {
                restart[0] = "--fixture-recovered".into();
            }
            let mut command =
                std::process::Command::new(process::application_path(&transaction.install_path()));
            process::hidden(&mut command);
            command
                .args(restart)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()?;
        }
        _ => return Err(Error::new("arguments", "Unknown native updater command")),
    }
    Ok(())
}
fn chrono_now() -> chrono::DateTime<chrono::Utc> {
    chrono::Utc::now()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn staged_windows_handoff_requires_the_explicit_restart_channel() {
        let action = "handoff-staged-windows";
        for args in [
            vec![action],
            vec![action, "--await-commit"],
            vec![action, "--controlled-handoff", "--await-commit"],
        ] {
            let error = run(args.into_iter().map(String::from).collect())
                .await
                .unwrap_err();
            assert_eq!(error.code, "handoff");
        }
    }
}
