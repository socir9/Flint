use super::Frame;
use crate::network::{api::ApiClient, models::MediaToken};
use futures_util::StreamExt;
use libwebrtc::audio_stream::native::{NativeAudioStream, NativeAudioStreamOptions};
use libwebrtc::{
    prelude::*,
    video_stream::native::{NativeVideoStream, NativeVideoStreamOptions},
};
use livekit::{
    Room, RoomEvent, RoomOptions,
    options::TrackPublishOptions,
    track::{LocalAudioTrack, LocalTrack, RemoteTrack},
};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio_util::sync::CancellationToken;

pub struct Call {
    pub room: Arc<Room>,
    cancel: CancellationToken,
    receiver: Option<tokio::task::JoinHandle<()>>,
    audio: Option<livekit::PlatformAudio>,
    microphone: Option<LocalAudioTrack>,
    pub received_audio_samples: Arc<AtomicUsize>,
}
impl Call {
    pub async fn join(
        token: MediaToken,
        physical_audio: bool,
        frames: Arc<dyn Fn(Frame) + Send + Sync>,
    ) -> Result<Self, String> {
        Self::join_with_mute(token, physical_audio, false, frames).await
    }
    pub async fn join_with_mute(
        token: MediaToken,
        physical_audio: bool,
        initially_muted: bool,
        frames: Arc<dyn Fn(Frame) + Send + Sync>,
    ) -> Result<Self, String> {
        let mut options = RoomOptions::default();
        options.join_retries = 0;
        options.connect_timeout = std::time::Duration::from_secs(15);
        let (room, mut events) =
            Room::connect(&token.server_url, &token.participant_token, options)
                .await
                .map_err(|_| "Could not connect to the authorized call")?;
        let room = Arc::new(room);
        let cancel = CancellationToken::new();
        let receiver_cancel = cancel.clone();
        let received_audio_samples = Arc::new(AtomicUsize::new(0));
        let received = received_audio_samples.clone();
        let receiver = tokio::spawn(async move {
            let mut subscriptions = std::collections::HashMap::<String, CancellationToken>::new();
            let mut streams = tokio::task::JoinSet::new();
            while let Some(event) =
                tokio::select! {_=receiver_cancel.cancelled()=>None,event=events.recv()=>event}
            {
                while streams.try_join_next().is_some() {}
                if let RoomEvent::TrackUnsubscribed { publication, .. } = &event {
                    if let Some(token) = subscriptions.remove(publication.sid().as_str()) {
                        token.cancel();
                    }
                    continue;
                }
                let track_cancel = if let RoomEvent::TrackSubscribed { publication, .. } = &event {
                    let id = publication.sid().to_string();
                    if subscriptions.contains_key(&id) || subscriptions.len() >= 16 {
                        continue;
                    }
                    let token = receiver_cancel.child_token();
                    subscriptions.insert(id, token.clone());
                    Some(token)
                } else {
                    None
                };
                if let RoomEvent::TrackSubscribed {
                    track: RemoteTrack::Audio(audio),
                    ..
                } = &event
                {
                    let mut stream = NativeAudioStream::with_options(
                        audio.rtc_track(),
                        48000,
                        1,
                        NativeAudioStreamOptions {
                            queue_size_frames: Some(10),
                        },
                    );
                    let stop = track_cancel
                        .clone()
                        .unwrap_or_else(|| receiver_cancel.child_token());
                    let received = received.clone();
                    streams.spawn(async move {
                        while let Some(frame) =
                            tokio::select! {_=stop.cancelled()=>None,frame=stream.next()=>frame}
                        {
                            if frame.data.iter().any(|sample| sample.unsigned_abs() > 100) {
                                received.fetch_add(frame.data.len(), Ordering::SeqCst);
                            }
                        }
                    });
                }
                if let RoomEvent::TrackSubscribed {
                    track: RemoteTrack::Video(video),
                    ..
                } = event
                {
                    let mut stream = NativeVideoStream::with_options(
                        video.rtc_track(),
                        NativeVideoStreamOptions {
                            queue_size_frames: Some(2),
                        },
                    );
                    let callback = frames.clone();
                    let stop = track_cancel.unwrap_or_else(|| receiver_cancel.child_token());
                    streams.spawn(async move {
                        while let Some(frame) =
                            tokio::select! {_=stop.cancelled()=>None,frame=stream.next()=>frame}
                        {
                            let buffer = frame.buffer;
                            let width = buffer.width();
                            let height = buffer.height();
                            if width > 3840 || height > 2160 {
                                continue;
                            }
                            let mut rgba = vec![0; width as usize * height as usize * 4];
                            buffer.to_argb(
                                VideoFormatType::RGBA,
                                &mut rgba,
                                width * 4,
                                width as i32,
                                height as i32,
                            );
                            callback(Frame {
                                width,
                                height,
                                rgba,
                                timestamp_us: frame.timestamp_us,
                            });
                        }
                    });
                }
            }
            for (_, token) in subscriptions {
                token.cancel();
            }
            streams.shutdown().await;
        });
        let mut call = Self {
            room,
            cancel,
            receiver: Some(receiver),
            audio: None,
            microphone: None,
            received_audio_samples,
        };
        if physical_audio && let Err(error) = call.enable_microphone_muted(initially_muted).await {
            let _ = call.close().await;
            return Err(error);
        }
        Ok(call)
    }
    pub async fn enable_microphone(&mut self) -> Result<(), String> {
        self.enable_microphone_muted(false).await
    }
    async fn enable_microphone_muted(&mut self, muted: bool) -> Result<(), String> {
        if self.microphone.is_some() {
            self.mute(muted)?;
            return Ok(());
        }
        let audio = livekit::PlatformAudio::new().map_err(|_| "Audio devices are unavailable")?;
        let track = LocalAudioTrack::create_audio_track("microphone", RtcAudioSource::Device);
        if muted {
            track.mute();
        }
        self.room
            .local_participant()
            .publish_track(
                LocalTrack::Audio(track.clone()),
                TrackPublishOptions {
                    source: livekit::track::TrackSource::Microphone,
                    ..Default::default()
                },
            )
            .await
            .map_err(|_| "Microphone publication was rejected")?;
        if !muted && audio.start_recording().is_err() {
            let _ = self
                .room
                .local_participant()
                .unpublish_track(&track.sid())
                .await;
            return Err("Microphone permission or device failed".into());
        }
        self.audio = Some(audio);
        self.microphone = Some(track);
        Ok(())
    }
    pub fn mute(&self, muted: bool) -> Result<(), String> {
        if let Some(track) = &self.microphone {
            if muted {
                track.mute();
                if let Some(audio) = &self.audio {
                    audio
                        .stop_recording()
                        .map_err(|_| "Microphone stop failed")?;
                }
            } else {
                if let Some(audio) = &self.audio {
                    audio
                        .start_recording()
                        .map_err(|_| "Microphone permission or device is unavailable")?;
                }
                track.unmute();
            }
        }
        Ok(())
    }
    pub fn microphone_track(&self) -> Option<LocalAudioTrack> {
        self.microphone.clone()
    }
    pub fn select_device(&self, kind: &str, id: &str) -> Result<(), String> {
        let audio = self.audio.as_ref().ok_or("Audio devices are inactive")?;
        match kind {
            "input" => {
                let device = audio
                    .recording_devices()
                    .find(|device| device.id.as_str() == id)
                    .ok_or("Selected microphone is no longer available; choose another device")?;
                audio
                    .switch_recording_device(&device.id)
                    .map_err(|_| "Microphone selection failed".into())
            }
            "output" => {
                let device = audio
                    .playout_devices()
                    .find(|device| device.id.as_str() == id)
                    .ok_or("Selected output is no longer available; choose another device")?;
                audio
                    .switch_playout_device(&device.id)
                    .map_err(|_| "Output selection failed".into())
            }
            _ => Err("Invalid device type".into()),
        }
    }
    pub async fn close(mut self) -> Result<(), String> {
        if let Some(track) = &self.microphone {
            track.mute();
        }
        self.cancel.cancel();
        if let Some(audio) = &self.audio {
            let _ = audio.stop_recording();
        }
        let result = self
            .room
            .close()
            .await
            .map_err(|_| "Call cleanup failed".into());
        if let Some(receiver) = self.receiver.take() {
            let _ = receiver.await;
        }
        result
    }
    pub async fn authorized(
        api: &ApiClient,
        id: uuid::Uuid,
        kind: &str,
        frames: Arc<dyn Fn(Frame) + Send + Sync>,
    ) -> Result<Self, String> {
        let token = api
            .media_token(id, kind, &["microphone"])
            .await
            .map_err(|e| e.message)?;
        Self::join(token, true, frames).await
    }
}
impl Drop for Call {
    fn drop(&mut self) {
        if let Some(track) = &self.microphone {
            track.mute();
        }
        self.cancel.cancel();
        if let Some(receiver) = self.receiver.take() {
            receiver.abort();
            let room = self.room.clone();
            if let Ok(runtime) = tokio::runtime::Handle::try_current() {
                runtime.spawn(async move {
                    let _ = room.close().await;
                });
            }
        }
        if let Some(audio) = &self.audio {
            let _ = audio.stop_recording();
        }
    }
}

