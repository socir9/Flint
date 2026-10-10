use super::*;

#[test]
fn native_eos_replays_even_before_the_reported_duration() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("early-eos.mp4");
    synthetic_h264_video(&path).unwrap();
    let player = Playback::open(&path, true, Arc::new(|_| {})).unwrap();
    player
        .pipeline
        .state(gst::ClockTime::from_seconds(2))
        .0
        .unwrap();
    player.seek(500).unwrap();
    player
        .pipeline
        .state(gst::ClockTime::from_seconds(2))
        .0
        .unwrap();
    assert!(player.position() >= 500 && player.position() < player.duration());
    // Model demuxer EOS with inaccurate duration metadata. Verify the real
    // decoder's seek/clock response, not just a transport label.
    player
        .pipeline
        .post_message(gst::message::Eos::new())
        .unwrap();
    assert!(player.snapshot().ended);
    player.play().unwrap();
    let started = Instant::now();
    loop {
        let state = player.snapshot();
        assert!(state.error.is_none());
        if state.phase == "playing" && state.position > 0 && state.position < 500 {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "Play did not rewind after native EOS"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn pending_native_preroll_times_out_without_claiming_playback() {
    initialize().unwrap();
    // A real native pipeline waiting for its first buffer. No sleeps or physical
    // devices: move only the watchdog's origin to exercise its deadline.
    let pipeline = gst::Pipeline::new();
    let source = app::AppSrc::builder().format(gst::Format::Time).build();
    let sink = element("fakesink").unwrap();
    pipeline.add_many([source.upcast_ref(), &sink]).unwrap();
    source.link(&sink).unwrap();
    pipeline.set_state(gst::State::Playing).unwrap();
    let now = Instant::now();
    let player = Playback {
        pipeline: pipeline.upcast(),
        progress: Mutex::new(playback_state::Progress::new(now)),
        frames: Arc::new(AtomicU64::new(0)),
        opened: now,
    };
    player.progress.lock().unwrap().request(true, 0, now);
    let starting = player.snapshot();
    assert_eq!(starting.phase, "starting");
    assert_eq!(starting.position, 0);
    assert!(player.transitioning());
    player
        .progress
        .lock()
        .unwrap()
        .request(true, 0, now - Duration::from_secs(9));
    let failed = player.snapshot();
    assert_eq!(failed.phase, "error");
    assert!(failed.error.unwrap().contains("output device"));
    assert_eq!(player.pipeline.current_state(), gst::State::Null);
    assert_eq!(player.snapshot().phase, "error");
}

#[test]
fn attachment_output_selection_rejects_foreign_id_instead_of_falling_back() {
    let result = Playback::open_with_output(
        Path::new("unused.mp4"),
        false,
        Some("gst:input:synthetic:device:microphone"),
        Arc::new(|_| {}),
    );
    assert!(matches!(result, Err(message) if message.contains("Saved device")));
}

#[test]
#[ignore = "requires ORBITCHAT_REAL_MEDIA_FILE; local private fixture, never uploaded"]
fn reported_mp4_decodes_pcm_frames_and_clock_with_one_play_pause() {
    initialize().unwrap();
    let source =
        std::env::var_os("ORBITCHAT_REAL_MEDIA_FILE").expect("Set local media fixture path");
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("local-fixture.mp4");
    std::fs::copy(source, &path).expect("Local fixture cannot be staged");
    let pcm = Arc::new(AtomicU64::new(0));
    let nonzero = Arc::new(AtomicU64::new(0));
    let samples = pcm.clone();
    let signal = nonzero.clone();
    let audio = app::AppSink::builder()
        .caps(
            &gst::Caps::builder("audio/x-raw")
                .field("format", "F32LE")
                .field("layout", "interleaved")
                .build(),
        )
        .sync(true)
        .max_buffers(2)
        .drop(true)
        .build();
    audio.set_callbacks(
        app::AppSinkCallbacks::builder()
            .new_sample(move |sink| {
                let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                let data = sample
                    .buffer()
                    .ok_or(gst::FlowError::Error)?
                    .map_readable()
                    .map_err(|_| gst::FlowError::Error)?;
                let decoded = data.as_slice().as_chunks::<4>().0;
                samples.fetch_add(decoded.len() as u64, Ordering::Relaxed);
                signal.fetch_add(
                    decoded
                        .iter()
                        .filter(|sample| f32::from_le_bytes(**sample).abs() > 0.00001)
                        .count() as u64,
                    Ordering::Relaxed,
                );
                Ok(gst::FlowSuccess::Ok)
            })
            .build(),
    );
    let frames = Arc::new(Mutex::new(std::collections::HashSet::new()));
    let observed = frames.clone();
    let player = Playback::open_with_sink(
        &path,
        audio.upcast(),
        Arc::new(move |frame| {
            use sha2::{Digest, Sha256};
            assert!(frame.validate());
            let mut observed = observed.lock().unwrap();
            if observed.len() < 120 {
                observed.insert(format!("{:x}", Sha256::digest(&frame.rgba)));
            }
        }),
    )
    .unwrap();
    let started = Instant::now();
    player.play().unwrap();
    loop {
        let state = player.snapshot();
        assert!(state.error.is_none(), "{:?}", state.error);
        if state.phase == "playing"
            && state.position >= 2000
            && frames.lock().unwrap().len() > 15
            && nonzero.load(Ordering::Relaxed) > 1000
        {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(8),
            "Actual audio/video/clock did not advance"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    player.pause().unwrap();
    let (_, native, pending) = player.pipeline.state(gst::ClockTime::from_seconds(2));
    assert_eq!(native, gst::State::Paused);
    assert_eq!(pending, gst::State::VoidPending);
    let paused = player.position();
    let paused_pcm = pcm.load(Ordering::Relaxed);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(player.position(), paused);
    assert_eq!(pcm.load(Ordering::Relaxed), paused_pcm);
    assert_eq!(player.snapshot().phase, "paused");
    println!(
        "REAL_MEDIA {}",
        serde_json::json!({"position_ms":paused,"pcm_samples":paused_pcm,"nonzero_pcm_samples":nonzero.load(Ordering::Relaxed),"distinct_frames":frames.lock().unwrap().len(),"headless":true,"physical_output":false})
    );
}

#[test]
fn h264_preroll_is_visible_before_play_and_one_play_pause_controls_the_actual_clock() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("paused-h264.mp4");
    synthetic_h264_video(&path).unwrap();
    let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let frames = count.clone();
    let (sender, received) = std::sync::mpsc::sync_channel(16);
    let player = Playback::open(
        &path,
        true,
        Arc::new(move |frame| {
            frames.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let _ = sender.try_send(frame);
        }),
    )
    .unwrap();
    let first = received
        .recv_timeout(Duration::from_secs(5))
        .expect("Paused H.264 playback did not deliver its decoded first frame before Play");
    assert!(first.validate());
    assert_eq!((first.width, first.height), (320, 180));
    let colors: std::collections::HashSet<_> = first.rgba.as_chunks::<4>().0.iter().collect();
    assert!(colors.len() > 4, "Preroll must contain real decoded pixels");
    let (_, state, pending) = player.pipeline.state(gst::ClockTime::from_seconds(2));
    assert_eq!(state, gst::State::Paused);
    assert_eq!(pending, gst::State::VoidPending);
    assert!(player.ready());
    assert!(!player.playing());
    assert!(!player.transitioning());
    let paused_position = player.position();
    let paused_frames = count.load(std::sync::atomic::Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(120));
    assert_eq!(
        player.position(),
        paused_position,
        "Opening must not start the clock"
    );
    assert_eq!(
        count.load(std::sync::atomic::Ordering::SeqCst),
        paused_frames,
        "Opening must not start a running video stream"
    );

    player.play().unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    let mut advanced_frame = false;
    while player.position() <= paused_position + 100 || !advanced_frame {
        assert!(player.error().is_none());
        assert!(
            std::time::Instant::now() < deadline,
            "One Play did not advance actual H.264 frames and the clock"
        );
        if let Ok(frame) = received.recv_timeout(Duration::from_millis(20)) {
            assert!(frame.validate());
            advanced_frame |= frame.timestamp_us > first.timestamp_us;
        }
    }
    assert!(player.playing());
    assert!(!player.transitioning());

    player.pause().unwrap();
    let (_, state, pending) = player.pipeline.state(gst::ClockTime::from_seconds(2));
    assert_eq!(state, gst::State::Paused);
    assert_eq!(pending, gst::State::VoidPending);
    assert!(!player.playing());
    assert!(!player.transitioning());
    let stopped_position = player.position();
    let stopped_frames = count.load(std::sync::atomic::Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(120));
    assert_eq!(
        player.position(),
        stopped_position,
        "One Pause did not stop the actual playback clock"
    );
    assert_eq!(
        count.load(std::sync::atomic::Ordering::SeqCst),
        stopped_frames,
        "Paused playback continued delivering running video frames"
    );
    assert!(player.error().is_none());
}

#[test]
fn video_poster_decodes_actual_h264_pixels_without_audio_and_rejects_bad_media() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("poster.mp4");
    synthetic_h264_video(&path).unwrap();
    let cancellation = tokio_util::sync::CancellationToken::new();
    let frame = video_thumbnail(&path, &cancellation).unwrap();
    assert!(frame.width > 0 && frame.width <= 320);
    assert!(frame.height > 0 && frame.height <= 180);
    assert_eq!(frame.rgba.len(), (frame.width * frame.height * 4) as usize);
    let colors: std::collections::HashSet<_> = frame.rgba.as_chunks::<4>().0.iter().collect();
    assert!(
        colors.len() > 4,
        "Poster must contain actual decoded video pixels"
    );
    cancellation.cancel();
    assert!(video_thumbnail(&path, &cancellation).is_err());
    let damaged = directory.path().join("damaged.mp4");
    std::fs::write(&damaged, b"not a video").unwrap();
    let started = std::time::Instant::now();
    assert!(video_thumbnail(&damaged, &tokio_util::sync::CancellationToken::new()).is_err());
    assert!(started.elapsed() < Duration::from_secs(6));
}

#[test]
fn playback_error_classification_never_echoes_private_decoder_text() {
    let private = "private-user-file.mp4 token=secret";
    for (code, expected) in [
        (gst::StreamError::CodecNotFound, "decoder"),
        (gst::StreamError::Decode, "decoded"),
    ] {
        let error = gst::glib::Error::new(code, private);
        let message = playback_error(&error);
        assert!(message.contains(expected));
        assert!(!message.contains(private));
        assert!(!message.contains("secret"));
    }
}

#[test]
fn microphone_monitor_default_capture_delivers_ten_ms_pcm() {
    initialize().unwrap();
    let monitor = MicTest::start(true, None, None).unwrap();
    let (sent, received) = std::sync::mpsc::sync_channel(4);
    let output = monitor
        .pipeline
        .iterate_sinks()
        .into_iter()
        .flatten()
        .find(|sink| {
            sink.factory()
                .is_some_and(|factory| factory.name() == "fakesink")
        })
        .unwrap();
    let pad = output.static_pad("sink").unwrap();
    let probe = pad
        .add_probe(gst::PadProbeType::BUFFER, move |_, info| {
            if let Some(gst::PadProbeData::Buffer(buffer)) = &info.data {
                let _ = sent.try_send(buffer.duration());
            }
            gst::PadProbeReturn::Ok
        })
        .unwrap();
    let duration = received
        .recv_timeout(Duration::from_secs(2))
        .unwrap()
        .unwrap();
    pad.remove_probe(probe);
    assert_eq!(
        duration,
        gst::ClockTime::from_mseconds(10),
        "The default monitor batched several DSP frames before rendering"
    );
}

#[test]
fn microphone_monitor_drops_stale_audio_after_output_stall() {
    initialize().unwrap();
    let source = element("audiotestsrc").unwrap();
    source.set_property("is-live", true);
    source.set_property("samplesperbuffer", 480i32);
    let output = app::AppSink::builder().sync(false).build();
    let (sent, received) = std::sync::mpsc::sync_channel(4);
    let mut stalled = false;
    output.set_callbacks(
        app::AppSinkCallbacks::builder()
            .new_sample(move |sink| {
                let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                if !stalled {
                    stalled = true;
                    std::thread::sleep(Duration::from_millis(200));
                } else {
                    let age = sink
                        .current_running_time()
                        .unwrap()
                        .saturating_sub(sample.buffer().unwrap().pts().unwrap());
                    let _ = sent.try_send(age);
                }
                Ok(gst::FlowSuccess::Ok)
            })
            .build(),
    );
    let monitor = MicTest::start_pipeline(source, output.upcast(), 1., 1., None, false).unwrap();
    let age = received.recv_timeout(Duration::from_secs(2)).unwrap();
    drop(monitor);
    println!(
        "MONITOR_RECOVERY {}",
        serde_json::json!({"physical_devices":false,"output_stall_ms":200,"next_pcm_age_ms":age.nseconds() as f64/1_000_000.})
    );
    assert!(
        age <= gst::ClockTime::from_mseconds(60),
        "Monitor replayed stale audio after a render stall: {age}"
    );
}

#[test]
fn microphone_monitor_noise_setting_changes_actual_meter_and_rendered_pcm() {
    initialize().unwrap();
    let source = element("audiotestsrc").unwrap();
    source.set_property("is-live", true);
    source.set_property("volume", 0.25f64);
    source.set_property_from_str("wave", "white-noise");
    source.set_property("samplesperbuffer", 733i32);
    let output = app::AppSink::builder()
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
                let samples: Vec<_> = data
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|bytes| f64::from(i16::from_le_bytes(*bytes)) / 32768.0)
                    .collect();
                let rms = (samples.iter().map(|v| v * v).sum::<f64>()
                    / samples.len().max(1) as f64)
                    .sqrt();
                let _ = sender.try_send(rms);
                Ok(gst::FlowSuccess::Ok)
            })
            .build(),
    );
    let monitor = MicTest::start_pipeline(source, output.upcast(), 1.0, 1.0, None, false).unwrap();
    let original = received.recv_timeout(Duration::from_secs(3)).unwrap();
    assert!(
        original > 0.1,
        "Synthetic noise did not reach actual monitor output"
    );
    monitor.noise_suppression(true);
    let deadline = std::time::Instant::now() + Duration::from_secs(4);
    loop {
        assert!(monitor.error().is_none());
        assert!(
            std::time::Instant::now() < deadline,
            "Noise setting did not attenuate real monitor PCM"
        );
        let output = received.recv_timeout(Duration::from_millis(500)).unwrap();
        if output < original * 0.5 && monitor.level() < original as f32 * 0.5 {
            break;
        }
    }
    monitor.noise_suppression(false);
    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    loop {
        assert!(
            std::time::Instant::now() < deadline,
            "Off did not restore unfiltered monitor PCM"
        );
        let output = received.recv_timeout(Duration::from_millis(500)).unwrap();
        if output > original * 0.75 {
            break;
        }
    }
    let pipeline = monitor.pipeline.clone();
    drop(monitor);
    assert_eq!(pipeline.current_state(), gst::State::Null);
}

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
    let monitor = MicTest::start_pipeline(source, output.upcast(), 0.5, 0.0, None, false).unwrap();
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
    assert_eq!(samples.len(), 23040, "actual 480 ms chime at 48 kHz");
    assert!(
        samples
            .iter()
            .all(|sample| sample.is_finite() && sample.abs() <= 0.101)
    );
    let rms =
        (samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32).sqrt();
    assert!(
        (0.01..0.04).contains(&rms),
        "notification PCM must contain a gentle bounded chime: {rms}"
    );
    assert_eq!(samples[0], 0.);
    assert_eq!(*samples.last().unwrap(), 0.);
    let window_rms = |window: &[f32]| {
        (window.iter().map(|sample| sample * sample).sum::<f32>() / window.len() as f32).sqrt()
    };
    assert!(window_rms(&samples[..240]) < window_rms(&samples[960..2400]) * 0.3);
    assert!(window_rms(&samples[samples.len() - 960..]) < rms * 0.05);
    assert!(
        samples
            .windows(2)
            .all(|pair| (pair[1] - pair[0]).abs() < 0.02)
    );
}

