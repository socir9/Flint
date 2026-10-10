//! Compatibility protocols used by the already installed, signed updater.
use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, WindowAdapter,
    },
    ComponentHandle,
};
use std::rc::Rc;
struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
pub fn run_probe(args: &[String]) -> Result<bool, Box<dyn std::error::Error>> {
    if args.iter().any(|arg| arg == "--build-info") {
        println!(
            "{}",
            serde_json::json!({"name":"OrbitChat","product":"ScreenShare","version":env!("CARGO_PKG_VERSION"),"runtime":"Rust","javascript_runtime":false,"source_configured":orbitchat_update_core::config::embedded()?.is_some(),"update_profile":orbitchat_update_core::config::profile()?.as_str(),"update_trust_identity":orbitchat_update_core::config::identity()?,"update_trust_public":orbitchat_update_core::config::public()?})
        );
        return Ok(true);
    }
    if args.iter().any(|arg| arg == "--verify-ui") {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone())))?;
        let app = crate::AppWindow::new()?;
        app.set_login_visible(true);
        window.set_size(slint::LogicalSize::new(960.0, 740.0));
        app.show()?;
        let mut pixels = vec![slint::Rgb8Pixel::default(); 960 * 740];
        let mut rendered = false;
        window.draw_if_needed(|renderer| {
            renderer.render(&mut pixels, 960);
            rendered = true;
        });
        if !rendered || pixels.iter().all(|p| p.r == 0 && p.g == 0 && p.b == 0) {
            return Err("Headless UI did not render.".into());
        }
        println!(
            "{}",
            serde_json::json!({"result":"PASS","renderer":"headless-software","product":"ScreenShare","version":env!("CARGO_PKG_VERSION"),"pixels":pixels.len()})
        );
        return Ok(true);
    }
    if args.iter().any(|arg| arg == "--verify-media") {
        // Decode a bundled synthetic asset only; do not enumerate or open host media.
        let mut sample = tempfile::Builder::new().suffix(".mp3").tempfile()?;
        use std::io::Write;
        sample.write_all(include_bytes!("../ring.mp3"))?;
        let status = crate::process::command("ffmpeg")
            .args(["-nostdin", "-hide_banner", "-loglevel", "error", "-i"])
            .arg(sample.path())
            .args(["-f", "null", "-"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()?;
        if !status.success() {
            return Err("Bundled media could not be decoded.".into());
        }
        println!(
            "{}",
            serde_json::json!({"result":"PASS","fixture":"bundled-audio-decode","host_devices":false})
        );
        return Ok(true);
    }
    #[cfg(windows)]
    {
        let exe = std::env::current_exe()?;
        if exe.file_name().is_some_and(|name| {
            name.to_string_lossy()
                .eq_ignore_ascii_case("ScreenShare.exe")
        }) {
            let directory = exe.parent().ok_or("Application directory missing.")?;
            let compatible = directory.join("orbitchat.exe");
            if compatible.is_file() && directory.join("native-install.json").is_file() {
                orbitchat_update_core::authority::verify_windows_package(directory)?;
                // The independent helper binds the running PID to this legacy entrypoint.
                crate::process::command("orbitchat")
                    .args(&args[1..])
                    .spawn()?;
                return Ok(true);
            }
        }
    }
    Ok(false)
}
