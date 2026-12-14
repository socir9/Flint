//! Exercises the real editor callbacks and writes Qt screenshots without changing user preferences.
use slint::{ComponentHandle, Model};
slint::include_modules!();
#[path = "support/outputs.rs"]
mod outputs;
#[path = "../src/theme_maker.rs"]
mod theme_maker;
use slint::platform::{
    software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
    Platform, WindowAdapter,
};
use std::rc::Rc;
struct Headless(std::cell::RefCell<Option<Rc<MinimalSoftwareWindow>>>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self
            .0
            .borrow_mut()
            .take()
            .unwrap_or_else(|| MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer)))
    }
}
fn snapshot(app: &AppWindow, window: &MinimalSoftwareWindow, name: &str) {
    let size = app.window().size();
    let mut pixels = vec![slint::Rgb8Pixel::default(); (size.width * size.height) as usize];
    window.window().request_redraw();
    window.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, size.width as usize);
    });
    let mut bytes = format!("P6\n{} {}\n255\n", size.width, size.height).into_bytes();
    for p in pixels {
        bytes.extend_from_slice(&[p.r, p.g, p.b]);
    }
    outputs::save(format!("flint-theme-{name}.ppm"), &bytes).unwrap();
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::temp_dir().join(format!(
        "flint-theme-preview-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(std::cell::RefCell::new(Some(
        window.clone(),
    )))))?;
    let app = AppWindow::new()?;
    theme_maker::setup(&app, dir.join("theme.json"));
    app.set_page(2);
    app.set_login_visible(false);
    app.window().set_size(slint::LogicalSize::new(1100., 1000.));
    app.show()?;
    {
        let theme = app.global::<CustomTheme>();
        snapshot(&app, &window, "card");
        let before = app.global::<Theme>().get_background();
        let position = slint::LogicalPosition::new(820., 736.);
        app.window()
            .dispatch_event(slint::platform::WindowEvent::PointerPressed {
                position,
                button: slint::platform::PointerEventButton::Left,
            });
        app.window()
            .dispatch_event(slint::platform::WindowEvent::PointerReleased {
                position,
                button: slint::platform::PointerEventButton::Left,
            });
        assert!(
            theme.get_opened(),
            "Customize button must open the in-app editor"
        );
        theme.invoke_hex_edited("#44aaee".into());
        assert_eq!(
            theme.get_draft().row_data(0).unwrap(),
            slint::Color::from_rgb_u8(68, 170, 238)
        );
        assert_eq!(app.global::<Theme>().get_background(), before);
        theme.invoke_dismissed();
        assert!(!theme.get_active());
        theme.invoke_show(0);
        assert_eq!(theme.get_hex(), "#A688EF");
        theme.invoke_hex_edited("#bad".into());
        theme.invoke_applied();
        assert!(theme.get_opened());
        assert!(!theme.get_error().is_empty());
        assert!(!dir.join("theme.json").exists());
        theme.invoke_preset(2);
        theme.invoke_pick(1);
        theme.invoke_channel_edited(0, 42.);
        assert_eq!(theme.get_draft().row_data(1).unwrap().red(), 42);
        snapshot(&app, &window, "editor");
        theme.invoke_applied();
        assert!(theme.get_active());
        assert!(!theme.get_opened());
        let background = app.global::<Theme>().get_background();
        let restored = AppWindow::new().unwrap();
        theme_maker::setup(&restored, dir.join("theme.json"));
        assert!(restored.global::<CustomTheme>().get_active());
        assert_eq!(restored.global::<Theme>().get_background(), background);
        theme.invoke_builtin_selected(1);
        assert!(!theme.get_active());
        assert!(app.global::<Theme>().get_light());
        theme.invoke_selected();
        assert_eq!(app.global::<Theme>().get_background(), background);
        theme.invoke_builtin_selected(2);
        assert!(app.global::<Theme>().get_matugen());
        assert!(!theme.get_active());
        theme.invoke_selected();
        assert!(!app.global::<Theme>().get_matugen());
        app.window().set_size(slint::LogicalSize::new(720., 560.));
        theme.invoke_show(4);
        snapshot(&app, &window, "compact");
        app.window()
            .dispatch_event(slint::platform::WindowEvent::KeyPressed {
                text: slint::platform::Key::Escape.into(),
            });
        assert!(!theme.get_opened(), "Escape must dismiss the theme editor");
        std::fs::remove_dir_all(dir).unwrap();
        println!("Verified live draft colors, invalid input, cancel, apply, persistence, theme switching and compact editor.");
    }
    Ok(())
}
