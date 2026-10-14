//! Explicitly opted-in loopback SFU test. Synthetic I420; no display/audio device.
use futures_util::StreamExt;
use libwebrtc::{
    video_frame::{I420Buffer, VideoFrame, VideoRotation},
    video_source::{native::NativeVideoSource, RtcVideoSource, VideoResolution},
    video_stream::native::NativeVideoStream,
};
use livekit::{
    track::{LocalTrack, LocalVideoTrack, RemoteTrack},
    Room, RoomEvent, RoomOptions,
};
use screenshare::{
    media_stats::Sampler,
    video_policy::{publish_options, Codec},
};
use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};
#[tokio::test]
#[ignore = "Requires an isolated local LiveKit service and short-lived fixture tokens"]
async fn synthetic_video_is_encoded_and_decoded_with_requested_codec() {
    let url = std::env::var("ORBITCHAT_TEST_LIVEKIT_URL").expect("isolated service URL");
    let parsed = url::Url::parse(&url).unwrap();
    assert_eq!(parsed.scheme(), "ws");
    assert!(
        matches!(parsed.host_str(), Some("127.0.0.1" | "localhost")),
        "test must be loopback"
    );
    let tokens: serde_json::Value = serde_json::from_slice(
        &std::fs::read(std::env::var("ORBITCHAT_TEST_MEDIA_TOKENS").unwrap()).unwrap(),
    )
    .unwrap();
    let codec = Codec::setting(&std::env::var("ORBITCHAT_TEST_CODEC").unwrap()).unwrap();
    let fps = std::env::var("ORBITCHAT_TEST_FPS")
        .unwrap_or_else(|_| "60".into())
        .parse::<u64>()
        .unwrap();
    let runtime = livekit::rtc_engine::lk_runtime::LkRuntime::instance();
    let send = runtime
        .pc_factory()
        .get_rtp_sender_capabilities(libwebrtc::MediaType::Video);
    assert!(
        send.codecs
            .iter()
            .any(|c| c.mime_type.eq_ignore_ascii_case(codec.mime())),
        "Requested codec not available in this runtime"
    );
    let (receiver, mut events) = Room::connect(
        &url,
        tokens["receiver"].as_str().unwrap(),
        RoomOptions::default(),
    )
    .await
    .unwrap();
    let count = Arc::new(AtomicU64::new(0));
    let received = count.clone();
    let receive_task = tokio::spawn(async move {
        while let Some(event) = events.recv().await {
            if let RoomEvent::TrackSubscribed {
                track: RemoteTrack::Video(track),
                ..
            } = event
            {
                let mut stream = NativeVideoStream::new(track.rtc_track());
                while let Some(frame) = stream.next().await {
                    assert!(frame.buffer.width() > 0 && frame.buffer.height() > 0);
                    received.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
    });
    let (sender, _) = Room::connect(
        &url,
        tokens["sender"].as_str().unwrap(),
        RoomOptions::default(),
    )
    .await
    .unwrap();
    let (width, height) = (1920, 1080);
    let source = NativeVideoSource::new(VideoResolution { width, height }, true);
    let track =
        LocalVideoTrack::create_video_track("synthetic", RtcVideoSource::Native(source.clone()));
    let publication = sender
        .local_participant()
        .publish_track(
            LocalTrack::Video(track.clone()),
            publish_options(codec, width, height, fps, 0, false),
        )
        .await
        .unwrap();
    let started = std::time::Instant::now();
    let mut interval = tokio::time::interval(Duration::from_nanos(1_000_000_000 / fps));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut sampler = Sampler::default();
    let mut actual = None;
    for index in 0..fps * 5 {
        interval.tick().await;
        let mut pixels = I420Buffer::new(width, height);
        let (y, u, v) = pixels.data_mut();
        y.fill((index % 150 + 32) as u8);
        u.fill(90);
        v.fill(150);
        let mut frame = VideoFrame::new(VideoRotation::VideoRotation0, pixels);
        frame.timestamp_us = started.elapsed().as_micros() as i64;
        source.capture_frame(&frame);
        if index % fps == 0 {
            let stats = tokio::time::timeout(Duration::from_secs(3), track.get_stats())
                .await
                .unwrap()
                .unwrap();
            let sample = sampler.sample(&stats);
            if sample.frames_encoded > 0 {
                actual = sample.codec.clone();
            }
            println!(
                "{} receiver_frames={}",
                sample.label(),
                count.load(Ordering::Relaxed)
            );
        }
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(
        actual.as_deref(),
        Some(codec.mime()),
        "actual RTP codec must match selected codec"
    );
    assert!(
        count.load(Ordering::Relaxed) >= 5,
        "receiver must decode actual frames"
    );
    sender
        .local_participant()
        .unpublish_track(&publication.sid())
        .await
        .unwrap();
    sender.close().await.unwrap();
    receiver.close().await.unwrap();
    receive_task.abort();
    let _ = receive_task.await;
}

#[cfg(feature = "synthetic-media-tests")]
#[tokio::test]
#[ignore = "Requires isolated local SFU and fixture tokens advertising decoder capabilities"]
async fn capture_pipeline_fallback_and_restart_release_the_child() {
    use screenshare::rtc::{Rtc, VideoSettings};
    use tokio_util::sync::CancellationToken;
    let url = std::env::var("ORBITCHAT_TEST_LIVEKIT_URL").unwrap();
    assert!(url.starts_with("ws://127.0.0.1:"));
    let tokens: serde_json::Value = serde_json::from_slice(
        &std::fs::read(std::env::var("ORBITCHAT_TEST_MEDIA_TOKENS").unwrap()).unwrap(),
    )
    .unwrap();
    let receiver = Rtc::connect(
        &url,
        tokens["receiver"].as_str().unwrap(),
        false,
        CancellationToken::new(),
    )
    .await
    .unwrap();
    let sender = Rtc::connect(
        &url,
        tokens["sender"].as_str().unwrap(),
        false,
        CancellationToken::new(),
    )
    .await
    .unwrap();
    tokio::time::sleep(Duration::from_secs(1)).await;
    let resolution =
        std::env::var("ORBITCHAT_TEST_PIPELINE_SIZE").unwrap_or_else(|_| "320x180".into());
    let fps = std::env::var("ORBITCHAT_TEST_FPS")
        .unwrap_or_else(|_| "60".into())
        .parse()
        .unwrap();
    let bitrate = std::env::var("ORBITCHAT_TEST_PIPELINE_BITRATE")
        .unwrap_or_else(|_| "0".into())
        .parse()
        .unwrap();
    for codec in [Codec::Hevc, Codec::Av1] {
        let before = receiver.frames_received.load(Ordering::Relaxed);
        let (request_cancel, request_id) = sender.capture_request();
        sender
            .start_video(VideoSettings {
                synthetic: true,
                device: String::new(),
                resolution: resolution.clone(),
                frame_rate: fps,
                bitrate_bps: bitrate,
                codec,
                camera: false,
                capture_audio: false,
                audio_bitrate_bps: 128_000,
                request_cancel,
                request_id,
            })
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                let stats = sender.stats.lock().unwrap().clone();
                if stats.frames_encoded > 0 && stats.codec.is_some() {
                    let expected = if codec == Codec::Hevc {
                        Codec::H264
                    } else {
                        codec
                    };
                    assert_eq!(stats.codec.as_deref(), Some(expected.mime()));
                    assert_eq!(stats.fallback.is_some(), codec == Codec::Hevc);
                    println!("pipeline {}", stats.label());
                    break;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        })
        .await
        .unwrap();
        tokio::time::timeout(Duration::from_secs(5), async {
            while receiver.frames_received.load(Ordering::Relaxed) <= before {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .expect("receiver must decode this publication");
        tokio::time::sleep(Duration::from_secs(2)).await;
        println!("steady pipeline {}", sender.stats.lock().unwrap().label());
        let received_stats = receiver.receive_stats.lock().unwrap().clone();
        let expected = if codec == Codec::Hevc {
            Codec::H264
        } else {
            codec
        };
        assert_eq!(received_stats.codec.as_deref(), Some(expected.mime()));
        assert!(
            received_stats.decoder.is_some(),
            "decoder implementation must be reported by real WebRTC"
        );
        println!("receiver {}", received_stats.label());
        #[cfg(target_os = "linux")]
        let children = ffmpeg_children();
        #[cfg(target_os = "linux")]
        assert!(
            !children.is_empty(),
            "test must exercise a real FFmpeg child"
        );
        tokio::time::timeout(Duration::from_secs(5), sender.stop_video())
            .await
            .unwrap();
        assert!(!sender.capture_requested());
        #[cfg(target_os = "linux")]
        for pid in children {
            assert!(
                !std::path::Path::new(&format!("/proc/{pid}")).exists(),
                "FFmpeg child remains after stop"
            );
        }
    }
    sender.close().await;
    receiver.close().await;
}

#[cfg(target_os = "linux")]
fn ffmpeg_children() -> Vec<u32> {
    std::fs::read_dir("/proc")
        .unwrap()
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let pid: u32 = entry.file_name().to_str()?.parse().ok()?;
            let status = std::fs::read_to_string(entry.path().join("status")).ok()?;
            let parent = status
                .lines()
                .find_map(|line| line.strip_prefix("PPid:"))
                .and_then(|value| value.trim().parse::<u32>().ok())?;
            (parent == std::process::id()
                && std::fs::read_to_string(entry.path().join("comm"))
                    .ok()?
                    .trim()
                    == "ffmpeg")
                .then_some(pid)
        })
        .collect()
}
