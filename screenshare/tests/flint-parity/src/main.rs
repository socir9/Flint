use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, WindowAdapter,
    },
    ComponentHandle, ModelRc, VecModel,
};
use std::{cell::RefCell, rc::Rc};
mod desktop {
    include!(concat!(env!("OUT_DIR"), "/desktop.rs"));
}
mod desktop_reference {
    include!(concat!(env!("OUT_DIR"), "/desktop_reference.rs"));
}
mod mobile {
    include!(concat!(env!("OUT_DIR"), "/mobile.rs"));
}
mod mobile_reference {
    include!(concat!(env!("OUT_DIR"), "/mobile_reference.rs"));
}
#[derive(Default)]
struct Headless {
    windows: RefCell<Vec<Rc<MinimalSoftwareWindow>>>,
}
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        self.windows.borrow_mut().push(window.clone());
        Ok(window)
    }
}
struct PlatformRef(Rc<Headless>);
impl Platform for PlatformRef {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        self.0.create_window_adapter()
    }
}
fn click(window: &slint::Window, x: f32, y: f32) {
    use slint::platform::{PointerEventButton, WindowEvent};
    let position = slint::LogicalPosition::new(x, y);
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed {
        position,
        button: PointerEventButton::Left,
    });
    window.dispatch_event(WindowEvent::PointerReleased {
        position,
        button: PointerEventButton::Left,
    });
}
macro_rules! render {
    ($module:ident, $platform:expr, $width:expr, $height:expr, $page:expr, $state:expr) => {{
        let app = $module::AppWindow::new().unwrap();
        let window = $platform.windows.borrow().last().unwrap().clone();
        app.show().unwrap();
        window.set_size(slint::LogicalSize::new($width as f32, $height as f32));
        app.set_page($page);
        app.set_profile_name("alex".into());
        app.set_chat_active_id("alex".into());
        app.set_chat_active_name("alex".into());
        app.set_chat_contacts(ModelRc::new(VecModel::from(vec![$module::ChatContact {
            id: "alex".into(),
            name: "alex".into(),
            presence: "online".into(),
            ..Default::default()
        }])));
        app.set_chat_messages(ModelRc::new(VecModel::from(vec![
            $module::ChatMessage {
                id: 1,
                author: "alex".into(),
                body: "Hello from the real server.".into(),
                time: "12:14 PM".into(),
                ..Default::default()
            },
            $module::ChatMessage {
                id: 2,
                author: "you".into(),
                body: "Same UI, same interactions.".into(),
                outgoing: true,
                time: "12:15 PM".into(),
                ..Default::default()
            },
            $module::ChatMessage {
                id: 3,
                author: "alex".into(),
                body: "😀 👍🏽".into(),
                emoji_only: true,
                time: "12:16 PM".into(),
                ..Default::default()
            },
        ])));
        // Resolve geometry before replaying the controller's opened-chat signal;
        // a cached Slint layout and an asynchronous server load have different
        // initial timing, which is not a presentation difference.
        slint::platform::update_timers_and_animations();
        let mut warmup = vec![slint::Rgb8Pixel::default(); $width * $height];
        window.window().request_redraw();
        window.draw_if_needed(|renderer| {
            renderer.render(&mut warmup, $width);
        });
        app.set_chat_scroll_revision(1);
        match $state {
            1 => app.set_login_visible(true),
            2 => {
                app.set_login_visible(true);
                app.set_register_visible(true);
            }
            3 => app.set_chat_friend_open(true),
            4 => {
                app.set_call_active(true);
                app.set_call_connected(true);
                app.set_call_duration("00:42".into());
            }
            5 => app.set_call_open(true),
            6 => app.global::<$module::CustomTheme>().set_opened(true),
            7 => app.set_settings_scroll_position(-1700.0),
            8 => app.global::<$module::Theme>().set_light(true),
            9 => {
                app.window()
                    .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
                        position: slint::LogicalPosition::new($width as f32 - 30.0, 200.0),
                        delta_x: 0.0,
                        delta_y: -10.0,
                    });
                assert_eq!(app.get_settings_scroll_position(), -40.0);
            }
            10 => {
                app.set_login_visible(true);
                let compact = $height < 680;
                let left = ($width as f32 - ($width as f32 - 48.0).min(488.0)) / 2.0;
                let top = (($height as f32 - if compact { 520.0 } else { 640.0 }) / 2.0).max(12.0);
                click(
                    app.window(),
                    left + 90.0,
                    top + if compact { 304.0 } else { 368.0 },
                );
                assert!(
                    !app.get_login_remember(),
                    "clicking Remember me must toggle it"
                );
                app.window()
                    .dispatch_event(slint::platform::WindowEvent::KeyPressed { text: " ".into() });
                // The reference does not transfer keyboard focus on this click.
                // Compare its actual behavior instead of inventing a new shortcut.
                assert!(!app.get_login_remember());
            }
            _ => {}
        }
        slint::platform::update_timers_and_animations();
        window.window().request_redraw();
        let mut pixels = vec![slint::Rgb8Pixel::default(); $width * $height];
        window.draw_if_needed(|renderer| {
            renderer.render(&mut pixels, $width);
        });
        app.hide().unwrap();
        pixels
    }};
}
fn compare(
    label: &str,
    actual: &[slint::Rgb8Pixel],
    expected: &[slint::Rgb8Pixel],
    width: usize,
    height: usize,
) {
    let differences = actual.iter().zip(expected).filter(|(a, b)| a != b).count();
    if let Some(directory) = std::env::var_os("FLINT_PARITY_ARTIFACTS") {
        let directory = std::path::PathBuf::from(directory);
        std::fs::create_dir_all(&directory).unwrap();
        let name = label.replace([' ', '=', ':'], "-");
        for (kind, pixels) in [("actual", actual), ("reference", expected)] {
            let mut bytes = format!("P6\n{width} {height}\n255\n").into_bytes();
            for pixel in pixels {
                bytes.extend_from_slice(&[pixel.r, pixel.g, pixel.b]);
            }
            std::fs::write(directory.join(format!("{name}-{kind}.ppm")), bytes).unwrap();
        }
    }
    assert_eq!(
        differences, 0,
        "{label}: {differences} pixels differ from ZIP"
    );
    println!("PASS {label}: {} identical pixels", actual.len());
}
fn main() {
    assert_eq!(
        env!("FLINT_PARITY_EXTRACT_ONLY"),
        "false",
        "CodeQL-only build cannot compare UI without the external reference archive"
    );
    if std::env::args().any(|arg| arg == "--zip-controls") {
        zip_controls();
        return;
    }
    let android_only = std::env::args().skip(1).any(|arg| arg == "--android-only");
    let platform = Rc::new(Headless::default());
    slint::platform::set_platform(Box::new(PlatformRef(platform.clone()))).unwrap();
    for (width, height) in [(1100, 740), (720, 560)] {
        if android_only {
            break;
        }
        for (page, state) in [
            (0, 0),
            (1, 0),
            (2, 0),
            (3, 0),
            (4, 0),
            (0, 1),
            (0, 2),
            (1, 3),
            (0, 4),
            (0, 5),
            (2, 6),
            (2, 7),
            (1, 8),
            (2, 9),
            (0, 10),
        ] {
            let actual = render!(desktop, platform, width, height, page, state);
            let expected = render!(desktop_reference, platform, width, height, page, state);
            compare(
                &format!("desktop {width}x{height} page={page} state={state}"),
                &actual,
                &expected,
                width,
                height,
            );
        }
    }
    for (width, height) in [(390, 844), (360, 780), (844, 390), (800, 1200)] {
        for (page, state) in [
            (0, 0),
            (1, 0),
            (2, 0),
            (3, 0),
            (4, 0),
            (0, 1),
            (0, 2),
            (1, 3),
            (0, 4),
            (0, 5),
            (2, 6),
            (2, 7),
            (1, 8),
            (2, 9),
            (0, 10),
        ] {
            let actual = render!(mobile, platform, width, height, page, state);
            let expected = render!(mobile_reference, platform, width, height, page, state);
            compare(
                &format!("Android layout {width}x{height} page={page} state={state}"),
                &actual,
                &expected,
                width,
                height,
            );
        }
    }
}

