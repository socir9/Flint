#[cfg(all(feature = "desktop", feature = "media"))]
mod benchmark;
#[cfg(all(feature = "desktop", feature = "media"))]
mod benchmark_rtc;
#[cfg(feature = "desktop")]
mod desktop;
#[cfg(all(feature = "desktop", target_os = "linux"))]
mod desktop_system;
mod editor;
mod fonts;
#[cfg(feature = "gpu")]
mod gpu_probe;
mod headless;
#[cfg(all(feature = "desktop", feature = "media"))]
mod media_presentation;
#[cfg(all(test, feature = "desktop", feature = "media"))]
mod media_ui_tests;
#[cfg(feature = "desktop")]
mod notifications;
#[cfg(feature = "desktop")]
mod presentation;
#[cfg(feature = "desktop")]
mod ptt_ui;
mod settings;
mod updater;
mod ux_pixels;
mod ux_scenes;

slint::include_modules!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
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
                | "--benchmark"
                | "--gpu-probe"
        )
    });
    // SAFETY: no platform, UI, runtime or worker has been created at this point.
    let _fonts = if needs_fonts {
        Some(unsafe { fonts::prepare_before_threads()? })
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
            "javascript_runtime":false,"optimized":!cfg!(debug_assertions)})
        );
        return Ok(());
    }
    #[cfg(feature = "gpu")]
    if args.first().map(String::as_str) == Some("--gpu-probe") {
        return gpu_probe::run(
            args.get(1).ok_or("--gpu-probe needs a PNG path")?,
            args.get(2).map(String::as_str).unwrap_or("any"),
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
        let _profile = orbitchat::profile::ProfileLock::acquire(&orbitchat::profile::current()?)?;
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
        app.run()?;
        drop(updater);
        drop(tray);
        presentation.runtime.block_on(notifications.shutdown());
        #[cfg(feature = "media")]
        presentation.runtime.block_on(media.shutdown());
        presentation
            .runtime
            .block_on(presentation.application.shutdown());
        Ok(())
    }
    #[cfg(not(feature = "desktop"))]
    {
        let _ = renderer;
        Err("This build supports headless verification only".into())
    }
}
