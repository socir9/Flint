#[cfg(windows)]
use orbitchat_update::process;
use orbitchat_update_core::{
    Error, Result, config, download,
    install::PortableTransaction,
    manifest::{Availability, Distribution},
    store::Store,
};
use std::path::Path;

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
async fn run(args: Vec<String>) -> Result<()> {
    let action = argument(&args, 0)?;
    if action == "--build-info" {
        println!(
            "{}",
            serde_json::json!({"name":"OrbitChat native updater","runtime":"Rust","javascript_runtime":false,"source_configured":config::embedded()?.is_some()})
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
        "check" | "download" => {
            let current: semver::Version = argument(&args, 2)?
                .parse()
                .map_err(|_| Error::new("version", "Invalid installed version"))?;
            let store = Store::open(store_path)?;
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
                    .download(&current, &release, distribution, &trust, &cancel)
                    .await?;
                orbitchat_update_core::archive::inspect(
                    staged.open_verified_package()?,
                    distribution,
                )?;
                let mut rollback_id = None;
                let mut rollback_error = None;
                if distribution == Distribution::LinuxPacman {
                    let rollback = async {
                        let release = download::fetch_rollback(&trust, &current, &cancel).await?;
                        let rollback = store
                            .download_rollback(&current, &release, &trust, &cancel)
                            .await?;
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
        "apply-arch" => {
            use orbitchat_update_core::pacman::{Manager, Transaction};
            let uid = std::env::var("PKEXEC_UID")
                .map_err(|_| Error::new("privilege", "Launch the installed helper through pkexec"))?
                .parse()
                .map_err(|_| Error::new("privilege", "Invalid invoking user"))?;
            let store = Store::open_for_handoff(store_path, uid)?;
            let mut manager = orbitchat_update::arch::Pacman;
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
            let mut transaction = Transaction::prepare(
                &candidate,
                &rollback,
                Path::new("/var/lib/orbitchat-native-updates"),
                &trust,
                &mut manager,
            )?;
            let phase = transaction.apply(&trust, &mut manager)?;
            println!(
                "{}",
                serde_json::json!({"status":phase,"transaction":transaction.path()})
            );
        }
        #[cfg(target_os = "linux")]
        "recover-arch" => {
            let id: uuid::Uuid = argument(&args, 2)?
                .parse()
                .map_err(|_| Error::new("stage", "Invalid recovery identifier"))?;
            let mut transaction = orbitchat_update_core::pacman::Transaction::open(
                &Path::new("/var/lib/orbitchat-native-updates").join(id.to_string()),
                &trust,
            )?;
            println!(
                "{}",
                serde_json::json!({"status":transaction.recover(&trust,&mut orbitchat_update::arch::Pacman)?})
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
        "prepare-windows" | "handoff-windows" => {
            let store = Store::open(store_path)?;
            let id = argument(&args, 2)?
                .parse()
                .map_err(|_| Error::new("stage", "Invalid stage identifier"))?;
            let staged = store.staged(id, &trust, chrono_now())?;
            let transaction =
                PortableTransaction::prepare(&staged, Path::new(argument(&args, 3)?), &trust)?;
            if action == "handoff-windows" {
                #[cfg(windows)]
                {
                    let helper = transaction.stage_helper()?;
                    let pid = argument(&args, 4)?;
                    let restart_args = process::restart_arguments(&args[5..])?;
                    let mut command = std::process::Command::new(helper);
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
                    process::hidden(&mut command);
                    let mut child = command
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .spawn()?;
                    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(90);
                    loop {
                        if transaction.helper_ready(child.id())? {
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
                serde_json::json!({"status":"prepared","transaction":transaction.path()})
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
                    &transaction.install_path().join("orbitchat.exe"),
                    || transaction.acknowledge_helper(std::process::id()),
                )?;
                let store = Store::open(store_path)?;
                let version = transaction.release_version(&trust)?;
                let phase = transaction.apply(&trust, &store, |root| {
                    process::health(&root.join("orbitchat.exe"), &version)
                })?;
                if args.get(4).map(String::as_str) == Some("restart") {
                    let mut command = std::process::Command::new(
                        transaction.install_path().join("orbitchat.exe"),
                    );
                    command.args(process::restart_arguments(&args[5..])?);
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
        _ => return Err(Error::new("arguments", "Unknown native updater command")),
    }
    Ok(())
}
fn chrono_now() -> chrono::DateTime<chrono::Utc> {
    chrono::Utc::now()
}