mod actual_zip {
    include!(concat!(env!("OUT_DIR"), "/actual_zip.rs"));
}
mod reference_zip {
    include!(concat!(env!("OUT_DIR"), "/reference_zip.rs"));
}
fn zip_controls() {
    let platform = Rc::new(Headless::default());
    slint::platform::set_platform(Box::new(PlatformRef(platform.clone()))).unwrap();
    macro_rules! render_control {
        ($module:ident,$width:expr,$height:expr,$view:expr,$light:expr,$size:expr) => {{
            let app = $module::ZipControls::new().unwrap();
            let window = platform.windows.borrow().last().unwrap().clone();
            window.set_size(slint::LogicalSize::new($width as f32, $height as f32));
            app.set_view($view);
            app.set_size_percent($size);
            app.global::<$module::Theme>().set_light($light);
            app.show().unwrap();
            let mut pixels = vec![slint::Rgb8Pixel::default(); $width * $height];
            window.window().request_redraw();
            window.draw_if_needed(|renderer| {
                renderer.render(&mut pixels, $width);
            });
            app.hide().unwrap();
            pixels
        }};
    }
    for (width, height) in [(660usize, 740usize), (504, 560)] {
        for view in 0..3 {
            for light in [false, true] {
                for size in [75., 100., 150.] {
                    let actual = render_control!(actual_zip, width, height, view, light, size);
                    let expected = render_control!(reference_zip, width, height, view, light, size);
                    compare(
                        &format!(
                            "ZIP controls {width}x{height} view={view} light={light} size={size}"
                        ),
                        &actual,
                        &expected,
                        width,
                        height,
                    );
                }
            }
        }
    }
}
