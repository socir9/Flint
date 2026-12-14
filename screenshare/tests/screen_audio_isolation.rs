#[cfg(target_os = "linux")]
#[tokio::test]
#[ignore = "Requires the owned null-sink fixture; never run against host audio"]
async fn private_call_tones_are_absent_from_application_capture() {
    let server = std::env::var("PULSE_SERVER").expect("Owned fixture required");
    assert!(server.starts_with("unix:/tmp/flint-owned-audio-"));
    let stop = tokio_util::sync::CancellationToken::new();
    let mut capture = screenshare::screen_audio::start(stop.clone())
        .await
        .unwrap();
    for _ in 0..100 {
        tokio::time::timeout(std::time::Duration::from_secs(3), capture.samples.recv())
            .await
            .unwrap()
            .unwrap();
    }
    let mut samples = Vec::new();
    for _ in 0..200 {
        let pcm = tokio::time::timeout(std::time::Duration::from_secs(3), capture.samples.recv())
            .await
            .unwrap()
            .unwrap();
        samples.extend(pcm.into_iter().step_by(2).map(|v| v as f64 / 32768.0));
    }
    stop.cancel();
    tokio::time::timeout(std::time::Duration::from_secs(3), &mut capture.done)
        .await
        .unwrap()
        .unwrap();
    let magnitude = |frequency: f64| {
        let (s, c) = samples
            .iter()
            .enumerate()
            .fold((0.0, 0.0), |(s, c), (i, v)| {
                let phase = std::f64::consts::TAU * frequency * i as f64 / 48000.0;
                (s + v * phase.sin(), c + v * phase.cos())
            });
        (s * s + c * c).sqrt() / samples.len() as f64
    };
    let game = magnitude(1000.0);
    let flint = magnitude(440.0);
    let element = magnitude(880.0);
    println!("owned tones: game={game:.6} Flint={flint:.6} Element={element:.6}");
    assert!(game > 0.005, "Allowed game audio must be present");
    assert!(
        flint < game * 0.05 && element < game * 0.05,
        "Private call audio must be excluded"
    );
}
#[cfg(target_os = "linux")]
#[tokio::test]
#[ignore = "Requires the owned null-sink failure fixture; never run against host audio"]
async fn persistent_enumeration_failure_closes_the_audio_stream() {
    let server = std::env::var("PULSE_SERVER").expect("Owned fixture required");
    let socket = server
        .strip_prefix("unix:/tmp/flint-owned-audio-")
        .expect("Owned null-sink socket required");
    assert!(!socket.contains(".."));
    let root = std::path::Path::new(server.strip_prefix("unix:").unwrap())
        .parent()
        .unwrap();
    let stop = tokio_util::sync::CancellationToken::new();
    let mut capture = screenshare::screen_audio::start(stop.clone())
        .await
        .unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(3), capture.samples.recv())
        .await
        .unwrap()
        .unwrap();
    std::fs::write(root.join("stop-request"), b"owned fixture only").unwrap();
    let closed = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while capture.samples.recv().await.is_some() {}
    })
    .await;
    stop.cancel();
    assert!(
        closed.is_ok(),
        "Persistent pactl failure must close capture, not emit silence forever"
    );
    tokio::time::timeout(std::time::Duration::from_secs(3), &mut capture.done)
        .await
        .unwrap()
        .unwrap();
}
