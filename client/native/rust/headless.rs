use std::{fs::File, io::BufWriter, rc::Rc};

use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::{MessageRow, NavRow, OrbitChat, Theme};

struct OffscreenPlatform(Rc<MinimalSoftwareWindow>);

#[cfg(feature = "desktop")]
pub(crate) fn test_window() -> Result<Rc<MinimalSoftwareWindow>, Box<dyn std::error::Error>> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(OffscreenPlatform(window.clone())))?;
    Ok(window)
}
#[cfg(feature = "desktop")]
pub(crate) type TestWindow = (
    Rc<MinimalSoftwareWindow>,
    std::sync::mpsc::Receiver<Box<dyn FnOnce() + Send>>,
);
#[cfg(feature = "desktop")]
pub(crate) fn test_window_with_queue() -> Result<TestWindow, Box<dyn std::error::Error>> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let (queue, events) = std::sync::mpsc::sync_channel(256);
    slint::platform::set_platform(Box::new(LivePlatform {
        window: window.clone(),
        queue,
    }))?;
    Ok((window, events))
}

#[cfg(feature = "desktop")]
struct LivePlatform {
    window: Rc<MinimalSoftwareWindow>,
    queue: std::sync::mpsc::SyncSender<Box<dyn FnOnce() + Send>>,
}
#[cfg(feature = "desktop")]
struct QueueProxy(std::sync::mpsc::SyncSender<Box<dyn FnOnce() + Send>>);
#[cfg(feature = "desktop")]
impl slint::platform::EventLoopProxy for QueueProxy {
    fn quit_event_loop(&self) -> Result<(), slint::EventLoopError> {
        Ok(())
    }
    fn invoke_from_event_loop(
        &self,
        event: Box<dyn FnOnce() + Send>,
    ) -> Result<(), slint::EventLoopError> {
        self.0
            .try_send(event)
            .map_err(|_| slint::EventLoopError::EventLoopTerminated)
    }
}
#[cfg(feature = "desktop")]
impl Platform for LivePlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }
    fn new_event_loop_proxy(&self) -> Option<Box<dyn slint::platform::EventLoopProxy>> {
        Some(Box::new(QueueProxy(self.queue.clone())))
    }
}

