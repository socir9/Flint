use crate::call_sounds::settings;
use slint::ComponentHandle;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::mpsc;

const SOUND: &[u8] = include_bytes!("../notification-sound.mp3");

/// Keep audio decoding and playback off the UI thread. The bounded queue and
/// drain coalesce message bursts rather than stacking sounds over one another.
pub fn setup(app: &crate::AppWindow, preferences: settings::Preferences) {
    let (sender, receiver) = mpsc::sync_channel::<(Option<PathBuf>, f32)>(1);
    std::thread::spawn(move || {
        let mut reported_error = false;
        while let Ok((path, volume)) = receiver.recv() {
            if let Err(error) = play(path.as_deref(), volume) {
                if !reported_error {
                    eprintln!("Notification sound could not play (ffplay required): {error}");
                    reported_error = true;
                }
            }
            while receiver.try_recv().is_ok() {}
        }
    });
    let weak = app.as_weak();
    app.on_chat_notification(move || {
        if let Some(app) = weak.upgrade() {
            let volume = app.get_app_volume().clamp(0.0, 100.0);
            if volume > 0.0 {
                let _ = sender.try_send((settings::selected(&preferences, 0), volume));
            }
        }
    });
}

fn play(custom: Option<&Path>, volume: f32) -> std::io::Result<()> {
    if let Some(path) = custom.filter(|path| path.is_file()) {
        let status = crate::process::command("ffplay")
            .args(["-volume", &volume.round().to_string()])
            .args(["-nodisp", "-autoexit", "-loglevel", "quiet", "-i"])
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?;
        return if status.success() {
            Ok(())
        } else {
            Err(std::io::Error::other("audio player exited unsuccessfully"))
        };
    }
    let mut player = crate::process::command("ffplay")
        .args(["-volume", &volume.round().to_string()])
        .args(["-nodisp", "-autoexit", "-loglevel", "quiet", "-i", "pipe:0"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let written = player.stdin.take().unwrap().write_all(SOUND);
    let status = player.wait()?;
    written?;
    if !status.success() {
        return Err(std::io::Error::other("audio player exited unsuccessfully"));
    }
    Ok(())
}
