//! Explicit disposable-service acceptance. Never falls back to production.
//! Run named ignored tests with SCREENSHARE_TEST_DISPOSABLE=1 and loopback URLs.
use futures_util::StreamExt;
use reqwest::Method;
use screenshare::network::{
    api::{ApiClient, ApiError},
    endpoints::Endpoints,
    models::{Conversation, DirectCall, MediaToken, Message, Page, Scope},
    realtime::{self, Decision, Envelope, Event, Sequencer},
    vault::MemoryVault,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    error::Error,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{sync::mpsc, task::JoinHandle};
use tokio_util::sync::CancellationToken;
use url::Url;
use uuid::Uuid;

type TestResult<T = ()> = Result<T, Box<dyn Error + Send + Sync>>;

fn loopback(value: &str, scheme: &str, path: &str) -> TestResult<Url> {
    let url = Url::parse(value)?;
    let local = matches!(url.host(), Some(url::Host::Ipv4(ip)) if ip.is_loopback())
        || matches!(url.host(), Some(url::Host::Ipv6(ip)) if ip.is_loopback())
        || matches!(url.host(), Some(url::Host::Domain("localhost")));
    if !local
        || url.scheme() != scheme
        || url.path() != path
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(
            "Acceptance requires exact loopback service URLs without credentials or query.".into(),
        );
    }
    Ok(url)
}
fn fixture_endpoints() -> TestResult<Endpoints> {
    if std::env::var("SCREENSHARE_TEST_DISPOSABLE").as_deref() != Ok("1") {
        return Err(
            "Set SCREENSHARE_TEST_DISPOSABLE=1 only for an owned disposable backend.".into(),
        );
    }
    let api = loopback(&std::env::var("SCREENSHARE_TEST_API")?, "http", "/api/v1/")?;
    let media = loopback(&std::env::var("SCREENSHARE_TEST_MEDIA_ORIGIN")?, "ws", "/")?;
    let storage = loopback(
        &std::env::var("SCREENSHARE_TEST_STORAGE_ORIGIN")?,
        "http",
        "/",
    )?;
    let mut endpoints =
        Endpoints::new(api.as_str(), true).map_err(|_| "Invalid acceptance API endpoint")?;
    endpoints.media_origin = media;
    endpoints.storage_origin = storage;
    Ok(endpoints)
}
fn require_denied<T>(result: Result<T, ApiError>, allowed: &[u16]) -> TestResult {
    match result {
        Err(error) if allowed.contains(&error.status) => Ok(()),
        Err(_) => Err("Authorization negative case failed for an unexpected reason.".into()),
        Ok(_) => Err("An unauthorized cross-account operation succeeded.".into()),
    }
}
struct Accounts {
    alice: Arc<ApiClient>,
    bob: Arc<ApiClient>,
    conversation: Uuid,
}
async fn accounts() -> TestResult<Accounts> {
    let endpoints = fixture_endpoints()?;
    let suffix = Uuid::new_v4().simple().to_string();
    let password = format!("Fixture-only!{}#9x", Uuid::new_v4().simple());
    let vault = Arc::new(MemoryVault::default());
    let first = ApiClient::new(endpoints.clone(), vault.clone())?;
    let alice_name = format!("accept_a_{}", &suffix[..16]);
    let registered = first
        .authenticate(&alice_name, &password, Some("Acceptance A"))
        .await?;
    first.logout(false).await?;
    let logged_in = first.authenticate(&alice_name, &password, None).await?;
    assert!(
        registered.id == logged_in.id,
        "Login restored a different synthetic account"
    );
    drop(first);
    let alice = Arc::new(ApiClient::new(endpoints.clone(), vault)?);
    let restored = alice
        .restore()
        .await?
        .ok_or("Protected MemoryVault session did not restore")?;
    assert!(
        restored.id == registered.id,
        "Protected session crossed an account boundary"
    );
    let bob = Arc::new(ApiClient::new(endpoints, Arc::new(MemoryVault::default()))?);
    let bob_user = bob
        .authenticate(
            &format!("accept_b_{}", &suffix[..16]),
            &password,
            Some("Acceptance B"),
        )
        .await?;
    assert!(
        restored.id != bob_user.id,
        "Synthetic accounts are not distinct"
    );
    let request: Value = alice
        .mutate(
            Method::POST,
            "friends/requests",
            Some(json!({"recipient_id":bob_user.id})),
        )
        .await?;
    let request_id = request["id"]
        .as_str()
        .and_then(|id| Uuid::parse_str(id).ok())
        .ok_or("Friend request response lacks its identifier")?;
    let _: Value = bob
        .mutate(
            Method::POST,
            &format!("friends/requests/{request_id}/accept"),
            None,
        )
        .await?;
    let alice_friends: Value = alice.get("friends").await?;
    let bob_friends: Value = bob.get("friends").await?;
    assert!(
        alice_friends["items"]
            .as_array()
            .is_some_and(|friends| friends
                .iter()
                .any(|f| f["user"]["id"] == bob_user.id.to_string())),
        "Accepted friendship missing for sender"
    );
    assert!(
        bob_friends["items"]
            .as_array()
            .is_some_and(|friends| friends
                .iter()
                .any(|f| f["user"]["id"] == restored.id.to_string())),
        "Accepted friendship missing for recipient"
    );
    let conversation: Conversation = alice
        .mutate(
            Method::POST,
            "direct-conversations",
            Some(json!({"participant_id":bob_user.id})),
        )
        .await?;
    assert!(
        conversation.participants.len() == 2,
        "DM participant boundary differs"
    );
    Ok(Accounts {
        alice,
        bob,
        conversation: conversation.id,
    })
}

