#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(all(feature = "desktop", feature = "media"))]
mod benchmark;
#[cfg(all(feature = "desktop", feature = "media"))]
mod benchmark_rtc;
#[cfg(all(test, feature = "desktop"))]
mod composer_ui_tests;
#[cfg(feature = "desktop")]
mod desktop;
#[cfg(all(feature = "desktop", target_os = "linux"))]
mod desktop_system;
mod editor;
mod emoji_catalog;
mod fonts;
#[cfg(feature = "gpu")]
mod gpu_probe;
mod headless;
#[cfg(all(feature = "desktop", feature = "media"))]
mod media_assets;
#[cfg(all(feature = "desktop", feature = "media"))]
mod media_presentation;
#[cfg(all(test, feature = "desktop", feature = "media"))]
mod media_ui_tests;
#[cfg(test)]
mod message_actions_ui_tests;
#[cfg(all(test, feature = "desktop"))]
mod navigation_layout_ui_tests;
#[cfg(feature = "desktop")]
mod notifications;
#[cfg(feature = "desktop")]
mod presentation;
#[cfg(feature = "desktop")]
mod ptt_ui;
#[cfg(all(feature = "desktop", feature = "media"))]
mod ringtone;
mod settings;
mod updater;
mod ux_pixels;
mod ux_scenes;

