//! Full-band microphone PCM, without the device track's forced AGC/NS.
use libwebrtc::{
    audio_frame::AudioFrame,
    audio_source::{native::NativeAudioSource, AudioSourceOptions},
};
use std::{
    borrow::Cow,
    process::Stdio,
    sync::{
        atomic::{AtomicU32, Ordering},
        Arc, Mutex,
    },
};
use tokio::{io::AsyncReadExt, sync::watch};
use tokio_util::sync::CancellationToken;
#[derive(Clone, PartialEq)]
struct Selection {
    id: String,
    name: String,
    muted: bool,
}
/// One 10 ms block of local input. A slow test player must never stall the call.
pub type Monitor = std::sync::mpsc::Receiver<[i16; 480]>;
#[derive(Default, Clone)]
struct Tap(Arc<Mutex<Option<std::sync::mpsc::SyncSender<[i16; 480]>>>>);
impl Tap {
    fn listen(&self) -> Monitor {
        let (sender, receiver) = std::sync::mpsc::sync_channel(4);
        *self.0.lock().unwrap() = Some(sender);
        receiver
    }

    fn offer(&self, samples: &[i16]) {
        let Ok(mut slot) = self.0.try_lock() else { return };
        if let Some(sender) = slot.as_ref() {
            if let Ok(frame) = samples.try_into() {
                if matches!(sender.try_send(frame), Err(std::sync::mpsc::TrySendError::Disconnected(_))) {
                    *slot = None;
                }
            }
        }
    }
}

