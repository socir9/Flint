#[path = "support/outputs.rs"]
mod preview_outputs;
#[path = "support/profile.rs"]
mod profile;
#[path = "../src/process.rs"]
pub mod process;
use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, WindowAdapter,
    },
    ComponentHandle, Model,
};
use std::{cell::RefCell, rc::Rc};
slint::include_modules!();
#[path = "../src/chat.rs"]
pub mod chat;
struct Headless(Rc<MinimalSoftwareWindow>, Rc<RefCell<String>>);
impl Platform for Headless {
    fn set_clipboard_text(&self, text: &str, _: slint::platform::Clipboard) {
        *self.1.borrow_mut() = text.into();
    }
    fn clipboard_text(&self, _: slint::platform::Clipboard) -> Option<String> {
        Some(self.1.borrow().clone())
    }
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
fn render(
    window: &MinimalSoftwareWindow,
    width: usize,
    height: usize,
    path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    window.window().request_redraw();
    let mut pixels = vec![slint::Rgb8Pixel::default(); width * height];
    window.window().request_redraw();
    window.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, width);
    });
    let mut data = format!("P6\n{width} {height}\n255\n").into_bytes();
    for pixel in pixels {
        data.extend_from_slice(&[pixel.r, pixel.g, pixel.b]);
    }
    preview_outputs::save(path, &data)?;
    Ok(())
}
fn click(app: &AppWindow, x: f32, y: f32) {
    let position = slint::LogicalPosition::new(x, y);
    app.window()
        .dispatch_event(slint::platform::WindowEvent::PointerMoved { position });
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
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var_os("FLINT_CHAT_NATIVE").is_some() {
        let app = AppWindow::new()?;
        let _runtime = chat::setup(&app);
        app.set_page(1);
        app.window()
            .set_size(slint::LogicalSize::new(1200.0, 800.0));
        app.show()?;
        let weak = app.as_weak();
        slint::Timer::single_shot(std::time::Duration::from_millis(200), move || {
            slint::invoke_from_event_loop(move || {
                let app = weak.upgrade().unwrap();
                app.invoke_chat_edit_message(4);
                assert!(app.get_chat_editing());
                let weak = app.as_weak();
                slint::Timer::single_shot(std::time::Duration::from_millis(100), move || {
                    slint::invoke_from_event_loop(move || {
                        let app = weak.upgrade().unwrap();
                        app.window()
                            .dispatch_event(slint::platform::WindowEvent::KeyPressed {
                                text: "native edit saved".into(),
                            });
                        assert_eq!(app.get_chat_draft(), "native edit saved");
                        app.window()
                            .dispatch_event(slint::platform::WindowEvent::KeyPressed {
                                text: slint::platform::Key::Return.into(),
                            });
                        assert!(!app.get_chat_editing());
                        assert!(app
                            .get_chat_messages()
                            .iter()
                            .any(|m| m.id == 4 && m.body == "native edit saved"));
                        app.invoke_chat_send_message("Color test 😀 :smile: 👍🏽 ❤️ 🚀".into());
                        assert!(app
                            .get_chat_messages()
                            .iter()
                            .any(|m| m.body == "Color test 😀 😄 👍🏽 ❤️ 🚀" && !m.emoji_only));
                        app.invoke_chat_send_message("👍🏽".into());
                        assert!(app
                            .get_chat_messages()
                            .iter()
                            .any(|m| m.body == "👍🏽" && m.emoji_only));
                        app.set_chat_draft("Draft 😀 😄 👍🏽 ❤️ 🚀".into());
                        let snapshot = app.window().take_snapshot().unwrap();
                        let mut output =
                            format!("P6\n{} {}\n255\n", snapshot.width(), snapshot.height())
                                .into_bytes();
                        for pixel in snapshot.as_slice() {
                            output.extend_from_slice(&[pixel.r, pixel.g, pixel.b]);
                        }
                        std::fs::write("/tmp/flint-chat-sent-emoji.ppm", output).unwrap();
                        click(&app, 1080.0, 750.0);
                        let snapshot = app.window().take_snapshot().unwrap();
                        let mut output =
                            format!("P6\n{} {}\n255\n", snapshot.width(), snapshot.height())
                                .into_bytes();
                        for pixel in snapshot.as_slice() {
                            output.extend_from_slice(&[pixel.r, pixel.g, pixel.b]);
                        }
                        std::fs::write("/tmp/flint-chat-native.ppm", output).unwrap();
                        slint::quit_event_loop().unwrap();
                    })
                    .unwrap();
                });
            })
            .unwrap();
        });
        slint::run_event_loop()?;
        return Ok(());
    }
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let clipboard = Rc::new(RefCell::new(String::new()));
    slint::platform::set_platform(Box::new(Headless(window.clone(), clipboard.clone())))?;
    let app = AppWindow::new()?;
    let emoji_path =
        std::env::temp_dir().join(format!("flint-emoji-check-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&emoji_path);
    let runtime = chat::setup(&app);
    chat::emoji::setup_at(&app, emoji_path.clone());
    let notifications = Rc::new(std::cell::Cell::new(0));
    let count = notifications.clone();
    app.on_chat_notification(move |author, body| {
        assert_eq!(author.as_str(), "sam");
        assert_eq!(body.as_str(), "Notification check");
        count.set(count.get() + 1);
    });
    app.set_page(1);
    window.set_size(slint::LogicalSize::new(1200.0, 800.0));
    app.show()?;
    render(&window, 1200, 800, "/tmp/flint-chat.ppm")?;
    assert_eq!(app.get_chat_messages().row_count(), 6);
    click(&app, 1151.0, 590.0);
    render(&window, 1200, 800, "/tmp/flint-chat-menu.ppm")?;
    click(&app, 1050.0, 645.0);
    assert!(
        app.get_chat_editing(),
        "Edit menu must open composer edit mode"
    );
    assert_eq!(app.get_chat_draft(), "sharing now");
    std::thread::sleep(std::time::Duration::from_millis(5));
    slint::platform::update_timers_and_animations();
    app.window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed {
            text: "edited via menu".into(),
        });
    assert_eq!(app.get_chat_draft(), "edited via menu");
    app.window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed {
            text: slint::platform::Key::Return.into(),
        });
    assert!(!app.get_chat_editing());
    assert!(app
        .get_chat_messages()
        .iter()
        .any(|m| m.id == 4 && m.body == "edited via menu" && m.edited));
    app.invoke_chat_edit_message(4);
    app.invoke_chat_send_message("sharing now".into());
    app.set_chat_draft("unsent before editing".into());
    app.invoke_chat_draft_updated("unsent before editing".into());
    app.invoke_chat_edit_message(4);
    app.invoke_chat_cancel_edit();
    assert_eq!(app.get_chat_draft(), "unsent before editing");
    app.set_chat_draft("".into());
    app.invoke_chat_draft_updated("".into());
    render(&window, 1200, 800, "/tmp/flint-chat-after-edit.ppm")?;
    click(&app, 1151.0, 590.0);
    click(&app, 1050.0, 689.0);
    assert_eq!(*clipboard.borrow(), "sharing now");
    click(&app, 1080.0, 750.0);
    render(&window, 1200, 800, "/tmp/flint-chat-emoji.ppm")?;
    click(&app, 812.0, 451.0);
    assert_eq!(app.get_chat_draft(), "😀");
    std::thread::sleep(std::time::Duration::from_millis(5));
    slint::platform::update_timers_and_animations();
    app.window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed { text: "!".into() });
    assert_eq!(app.get_chat_draft(), "😀!");
    click(&app, 1080.0, 750.0);
    app.global::<EmojiPicker>().set_query(":thumbsup:".into());
    app.global::<EmojiPicker>().set_tone(3);
    app.global::<EmojiPicker>().invoke_refresh();
    render(&window, 1200, 800, "/tmp/flint-chat-emoji-search.ppm")?;
    assert_eq!(
        app.global::<EmojiPicker>()
            .get_results()
            .row_data(0)
            .unwrap()
            .glyph,
        "👍🏽"
    );
    click(&app, 812.0, 451.0);
    assert_eq!(app.get_chat_draft(), "😀!👍🏽");
    app.set_chat_draft("aéb".into());
    app.invoke_chat_draft_updated("aéb".into());
    app.invoke_chat_insert_emoji("👍🏽".into(), 1, 3);
    assert_eq!(app.get_chat_draft(), "a👍🏽b");
    app.set_chat_draft("".into());
    app.invoke_chat_draft_updated("".into());
    let recent: serde_json::Value = serde_json::from_slice(&std::fs::read(&emoji_path)?)?;
    assert_eq!(recent["recent"][0], "👍🏽");
    assert_eq!(recent["tone"], 3);
    chat::emoji::setup_at(&app, emoji_path.clone());
    app.global::<EmojiPicker>().set_category(0);
    app.global::<EmojiPicker>().set_query("".into());
    app.global::<EmojiPicker>().invoke_refresh();
    assert_eq!(
        app.global::<EmojiPicker>()
            .get_results()
            .row_data(0)
            .unwrap()
            .glyph,
        "👍🏽"
    );
    app.set_chat_draft("".into());
    app.invoke_chat_draft_updated("".into());
    click(&app, 396.0, 222.0);
    render(&window, 1200, 800, "/tmp/flint-chat-incoming-menu.ppm")?;
    click(&app, 450.0, 320.0);
    render(&window, 1200, 800, "/tmp/flint-chat-hidden.ppm")?;
    assert_eq!(app.get_chat_messages().row_count(), 5);
    assert!(!app.get_chat_messages().iter().any(|m| m.id == 1));
    click(&app, 450.0, 64.0);
    assert_eq!(app.get_chat_active_id(), "mika");
    render(&window, 1200, 800, "/tmp/flint-chat-mika.ppm")?;
    click(&app, 500.0, 750.0);
    app.window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed {
            text: "Hello mika".into(),
        });
    assert_eq!(app.get_chat_draft(), "Hello mika");
    click(&app, 1143.0, 750.0);
    assert_eq!(app.get_chat_messages().row_count(), 3);
    assert_eq!(
        app.get_chat_messages().row_data(2).unwrap().body,
        "Hello mika"
    );
    assert_eq!(app.get_chat_draft(), "");
    app.invoke_chat_edit_message(app.get_chat_messages().row_data(2).unwrap().id);
    assert!(app.get_chat_editing());
    app.invoke_chat_send_message("Edited greeting".into());
    assert_eq!(
        app.get_chat_messages().row_data(2).unwrap().body,
        "Edited greeting"
    );
    assert!(app.get_chat_messages().row_data(2).unwrap().edited);
    let id = app.get_chat_messages().row_data(2).unwrap().id;
    app.invoke_chat_delete_message(id);
    assert_eq!(app.get_chat_messages().row_count(), 2);
    runtime.events.send(chat::ChatEvent::PresenceChanged {
        contact_id: "mika".into(),
        presence: chat::Presence::Online,
    })?;
    std::thread::sleep(std::time::Duration::from_millis(60));
    slint::platform::update_timers_and_animations();
    assert_eq!(
        app.get_chat_contacts().row_data(1).unwrap().presence,
        "online"
    );
    app.invoke_chat_select_contact("alex".into());
    window.set_size(slint::LogicalSize::new(720.0, 560.0));
    render(&window, 720, 560, "/tmp/flint-chat-small.ppm")?;
    app.invoke_chat_send_message("A longer message with several lines that should wrap cleanly inside the bubble without overlapping the avatar, toolbar, or sidebar. 😀".into());
    render(&window, 720, 560, "/tmp/flint-chat-long.ppm")?;
    click(&app, 668.0, 64.0);
    assert!(app.get_chat_friend_open());
    render(&window, 720, 560, "/tmp/flint-chat-add.ppm")?;
    click(&app, 350.0, 326.0);
    app.window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed {
            text: "bad username".into(),
        });
    click(&app, 544.0, 432.0);
    assert!(app.get_chat_friend_open());
    assert!(!app.get_chat_friend_error().is_empty());
    render(&window, 720, 560, "/tmp/flint-chat-add-error.ppm")?;
    click(&app, 478.0, 220.0);
    assert!(app.get_chat_friend_error().is_empty());
    app.window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed {
            text: "flint://friend/ren".into(),
        });
    render(&window, 720, 560, "/tmp/flint-chat-add-link.ppm")?;
    click(&app, 544.0, 432.0);
    assert!(!app.get_chat_friend_open());
    assert_eq!(app.get_chat_active_name(), "ren");
    click(&app, 668.0, 64.0);
    app.window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed { text: "sam".into() });
    render(&window, 720, 560, "/tmp/flint-chat-add-typed.ppm")?;
    click(&app, 544.0, 432.0);
    assert!(!app.get_chat_friend_open());
    assert_eq!(app.get_chat_active_name(), "sam");
    assert_eq!(app.get_chat_contacts().row_count(), 5);
    assert_eq!(app.get_chat_messages().row_count(), 0);
    render(&window, 720, 560, "/tmp/flint-chat-empty.ppm")?;
    click(&app, 668.0, 64.0);
    assert!(app.get_chat_friend_open());
    app.window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed {
            text: slint::platform::Key::Escape.into(),
        });
    assert!(!app.get_chat_friend_open());
    click(&app, 668.0, 64.0);
    click(&app, 425.0, 432.0);
    assert!(!app.get_chat_friend_open());
    assert_eq!(notifications.get(), 0);
    let mut incoming = chat::Message {
        id: 500,
        conversation: app.get_chat_active_id().to_string(),
        author: "sam".into(),
        body: "Notification check".into(),
        time: "12:30".into(),
        sent_at: None,
        outgoing: false,
        edited: false,
        attachment: None,
    };
    runtime
        .events
        .send(chat::ChatEvent::MessageUpsert(incoming.clone()))?;
    runtime
        .events
        .send(chat::ChatEvent::MessageUpsert(incoming.clone()))?;
    incoming.edited = true;
    runtime
        .events
        .send(chat::ChatEvent::MessageUpsert(incoming.clone()))?;
    incoming.id = 501;
    incoming.edited = false;
    incoming.outgoing = true;
    runtime
        .events
        .send(chat::ChatEvent::MessageUpsert(incoming.clone()))?;
    incoming.id = 502;
    incoming.outgoing = false;
    incoming.conversation = "missing".into();
    runtime
        .events
        .send(chat::ChatEvent::MessageUpsert(incoming))?;
    std::thread::sleep(std::time::Duration::from_millis(60));
    slint::platform::update_timers_and_animations();
    assert_eq!(notifications.get(), 1);
    println!("Verified chat interactions, incoming notification deduplication, and rendering at 1200×800 and 720×560.");
    app.invoke_chat_send_message("hello :smile: :+1:".into());
    assert!(app
        .get_chat_messages()
        .iter()
        .any(|m| m.body == "hello 😄 👍🏽"));
    let _ = std::fs::remove_file(emoji_path);
    Ok(())
}