struct Realtime {
    cancel: CancellationToken,
    worker: JoinHandle<()>,
    events: mpsc::Receiver<Event>,
    _commands: mpsc::Sender<Value>,
}
impl Drop for Realtime {
    fn drop(&mut self) {
        self.cancel.cancel();
        self.worker.abort();
    }
}
impl Realtime {
    fn new(api: Arc<ApiClient>) -> Self {
        let cancel = CancellationToken::new();
        let (event_tx, events) = mpsc::channel(256);
        let (commands, command_rx) = mpsc::channel(16);
        let worker = tokio::spawn(realtime::run(api, cancel.clone(), event_tx, command_rx));
        Self {
            cancel,
            worker,
            events,
            _commands: commands,
        }
    }
    async fn ready(&mut self) -> TestResult {
        tokio::time::timeout(Duration::from_secs(20), async {
            while let Some(event) = self.events.recv().await {
                if matches!(event, Event::State(_, ref state) if state == "connected") {
                    return Ok(());
                }
            }
            Err("Realtime ended before authenticated connection.ready.".into())
        })
        .await
        .map_err(|_| "Realtime never reached authenticated readiness")?
    }
    async fn message_created(&mut self, id: Uuid) -> TestResult<Envelope> {
        tokio::time::timeout(Duration::from_secs(20), async {
            while let Some(event) = self.events.recv().await {
                if let Event::Envelope(_, envelope) = event {
                    if envelope.kind == "message.created"
                        && (envelope.data["message"]["id"] == id.to_string()
                            || envelope.data["id"] == id.to_string())
                    {
                        return Ok(envelope);
                    }
                }
            }
            Err("Realtime ended before the durable message event.".into())
        })
        .await
        .map_err(|_| "Message did not arrive through production realtime client")?
    }
}

