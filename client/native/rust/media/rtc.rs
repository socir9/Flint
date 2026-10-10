use super::{Frame, audio::CallAudio};
use crate::diagnostics::{self, Value as DiagnosticValue};
use crate::network::{api::ApiClient, models::MediaToken};
use crate::preferences::Preferences;
use futures_util::StreamExt;
use libwebrtc::audio_stream::native::{NativeAudioStream, NativeAudioStreamOptions};
use libwebrtc::{
    prelude::*,
    video_stream::native::{NativeVideoStream, NativeVideoStreamOptions},
};
use livekit::{
    Room, RoomEvent, RoomOptions,
    options::TrackPublishOptions,
    track::{LocalAudioTrack, LocalTrack, RemoteTrack, TrackKind, TrackSource},
};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};
use tokio_util::sync::CancellationToken;

pub struct ParticipantStatus {
    pub identity: String,
    pub name: String,
    pub microphone_enabled: bool,
    pub speaking: bool,
    pub local: bool,
}

pub(super) fn remote_audio_stream(track: RtcAudioTrack) -> NativeAudioStream {
    NativeAudioStream::with_options(
        track,
        48_000,
        1,
        NativeAudioStreamOptions {
            // This is application staging after WebRTC's adaptive NetEq, not
            // the network jitter buffer. Keep recent 10 ms frames after a stall.
            queue_size_frames: Some(3),
        },
    )
}

fn sdk_error_category(error: &livekit::RoomError) -> &'static str {
    use livekit::{RoomError, rtc_engine::EngineError};
    match error {
        RoomError::Engine(EngineError::Signal(_)) => "signaling",
        RoomError::Engine(EngineError::Connection(reason)) => match reason.as_ref() {
            "wait_pc_connection timed out"
            | "could not establish publisher connection: timeout" => "ice_timeout",
            "closed" => "connection_closed",
            _ => "connection",
        },
        RoomError::Engine(EngineError::Rtc(_)) | RoomError::Rtc(_) => "rtc",
        RoomError::Engine(EngineError::Internal(_)) | RoomError::Internal(_) => "internal",
        RoomError::Request { .. } => "request_rejected",
        RoomError::TrackAlreadyPublished => "already_published",
        RoomError::AlreadyClosed => "closed",
    }
}

fn sdk_failure(error: &livekit::RoomError, phase: &'static str) -> String {
    let category = sdk_error_category(error);
    diagnostics::record(
        "call_sdk_failure",
        &[
            ("phase", DiagnosticValue::Code(phase)),
            ("category", DiagnosticValue::Code(category)),
        ],
    );
    // SDK details can contain URLs, tokens and server text. Retain only the
    // structural category, never format the original error for UI or logs.
    match category {
        "signaling" => "Call signaling failed. Check your connection and retry the call.",
        "connection" | "ice_timeout" => {
            "Call media transport could not connect. Check your connection and retry."
        }
        "connection_closed" => {
            "The media connection closed before the call was ready. Retry the call."
        }
        "rtc" => "The native call engine failed. Leave the call and retry.",
        "request_rejected" if phase == "microphone_publish" => {
            "The call server rejected microphone publication. Leave the call and try again."
        }
        "request_rejected" => {
            "The call server rejected the request. Retry the call or sign in again."
        }
        "already_published" => {
            "A microphone track is already published. Leave the call before retrying."
        }
        "closed" => "The call closed before this action completed. Retry the call.",
        _ => "The call engine reported an internal failure. Leave the call and retry.",
    }
    .into()
}

fn participant_name(name: &str, local: bool) -> String {
    let name: String = name
        .trim()
        .chars()
        .filter(|character| !character.is_control())
        .take(128)
        .collect();
    if name.is_empty() {
        if local { "You" } else { "Participant" }.into()
    } else {
        name
    }
}