#[test]
fn user_incoming_call_wav_decodes_every_sample_and_expected_duration() {
    use gstreamer::prelude::*;
    initialize().unwrap();
    let path = super::super::sounds::stage(super::super::sounds::Cue::IncomingCall).unwrap();
    let sink = gstreamer_app::AppSink::builder()
        .caps(
            &gstreamer::Caps::builder("audio/x-raw")
                .field("format", "F32LE")
                .field("rate", 48_000i32)
                .field("channels", 1i32)
                .build(),
        )
        .sync(false)
        .build();
    let measured = Arc::new(Mutex::new((0usize, 0f64, 0f32)));
    let callback = measured.clone();
    sink.set_callbacks(
        gstreamer_app::AppSinkCallbacks::builder()
            .new_sample(move |sink| {
                let sample = sink
                    .pull_sample()
                    .map_err(|_| gstreamer::FlowError::Error)?;
                let map = sample.buffer().unwrap().map_readable().unwrap();
                let mut measured = callback.lock().unwrap();
                for bytes in map.as_slice().as_chunks::<4>().0 {
                    let value = f32::from_le_bytes(*bytes);
                    assert!(value.is_finite() && value.abs() <= 1.);
                    measured.0 += 1;
                    measured.1 += f64::from(value).powi(2);
                    measured.2 = measured.2.max(value.abs());
                }
                Ok(gstreamer::FlowSuccess::Ok)
            })
            .build(),
    );
    let player = Playback::open_with_sink(&path, sink.upcast(), Arc::new(|_| {})).unwrap();
    player.play().unwrap();
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        let snapshot = player.snapshot();
        assert!(
            snapshot.error.is_none(),
            "{}",
            snapshot.error.unwrap_or_default()
        );
        if snapshot.ended {
            assert_eq!(snapshot.duration, 12_288);
            break;
        }
        assert!(Instant::now() < deadline, "incoming WAV did not reach EOS");
        std::thread::sleep(Duration::from_millis(5));
    }
    let measured = measured.lock().unwrap();
    assert_eq!(
        measured.0, 589_824,
        "entire 12.288-second supplied audio must decode"
    );
    assert!(measured.1 / measured.0 as f64 > 0.0001);
    assert!(measured.2 > 0.05);
}

