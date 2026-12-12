//! Controlled loopback HTTP/WS acceptance; no production services or devices.
use super::*;
use axum::response::IntoResponse;
use axum::{
    extract::Path,
    routing::{get, post},
    Json, Router,
};
use futures_util::{SinkExt, StreamExt};
use tokio::sync::Semaphore;
enum Wire {
    Event(realtime::Envelope),
    Close,
}

fn envelope(kind: &str, data: Value) -> realtime::Envelope {
    realtime::Envelope {
        version: 1,
        event_id: Uuid::new_v4(),
        kind: kind.into(),
        sequence: 0,
        occurred_at: "2026-10-16T12:00:00Z".into(),
        data,
    }
}
fn message(scope: Uuid, id: Uuid, body: &str) -> models::Message {
    serde_json::from_value(
        json!({"id":id,"author_id":Uuid::new_v4(),"direct_conversation_id":scope,
        "content":body,"created_at":"2026-10-16T12:00:00Z"}),
    )
    .unwrap()
}
async fn until(mut ready: impl FnMut() -> bool) {
    tokio::time::timeout(Duration::from_secs(5), async {
        while !ready() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("controlled fixture did not reach its checkpoint");
}
struct Fixture {
    hub: Arc<Hub>,
    root: tempfile::TempDir,
    server: tokio::task::AbortHandle,
    upload_gate: Arc<Semaphore>,
    verify_gate: Arc<Semaphore>,
    read_gate: Arc<Semaphore>,
    delivery_gate: Arc<Semaphore>,
    delivered_ids: Arc<Mutex<Vec<Uuid>>>,
    uploads: Arc<AtomicUsize>,
    verifying: Arc<AtomicUsize>,
    reads: Arc<AtomicUsize>,
    sends: Arc<Mutex<Vec<(Uuid, Value)>>>,
    calls: Arc<AtomicUsize>,
    wire: tokio::sync::mpsc::Sender<Wire>,
    connections: Arc<AtomicUsize>,
    cursors: Arc<Mutex<Vec<u64>>>,
    acks: Arc<Mutex<Vec<u64>>>,
    canonical: Arc<Mutex<HashMap<Uuid, models::Message>>>,
    message_gate: Arc<Semaphore>,
    message_gets: Arc<AtomicUsize>,
    uncertain: Arc<AtomicBool>,
    read_value: Arc<AtomicUsize>,
    read_mode: Arc<AtomicUsize>,
    verify_mode: Arc<AtomicBool>,
    polling: Arc<AtomicUsize>,
    scopes: Arc<Mutex<Vec<Uuid>>>,
    read_schedule: Arc<Mutex<HashMap<Uuid, VecDeque<Arc<Semaphore>>>>>,
}
impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let hub =
            super::tests::fixture_hub(root.path().into(), &format!("http://{address}/api/v1/"));
        let upload_gate = Arc::new(Semaphore::new(0));
        let verify_gate = Arc::new(Semaphore::new(0));
        let read_gate = Arc::new(Semaphore::new(0));
        let uploads = Arc::new(AtomicUsize::new(0));
        let verifying = Arc::new(AtomicUsize::new(0));
        let reads = Arc::new(AtomicUsize::new(0));
        let sends = Arc::new(Mutex::new(Vec::new()));
        let calls = Arc::new(AtomicUsize::new(0));
        let (wire, incoming) = tokio::sync::mpsc::channel::<Wire>(512);
        let incoming = Arc::new(tokio::sync::Mutex::new(incoming));
        let connections = Arc::new(AtomicUsize::new(0));
        let ws_connections = connections.clone();
        let cursors = Arc::new(Mutex::new(Vec::new()));
        let ws_cursors = cursors.clone();
        let acks = Arc::new(Mutex::new(Vec::new()));
        let ws_acks = acks.clone();
        let canonical_calls = Arc::new(Mutex::new(HashMap::<Uuid, Value>::new()));
        let wire_calls = canonical_calls.clone();
        let canonical_event_ids = Arc::new(Mutex::new(std::collections::HashSet::<Uuid>::new()));
        let wire_seen = canonical_event_ids.clone();
        let rest_calls = canonical_calls.clone();
        let canonical = Arc::new(Mutex::new(HashMap::<Uuid, models::Message>::new()));
        let wire_messages = canonical.clone();
        let canonical_get = canonical.clone();
        let canonical_send = canonical.clone();
        let message_gate = Arc::new(Semaphore::new(0));
        let mg = message_gate.clone();
        let message_gets = Arc::new(AtomicUsize::new(0));
        let mc = message_gets.clone();
        let uncertain = Arc::new(AtomicBool::new(false));
        let uncertain_send = uncertain.clone();
        let read_value = Arc::new(AtomicUsize::new(128));
        let read_response = read_value.clone();
        let read_mode = Arc::new(AtomicUsize::new(0));
        let read_error = read_mode.clone();
        let verify_mode = Arc::new(AtomicBool::new(false));
        let mode = verify_mode.clone();
        let polling = Arc::new(AtomicUsize::new(0));
        let poll_count = polling.clone();
        let poll_gate = verify_gate.clone();
        let scopes = Arc::new(Mutex::new(Vec::<Uuid>::new()));
        let conversation_scopes = scopes.clone();
        let read_schedule = Arc::new(Mutex::new(HashMap::<Uuid, VecDeque<Arc<Semaphore>>>::new()));
        let scheduled = read_schedule.clone();
        let canonical_history = canonical.clone();
        let id = Uuid::new_v4();
        let ug = upload_gate.clone();
        let uc = uploads.clone();
        let vg = verify_gate.clone();
        let vc = verifying.clone();
        let delivery_gate = Arc::new(Semaphore::new(1));
        let delivered_ids = Arc::new(Mutex::new(Vec::new()));
        let gate = delivery_gate.clone();
        let ids = delivered_ids.clone();
        let rg = read_gate.clone();
        let rc = reads.clone();
        let sent = sends.clone();
        let called = calls.clone();
        let server = hub.runtime.block_on(async {
            let app = Router::new()
                .route("/api/v1/direct-conversations/{scope}/delivery", axum::routing::put(move |Json(body):Json<Value>| {
                    let gate = gate.clone();
                    let ids = ids.clone();
                    async move {
                        let id: Uuid = serde_json::from_value(body["message_id"].clone()).unwrap();
                        ids.lock().unwrap().push(id);
                        let _permit = gate.acquire().await.unwrap();
                        axum::http::StatusCode::NO_CONTENT
                    }
                }))
                .route("/api/v1/realtime", get(move |ws:axum::extract::WebSocketUpgrade, axum::extract::Query(query):axum::extract::Query<HashMap<String,String>>| {
                    let incoming=incoming.clone(); let acks=ws_acks.clone(); let connections=ws_connections.clone();
                    let calls=wire_calls.clone(); let messages=wire_messages.clone();let seen=wire_seen.clone();
                    ws_cursors.lock().unwrap().push(query.get("after").unwrap().parse::<u64>().unwrap());
                    async move { ws.protocols(["orbitchat.v1"]).on_upgrade(move |mut socket| async move {
                        connections.fetch_add(1,Ordering::SeqCst);
                        let ready=envelope("connection.ready",json!({"heartbeat_interval_seconds":20}));
                        socket.send(axum::extract::ws::Message::Text(serde_json::to_string(&ready).unwrap().into())).await.unwrap();
                        let mut incoming=incoming.lock().await;
                        loop {tokio::select! {
                            action=incoming.recv()=>match action {
                                Some(Wire::Event(event))=>{
                                    if seen.lock().unwrap().insert(event.event_id) {
                                    if event.kind=="call.state_changed" {
                                        let call=event.data.get("call").unwrap_or(&event.data);
                                        if let Some(scope)=call["conversation_id"].as_str().and_then(|s|Uuid::parse_str(s).ok()) {
                                            if matches!(call["state"].as_str(),Some("ended"|"declined"|"expired")) {calls.lock().unwrap().remove(&scope);}
                                            else {calls.lock().unwrap().insert(scope,call.clone());}
                                        }
                                    }
                                    if matches!(event.kind.as_str(),"message.created"|"message.updated"|"reaction.added"|"reaction.removed") {
                                        if let Ok(message)=serde_json::from_value::<models::Message>(event.data.get("message").unwrap_or(&event.data).clone()) {
                                            messages.lock().unwrap().insert(message.id,message);
                                        }
                                    } else if event.kind=="message.deleted" {
                                        if let Some(id)=event.data["message_id"].as_str().and_then(|s|Uuid::parse_str(s).ok()) {messages.lock().unwrap().remove(&id);}
                                    }
                                    }
                                    if socket.send(axum::extract::ws::Message::Text(serde_json::to_string(&event).unwrap().into())).await.is_err(){break;}},
                                Some(Wire::Close)|None=>{let _=socket.close().await;break;}
                            },
                            frame=socket.next()=>match frame {
                                Some(Ok(axum::extract::ws::Message::Text(text)))=>{
                                    let body:Value=serde_json::from_str(&text).unwrap();
                                    if body["op"]=="ack" {acks.lock().unwrap().push(body["sequence"].as_u64().unwrap());}
                                },
                                Some(Ok(axum::extract::ws::Message::Close(_)))|None|Some(Err(_))=>break,
                                _=>{}
                            }
                        }}
                    }) }
                }))
                .route("/api/v1/direct-conversations",get(move || {
                    let items:Vec<_>=conversation_scopes.lock().unwrap().iter().map(|scope|json!({"id":scope,"participants":[
                        {"id":Uuid::nil(),"username":"fixture","display_name":"Fixture"},
                        {"id":Uuid::from_u128(1),"username":"peer","display_name":"Peer"}],"last_activity_at":"2026-10-16T12:00:00Z"})).collect();
                    async move {Json(json!({"items":items}))}
                }))
                .route("/api/v1/friends/requests",get(||async {Json(json!({"items":[]}))}))
                .route("/api/v1/friends",get(||async {Json(json!({"items":[]}))}))
                .route("/api/v1/media/direct-calls",get(move || {
                    let items:Vec<_>=rest_calls.lock().unwrap().values().cloned().collect();async move {Json(json!({"items":items}))}
                }))
                .route("/api/v1/messages/{id}",get(move |Path(id):Path<Uuid>| {
                    let gate=mg.clone(); let count=mc.clone();
                    // Capture the response before the gate to simulate an old HTTP snapshot.
                    let response=canonical_get.lock().unwrap().get(&id).cloned();
                    async move {count.fetch_add(1,Ordering::SeqCst);gate.acquire().await.unwrap().forget();
                        match response {Some(message)=>Json(message).into_response(),None=>(axum::http::StatusCode::NOT_FOUND,Json(json!({"error":{"code":"not_found","message":"owned fixture"}}))).into_response()}
                    }
                }))
                .route("/api/v1/auth/login", post(|Json(body):Json<Value>| async move {
                    Json(json!({"access_token":if body["username"]=="other" {"owned-other-token"}else{"owned-stage-b-token"},"expires_in":900,"session":{}}))
                }))
                .route("/api/v1/users/me", get(|headers:axum::http::HeaderMap| async move {
                    let other=headers.get("authorization").is_some_and(|h|h=="Bearer owned-other-token");
                    Json(json!({"id":if other{Uuid::from_u128(2)}else{Uuid::nil()},"username":if other{"other"}else{"fixture"},"display_name":"Fixture"}))
                }))
                .route("/api/v1/uploads/prepare", post(move |Json(_body):Json<Value>| async move { Json(json!({"id":id,"upload_url":format!("http://{address}/storage"),"upload_method":"POST","upload_fields":{}})) }))
                .route("/storage", post(move |body:axum::body::Body| { let gate=ug.clone(); let count=uc.clone(); async move {
                    let mut stream=body.into_data_stream();
                    stream.next().await.unwrap().unwrap();
                    count.fetch_add(1, Ordering::SeqCst); gate.acquire().await.unwrap().forget();
                    while let Some(chunk)=stream.next().await {chunk.unwrap();}
                    "stored"
                }}))
                .route("/api/v1/uploads/{id}/complete", post(move |Json(_body):Json<Value>| { let gate=vg.clone(); let count=vc.clone(); let mode=mode.clone(); async move {
                    count.fetch_add(1, Ordering::SeqCst);
                    if mode.load(Ordering::SeqCst) {return Json(json!({"id":id,"state":"verifying","filename":"owned.bin"}));}
                    gate.acquire().await.unwrap().forget();
                    Json(json!({"id":id,"state":"ready","filename":"owned.bin","actual_size":32768}))
                }}))
                .route("/api/v1/uploads/{id}",get(move || {let count=poll_count.clone();let gate=poll_gate.clone();async move {
                    count.fetch_add(1,Ordering::SeqCst);gate.acquire().await.unwrap().forget();
                    Json(json!({"id":id,"state":"ready","filename":"owned.bin","actual_size":32768}))
                }}))
                .route("/api/v1/direct-conversations/{scope}/messages", post(move |Path(scope): Path<Uuid>, Json(body): Json<Value>| {
                    let sent=sent.clone(); let canonical=canonical_send.clone(); let uncertain=uncertain_send.clone(); async move {
                        sent.lock().unwrap().push((scope,body.clone()));
                        let nonce=body["client_nonce"].as_str().and_then(|n|Uuid::parse_str(n).ok());
                        let mut canonical=canonical.lock().unwrap();
                        let response=canonical.values().find(|m|m.client_nonce==nonce).cloned().unwrap_or_else(|| {
                            let mut response=message(scope,Uuid::new_v4(),body["content"].as_str().unwrap());response.client_nonce=nonce;response
                        });
                        canonical.insert(response.id,response.clone());
                        if uncertain.swap(false,Ordering::SeqCst) {(axum::http::StatusCode::INTERNAL_SERVER_ERROR,Json(json!({"error":{"code":"owned_uncertain","message":"response lost after commit"}}))).into_response()}
                        else {Json(response).into_response()}
                    }
                }).get(move |Path(scope):Path<Uuid>| {
                    let items:Vec<_>=canonical_history.lock().unwrap().values().filter(|m|m.direct_conversation_id==Some(scope)).cloned().collect();
                    async move {Json(json!({"items":items}))}
                }))
                .route("/api/v1/media/direct-calls/{scope}", post(move |Path(scope):Path<Uuid>, Json(body):Json<Value>| {
                    let called=called.clone(); async move { called.fetch_add(1,Ordering::SeqCst);
                        Json(json!({"conversation_id":scope,"call_id":body["call_id"],"caller_id":Uuid::nil(),"state":"ended","expires_at":"2099-01-01T00:00:00Z"}))
                    }
                }))
                .route("/api/v1/direct-conversations/{scope}/read-state", get(move |Path(scope):Path<Uuid>| { let gate=scheduled.lock().unwrap().get_mut(&scope).and_then(VecDeque::pop_front).unwrap_or_else(||rg.clone()); let count=rc.clone(); let unread=read_response.load(Ordering::SeqCst); let mode=read_error.load(Ordering::SeqCst); async move {
                    count.fetch_add(1,Ordering::SeqCst); gate.acquire().await.unwrap().forget();
                    if mode==1 {(axum::http::StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":{"code":"owned_unavailable","message":"fixture HTTP failure"}}))).into_response()}
                    else {Json(json!({"unread_count":unread,"last_read_message_id":null})).into_response()}
                }}));
            let listener=tokio::net::TcpListener::from_std(listener).unwrap();
            let server=tokio::spawn(async move { axum::serve(listener,app).await.unwrap(); });
            let user=hub.api.authenticate("fixture","owned-password",None).await.unwrap();
            *hub.user.lock().unwrap()=Some(user);
            hub.authenticated_epoch.store(hub.api.epoch(),Ordering::Release);
            server.abort_handle()
        });
        Self {
            hub,
            root,
            server,
            upload_gate,
            verify_gate,
            read_gate,
            delivery_gate,
            delivered_ids,
            uploads,
            verifying,
            reads,
            sends,
            calls,
            wire,
            connections,
            cursors,
            acks,
            canonical,
            message_gate,
            message_gets,
            uncertain,
            read_value,
            read_mode,
            verify_mode,
            polling,
            scopes,
            read_schedule,
        }
    }
    fn attachment(&self) -> Attachment {
        let path = self.root.path().join("owned.bin");
        if !path.exists() {
            std::fs::write(&path, vec![17u8; 32768]).unwrap();
        }
        Attachment {
            #[cfg(target_os = "android")]
            import_lease: None,
            path,
            name: "owned.bin".into(),
            bytes: 32768,
            mime: "application/octet-stream".into(),
        }
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.hub.shutdown();
        self.server.abort();
    }
}

fn distribution(mut samples: Vec<u128>) -> Value {
    samples.sort_unstable();
    let n = samples.len();
    json!({"n":n,"median_us":samples[n/2],"p95_us":samples[(n*95).div_ceil(100)-1],"max_us":samples[n-1]})
}
fn command_measurement(hub: &Hub) -> Value {
    json!({"enqueue_to_execution":distribution(hub.commands.get().unwrap().latencies()),
        "max_active":hub.command_peak.load(Ordering::Acquire),
        "lane_order":["control","interactive","transfer","snapshot"],
        "max_active_backlog_admitted":hub.commands.get().unwrap().stats()})
}
#[test]
fn stage_b_measure_controlled_latency() {
    let f = Fixture::new();
    let mut text = vec![];
    let mut calls = vec![];
    let mut events = vec![];
    let mut event_apply = vec![];
    let mut adapter = ChatAdapter::new(f.hub.clone());
    for sample in 0..20 {
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        adapter
            .send(&a.to_string(), "transfer", Some(f.attachment()))
            .unwrap();
        f.hub.runtime.block_on(async {
            until(|| f.uploads.load(Ordering::SeqCst) > sample).await;
            let release = f.upload_gate.clone();
            let verify = f.verify_gate.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(80)).await;
                release.add_permits(1);
                verify.add_permits(1);
            });
            let start = Instant::now();
            adapter.send(&b.to_string(), "text", None).unwrap();
            let id = Uuid::new_v4();
            *f.hub.allowed_call.lock().unwrap() = Some(id);
            f.hub
                .queue(Command::Call {
                    conversation: b,
                    call_id: id,
                    action: "accept",
                })
                .unwrap();
            until(|| f.sends.lock().unwrap().iter().any(|(scope, _)| *scope == b)).await;
            text.push(start.elapsed().as_micros());
            until(|| f.calls.load(Ordering::SeqCst) > sample).await;
            calls.push(start.elapsed().as_micros());
            until(|| !f.hub.pending_work()).await;
            assert_eq!(
                f.sends.lock().unwrap().len(),
                (sample + 1) * 2,
                "every transfer and text must commit before the next measurement"
            );
            let scope = Uuid::new_v4();
            let epoch = f.hub.api.epoch();
            let release = f.read_gate.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(80)).await;
                release.add_permits(128);
            });
            let start = Instant::now();
            for _ in 0..128 {
                let event_start = Instant::now();
                f.hub
                    .remote_event(
                        epoch,
                        &envelope(
                            "message.created",
                            serde_json::to_value(message(scope, Uuid::new_v4(), "burst")).unwrap(),
                        ),
                    )
                    .await
                    .unwrap();
                event_apply.push(event_start.elapsed().as_micros());
            }
            f.hub
                .remote_event(
                    epoch,
                    &envelope(
                        "presence.changed",
                        json!({"user_id":Uuid::new_v4(),"status":"online"}),
                    ),
                )
                .await
                .unwrap();
            events.push(start.elapsed().as_micros());
            // Await background work too after Stage B, then drain unused gate permits.
            tokio::time::sleep(Duration::from_millis(110)).await;
            // Do not drain permits still needed by the previous sample's reconciliation.
            until(|| !f.hub.pending_work() && f.hub.delivery_queue.lock().unwrap().is_empty()).await;
            while let Ok(permit) = f.read_gate.try_acquire() {
                permit.forget();
            }
            f.hub.events.lock().unwrap().clear();
        });
    }
    println!(
        "STAGE_B_MEASUREMENT {}",
        json!({"fixture":"20 samples, 80 ms controlled stalls, loopback HTTP; not native app performance",
        "text_enqueue_to_http":distribution(text),"accept_enqueue_to_http":distribution(calls),"burst_128_then_presence":distribution(events),"event_handler_apply":distribution(event_apply),
        "read_state_gets":f.reads.load(Ordering::SeqCst), "commands":command_measurement(&f.hub)})
    );
}