fn participant_status(participant: livekit::participant::Participant) -> ParticipantStatus {
    let local = matches!(&participant, livekit::participant::Participant::Local(_));
    let microphone_enabled = participant
        .track_publications()
        .into_values()
        .any(|publication| {
            publication.kind() == TrackKind::Audio
                && publication.source() == TrackSource::Microphone
                && !publication.is_muted()
        });
    ParticipantStatus {
        identity: participant.identity().to_string(),
        name: participant_name(&participant.name(), local),
        microphone_enabled,
        speaking: participant.is_speaking(),
        local,
    }
}

pub struct Call {
    pub room: Arc<Room>,
    runtime: tokio::runtime::Handle,
    cancel: CancellationToken,
    receiver: Option<tokio::task::JoinHandle<()>>,
    audio: Option<CallAudio>,
    receive_quality: Arc<AtomicU8>,
    quality: Arc<AtomicU8>,
    audio_bitrate: u32,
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
        Self::join_with_preferences(
            token,
            physical_audio,
            initially_muted,
            frames,
            &Preferences::default(),
        )
        .await
    }
    pub async fn join_with_preferences(
        token: MediaToken,
        physical_audio: bool,
        initially_muted: bool,
        frames: Arc<dyn Fn(Frame) + Send + Sync>,
        preferences: &Preferences,
    ) -> Result<Self, String> {
        let audio = if physical_audio {
            Some(CallAudio::new(preferences, false)?)
        } else {
            None
        };
        Self::join_with_audio(token, audio, initially_muted, frames, preferences).await
    }
    /// Explicit owned diagnostics use the same capture/publication/playback
    /// lifecycle with audiotestsrc/fakesink, never platform audio devices.
    pub async fn join_synthetic(
        token: MediaToken,
        initially_muted: bool,
        frames: Arc<dyn Fn(Frame) + Send + Sync>,
        preferences: &Preferences,
    ) -> Result<Self, String> {
        Self::join_with_audio(
            token,
            Some(CallAudio::new(preferences, true)?),
            initially_muted,
            frames,
            preferences,
        )
        .await
    }
    pub async fn join_controlled(
        token: MediaToken,
        synthetic: bool,
        frames: Arc<dyn Fn(Frame) + Send + Sync>,
        preferences: &Preferences,
        privacy: Arc<super::audio::TransmissionGate>,
    ) -> Result<Self, String> {
        Self::join_with_audio(
            token,
            Some(CallAudio::new_controlled(preferences, synthetic, privacy)?),
            true,
            frames,
            preferences,
        )
        .await
    }
    async fn join_with_audio(
        token: MediaToken,
        audio: Option<CallAudio>,
        initially_muted: bool,
        frames: Arc<dyn Fn(Frame) + Send + Sync>,
        preferences: &Preferences,
    ) -> Result<Self, String> {
        let output = audio.as_ref().map(|audio| audio.remote.clone());
        let receive_quality = Arc::new(AtomicU8::new(receive_level(&preferences.receive_quality)?));
        let receiver_quality = receive_quality.clone();
        let quality = Arc::new(AtomicU8::new(0));
        let connection_quality = quality.clone();
        let mut options = RoomOptions::default();
        options.join_retries = 0;
        options.connect_timeout = std::time::Duration::from_secs(15);
        // Dropping the caller during Leave must not abandon a successfully
        // connected SDK room. Let the bounded connect finish and close it if
        // the caller is gone; no microphone is published in that case.
        let (sender, receiver) = tokio::sync::oneshot::channel();
        let started = std::time::Instant::now();
        diagnostics::record("call_connect", &[("phase", DiagnosticValue::Code("start"))]);
        tokio::spawn(async move {
            let result = Room::connect(&token.server_url, &token.participant_token, options).await;
            diagnostics::record(
                "call_connect",
                &[
                    (
                        "phase",
                        DiagnosticValue::Code(if result.is_ok() {
                            "connected"
                        } else {
                            "failed"
                        }),
                    ),
                    (
                        "elapsed_ms",
                        DiagnosticValue::Count(started.elapsed().as_millis() as u64),
                    ),
                ],
            );
            if let Err(Ok((room, _))) = sender.send(result) {
                let closed = room.close().await.is_ok();
                diagnostics::record(
                    "call_connect_cancelled",
                    &[("cleanup_ok", DiagnosticValue::Bool(closed))],
                );
            }
        });
        let (room, mut events) = receiver
            .await
            .map_err(|_| "Call connection worker stopped")?
            .map_err(|error| sdk_failure(&error, "connect"))?;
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
                if let RoomEvent::ConnectionQualityChanged {
                    quality,
                    participant: livekit::participant::Participant::Local(_),
                } = &event
                {
                    use livekit::participant::ConnectionQuality;
                    connection_quality.store(
                        match quality {
                            ConnectionQuality::Excellent => 1,
                            ConnectionQuality::Good => 2,
                            ConnectionQuality::Poor => 3,
                            ConnectionQuality::Lost => 4,
                        },
                        Ordering::Relaxed,
                    );
                }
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
                    publication,
                    ..
                } = &event
                {
                    let mut stream = remote_audio_stream(audio.rtc_track());
                    let stop = track_cancel
                        .clone()
                        .unwrap_or_else(|| receiver_cancel.child_token());
                    let received = received.clone();
                    let output = output.clone();
                    let id = publication.sid().to_string();
                    streams.spawn(async move {
                        while let Some(frame) =
                            tokio::select! {_=stop.cancelled()=>None,frame=stream.next()=>frame}
                        {
                            if let Some(output) = &output {
                                output.push(&id, &frame.data);
                            }
                            if frame.data.iter().any(|sample| sample.unsigned_abs() > 100) {
                                received.fetch_add(frame.data.len(), Ordering::SeqCst);
                            }
                        }
                        if let Some(output) = &output {
                            output.remove(id).await;
                        }
                    });
                }
                if let RoomEvent::TrackSubscribed {
                    track: RemoteTrack::Video(video),
                    publication,
                    ..
                } = event
                {
                    publication
                        .set_video_quality(video_quality(receiver_quality.load(Ordering::Relaxed)));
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
                            if let Some(decoded) =
                                super::video::rgba(&buffer.to_i420(), frame.timestamp_us)
                            {
                                callback(decoded);
                            }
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
            runtime: tokio::runtime::Handle::current(),
            cancel,
            receiver: Some(receiver),
            audio,
            receive_quality,
            quality,
            audio_bitrate: preferences.audio_bitrate,
            microphone: None,
            received_audio_samples,
        };
        if call.audio.is_some()
            && let Err(error) = call.enable_microphone_muted(initially_muted).await
        {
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
        // Calls created without physical audio never acquire a different,
        // default device later. Rejoin with the user's explicit preferences.
        let audio = self.audio.as_ref().ok_or(
            "This call has no physical audio path; rejoin after selecting your audio devices",
        )?;
        let track = LocalAudioTrack::create_audio_track(
            "microphone",
            RtcAudioSource::Native(audio.source.clone()),
        );
        if muted {
            track.mute();
        }
        self.room
            .local_participant()
            .publish_track(
                LocalTrack::Audio(track.clone()),
                TrackPublishOptions {
                    source: livekit::track::TrackSource::Microphone,
                    audio_encoding: Some(livekit::options::AudioEncoding {
                        max_bitrate: u64::from(self.audio_bitrate) * 1000,
                    }),
                    ..Default::default()
                },
            )
            .await
            .map_err(|error| sdk_failure(&error, "microphone_publish"))?;
        if audio.mute(muted).is_err() {
            let _ = self
                .room
                .local_participant()
                .unpublish_track(&track.sid())
                .await;
            return Err("Microphone permission or device failed".into());
        }
        self.microphone = Some(track);
        Ok(())
    }
    pub fn mute(&self, muted: bool) -> Result<(), String> {
        let _enter = self.runtime.enter();
        if let Some(track) = &self.microphone {
            if muted {
                track.mute();
                if let Some(audio) = &self.audio {
                    audio.mute(true).map_err(|_| "Microphone stop failed")?;
                }
            } else {
                if let Some(audio) = &self.audio {
                    audio
                        .mute(false)
                        .map_err(|_| "Microphone permission or device is unavailable")?;
                }
                track.unmute();
                // Immediate UI privacy disables native delivery without changing
                // the SDK muted flag. Its unmute can therefore be a no-op.
                track.enable();
            }
        }
        Ok(())
    }
    pub fn microphone_track(&self) -> Option<LocalAudioTrack> {
        self.microphone.clone()
    }
    pub fn microphone_level(&self) -> f32 {
        self.audio
            .as_ref()
            .map(|audio| audio.capture_metrics().level)
            .unwrap_or(0.)
    }
    pub fn participants(&self) -> Vec<ParticipantStatus> {
        use livekit::participant::Participant;
        let mut participants = vec![participant_status(Participant::Local(
            self.room.local_participant(),
        ))];
        participants.extend(
            self.room
                .remote_participants()
                .into_values()
                .take(31)
                .map(|participant| participant_status(Participant::Remote(participant))),
        );
        participants[1..].sort_by(|a, b| a.identity.cmp(&b.identity));
        participants
    }
    pub fn select_device(&self, kind: &str, id: &str) -> Result<(), String> {
        let _enter = self.runtime.enter();
        if let Some(track) = &self.microphone {
            track.mute();
        }
        self.audio
            .as_ref()
            .ok_or("Audio devices are inactive")?
            .select_device(kind, id)
    }
    pub fn apply_preferences(&self, preferences: &Preferences) -> Result<(), String> {
        if let Some(audio) = &self.audio {
            audio.volumes(preferences.input_volume, preferences.output_volume)?;
            audio.noise_suppression(preferences.noise_suppression);
        }
        let level = receive_level(&preferences.receive_quality)?;
        self.receive_quality.store(level, Ordering::Relaxed);
        for participant in self.room.remote_participants().into_values() {
            for publication in participant.track_publications().into_values() {
                if publication.kind() == livekit::track::TrackKind::Video {
                    publication.set_video_quality(video_quality(level));
                }
            }
        }
        Ok(())
    }
    pub fn connection_quality(&self) -> &'static str {
        match self.quality.load(Ordering::Relaxed) {
            1 => "Excellent",
            2 => "Good",
            3 => "Poor",
            4 => "Lost",
            _ => "Unknown",
        }
    }
    pub fn error(&self) -> Option<String> {
        if self.is_disconnected() {
            Some("The voice connection ended. You can join the call again.".into())
        } else {
            self.audio.as_ref().and_then(CallAudio::error)
        }
    }
    pub fn is_disconnected(&self) -> bool {
        self.room.connection_state() == livekit::ConnectionState::Disconnected
            || self
                .receiver
                .as_ref()
                .is_some_and(tokio::task::JoinHandle::is_finished)
    }
    pub async fn close(mut self) -> Result<(), String> {
        if let Some(track) = &self.microphone {
            track.mute();
        }
        self.cancel.cancel();
        if let Some(audio) = &self.audio {
            let _ = audio.mute(true);
        }
        self.audio.take();
        let room = self.room.clone();
        // The cleanup task retains its room even if the caller cancels Leave.
        // A signaling/SDK stall must never hold the media controller forever.
        let mut cleanup = self.runtime.spawn(async move { room.close().await });
        let result =
            match tokio::time::timeout(std::time::Duration::from_secs(4), &mut cleanup).await {
                Ok(Ok(Ok(()))) | Ok(Ok(Err(livekit::RoomError::AlreadyClosed))) => Ok(()),
                Ok(_) => Err("Call cleanup failed".into()),
                Err(_) => {
                    diagnostics::record(
                        "call_cleanup",
                        &[("phase", DiagnosticValue::Code("timeout"))],
                    );
                    Err("Call cleanup timed out; local transmission has stopped".into())
                }
            };
        if let Some(mut receiver) = self.receiver.take()
            && tokio::time::timeout(std::time::Duration::from_secs(1), &mut receiver)
                .await
                .is_err()
        {
            receiver.abort();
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
        let _enter = self.runtime.enter();
        if let Some(track) = &self.microphone {
            track.mute();
        }
        self.cancel.cancel();
        if let Some(receiver) = self.receiver.take() {
            receiver.abort();
            let room = self.room.clone();
            self.runtime.spawn(async move {
                let _ = room.close().await;
            });
        }
        if let Some(audio) = &self.audio {
            let _ = audio.mute(true);
        }
    }
}

