#![cfg(feature = "synthetic-media-tests")]
use screenshare::{
    rtc::{Rtc, VideoSettings},
    video_policy::Codec,
};
use std::{sync::atomic::Ordering, time::Duration};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "Requires desktop-media-fixtures.py with disposable signaling"]
async fn share_120_keeps_decoding() {
    let url = "ws://127.0.0.1:17980";
    let connect = |who| async move {
        Rtc::connect_synthetic(url, &std::env::var(who).unwrap())
            .await
            .unwrap()
    };
    let receiver = connect("FLINT_OWNED_VIDEO_RECEIVER").await;
    let sender = connect("FLINT_OWNED_VIDEO_SENDER").await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    let (request_cancel, request_id) = sender.capture_request();
    sender
        .start_video(VideoSettings {
            synthetic: true,
            device: String::new(),
            resolution: "1280x720".into(),
            frame_rate: 120,
            bitrate_bps: 0,
            codec: Codec::H264,
            camera: false,
            capture_audio: false,
            audio_bitrate_bps: 128_000,
            request_cancel,
            request_id,
        })
        .await
        .unwrap();
    let mut previous = 0;
    let mut peak = 0.0_f32;
    let mut stalls = 0;
    let mut decoded_rates = Vec::new();
    for tick in 1..=15 {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let received = receiver.frames_received.load(Ordering::Relaxed);
        let stats = sender.stats.lock().unwrap().clone();
        let decode = receiver.receive_stats.lock().unwrap().receive_fps;
        if tick > 4 {
            decoded_rates.push(decode.unwrap_or_default());
        }
        println!(
            "t={tick} processed={} decoded={decode:?} {}",
            received - previous,
            stats.label()
        );
        peak = peak.max(stats.capture_fps.unwrap_or_default());
        if tick > 4 && received == previous {
            stalls += 1;
        }
        previous = received;
    }
    sender.stop_video().await;
    sender.close().await;
    receiver.close().await;
    assert_eq!(stalls, 0);
    assert!((115.0..=123.0).contains(&peak), "capture rate: {peak}");
    decoded_rates.sort_by(f32::total_cmp);
    assert!(
        decoded_rates[decoded_rates.len() / 2] >= 110.0,
        "decoder rates: {decoded_rates:?}"
    );
}