#[test]
fn stage_b_blocked_upload_does_not_block_text_or_accept_call() {
    let f = Fixture::new();
    let a = Uuid::new_v4();
    let b = Uuid::new_v4();
    let mut adapter = ChatAdapter::new(f.hub.clone());
    adapter
        .send(&a.to_string(), "attachment", Some(f.attachment()))
        .unwrap();
    f.hub.runtime.block_on(async {
        until(|| f.uploads.load(Ordering::SeqCst) == 1).await;
        adapter.send(&b.to_string(), "interactive", None).unwrap();
        let call = Uuid::new_v4();
        *f.hub.allowed_call.lock().unwrap() = Some(call);
        f.hub
            .queue(Command::Call {
                conversation: b,
                call_id: call,
                action: "accept",
            })
            .unwrap();
        let responsive = tokio::time::timeout(Duration::from_millis(300), async {
            until(|| f.calls.load(Ordering::SeqCst) == 1 && f.sends.lock().unwrap().len() == 1)
                .await;
        })
        .await
        .is_ok();
        f.upload_gate.add_permits(1);
        f.verify_gate.add_permits(1);
        until(|| !f.hub.pending_work()).await;
        assert!(
            responsive,
            "OC-03: blocked transfer prevented text/call execution"
        );
    });
}