fn receive_level(value: &str) -> Result<u8, String> {
    match value {
        "low" => Ok(0),
        "medium" => Ok(1),
        "high" => Ok(2),
        _ => Err("Invalid receive quality".into()),
    }
}
fn video_quality(value: u8) -> livekit::track::VideoQuality {
    match value {
        0 => livekit::track::VideoQuality::Low,
        1 => livekit::track::VideoQuality::Medium,
        _ => livekit::track::VideoQuality::High,
    }
}

#[cfg(test)]
mod media_session_tests {
    use super::*;
    use libwebrtc::audio_source::native::NativeAudioSource;

    #[test]
    fn sdk_failures_keep_structural_categories_without_echoing_details() {
        use livekit::{RoomError, rtc_engine::EngineError};
        let errors = [
            (
                RoomError::Internal("untrusted text token=secret".into()),
                "internal",
            ),
            (
                RoomError::Engine(EngineError::Connection(
                    "wss://host/?access_token=secret".into(),
                )),
                "connection",
            ),
            (RoomError::AlreadyClosed, "closed"),
            (RoomError::TrackAlreadyPublished, "already_published"),
        ];
        for (error, category) in errors {
            assert_eq!(sdk_error_category(&error), category);
            let message = sdk_failure(&error, "connect");
            assert!(
                !message.contains("secret")
                    && !message.contains("host")
                    && !message.contains("untrusted")
            );
            assert!(message.len() < 200);
        }
    }

