//! Comparable local workloads, with real Rust worker/API/WS/media and headless
//! Slint. OS shells, host media devices and compositor/GPU are deliberately absent.
use crate::OrbitChat;
use orbitchat::{
    application::Command,
    network::{api::ApiClient, endpoints::Endpoints, models::*, vault::MemoryVault},
};
use serde_json::{Value, json};
use slint::{ComponentHandle, Model};
use std::{
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};
use uuid::Uuid;

pub fn run(config: &Path, scenario: &str, seconds: u64) -> Result<(), Box<dyn std::error::Error>> {
    if !(2..=60).contains(&seconds)
        || ![
            "cold-start",
            "idle",
            "active-chat",
            "large-history",
            "image-preview",
            "audio-playback",
            "video-playback",
            "voice-call",
            "video-call",
        ]
        .contains(&scenario)
    {
        return Err("Bounded owned benchmark scenario/duration required".into());
    }
    let owner: Value = serde_json::from_slice(&std::fs::read(config)?)?;
    if owner["owned_benchmark"] != true {
        return Err("Explicitly owned benchmark fixture required".into());
    }
    let mut endpoints = Endpoints::new(owner["api"].as_str().ok_or("Owned API required")?, true)?;
    if !matches!(endpoints.api.host(),Some(url::Host::Ipv4(ip))if ip.is_loopback()) {
        return Err("Benchmark requires owned loopback services".into());
    }
    endpoints.media_origin = owner["media"]
        .as_str()
        .ok_or("Owned media origin required")?
        .parse()?;
    endpoints.storage_origin = owner["storage"]
        .as_str()
        .ok_or("Owned storage origin required")?
        .parse()?;
    let (window, events) = crate::headless::test_window_with_queue()?;
    let app = OrbitChat::new()?;
    let temp = tempfile::tempdir()?;
    let writer = crate::settings::bind_with_path(&app, temp.path().join("preferences.json"))?;
    app.set_notification_sound(false);
    app.set_desktop_notifications(false);
    let first = Arc::new(ApiClient::new(
        endpoints.clone(),
        Arc::new(MemoryVault::default()),
    )?);
    let presentation = crate::presentation::start_with_api(&app, first.clone())?;
    let media = crate::media_presentation::MediaPresentation::bind_synthetic(
        &app,
        first.clone(),
        presentation.application.commands.clone(),
        &presentation.runtime,
    );
    app.show()?;
    window.set_size(slint::PhysicalSize::new(1280, 800));
    slint::platform::update_timers_and_animations();
    let _ = window.take_snapshot()?;
    println!(
        "BENCH_FRAME {}",
        json!({"scenario":scenario,"pid":std::process::id(),"viewport":[1280,800],"renderer":"Slint software offscreen","optimized":!cfg!(debug_assertions)})
    );
    let pump = |done: &dyn Fn() -> bool| -> Result<(), Box<dyn std::error::Error>> {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            while let Ok(event) = events.try_recv() {
                event();
            }
            slint::platform::update_timers_and_animations();
            let _ = window.take_snapshot()?;
            if done() {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(format!("Benchmark setup timeout: {}", app.get_error()).into());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    let second = Arc::new(ApiClient::new(endpoints, Arc::new(MemoryVault::default()))?);
    let mut scope = None;
    let mut call_id = None;
    let mut call_session = None;
    let mut remote = None;
    if scenario != "cold-start" {
        let suffix = Uuid::new_v4().simple().to_string();
        let password = format!("RustBenchmark!A1{suffix}");
        app.invoke_authenticate(
            format!("bench_a_{}", &suffix[..12]).into(),
            password.clone().into(),
            "Synthetic benchmark client".into(),
            true,
        );
        pump(&|| {
            app.get_authenticated() && !app.get_busy() && app.get_connection() == "connected"
        })?;
        let conversation = presentation.runtime.block_on(async {
            let bob = second
                .authenticate(
                    &format!("bench_b_{}", &suffix[..12]),
                    &password,
                    Some("Synthetic remote benchmark"),
                )
                .await?;
            let _: Value = first
                .mutate(
                    reqwest::Method::POST,
                    "friends/requests",
                    Some(json!({"recipient_id":bob.id})),
                )
                .await?;
            let requests: Page<Value> = second.get("friends/requests").await?;
            let id = requests.items[0]["id"]
                .as_str()
                .ok_or("Missing owned friend request")?;
            let _: Value = second
                .mutate(
                    reqwest::Method::POST,
                    &format!("friends/requests/{id}/accept"),
                    None,
                )
                .await?;
            first
                .mutate::<Conversation>(
                    reqwest::Method::POST,
                    "direct-conversations",
                    Some(json!({"participant_id":bob.id})),
                )
                .await
                .map_err(|e| Box::<dyn std::error::Error>::from(e.to_string()))
        })?;
        let active = Scope::Conversation(conversation.id);
        scope = Some(active);
        presentation
            .application
            .commands
            .try_send(Command::Refresh)?;
        presentation
            .application
            .commands
            .try_send(Command::SelectScope(active))?;
        pump(&|| app.get_scope_id() == conversation.id.to_string() && !app.get_busy())?;
        let count = if scenario == "large-history" { 512 } else { 20 };
        presentation.runtime.block_on(async {
            for index in 0..count {
                second
                    .send_message(
                        active,
                        &format!(
                            "Synthetic benchmark message {index:04}: {}",
                            "Repeatable message content. ".repeat(5)
                        ),
                        Uuid::new_v4(),
                        None,
                        &[],
                    )
                    .await?;
            }
            Ok::<_, Box<dyn std::error::Error>>(())
        })?;
        pump(&|| app.get_messages().row_count() >= count)?;
        if matches!(
            scenario,
            "image-preview" | "audio-playback" | "video-playback"
        ) {
            let (path, mime, purpose) = match scenario {
                "image-preview" => {
                    let path = temp.path().join("image.png");
                    let image = image::RgbaImage::from_fn(1280, 720, |x, y| {
                        image::Rgba([(x % 256) as u8, (y % 256) as u8, 96, 255])
                    });
                    image.save(&path)?;
                    (path, "image/png", "attachment")
                }
                "audio-playback" => {
                    let file = orbitchat::media::pipeline::Recording::start(
                        temp.path().join("audio.ogg"),
                        true,
                        None,
                    )?
                    .finalize(true)?;
                    (file.path, "audio/ogg", "voice_message")
                }
                _ => {
                    let path = temp.path().join("video.mp4");
                    orbitchat::media::pipeline::synthetic_video(&path)?;
                    (path, "video/mp4", "attachment")
                }
            };
            let upload = presentation.runtime.block_on(first.upload_file(
                &path,
                mime,
                purpose,
                Some(active),
                tokio_util::sync::CancellationToken::new(),
            ))?;
            presentation.runtime.block_on(first.send_message(
                active,
                "Synthetic private media fixture",
                Uuid::new_v4(),
                None,
                &[upload.id],
            ))?;
            app.invoke_media_action(
                format!("attachment:{mime}").into(),
                upload.id.to_string().into(),
                "Synthetic private media".into(),
            );
            pump(&|| app.get_media_open() && app.get_media_state() != "loading")?;
            if !app.get_media_error().is_empty() {
                return Err(app.get_media_error().to_string().into());
            }
            if scenario != "image-preview" {
                app.invoke_media_action("play".into(), "".into(), "".into());
                pump(&|| app.get_media_state() == "playing")?;
            } else if app.get_media_image().size().width == 0 {
                return Err("Private image was not decoded".into());
            }
        }
        if matches!(scenario, "voice-call" | "video-call") {
            let (first_token, second_token, call) = presentation.runtime.block_on(async {
                let call: DirectCall = first
                    .mutate(
                        reqwest::Method::POST,
                        &format!("media/direct-calls/{}", conversation.id),
                        Some(json!({"action":"start","call_id":Uuid::new_v4()})),
                    )
                    .await?;
                let _: DirectCall = second
                    .mutate(
                        reqwest::Method::POST,
                        &format!("media/direct-calls/{}", conversation.id),
                        Some(json!({"action":"accept","call_id":call.call_id})),
                    )
                    .await?;
                let sources = if scenario == "video-call" {
                    vec!["microphone", "camera"]
                } else {
                    vec!["microphone"]
                };
                Ok::<_, Box<dyn std::error::Error>>((
                    first
                        .media_token(conversation.id, "direct_call", &sources)
                        .await?,
                    second
                        .media_token(conversation.id, "direct_call", &sources)
                        .await?,
                    call.call_id,
                ))
            })?;
            call_id = Some(call);
            let video = scenario == "video-call";
            remote = Some(crate::benchmark_rtc::Remote::start(second_token, video)?);
            call_session = Some(crate::benchmark_rtc::Session::start(first_token, video)?);
            let call = call_session.as_ref().unwrap();
            pump(&|| {
                call.audio.load(std::sync::atomic::Ordering::SeqCst) > 4800
                    && (!video || call.frames.load(std::sync::atomic::Ordering::SeqCst) > 2)
            })?;
            app.set_call_status("connected".into());
            app.set_microphone_on(true);
            app.set_camera_on(video);
            app.set_call_video_visible(video);
        }
    }
    let _ = window.take_snapshot()?;
    let baseline_messages = app.get_messages().row_count();
    println!(
        "BENCH_READY {}",
        json!({"scenario":scenario,"duration_seconds":seconds,"messages":baseline_messages,"peer_pid_excluded":remote.as_ref().map(|peer|peer.pid())})
    );
    let started = Instant::now();
    let mut next_message = Duration::ZERO;
    let mut sent = 0;
    let mut renders = 0;
    let mut pixels = vec![slint::Rgb8Pixel::default(); 1280 * 800];
    let mut playback_progress = 0;
    while started.elapsed() < Duration::from_secs(seconds) {
        if scenario == "active-chat" && started.elapsed() >= next_message {
            presentation.runtime.block_on(second.send_message(
                scope.unwrap(),
                &format!("Synthetic measured message {sent}"),
                Uuid::new_v4(),
                None,
                &[],
            ))?;
            sent += 1;
            next_message += Duration::from_millis(100);
        }
        while let Ok(event) = events.try_recv() {
            event();
        }
        if matches!(scenario, "audio-playback" | "video-playback") {
            if app.get_media_position() > 0. {
                playback_progress += 1;
            }
            if app.get_media_state() != "playing" {
                app.invoke_media_action("play".into(), "".into(), "".into());
            }
            if !app.get_media_error().is_empty() {
                return Err(app.get_media_error().to_string().into());
            }
        }
        if let Some(call) = &call_session
            && let Some(frame) = call.latest.lock().unwrap().take()
        {
            app.set_call_video_image(slint::Image::from_rgba8(
                slint::SharedPixelBuffer::clone_from_slice(&frame.rgba, frame.width, frame.height),
            ));
        }
        slint::platform::update_timers_and_animations();
        if window.draw_if_needed(|renderer| {
            renderer.render(&mut pixels, 1280);
        }) {
            renders += 1;
        }
        std::thread::sleep(Duration::from_millis(33));
    }
    let measured_seconds = started.elapsed().as_secs_f64();
    println!(
        "BENCH_SAMPLE_END {}",
        json!({"scenario":scenario,"seconds":measured_seconds})
    );
    if scenario == "active-chat" {
        pump(&|| app.get_messages().row_count() >= baseline_messages + sent)?;
    }
    let audio = call_session.as_ref().map_or(0, |call| {
        call.audio.load(std::sync::atomic::Ordering::SeqCst)
    });
    let frames = call_session.as_ref().map_or(0, |call| {
        call.frames.load(std::sync::atomic::Ordering::SeqCst)
    });
    let distinct = call_session
        .as_ref()
        .map_or(0, |call| call.distinct.lock().unwrap().len());
    if scenario == "active-chat"
        && (sent < seconds as usize * 5
            || app.get_messages().row_count() < baseline_messages + sent.min(100))
    {
        return Err(format!("Actual API/WS chat workload did not complete: sent={sent}, visible={}, baseline={baseline_messages}",app.get_messages().row_count()).into());
    }
    if matches!(scenario, "audio-playback" | "video-playback") && playback_progress < 2 {
        return Err("Actual native playback made no progress".into());
    }
    if matches!(scenario, "voice-call" | "video-call") && audio < 4800 {
        return Err("No actual decoded remote PCM".into());
    }
    if scenario == "video-call" && (frames < 2 || distinct < 2) {
        return Err("No changing decoded remote video".into());
    }
    println!(
        "BENCH_DONE {}",
        json!({"scenario":scenario,"seconds":measured_seconds,"renders":renders,"sent":sent,"messages":app.get_messages().row_count(),"playback_progress_ticks":playback_progress,"received_nonzero_pcm_samples":audio,"received_video_frames":frames,"distinct_video_frames":distinct,"exit_code":0})
    );
    if let Some(call) = call_session {
        call.close()?;
    }
    drop(remote);
    if let (Some(scope), Some(call)) = (scope, call_id) {
        let _: Value = presentation.runtime.block_on(first.mutate(
            reqwest::Method::POST,
            &format!("media/direct-calls/{}", scope.id()),
            Some(json!({"action":"end","call_id":call})),
        ))?;
    }
    presentation.runtime.block_on(media.shutdown());
    presentation
        .runtime
        .block_on(presentation.application.shutdown());
    drop(writer);
    app.hide()?;
    Ok(())
}
