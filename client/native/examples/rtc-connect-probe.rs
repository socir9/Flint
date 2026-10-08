//! Explicit synthetic RTC transport probe. Credentials arrive only on stdin.
//! No microphone, camera, screen, speakers, profile or user account is opened.
use std::io::Read;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut input = String::new();
    std::io::stdin().take(32_768).read_to_string(&mut input)?;
    let config: serde_json::Value = serde_json::from_str(&input)?;
    let url = config["url"].as_str().ok_or("Missing URL")?;
    let token = config["token"].as_str().ok_or("Missing scoped token")?;
    let room = config["room"].as_str().ok_or("Missing synthetic room")?;
    if !room.starts_with("orbitchat-diagnostic-") || room.len() > 80 {
        return Err("Only a newly owned synthetic diagnostic room is permitted".into());
    }
    let parsed = url::Url::parse(url)?;
    if !(parsed.scheme() == "wss"
        || parsed.scheme() == "ws" && matches!(parsed.host_str(), Some("127.0.0.1" | "localhost")))
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err("Use TLS or an owned loopback signaling fixture".into());
    }
    let mut options = livekit::RoomOptions::default();
    options.join_retries = 0;
    options.connect_timeout = std::time::Duration::from_secs(15);
    options.single_peer_connection = config["single_peer_connection"].as_bool().unwrap_or(true);
    let started = std::time::Instant::now();
    let result = livekit::Room::connect(url, token, options.clone()).await;
    let category = match &result {
        Ok(_) => "connected",
        Err(livekit::RoomError::Engine(livekit::rtc_engine::EngineError::Connection(_))) => {
            "connection"
        }
        Err(livekit::RoomError::Engine(livekit::rtc_engine::EngineError::Signal(_))) => "signaling",
        Err(_) => "sdk_error",
    };
    let mut summary = serde_json::json!({
        "single_peer_connection": options.single_peer_connection,
        "result": category, "elapsed_ms": started.elapsed().as_millis(),
        "physical_devices": false,
    });
    if let Ok((connected, _)) = result {
        if connected.name() != room {
            connected.close().await.ok();
            return Err("Token did not target the diagnostic room".into());
        }
        let media_result = if let Some(receiver_token) = config["receiver_token"].as_str() {
            synthetic_audio(&connected, url, receiver_token, options).await
        } else {
            Ok(0)
        };
        connected
            .close()
            .await
            .map_err(|_| "Diagnostic room cleanup failed")?;
        summary["received_audio_samples"] = media_result
            .map_err(|_| "Synthetic audio did not arrive")?
            .into();
        println!("{summary}");
        Ok(())
    } else {
        println!("{summary}");
        Err("Synthetic RTC connection failed; no SDK payload was logged".into())
    }
}

async fn synthetic_audio(
    sender: &livekit::Room,
    url: &str,
    token: &str,
    options: livekit::RoomOptions,
) -> Result<usize, &'static str> {
    use futures_util::StreamExt;
    use libwebrtc::{
        audio_source::native::NativeAudioSource, audio_stream::native::NativeAudioStream,
        prelude::*,
    };
    use livekit::{RoomEvent, options::TrackPublishOptions, track::*};
    let (receiver, mut events) = livekit::Room::connect(url, token, options)
        .await
        .map_err(|_| "receiver connect")?;
    if receiver.name() != sender.name() {
        receiver.close().await.ok();
        return Err("receiver room");
    }
    let receive = tokio::spawn(async move {
        while let Some(event) = events.recv().await {
            if let RoomEvent::TrackSubscribed {
                track: RemoteTrack::Audio(track),
                ..
            } = event
            {
                let mut stream = NativeAudioStream::new(track.rtc_track(), 48_000, 1);
                let mut samples = 0;
                while let Some(frame) = stream.next().await {
                    samples += frame
                        .data
                        .iter()
                        .filter(|sample| sample.unsigned_abs() > 100)
                        .count();
                    if samples >= 4_800 {
                        return samples;
                    }
                }
            }
        }
        0
    });
    let source = NativeAudioSource::new(AudioSourceOptions::default(), 48_000, 1, 100);
    let track = LocalAudioTrack::create_audio_track(
        "synthetic-diagnostic",
        RtcAudioSource::Native(source.clone()),
    );
    let publication = sender
        .local_participant()
        .publish_track(
            LocalTrack::Audio(track),
            TrackPublishOptions {
                source: TrackSource::Microphone,
                ..Default::default()
            },
        )
        .await;
    if publication.is_err() {
        receive.abort();
        receiver.close().await.ok();
        return Err("publish");
    }
    for tick in 0..150 {
        let data: Vec<i16> = (0..480)
            .map(|i| {
                (((tick * 480 + i) as f64 * 440.0 * std::f64::consts::TAU / 48_000.0).sin()
                    * 6_000.0) as i16
            })
            .collect();
        source
            .capture_frame(&AudioFrame {
                data: data.into(),
                sample_rate: 48_000,
                num_channels: 1,
                samples_per_channel: 480,
            })
            .await
            .map_err(|_| "synthetic PCM")?;
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let received = tokio::time::timeout(std::time::Duration::from_secs(5), receive).await;
    receiver.close().await.map_err(|_| "receiver cleanup")?;
    match received {
        Ok(Ok(samples)) if samples >= 4_800 => Ok(samples),
        _ => Err("receive"),
    }
}