#[cfg(test)]
mod media_session_tests {
    use super::*;
    use libwebrtc::audio_source::native::NativeAudioSource;

    fn owned_token(name: &str) -> MediaToken {
        let server =
            std::env::var("ORBITCHAT_MEDIA_TEST_SERVER").expect("owned LiveKit server required");
        assert!(server.starts_with("ws://127.0.0.1:"));
        serde_json::from_value(serde_json::json!({
            "server_url":server, "participant_token":std::env::var(name).unwrap(),
            "room_name":std::env::var("ORBITCHAT_MEDIA_TEST_ROOM").unwrap(),
            "resource_id":uuid::Uuid::from_u128(91), "resource_type":"direct_call", "publish_sources":["microphone"],
        })).unwrap()
    }
    async fn pcm(source: &NativeAudioSource, ticks: usize) {
        for tick in 0..ticks {
            let samples = (0..480)
                .map(|index| {
                    (((tick * 480 + index) as f64 * 440. * std::f64::consts::TAU / 48000.).sin()
                        * 6000.) as i16
                })
                .collect::<Vec<_>>();
            source
                .capture_frame(&AudioFrame {
                    data: samples.into(),
                    sample_rate: 48000,
                    num_channels: 1,
                    samples_per_channel: 480,
                })
                .await
                .unwrap();
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    }
    #[tokio::test]
    #[ignore = "requires an explicitly owned loopback LiveKit fixture; no physical devices"]
    async fn owned_livekit_native_pcm_gate_and_failed_device_switch_stay_closed() {
        let receiver = Call::join(
            owned_token("ORBITCHAT_MEDIA_TEST_RECEIVER_TOKEN"),
            false,
            Arc::new(|_| {}),
        )
        .await
        .unwrap();
        let mut call = Call::join(
            owned_token("ORBITCHAT_MEDIA_TEST_TOKEN"),
            false,
            Arc::new(|_| {}),
        )
        .await
        .unwrap();
        let source = NativeAudioSource::new(AudioSourceOptions::default(), 48000, 1, 100);
        let track = LocalAudioTrack::create_audio_track(
            "owned-native-pcm",
            RtcAudioSource::Native(source.clone()),
        );
        call.room
            .local_participant()
            .publish_track(
                LocalTrack::Audio(track.clone()),
                TrackPublishOptions {
                    source: livekit::track::TrackSource::Microphone,
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        call.microphone = Some(track.clone());
        pcm(&source, 100).await;
        assert!(
            receiver.received_audio_samples.load(Ordering::SeqCst) > 0,
            "real receiver heard no synthetic PCM"
        );
        call.mute(true).unwrap();
        assert!(track.is_muted());
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        let baseline = receiver.received_audio_samples.load(Ordering::SeqCst);
        for kind in ["input", "output"] {
            assert!(call.select_device(kind, "not-a-physical-device").is_err());
            assert!(
                track.is_muted(),
                "failed device switch opened native transmit gate"
            );
        }
        pcm(&source, 40).await;
        assert_eq!(
            receiver.received_audio_samples.load(Ordering::SeqCst),
            baseline,
            "closed native gate transmitted audible PCM"
        );
        call.mute(false).unwrap();
        pcm(&source, 70).await;
        assert!(
            receiver.received_audio_samples.load(Ordering::SeqCst) > baseline,
            "explicit reopening did not restore native PCM"
        );
        call.close().await.unwrap();
        let closed = track.is_muted();
        receiver.close().await.unwrap();
        assert!(
            closed,
            "closed call retained an independently held open native microphone track"
        );
    }
}
