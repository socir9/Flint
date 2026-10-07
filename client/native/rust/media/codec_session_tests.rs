//! Actual owned-SFU codec negotiation and decoded frames; no platform devices.
use super::*;
use futures_util::StreamExt;
use libwebrtc::{
    stats::RtcStats,
    video_stream::native::{NativeVideoStream, NativeVideoStreamOptions},
};
use livekit::{RoomEvent, RoomOptions, track::RemoteTrack};
use std::time::Duration;

async fn codec_roundtrip(
    sender: &Room,
    events: &mut tokio::sync::mpsc::UnboundedReceiver<RoomEvent>,
    codec: &str,
) -> Result<serde_json::Value, String> {
    let (_, options) = screen_options("720p", codec, 1234)?;
    let source = NativeVideoSource::new(
        VideoResolution {
            width: 320,
            height: 180,
        },
        true,
    );
    let track = LocalVideoTrack::create_video_track(
        &format!("owned-selected-{codec}"),
        RtcVideoSource::Native(source.clone()),
    );
    sender
        .local_participant()
        .publish_track(LocalTrack::Video(track.clone()), options)
        .await
        .map_err(|_| "SFU rejected selected codec publication".to_owned())?;
    let cancel = tokio_util::sync::CancellationToken::new();
    let stop = cancel.clone();
    let producer = tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_millis(33));
        let mut index = 0;
        loop {
            tokio::select! { biased; _ = stop.cancelled() => break, _ = tick.tick() => {} }
            let mut buffer = I420Buffer::new(320, 180);
            let (y, u, v) = buffer.data_mut();
            // Keep each brightness for several frames so 15-fps screen
            // adaptation cannot consistently discard one of the two values.
            y.fill(if (index / 7) % 2 == 0 { 40 } else { 190 });
            u.fill(128);
            v.fill(128);
            source.capture_frame(&VideoFrame {
                rotation: VideoRotation::VideoRotation0,
                timestamp_us: chrono::Utc::now().timestamp_micros(),
                frame_metadata: None,
                buffer,
            });
            index += 1;
        }
    });
    let result = tokio::time::timeout(Duration::from_secs(12), async {
        let (video, publication) = loop {
            match events.recv().await {
                Some(RoomEvent::TrackSubscribed {
                    track: RemoteTrack::Video(video),
                    publication,
                    ..
                }) if video.sid() == track.sid() => break (video, publication),
                None => return Err("Owned receiver event stream ended".to_owned()),
                _ => {}
            }
        };
        let expected = format!("video/{codec}");
        if !publication.mime_type().eq_ignore_ascii_case(&expected) {
            return Err("SFU publication silently selected a different codec".into());
        }
        let mut frames = NativeVideoStream::with_options(
            video.rtc_track(),
            NativeVideoStreamOptions {
                queue_size_frames: Some(2),
            },
        );
        let mut received = 0usize;
        let mut low = u8::MAX;
        let mut high = u8::MIN;
        while received < 3 || high.saturating_sub(low) < 80 {
            let frame = frames.next().await.ok_or("Decoded video stream ended")?;
            if (frame.buffer.width(), frame.buffer.height()) != (320, 180) {
                return Err("Decoded video has unexpected dimensions".into());
            }
            let decoded = rgba(&frame.buffer.to_i420(), frame.timestamp_us)
                .ok_or("Decoded frame is invalid")?;
            low = low.min(decoded.rgba[0]);
            high = high.max(decoded.rgba[0]);
            received += 1;
        }
        loop {
            let stats = track
                .get_stats()
                .await
                .map_err(|_| "Sender statistics unavailable")?;
            let outgoing = stats.iter().find_map(|stat| match stat {
                RtcStats::OutboundRtp(value)
                    if value.outbound.frames_encoded >= 3 && value.sent.bytes_sent > 0 =>
                {
                    Some(value)
                }
                _ => None,
            });
            if let Some(outgoing) = outgoing {
                let mime = stats
                    .iter()
                    .find_map(|stat| match stat {
                        RtcStats::Codec(value) if value.rtc.id == outgoing.stream.codec_id => {
                            Some(value.codec.mime_type.as_str())
                        }
                        _ => None,
                    })
                    .ok_or("Sender codec statistics are missing")?;
                if !mime.eq_ignore_ascii_case(&expected) {
                    return Err("Encoder silently selected a different codec".into());
                }
                return Ok(serde_json::json!({
                    "result":"PASS", "codec":codec, "negotiated_mime":mime,
                    "encoded_frames":outgoing.outbound.frames_encoded,
                    "sent_bytes":outgoing.sent.bytes_sent, "decoded_frames":received,
                    "decoded_brightness_range":[low, high], "configured_max_bitrate":1_234_000,
                    "simulcast":false,
                }));
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .unwrap_or_else(|_| {
        Err("Selected codec produced no proven encoded/decoded stream before timeout".into())
    });
    cancel.cancel();
    let _ = producer.await;
    let cleanup = sender
        .local_participant()
        .unpublish_track(&track.sid())
        .await;
    if cleanup.is_err() && result.is_ok() {
        return Err("Selected codec test publication could not be released".into());
    }
    result
}

#[tokio::test]
#[ignore = "requires an explicitly owned loopback LiveKit fixture; no physical devices"]
async fn owned_livekit_selected_codecs_encode_and_decode_real_frames() {
    let server =
        std::env::var("ORBITCHAT_MEDIA_TEST_SERVER").expect("owned LiveKit server required");
    let url = url::Url::parse(&server).unwrap();
    assert_eq!(url.scheme(), "ws");
    assert_eq!(url.host_str(), Some("127.0.0.1"));
    assert!(url.port().is_some());
    let token = std::env::var("ORBITCHAT_MEDIA_TEST_TOKEN").unwrap();
    let receiver_token = std::env::var("ORBITCHAT_MEDIA_TEST_RECEIVER_TOKEN").unwrap();
    let artifact =
        std::path::PathBuf::from(std::env::var_os("ORBITCHAT_MEDIA_TEST_ARTIFACTS").unwrap())
            .join("codec-roundtrips.json");
    let mut options = RoomOptions::default();
    options.join_retries = 0;
    options.connect_timeout = Duration::from_secs(10);
    let (receiver, mut events) = Room::connect(&server, &receiver_token, options.clone())
        .await
        .unwrap();
    let (sender, _sender_events) = Room::connect(&server, &token, options).await.unwrap();
    let mut evidence = Vec::new();
    let mut failures = Vec::new();
    let mut passed = 0;
    for codec in codec_support() {
        let record = if !codec.can_encode || !codec.can_decode {
            serde_json::json!({"codec":codec.id, "result":"NOT RUN", "can_encode":codec.can_encode, "can_decode":codec.can_decode,
                "reason":"Bundled WebRTC does not advertise both encoder and decoder"})
        } else {
            match codec_roundtrip(&sender, &mut events, codec.id).await {
                Ok(record) => {
                    passed += 1;
                    record
                }
                Err(reason) => {
                    failures.push(format!("{}: {reason}", codec.id));
                    serde_json::json!({"codec":codec.id,"result":"FAIL","reason":reason})
                }
            }
        };
        evidence.push(record);
        std::fs::write(&artifact, serde_json::to_vec_pretty(&evidence).unwrap()).unwrap();
    }
    sender.close().await.unwrap();
    receiver.close().await.unwrap();
    assert!(
        passed > 0,
        "No advertised codec completed an actual SFU roundtrip"
    );
    assert!(failures.is_empty(), "{}", failures.join("; "));
}
