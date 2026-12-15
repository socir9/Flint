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
    _applied: tokio::sync::watch::Sender<u64>,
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
        let (applied, progress) = tokio::sync::watch::channel(0);
        let worker = tokio::spawn(realtime::run(
            api,
            cancel.clone(),
            event_tx,
            command_rx,
            progress,
        ));
        Self {
            cancel,
            worker,
            events,
            _commands: commands,
            _applied: applied,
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
        self.message_event(id, "message.created").await
    }
    async fn message_event(&mut self, id: Uuid, kind: &str) -> TestResult<Envelope> {
        tokio::time::timeout(Duration::from_secs(20), async {
            while let Some(event) = self.events.recv().await {
                if let Event::Envelope(_, envelope) = event {
                    let sequence = envelope.sequence.max(*self._applied.borrow());
                    self._applied.send_replace(sequence);
                    if envelope.kind == kind
                        && (envelope.data["message_id"] == id.to_string()
                            || envelope.data["message"]["id"] == id.to_string()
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires a disposable API with realtime delivery"]
async fn recipient_deletes_for_both_direct_participants() -> TestResult {
    let Accounts { alice, bob, conversation } = accounts().await?;
    let mut sender = Realtime::new(alice.clone());
    let mut recipient = Realtime::new(bob.clone());
    tokio::try_join!(sender.ready(), recipient.ready())?;
    let message = alice
        .send_message(Scope::Conversation(conversation), "shared", Uuid::new_v4(), None, &[])
        .await?;
    recipient.message_created(message.id).await?;
    let path = format!("messages/{}", message.id);
    let _: Value = bob.mutate(Method::DELETE, &path, None).await?;
    tokio::try_join!(
        sender.message_event(message.id, "message.deleted"),
        recipient.message_event(message.id, "message.deleted"),
    )?;
    for client in [&alice, &bob] {
        let deleted: Message = client.get(&path).await?;
        assert!(deleted.deleted_at.is_some() && deleted.content.is_none());
    }
    Ok(())
}

async fn await_control(directory: &std::path::Path, name: &str) -> TestResult {
    tokio::time::timeout(Duration::from_secs(60), async {
        while !directory.join(name).is_file() {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }).await.map_err(|_| "Disposable backend restart controller did not respond")?;
    Ok(())
}

/// The parent owns stopping/starting the explicitly disposable API. The signal
/// files contain no account data and are never used for a production endpoint.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires an owned disposable backend and restart controller"]
async fn backend_restart_replays_and_reconnects() -> TestResult {
    tokio::time::timeout(Duration::from_secs(180), async {
        let directory = std::path::PathBuf::from(std::env::var("SCREENSHARE_TEST_RESTART_DIRECTORY")?);
        if !directory.is_dir() { return Err("Restart control directory must already exist".into()); }
        let Accounts { alice, bob, conversation } = accounts().await?;
        let mut realtime = Realtime::new(bob.clone());
        realtime.ready().await?;
        let before = alice.send_message(Scope::Conversation(conversation), "before owned restart", Uuid::new_v4(), None, &[]).await?;
        realtime.message_created(before.id).await?;
        tokio::fs::write(directory.join("stop-requested"), b"ready").await?;
        await_control(&directory, "stopped").await?;
        let nonce = Uuid::new_v4();
        let unavailable = alice.send_message(Scope::Conversation(conversation), "after owned restart", nonce, None, &[]).await;
        assert!(unavailable.is_err(), "Stopped API unexpectedly accepted a message");
        tokio::fs::write(directory.join("outage-observed"), b"observed").await?;
        await_control(&directory, "started").await?;
        let after = alice.send_message(Scope::Conversation(conversation), "after owned restart", nonce, None, &[]).await?;
        realtime.message_created(after.id).await?;
        let retry = alice.send_message(Scope::Conversation(conversation), "after owned restart", nonce, None, &[]).await?;
        assert_eq!(after.id, retry.id);
        let history: Page<Message> = bob.get(&format!("direct-conversations/{conversation}/messages")).await?;
        assert_eq!(history.items.iter().filter(|message| message.id == after.id).count(), 1);
        assert!(history.items.iter().any(|message| message.id == before.id));
        realtime.cancel.cancel();
        (&mut realtime.worker).await?;
        alice.logout(false).await?;
        bob.logout(false).await?;
        println!("PASS: owned API outage/restart, same-nonce retry, preserved history and production realtime reconnect/replay.");
        Ok::<(), Box<dyn Error + Send + Sync>>(())
    }).await.map_err(|_| "Backend restart acceptance exceeded its deadline")?
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires disposable API with 60-second access TTL and zero clock skew"]
async fn expired_access_mutations_and_logout() -> TestResult {
    tokio::time::timeout(Duration::from_secs(180), expired_access_case())
        .await
        .map_err(|_| "Expired-access acceptance exceeded its deadline")?
}

async fn expired_access_case() -> TestResult {
    if std::env::var("SCREENSHARE_TEST_SHORT_TTL").as_deref() != Ok("1") {
        return Err("Explicit disposable short-TTL fixture flag required".into());
    }
    let endpoints = fixture_endpoints()?;
    let suffix = Uuid::new_v4().simple().to_string();
    let name = format!("expiry_{}", &suffix[..16]);
    let password = format!("Fixture-only!{}#9x", Uuid::new_v4().simple());
    let logout = ApiClient::new(endpoints.clone(), Arc::new(MemoryVault::default()))?;
    logout.authenticate(&name, &password, Some("Expiry fixture")).await?;
    let observer = ApiClient::new(endpoints, Arc::new(MemoryVault::default()))?;
    observer.authenticate(&name, &password, None).await?;
    let before: Value = observer.get("auth/sessions").await?;
    assert_eq!(before["items"].as_array().unwrap().len(), 2);
    let Accounts { alice, bob, conversation } = accounts().await?;
    let message = bob.send_message(Scope::Conversation(conversation), "expiry mutation fixture", Uuid::new_v4(), None, &[]).await?;
    tokio::time::sleep(Duration::from_secs(65)).await;
    let profile: Value = alice.mutate(Method::PATCH, "users/me", Some(json!({"display_name":"Renewed fixture"}))).await?;
    assert_eq!(profile["display_name"], "Renewed fixture");
    let edited: Message = bob.mutate(Method::PATCH, &format!("messages/{}", message.id), Some(json!({"content":"renewed edit"}))).await?;
    assert_eq!(edited.content.as_deref(), Some("renewed edit"));
    let _: Value = bob.mutate(Method::DELETE, &format!("messages/{}", message.id), None).await?;
    let deleted: Message = bob.get(&format!("messages/{}", message.id)).await?;
    assert!(deleted.deleted_at.is_some());
    logout.logout(false).await?;
    let after: Value = observer.get("auth/sessions").await?;
    assert_eq!(after["items"].as_array().unwrap().len(), 1,
        "Expired logout must revoke the server session, not only local state");
    observer.logout(false).await?;
    alice.logout(false).await?;
    bob.logout(false).await?;
    println!("PASS: actual expired JWTs, profile/message mutations, cookie rotation and expired-access server logout revocation.");
    Ok(())
}

async fn backend_contract() -> TestResult {
    let Accounts {
        alice,
        bob,
        conversation,
    } = accounts().await?;
    let mut realtime = Realtime::new(bob.clone());
    realtime.ready().await?;
    let mut alice_realtime = Realtime::new(alice.clone());
    alice_realtime.ready().await?;
    let bob_user: screenshare::network::models::User = bob.get("users/me").await?;
    realtime._commands.send(json!({"op":"presence.update","status":"dnd"})).await?;
    tokio::time::timeout(Duration::from_secs(15), async {
        while let Some(event) = alice_realtime.events.recv().await {
            if matches!(event, Event::Envelope(_, ref envelope)
                if envelope.kind == "presence.changed"
                && envelope.data["user_id"] == bob_user.id.to_string()
                && envelope.data["status"] == "dnd") { return Ok::<(), Box<dyn Error + Send + Sync>>(()); }
        }
        Err("Peer presence connection closed".into())
    }).await.map_err(|_| "Peer did not receive the real dnd presence event")??;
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
    let racing = alice.send_message(scope, "concurrent edit/delete fixture", Uuid::new_v4(), None, &[]).await?;
    let racing_path = format!("messages/{}", racing.id);
    let (edit_result, delete_result) = tokio::join!(
        alice.mutate::<Message>(Method::PATCH, &racing_path, Some(json!({"content":"concurrent edit"}))),
        alice.mutate::<Value>(Method::DELETE, &racing_path, None),
    );
    delete_result?;
    if let Err(error) = edit_result { assert!(matches!(error.status, 404 | 409)); }
    let final_message: Message = bob.get(&racing_path).await?;
    assert!(final_message.deleted_at.is_some() && final_message.content.is_none(), "Concurrent edit resurrected deleted content");
    let mut latencies = Vec::new();
    for _ in 0..20 {
        let start = std::time::Instant::now();
        let _: screenshare::network::models::User = alice.get("users/me").await?;
        latencies.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    latencies.sort_by(f64::total_cmp);
    println!("Local users/me latency, 20 sequential authenticated requests: p50={:.2}ms p95={:.2}ms max={:.2}ms", latencies[9], latencies[18], latencies[19]);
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
    // Rejoin the same conversation with fresh scoped grants after a complete
    // transport close. This tests restoration, without pretending to exercise
    // the physical microphone or recovery after an SFU crash.
    for _ in 0..2 {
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
    }
    alice.logout(true).await?;
    bob.logout(true).await?;
    println!("PASS: two scoped LiveKit native peers each received >=10 nonzero synthetic PCM frames both before and after close/rejoin of the same conversation; no PlatformAudio or host device access.");
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "Requires OWN loopback services plus reachable LiveKit RTC TCP/UDP; synthetic PCM only"]
async fn two_account_native_pcm() -> TestResult {
    tokio::time::timeout(Duration::from_secs(180), native_pcm())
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
