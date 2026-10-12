//! Feature-gated device replacement for cross-OS tests of the real Rtc session.
//! Uses NativeAudioSource/Stream only; never PlatformAudio or an OS audio sink.
use super::*;
use libwebrtc::audio_source::{native::NativeAudioSource, AudioSourceOptions, RtcAudioSource};
use std::borrow::Cow;

impl Rtc {
    pub async fn connect_synthetic(url: &str, token: &str) -> Result<Arc<Self>, String> {
        if std::env::var("SCREENSHARE_TEST_DISPOSABLE").as_deref() != Ok("1") {
            return Err("Explicit disposable synthetic mode is required.".into());
        }
        let parsed = url::Url::parse(url).map_err(|_| "Invalid synthetic media origin")?;
        if parsed.scheme() != "ws"
            || !matches!(parsed.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
        {
            return Err("Synthetic media signaling must use owned loopback services.".into());
        }
        Self::connect_internal(
            url,
            token,
            false,
            "",
            128_000,
            CancellationToken::new(),
            true,
        )
        .await
    }

    pub async fn publish_synthetic_tone(
        self: &Arc<Self>,
        screen: bool,
        hz: u32,
    ) -> Result<(), String> {
        if !self.synthetic_mode() || !(200..=2000).contains(&hz) {
            return Err("Invalid synthetic publication.".into());
        }
        let source = NativeAudioSource::new(
            AudioSourceOptions {
                echo_cancellation: false,
                noise_suppression: false,
                auto_gain_control: false,
            },
            48_000,
            1,
            0,
        );
        let track = LocalAudioTrack::create_audio_track(
            if screen {
                "synthetic-screen-audio"
            } else {
                "synthetic-microphone"
            },
            RtcAudioSource::Native(source.clone()),
        );
        self.room
            .local_participant()
            .publish_track(
                LocalTrack::Audio(track.clone()),
                TrackPublishOptions {
                    dtx: false,
                    source: if screen {
                        TrackSource::ScreenshareAudio
                    } else {
                        TrackSource::Microphone
                    },
                    audio_encoding: Some(livekit::options::AudioEncoding {
                        max_bitrate: 128_000,
                    }),
                    ..Default::default()
                },
            )
            .await
            .map_err(|_| "Synthetic publication failed")?;
        if !screen {
            *self.mic.lock().unwrap() = Some(track);
            self.muted.store(false, Ordering::Release);
        }
        let stop = self.cancel.clone();
        tokio::spawn(async move {
            let mut timer = tokio::time::interval(Duration::from_millis(10));
            timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            let mut position = 0u64;
            loop {
                tokio::select! {biased;_=stop.cancelled()=>break,_=timer.tick()=>{}}
                let data = (0..480)
                    .map(|offset| {
                        (((position + offset) as f64 * hz as f64 * std::f64::consts::TAU
                            / 48_000.0)
                            .sin()
                            * 5000.0) as i16
                    })
                    .collect();
                position = position.wrapping_add(480);
                let frame = libwebrtc::audio_frame::AudioFrame {
                    data: Cow::Owned(data),
                    sample_rate: 48_000,
                    num_channels: 1,
                    samples_per_channel: 480,
                };
                let result = tokio::select! {biased;_=stop.cancelled()=>break,r=source.capture_frame(&frame)=>r};
                if result.is_err() {
                    break;
                }
            }
        });
        Ok(())
    }

    pub fn synthetic_observations(
        &self,
    ) -> std::collections::HashMap<&'static str, SyntheticAudioSnapshot> {
        let mut result = self.audio_metrics.lock().unwrap().clone();
        for (track, source, publication) in self.remote_audio.lock().unwrap().iter() {
            let state = result
                .entry(audio_metrics::source_name(*source))
                .or_default();
            state.enabled = track.is_enabled();
            state.publisher_muted = publication.is_muted();
        }
        result
    }
}
