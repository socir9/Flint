//! Same real media runtime/owned PNG probe on integration and Stage C. The RED
//! exits as soon as the budget is exceeded; it never allocates the entire 8GiB.
use super::*;
use slint::platform::{
    software_renderer::{MinimalSoftwareWindow, RepaintBufferType, Rgb565Pixel},
    Platform, WindowAdapter,
};
struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
fn rss() -> String {
    std::fs::read_to_string("/proc/self/status")
        .unwrap_or_default()
        .lines()
        .filter(|line| line.starts_with("VmHWM:"))
        .collect::<Vec<_>>()
        .join(" ")
}
fn probe_history(count: usize) {
    let dir = tempfile::tempdir().unwrap();
    let fixture = dir.path().join("owned.png");
    image::RgbaImage::from_pixel(2048, 2048, image::Rgba([10u8, 30, 80, 255]))
        .save(&fixture)
        .unwrap();
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
    let app = AppWindow::new().unwrap();
    window.set_size(slint::LogicalSize::new(1000.0, 740.0));
    app.set_login_visible(false);
    app.set_page(1);
    app.set_chat_active_id("owned".into());
    let runtime = setup(&app);
    let rows = (0..count)
        .map(|id| {
            let path = dir.path().join(format!("{id}.png"));
            std::fs::hard_link(&fixture, &path).unwrap();
            crate::ChatMessage {
                id: id as i32,
                attachment: "owned.png".into(),
                attachment_path: path.to_string_lossy().into_owned().into(),
                attachment_kind: "image".into(),
                ..Default::default()
            }
        })
        .collect::<Vec<_>>();
    app.set_chat_messages(ModelRc::new(VecModel::from(rows)));
    app.show().unwrap();
    let start = Instant::now();
    let mut first = None;
    let mut maximum = 0;
    let mut idle_ticks = 0;
    while start.elapsed() < Duration::from_secs(15) {
        std::thread::sleep(Duration::from_millis(85));
        slint::platform::update_timers_and_animations();
        window.request_redraw();
        let mut pixels = vec![Rgb565Pixel::default(); 1000 * 740];
        window.draw_if_needed(|renderer| {
            renderer.render(&mut pixels, 1000);
        });
        slint::platform::update_timers_and_animations();
        let bytes: usize = app
            .get_chat_messages()
            .iter()
            .map(|m| {
                m.attachment_preview.size().width as usize
                    * m.attachment_preview.size().height as usize
                    * 4
            })
            .sum();
        if bytes > 0 && first.is_none() {
            first = Some(start.elapsed().as_secs_f64() * 1000.0);
        }
        maximum = maximum.max(bytes);
        if bytes > 32 * 1024 * 1024 {
            break;
        }
        if bytes > 0 || count == 0 {
            idle_ticks += 1;
            if idle_ticks >= 5 {
                break;
            }
        }
    }
    eprintln!("REAL_RUNTIME history={count} max_UI_pixel_bytes={maximum} first_thumbnail_ms={first:?} elapsed_ms={:.3} {}",start.elapsed().as_secs_f64()*1000.0,rss());
    drop(runtime);
    app.hide().unwrap();
    drop(app);
    std::thread::sleep(Duration::from_millis(150));
    assert!(count == 0 || first.is_some(), "no thumbnail decoded");
    assert!(
        maximum <= 32 * 1024 * 1024,
        "unbounded retained UI pixels: {maximum}"
    );
}
#[test]
fn stage_c_memory_probe_0() {
    probe_history(0)
}
#[test]
fn stage_c_memory_probe_100() {
    probe_history(100)
}
#[test]
fn stage_c_memory_probe_500() {
    probe_history(500)
}