pub struct Microphone {
    tap: Tap,
    selection: watch::Sender<Selection>,
    gain: Arc<AtomicU32>,
    status: Arc<Mutex<String>>,
    stop: CancellationToken,
    processing: Arc<Mutex<crate::microphone_processing::Processor>>,
}
impl Drop for Microphone {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}
pub fn source() -> NativeAudioSource {
    NativeAudioSource::new(
        AudioSourceOptions {
            // Processing runs explicitly on PCM, with the actual render reference.
            echo_cancellation: false,
            noise_suppression: false,
            auto_gain_control: false,
        },
        48000,
        1,
        0,
    )
}
fn scale(samples: &mut [i16], gain: f32) {
    let gain = if gain.is_finite() {
        gain.clamp(0.0, 1.0)
    } else {
        0.0
    };
    for value in samples {
        *value = (*value as f32 * gain).round() as i16;
    }
}
fn input_gain(volume: f32) -> f32 {
    if volume.is_finite() {
        volume.clamp(0.0, 100.0) / 100.0
    } else {
        0.0
    }
}
async fn command(selection: &Selection) -> Result<tokio::process::Command, String> {
    let mut command = tokio::process::Command::from(crate::process::command("ffmpeg"));
    command.args(["-nostdin", "-v", "error"]);
    #[cfg(test)]
    if selection.id == "owned-synthetic-unavailable" {
        return Err("Owned synthetic input unavailable".into());
    }
    #[cfg(test)]
    if selection.id == "owned-synthetic-sine" {
        command
            .args([
                "-re",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=1000:sample_rate=48000",
                "-ac",
                "1",
                "-f",
                "s16le",
                "pipe:1",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        return Ok(command);
    }
    #[cfg(windows)]
    {
        // Refuse ambiguous friendly names rather than quietly recording a
        // different microphone with the same name.
        command
            .args(["-f", "dshow", "-audio_buffer_size", "20", "-i"])
            .arg(format!("audio={}", selection.name));
    }
    #[cfg(target_os = "linux")]
    {
        // The call resolves the exact Pulse source before start and on changes.
        // Never substitute another device with the same display name.
        let source = selection.id.as_str();
        command.args([
            "-f",
            "pulse",
            "-sample_rate",
            "48000",
            "-channels",
            "1",
            "-fragment_size",
            "960",
            "-i",
            source,
        ]);
    }
    command
        .args([
            "-ac",
            "1",
            "-ar",
            "48000",
            "-f",
            "s16le",
            "-flush_packets",
            "1",
            "pipe:1",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    Ok(command)
}

async fn wait_for_selection(
    settings: &mut watch::Receiver<Selection>,
    stop: &CancellationToken,
) -> bool {
    tokio::select! {
        biased;
        _ = stop.cancelled() => false,
        next = settings.changed() => next.is_ok(),
    }
}

async fn while_current<T>(
    settings: &mut watch::Receiver<Selection>,
    stop: &CancellationToken,
    operation: impl std::future::Future<Output = T>,
) -> Option<T> {
    tokio::select! {
        biased;
        _ = stop.cancelled() => None,
        _ = settings.changed() => None,
        result = operation => Some(result),
    }
}

impl Microphone {
    pub fn monitor(&self) -> Option<Monitor> {
        (!self.stop.is_cancelled() && !self.selection.borrow().muted).then(|| self.tap.listen())
    }
    pub fn processing(&self, settings: crate::audio_processing::Settings) {
        self.processing.lock().unwrap().configure(settings);
    }
    pub fn playback_reference(&self, key: &str, stereo: &[i16]) {
        self.processing.lock().unwrap().reference(key, stereo);
    }
    pub fn volume(&self, value: f32) {
        self.gain
            .store(input_gain(value).to_bits(), Ordering::Release);
    }
    pub fn muted(&self, muted: bool) {
        if muted { self.processing.lock().unwrap().reset(); }
        self.selection.send_modify(|s| s.muted = muted);
    }
    pub fn select(&self, id: &str, name: &str) {
        self.processing.lock().unwrap().reset();
        self.selection.send_modify(|s| {
            s.id = id.into();
            s.name = name.into();
        });
    }
    pub fn status(&self) -> String {
        self.status.lock().unwrap().clone()
    }
    /// Prepare a paused input. The owner must explicitly apply unmute only after
    /// its publication and the latest UI intent are ready.
    pub async fn start(
        id: &str,
        name: &str,
        source: NativeAudioSource,
        initial_volume: f32,
        stop: CancellationToken,
    ) -> Result<Self, String> {
        let (selection, mut settings) = watch::channel(Selection {
            id: id.into(),
            name: name.into(),
            muted: true,
        });
        let gain = Arc::new(AtomicU32::new(input_gain(initial_volume).to_bits()));
        let status = Arc::new(Mutex::new(String::new()));
        let tap = Tap::default();
        let worker_tap = tap.clone();
        let worker_gain = gain.clone();
        let worker_status = status.clone();
        let worker_stop = stop.clone();
        let processing = Arc::new(Mutex::new(crate::microphone_processing::Processor::default()));
        let worker_processing = processing.clone();
        let (ready, started) = tokio::sync::oneshot::channel();
        tokio::spawn(async move {
            let mut ready = Some(ready);
            loop {
                let current = settings.borrow_and_update().clone();
                if current.muted {
                    if let Some(ready) = ready.take() {
                        let _ = ready.send(Ok(()));
                    }
                    if !wait_for_selection(&mut settings, &worker_stop).await {
                        break;
                    }
                    continue;
                }
                let result=async {
                    let Some(command) = while_current(&mut settings, &worker_stop, command(&current)).await else {
                        return Ok(());
                    };
                    let mut child=command?.spawn().map_err(|_|"Could not open the selected microphone.")?;
                    let mut stdout=child.stdout.take().ok_or("Microphone output unavailable.")?;
                    worker_processing.lock().unwrap().reset();
                    let mut bytes=vec![0;960];
                    loop{
                        let read=tokio::select!{biased;
                            _=worker_stop.cancelled()=>break,
                            _=settings.changed()=>break,
                            r=tokio::time::timeout(std::time::Duration::from_secs(3),stdout.read_exact(&mut bytes))=>r,
                        };
                        if !matches!(read,Ok(Ok(_))){let _=child.kill().await;let _=child.wait().await;return Err("Microphone capture stopped. Check the selected device and permissions.".to_string());}
                        worker_status.lock().unwrap().clear();
                        if let Some(ready)=ready.take(){let _=ready.send(Ok(()));}
                        let mut pcm:Vec<_>=bytes.chunks_exact(2).map(|b|i16::from_le_bytes([b[0],b[1]])).collect();
                        worker_tap.offer(&pcm);
                        worker_processing.lock().unwrap().process(&mut pcm)?;
                        scale(&mut pcm,f32::from_bits(worker_gain.load(Ordering::Acquire)));
                        let frame=AudioFrame{data:Cow::Owned(pcm),sample_rate:48000,num_channels:1,samples_per_channel:480};
                        if tokio::select!{biased;_=worker_stop.cancelled()=>true,_=settings.changed()=>true,r=source.capture_frame(&frame)=>r.is_err()}{break;}
                    }
                    let _=child.kill().await;let _=child.wait().await;source.clear_buffer();Ok(())
                }.await;
                if let Err(error) = result {
                    *worker_status.lock().unwrap() = error.clone();
                    if let Some(ready) = ready.take() {
                        let _ = ready.send(Err(error));
                        break;
                    }
                    if !wait_for_selection(&mut settings, &worker_stop).await {
                        break;
                    }
                } else {
                    worker_status.lock().unwrap().clear();
                }
                if worker_stop.is_cancelled() {
                    break;
                }
            }
        });
        let result = tokio::select! {biased;_=stop.cancelled()=>Err("Call was cancelled.".into()),r=started=>r.unwrap_or_else(|_|Err("Microphone capture failed.".into()))};
        if let Err(error) = result {
            stop.cancel();
            return Err(error);
        }
        Ok(Self {
            tap,
            selection,
            gain,
            status,
            stop,
            processing,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn selection_wait_stops_on_close_and_prioritizes_cancellation() {
        let stop = CancellationToken::new();
        let (tx, mut rx) = watch::channel(Selection {
            id: String::new(),
            name: String::new(),
            muted: true,
        });
        tx.send_modify(|s| s.muted = false);
        assert!(wait_for_selection(&mut rx, &stop).await);
        tx.send_modify(|s| s.muted = true);
        stop.cancel();
        assert!(!wait_for_selection(&mut rx, &stop).await);
        assert!(rx.has_changed().unwrap());
        drop(tx);
        rx.borrow_and_update();
        assert!(!wait_for_selection(&mut rx, &CancellationToken::new()).await);
    }

    #[tokio::test]
    async fn monitoring_is_local_nonblocking_and_never_unmutes() {
        let stop = CancellationToken::new();
        let mic = Microphone::start("owned-synthetic-sine", "owned", source(), 0.0, stop.clone())
            .await.unwrap();
        assert!(mic.monitor().is_none());
        assert!(mic.selection.borrow().muted);
        mic.muted(false);
        let monitor = mic.monitor().unwrap();
        let frame = tokio::task::spawn_blocking(move ||
            monitor.recv_timeout(std::time::Duration::from_secs(5))
        ).await.unwrap().unwrap();
        assert!(frame.iter().any(|sample| *sample != 0));
        assert_eq!(mic.gain.load(Ordering::Acquire), 0.0f32.to_bits());
        let slow = mic.monitor().unwrap();
        for n in 1..100 { mic.tap.offer(&[n; 480]); }
        assert_eq!(slow.try_iter().take(5).count(), 4);
        mic.muted(true);
        assert!(mic.monitor().is_none());
        stop.cancel();
    }

    #[tokio::test]
    async fn pending_input_discovery_is_abandoned_on_mute_and_cancel() {
        for cancel in [false, true] {
            let (intent, mut settings) = watch::channel(Selection {
                id: "owned".into(),
                name: "owned".into(),
                muted: false,
            });
            let stop = CancellationToken::new();
            let (release, discovery) = tokio::sync::oneshot::channel::<()>();
            let mut pending = Box::pin(while_current(&mut settings, &stop, discovery));
            assert!(futures_util::poll!(pending.as_mut()).is_pending());
            if cancel {
                stop.cancel();
            } else {
                intent.send_modify(|s| s.muted = true);
            }
            // Both discovery and cancellation become ready. Current intent must
            // win before any caller can spawn a capture process from its result.
            release.send(()).unwrap();
            assert!(pending.await.is_none());
        }
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    #[ignore = "Requires two sine sources on a private PulseAudio server"]
    async fn default_microphone_follows_owned_pulse_sources() {
        let server = std::env::var("PULSE_SERVER").unwrap();
        assert!(server.starts_with("unix:/tmp/flint-owned-audio-") && !server.contains(".."));
        use crate::audio_devices::pulse_input;
        assert!(pulse_input("missing").is_err());
        for (id, hz) in [("flint_sine_b", 880), ("flint_sine_a", 440)] {
            assert!(crate::process::command("pactl").args(["set-default-source", id])
                .status().unwrap().success());
            let device = pulse_input("").unwrap();
            assert_eq!(device.id, id);
            let mut child = command(&Selection { id: device.id, name: device.name, muted: false })
                .await.unwrap().spawn().unwrap();
            let mut bytes = vec![0; 48000];
            tokio::time::timeout(std::time::Duration::from_secs(5),
                child.stdout.take().unwrap().read_exact(&mut bytes)).await.unwrap().unwrap();
            child.kill().await.unwrap();
            let pcm: Vec<_> = bytes.chunks_exact(2)
                .map(|pair| i16::from_le_bytes([pair[0], pair[1]])).collect();
            let crossings = pcm.windows(2).filter(|pair| pair[0] <= 0 && pair[1] > 0).count();
            assert!((crossings * 2).abs_diff(hz) < 20, "expected {hz} Hz, got {}", crossings * 2);
        }
    }

    #[tokio::test]
    async fn microphone_initialization_waits_for_explicit_unmute_before_opening_input() {
        // The owned unavailable input fails immediately if capture is attempted.
        // Initialization must return a paused source before the call/UI applies
        // its latest intent; no physical microphone or timing-based silence test.
        let stop = CancellationToken::new();
        let microphone = Microphone::start(
            "owned-synthetic-unavailable",
            "owned",
            source(),
            100.0,
            stop.clone(),
        )
        .await
        .expect("microphone initialization must not open input before explicit unmute");
        assert!(microphone.status().is_empty());
        microphone.muted(false);
        tokio::time::timeout(std::time::Duration::from_secs(2), async {
            while microphone.status().is_empty() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        assert_eq!(microphone.status(), "Owned synthetic input unavailable");
        stop.cancel();
    }

    #[tokio::test]
    async fn cancelled_initialization_cannot_activate_the_microphone() {
        let stop = CancellationToken::new();
        stop.cancel();
        let result = Microphone::start(
            "owned-synthetic-unavailable",
            "owned",
            source(),
            100.0,
            stop,
        )
        .await;
        assert!(matches!(result, Err(error) if error == "Call was cancelled."));
    }

    #[test]
    fn gain_preserves_full_band_pcm_without_auto_amplification() {
        let mut pcm = [i16::MIN, -1000, 0, 1000, i16::MAX];
        let original = pcm;
        scale(&mut pcm, 1.0);
        assert_eq!(pcm, original);
        scale(&mut pcm, 0.5);
        assert_eq!(pcm, [-16384, -500, 0, 500, 16384]);
        scale(&mut pcm, f32::NAN);
        assert_eq!(pcm, [0; 5]);
    }
    #[tokio::test]
    #[ignore = "Requires FFmpeg; synthetic PCM only, no microphone or playback device"]
    async fn synthetic_capture_applies_live_gain_and_mute() {
        use futures_util::StreamExt;
        use libwebrtc::audio_source::RtcAudioSource;
        use libwebrtc::audio_stream::native::{NativeAudioStream, NativeAudioStreamOptions};
        let source = source();
        let track = livekit::track::LocalAudioTrack::create_audio_track(
            "owned-microphone",
            RtcAudioSource::Native(source.clone()),
        );
        let mut stream = NativeAudioStream::with_options(
            track.rtc_track(),
            48000,
            1,
            NativeAudioStreamOptions {
                queue_size_frames: Some(4),
            },
        );
        let stop = CancellationToken::new();
        let microphone =
            Microphone::start("owned-synthetic-sine", "owned", source, 100.0, stop.clone())
                .await
                .unwrap();
        microphone.muted(false);
        let mut peak = 0i16;
        for _ in 0..20 {
            let frame = tokio::time::timeout(std::time::Duration::from_secs(3), stream.next())
                .await
                .unwrap()
                .unwrap();
            assert_eq!(frame.sample_rate, 48000);
            assert_eq!(frame.num_channels, 1);
            peak = peak.max(frame.data.iter().copied().max().unwrap_or(0));
        }
        assert!(
            peak > 1000,
            "Nonzero synthetic capture must reach the track"
        );
        microphone.volume(0.0);
        for _ in 0..8 {
            tokio::time::timeout(std::time::Duration::from_secs(3), stream.next())
                .await
                .unwrap();
        }
        for _ in 0..5 {
            let frame = tokio::time::timeout(std::time::Duration::from_secs(3), stream.next())
                .await
                .unwrap()
                .unwrap();
            assert!(frame.data.iter().all(|v| *v == 0));
        }
        microphone.muted(true);
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        microphone.volume(100.0);
        microphone.muted(false);
        let mut resumed = false;
        for _ in 0..20 {
            let frame = tokio::time::timeout(std::time::Duration::from_secs(3), stream.next())
                .await
                .unwrap()
                .unwrap();
            resumed |= frame.data.iter().any(|v| v.abs() > 1000);
        }
        assert!(resumed, "Capture must resume after unmute");
        microphone.select("owned-synthetic-unavailable", "owned");
        tokio::time::timeout(std::time::Duration::from_secs(3), async {
            while microphone.status().is_empty() {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
        microphone.select("owned-synthetic-sine", "owned");
        tokio::time::timeout(std::time::Duration::from_secs(3), async {
            while !microphone.status().is_empty() {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("A recovered input must clear its stale capture error");
        stop.cancel();
    }
    #[tokio::test]
    #[ignore = "Requires FFmpeg; synthetic PCM only, no microphone or playback device"]
    async fn saved_gain_applies_to_the_first_captured_samples() {
        use futures_util::StreamExt;
        use libwebrtc::{
            audio_source::RtcAudioSource,
            audio_stream::native::{NativeAudioStream, NativeAudioStreamOptions},
        };
        // Compare against the same processed signal: AEC may change the raw
        // tone's peak, but input gain must still scale its actual output.
        let mut full_volume_peak = 0;
        for volume in [100.0, 0.0, 35.0] {
            let source = source();
            let track = livekit::track::LocalAudioTrack::create_audio_track(
                "owned-initial-gain",
                RtcAudioSource::Native(source.clone()),
            );
            let mut stream = NativeAudioStream::with_options(
                track.rtc_track(),
                48000,
                1,
                NativeAudioStreamOptions {
                    queue_size_frames: Some(4),
                },
            );
            let stop = CancellationToken::new();
            let microphone = Microphone::start(
                "owned-synthetic-sine",
                "owned",
                source,
                volume,
                stop.clone(),
            )
            .await
            .unwrap();
            microphone.muted(false);
            let mut peak = 0;
            for _ in 0..20 {
                let frame = tokio::time::timeout(std::time::Duration::from_secs(3), stream.next())
                    .await
                    .unwrap()
                    .unwrap();
                for value in frame.data.iter() {
                    peak = peak.max((*value as i32).abs());
                }
            }
            if volume == 100.0 { full_volume_peak = peak; }
            let expected = full_volume_peak as f32 * volume / 100.0;
            assert!(
                (peak as f32 - expected).abs() <= if volume == 0.0 { 0.0 } else { 4.0 },
                "Initial{volume}% leaked full-volume PCM: peak{peak}"
            );
            if volume > 0.0 {
                assert!(peak > 500, "Owned tone must remain present at35%");
            }
            stop.cancel();
            drop(microphone);
        }
    }
}
