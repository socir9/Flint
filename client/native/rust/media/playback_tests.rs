use super::*;

#[test]
fn portrait_and_square_video_decode_with_their_actual_dimensions() {
    let directory = tempfile::tempdir().unwrap();
    for (width, height) in [(180, 320), (240, 240)] {
        let path = directory.path().join(format!("{width}-{height}.mp4"));
        synthetic_video_dimensions(&path, width, height).unwrap();
        let frames = Arc::new(std::sync::Mutex::new(Vec::new()));
        let received = frames.clone();
        let player = Playback::open(
            &path,
            true,
            Arc::new(move |frame| {
                assert!(frame.validate());
                let mut frames = received.lock().unwrap();
                if frames.len() < 3 {
                    frames.push((frame.width, frame.height));
                }
            }),
        )
        .unwrap();
        player.play().unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        while frames.lock().unwrap().len() < 2 && std::time::Instant::now() < deadline {
            assert!(player.error().is_none());
            std::thread::sleep(Duration::from_millis(10));
        }
        let observed = frames.lock().unwrap();
        assert!(observed.len() >= 2, "actual decoder did not produce frames");
        assert!(observed.iter().all(|size| *size == (width, height)));
    }
}

#[test]
fn native_file_playback_starts_paused_and_replays_after_end() {
    let directory = tempfile::tempdir().unwrap();
    let record = Recording::start(directory.path().join("finite.ogg"), true, None)
        .unwrap()
        .finalize(true)
        .unwrap();
    let player = Playback::open(&record.path, true, Arc::new(|_| {})).unwrap();
    // A synchronized fake sink keeps actual native clock/position semantics,
    // while opening no physical output device.
    player
        .pipeline
        .property::<gst::Element>("audio-sink")
        .set_property("sync", true);
    let (_, state, _) = player.pipeline.state(gst::ClockTime::from_seconds(2));
    assert_eq!(
        state,
        gst::State::Paused,
        "opening a file must not autoplay"
    );
    let duration = player.duration();
    assert!(
        duration > 100,
        "actual encoded file duration must be available"
    );
    player.play().unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(4);
    while player.position() < duration && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        player.position() >= duration,
        "native file did not reach its end"
    );
    player.play().unwrap();
    let deadline = std::time::Instant::now() + Duration::from_millis(300);
    while player.position() >= duration && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        player.position() < duration,
        "Play after native EOS did not restart the media"
    );
}
#[test]
fn notification_produces_finite_nonzero_pcm_without_physical_output() {
    use gstreamer::prelude::*;
    let pipeline = super::notification_pipeline("appsink name=notice-output sync=false").unwrap();
    let sink = pipeline
        .clone()
        .downcast::<gstreamer::Bin>()
        .unwrap()
        .by_name("notice-output")
        .unwrap()
        .downcast::<gstreamer_app::AppSink>()
        .unwrap();
    let observed = std::sync::Arc::new(std::sync::Mutex::new(Vec::<f32>::new()));
    let samples = observed.clone();
    sink.set_callbacks(
        gstreamer_app::AppSinkCallbacks::builder()
            .new_sample(move |sink| {
                let sample = sink
                    .pull_sample()
                    .map_err(|_| gstreamer::FlowError::Error)?;
                let map = sample.buffer().unwrap().map_readable().unwrap();
                samples.lock().unwrap().extend(
                    map.as_slice()
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|bytes| f32::from_le_bytes(*bytes)),
                );
                Ok(gstreamer::FlowSuccess::Ok)
            })
            .build(),
    );
    super::run_notification(&pipeline).unwrap();
    let samples = observed.lock().unwrap();
    assert_eq!(samples.len(), 4320, "actual 90 ms PCM signal at 48 kHz");
    assert!(
        samples
            .iter()
            .all(|sample| sample.is_finite() && sample.abs() <= 0.081)
    );
    let rms =
        (samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32).sqrt();
    assert!(
        (0.04..0.07).contains(&rms),
        "notification PCM must contain a real bounded tone: {rms}"
    );
}
