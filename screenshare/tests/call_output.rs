//! Local SFU only. The dedicated Pulse server supplies a virtual microphone and two null sinks.
#![cfg(target_os = "linux")]
use screenshare::{audio_playback, rtc::Rtc};
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio_util::sync::CancellationToken;

async fn tone_on(sink: &str) -> f64 {
    let mut child = tokio::process::Command::new("pacat")
        .args([
            "--record",
            "--raw",
            "--format=s16le",
            "--rate=48000",
            "--channels=1",
            "--latency-msec=50",
            "--device",
            &format!("{sink}.monitor"),
        ])
        .stdout(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut pcm = vec![0; 48000];
    tokio::time::timeout(
        Duration::from_secs(5),
        child.stdout.take().unwrap().read_exact(&mut pcm),
    )
    .await
    .unwrap()
    .unwrap();
    child.kill().await.unwrap();
    let (mut sin, mut cos) = (0., 0.);
    for (i, pair) in pcm.chunks_exact(2).enumerate() {
        let v = i16::from_le_bytes([pair[0], pair[1]]) as f64;
        let phase = i as f64 * std::f64::consts::TAU * 440. / 48000.;
        sin += v * phase.sin();
        cos += v * phase.cos();
    }
    sin.hypot(cos) / 24000.
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
#[ignore = "Requires disposable loopback LiveKit, a private 440 Hz source and two null sinks"]
async fn remote_voice_moves_between_outputs_mid_call() {
    let server = std::env::var("PULSE_SERVER").unwrap();
    assert!(server.starts_with("unix:/tmp/flint-owned-audio-") && !server.contains(".."));
    let url = std::env::var("ORBITCHAT_TEST_LIVEKIT_URL").unwrap();
    assert_eq!(url, "ws://127.0.0.1:37880");
    assert_eq!(
        screenshare::audio_devices::default_source().unwrap(),
        "flint_sine_a"
    );
    let tokens: serde_json::Value = serde_json::from_slice(
        &std::fs::read(std::env::var("ORBITCHAT_TEST_MEDIA_TOKENS").unwrap()).unwrap(),
    )
    .unwrap();
    let sender = Rtc::connect(
        &url,
        tokens["sender"].as_str().unwrap(),
        true,
        CancellationToken::new(),
    )
    .await
    .unwrap();
    let receiver = Rtc::connect(
        &url,
        tokens["receiver"].as_str().unwrap(),
        false,
        CancellationToken::new(),
    )
    .await
    .unwrap();
    tokio::time::sleep(Duration::from_secs(3)).await;
    let first = tone_on("flint_a").await;
    audio_playback::set_output("flint_b".into());
    tokio::time::sleep(Duration::from_secs(1)).await;
    let second = tone_on("flint_b").await;
    let old = tone_on("flint_a").await;
    println!("440 Hz amplitude before={first:.1}, after={second:.1}, previous sink={old:.1}");
    println!(
        "sender={}, receiver={}",
        sender.media_error(),
        receiver.media_error()
    );
    sender.close().await;
    receiver.close().await;
    assert!(first > 10. && second > 10. && old < second * 0.05);
}