#[test]
fn stage_b_blocked_read_state_does_not_block_call_event() {
    let f = Fixture::new();
    let scope = Uuid::new_v4();
    let epoch = f.hub.api.epoch();
    f.hub.runtime.block_on(async {
        let hub=f.hub.clone(); let event=envelope("message.created",serde_json::to_value(message(scope,Uuid::new_v4(),"new")).unwrap());
        let pump=tokio::spawn(async move {
            hub.remote_event(epoch,&event).await.unwrap();
            hub.remote_event(epoch,&envelope("call.state_changed",json!({"conversation_id":scope,"call_id":Uuid::new_v4(),"caller_id":Uuid::new_v4(),"state":"ringing","expires_at":"2099-01-01T00:00:00Z"}))).await.unwrap();
        });
        until(||f.reads.load(Ordering::SeqCst)==1).await;
        let responsive=tokio::time::timeout(Duration::from_millis(300),async {until(||f.hub.call.lock().unwrap().is_some()).await;}).await.is_ok();
        f.read_gate.add_permits(4); pump.await.unwrap();
        assert!(responsive,"OC-12: blocked unread REST prevented call event application");
    });
}

#[test]
fn stage_b_verifying_cancel_retry_and_same_conversation_order() {
    let f = Fixture::new();
    let a = Uuid::new_v4();
    let b = Uuid::new_v4();
    f.verify_mode.store(true, Ordering::SeqCst);
    f.upload_gate.add_permits(1);
    let mut adapter = ChatAdapter::new(f.hub.clone());
    let file = f.attachment();
    adapter
        .send(&a.to_string(), "first", Some(file.clone()))
        .unwrap();
    let nonce = f.hub.pending.lock().unwrap()[&a].nonce;
    f.hub.runtime.block_on(async {
        until(|| f.polling.load(Ordering::SeqCst) == 1).await;
        assert_eq!(f.verifying.load(Ordering::SeqCst), 1);
        assert!(adapter.send(&a.to_string(), "second", None).is_err());
        adapter.send(&b.to_string(), "other", None).unwrap();
        let call = Uuid::new_v4();
        *f.hub.allowed_call.lock().unwrap() = Some(call);
        f.hub
            .queue(Command::Call {
                conversation: b,
                call_id: call,
                action: "accept",
            })
            .unwrap();
        until(|| f.calls.load(Ordering::SeqCst) == 1 && f.sends.lock().unwrap().len() == 1).await;
        assert!(adapter.is_sending(&a.to_string()));
        adapter.cancel_send(&a.to_string()).unwrap();
        until(|| !adapter.is_sending(&a.to_string())).await;
        assert_eq!(f.hub.pending.lock().unwrap()[&a].nonce, nonce);
        f.verify_mode.store(false, Ordering::SeqCst);
        f.verify_gate.add_permits(3);
        adapter.send(&a.to_string(), "first", Some(file)).unwrap();
        until(|| !f.hub.pending_work()).await;
        // Stored bytes were reused only within the originating account/attempt.
        assert_eq!(f.uploads.load(Ordering::SeqCst), 1);
        adapter.send(&a.to_string(), "second", None).unwrap();
        until(|| !f.hub.pending_work()).await;
        let sends = f.sends.lock().unwrap();
        let same: Vec<_> = sends.iter().filter(|(scope, _)| *scope == a).collect();
        assert_eq!(same.len(), 2);
        assert_eq!(same[0].1["content"], "first");
        assert_eq!(same[1].1["content"], "second");
        assert_eq!(same[0].1["client_nonce"], nonce.to_string());
    });
}