    #[test]
    fn missing_participant_names_are_truthful_and_bounded() {
        assert_eq!(participant_name(" \n", true), "You");
        assert_eq!(participant_name(" \n", false), "Participant");
        assert_eq!(participant_name("  Łucja\nŻak  ", false), "ŁucjaŻak");
        assert_eq!(
            participant_name(&"界".repeat(200), false).chars().count(),
            128
        );
    }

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
    async fn owned_coalesced_native_privacy_disable_is_reopened_by_final_unmute() {
        let call = Call::join_synthetic(
            owned_token("ORBITCHAT_MEDIA_TEST_TOKEN"),
            false,
            Arc::new(|_| {}),
            &Preferences::default(),
        )
        .await
        .unwrap();
        let track = call.microphone_track().unwrap();
        assert!(!track.is_muted());
        track.disable();
        call.mute(false).unwrap();
        assert!(
            track.is_enabled(),
            "Coalesced mute/unmute left native transmission disabled"
        );
        call.close().await.unwrap();
    }

    #[tokio::test]
    #[ignore = "requires an explicitly owned loopback LiveKit fixture; no physical devices"]
    async fn owned_receive_stall_keeps_recent_audio_instead_of_a_hundred_ms_backlog() {
        use futures_util::FutureExt;
        let token = owned_token("ORBITCHAT_MEDIA_TEST_RECEIVER_TOKEN");
        let mut options = RoomOptions::default();
        options.join_retries = 0;
        let (receiver, mut events) =
            Room::connect(&token.server_url, &token.participant_token, options)
                .await
                .unwrap();
        let sender = Call::join_synthetic(
            owned_token("ORBITCHAT_MEDIA_TEST_TOKEN"),
            false,
            Arc::new(|_| {}),
            &Preferences {
                noise_suppression: false,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let mut stream = tokio::time::timeout(std::time::Duration::from_secs(5), async {
            loop {
                if let Some(RoomEvent::TrackSubscribed {
                    track: RemoteTrack::Audio(track),
                    ..
                }) = events.recv().await
                {
                    break remote_audio_stream(track.rtc_track());
                }
            }
        })
        .await
        .unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            loop {
                if stream
                    .next()
                    .await
                    .unwrap()
                    .data
                    .iter()
                    .any(|sample| sample.unsigned_abs() > 100)
                {
                    break;
                }
            }
        })
        .await
        .unwrap();
        // Keep the decoder running while the application cannot poll its stream.
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        let mut queued_samples = 0;
        for _ in 0..20 {
            let Some(Some(frame)) = stream.next().now_or_never() else {
                break;
            };
            queued_samples += frame.data.len();
        }
        sender.close().await.unwrap();
        receiver.close().await.unwrap();
        let queued_ms = queued_samples as f64 / 48.;
        println!(
            "VOICE_RECEIVE_BACKLOG {}",
            serde_json::json!({"physical_devices":false,"consumer_stall_ms":250,"queued_pcm_ms":queued_ms})
        );
        assert!(
            queued_ms <= 40.,
            "Decoded audio retained {queued_ms} ms after an application stall"
        );
    }

