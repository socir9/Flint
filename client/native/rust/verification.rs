use crate::network::{api::ApiClient, endpoints::Endpoints, models::*, vault::MemoryVault};
use serde_json::{Value, json};
use std::sync::Arc;
use uuid::Uuid;

pub async fn real_api(config: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let owner: Value = serde_json::from_slice(&tokio::fs::read(config).await?)?;
    let mut endpoints = Endpoints::new(owner["api"].as_str().ok_or("Missing test API")?, true)?;
    if !matches!(endpoints.api.host(),Some(url::Host::Ipv4(ip))if ip.is_loopback()) {
        return Err(
            "Real API verification requires the explicitly owned loopback test stack".into(),
        );
    }
    endpoints.media_origin = url::Url::parse(owner["media"].as_str().ok_or("Missing test media")?)?;
    endpoints.storage_origin =
        url::Url::parse(owner["storage"].as_str().ok_or("Missing test storage")?)?;
    let first = ApiClient::new(endpoints.clone(), Arc::new(MemoryVault::default()))?;
    let second = ApiClient::new(endpoints.clone(), Arc::new(MemoryVault::default()))?;
    println!("VERIFY: registrations and cookie-aware session");
    let suffix = Uuid::new_v4().simple().to_string();
    let password = format!("RustFixture!A1{suffix}");
    let alice = first
        .authenticate(
            &format!("rust_a_{}", &suffix[..12]),
            &password,
            Some("Synthetic Rust Alice"),
        )
        .await?;
    let bob = second
        .authenticate(
            &format!("rust_b_{}", &suffix[..12]),
            &password,
            Some("Synthetic Rust Bob"),
        )
        .await?;
    let _: Value = first
        .mutate(
            reqwest::Method::POST,
            "friends/requests",
            Some(json!({"recipient_id":bob.id})),
        )
        .await?;
    println!("VERIFY: friend request and accept");
    let requests: Page<Value> = second.get("friends/requests").await?;
    let request = requests
        .items
        .first()
        .and_then(|v| v.get("id"))
        .and_then(Value::as_str)
        .ok_or("Friend request not delivered")?;
    let _: Value = second
        .mutate(
            reqwest::Method::POST,
            &format!("friends/requests/{request}/accept"),
            None,
        )
        .await?;
    let conversation: Conversation = first
        .mutate(
            reqwest::Method::POST,
            "direct-conversations",
            Some(json!({"participant_id":bob.id})),
        )
        .await?;
    let scope = Scope::Conversation(conversation.id);
    println!("VERIFY: DM send, replay, canonical receiver, pin, edit and reaction");
    let nonce = Uuid::new_v4();
    let sent = first
        .send_message(scope, "Synthetic Rust end-to-end message", nonce, None, &[])
        .await?;
    let retry = first
        .send_message(scope, "Synthetic Rust end-to-end message", nonce, None, &[])
        .await?;
    if sent.id != retry.id {
        return Err("Idempotent send produced duplicate messages".into());
    }
    let messages: Page<Message> = second.get(&format!("{}/messages", scope.path())).await?;
    if !messages.items.iter().any(|message| message.id == sent.id) {
        return Err("Second Rust client did not receive canonical message".into());
    }
    let _: Value = first
        .mutate(
            reqwest::Method::PUT,
            &format!("messages/{}/pin", sent.id),
            None,
        )
        .await?;
    let pins: Page<Value> = second.get(&format!("{}/pins", scope.path())).await?;
    if pins.items.is_empty() {
        return Err("Canonical pin was not visible to second client".into());
    }
    for client in [&first, &second] {
        let refreshed: Message = client.get(&format!("messages/{}", sent.id)).await?;
        let reopened: Page<Value> = client.get(&format!("{}/pins", scope.path())).await?;
        if !refreshed.is_pinned
            || !reopened
                .items
                .iter()
                .any(|pin| pin["message_id"] == sent.id.to_string())
        {
            return Err("Pinned message did not survive canonical reentry on both accounts".into());
        }
    }
    let _: Value = first
        .mutate(
            reqwest::Method::DELETE,
            &format!("messages/{}/pin", sent.id),
            None,
        )
        .await?;
    for client in [&first, &second] {
        let refreshed: Message = client.get(&format!("messages/{}", sent.id)).await?;
        let reopened: Page<Value> = client.get(&format!("{}/pins", scope.path())).await?;
        if refreshed.is_pinned
            || reopened
                .items
                .iter()
                .any(|pin| pin["message_id"] == sent.id.to_string())
        {
            return Err("Unpin did not update both canonical message and reopened panel".into());
        }
    }
    let edited: Message = first
        .mutate(
            reqwest::Method::PATCH,
            &format!("messages/{}", sent.id),
            Some(json!({"content":"Edited synthetic Rust message"})),
        )
        .await?;
    if edited.content.as_deref() != Some("Edited synthetic Rust message") {
        return Err("Edit did not reach canonical state".into());
    }
    let _: Value = second
        .mutate(
            reqwest::Method::POST,
            &format!("messages/{}/reactions", sent.id),
            Some(json!({"emoji":"👍"})),
        )
        .await?;
    let server: Server = first
        .mutate(
            reqwest::Method::POST,
            "servers",
            Some(json!({"name":"Synthetic Rust community"})),
        )
        .await?;
    println!("VERIFY: community and channel");
    let channel: Channel = first
        .mutate(
            reqwest::Method::POST,
            &format!("servers/{}/channels", server.id),
            Some(json!({"name":"rust-test","type":"text"})),
        )
        .await?;
    let _ = first
        .send_message(
            Scope::Channel(channel.id),
            "Rust channel message",
            Uuid::new_v4(),
            None,
            &[],
        )
        .await?;
    crate::application::verify_admin(&first, &second, &alice, &bob, &server, &channel).await?;
    #[cfg(feature = "media")]
    {
        println!("VERIFY: finalized voice upload and authorization");
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("synthetic.ogg");
        let recorded = tokio::task::spawn_blocking(move || {
            crate::media::pipeline::Recording::start(path, true, None)?.finalize(true)
        })
        .await??;
        let upload = first
            .upload_file(
                &recorded.path,
                &recorded.content_type,
                "voice_message",
                Some(scope),
                tokio_util::sync::CancellationToken::new(),
            )
            .await?;
        if second.download(upload.id, 25 * 1024 * 1024).await.is_ok() {
            return Err("Unattached private upload was exposed to another account".into());
        }
        let _ = first
            .send_message(scope, "", Uuid::new_v4(), None, &[upload.id])
            .await?;
        println!("VERIFY: private attachment linked, then download by second client");
        let received = second.download(upload.id, 25 * 1024 * 1024).await?;
        if received.len() as u64 != recorded.bytes {
            return Err("Voice material byte count changed through real storage".into());
        }
        use sha2::{Digest, Sha256};
        if format!("{:x}", Sha256::digest(&received)) != recorded.checksum {
            return Err("Voice checksum changed through real storage".into());
        }
        let received_voice = directory.path().join("received.ogg");
        tokio::fs::write(&received_voice, &received).await?;
        tokio::task::spawn_blocking(move || -> Result<(), String> {
            use crate::media::pipeline::Playback;
            let player = Playback::open(&received_voice, true, Arc::new(|_| {}))?;
            player.play()?;
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while (player.duration() == 0 || player.position() == 0)
                && std::time::Instant::now() < deadline
            {
                if let Some(error) = player.error() {
                    return Err(error);
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            if player.duration() == 0 || player.position() == 0 {
                return Err("Second-client voice playback did not decode or advance".into());
            }
            player.seek(player.duration() / 2)?;
            player.volume(0.25);
            player.pause()?;
            println!("PASS: second-client native voice decode, position, duration, seek and pause");
            Ok(())
        })
        .await??;
        println!(
            "VERIFY: private native MP4 upload, second-client download and actual decoded frames"
        );
        let video_path = directory.path().join("synthetic.mp4");
        let destination = video_path.clone();
        tokio::task::spawn_blocking(move || crate::media::pipeline::synthetic_video(&destination))
            .await??;
        let video_upload = first
            .upload_file(
                &video_path,
                "video/mp4",
                "attachment",
                Some(scope),
                tokio_util::sync::CancellationToken::new(),
            )
            .await?;
        first
            .send_message(
                scope,
                "Synthetic video",
                Uuid::new_v4(),
                None,
                &[video_upload.id],
            )
            .await?;
        let video_bytes = second.download(video_upload.id, 25 * 1024 * 1024).await?;
        if Sha256::digest(&video_bytes) != Sha256::digest(tokio::fs::read(&video_path).await?) {
            return Err("Private video checksum changed".into());
        }
        let received_path = directory.path().join("received.mp4");
        tokio::fs::write(&received_path, &video_bytes).await?;
        tokio::task::spawn_blocking(move || {
            crate::media::pipeline::verify_video_playback(&received_path)
        })
        .await??;
        println!(
            "VERIFY: native PNG avatar upload, profile update and authorized second-client image"
        );
        let avatar_path = directory.path().join("portrait.png");
        let destination = avatar_path.clone();
        tokio::task::spawn_blocking(move || {
            image::RgbImage::from_pixel(96, 256, image::Rgb([50, 180, 120])).save(destination)
        })
        .await??;
        let avatar_upload = first
            .upload_file(
                &avatar_path,
                "image/png",
                "avatar",
                None,
                tokio_util::sync::CancellationToken::new(),
            )
            .await?;
        let _: User = first
            .mutate(
                reqwest::Method::PATCH,
                "users/me",
                Some(json!({"avatar_upload_id":avatar_upload.id})),
            )
            .await?;
        let avatar_bytes = second.download(avatar_upload.id, 5 * 1024 * 1024).await?;
        let decoded = image::load_from_memory(&avatar_bytes)?;
        if decoded.width() != 96 || decoded.height() != 256 {
            return Err("Private avatar proportions changed".into());
        }
    }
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
    let _: crate::network::models::MediaToken = first
        .media_token(conversation.id, "direct_call", &["microphone"])
        .await?;
    #[cfg(feature = "media")]
    {
        println!(
            "VERIFY: real LiveKit synthetic PCM and changing video at receiver (dummy ADM, no hardware)"
        );
        use crate::media::{rtc::Call, video::Publisher};
        use libwebrtc::{audio_source::native::NativeAudioSource, prelude::*};
        use livekit::{
            options::TrackPublishOptions,
            track::{LocalAudioTrack, LocalTrack, TrackSource},
        };
        let video_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let unique = Arc::new(std::sync::Mutex::new(std::collections::HashSet::new()));
        let decoded_hashes = unique.clone();
        let received = video_count.clone();
        let receiver = Call::join(
            second
                .media_token(conversation.id, "direct_call", &[])
                .await?,
            false,
            Arc::new(move |frame| {
                if frame.validate() {
                    received.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    use sha2::{Digest, Sha256};
                    if let Ok(mut hashes) = decoded_hashes.lock()
                        && hashes.len() < 64
                    {
                        hashes.insert(Sha256::digest(&frame.rgba).to_vec());
                    }
                }
            }),
        )
        .await?;
        let publisher = Call::join(
            first
                .media_token(conversation.id, "direct_call", &["microphone", "camera"])
                .await?,
            false,
            Arc::new(|_| {}),
        )
        .await?;
        let source = NativeAudioSource::new(AudioSourceOptions::default(), 48000, 1, 100);
        let track = LocalAudioTrack::create_audio_track(
            "synthetic-test",
            RtcAudioSource::Native(source.clone()),
        );
        publisher
            .room
            .local_participant()
            .publish_track(
                LocalTrack::Audio(track),
                TrackPublishOptions {
                    source: TrackSource::Microphone,
                    ..Default::default()
                },
            )
            .await?;
        let video = Publisher::camera(publisher.room.clone(), true, None, Arc::new(|_| {})).await?;
        for tick in 0..300 {
            let samples = (0..480)
                .map(|index| {
                    (((tick * 480 + index) as f64 * 440. * std::f64::consts::TAU / 48000.).sin()
                        * 6000.) as i16
                })
                .collect::<Vec<_>>();
            source
                .capture_frame(&AudioFrame {
                    data: samples.into(),
                    sample_rate: 48000,
                    num_channels: 1,
                    samples_per_channel: 480,
                })
                .await?;
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let audio_samples = receiver.received_audio_samples.clone();
        video.close().await;
        publisher.close().await?;
        receiver.close().await?;
        let audio = audio_samples.load(std::sync::atomic::Ordering::SeqCst);
        let frames = video_count.load(std::sync::atomic::Ordering::SeqCst);
        let unique_frames = unique.lock().map(|hashes| hashes.len()).unwrap_or_default();
        if audio == 0 || frames < 2 || unique_frames < 2 {
            return Err(format!("Real RTC receiver verification failed: nonzero PCM samples {audio}, video frames {frames}").into());
        }
        println!(
            "PASS: actual LiveKit decoded PCM samples {audio}, RGBA receiver frames {frames}, distinct decoded frame hashes {unique_frames}"
        );
    }
    let _: DirectCall = first
        .mutate(
            reqwest::Method::POST,
            &format!("media/direct-calls/{}", conversation.id),
            Some(json!({"action":"end","call_id":call.call_id})),
        )
        .await?;
    first.logout(false).await?;
    second.logout(false).await?;
    println!(
        "PASS: two real Rust clients register/auth/cookies, friends/accept, DMs/send/idempotency/edit/reaction/pins, servers/channels, finalized voice private storage checksum and DM accept/token; synthetic users only"
    );
    let _ = alice;
    Ok(())
}
