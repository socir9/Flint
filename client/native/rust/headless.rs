use std::{fs::File, io::BufWriter, rc::Rc};

use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::{MessageRow, NavRow, OrbitChat, Theme};

struct OffscreenPlatform(Rc<MinimalSoftwareWindow>);

impl Platform for OffscreenPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

pub fn snapshot(
    path: &str,
    width: u32,
    height: u32,
    scene: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    if !(640..=3840).contains(&width) || !(480..=2160).contains(&height) {
        return Err("Snapshot dimensions exceed the supported test bounds".into());
    }
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(OffscreenPlatform(window.clone())))?;
    let app = OrbitChat::new()?;
    let directory = tempfile::tempdir()?;
    let writer = crate::settings::bind_with_path(&app, directory.path().join("preferences.json"))?;
    if !scene.starts_with("login") {
        seed(&app);
    }
    if scene.contains("settings") {
        app.invoke_action("settings".into());
    }
    if scene.contains("light") {
        app.invoke_dialog_action("Light".into());
    }
    if scene.contains("navy") {
        app.invoke_dialog_action("Navy".into());
    }
    if scene.contains("large") {
        for _ in 0..4 {
            app.invoke_dialog_action("Larger text".into());
        }
    }
    if scene.contains("about") {
        app.invoke_dialog_action("About OrbitChat".into());
    }
    if scene.starts_with("login") {
        app.invoke_close_dialog();
    }
    app.show()?;
    window.set_size(slint::PhysicalSize::new(width, height));
    slint::platform::update_timers_and_animations();
    let pixels = window.take_snapshot()?;
    let mut encoder = png::Encoder::new(
        BufWriter::new(File::create(path)?),
        pixels.width(),
        pixels.height(),
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()?
        .write_image_data(pixels.as_bytes())?;
    app.hide()?;
    drop(writer);
    println!("Rendered actual Slint scene {scene}: {width}x{height}, offscreen software backend");
    Ok(())
}

pub fn verify() -> Result<(), Box<dyn std::error::Error>> {
    use orbitchat::preferences::{Preferences, ThemeChoice};
    use slint::platform::{Key, WindowEvent};
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(OffscreenPlatform(window.clone())))?;
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("preferences.json");
    let app = OrbitChat::new()?;
    let writer = crate::settings::bind_with_path(&app, path.clone())?;
    seed(&app);
    app.show()?;
    window.set_size(slint::PhysicalSize::new(1280, 800));
    let key = |text: SharedString| {
        window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        window.dispatch_event(WindowEvent::KeyReleased { text });
    };
    app.invoke_focus_composer();
    key("z".into());
    assert_eq!(
        app.get_draft().as_str(),
        "z",
        "first character must reach the actual composer"
    );
    app.invoke_action("settings".into());
    assert!(!app.get_dialog_title().is_empty());
    key("k".into());
    assert_eq!(
        app.get_draft().as_str(),
        "z",
        "modal focus must not leak typing to the composer"
    );
    app.invoke_dialog_action("Light".into());
    assert!(app.global::<Theme>().get_light());
    app.invoke_dialog_action("Navy".into());
    assert!(!app.global::<Theme>().get_light());
    assert!(app.global::<Theme>().get_navy());
    app.invoke_dialog_action("Dark".into());
    assert!(!app.global::<Theme>().get_navy());
    app.invoke_dialog_action("Toggle 24-hour clock".into());
    key(Key::Escape.into());
    assert!(
        app.get_dialog_title().is_empty(),
        "Escape closes the actual modal"
    );
    key("q".into());
    assert_eq!(
        app.get_draft().as_str(),
        "zq",
        "focus and draft survive modal close"
    );
    let sent = Rc::new(std::cell::Cell::new(0));
    let observed = sent.clone();
    app.on_send(move |_| observed.set(observed.get() + 1));
    key("\n".into());
    assert_eq!(sent.get(), 1, "Enter emits one send callback");
    app.set_busy(true);
    key("\n".into());
    assert_eq!(sent.get(), 1, "busy state blocks repeated sends");
    app.hide()?;
    drop(writer);
    let restored = Preferences::load(&path)?;
    assert_eq!(restored.theme, ThemeChoice::Dark);
    assert!(!restored.clock_24h);
    println!(
        "PASS: real Slint composer focus, first key, modal isolation, Escape, draft restoration, Enter send, busy guard, themes, preference writer shutdown/restart"
    );
    Ok(())
}

pub fn seed(app: &OrbitChat) {
    app.set_authenticated(true);
    app.set_username("Synthetic test account".into());
    app.set_user_initials("ST".into());
    app.set_scope_id("fixture-conversation".into());
    app.set_conversation_title("Design discussion".into());
    app.set_connection("connected".into());
    app.set_can_send(true);
    app.set_can_submit(true);
    let row = |id: &str, title: &str, initials: &str| NavRow {
        id: id.into(),
        title: title.into(),
        initials: initials.into(),
        ..Default::default()
    };
    app.set_servers(ModelRc::new(VecModel::from(vec![row(
        "s",
        "Orbit community",
        "OC",
    )])));
    app.set_navigation(ModelRc::new(VecModel::from(vec![
        row("fixture-conversation", "Design discussion", "DD"),
        row("other", "Development", "DV"),
    ])));
    app.set_members(ModelRc::new(VecModel::from(vec![
        row("test-a", "Ada", "AD"),
        row("test-b", "Lin", "LN"),
    ])));
    app.set_messages(ModelRc::new(VecModel::from(vec![
        MessageRow { id: "fixture-1".into(), author: "Ada".into(), initials: "AD".into(), time: "20:36".into(), content: "A neutral dark workspace, with readable panels and clear controls.".into(), ..Default::default() },
        MessageRow { id: "fixture-2".into(), author: "Lin".into(), initials: "LN".into(), time: "20:37".into(), content: "This fixture is rendered by the supplied Slint UI. No network or physical devices are used.".into(), ..Default::default() },
    ])));
}