    #[tokio::test]
    #[ignore = "requires an explicitly owned loopback LiveKit fixture; no physical devices"]
    async fn owned_repeated_voice_join_leave() {
        let mut samples = Vec::new();
        for _ in 0..3 {
            let started = std::time::Instant::now();
            let call = tokio::time::timeout(
                std::time::Duration::from_secs(15),
                Call::join_synthetic(
                    owned_token("ORBITCHAT_MEDIA_TEST_TOKEN"),
                    false,
                    Arc::new(|_| {}),
                    &Preferences {
                        noise_suppression: false,
                        ..Default::default()
                    },
                ),
            )
            .await
            .unwrap()
            .unwrap();
            let join_ms = started.elapsed().as_secs_f64() * 1000.;
            let microphone = call.microphone_track().unwrap();
            assert!(!microphone.is_muted());
            call.mute(true).unwrap();
            assert!(microphone.is_muted());
            call.mute(false).unwrap();
            assert!(microphone.is_enabled());
            let started = std::time::Instant::now();
            tokio::time::timeout(std::time::Duration::from_secs(5), call.close())
                .await
                .unwrap()
                .unwrap();
            samples.push(serde_json::json!({"join_ms":join_ms,"leave_ms":started.elapsed().as_secs_f64()*1000.}));
        }
        println!(
            "VOICE_JOIN_LEAVE {}",
            serde_json::json!({"physical_devices":false,"scope":"owned_sfu_synthetic_capture_publication_and_cleanup","samples":samples})
        );
    }

