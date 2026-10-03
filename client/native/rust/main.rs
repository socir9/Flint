#[cfg(feature = "gpu")]
mod gpu_probe;
mod headless;
mod settings;

slint::include_modules!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--build-info") {
        println!(
            "{}",
            serde_json::json!({"name":"OrbitChat","version":env!("CARGO_PKG_VERSION"),
            "platform":std::env::consts::OS,"architecture":std::env::consts::ARCH,"ui":"Slint 1.18.1",
            "runtime":"Rust","gpu_compiled":cfg!(feature="gpu"),"software_compiled":true,
            "stage":"native migration checkpoint","auth_realtime_media":"not yet migrated"})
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
    if args.first().map(String::as_str) == Some("--snapshot") {
        let output = args.get(1).ok_or("--snapshot requires a PNG path")?;
        let width: u32 = args.get(2).map(String::as_str).unwrap_or("1280").parse()?;
        let height: u32 = args.get(3).map(String::as_str).unwrap_or("800").parse()?;
        let scene = args.get(4).map(String::as_str).unwrap_or("chat");
        return headless::snapshot(output, width, height, scene);
    }
    let renderer = match args.as_slice() {
        [] => if cfg!(feature = "gpu") { "femtovg-wgpu" } else { "software" },
        [option, value] if option == "--renderer" && value == "software" => "software",
        [option, value] if option == "--renderer" && value == "gpu" && cfg!(feature="gpu") => "femtovg-wgpu",
        _ => return Err("Use --renderer gpu|software, --build-info, --verify-ui, or --snapshot FILE WIDTH HEIGHT SCENE".into()),
    };
    #[cfg(feature = "desktop")]
    {
        slint::BackendSelector::new()
            .backend_name("winit".into())
            .renderer_name(renderer.into())
            .select()?;
        use slint::ComponentHandle;
        let app = OrbitChat::new()?;
        let _settings = settings::bind(&app)?;
        app.run()?;
        Ok(())
    }
    #[cfg(not(feature = "desktop"))]
    {
        let _ = renderer;
        Err("This build supports headless verification only".into())
    }
}