#[cfg(feature = "desktop")]
pub fn verify_live(config: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    use orbitchat::network::{api::ApiClient, endpoints::Endpoints, vault::MemoryVault};
    use slint::Model;
    let owner: serde_json::Value = serde_json::from_slice(&std::fs::read(config)?)?;
    let endpoints = Endpoints::new(owner["api"].as_str().ok_or("Missing fixture API")?, true)?;
    if !matches!(endpoints.api.host(),Some(url::Host::Ipv4(ip))if ip.is_loopback()) {
        return Err("Headless live UI requires the owned loopback fixture".into());
    }
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let (queue, receiver) = std::sync::mpsc::sync_channel::<Box<dyn FnOnce() + Send>>(256);
    slint::platform::set_platform(Box::new(LivePlatform {
        window: window.clone(),
        queue,
    }))?;
    let app = OrbitChat::new()?;
    let directory = tempfile::tempdir()?;
    let writer = crate::settings::bind_with_path(&app, directory.path().join("preferences.json"))?;
    let api = std::sync::Arc::new(ApiClient::new(
        endpoints,
        std::sync::Arc::new(MemoryVault::default()),
    )?);
    let presentation = crate::presentation::start_with_api(&app, api)?;
    app.show()?;
    window.set_size(slint::PhysicalSize::new(1280, 800));
    let pump = |condition: &dyn Fn() -> bool| -> Result<(), Box<dyn std::error::Error>> {
        let start = std::time::Instant::now();
        loop {
            while let Ok(event) = receiver.try_recv() {
                event()
            }
            slint::platform::update_timers_and_animations();
            if condition() {
                let _ = window.take_snapshot()?;
                return Ok(());
            }
            if start.elapsed() > std::time::Duration::from_secs(15) {
                return Err(format!("Headless live UI timed out; {}", app.get_error()).into());
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    let suffix = uuid::Uuid::new_v4().simple().to_string();
    app.invoke_authenticate(
        format!("rust_ui_{}", &suffix[..12]).into(),
        format!("RustFixture!A1{suffix}").into(),
        "Synthetic native UI".into(),
        true,
    );
    pump(&|| app.get_authenticated() && !app.get_busy() && app.get_connection() == "connected")?;
    assert!(app.get_login_password().is_empty());
    app.invoke_action("add-community".into());
    pump(&|| app.get_dialog_kind() == "community")?;
    app.set_field_value("Synthetic UI community".into());
    app.invoke_dialog_action("Create community".into());
    pump(&|| app.get_servers().row_count() > 0 && !app.get_busy())?;
    app.invoke_select_server(app.get_servers().row_data(0).unwrap().id);
    pump(&|| !app.get_server_id().is_empty() && !app.get_busy())?;
    app.invoke_action("Create text channel".into());
    pump(&|| app.get_dialog_kind() == "create-channel")?;
    app.set_field_value("rust-ui".into());
    app.invoke_dialog_action("Create".into());
    pump(&|| {
        app.get_navigation()
            .iter()
            .any(|row| row.title == "rust-ui")
            && !app.get_busy()
    })?;
    let channel = app
        .get_navigation()
        .iter()
        .find(|row| row.title == "rust-ui")
        .unwrap()
        .id;
    app.invoke_select_scope(channel.clone());
    pump(&|| !app.get_scope_id().is_empty() && !app.get_busy() && app.get_can_send())?;
    app.invoke_focus_composer();
    assert!(
        app.get_dialog_title().is_empty(),
        "Composer must be outside any modal"
    );
    slint::platform::update_timers_and_animations();
    let _ = window.take_snapshot()?;
    for character in "Rust synthetic UI message".chars() {
        let text: SharedString = character.to_string().into();
        window.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.clone() });
        window.dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
    }
    assert_eq!(app.get_draft(), "Rust synthetic UI message");
    window.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: "\n".into() });
    window.dispatch_event(slint::platform::WindowEvent::KeyReleased { text: "\n".into() });
    pump(&|| app.get_messages().row_count() == 1 && !app.get_busy())?;
    assert!(app.get_draft().is_empty());
    let message = app.get_messages().row_data(0).unwrap().id;
    app.invoke_message_action(message.clone(), "menu".into());
    pump(&|| app.get_dialog_kind() == "message")?;
    app.invoke_dialog_action("Pin".into());
    pump(&|| {
        app.get_messages()
            .row_data(0)
            .is_some_and(|row| row.status.contains("Pinned"))
    })?;
    for index in 0..12 {
        app.invoke_send(format!("Later synthetic history message {index}").into());
        pump(&|| app.get_messages().row_count() == index + 2 && !app.get_busy())?;
    }
    let pin_capture =
        std::path::Path::new("artifacts/pin-live").join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir_all(&pin_capture)?;
    app.invoke_focus_composer();
    for character in "Unsent pin draft".chars() {
        let text: SharedString = character.to_string().into();
        window.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.clone() });
        window.dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
    }
    capture_window_views(&window, &pin_capture, "before-open-pin")?;
    app.invoke_action("pins".into());
    pump(&|| {
        app.get_dialog_kind() == "pins"
            && !app.get_dialog_title().is_empty()
            && app.get_dialog_rows().row_count() > 0
    })?;
    app.invoke_dialog_row(app.get_dialog_rows().row_data(0).unwrap().id);
    pump(&|| app.get_dialog_title().is_empty() && !app.get_busy())?;
    capture_window_views(&window, &pin_capture, "after-open-pin")?;
    println!("PIN VIEWS: {}", pin_capture.display());
    if app
        .get_messages()
        .row_data(app.get_messages().row_count() - 1)
        .is_none_or(|row| row.id != message)
    {
        return Err(
            "Opening a pin left the target above the visible history instead of revealing it"
                .into(),
        );
    }
    assert_eq!(
        app.get_draft(),
        "Unsent pin draft",
        "pin navigation lost the draft"
    );
    app.invoke_action("latest-messages".into());
    pump(&|| {
        app.get_history_focus().is_empty()
            && app.get_messages().row_count() == 13
            && !app.get_busy()
    })?;
    assert_eq!(app.get_draft(), "Unsent pin draft");
    app.invoke_select_scope(channel.clone());
    app.invoke_action("pins".into());
    pump(&|| {
        app.get_dialog_kind() == "pins"
            && !app.get_dialog_title().is_empty()
            && app.get_dialog_rows().row_count() == 1
    })?;
    app.invoke_dialog_row(app.get_dialog_rows().row_data(0).unwrap().id);
    pump(&|| {
        app.get_dialog_title().is_empty() && app.get_history_focus() == message && !app.get_busy()
    })?;
    app.invoke_message_action(message.clone(), "menu".into());
    pump(&|| app.get_dialog_kind() == "message" && !app.get_dialog_title().is_empty())?;
    app.invoke_dialog_action("Unpin".into());
    pump(&|| {
        app.get_dialog_title().is_empty()
            && app
                .get_messages()
                .iter()
                .any(|row| row.id == message && !row.status.contains("Pinned"))
    })?;
    capture_window_views(&window, &pin_capture, "after-unpin")?;
    app.invoke_action("pins".into());
    pump(&|| {
        app.get_dialog_kind() == "pins"
            && !app.get_dialog_title().is_empty()
            && app.get_dialog_rows().row_count() == 0
    })?;
    app.invoke_close_dialog();
    app.invoke_select_scope(channel);
    app.invoke_action("pins".into());
    pump(&|| {
        app.get_dialog_kind() == "pins"
            && !app.get_dialog_title().is_empty()
            && app.get_dialog_rows().row_count() == 0
    })?;
    app.invoke_close_dialog();
    let target = presentation.runtime.block_on(async {
        let channel: orbitchat::network::models::Channel = presentation
            .application
            .api
            .mutate(
                reqwest::Method::POST,
                &format!("servers/{}/channels", app.get_server_id()),
                Some(serde_json::json!({"name":"notice-target","type":"text"})),
            )
            .await?;
        presentation
            .application
            .api
            .send_message(
                orbitchat::network::models::Scope::Channel(channel.id),
                "Native notification target",
                uuid::Uuid::new_v4(),
                None,
                &[],
            )
            .await
    })?;
    let original_scope = app.get_scope_id();
    presentation
        .application
        .commands
        .try_send(orbitchat::application::Command::RevealMessage {
            message: target.id,
            epoch: presentation.application.api.epoch(),
        })?;
    pump(&|| app.get_history_focus() == target.id.to_string() && !app.get_busy())?;
    capture_window_views(&window, &pin_capture, "after-notification-cross-scope")?;
    if app.get_members().row_count() == 0 {
        return Err("Notification activation lost the current server member context".into());
    }
    assert!(
        app.get_draft().is_empty(),
        "another conversation received the previous draft"
    );
    app.invoke_select_scope(original_scope.clone());
    pump(&|| {
        app.get_scope_id() == original_scope
            && app.get_draft() == "Unsent pin draft"
            && !app.get_busy()
    })?;
    presentation
        .application
        .commands
        .try_send(orbitchat::application::Command::RevealMessage {
            message: target.id,
            epoch: presentation.application.api.epoch().wrapping_sub(1),
        })?;
    app.invoke_action("pins".into());
    pump(&|| app.get_dialog_kind() == "pins" && !app.get_dialog_title().is_empty())?;
    assert_eq!(
        app.get_scope_id(),
        original_scope,
        "stale notification command crossed its session"
    );
    app.invoke_close_dialog();
    app.invoke_preference_open();
    app.invoke_preference_command("Toggle 24-hour clock".into());
    app.invoke_close_dialog();
    pump(&|| {
        app.get_messages()
            .row_data(0)
            .is_some_and(|row| row.time.contains("AM") || row.time.contains("PM"))
    })?;
    let output = std::path::Path::new("artifacts/live-rust-ui.png");
    std::fs::create_dir_all(output.parent().unwrap())?;
    let pixels = window.take_snapshot()?;
    let mut encoder = png::Encoder::new(
        BufWriter::new(File::create(output)?),
        pixels.width(),
        pixels.height(),
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()?
        .write_image_data(pixels.as_bytes())?;
    presentation
        .runtime
        .block_on(presentation.application.api.logout(false))?;
    app.hide()?;
    presentation
        .runtime
        .block_on(presentation.application.shutdown());
    drop(writer);
    println!(
        "PASS: real headless Slint register/auth/session, Rust worker + WebSocket, community/channel, keyboard send, pin/reveal/unpin/reentry with draft preservation, persisted clock presentation and rendered snapshots; synthetic fixture only"
    );
    Ok(())
}