#[test]
fn stage_b_uncertain_commit_retries_identical_nonce_without_duplicate() {
    let f = Fixture::new();
    let a = Uuid::new_v4();
    let mut adapter = ChatAdapter::new(f.hub.clone());
    f.uncertain.store(true, Ordering::SeqCst);
    adapter.send(&a.to_string(), "once", None).unwrap();
    f.hub.runtime.block_on(async {
        until(|| !adapter.is_sending(&a.to_string())).await;
        let nonce = f.hub.pending.lock().unwrap()[&a].nonce;
        assert!(adapter.send(&a.to_string(), "different", None).is_err());
        adapter.send(&a.to_string(), "once", None).unwrap();
        until(|| !f.hub.pending_work()).await;
        assert_eq!(f.canonical.lock().unwrap().len(), 1);
        let attempts = f.sends.lock().unwrap();
        assert_eq!(attempts.len(), 2);
        assert!(attempts
            .iter()
            .all(|(_, body)| body["client_nonce"] == nonce.to_string()));
        assert_eq!(f.hub.remote_messages.lock().unwrap().len(), 1);
    });
}

#[test]
fn stage_b_bounded_overload_preserves_control_and_drains_without_starvation() {
    let f = Fixture::new();
    let mut adapter = ChatAdapter::new(f.hub.clone());
    let mut accepted = vec![];
    let mut rejected = 0;
    for _ in 0..1000 {
        let scope = Uuid::new_v4();
        match adapter.send(&scope.to_string(), "load", Some(f.attachment())) {
            Ok(()) => accepted.push(scope),
            Err(error) => {
                assert!(error.contains("queue"));
                rejected += 1;
            }
        }
    }
    assert_eq!(accepted.len(), 16);
    assert_eq!(rejected, 984);
    assert_eq!(
        f.hub.pending.lock().unwrap().len(),
        16,
        "rejected admission must not leak pending sends"
    );
    f.hub.runtime.block_on(async {
        until(||f.uploads.load(Ordering::SeqCst)==2).await;
        let scope=Uuid::new_v4(); let call=Uuid::new_v4();*f.hub.allowed_call.lock().unwrap()=Some(call);
        f.hub.queue(Command::Call{conversation:scope,call_id:call,action:"accept"}).unwrap();
        adapter.send(&scope.to_string(),"text during overload",None).unwrap();
        until(||f.calls.load(Ordering::SeqCst)==1 && f.sends.lock().unwrap().len()==1).await;
        f.upload_gate.add_permits(16); f.verify_gate.add_permits(16);
        until(||!f.hub.pending_work()).await;
        let failures:Vec<_>=f.hub.events.lock().unwrap().iter().filter_map(|(_,e)|match e {ChatEvent::SendFailed{error,..}=>Some(error.clone()),_=>None}).collect();
        assert_eq!(f.sends.lock().unwrap().len(),17,"uploads={}, failures={failures:?}",f.uploads.load(Ordering::SeqCst));
        let stats=f.hub.commands.get().unwrap().stats();
        assert!(stats[0].0<=2 && stats[1].0<=4 && stats[2].0<=2 && stats[3].0<=1);
        assert_eq!(stats[2].2,16);assert!(stats[2].1<=16);
        println!("STAGE_B_OVERLOAD {}",json!({"submitted":1000,"accepted":16,"rejected":rejected,
            "lane_order":["control","interactive","transfer","snapshot"],"lane_max_active_backlog_admitted":stats}));
    });
}

