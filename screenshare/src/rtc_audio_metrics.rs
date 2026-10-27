//! Numeric receiver diagnostics. Decoded PCM is never persisted.
use super::*;
use libwebrtc::audio_stream::native::NativeAudioStream;
use serde::Serialize;
use tokio::io::AsyncWriteExt;

#[derive(Clone, Default, Serialize)]
pub struct Snapshot {
    pub frames: u64,
    pub samples: u64,
    pub channels: u32,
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
    fn observe(&mut self, data: &[i16], channels: u32, enabled: bool, muted: bool) {
        self.frames = self.frames.saturating_add(1);
        self.samples = self.samples.saturating_add(data.len() as u64);
        self.enabled = enabled;
        self.publisher_muted = muted;
        self.channels = channels.max(1);
        let mut peak = 0u16;
        for frame in data.chunks_exact(self.channels as usize) {
            for sample in frame {
                peak = peak.max(sample.unsigned_abs());
                self.energy += f64::from(*sample).powi(2);
            }
            #[cfg(feature = "synthetic-media-tests")]
            {
                // Count one channel only; interleaving unrelated L/R signals
                // would create false crossings and a meaningless frequency.
                let sample = &frame[0];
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stereo_metrics_preserve_channel_count_and_energy() {
        let mut snapshot = Snapshot::default();
        let stereo: Vec<_> = (0..4800)
            .flat_map(|i| {
                [
                    if i % 48 < 24 { 1000 } else { -1000 },
                    if i % 32 < 16 { 2000 } else { -2000 },
                ]
            })
            .collect();
        snapshot.observe(&stereo, 2, true, false);
        assert_eq!(snapshot.channels, 2);
        assert_eq!(snapshot.samples, 9600);
        assert_eq!(
            snapshot.energy,
            4800.0 * (1000.0f64.powi(2) + 2000.0f64.powi(2))
        );
        #[cfg(feature = "synthetic-media-tests")]
        assert_eq!(snapshot.crossings, 99);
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
        let stop = self.cancel.child_token();
        if let Some(previous) = self
            .audio_playback_cancel
            .lock()
            .unwrap()
            .insert(track.sid(), stop.clone())
        {
            previous.cancel();
        }
        tokio::spawn(async move {
            if stop.is_cancelled() {
                return;
            }
            let mut stream =
                NativeAudioStream::new(track.rtc_track(), 48_000, crate::audio_playback::CHANNELS);
            // Synthetic transport tests must never open an output device.
            let synthetic = weak.upgrade().is_none_or(|rtc| rtc.synthetic_mode());
            let mut player = if synthetic {
                None
            } else {
                Some(match crate::audio_playback::start() {
                    Ok(player) => player,
                    Err(error) => {
                        if let Some(rtc) = weak.upgrade() {
                            *rtc.error.lock().unwrap() = error;
                        }
                        return;
                    }
                })
            };
            let mut input = player.as_mut().and_then(|player| player.stdin.take());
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
                if let Some(input) = input.as_mut() {
                    let gains = *rtc.receive_gains.lock().unwrap();
                    let gain = if source == TrackSource::ScreenshareAudio {
                        gains.0
                    } else {
                        gains.1
                    };
                    crate::audio_playback::scale_pcm(&frame.data, gain, &mut pcm);
                    let written = tokio::select! { biased;
                        _ = stop.cancelled() => break,
                        result = input.write_all(&pcm) => result,
                    };
                    if written.is_err() {
                        *rtc.error.lock().unwrap() =
                            "Call playback stopped. Check your audio service.".into();
                        break;
                    }
                    let reference: Vec<_> = pcm
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|b| i16::from_le_bytes(*b))
                        .collect();
                    if let Some(microphone) = rtc.raw_microphone.lock().unwrap().as_ref() {
                        microphone.playback_reference(&track.sid().to_string(), &reference);
                    }
                }
                let current = {
                    let mut metrics = rtc.audio_metrics.lock().unwrap();
                    let current = metrics.entry(source_name(source)).or_default();
                    current.observe(
                        &frame.data,
                        frame.num_channels,
                        track.is_enabled(),
                        publication.is_muted(),
                    );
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
            if let Some(mut player) = player {
                let _ = player.kill().await;
                let _ = player.wait().await;
            }
        });
    }
}