#[cfg(feature = "desktop")]
pub(crate) fn capture_window_views(
    window: &MinimalSoftwareWindow,
    directory: &std::path::Path,
    phase: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    for (width, height) in [(800, 600), (1280, 800), (1920, 1080)] {
        window.set_size(slint::PhysicalSize::new(width, height));
        slint::platform::update_timers_and_animations();
        let pixels = window.take_snapshot()?;
        image::save_buffer(
            directory.join(format!("{phase}-{width}x{height}.png")),
            pixels.as_bytes(),
            pixels.width(),
            pixels.height(),
            image::ColorType::Rgba8,
        )?;
    }
    window.set_size(slint::PhysicalSize::new(1280, 800));
    Ok(())
}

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
    scale: f32,
) -> Result<(), Box<dyn std::error::Error>> {
    if !(640..=3840).contains(&width)
        || !(480..=2160).contains(&height)
        || !scale.is_finite()
        || !(1.0..=2.0).contains(&scale)
        || width as f32 * scale > 3840.0
        || height as f32 * scale > 2160.0
    {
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
    window.dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged {
        scale_factor: scale,
    });
    window.set_size(slint::PhysicalSize::new(
        (width as f32 * scale) as u32,
        (height as f32 * scale) as u32,
    ));
    slint::platform::update_timers_and_animations();
    crate::ux_scenes::apply(&app, scene);
    slint::platform::update_timers_and_animations();
    if scene == "settings-bottom" {
        window.dispatch_event(slint::platform::WindowEvent::PointerScrolled {
            position: slint::LogicalPosition::new(width as f32 / 2., height as f32 / 2.),
            delta_x: 0.,
            delta_y: -1200.,
        });
        std::thread::sleep(std::time::Duration::from_millis(250));
        slint::platform::update_timers_and_animations();
    }
    if scene == "emoji-picker" && !app.get_emoji_open() {
        return Err("Requested emoji picker did not remain open for the actual screenshot".into());
    }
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
    println!(
        "Rendered actual Slint scene {scene}: {width}x{height} logical, scale={scale}, offscreen software backend"
    );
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

/// Actual keyboard events against the compiled view; no network or OS devices.
pub fn verify_ux() -> Result<(), Box<dyn std::error::Error>> {
    use slint::platform::{Key, WindowEvent};
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(OffscreenPlatform(window.clone())))?;
    let app = OrbitChat::new()?;
    let directory = tempfile::tempdir()?;
    let _writer = crate::settings::bind_with_path(&app, directory.path().join("prefs.json"))?;
    seed(&app);
    app.show()?;
    window.set_size(slint::PhysicalSize::new(800, 600));
    let key = |text: SharedString| {
        window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        window.dispatch_event(WindowEvent::KeyReleased { text });
    };
    let mut failures = Vec::new();
    app.set_draft("saved draft".into());
    app.invoke_focus_composer();
    app.invoke_action("settings".into());
    let _ = window.take_snapshot()?;
    for _ in 0..80 {
        key(Key::Tab.into());
        key("q".into());
    }
    if app.get_draft() != "saved draft" {
        failures.push("modal Tab traversal leaked typing into the background composer");
    }
    key(Key::Escape.into());
    if !app.get_dialog_title().is_empty() {
        failures.push("Escape must close the modal after repeated Tab traversal");
    }
    app.invoke_close_dialog();
    app.set_draft("saved draft".into());
    let weak = app.as_weak();
    app.on_media_action(move |action, _, _| {
        if action == "close-player"
            && let Some(app) = weak.upgrade()
        {
            app.set_media_open(false);
            app.invoke_focus_composer();
        }
    });
    app.set_media_open(true);
    let _ = window.take_snapshot()?;
    key("x".into());
    if app.get_draft() != "saved draft" {
        failures.push("media overlay leaked typing into the background composer");
    }
    key(Key::Escape.into());
    if app.get_media_open() {
        failures.push("Escape did not invoke the media close action");
    }
    app.set_media_open(false);
    app.set_draft("saved draft".into());
    app.invoke_focus_composer();
    // No action below may open services or a real account. Only view callbacks.
    app.on_action(|_| {});
    let selected = Rc::new(std::cell::Cell::new(0));
    let observed = selected.clone();
    app.on_select_scope(move |_| observed.set(observed.get() + 1));
    for _ in 0..80 {
        key(Key::Tab.into());
        key("\n".into());
    }
    if selected.get() == 0 {
        failures.push("conversation rows cannot be selected with Tab and Enter");
    }
    app.set_draft("ab".into());
    app.invoke_focus_composer();
    key(Key::End.into());
    key(Key::LeftArrow.into());
    app.invoke_open_emoji();
    let _ = window.take_snapshot()?;
    if !app.get_emoji_open() {
        failures.push("emoji picker did not open");
    }
    // Focus the close button, then the first actual emoji button.
    key(Key::Tab.into());
    key(Key::Tab.into());
    key("\n".into());
    slint::platform::update_timers_and_animations();
    if app.get_draft() != "a✨b" || app.get_emoji_open() {
        failures.push("keyboard emoji selection did not insert at the native caret and close");
    }
    let draft = app.get_draft();
    app.invoke_open_emoji();
    let _ = window.take_snapshot()?;
    key(Key::Escape.into());
    if app.get_emoji_open() || app.get_draft() != draft {
        failures.push("emoji Escape must close without changing the draft");
    }
    app.invoke_open_emoji();
    let _ = window.take_snapshot()?;
    window.dispatch_event(WindowEvent::PointerPressed {
        position: slint::LogicalPosition::new(1., 1.),
        button: slint::platform::PointerEventButton::Left,
    });
    window.dispatch_event(WindowEvent::PointerReleased {
        position: slint::LogicalPosition::new(1., 1.),
        button: slint::platform::PointerEventButton::Left,
    });
    if app.get_emoji_open() {
        failures.push("outside click did not close the emoji picker");
    }
    app.invoke_close_emoji();
    let original_scope = app.get_scope_id();
    app.invoke_open_emoji();
    app.invoke_pick_emoji("✨".into());
    app.set_scope_id("other-scope".into());
    slint::platform::update_timers_and_animations();
    if app.get_draft() != draft {
        failures.push("deferred emoji crossed a conversation change");
    }
    app.set_scope_id(original_scope);
    app.invoke_close_emoji();
    let session = app.get_session_key();
    app.invoke_open_emoji();
    app.invoke_pick_emoji("✨".into());
    app.set_session_key("another-account:2".into());
    slint::platform::update_timers_and_animations();
    if app.get_draft() != draft {
        failures.push("deferred emoji crossed an account/session change");
    }
    app.set_session_key(session);
    let sends = Rc::new(std::cell::Cell::new(0));
    let observed = sends.clone();
    app.on_send(move |_| observed.set(observed.get() + 1));
    app.invoke_open_emoji();
    app.invoke_pick_emoji("\n".into());
    slint::platform::update_timers_and_animations();
    if sends.get() != 0 || app.get_draft() != draft {
        failures.push("unlisted emoji/control input reached the editor");
    }
    app.invoke_close_emoji();
    let full_draft: SharedString = "x".repeat(4000).into();
    app.set_draft(full_draft.clone());
    app.invoke_open_emoji();
    app.invoke_pick_emoji("✨".into());
    slint::platform::update_timers_and_animations();
    if app.get_draft() != full_draft {
        failures.push("emoji insertion truncated an existing full draft");
    }
    app.set_draft(draft);
    app.set_error("".into());
    crate::ux_scenes::apply(&app, "avatars");
    let pixels = window.take_snapshot()?;
    if let Err(error) = crate::ux_pixels::round_avatars(&pixels) {
        eprintln!("PIXELS: {error}");
        failures.push("actual portrait/landscape/square avatar pixels are not circular");
    }
    for scale in [1.0_f32, 1.5, 2.0] {
        for (width, height) in [(800, 600), (1280, 800), (1920, 1080)] {
            window.dispatch_event(WindowEvent::ScaleFactorChanged {
                scale_factor: scale,
            });
            window.set_size(slint::PhysicalSize::new(
                (width as f32 * scale) as u32,
                (height as f32 * scale) as u32,
            ));
            app.invoke_close_dialog();
            app.invoke_close_emoji();
            app.set_draft("".into());
            app.invoke_focus_composer();
            key("Żółw 日本語".into());
            key(Key::Backspace.into());
            if app.get_draft() != "Żółw 日本" {
                failures.push("scaled native editor lost Unicode input or deletion");
            }
            app.invoke_preference_open();
            key("q".into());
            key(Key::Escape.into());
            key("!".into());
            if app.get_draft() != "Żółw 日本!" || !app.get_dialog_title().is_empty() {
                failures.push("scale change broke modal isolation or composer focus restoration");
            }
            let pixels = window.take_snapshot()?;
            if pixels.width() != (width as f32 * scale) as u32
                || pixels.height() != (height as f32 * scale) as u32
            {
                failures
                    .push("scale factor did not produce the actual requested physical viewport");
            }
        }
    }
    #[cfg(feature = "desktop")]
    {
        app.invoke_preference_command("Toggle close to tray".into());
        if !app.get_close_to_tray() {
            failures.push("close-to-tray preference is not wired");
        }
        app.invoke_preference_command("Toggle desktop notifications".into());
        if !app.get_desktop_notifications() {
            failures.push("desktop notification preference is not wired");
        }
        app.invoke_preference_quiet_command("Toggle do not disturb".into());
        if !app.get_do_not_disturb() {
            failures.push("quiet tray DND action is not wired");
        }
        app.invoke_close_dialog();
        let notices = Rc::new(std::cell::Cell::new(0));
        let observed = notices.clone();
        app.on_media_action(move |action, _, _| {
            if action == "notify" {
                observed.set(observed.get() + 1);
            }
        });
        app.set_authenticated(true);
        app.set_notification_sound(true);
        app.set_do_not_disturb(false);
        crate::presentation::notify(&app, 7, 7);
        app.set_notification_sound(false);
        crate::presentation::notify(&app, 7, 7);
        app.set_notification_sound(true);
        app.set_do_not_disturb(true);
        crate::presentation::notify(&app, 7, 7);
        app.set_do_not_disturb(false);
        crate::presentation::notify(&app, 6, 7);
        app.set_authenticated(false);
        crate::presentation::notify(&app, 7, 7);
        if notices.get() != 1 {
            failures.push("mute/DND/epoch/logout gates did not suppress the actual sound action");
        }
    }
    app.hide()?;
    for failure in &failures {
        eprintln!("FAIL: {failure}");
    }
    if !failures.is_empty() {
        return Err(format!("{} actual Slint UX regressions", failures.len()).into());
    }
    println!(
        "PASS: modal/media isolation, keyboard navigation, native-caret emoji, Escape/outside close, context/limit guards, circular avatar pixels, Unicode/focus at 100/150/200% DPI and mute/DND/epoch/logout gates"
    );
    Ok(())
}