#[test]
fn stage_b_logout_cancels_active_queued_and_rest_before_other_account() {
    let f = Fixture::new();
    let scope = Uuid::new_v4();
    let mut adapter = ChatAdapter::new(f.hub.clone());
    adapter
        .send(&scope.to_string(), "old upload", Some(f.attachment()))
        .unwrap();
    let old = f.hub.pending.lock().unwrap()[&scope].clone();
    f.hub.runtime.block_on(async {
        until(|| f.uploads.load(Ordering::SeqCst) == 1).await;
        f.hub
            .remote_event(
                f.hub.api.epoch(),
                &envelope(
                    "message.created",
                    serde_json::to_value(message(scope, Uuid::new_v4(), "old realtime")).unwrap(),
                ),
            )
            .await
            .unwrap();
        until(|| f.reads.load(Ordering::SeqCst) == 1).await;
    });
    let epoch = f.hub.api.epoch();
    AuthAdapter(f.hub.clone()).logout().unwrap();
    assert!(f.hub.current_user().is_none());
    assert!(old.cancel.is_cancelled());
    assert!(f.hub.api.epoch() > epoch);
    f.hub.runtime.block_on(async {
        let user = f
            .hub
            .api
            .authenticate("other", "owned-password", None)
            .await
            .unwrap();
        assert_eq!(user.id, Uuid::from_u128(2));
        *f.hub.user.lock().unwrap() = Some(user);
        f.hub
            .authenticated_epoch
            .store(f.hub.api.epoch(), Ordering::Release);
        f.upload_gate.add_permits(8);
        f.verify_gate.add_permits(8);
        f.read_gate.add_permits(8);
        until(|| !f.hub.pending_work()).await;
        assert!(f.hub.pending.lock().unwrap().is_empty());
        assert!(f.hub.remote_messages.lock().unwrap().is_empty());
        assert!(f.hub.files.lock().unwrap().is_empty());
        assert!(f.hub.reconciliation.lock().unwrap().unread.is_empty());
        let path = f.attachment().path;
        let error = f
            .hub
            .api
            .resume_upload(
                UploadFile {
                    path: &path,
                    content_type: "application/octet-stream",
                    purpose: "attachment",
                    scope: Some(models::Scope::Conversation(scope)),
                },
                &mut *old.upload.lock().await,
                CancellationToken::new(),
                Arc::new(|_, _| {}),
            )
            .await
            .err()
            .unwrap();
        assert_eq!(error.code, "upload_session");
        assert!(adapter
            .send(&scope.to_string(), "stale UI command", None)
            .is_err());
        let mut adapter = ChatAdapter::new(f.hub.clone());
        adapter
            .send(&scope.to_string(), "new account", None)
            .unwrap();
        until(|| !f.hub.pending_work()).await;
        let sent = f.sends.lock().unwrap();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].1["content"], "new account");
        assert_ne!(sent[0].1["client_nonce"], old.nonce.to_string());
        assert_eq!(sent[0].1["attachment_ids"], json!([]));
    });
}

