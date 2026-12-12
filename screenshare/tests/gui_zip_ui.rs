//! Actual desktop UI, synthetic assets only; no host window, device or dialog.
use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, PointerEventButton, WindowAdapter, WindowEvent,
    },
    ComponentHandle, ModelRc, VecModel,
};
use std::rc::Rc;
slint::include_modules!();
#[path = "../src/appearance.rs"]
mod appearance;
#[path = "../src/sidebar_image.rs"]
mod sidebar_image;
struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
fn click(app: &AppWindow, x: f32, y: f32) {
    let position = slint::LogicalPosition::new(x, y);
    for event in [
        WindowEvent::PointerMoved { position },
        WindowEvent::PointerPressed {
            position,
            button: PointerEventButton::Left,
        },
        WindowEvent::PointerReleased {
            position,
            button: PointerEventButton::Left,
        },
    ] {
        app.window().dispatch_event(event);
    }
}
fn draw(window: &MinimalSoftwareWindow, width: usize, height: usize, name: &str) {
    let mut pixels = vec![slint::Rgb8Pixel::default(); width * height];
    window.window().request_redraw();
    assert!(window.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, width);
    }));
    assert!(pixels.iter().any(|p| p.r > 50 || p.g > 50 || p.b > 50));
    if let Some(directory) = std::env::var_os("FLINT_PREVIEW_ARTIFACTS") {
        let directory = std::path::PathBuf::from(directory);
        std::fs::create_dir_all(&directory).unwrap();
        let bytes = pixels.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        image::RgbImage::from_raw(width as u32, height as u32, bytes)
            .unwrap()
            .save(directory.join(format!("{name}.png")))
            .unwrap();
    }
}
#[test]
fn sidebar_input_settings_and_message_shapes_use_the_actual_ui() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
    let app = AppWindow::new().unwrap();
    app.set_login_visible(false);
    app.show().unwrap();
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("art.png");
    image::RgbaImage::from_pixel(20, 40, image::Rgba([50, 100, 160, 128]))
        .save(&source)
        .unwrap();
    let preferences = directory.path().join("sidebar-image.json");
    std::fs::write(
        &preferences,
        serde_json::json!({"path":source,"enabled":true,"size":120,"opacity":60}).to_string(),
    )
    .unwrap();
    std::fs::write(directory.path().join("incoming-call-size.txt"), "125").unwrap();
    let _sidebar = sidebar_image::setup(&app, preferences.clone());
    let _appearance = appearance::setup(&app, directory.path().to_owned());
    let wait = |checkpoint: &str, ready: &dyn Fn() -> bool| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while !ready() {
            assert!(
                std::time::Instant::now() < deadline,
                "async UI result timed out at {checkpoint}; has_picture={}, incoming_size={}, sidebar_status={}, theme_status={}", app.global::<SidebarImage>().get_has_picture(), app.get_incoming_size_percent(), app.global::<SidebarImage>().get_status(), app.get_theme_status()
            );
            slint::platform::update_timers_and_animations();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    };
    wait(
        "load sidebar artwork and incoming-call preferences",
        &|| {
            app.global::<SidebarImage>().get_has_picture()
                && app.get_incoming_size_percent() == 125.
        },
    );
    assert_eq!(app.global::<SidebarImage>().get_size(), 120.);
    app.global::<SidebarImage>().invoke_remove();
    app.global::<CustomTheme>().set_borderless_messages(true);
    app.global::<CustomTheme>().set_message_alignment(2);
    app.global::<CustomTheme>().invoke_message_style_changed();
    wait("persist sidebar removal and message style", &|| {
        std::fs::read_to_string(&preferences)
            .ok()
            .is_some_and(|s| s.contains("\"enabled\":false"))
            && directory.path().join("message-style.json").exists()
    });
    let value: serde_json::Value = serde_json::from_slice(
        &std::fs::read(directory.path().join("message-style.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(value["alignment"], 2);
    assert_eq!(value["borderless_messages"], true);
    assert!(source.is_file());
    app.global::<CustomTheme>().set_borderless_messages(false);
    let pixels = image::RgbaImage::from_fn(256, 512, |x, y| {
        image::Rgba([30, (y % 200) as u8, 190, if x < 128 { 120 } else { 255 }])
    });
    app.global::<SidebarImage>()
        .set_picture(slint::Image::from_rgba8(
            slint::SharedPixelBuffer::clone_from_slice(pixels.as_raw(), 256, 512),
        ));
    app.global::<SidebarImage>().set_has_picture(true);
    app.global::<SidebarImage>().set_enabled(true);
    for (width, height) in [(1100, 740), (720, 560)] {
        window.set_size(slint::LogicalSize::new(width as f32, height as f32));
        for anchor in 0..3 {
            let ui = app.global::<SidebarImage>();
            ui.set_position(anchor);
            ui.set_size(200.);
            ui.set_offset_x(0.);
            ui.set_offset_y(0.);
            click(&app, 100., 131.);
            assert_eq!(app.get_page(), 0);
            click(&app, 100., 189.);
            assert_eq!(app.get_page(), 1);
            click(&app, 100., 247.);
            assert_eq!(app.get_page(), 2);
        }
        app.set_settings_scroll_position(-760.);
        draw(&window, width, height, &format!("settings-{width}-dark"));
        app.global::<Theme>().set_light(true);
        draw(&window, width, height, &format!("settings-{width}-light"));
        app.global::<Theme>().set_light(false);
        app.set_settings_scroll_position(-1180.);
        draw(&window, width, height, &format!("sidebar-controls-{width}"));
        app.set_page(1);
        app.set_chat_active_id("fixture".into());
        app.set_chat_active_name("Peer".into());
        app.set_profile_preview_name("Local".into());
        app.set_chat_messages(ModelRc::new(VecModel::from(vec![
            ChatMessage {
                id: 1,
                author: "Peer".into(),
                body: "A quoted image".into(),
                reply_label: "Local: original".into(),
                attachment: "picture.png".into(),
                attachment_kind: "image".into(),
                attachment_preview: app.global::<SidebarImage>().get_picture(),
                ..Default::default()
            },
            ChatMessage {
                id: 2,
                outgoing: true,
                body: "Reply".into(),
                receipt: "Read".into(),
                read_label: "Read · 12 Dec 20:35".into(),
                ..Default::default()
            },
        ])));
        app.set_chat_draft("".into());
        click(&app, width as f32 / 2. + 60., height as f32 - 50.);
        for event in [
            WindowEvent::KeyPressed { text: "a".into() },
            WindowEvent::KeyReleased { text: "a".into() },
        ] {
            app.window().dispatch_event(event);
        }
        assert_eq!(
            app.get_chat_draft(),
            "a",
            "the actual composer must receive keyboard input"
        );
        app.set_chat_reply_label("Peer: original".into());
        app.set_chat_typing_name("Peer".into());
        for alignment in 0..3 {
            app.global::<CustomTheme>().set_message_alignment(alignment);
            app.global::<CustomTheme>()
                .set_borderless_messages(alignment == 2);
            slint::platform::update_timers_and_animations();
            app.set_chat_scroll_revision(100 + alignment);
            slint::platform::update_timers_and_animations();
            draw(&window, width, height, &format!("chat-{width}-{alignment}"));
        }
        app.set_chat_browse_mode(1);
        draw(&window, width, height, &format!("chat-search-empty-{width}"));
        app.set_chat_browse_items(ModelRc::new(VecModel::from(vec![
            ChatBrowseItem {
                conversation: "fixture".into(), key: "1".into(),
                title: "Here’s the updated design".into(), detail: "Peer · Dec 7 · 15:59".into(),
                ..Default::default()
            },
            ChatBrowseItem {
                conversation: "fixture".into(), key: "2".into(),
                title: "design-notes.pdf".into(), detail: "Local · Dec 7 · 14:36".into(),
                ..Default::default()
            },
        ])));
        app.set_chat_browse_more(true);
        draw(&window, width, height, &format!("chat-search-results-{width}"));
        app.set_chat_browse_mode(2);
        draw(&window, width, height, &format!("chat-shared-{width}-dark"));
        app.global::<Theme>().set_light(true);
        draw(&window, width, height, &format!("chat-shared-{width}-light"));
        app.set_chat_browse_mode(4);
        let pixels = slint::SharedPixelBuffer::clone_from_slice(&[50u8, 100, 160, 255].repeat(100 * 62), 100, 62);
        let preview = slint::Image::from_rgba8(pixels);
        app.set_chat_browse_items(ModelRc::new(VecModel::from(vec![
            ChatBrowseItem {
                title: "screenshot.png".into(), detail: "Peer · Dec 7 · 15:59".into(),
                media_kind: "image".into(), preview: preview.clone(),
                ..Default::default()
            },
            ChatBrowseItem {
                title: "recording.mp4".into(), detail: "Local · Dec 7 · 14:36".into(),
                media_kind: "video".into(), preview,
                ..Default::default()
            },
            ChatBrowseItem {
                title: "voice.ogg".into(), detail: "Peer · Dec 7 · 14:10".into(),
                media_kind: "audio".into(),
                ..Default::default()
            },
        ])));
        draw(&window, width, height, &format!("chat-media-{width}-light"));
        app.global::<Theme>().set_light(false);
        draw(&window, width, height, &format!("chat-media-{width}-dark"));
        app.set_chat_browse_mode(0);
        app.set_chat_browse_items(ModelRc::default());
        app.set_chat_browse_more(false);
        app.set_incoming_preview(true);
        app.set_incoming_size_percent(150.);
        draw(&window, width, height, &format!("incoming-{width}"));
        click(&app, width as f32 / 2. + 90., height as f32 / 2. + 80.);
        assert!(!app.get_incoming_preview());
    }
}