pub fn verify_fonts() -> Result<(), Box<dyn std::error::Error>> {
    use sha2::{Digest, Sha256};
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(OffscreenPlatform(window.clone())))?;
    let probe = crate::GlyphProbe::new()?;
    probe.show()?;
    window.set_size(slint::PhysicalSize::new(128, 80));
    probe.set_glyph("\u{10ffff}".into());
    let missing = window.take_snapshot()?;
    let missing_hash = Sha256::digest(missing.as_bytes());
    let mut failures = Vec::new();
    let mut hashes = std::collections::BTreeSet::new();
    let glyphs = ["A", "2", "😀", "🐧", "🎉", "❤️", "👍🏽", "日", "本", "語"]
        .into_iter()
        .chain(crate::editor::EMOJI.iter().map(|(glyph, _)| *glyph))
        .collect::<std::collections::BTreeSet<_>>();
    for glyph in &glyphs {
        probe.set_glyph((*glyph).into());
        let pixels = window.take_snapshot()?;
        let ink = pixels
            .as_bytes()
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[0] > 32 || p[1] > 32 || p[2] > 32)
            .count();
        let hash = Sha256::digest(pixels.as_bytes());
        if ink < 30 || hash == missing_hash {
            failures.push(*glyph);
        }
        hashes.insert(hash.to_vec());
        println!(
            "{}",
            serde_json::json!({"glyph":glyph,"actual_ink_pixels":ink,"missing_glyph_match":hash==missing_hash})
        );
    }
    // A monochrome skin-tone variant may intentionally share an outline.
    if hashes.len() + 1 < glyphs.len() {
        failures.push("repeated placeholder glyphs");
    }
    probe.hide()?;
    if !failures.is_empty() {
        return Err(
            format!("Missing or substituted actual Slint emoji glyphs: {failures:?}").into(),
        );
    }
    println!("PASS: actual Slint Latin, digits, emoji, skin-tone and CJK glyph pixels");
    Ok(())
}

pub fn seed(app: &OrbitChat) {
    app.set_authenticated(true);
    app.set_session_key("fixture-user:1".into());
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
