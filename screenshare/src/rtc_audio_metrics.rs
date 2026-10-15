//! Numeric receiver diagnostics. Decoded PCM is never persisted.
use super::*;
use libwebrtc::audio_stream::native::NativeAudioStream;
#[cfg(target_os = "linux")]
use tokio::io::AsyncWriteExt;
use serde::Serialize;

#[derive(Clone, Default, Serialize)]
pub struct Snapshot {
    pub frames: u64,
    pub samples: u64,
    pub nonzero_frames: u64,
    pub energy: f64,
    pub enabled: bool,
    pub publisher_muted: bool,
    #[cfg(feature = "synthetic-media-tests")]
    pub crossings: u64,
    #[cfg(feature = "synthetic-media-tests")]
    #[serde(skip)]
    negative: bool,
}
impl Snapshot {
    fn observe(&mut self, data: &[i16], enabled: bool, muted: bool) {
        self.frames = self.frames.saturating_add(1);
        self.samples = self.samples.saturating_add(data.len() as u64);
        self.enabled = enabled;
        self.publisher_muted = muted;
        let mut peak = 0u16;
        for sample in data {
            peak = peak.max(sample.unsigned_abs());
            self.energy += f64::from(*sample).powi(2);
            #[cfg(feature = "synthetic-media-tests")]
            {
                if *sample < -128 {
                    self.negative = true;
                }
                if *sample > 128 && self.negative {
                    self.crossings = self.crossings.saturating_add(1);
                    self.negative = false;
                }
            }
        }
        if peak > 128 {
            self.nonzero_frames = self.nonzero_frames.saturating_add(1);
        }
    }
}
pub(super) fn source_name(source: TrackSource) -> &'static str {
    match source {
        TrackSource::Microphone => "microphone",
        TrackSource::ScreenshareAudio => "screen_audio",
        _ => "other_audio",
    }
}
impl Rtc {
    pub(super) fn monitor_audio(
        self: &Arc<Self>,
        track: RemoteAudioTrack,
        source: TrackSource,
        publication: RemoteTrackPublication,
    ) {
        let weak = Arc::downgrade(self);
        let stop = self.cancel.clone();
        tokio::spawn(async move {
            let mut stream = NativeAudioStream::new(track.rtc_track(), 48_000, 1);
            #[cfg(target_os = "linux")]
            let mut player = match crate::audio_playback::start() {
                Ok(player) => player,
                Err(error) => {
                    if let Some(rtc) = weak.upgrade() { *rtc.error.lock().unwrap() = error; }
                    return;
                }
            };
            #[cfg(target_os = "linux")]
            let mut input = player.stdin.take().expect("PipeWire playback input");
            #[cfg(target_os = "linux")]
            let mut pcm = Vec::new();
            let mut logged = std::time::Instant::now();
            let mut previous = Snapshot::default();
            loop {
                let frame = tokio::select! {biased;
                    _=stop.cancelled()=>break,
                    frame=stream.next()=>match frame {Some(frame)=>frame,None=>break}
                };
                let Some(rtc) = weak.upgrade() else { break };
                if stop.is_cancelled() {
                    break;
                }
                #[cfg(target_os = "linux")]
                {
                    let gains = *rtc.receive_gains.lock().unwrap();
                    let gain = if source == TrackSource::ScreenshareAudio { gains.0 } else { gains.1 };
                    crate::audio_playback::scale_pcm(&frame.data, gain, &mut pcm);
                    let written = tokio::select! { biased;
                        _ = stop.cancelled() => break,
                        result = input.write_all(&pcm) => result,
                    };
                    if written.is_err() {
                        *rtc.error.lock().unwrap() = "PipeWire call playback stopped. Check your audio service.".into();
                        break;
                    }
                }
                let current = {
                    let mut metrics = rtc.audio_metrics.lock().unwrap();
                    let current = metrics.entry(source_name(source)).or_default();
                    current.observe(&frame.data, track.is_enabled(), publication.is_muted());
                    current.clone()
                };
                if logged.elapsed() >= Duration::from_secs(5) {
                    let samples = current.samples.saturating_sub(previous.samples);
                    let energy = (current.energy - previous.energy).max(0.0);
                    let rms = (energy / samples.max(1) as f64).sqrt() as u64;
                    record(
                        "media_audio_received",
                        &[
                            ("connection", Diagnostic::Count(rtc.connection)),
                            ("source", Diagnostic::Code(source_name(source))),
                            (
                                "frames",
                                Diagnostic::Count(current.frames.saturating_sub(previous.frames)),
                            ),
                            (
                                "nonzero_frames",
                                Diagnostic::Count(
                                    current
                                        .nonzero_frames
                                        .saturating_sub(previous.nonzero_frames),
                                ),
                            ),
                            ("rms_s16", Diagnostic::Count(rms)),
                            ("enabled", Diagnostic::Bool(current.enabled)),
                            ("publisher_muted", Diagnostic::Bool(current.publisher_muted)),
                        ],
                    );
                    previous = current;
                    logged = std::time::Instant::now();
                }
            }
            stream.close();
            #[cfg(target_os = "linux")]
            { let _ = player.kill().await; let _ = player.wait().await; }
        });
    }
}