async fn backend_contract() -> TestResult {
    let Accounts {
        alice,
        bob,
        conversation,
    } = accounts().await?;
    let mut realtime = Realtime::new(bob.clone());
    realtime.ready().await?;
    let scope = Scope::Conversation(conversation);
    let nonce = Uuid::new_v4();
    let created = alice
        .send_message(scope, "synthetic acceptance hello", nonce, None, &[])
        .await?;
    let retried = alice
        .send_message(scope, "synthetic acceptance hello", nonce, None, &[])
        .await?;
    assert!(
        created.id == retried.id,
        "Same nonce retry duplicated a real server message"
    );
    let event = realtime.message_created(created.id).await?;
    let mut sequencer = Sequencer::default();
    sequencer.reset(event.sequence.saturating_sub(1));
    assert!(
        sequencer.process(&event) == Decision::Apply,
        "Real event was not applied"
    );
    assert!(
        sequencer.process(&event) == Decision::Duplicate,
        "Repeated real event was not deduplicated"
    );
    let history: Page<Message> = bob
        .get(&format!(
            "direct-conversations/{conversation}/messages?limit=100"
        ))
        .await?;
    assert!(
        history
            .items
            .iter()
            .filter(|message| message.id == created.id)
            .count()
            == 1,
        "Retry produced duplicate history"
    );
    require_denied(
        bob.mutate::<Message>(
            Method::PATCH,
            &format!("messages/{}", created.id),
            Some(json!({"content":"cross-account edit"})),
        )
        .await,
        &[403],
    )?;
    require_denied(
        bob.mutate::<Value>(Method::DELETE, &format!("messages/{}", created.id), None)
            .await,
        &[403],
    )?;
    let edited: Message = alice
        .mutate(
            Method::PATCH,
            &format!("messages/{}", created.id),
            Some(json!({"content":"synthetic acceptance edited"})),
        )
        .await?;
    assert!(
        edited.id == created.id
            && edited.content.as_deref() == Some("synthetic acceptance edited")
            && edited.updated_at.is_some(),
        "Authorized edit did not persist"
    );
    let read: Value = bob
        .mutate(
            Method::PUT,
            &format!("direct-conversations/{conversation}/read-state"),
            Some(json!({"last_read_message_id":created.id})),
        )
        .await?;
    assert!(
        read["last_read_message_id"] == created.id.to_string(),
        "Read state did not acknowledge message"
    );
    let read_back: Value = bob
        .get(&format!("direct-conversations/{conversation}/read-state"))
        .await?;
    assert!(
        read_back["last_read_message_id"] == created.id.to_string(),
        "Read state did not survive readback"
    );

    let files = tempfile::tempdir()?;
    // Non-image arbitrary bytes exceed the client's 64KiB transport chunks.
    let content: Vec<u8> = (0..1_048_589usize)
        .map(|n| ((n * 37 + 19) % 256) as u8)
        .collect();
    let ordinary = files.path().join("arbitrary.fixture-bin");
    let empty = files.path().join("empty.fixture-bin");
    std::fs::write(&ordinary, &content)?;
    std::fs::write(&empty, [])?;
    for (path, bytes) in [(&ordinary, content.as_slice()), (&empty, &[][..])] {
        let progress = Arc::new(Mutex::new(Vec::new()));
        let observed = progress.clone();
        let upload = alice
            .upload_file_observed(
                path,
                "application/octet-stream",
                "attachment",
                Some(scope),
                CancellationToken::new(),
                Arc::new(move |sent, total| observed.lock().unwrap().push((sent, total))),
            )
            .await?;
        let checksum = format!("{:x}", Sha256::digest(bytes));
        assert!(
            upload.state == "ready" && upload.actual_size == Some(bytes.len() as u64),
            "Arbitrary/empty upload exact length differs"
        );
        assert!(
            upload.checksum_sha256.as_deref() == Some(checksum.as_str()),
            "Server upload SHA256 differs"
        );
        if !bytes.is_empty() {
            assert!(
                progress.lock().unwrap().last() == Some(&(bytes.len() as u64, bytes.len() as u64)),
                "Upload final progress differs from exact size"
            );
        } else {
            assert!(
                progress
                    .lock()
                    .unwrap()
                    .iter()
                    .all(|entry| *entry == (0, 0)),
                "Empty upload reported bytes that do not exist"
            );
        }
        require_denied(
            bob.get::<Value>(&format!("uploads/{}", upload.id)).await,
            &[404, 403],
        )?;
        require_denied(
            bob.download_verified_file(
                upload.id,
                Some(files.path()),
                CancellationToken::new(),
                Arc::new(|_, _| {}),
            )
            .await,
            &[404, 403],
        )?;
        let linked = alice
            .send_message(
                scope,
                "shared fixture attachment",
                Uuid::new_v4(),
                None,
                &[upload.id],
            )
            .await?;
        assert!(
            linked.attachments.len() == 1 && linked.attachments[0].upload_id == upload.id,
            "Message did not bind its owned upload"
        );
        let download = bob
            .download_verified_file(
                upload.id,
                Some(files.path()),
                CancellationToken::new(),
                Arc::new(|_, _| {}),
            )
            .await?;
        let received = std::fs::read(download.file.path())?;
        assert!(
            download.bytes == bytes.len() as u64 && received.len() == bytes.len(),
            "Streamed attachment download length differs"
        );
        assert!(
            format!("{:x}", Sha256::digest(&received)) == checksum,
            "Streamed authorized attachment SHA256 differs"
        );
    }
    let call_id = Uuid::new_v4();
    let call_path = format!("media/direct-calls/{conversation}");
    let ringing: DirectCall = alice
        .mutate(
            Method::POST,
            &call_path,
            Some(json!({"call_id":call_id,"action":"start"})),
        )
        .await?;
    assert!(
        ringing.state == "ringing",
        "Direct call did not enter ringing"
    );
    require_denied(
        alice
            .mutate::<DirectCall>(
                Method::POST,
                &call_path,
                Some(json!({"call_id":call_id,"action":"accept"})),
            )
            .await,
        &[403],
    )?;
    let accepted: DirectCall = bob
        .mutate(
            Method::POST,
            &call_path,
            Some(json!({"call_id":call_id,"action":"accept"})),
        )
        .await?;
    assert!(
        accepted.state == "accepted",
        "Recipient did not accept the scoped direct call"
    );
    let first = alice
        .media_token(conversation, "direct_call", &["microphone"])
        .await?;
    let second = bob
        .media_token(conversation, "direct_call", &["microphone"])
        .await?;
    assert!(
        first.resource_id == conversation
            && second.resource_id == conversation
            && first.room_name == second.room_name,
        "Scoped media room differs between authorized participants"
    );
    assert!(
        first.publish_sources == ["microphone"] && second.publish_sources == ["microphone"],
        "Media token expanded publish sources"
    );
    require_denied(
        bob.media_token(Uuid::new_v4(), "direct_call", &[]).await,
        &[404],
    )?;
    let ended: DirectCall = alice
        .mutate(
            Method::POST,
            &call_path,
            Some(json!({"call_id":call_id,"action":"end"})),
        )
        .await?;
    assert!(ended.state == "ended", "Direct call did not end");
    let _: Value = alice
        .mutate(Method::DELETE, &format!("messages/{}", created.id), None)
        .await?;
    let deleted: Message = bob.get(&format!("messages/{}", created.id)).await?;
    assert!(
        deleted.deleted_at.is_some() && deleted.content.is_none(),
        "Deleted message did not become a tombstone"
    );
    realtime.cancel.cancel();
    alice.logout(true).await?;
    bob.logout(true).await?;
    println!("PASS: disposable two-account register/login/MemoryVault restore, friendship/DM, nonce retry, edit/delete/read state, arbitrary+empty streamed attachments with SHA256/private authorization, realtime delivery/dedup, scoped media token and direct-call lifecycle.");
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "Requires explicitly configured OWN disposable loopback API/MinIO/LiveKit services"]
async fn two_account_backend_contract() -> TestResult {
    tokio::time::timeout(Duration::from_secs(180), backend_contract())
        .await
        .map_err(|_| "Disposable backend acceptance exceeded its deadline")?
}

