//! Controlled synthetic PCM -> production capture -> Opus/SFU -> production
//! mix/playback submission timing. No OS audio devices and no physical latency claim.
use super::*;
use futures_util::StreamExt;
use libwebrtc::audio_stream::native::{NativeAudioStream, NativeAudioStreamOptions};
use livekit::{Room, RoomEvent, RoomOptions, options::TrackPublishOptions, track::*};
use std::time::{Duration, Instant};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires owned loopback LiveKit; measures synthetic latency only"]
async fn measured_synthetic_capture_opus_sfu_playback_submission() {
    let url = std::env::var("ORBITCHAT_MEDIA_TEST_SERVER").unwrap();
    assert!(url.starts_with("ws://127.0.0.1:"));
    let mut options = RoomOptions::default();
    options.join_retries = 0;
    let (sender_room, _) = Room::connect(
        &url,
        &std::env::var("ORBITCHAT_MEDIA_TEST_TOKEN").unwrap(),
        options.clone(),
    )
    .await
    .unwrap();
    let (receiver_room, mut events) = Room::connect(
        &url,
        &std::env::var("ORBITCHAT_MEDIA_TEST_RECEIVER_TOKEN").unwrap(),
        options,
    )
    .await
    .unwrap();
    let sending = CallAudio::new(
        &crate::preferences::Preferences {
            input_volume: 0.,
            noise_suppression: false,
            ..Default::default()
        },
        true,
    )
    .unwrap();
    let receiving = CallAudio::new(
        &crate::preferences::Preferences {
            output_volume: 1.,
            ..Default::default()
        },
        true,
    )
    .unwrap();
    // Keep the source waveform identical in baseline and candidate runs.
    for source in sending
        .input
        .lock()
        .unwrap()
        .0
        .iterate_sources()
        .into_iter()
        .flatten()
    {
        if source.find_property("freq").is_some() {
            source.set_property("freq", 440.0f64);
        }
    }
    let (rendered, mut observations) = mpsc::channel(512);
    let pad = receiving
        .output
        .lock()
        .unwrap()
        .source
        .static_pad("src")
        .unwrap();
    let probe = pad
        .add_probe(gst::PadProbeType::BUFFER, move |_, info| {
            if let Some(gst::PadProbeData::Buffer(buffer)) = &info.data
                && let Ok(bytes) = buffer.map_readable()
            {
                let audible = bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .any(|v| i16::from_le_bytes(*v).unsigned_abs() > 100);
                let _ = rendered.try_send((Instant::now(), audible));
            }
            gst::PadProbeReturn::Ok
        })
        .unwrap();
    let output = receiving.remote.clone();
    let (ready, subscribed) = tokio::sync::oneshot::channel();
    let receive = tokio::spawn(async move {
        while let Some(event) = events.recv().await {
            if let RoomEvent::TrackSubscribed {
                track: RemoteTrack::Audio(track),
                ..
            } = event
            {
                let mut stream = NativeAudioStream::with_options(
                    track.rtc_track(),
                    48_000,
                    1,
                    NativeAudioStreamOptions {
                        queue_size_frames: Some(10),
                    },
                );
                let _ = ready.send(());
                while let Some(frame) = stream.next().await {
                    output.push("owned-latency-peer", &frame.data);
                }
                break;
            }
        }
    });
    let track = LocalAudioTrack::create_audio_track(
        "owned-latency-PCM",
        RtcAudioSource::Native(sending.source.clone()),
    );
    sender_room
        .local_participant()
        .publish_track(
            LocalTrack::Audio(track),
            TrackPublishOptions {
                source: TrackSource::Microphone,
                ..Default::default()
            },
        )
        .await
        .unwrap();
    sending.mute(false).unwrap();
    tokio::time::timeout(Duration::from_secs(5), subscribed)
        .await
        .unwrap()
        .unwrap();
    let mut values = Vec::new();
    for _ in 0..7 {
        sending.volumes(0., 1.).unwrap();
        // Drain prior decoded/PLC speech and require sustained actual silence
        // before marking a new burst. This measures a warmed transport.
        let mut silent = 0;
        tokio::time::timeout(Duration::from_secs(3), async {
            while silent < 35 {
                let (_, audible) = observations.recv().await.unwrap();
                silent = if audible { 0 } else { silent + 1 };
            }
        })
        .await
        .unwrap();
        while observations.try_recv().is_ok() {}
        let start = Instant::now();
        sending.volumes(1., 1.).unwrap();
        let elapsed = tokio::time::timeout(Duration::from_secs(3), async {
            loop {
                let (at, audible) = observations.recv().await.unwrap();
                if audible && at >= start {
                    break at.duration_since(start).as_secs_f64() * 1000.;
                }
            }
        })
        .await
        .unwrap();
        values.push(elapsed);
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
    let mut sorted = values.clone();
    sorted.sort_by(f64::total_cmp);
    println!(
        "SYNTHETIC_VOICE_LATENCY {}",
        serde_json::json!({
            "scope":"synthetic_capture_to_playback_submission", "physical_devices":false,
            "warm_burst_ms":values,"median_ms":sorted[3],"maximum_ms":sorted[6],
            "capture_device_latency":"not_measured","encoding_latency":"included_not_separable",
            "network_latency":"included_owned_sfu_network","jitter_buffer_latency":"included_not_separable",
            "playback_device_latency":"not_measured","physical_end_to_end_latency":"not_measured"
        })
    );
    pad.remove_probe(probe);
    sending.mute(true).unwrap();
    sender_room.close().await.unwrap();
    receiver_room.close().await.unwrap();
    receive.abort();
}
