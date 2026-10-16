//! Consented playback capture. Only permitted applications are mixed.
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
#[cfg(windows)]
#[path = "screen_audio_windows.rs"]
mod platform;
#[cfg(target_os = "linux")]
#[path = "screen_audio_linux.rs"]
mod platform;
#[path = "screen_audio_policy.rs"]
mod policy;
pub struct Capture {
    pub samples: mpsc::Receiver<Vec<i16>>,
    pub done: tokio::sync::oneshot::Receiver<()>,
}
pub async fn start(stop: CancellationToken) -> Result<Capture, String> {
    let (tx, samples) = mpsc::channel(4);
    let (ready, started) = tokio::sync::oneshot::channel();
    let (finished, done) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        platform::capture(stop, tx, ready);
        let _ = finished.send(());
    });
    started
        .await
        .map_err(|_| "Screen audio capture stopped during startup.".to_string())??;
    Ok(Capture { samples, done })
}