async fn connect(
    token: &MediaToken,
) -> TestResult<(livekit::Room, mpsc::UnboundedReceiver<livekit::RoomEvent>)> {
    tokio::time::timeout(
        Duration::from_secs(25),
        livekit::Room::connect(
            &token.server_url,
            &token.participant_token,
            livekit::RoomOptions::default(),
        ),
    )
    .await
    .map_err(|_| "Synthetic LiveKit connection timed out")?
    .map_err(|_| "Synthetic LiveKit connection failed".into())
}
async fn receive_audio(
    mut events: mpsc::UnboundedReceiver<livekit::RoomEvent>,
) -> TestResult<usize> {
    use libwebrtc::audio_stream::native::NativeAudioStream;
    while let Some(event) = events.recv().await {
        if let livekit::RoomEvent::TrackSubscribed {
            track: livekit::track::RemoteTrack::Audio(track),
            ..
        } = event
        {
            let mut stream = NativeAudioStream::new(track.rtc_track(), 48_000, 1);
            let mut nonzero = 0;
            while let Some(frame) = stream.next().await {
                if frame.data.iter().any(|sample| sample.unsigned_abs() > 64) {
                    nonzero += 1;
                }
                if nonzero >= 10 {
                    stream.close();
                    return Ok(nonzero);
                }
            }
            return Err(
                "Synthetic remote PCM stream ended before receiving real audio samples".into(),
            );
        }
    }
    Err("LiveKit never subscribed the synthetic remote audio track".into())
}
async fn send_audio(
    source: libwebrtc::audio_source::native::NativeAudioSource,
    frequency: f64,
) -> TestResult {
    let mut interval = tokio::time::interval(Duration::from_millis(10));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    for frame_index in 0..800usize {
        interval.tick().await;
        let data = (0..480usize)
            .map(|sample| {
                (((frame_index * 480 + sample) as f64 * frequency * 2.0 * std::f64::consts::PI
                    / 48_000.0)
                    .sin()
                    * 5000.0) as i16
            })
            .collect();
        let frame = libwebrtc::audio_frame::AudioFrame {
            data: Cow::Owned(data),
            sample_rate: 48_000,
            num_channels: 1,
            samples_per_channel: 480,
        };
        source
            .capture_frame(&frame)
            .await
            .map_err(|_| "Synthetic PCM source rejected frame")?;
    }
    Ok(())
}
async fn native_pcm() -> TestResult {
    use libwebrtc::audio_source::{native::NativeAudioSource, AudioSourceOptions, RtcAudioSource};
    use livekit::{
        options::TrackPublishOptions,
        track::{LocalAudioTrack, LocalTrack, TrackSource},
    };
    let Accounts {
        alice,
        bob,
        conversation,
    } = accounts().await?;
    let first = alice
        .media_token(conversation, "direct_call", &["microphone"])
        .await?;
    let second = bob
        .media_token(conversation, "direct_call", &["microphone"])
        .await?;
    let (room_a, events_a) = connect(&first).await?;
    let connected_b = connect(&second).await;
    let (room_b, events_b) = match connected_b {
        Ok(value) => value,
        Err(error) => {
            let _ = room_a.close().await;
            return Err(error);
        }
    };
    // Native source defaults to Synthetic ADM. No PlatformAudio, devices,
    // speakers, camera, display, ffmpeg, ALSA or PulseAudio are opened here.
    let source_a = NativeAudioSource::new(AudioSourceOptions::default(), 48_000, 1, 0);
    let source_b = NativeAudioSource::new(AudioSourceOptions::default(), 48_000, 1, 0);
    let result = async {
        room_a
            .local_participant()
            .publish_track(
                LocalTrack::Audio(LocalAudioTrack::create_audio_track(
                    "acceptance-synthetic-a",
                    RtcAudioSource::Native(source_a.clone()),
                )),
                TrackPublishOptions {
                    source: TrackSource::Microphone,
                    ..Default::default()
                },
            )
            .await
            .map_err(|_| "Synthetic A track publication failed")?;
        room_b
            .local_participant()
            .publish_track(
                LocalTrack::Audio(LocalAudioTrack::create_audio_track(
                    "acceptance-synthetic-b",
                    RtcAudioSource::Native(source_b.clone()),
                )),
                TrackPublishOptions {
                    source: TrackSource::Microphone,
                    ..Default::default()
                },
            )
            .await
            .map_err(|_| "Synthetic B track publication failed")?;
        tokio::time::timeout(Duration::from_secs(30), async {
            let (a, b, _, _) = tokio::try_join!(
                receive_audio(events_a),
                receive_audio(events_b),
                send_audio(source_a, 440.0),
                send_audio(source_b, 660.0)
            )?;
            assert!(
                a >= 10 && b >= 10,
                "Both native peers must receive nonzero synthetic PCM"
            );
            Ok::<(), Box<dyn Error + Send + Sync>>(())
        })
        .await
        .map_err(|_| "Bidirectional synthetic PCM transport timed out")??;
        Ok::<(), Box<dyn Error + Send + Sync>>(())
    }
    .await;
    let close_a = room_a.close().await;
    let close_b = room_b.close().await;
    result?;
    close_a.map_err(|_| "Synthetic A room did not close")?;
    close_b.map_err(|_| "Synthetic B room did not close")?;
    alice.logout(true).await?;
    bob.logout(true).await?;
    println!("PASS: two scoped LiveKit native peers each received >=10 nonzero synthetic PCM frames; no PlatformAudio or host device access.");
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "Requires OWN loopback services plus reachable LiveKit RTC TCP/UDP; synthetic PCM only"]
async fn two_account_native_pcm() -> TestResult {
    tokio::time::timeout(Duration::from_secs(120), native_pcm())
        .await
        .map_err(|_| "Native PCM acceptance exceeded its deadline")?
}

#[test]
fn acceptance_url_policy_rejects_production_and_non_loopback() {
    for value in [
        "https://ghostdrive.zapto.org/api/v1/",
        "http://192.168.1.2/api/v1/",
        "http://user:secret@127.0.0.1/api/v1/",
        "http://127.0.0.1/api/v1/?token=x",
    ] {
        assert!(
            loopback(value, "http", "/api/v1/").is_err(),
            "Unsafe acceptance endpoint was permitted"
        );
    }
}
