use super::*;

#[test]
fn microphone_monitor_negotiates_output_format_and_meters_before_output_gain() {
    initialize().unwrap();
    let source = element("audiotestsrc").unwrap();
    source.set_property("is-live", true);
    source.set_property("volume", 0.1f64);
    let output = app::AppSink::builder()
        .caps(
            &gst::Caps::builder("audio/x-raw")
                .field("format", "F32LE")
                .field("layout", "interleaved")
                .field("rate", 44100i32)
                .field("channels", 2i32)
                .build(),
        )
        .max_buffers(2)
        .drop(true)
        .sync(false)
        .build();
    let (sender, received) = std::sync::mpsc::sync_channel(2);
    output.set_callbacks(
        app::AppSinkCallbacks::builder()
            .new_sample(move |sink| {
                let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                let data = sample.buffer().unwrap().map_readable().unwrap();
                let pcm = data
                    .as_slice()
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|sample| f32::from_le_bytes(*sample))
                    .collect::<Vec<_>>();
                let _ = sender.try_send((sample.caps().unwrap().to_owned(), pcm));
                Ok(gst::FlowSuccess::Ok)
            })
            .build(),
    );
    let monitor = MicTest::start_pipeline(source, output.upcast(), 0.5, 0.0, None).unwrap();
    let (caps, samples) = received.recv_timeout(Duration::from_secs(3)).unwrap();
    let format = caps.structure(0).unwrap();
    assert_eq!(format.get::<String>("format").unwrap(), "F32LE");
    assert_eq!(format.get::<i32>("rate").unwrap(), 44100);
    assert_eq!(format.get::<i32>("channels").unwrap(), 2);
    assert!(!samples.is_empty());
    assert!(samples.iter().all(|sample| *sample == 0.0));
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while monitor.level() < 0.02 && std::time::Instant::now() < deadline {
        assert!(monitor.error().is_none());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!((0.03..0.04).contains(&monitor.level()));

    monitor.volumes(0.5, 0.5);
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    loop {
        assert!(
            std::time::Instant::now() < deadline,
            "monitor output remained silent"
        );
        assert!(monitor.error().is_none());
        let (_, samples) = received.recv_timeout(Duration::from_millis(500)).unwrap();
        if samples.iter().any(|sample| sample.abs() > 0.001) {
            let rms = (samples.iter().map(|sample| sample * sample).sum::<f32>()
                / samples.len() as f32)
                .sqrt();
            assert!(
                (0.014..0.020).contains(&rms),
                "unexpected rendered gain: {rms}"
            );
            break;
        }
    }
    let pipeline = monitor.pipeline.clone();
    drop(monitor);
    assert_eq!(pipeline.current_state(), gst::State::Null);
}

#[tokio::test]
async fn cancelled_queued_microphone_start_never_opens_a_pipeline() {
    let cancel = tokio_util::sync::CancellationToken::new();
    let token = cancel.clone();
    let (entered, ready) = tokio::sync::oneshot::channel();
    let (release, delayed) = std::sync::mpsc::channel();
    let startup = tokio::task::spawn_blocking(move || {
        let _ = entered.send(());
        delayed.recv().unwrap();
        MicTest::start_cancellable(true, None, None, 1.0, 1.0, token)
    });
    ready.await.unwrap();
    cancel.cancel();
    release.send(()).unwrap();
    let result = startup.await.unwrap();
    assert!(matches!(result, Err(error) if error == "Microphone test cancelled"));
}

#[tokio::test]
async fn microphone_cancellation_stops_pipeline_without_waiting_for_its_owner() {
    let cancel = tokio_util::sync::CancellationToken::new();
    let token = cancel.clone();
    let monitor = tokio::task::spawn_blocking(move || {
        MicTest::start_cancellable(true, None, None, 1.0, 1.0, token)
    })
    .await
    .unwrap()
    .unwrap();
    let pipeline = monitor.pipeline.clone();
    cancel.cancel();
    tokio::time::timeout(Duration::from_secs(2), async {
        while pipeline.current_state() != gst::State::Null || monitor.level() != 0.0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    // The monitor's owner has deliberately neither polled nor dropped it.
    assert_eq!(monitor.level(), 0.0);
    drop(monitor);
}

#[test]
fn local_microphone_monitor_applies_saved_zero_gain_before_starting() {
    let monitor = MicTest::start_with_volumes(true, None, None, 0.0, 0.0).unwrap();
    assert_eq!(monitor.input_gain.property::<f64>("volume"), 0.0);
    assert_eq!(monitor.output_gain.property::<f64>("volume"), 0.0);
    let (sender, receiver) = std::sync::mpsc::sync_channel(2);
    let pad = monitor.output_gain.static_pad("src").unwrap();
    let probe = pad
        .add_probe(gst::PadProbeType::BUFFER, move |_, info| {
            if let Some(gst::PadProbeData::Buffer(buffer)) = &info.data
                && let Ok(data) = buffer.map_readable()
            {
                let _ = sender.try_send(data.as_slice().iter().all(|byte| *byte == 0));
            }
            gst::PadProbeReturn::Ok
        })
        .unwrap();
    assert!(
        receiver.recv_timeout(Duration::from_secs(2)).unwrap(),
        "local test rendered nonzero PCM with saved zero gain"
    );
    assert_eq!(monitor.level(), 0.0);
    pad.remove_probe(probe);
    let pipeline = monitor.pipeline.clone();
    drop(monitor);
    assert_eq!(pipeline.current_state(), gst::State::Null);
}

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
