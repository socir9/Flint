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
    let mut pixels = vec![slint::Rgb8Pixel::default(); width * height];
    window.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, width);
    });
    let mut data = format!("P6\n{width} {height}\n255\n").into_bytes();
    for pixel in pixels {
        data.extend_from_slice(&[pixel.r, pixel.g, pixel.b]);
    }
    let directory =
        std::env::temp_dir().join(format!("screenshare-chat-preview-{}", std::process::id()));
    std::fs::create_dir_all(&directory)?;
    let name = std::path::Path::new(path)
        .file_name()
        .ok_or("Missing fixture artifact name")?;
    std::fs::write(directory.join(name), data)?;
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
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let clipboard = Rc::new(RefCell::new(String::new()));
    slint::platform::set_platform(Box::new(Headless(window.clone(), clipboard.clone())))?;
    let app = AppWindow::new()?;
    let runtime = chat::setup(&app);
    let notifications = Rc::new(std::cell::Cell::new(0));
    let count = notifications.clone();
    app.on_chat_notification(move || count.set(count.get() + 1));
    app.set_page(1);
    window.set_size(slint::LogicalSize::new(1200.0, 800.0));
    app.show()?;
    render(&window, 1200, 800, "/tmp/shareview-chat.ppm")?;
    assert_eq!(app.get_chat_messages().row_count(), 6);
    click(&app, 1158.0, 446.0);
    render(&window, 1200, 800, "/tmp/shareview-chat-menu.ppm")?;
    click(&app, 1050.0, 543.0);
    assert_eq!(*clipboard.borrow(), "sharing now");
    click(&app, 1080.0, 750.0);
    render(&window, 1200, 800, "/tmp/shareview-chat-emoji.ppm")?;
    click(&app, 910.0, 653.0);
    assert_eq!(app.get_chat_draft(), "😀");
    app.set_chat_draft("".into());
    app.invoke_chat_draft_updated("".into());
    click(&app, 425.0, 182.0);
    render(&window, 1200, 800, "/tmp/shareview-chat-incoming-menu.ppm")?;
    click(&app, 450.0, 280.0);
    render(&window, 1200, 800, "/tmp/shareview-chat-hidden.ppm")?;
    assert_eq!(app.get_chat_messages().row_count(), 5);
    assert!(!app.get_chat_messages().iter().any(|m| m.id == 1));
    click(&app, 450.0, 64.0);
    assert_eq!(app.get_chat_active_id(), "mika");
    render(&window, 1200, 800, "/tmp/shareview-chat-mika.ppm")?;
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
    render(&window, 720, 560, "/tmp/shareview-chat-small.ppm")?;
    app.invoke_chat_send_message("A longer message with several lines that should wrap cleanly inside the bubble without overlapping the avatar, toolbar, or sidebar. 😀".into());
    render(&window, 720, 560, "/tmp/shareview-chat-long.ppm")?;
    click(&app, 668.0, 64.0);
    assert!(app.get_chat_friend_open());
    render(&window, 720, 560, "/tmp/shareview-chat-add.ppm")?;
    click(&app, 350.0, 326.0);
    app.window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed {
            text: "bad username".into(),
        });
    click(&app, 544.0, 432.0);
    assert!(app.get_chat_friend_open());
    assert!(!app.get_chat_friend_error().is_empty());
    render(&window, 720, 560, "/tmp/shareview-chat-add-error.ppm")?;
    click(&app, 478.0, 220.0);
    assert!(app.get_chat_friend_error().is_empty());
    app.window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed {
            text: "shareview://friend/ren".into(),
        });
    render(&window, 720, 560, "/tmp/shareview-chat-add-link.ppm")?;
    click(&app, 544.0, 432.0);
    assert!(!app.get_chat_friend_open());
    assert_eq!(app.get_chat_active_name(), "ren");
    click(&app, 668.0, 64.0);
    app.window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed { text: "sam".into() });
    render(&window, 720, 560, "/tmp/shareview-chat-add-typed.ppm")?;
    click(&app, 544.0, 432.0);
    assert!(!app.get_chat_friend_open());
    assert_eq!(app.get_chat_active_name(), "sam");
    assert_eq!(app.get_chat_contacts().row_count(), 5);
    assert_eq!(app.get_chat_messages().row_count(), 0);
    render(&window, 720, 560, "/tmp/shareview-chat-empty.ppm")?;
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
        time: "12:30 PM".into(),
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
    Ok(())
}