#[test]
fn incoming_call_replays_after_real_eos_using_only_a_synthetic_sink() {
    let path = super::super::sounds::stage(super::super::sounds::Cue::IncomingCall).unwrap();
    let player = Playback::open_with_output(
        &path,
        true,
        Some("must-not-open-a-device"),
        Arc::new(|_| {}),
    )
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while !player.ready() || player.duration() == 0 {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
    player.volume(0.25);
    player.seek(player.duration() - 80).unwrap();
    player.play().unwrap();
    while !player.snapshot().ended {
        assert!(
            Instant::now() < deadline,
            "synthetic incoming-call playback did not end"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    player.play().unwrap();
    while !(player.playing() && player.position() > 0 && player.position() < 1000) {
        assert!(
            Instant::now() < deadline,
            "same player did not replay from the beginning"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(player.volume_value(), 0.25);
    assert!(!player.snapshot().ended);
}

#[test]
fn notification_synthetic_output_never_resolves_a_physical_device() {
    super::notification_with_output(true, Some("must-not-open-a-device"), 0.35).unwrap();
}

#[test]
fn h264_mp4_decodes_actual_frames_with_owned_software_output() {
    initialize().unwrap();
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("h264.mp4");
    let encoder = gst::parse::launch("videotestsrc num-buffers=20 ! video/x-raw,width=160,height=120,framerate=20/1 ! videoconvert ! video/x-raw,format=I420 ! openh264enc ! h264parse ! mp4mux ! filesink name=output")
        .unwrap().downcast::<gst::Pipeline>().unwrap();
    encoder
        .by_name("output")
        .unwrap()
        .set_property("location", file.to_str().unwrap());
    encoder.set_state(gst::State::Playing).unwrap();
    let end = encoder
        .bus()
        .unwrap()
        .timed_pop_filtered(
            gst::ClockTime::from_seconds(15),
            &[gst::MessageType::Eos, gst::MessageType::Error],
        )
        .unwrap();
    encoder.set_state(gst::State::Null).unwrap();
    assert!(
        matches!(end.view(), gst::MessageView::Eos(_)),
        "H.264 fixture encode failed"
    );
    let (sender, received) = std::sync::mpsc::sync_channel(2);
    let player = Playback::open(
        &file,
        true,
        Arc::new(move |frame| {
            let _ = sender.try_send(frame);
        }),
    )
    .unwrap();
    player.play().unwrap();
    let frame = received.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!((frame.width, frame.height), (160, 120));
    assert!(frame.validate());
    assert!(player.error().is_none());
}
