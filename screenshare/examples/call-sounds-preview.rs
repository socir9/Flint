#[path = "../src/process.rs"]
pub mod process;
use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, WindowAdapter,
    },
    ComponentHandle,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};
slint::include_modules!();
#[path = "../src/call_sounds.rs"]
mod call_sounds;
#[path = "../src/chat.rs"]
pub mod chat;
use chat::{Attachment, ChatBackend, ChatEvent, Contact, FriendRequest, Message};
struct Unanswered(Rc<Cell<usize>>);
impl ChatBackend for Unanswered {
    fn contacts(&self) -> Vec<Contact> {
        chat::DemoBackend::new().contacts()
    }
    fn start_call(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn end_call(&mut self, _: &str) -> Result<(), String> {
        self.0.set(self.0.get() + 1);
        Ok(())
    }
    fn messages(&self, _: &str) -> Vec<Message> {
        vec![]
    }
    fn mark_read(&mut self, _: &str) {}
    fn apply_event(&mut self, _: ChatEvent) -> Result<(), String> {
        Ok(())
    }
    fn add_contact(&mut self, _: &str) -> Result<String, String> {
        Err("test".into())
    }
    fn add_friend(&mut self, _: FriendRequest) -> Result<String, String> {
        Err("test".into())
    }
    fn send(&mut self, _: &str, _: &str, _: Option<Attachment>) -> Result<(), String> {
        Err("test".into())
    }
    fn edit(&mut self, _: &str, _: i32, _: &str) -> Result<(), String> {
        Err("test".into())
    }
    fn delete(&mut self, _: &str, _: i32) -> Result<(), String> {
        Err("test".into())
    }
}
struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
fn pump(ms: u64) {
    let until = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
        slint::platform::update_timers_and_animations();
    }
}
fn render(window: &MinimalSoftwareWindow, path: &str) {
    let size = window.window().size();
    let mut pixels = vec![slint::Rgb8Pixel::default(); size.width as usize * size.height as usize];
    window.window().request_redraw();
    window.draw_if_needed(|r| {
        r.render(&mut pixels, size.width as usize);
    });
    let mut output = format!("P6\n{} {}\n255\n", size.width, size.height).into_bytes();
    for pixel in pixels {
        output.extend_from_slice(&[pixel.r, pixel.g, pixel.b]);
    }
    std::fs::write(path, output).unwrap();
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone())))?;
    let app = AppWindow::new()?;
    window.set_size(slint::LogicalSize::new(1000.0, 740.0));
    app.show()?;
    let sounds = Rc::new(RefCell::new(Vec::new()));
    let trace = sounds.clone();
    app.on_call_sound(move |sound| trace.borrow_mut().push(sound));
    let ends = Rc::new(Cell::new(0));
    let runtime = chat::setup_with_backend(&app, Box::new(Unanswered(ends.clone())));
    app.invoke_start_clicked();
    app.invoke_call_requested("alex".into());
    assert_eq!(*sounds.borrow(), vec![1]);
    pump(29_500);
    assert!(app.get_call_active());
    pump(800);
    assert!(!app.get_call_active());
    assert_eq!(ends.get(), 1);
    assert!(app.get_call_result().contains("alex didn’t answer"));
    assert_eq!(*sounds.borrow(), vec![1, 3]);
    render(&window, "/tmp/flint-unanswered.ppm");
    pump(100);
    assert_eq!(ends.get(), 1);
    app.invoke_start_clicked();
    app.invoke_call_requested("alex".into());
    assert!(app.get_call_result().is_empty());
    app.invoke_call_ended();
    assert_eq!(*sounds.borrow(), vec![1, 3, 1, 2]);
    drop(runtime);
    let _runtime = chat::setup(&app);
    app.invoke_start_clicked();
    app.invoke_call_requested("alex".into());
    pump(2200);
    assert!(app.get_call_connected());
    assert_eq!(sounds.borrow().last(), Some(&0));
    app.invoke_call_ended();
    assert_eq!(sounds.borrow().last(), Some(&2));
    // Smoke-test real player lifecycle with SDL's silent driver.
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let playback = call_sounds::setup(&app);
    app.invoke_call_sound(1);
    pump(2400); // includes one ringtone repeat
    app.invoke_call_sound(0);
    pump(100);
    app.invoke_call_sound(2);
    pump(100);
    app.invoke_call_sound(3);
    pump(100);
    drop(playback);
    println!(
        "30-second timeout, retry, answer/hang-up sound transitions and player cleanup passed."
    );
    Ok(())
}
#[path = "support/profile.rs"]
mod profile;