#[test]
fn stage_b_websocket_burst_replay_gap_and_ack_wait_for_canonical_state() {
    let f = Fixture::new();
    let scope = Uuid::new_v4();
    let peer = Uuid::new_v4();
    f.hub.authenticated(f.hub.current_user().unwrap());
    f.hub.runtime.block_on(async {
        until(||f.connections.load(Ordering::SeqCst)==1 && !f.hub.refresh_pending.load(Ordering::Acquire)).await;
        f.hub.peers.lock().unwrap().insert(scope,peer);
        f.delivery_gate.try_acquire().unwrap().forget();
        let mut burst=vec![];
        for sequence in 1..=128 {
            let remote=message(scope,Uuid::new_v4(),"burst");f.canonical.lock().unwrap().insert(remote.id,remote.clone());
            let mut event=envelope("message.created",serde_json::to_value(remote).unwrap());event.sequence=sequence;burst.push(event.clone());
            f.wire.send(Wire::Event(event)).await.unwrap();
        }
        let call=Uuid::new_v4();let mut event=envelope("call.state_changed",json!({"conversation_id":scope,"call_id":call,"caller_id":peer,"state":"ringing","expires_at":"2099-01-01T00:00:00Z"}));event.sequence=129;
        f.wire.send(Wire::Event(event)).await.unwrap();
        until(||f.reads.load(Ordering::SeqCst)>=1 && f.hub.call.lock().unwrap().is_some()).await;
        assert_eq!(f.hub.remote_messages.lock().unwrap().len(),128);
        until(|| !f.delivered_ids.lock().unwrap().is_empty()).await;
        assert_eq!(f.delivered_ids.lock().unwrap().len(), 1);
        let latest = *f.canonical.lock().unwrap().keys().max().unwrap();
        f.delivery_gate.add_permits(1);
        until(|| f.hub.delivery_queue.lock().unwrap().is_empty()).await;
        assert_eq!(f.delivered_ids.lock().unwrap().last(), Some(&latest));
        assert!(f.delivered_ids.lock().unwrap().len() <= 2);
        assert!(f.acks.lock().unwrap().is_empty(),"delivery to a channel is not an application ACK");
        let edited=burst[0].data["id"].as_str().unwrap().parse::<Uuid>().unwrap();
        let deleted=burst[1].data["id"].as_str().unwrap().parse::<Uuid>().unwrap();
        let mut canonical=f.canonical.lock().unwrap()[&edited].clone();canonical.content=Some("edited".into());canonical.updated_at=Some("2026-10-16T12:01:00Z".parse().unwrap());
        f.canonical.lock().unwrap().insert(edited,canonical);
        let mut edit=envelope("message.updated",json!({"message_id":edited}));edit.sequence=130;
        f.wire.send(Wire::Event(edit)).await.unwrap();
        until(||f.message_gets.load(Ordering::SeqCst)==1).await;
        let mut delete=envelope("message.deleted",json!({"message_id":deleted,"direct_conversation_id":scope}));delete.sequence=131;
        f.canonical.lock().unwrap().remove(&deleted);f.wire.send(Wire::Event(delete)).await.unwrap();
        let mut presence=envelope("presence.changed",json!({"user_id":peer,"status":"online"}));presence.sequence=132;
        f.wire.send(Wire::Event(presence)).await.unwrap();
        until(||!f.hub.remote_messages.lock().unwrap().contains_key(&deleted) && f.hub.presence.lock().unwrap().contains_key(&peer)).await;
        assert!(f.acks.lock().unwrap().is_empty());
        f.message_gate.add_permits(1);f.read_gate.add_permits(8);
        until(||f.acks.lock().unwrap().last()==Some(&132)).await;
        {
        let actual=f.hub.remote_messages.lock().unwrap();let expected=f.canonical.lock().unwrap();
        assert_eq!(actual.len(),expected.len());
        for (id,message) in expected.iter(){assert_eq!(serde_json::to_value(&actual[id]).unwrap(),serde_json::to_value(message).unwrap());}
        }
        assert_eq!(f.hub.reconciliation.lock().unwrap().unread[&scope],128);
        assert!(f.reads.load(Ordering::SeqCst)<=2,"burst must coalesce instead of making a GET per event");
        // Disconnect/reconnect uses the applied cursor; old event IDs/sequence are deduplicated.
        f.wire.send(Wire::Close).await.unwrap();until(||f.connections.load(Ordering::SeqCst)>=2).await;
        assert_eq!(f.cursors.lock().unwrap().last(),Some(&132));
        let before=f.hub.revisions.lock().unwrap().revision;
        f.wire.send(Wire::Event(burst[0].clone())).await.unwrap();
        let mut barrier=envelope("presence.changed",json!({"user_id":peer,"status":"dnd"}));barrier.sequence=133;
        f.wire.send(Wire::Event(barrier)).await.unwrap();until(||f.acks.lock().unwrap().last()==Some(&133)).await;
        assert_eq!(f.hub.revisions.lock().unwrap().revision,before);
        // Missing 134 must reconnect from 133, never ACK the gap's 135.
        let mut gap=envelope("presence.changed",json!({"user_id":peer,"status":"idle"}));gap.sequence=135;
        f.wire.send(Wire::Event(gap)).await.unwrap();until(||f.connections.load(Ordering::SeqCst)>=3).await;
        assert_eq!(f.cursors.lock().unwrap().last(),Some(&133));assert_eq!(f.acks.lock().unwrap().last(),Some(&133));
        let mut missing=envelope("presence.changed",json!({"user_id":peer,"status":"idle"}));missing.sequence=134;
        f.wire.send(Wire::Event(missing)).await.unwrap();until(||f.acks.lock().unwrap().last()==Some(&134)).await;
    });
}

#[test]
fn stage_b_stale_message_response_cannot_reverse_newer_edit_or_delete() {
    let f = Fixture::new();
    let scope = Uuid::new_v4();
    let id = Uuid::new_v4();
    let epoch = f.hub.api.epoch();
    let old = message(scope, id, "old");
    f.canonical.lock().unwrap().insert(id, old.clone());
    f.hub.upsert_message(epoch, old.clone()).unwrap();
    f.hub.runtime.block_on(async {
        f.hub
            .remote_event(
                epoch,
                &envelope("message.updated", json!({"message_id":id})),
            )
            .await
            .unwrap();
        until(|| f.message_gets.load(Ordering::SeqCst) == 1).await;
        let mut newer = old;
        newer.content = Some("newer".into());
        newer.updated_at = Some("2026-10-16T12:02:00Z".parse().unwrap());
        f.hub
            .remote_event(
                epoch,
                &envelope("message.updated", serde_json::to_value(&newer).unwrap()),
            )
            .await
            .unwrap();
        f.message_gate.add_permits(1);
        until(|| !f.hub.pending_work()).await;
        assert_eq!(
            f.hub.remote_messages.lock().unwrap()[&id]
                .content
                .as_deref(),
            Some("newer")
        );
        f.hub
            .remote_event(
                epoch,
                &envelope("message.updated", json!({"message_id":id})),
            )
            .await
            .unwrap();
        until(|| f.message_gets.load(Ordering::SeqCst) == 2).await;
        f.hub
            .remote_event(
                epoch,
                &envelope(
                    "message.deleted",
                    json!({"message_id":id,"direct_conversation_id":scope}),
                ),
            )
            .await
            .unwrap();
        f.message_gate.add_permits(1);
        f.read_gate.add_permits(8);
        until(|| !f.hub.pending_work()).await;
        assert!(!f.hub.remote_messages.lock().unwrap().contains_key(&id));
    });
}

#[test]
fn stage_b_reverse_http_completion_preserves_newer_unread_after_snapshot() {
    let f = Fixture::new();
    let scope = Uuid::new_v4();
    let epoch = f.hub.api.epoch();
    f.scopes.lock().unwrap().push(scope);
    let old = Arc::new(Semaphore::new(0));
    let new = Arc::new(Semaphore::new(0));
    f.read_schedule
        .lock()
        .unwrap()
        .insert(scope, VecDeque::from([old.clone(), new.clone()]));
    f.read_value.store(8, Ordering::SeqCst);
    f.hub.runtime.block_on(async {
        let hub = f.hub.clone();
        let snapshot = tokio::spawn(async move {
            hub.snapshot(epoch).await.unwrap();
        });
        until(|| f.reads.load(Ordering::SeqCst) == 1).await;
        f.read_value.store(0, Ordering::SeqCst);
        f.hub
            .request_reconciliation(epoch, ReconcileKey::Unread(scope), None, 0)
            .unwrap();
        until(|| f.reads.load(Ordering::SeqCst) == 2).await;
        new.add_permits(1);
        until(|| f.hub.reconciliation.lock().unwrap().unread.get(&scope) == Some(&0)).await;
        old.add_permits(1);
        snapshot.await.unwrap();
        let events = f.hub.events.lock().unwrap();
        let contact = events
            .iter()
            .find_map(|(_, event)| match event {
                ChatEvent::Snapshot { contacts, .. } => contacts.first(),
                _ => None,
            })
            .unwrap();
        assert_eq!(
            contact.unread, 0,
            "late snapshot must use newer canonical unread"
        );
        assert_eq!(f.hub.reconciliation.lock().unwrap().unread[&scope], 0);
    });
}