    #[tokio::test]
    #[ignore = "requires an explicitly owned loopback LiveKit fixture; no physical devices"]
    async fn owned_closed_connection_is_reported_and_cleanup_is_idempotent() {
        let call = Call::join(
            owned_token("ORBITCHAT_MEDIA_TEST_TOKEN"),
            false,
            Arc::new(|_| {}),
        )
        .await
        .unwrap();
        call.room.close().await.unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(1), async {
            while call.error().is_none() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("A closed native room still appeared connected to the controller");
        tokio::time::timeout(std::time::Duration::from_secs(5), call.close())
            .await
            .unwrap()
            .unwrap();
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
        let local = call.participants();
        assert!(
            local
                .iter()
                .any(|participant| participant.local && participant.microphone_enabled)
        );
        let remote = receiver.participants();
        assert!(remote.len() <= 32);
        assert!(remote.iter().any(|participant| !participant.local
            && participant.identity == call.room.local_participant().identity().to_string()
            && participant.microphone_enabled));
        assert!(
            receiver.received_audio_samples.load(Ordering::SeqCst) > 0,
            "real receiver heard no synthetic PCM"
        );
        call.mute(true).unwrap();
        assert!(track.is_muted());
        assert!(
            call.participants()
                .iter()
                .any(|participant| participant.local && !participant.microphone_enabled)
        );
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
