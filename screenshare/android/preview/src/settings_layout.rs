//! Render the real desktop/Android UI with owned data and no host devices.
use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, WindowAdapter,
    },
    ComponentHandle,
};
use std::{path::Path, rc::Rc};
use flint_mobile_layout_check::ui::*;
struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
fn draw(
    window: &MinimalSoftwareWindow,
    width: usize,
    height: usize,
    out: &Path,
    name: &str,
) -> Vec<slint::Rgb8Pixel> {
    let mut pixels = vec![slint::Rgb8Pixel::default(); width * height];
    window.window().request_redraw();
    window.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, width);
    });
    let mut data = format!("P6\n{width} {height}\n255\n").into_bytes();
    for pixel in &pixels {
        data.extend_from_slice(&[pixel.r, pixel.g, pixel.b]);
    }
    std::fs::write(out.join(format!("{name}.ppm")), data).unwrap();
    pixels
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let desktop = env!("FLINT_LAYOUT_PLATFORM") == "desktop";
    let out = std::path::PathBuf::from(std::env::var("FLINT_PREVIEW_ARTIFACTS")?);
    std::fs::create_dir_all(&out)?;
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone())))?;
    let app = AppWindow::new()?;
    app.set_login_visible(false);
    app.show()?;
    let sizes: &[(usize, usize)] = if desktop {
        &[(1600, 1000), (1100, 740), (720, 560)]
    } else {
        &[(360, 780), (390, 844), (844, 390), (800, 1200)]
    };
    let mut failures = Vec::new();
    for &(w, h) in sizes {
        window.set_size(slint::LogicalSize::new(w as f32, h as f32));
        app.set_page(2);
        app.set_settings_scroll_position(0.0);
        let top = draw(&window, w, h, &out, &format!("settings-{w}-{h}-top"));
        // Card background must reach the right side of the available content.
        let x = w - if desktop { 90 } else { 70 };
        let y = if desktop { 220 } else { 260.min(h - 30) };
        let pixel = top[y * w + x];
        let full_width = [pixel.r, pixel.g, pixel.b] == [25, 27, 31];
        app.set_settings_scroll_position(-app.get_settings_scroll_range());
        let bottom = draw(&window, w, h, &out, &format!("settings-{w}-{h}-sounds"));
        // The last sound card must be below Camera, above the footer. The old
        // absolute y=3942 puts all three cards over earlier Audio/Camera controls.
        let y = h - if desktop { 350 } else { 210 };
        let pixel = bottom[y * w + x];
        let sounds_visible = [pixel.r, pixel.g, pixel.b] == [25, 27, 31];
        println!("{w}x{h}: full_width={full_width}, sounds_below_camera={sounds_visible}");
        if !full_width || !sounds_visible {
            failures.push(format!("{w}x{h}"));
        }
        app.set_page(1);
        draw(&window, w, h, &out, &format!("chat-sidebar-{w}-{h}"));
    }
    if !failures.is_empty() {
        return Err(format!("Settings layout failed: {}", failures.join(", ")).into());
    }
    println!(
        "PASS: {} layout sizes ({})",
        sizes.len(),
        env!("FLINT_LAYOUT_PLATFORM")
    );
    Ok(())
}