#[test]
fn stage_b_http_errors_stop_after_three_attempts_and_new_event_recovers_ack() {
    let f = Fixture::new();
    let scope = Uuid::new_v4();
    f.hub.authenticated(f.hub.current_user().unwrap());
    f.read_mode.store(1, Ordering::SeqCst);
    f.read_gate.add_permits(3);
    f.hub.runtime.block_on(async {
        until(|| {
            f.connections.load(Ordering::SeqCst) == 1
                && !f.hub.refresh_pending.load(Ordering::Acquire)
        })
        .await;
        let mut event = envelope(
            "read_state.updated",
            json!({"user_id":Uuid::nil(),"scope":format!("d:{scope}")}),
        );
        event.sequence = 1;
        f.wire.send(Wire::Event(event)).await.unwrap();
        until(|| f.reads.load(Ordering::SeqCst) == 3 && !f.hub.pending_work()).await;
        assert!(f.acks.lock().unwrap().is_empty());
        assert!(f
            .hub
            .events
            .lock()
            .unwrap()
            .iter()
            .any(|(_, e)| matches!(e, ChatEvent::Failure(_))));
        // An explicit later dirty intent starts a fresh finite budget.
        f.read_mode.store(0, Ordering::SeqCst);
        f.read_value.store(3, Ordering::SeqCst);
        f.read_gate.add_permits(1);
        let mut event = envelope(
            "read_state.updated",
            json!({"user_id":Uuid::nil(),"scope":format!("d:{scope}")}),
        );
        event.sequence = 2;
        f.wire.send(Wire::Event(event)).await.unwrap();
        until(|| f.acks.lock().unwrap().last() == Some(&2)).await;
        assert_eq!(f.reads.load(Ordering::SeqCst), 4);
        assert_eq!(f.hub.reconciliation.lock().unwrap().unread[&scope], 3);
    });
}

