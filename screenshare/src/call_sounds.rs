use slint::ComponentHandle;
use std::{
    path::Path,
    process::{Child, Stdio},
    sync::mpsc,
    time::Duration,
};

// Bundled so installed builds do not depend on the working directory.
const RING: &[u8] = include_bytes!("../ring.mp3");
const END: &[u8] = include_bytes!("../callend.mp3");
const BUSY: &[u8] = include_bytes!("../busy.mp3");
#[path = "sound_settings.rs"]
pub mod settings;
enum Event {
    Sound(i32, f32),
    Volume(f32),
    Shutdown,
}
pub struct Runtime {
    sender: mpsc::Sender<Event>,
    worker: Option<std::thread::JoinHandle<()>>,
}
impl Drop for Runtime {
    fn drop(&mut self) {
        let _ = self.sender.send(Event::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
pub fn setup(app: &crate::AppWindow) -> Runtime {
    setup_with_preferences(app, settings::defaults())
}
pub fn setup_with_preferences(
    app: &crate::AppWindow,
    preferences: settings::Preferences,
) -> Runtime {
    let (sender, receiver) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        if let Err(error) = run(receiver, preferences) {
            eprintln!("Call sounds could not play (ffplay required): {error}");
        }
    });
    let weak = app.as_weak();
    let events = sender.clone();
    app.on_call_sound(move |sound| {
        if let Some(app) = weak.upgrade() {
            let _ = events.send(Event::Sound(sound, app.get_app_volume()));
        }
    });
    let weak = app.as_weak();
    let events = sender.clone();
    app.on_app_sound_volume_changed(move || {
        if let Some(app) = weak.upgrade() {
            let _ = events.send(Event::Volume(app.get_app_volume()));
        }
    });
    Runtime {
        sender,
        worker: Some(worker),
    }
}
fn stop(player: &mut Option<Child>) {
    if let Some(mut child) = player.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}
fn play(path: &Path, volume: f32) -> std::io::Result<Child> {
    crate::process::command("ffplay")
        .args(["-nodisp", "-autoexit", "-loglevel", "quiet", "-volume"])
        .arg(volume.clamp(0.0, 100.0).round().to_string())
        .arg("-i")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
}
fn run(receiver: mpsc::Receiver<Event>, preferences: settings::Preferences) -> std::io::Result<()> {
    // create_dir gives this worker exclusive ownership; never overwrite another
    // process's files or follow a pre-existing temporary path.
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let folder =
        std::env::temp_dir().join(format!("flint-call-sounds-{}-{stamp}", std::process::id()));
    std::fs::create_dir(&folder)?;
    let result = (|| {
        for (name, data) in [("ring.mp3", RING), ("callend.mp3", END), ("busy.mp3", BUSY)] {
            std::fs::write(folder.join(name), data)?;
        }
        let mut player = None;
        let mut ringing = false;
        let mut volume = 100.0;
        let mut warned = false;
        loop {
            match receiver.recv_timeout(Duration::from_millis(25)) {
                Ok(Event::Sound(sound, gain)) => {
                    stop(&mut player);
                    ringing = sound == 1;
                    volume = gain;
                    let file = match sound {
                        1 => Some("ring.mp3"),
                        2 => Some("callend.mp3"),
                        3 => Some("busy.mp3"),
                        _ => None,
                    };
                    if let Some(file) = file.filter(|_| volume > 0.0) {
                        let path = match sound {
                            1 => settings::selected(&preferences, 1),
                            3 => settings::selected(&preferences, 2),
                            _ => None,
                        }
                        .unwrap_or_else(|| folder.join(file));
                        match play(&path, volume) {
                            Ok(child) => player = Some(child),
                            Err(error) => {
                                ringing = false;
                                if !warned {
                                    eprintln!("Call sound playback failed: {error}");
                                    warned = true;
                                }
                            }
                        }
                    }
                }
                Ok(Event::Volume(gain)) => {
                    volume = gain.clamp(0.0, 100.0);
                    if ringing {
                        stop(&mut player);
                    }
                }
                Ok(Event::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            if let Some(child) = player.as_mut() {
                match child.try_wait() {
                    Ok(Some(status)) => {
                        player = None;
                        if !status.success() {
                            ringing = false;
                        }
                    }
                    Err(_) => {
                        stop(&mut player);
                        ringing = false;
                    }
                    Ok(None) => {}
                }
            }
            if ringing && volume > 0.0 && player.is_none() {
                let path =
                    settings::selected(&preferences, 1).unwrap_or_else(|| folder.join("ring.mp3"));
                match play(&path, volume) {
                    Ok(child) => player = Some(child),
                    Err(_) => ringing = false,
                }
            }
        }
        stop(&mut player);
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(folder);
    result
}