slint::include_modules!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let result = run();
    if result.is_err() {
        orbitchat::diagnostics::record("application_error", &[]);
    }
    result
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let startup = if args.first().map(String::as_str) == Some("--update-startup") {
        if args.len() < 3 {
            return Err("Missing transaction startup challenge".into());
        }
        let path = std::path::PathBuf::from(&args[1]);
        let nonce: uuid::Uuid = args[2].parse()?;
        args.drain(..3);
        Some((path, nonce))
    } else {
        None
    };
    let pipe_nonce = if args.first().map(String::as_str) == Some("--update-ready") {
        if args.len() < 2 {
            return Err("Missing startup challenge".into());
        }
        let nonce: uuid::Uuid = args[1].parse()?;
        args.drain(..2);
        Some(nonce)
    } else {
        None
    };
    #[cfg(not(feature = "desktop"))]
    if startup.is_some() || pipe_nonce.is_some() {
        return Err("Updater startup requires a desktop build".into());
    }
    let needs_fonts = args.first().is_none_or(|arg| {
        matches!(
            arg.as_str(),
            "--renderer"
                | "--snapshot"
                | "--verify-ui"
                | "--verify-ux"
                | "--verify-ptt"
                | "--verify-live-ui"
                | "--verify-fonts"
                | "--verify-tray"
                | "--verify-tray-system"
                | "--verify-notifications"
                | "--verify-updater"
                | "--fixture-update"
                | "--fixture-recovered"
                | "--benchmark"
                | "--gpu-probe"
        )
    });
    // SAFETY: no platform, UI, runtime or worker has been created at this point.
    let _fonts = if needs_fonts {
        let color_glyphs = cfg!(feature = "gpu")
            && (args.is_empty()
                || args.first().is_some_and(|arg| arg == "--gpu-probe")
                || args.windows(2).any(|pair| pair == ["--renderer", "gpu"]));
        Some(unsafe { fonts::prepare_before_threads(color_glyphs)? })
    } else {
        None
    };
    #[cfg(all(feature = "desktop", feature = "media"))]
    if args.first().map(String::as_str) == Some("--benchmark") {
        return benchmark::run(
            std::path::Path::new(
                args.get(1)
                    .ok_or("Owned benchmark configuration required")?,
            ),
            args.get(2).ok_or("Benchmark scenario required")?,
            args.get(3).ok_or("Benchmark duration required")?.parse()?,
        );
    }
    #[cfg(all(feature = "desktop", feature = "media"))]
    if args.first().map(String::as_str) == Some("--benchmark-peer") {
        return benchmark_rtc::peer(std::path::Path::new(
            args.get(1).ok_or("Owned peer configuration required")?,
        ));
    }
    #[cfg(feature = "desktop")]
    if args.first().map(String::as_str) == Some("--verify-live-ui") {
        return headless::verify_live(std::path::Path::new(
            args.get(1).ok_or("Owned test configuration required")?,
        ));
    }
    if args.first().map(String::as_str) == Some("--verify-api") {
        let config = args
            .get(1)
            .ok_or("--verify-api requires owned backend configuration")?
            .clone();
        // The debug SDK's nested RTC polling exhausts the Windows executable's
        // 1 MiB main stack. Give this owned synthetic acceptance task an explicit
        // bounded stack, without altering the shipped UI/worker configuration.
        return std::thread::Builder::new()
            .name("native-api-verification".into())
            .stack_size(8 * 1024 * 1024)
            .spawn(move || -> Result<(), String> {
                tokio::runtime::Runtime::new()
                    .map_err(|error| error.to_string())?
                    .block_on(orbitchat::verification::real_api(std::path::Path::new(
                        &config,
                    )))
                    .map_err(|error| error.to_string())
            })?
            .join()
            .map_err(|_| "Native API verification thread panicked")?
            .map_err(Into::into);
    }
    #[cfg(feature = "media")]
    if args.first().map(String::as_str) == Some("--verify-media") {
        return orbitchat::media::pipeline::verify_synthetic().map_err(Into::into);
    }
    if args.first().map(String::as_str) == Some("--build-info") {
        println!(
            "{}",
            serde_json::json!({"name":"OrbitChat","version":env!("CARGO_PKG_VERSION"),
            "platform":std::env::consts::OS,"architecture":std::env::consts::ARCH,"ui":"Slint 1.18.1",
            "runtime":"Rust","gpu_compiled":cfg!(feature="gpu"),"software_compiled":true,
            "stage":"native Rust client","api":"reqwest + rustls","realtime":"tokio WebSocket v1",
            "media_compiled":cfg!(feature="media"),"media":"LiveKit Rust + libwebrtc; GStreamer native pipelines",
            "javascript_runtime":false,"optimized":!cfg!(debug_assertions),
            "update_profile":orbitchat_update_core::config::profile()?.as_str(),
            "update_trust_identity":orbitchat_update_core::config::identity()?,"update_trust_public":orbitchat_update_core::config::public()?})
        );
        return Ok(());
    }
    #[cfg(feature = "gpu")]
    if args.first().map(String::as_str) == Some("--gpu-probe") {
        return gpu_probe::run(
            args.get(1).ok_or("--gpu-probe needs a PNG path")?,
            args.get(2).map(String::as_str).unwrap_or("any"),
            args.get(3).map(String::as_str).unwrap_or("chat"),
        );
    }
    if args.first().map(String::as_str) == Some("--verify-ui") {
        return headless::verify();
    }
    #[cfg(feature = "desktop")]
    if args.first().map(String::as_str) == Some("--verify-tray") {
        return desktop::verify();
    }
    #[cfg(all(feature = "desktop", target_os = "linux"))]
    if args.first().map(String::as_str) == Some("--verify-tray-system") {
        return desktop_system::verify();
    }
    #[cfg(feature = "desktop")]
    if args.first().map(String::as_str) == Some("--verify-notifications") {
        return notifications::verify();
    }
    #[cfg(feature = "desktop")]
    if matches!(
        args.first().map(String::as_str),
        Some("--fixture-update" | "--fixture-recovered")
    ) {
        if args.len() != 2 {
            return Err("One owned fixture configuration is required".into());
        }
        return updater::fixture_lifecycle(
            std::path::Path::new(&args[1]),
            startup,
            pipe_nonce,
            args[0] == "--fixture-recovered",
        );
    }
    #[cfg(feature = "desktop")]
    if args.first().map(String::as_str) == Some("--verify-updater") {
        return updater::verify();
    }
    #[cfg(all(feature = "desktop", target_os = "linux"))]
    if args.first().map(String::as_str) == Some("--verify-notifications-system") {
        return notifications::verify_system();
    }
    if args.first().map(String::as_str) == Some("--verify-ux") {
        return headless::verify_ux();
    }
    if args.first().map(String::as_str) == Some("--verify-avatar-pixels") {
        return ux_pixels::check_png(args.get(1).ok_or("Avatar PNG path required")?);
    }
    if args.first().map(String::as_str) == Some("--verify-fonts") {
        return headless::verify_fonts();
    }
    #[cfg(feature = "desktop")]
    #[cfg(feature = "desktop")]
    if args.first().map(String::as_str) == Some("--verify-ptt") {
        return headless::verify_ptt();
    }
    if args.first().map(String::as_str) == Some("--snapshot") {
        let output = args.get(1).ok_or("--snapshot requires a PNG path")?;
        let width: u32 = args.get(2).map(String::as_str).unwrap_or("1280").parse()?;
        let height: u32 = args.get(3).map(String::as_str).unwrap_or("800").parse()?;
        let scene = args.get(4).map(String::as_str).unwrap_or("chat");
        let scale: f32 = args.get(5).map(String::as_str).unwrap_or("1").parse()?;
        return headless::snapshot(output, width, height, scene, scale);
    }
    let renderer = match args.as_slice() {
        [] => if cfg!(feature = "gpu") { "femtovg-wgpu" } else { "software" },
        [option, value] if option == "--renderer" && value == "software" => "software",
        [option, value] if option == "--renderer" && value == "gpu" && cfg!(feature="gpu") => "femtovg-wgpu",
        _ => return Err("Use --renderer gpu|software, --build-info, --verify-ui, or --snapshot FILE WIDTH HEIGHT SCENE".into()),
    };
    #[cfg(feature = "desktop")]
    {
        let profile_directory = orbitchat::profile::current()?;
        let profile = orbitchat::profile::ProfileLock::acquire(&profile_directory)?;
        if orbitchat::diagnostics::initialize(&profile_directory).is_ok() {
            orbitchat::diagnostics::install_panic_hook();
            orbitchat::diagnostics::record("application_start", &[]);
        }
        #[cfg(windows)]
        if startup.is_none() && pipe_nonce.is_none() {
            let exe = std::env::current_exe()?;
            let store = orbitchat::preferences::Preferences::path()?
                .parent()
                .ok_or("Missing update store")?
                .join("updates");
            if updater::recover_before_startup(
                exe.parent().ok_or("Missing installation")?,
                &store,
                args.iter().map(std::ffi::OsString::from).collect(),
            )? {
                return Ok(());
            }
        }
        slint::BackendSelector::new()
            .backend_name("winit".into())
            .renderer_name(renderer.into())
            .select()?;
        use slint::ComponentHandle;
        let app = OrbitChat::new()?;
        let _settings = settings::bind(&app)?;
        ptt_ui::bind(&app);
        let presentation = presentation::start(&app)?;
        let updater = updater::bind_native(&app, &presentation.runtime)?;
        #[cfg(feature = "media")]
        let media = media_presentation::MediaPresentation::bind(
            &app,
            presentation.application.api.clone(),
            presentation.application.commands.clone(),
            &presentation.runtime,
        );
        let tray = desktop::bind(
            &app,
            true,
            std::rc::Rc::new(|| {
                let _ = slint::quit_event_loop();
            }),
        )?;
        let notifications = notifications::Notifications::start(
            &app,
            presentation.application.api.clone(),
            presentation.application.commands.clone(),
            &presentation.runtime,
        )?;
        app.show()?;
        let startup_error = std::rc::Rc::new(std::cell::RefCell::new(None));
        if startup.is_some() || pipe_nonce.is_some() {
            let identity = orbitchat_update_core::config::identity()?;
            let error = startup_error.clone();
            // Readiness happens in the actual event loop, after show/profile and
            // application initialization, never in a detached --build-info probe.
            slint::Timer::single_shot(std::time::Duration::ZERO, move || {
                if let Some((path, nonce)) = startup
                    && let Err(failure) =
                        orbitchat_update_core::install::PortableTransaction::acknowledge_startup(
                            &path,
                            nonce,
                            env!("CARGO_PKG_VERSION"),
                            &identity,
                        )
                {
                    *error.borrow_mut() = Some(failure);
                    let _ = slint::quit_event_loop();
                    return;
                }
                if let Some(nonce) = pipe_nonce {
                    println!(
                        "{}",
                        serde_json::json!({"schema":1,"nonce":nonce,"pid":std::process::id(),"version":env!("CARGO_PKG_VERSION"),"update_trust_identity":identity,"user_profile":std::env::var("ORBITCHAT_PROFILE").unwrap_or_else(|_|"default".into()),"profile_directory":profile_directory})
                    );
                }
            });
        }
        let loop_result = slint::run_event_loop();
        orbitchat::diagnostics::record(
            "event_loop_return",
            &[(
                "failed",
                orbitchat::diagnostics::Value::Bool(loop_result.is_err()),
            )],
        );
        loop_result?;
        let restart = updater.restart_requested();
        drop(updater);
        drop(tray);
        presentation.runtime.block_on(notifications.shutdown());
        #[cfg(feature = "media")]
        presentation.runtime.block_on(media.shutdown());
        presentation
            .runtime
            .block_on(presentation.application.shutdown());
        drop(profile);
        if let Some(error) = startup_error.borrow_mut().take() {
            return Err(error.into());
        }
        let _ = restart;
        Ok(())
    }
    #[cfg(not(feature = "desktop"))]
    {
        let _ = renderer;
        Err("This build supports headless verification only".into())
    }
}
