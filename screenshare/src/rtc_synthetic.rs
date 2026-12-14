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
            100.0,
            CancellationToken::new(),
            true,
            false,
        )
        .await
    }

    /// Device acceptance only: fixed trusted SFU and a disposable scoped room.
    pub async fn connect_device_fixture(url:&str,token:&str)->Result<Arc<Self>,String> {
        use base64::Engine;
        if std::env::var("SCREENSHARE_TEST_DISPOSABLE").as_deref()!=Ok("1") || token.len()>4096 {return Err("Disposable device acceptance is required.".into());}
        let parsed=url::Url::parse(url).map_err(|_|"Invalid fixture origin")?;
        if parsed.scheme()!="wss" || parsed.host_str()!=Some("ghostdrive.zapto.org") || parsed.port()!=Some(9447) || !parsed.username().is_empty() || parsed.password().is_some() || parsed.query().is_some(){return Err("Untrusted device fixture origin.".into());}
        let bytes=base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(token.split('.').nth(1).ok_or("Invalid fixture grant")?).map_err(|_|"Invalid fixture grant")?;
        let claims:serde_json::Value=serde_json::from_slice(&bytes).map_err(|_|"Invalid fixture claims")?;
        if !claims["video"]["room"].as_str().is_some_and(|s|s.starts_with("flint-device-")) || !claims["sub"].as_str().is_some_and(|s|s.starts_with("flint-device-")){return Err("Only owned disposable participants are allowed.".into());}
        Self::connect_internal(url,token,false,"",128_000,100.0,CancellationToken::new(),std::env::var("SCREENSHARE_TEST_REAL_PLAYOUT").as_deref()!=Ok("1"),false).await
    }

    pub async fn publish_device_loopback_audio(self: &Arc<Self>) -> Result<(), String> {
        if !self.synthetic_mode() { return Err("Disposable device fixture required".into()); }
        self.start_screen_audio(self.cancel.child_token(),128000).await.map(|_| ())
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

impl Rtc {
    /// Screen-only device acceptance, no desktop/camera capture.
    pub async fn publish_device_color_video(self: &Arc<Self>) -> Result<(), String> {
        let width=1280u32;let height=720u32;
        let source=NativeVideoSource::new(VideoResolution{width,height},true);
        let track=LocalVideoTrack::create_video_track("device-color-check",RtcVideoSource::Native(source.clone()));
        self.room.local_participant().publish_track(LocalTrack::Video(track),
            crate::video_policy::publish_options(crate::video_policy::Codec::H264,width,height,60,8_000_000,false)).await.map_err(|_|"Device color publication failed")?;
        let rtc=Arc::downgrade(self);let stop=self.cancel.clone();
        tokio::spawn(async move {
            let mut timer=tokio::time::interval(Duration::from_micros(16667));
            timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            let colors=[(81u8,90u8,240u8),(145,54,34),(41,240,110),(126,128,128)];
            let mut y_template=vec![0; (width*height) as usize];let mut u_template=vec![0; (width*height/4) as usize];let mut v_template=u_template.clone();
            for row in 0..height as usize {for x in 0..width as usize {y_template[row*width as usize+x]=colors[x/(width as usize/4)].0;}}
            for row in 0..height as usize/2 {for x in 0..width as usize/2 {let c=colors[x/(width as usize/8)];u_template[row*width as usize/2+x]=c.1;v_template[row*width as usize/2+x]=c.2;}}
            loop {
                tokio::select!{_=stop.cancelled()=>break,_=timer.tick()=>{}}
                let mut buffer=I420Buffer::new(width,height);
                let (y,u,v)=buffer.data_mut();y.copy_from_slice(&y_template);u.copy_from_slice(&u_template);v.copy_from_slice(&v_template);
                let mut frame=VideoFrame::new(VideoRotation::VideoRotation0,buffer);
                frame.timestamp_us=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_micros() as i64;
                source.capture_frame(&frame);
                if rtc.upgrade().is_none(){break;}
            }
        });
        Ok(())
    }
}
