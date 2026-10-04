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
        if physical_audio && let Err(error) = call.enable_microphone().await {
            let _ = call.close().await;
            return Err(error);
        }
        Ok(call)
    }
    pub async fn enable_microphone(&mut self) -> Result<(), String> {
        if let Some(track) = &self.microphone {
            track.unmute();
            return Ok(());
        }
        let audio = livekit::PlatformAudio::new().map_err(|_| "Audio devices are unavailable")?;
        let track = LocalAudioTrack::create_audio_track("microphone", RtcAudioSource::Device);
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
        if audio.start_recording().is_err() {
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
    pub fn select_device(&self, kind: &str, id: &str) -> Result<(), String> {
        let audio = self.audio.as_ref().ok_or("Audio devices are inactive")?;
        match kind {
            "input" => {
                let device = audio
                    .recording_devices()
                    .find(|device| device.id.as_str() == id)
                    .ok_or("Selected microphone is no longer available; choose another device")?;
                audio
                    .set_recording_device(&device.id)
                    .map_err(|_| "Microphone selection failed".into())
            }
            "output" => {
                let device = audio
                    .playout_devices()
                    .find(|device| device.id.as_str() == id)
                    .ok_or("Selected output is no longer available; choose another device")?;
                audio
                    .set_playout_device(&device.id)
                    .map_err(|_| "Output selection failed".into())
            }
            _ => Err("Invalid device type".into()),
        }
    }
    pub async fn close(mut self) -> Result<(), String> {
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