#[test]
fn stage_b_timeout_then_account_switch_drops_pending_rest_and_old_ws() {
    let f = Fixture::new();
    let scope = Uuid::new_v4();
    f.hub.authenticated(f.hub.current_user().unwrap());
    f.hub.runtime.block_on(async {
        until(|| {
            f.connections.load(Ordering::SeqCst) == 1
                && !f.hub.refresh_pending.load(Ordering::Acquire)
        })
        .await;
        let mut event = envelope(
            "read_state.updated",
            json!({"user_id":Uuid::nil(),"scope":format!("d:{scope}")}),
        );
        event.sequence = 1;
        f.wire.send(Wire::Event(event)).await.unwrap();
        tokio::time::timeout(Duration::from_secs(12), async {
            while f.reads.load(Ordering::SeqCst) < 2 {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("ten-second timeout must release the worker and start bounded retry");
        assert!(f.acks.lock().unwrap().is_empty());
    });
    let old_epoch = f.hub.api.epoch();
    AuthAdapter(f.hub.clone()).logout().unwrap();
    f.hub.runtime.block_on(async {
        let other = f
            .hub
            .api
            .authenticate("other", "owned-password", None)
            .await
            .unwrap();
        f.hub.authenticated(other);
        f.hub.require_snapshot(old_epoch, Some(999));
        f.hub.request_snapshot_for_event(old_epoch, 999);
        f.hub.finish_remote_event(old_epoch, 999);
        f.hub.snapshot_completed(old_epoch);
        f.read_gate.add_permits(8);
        until(|| f.connections.load(Ordering::SeqCst) >= 2 && !f.hub.pending_work()).await;
        assert_eq!(f.hub.current_user().unwrap().id, Uuid::from_u128(2));
        assert!(f.hub.reconciliation.lock().unwrap().unread.is_empty());
        assert!(f.hub.remote_messages.lock().unwrap().is_empty());
        assert_eq!(f.cursors.lock().unwrap().last(), Some(&0));
        assert!(f.acks.lock().unwrap().is_empty());
    });
}

#[test]
fn stage_b_disconnect_before_reconciliation_replays_uncommitted_sequence() {
    let f = Fixture::new();
    let scope = Uuid::new_v4();
    f.hub.authenticated(f.hub.current_user().unwrap());
    f.hub.runtime.block_on(async {
        until(|| {
            f.connections.load(Ordering::SeqCst) == 1
                && !f.hub.refresh_pending.load(Ordering::Acquire)
        })
        .await;
        let mut event = envelope(
            "message.created",
            serde_json::to_value(message(scope, Uuid::new_v4(), "uncommitted")).unwrap(),
        );
        event.sequence = 1;
        f.wire.send(Wire::Event(event.clone())).await.unwrap();
        until(|| f.reads.load(Ordering::SeqCst) == 1).await;
        f.wire.send(Wire::Close).await.unwrap();
        until(|| f.connections.load(Ordering::SeqCst) >= 2).await;
        assert_eq!(f.cursors.lock().unwrap().last(), Some(&0));
        assert!(f.acks.lock().unwrap().is_empty());
        f.wire.send(Wire::Event(event)).await.unwrap();
        f.read_gate.add_permits(4);
        until(|| f.acks.lock().unwrap().last() == Some(&1)).await;
        assert_eq!(f.hub.remote_messages.lock().unwrap().len(), 1);
        assert_eq!(f.reads.load(Ordering::SeqCst), 1);
    });
}

#[test]
fn stage_b_reconciliation_workers_are_bounded_and_do_not_consume_call_http_slots() {
    let f = Fixture::new();
    let epoch = f.hub.api.epoch();
    let scopes: Vec<_> = (0..8).map(|_| Uuid::new_v4()).collect();
    f.hub.runtime.block_on(async {
        for scope in &scopes {
            f.hub
                .request_reconciliation(epoch, ReconcileKey::Unread(*scope), None, 0)
                .unwrap();
        }
        until(|| f.reads.load(Ordering::SeqCst) == 4).await;
        let call = Uuid::new_v4();
        *f.hub.allowed_call.lock().unwrap() = Some(call);
        f.hub
            .queue(Command::Call {
                conversation: scopes[0],
                call_id: call,
                action: "accept",
            })
            .unwrap();
        until(|| f.calls.load(Ordering::SeqCst) == 1).await;
        assert_eq!(f.reads.load(Ordering::SeqCst), 4);
        f.read_gate.add_permits(8);
        until(|| !f.hub.pending_work()).await;
        let state = f.hub.reconciliation.lock().unwrap();
        assert_eq!(state.unread.len(), 8);
        assert_eq!(state.max_active, 4);
        assert_eq!(state.max_pending, 8);
        println!(
            "STAGE_B_RECONCILIATION {}",
            json!({"max_active":state.max_active,"max_pending":state.max_pending})
        );
    });
}

#[test]
fn stage_b_server_resync_baseline_is_acked_only_after_snapshot_and_accepts_next_sequence() {
    let f = Fixture::new();
    let scope = Uuid::new_v4();
    f.hub.authenticated(f.hub.current_user().unwrap());
    f.hub.runtime.block_on(async {
        until(||f.connections.load(Ordering::SeqCst)==1 && !f.hub.refresh_pending.load(Ordering::Acquire)).await;
        f.scopes.lock().unwrap().push(scope);
        let remote=message(scope,Uuid::new_v4(),"canonical after gap");f.canonical.lock().unwrap().insert(remote.id,remote.clone());
        f.wire.send(Wire::Event(envelope("connection.resync_required",json!({"current_sequence":200})))).await.unwrap();
        until(||f.reads.load(Ordering::SeqCst)>=1 && f.connections.load(Ordering::SeqCst)>=2).await;
        assert!(f.acks.lock().unwrap().is_empty());
        let peer=Uuid::new_v4();
        f.wire.send(Wire::Event(envelope("call.state_changed",json!({"conversation_id":scope,"call_id":Uuid::new_v4(),"caller_id":peer,"state":"ringing","expires_at":"2099-01-01T00:00:00Z"})))).await.unwrap();
        until(||f.hub.call.lock().unwrap().is_some()).await;
        assert!(f.acks.lock().unwrap().is_empty());f.read_gate.add_permits(8);
        until(||f.acks.lock().unwrap().last()==Some(&200)).await;
        assert!(f.hub.remote_messages.lock().unwrap().contains_key(&remote.id));
        let connections=f.connections.load(Ordering::SeqCst);
        let mut event=envelope("presence.changed",json!({"user_id":peer,"status":"online"}));event.sequence=201;
        f.wire.send(Wire::Event(event)).await.unwrap();until(||f.acks.lock().unwrap().last()==Some(&201)).await;
        assert_eq!(f.connections.load(Ordering::SeqCst),connections);
    });
}

async fn checkpoint(f: &Fixture, name: &str, mut ready: impl FnMut() -> bool) {
    if tokio::time::timeout(Duration::from_secs(5), async {
        while !ready() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .is_err()
    {
        panic!(
            "checkpoint {name}: reads={}, refresh_pending={}, refresh_revision={}, acks={:?}",
            f.reads.load(Ordering::SeqCst),
            f.hub.refresh_pending.load(Ordering::Acquire),
            f.hub.refresh_revision.load(Ordering::Acquire),
            f.acks.lock().unwrap()
        );
    }
}

#[test]
fn stage_b_snapshot_ack_waits_for_newer_dirty_unread() {
    snapshot_ack_scenario(0);
}

#[test]
fn stage_b_snapshot_ack_with_runtime_load() {
    snapshot_ack_scenario(1);
}

#[test]
fn stage_b_snapshot_ack_with_overlapping_refresh() {
    snapshot_ack_scenario(2);
}

fn snapshot_ack_scenario(mode: u8) {
    let f = Fixture::new();
    let mut load = Vec::new();
    if mode == 1 {
        for _ in 0..24 {
            load.push(f.hub.runtime.spawn(async {
                for _ in 0..4096 {
                    tokio::task::yield_now().await;
                }
            }));
        }
    }
    let scope = Uuid::new_v4();
    f.hub.authenticated(f.hub.current_user().unwrap());
    f.hub.runtime.block_on(async {
        // Observe a marker through the same ordered pump as connection.ready.
        // The server connection counter precedes the client's connected refresh.
        let marker = Uuid::new_v4();
        f.wire
            .send(Wire::Event(envelope(
                "presence.changed",
                json!({"user_id":marker,"status":"online"}),
            )))
            .await
            .unwrap();
        checkpoint(&f, "connected marker applied", || {
            f.hub.presence.lock().unwrap().contains_key(&marker)
        })
        .await;
        checkpoint(&f, "bootstrap refresh drained", || {
            !f.hub.refresh_pending.load(Ordering::Acquire) && !f.hub.pending_work()
        })
        .await;
        assert_eq!(f.reads.load(Ordering::SeqCst), 0);
        let bootstrap_revision = f.hub.refresh_revision.load(Ordering::Acquire);
        f.scopes.lock().unwrap().push(scope);
        let old = Arc::new(Semaphore::new(0));
        let new = Arc::new(Semaphore::new(0));
        let latest_snapshot = Arc::new(Semaphore::new(0));
        let latest_unread = Arc::new(Semaphore::new(0));
        let mut schedule = VecDeque::from([old.clone(), new.clone()]);
        if mode == 2 {
            schedule.extend([latest_snapshot.clone(), latest_unread.clone()]);
        }
        f.read_schedule.lock().unwrap().insert(scope, schedule);
        let mut event = envelope("conversation.updated", json!({"id":scope}));
        event.sequence = 1;
        f.wire.send(Wire::Event(event)).await.unwrap();
        checkpoint(&f, "first read-state", || {
            f.reads.load(Ordering::SeqCst) == 1
        })
        .await;
        f.read_value.store(4, Ordering::SeqCst);
        let remote = message(scope, Uuid::new_v4(), "during snapshot");
        let message_id = remote.id;
        let mut event = envelope("message.created", serde_json::to_value(remote).unwrap());
        event.sequence = 2;
        f.wire.send(Wire::Event(event)).await.unwrap();
        checkpoint(&f, "second read-state", || {
            f.reads.load(Ordering::SeqCst) == 2
        })
        .await;
        assert_eq!(
            f.hub.refresh_revision.load(Ordering::Acquire),
            bootstrap_revision + 1
        );
        assert!(
            f.acks.lock().unwrap().is_empty(),
            "neither GET may be acknowledged while gated"
        );
        if mode == 2 {
            // A legitimate refresh during the snapshot forces another snapshot
            // and invalidates the in-flight unread ticket. Gate both extra GETs.
            f.hub.request_refresh(f.hub.api.epoch());
        }
        old.add_permits(1);
        if mode == 2 {
            checkpoint(&f, "replacement snapshot", || {
                f.reads.load(Ordering::SeqCst) == 3
            })
            .await;
            assert!(f.acks.lock().unwrap().is_empty());
            latest_snapshot.add_permits(1);
        }
        checkpoint(&f, "snapshot finished after old gate release", || {
            !f.hub.refresh_pending.load(Ordering::Acquire)
        })
        .await;
        assert!(
            f.acks.lock().unwrap().is_empty(),
            "snapshot ACK must wait for its newer dirty unread state"
        );
        new.add_permits(1);
        if mode == 2 {
            checkpoint(&f, "replacement unread", || {
                f.reads.load(Ordering::SeqCst) == 4
            })
            .await;
            assert!(f.acks.lock().unwrap().is_empty());
            latest_unread.add_permits(1);
        }
        checkpoint(&f, "ACK 2 after new gate release", || {
            f.acks.lock().unwrap().last() == Some(&2)
        })
        .await;
        assert_eq!(f.hub.reconciliation.lock().unwrap().unread[&scope], 4);
        assert!(f
            .hub
            .remote_messages
            .lock()
            .unwrap()
            .contains_key(&message_id));
        assert_eq!(
            f.reads.load(Ordering::SeqCst),
            if mode == 2 { 4 } else { 2 }
        );
        assert_eq!(
            f.hub.refresh_revision.load(Ordering::Acquire),
            bootstrap_revision + if mode == 2 { 3 } else { 1 }
        );
        for task in load {
            task.await.unwrap();
        }
    });
}
