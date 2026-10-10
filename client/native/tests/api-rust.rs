use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode},
    routing::{get, post},
};
use futures_util::SinkExt;
use orbitchat::network::{
    api::ApiClient,
    endpoints::Endpoints,
    vault::{MemoryVault, SecretStore},
};
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

#[derive(Clone, Default)]
struct Fixture {
    refreshes: Arc<AtomicUsize>,
    posts: Arc<AtomicUsize>,
    connections: Arc<AtomicUsize>,
    acknowledgements: Arc<AtomicUsize>,
    reject_refresh: Arc<std::sync::atomic::AtomicBool>,
    stall_refresh: Arc<std::sync::atomic::AtomicBool>,
    fail_refresh_once: Arc<std::sync::atomic::AtomicBool>,
}
async fn login() -> (HeaderMap, Json<Value>) {
    let mut headers = HeaderMap::new();
    headers.insert(
        "set-cookie",
        HeaderValue::from_static(
            "orbitchat_refresh=fixture; HttpOnly; Path=/api/v1/auth; SameSite=Strict",
        ),
    );
    (
        headers,
        Json(json!({"access_token":"fixture-old","session":{"expires_at":"2099-01-01T00:00:00Z"}})),
    )
}
async fn refresh(State(state): State<Fixture>, headers: HeaderMap) -> (StatusCode, Json<Value>) {
    assert_eq!(headers.get("origin").unwrap(), "orbitchat://app");
    assert!(
        headers.get("cookie").is_some(),
        "Refresh needs the scoped cookie"
    );
    state.refreshes.fetch_add(1, Ordering::SeqCst);
    if state.stall_refresh.load(Ordering::SeqCst) {
        std::future::pending::<()>().await;
    }
    if state.fail_refresh_once.swap(false, Ordering::SeqCst) {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"error":{"code":"unavailable"}})),
        );
    }
    if state.reject_refresh.load(Ordering::SeqCst) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({"error":{"code":"expired"}})),
        );
    }
    tokio::time::sleep(std::time::Duration::from_millis(40)).await;
    (
        StatusCode::OK,
        Json(json!({"access_token":"fixture-new","session":{"expires_at":"2099-01-01T00:00:00Z"}})),
    )
}
async fn me(headers: HeaderMap) -> Json<Value> {
    assert!(
        headers.get("cookie").is_none(),
        "Refresh cookie must not escape auth path"
    );
    Json(
        json!({"id":"00000000-0000-4000-8000-000000000001","username":"fixture","display_name":"Fixture","avatar_storage_id":null,"bio":null}),
    )
}
async fn secure(headers: HeaderMap) -> (StatusCode, Json<Value>) {
    if headers
        .get("authorization")
        .is_some_and(|header| header == "Bearer fixture-new")
    {
        (StatusCode::OK, Json(json!({"ok":true})))
    } else {
        (
            StatusCode::UNAUTHORIZED,
            Json(json!({"error":{"code":"expired"}})),
        )
    }
}
async fn mutation(State(state): State<Fixture>) -> (StatusCode, Json<Value>) {
    state.posts.fetch_add(1, Ordering::SeqCst);
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({"error":{"code":"expired"}})),
    )
}
async fn delayed() -> (HeaderMap, Json<Value>) {
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    login().await
}
async fn delayed_logout() -> (HeaderMap, Json<Value>) {
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    login().await
}
async fn fixture() -> (
    ApiClient,
    Fixture,
    Arc<MemoryVault>,
    tokio::task::JoinHandle<()>,
) {
    let state = Fixture::default();
    let app = Router::new()
        .route("/api/v1/auth/login", post(login))
        .route("/api/v1/auth/refresh", post(refresh))
        .route("/api/v1/users/me", get(me))
        .route("/api/v1/secure", get(secure))
        .route("/api/v1/mutation", post(mutation))
        .route("/api/v1/delayed", get(delayed))
        .route("/api/v1/auth/logout", post(delayed_logout))
        .route("/api/v1/realtime", get(websocket))
        .with_state(state.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let vault = Arc::new(MemoryVault::default());
    let client = ApiClient::new(
        Endpoints::new(&format!("http://{address}/api/v1/"), true).unwrap(),
        vault.clone(),
    )
    .unwrap();
    (client, state, vault, server)
}

async fn websocket(
    State(state): State<Fixture>,
    axum::extract::Query(query): axum::extract::Query<std::collections::HashMap<String, String>>,
    headers: HeaderMap,
    upgrade: axum::extract::WebSocketUpgrade,
) -> axum::response::Response {
    assert_eq!(headers.get("origin").unwrap(), "orbitchat://app");
    let protocol = headers
        .get("sec-websocket-protocol")
        .unwrap()
        .to_str()
        .unwrap();
    assert!(protocol.contains("orbitchat.token.fixture-"));
    let number = state.connections.fetch_add(1, Ordering::SeqCst);
    assert_eq!(
        query.get("after").map(String::as_str),
        Some(if number == 0 { "0" } else { "1" })
    );
    upgrade.protocols(["orbitchat.v1"]).on_upgrade(move|mut socket|async move {
        let envelope=|sequence,kind:&str,id:uuid::Uuid|json!({"version":1,"event_id":id,"type":kind,"sequence":sequence,"occurred_at":"2026-10-04T00:00:00Z","data":{}}).to_string();
        socket.send(axum::extract::ws::Message::Text(envelope(0,"connection.ready",uuid::Uuid::new_v4()).into())).await.unwrap();
        let sequence=if number==0{1}else{2};
        let message=envelope(sequence,"message.created",uuid::Uuid::new_v4());
        socket.send(axum::extract::ws::Message::Text(message.clone().into())).await.unwrap();
        socket.send(axum::extract::ws::Message::Text(message.into())).await.unwrap();
        while let Some(Ok(axum::extract::ws::Message::Text(value)))=socket.recv().await{
            let command:Value=serde_json::from_str(&value).unwrap();
            if command["op"]=="ack" {
                assert_eq!(command["sequence"],sequence);
                state.acknowledgements.fetch_add(1,Ordering::SeqCst);
                if number==0 {let _=socket.close().await;break}
            }
        }
    })
}

#[tokio::test]
async fn realtime_reconnect_replays_cursor_deduplicates_acks_and_cancels() {
    use orbitchat::network::realtime;
    let (client, state, _, server) = fixture().await;
    client
        .authenticate("fixture", "fixture", None)
        .await
        .unwrap();
    let epoch = client.epoch();
    let (events, mut receiver) = tokio::sync::mpsc::channel(16);
    let (_commands, incoming) = tokio::sync::mpsc::channel(16);
    let cancel = tokio_util::sync::CancellationToken::new();
    let worker = tokio::spawn(realtime::run(
        Arc::new(client),
        cancel.clone(),
        events,
        incoming,
    ));
    let mut received = Vec::new();
    tokio::time::timeout(std::time::Duration::from_secs(4), async {
        while received.len() < 2 {
            let event = receiver.recv().await.unwrap();
            assert_eq!(event.epoch(), epoch);
            if let realtime::Event::Envelope(_, event) = event
                && event.sequence > 0
            {
                received.push(event.sequence)
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(received, vec![1, 2]);
    cancel.cancel();
    tokio::time::timeout(std::time::Duration::from_secs(2), worker)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(state.connections.load(Ordering::SeqCst), 2);
    assert_eq!(
        state.refreshes.load(Ordering::SeqCst),
        0,
        "A transport reconnect with a fresh credential must not add an auth round trip"
    );
    assert!(state.acknowledgements.load(Ordering::SeqCst) >= 1);
    server.abort();
}
#[tokio::test]
async fn realtime_cancel_does_not_wait_for_a_stalled_credential_refresh() {
    use orbitchat::network::realtime;
    let (mut client, state, _, server) = fixture().await;
    client
        .authenticate("fixture", "fixture", None)
        .await
        .unwrap();
    state.stall_refresh.store(true, Ordering::SeqCst);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    client.endpoints.realtime = format!("ws://{}/", listener.local_addr().unwrap())
        .parse()
        .unwrap();
    let rejection = tokio::spawn(async move {
        axum::serve(
            listener,
            Router::new().fallback(|| async { StatusCode::UNAUTHORIZED }),
        )
        .await
        .unwrap();
    });
    let (events, _receiver) = tokio::sync::mpsc::channel(16);
    let (_commands, incoming) = tokio::sync::mpsc::channel(16);
    let cancel = tokio_util::sync::CancellationToken::new();
    let worker = tokio::spawn(realtime::run(
        Arc::new(client),
        cancel.clone(),
        events,
        incoming,
    ));
    tokio::time::timeout(std::time::Duration::from_secs(2), async {
        while state.refreshes.load(Ordering::SeqCst) == 0 {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    cancel.cancel();
    let mut worker = worker;
    let result = tokio::time::timeout(std::time::Duration::from_millis(250), &mut worker).await;
    worker.abort();
    server.abort();
    rejection.abort();
    assert!(
        result.is_ok(),
        "Cancellation waited for a stalled refresh request"
    );
}

#[tokio::test]
async fn realtime_cancel_does_not_wait_for_a_full_ui_event_queue() {
    use orbitchat::network::realtime;
    let (client, state, _, server) = fixture().await;
    client
        .authenticate("fixture", "fixture", None)
        .await
        .unwrap();
    let (events, _receiver) = tokio::sync::mpsc::channel(1);
    let (_commands, incoming) = tokio::sync::mpsc::channel(16);
    let cancel = tokio_util::sync::CancellationToken::new();
    let mut worker = tokio::spawn(realtime::run(
        Arc::new(client),
        cancel.clone(),
        events,
        incoming,
    ));
    tokio::time::timeout(std::time::Duration::from_secs(2), async {
        while state.connections.load(Ordering::SeqCst) == 0 {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    cancel.cancel();
    let result = tokio::time::timeout(std::time::Duration::from_millis(250), &mut worker).await;
    worker.abort();
    server.abort();
    assert!(
        result.is_ok(),
        "Cancellation waited for the UI to drain its event queue"
    );
}
#[tokio::test]
async fn realtime_recovers_from_a_temporary_refresh_failure_after_server_rejection() {
    use orbitchat::network::realtime;
    let (mut client, state, _, server) = fixture().await;
    client
        .authenticate("fixture", "fixture", None)
        .await
        .unwrap();
    state.fail_refresh_once.store(true, Ordering::SeqCst);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    client.endpoints.realtime = format!("ws://{}/", listener.local_addr().unwrap())
        .parse()
        .unwrap();
    let router = Router::new().fallback(get(|headers: HeaderMap, upgrade: axum::extract::WebSocketUpgrade| async move {
        use axum::response::IntoResponse;
        if headers["sec-websocket-protocol"].to_str().unwrap().contains("fixture-old") {
            return upgrade.protocols(["orbitchat.v1"]).on_upgrade(|mut socket| async move {
                let _ = socket.send(axum::extract::ws::Message::Close(Some(axum::extract::ws::CloseFrame {
                    code: 4401,
                    reason: "token_expired".into(),
                }))).await;
            }).into_response();
        }
        upgrade.protocols(["orbitchat.v1"]).on_upgrade(|mut socket| async move {
            let ready = json!({"version":1,"event_id":uuid::Uuid::new_v4(),"type":"connection.ready","sequence":0,"occurred_at":"2026-10-04T00:00:00Z","data":{}});
            let _ = socket.send(axum::extract::ws::Message::Text(ready.to_string().into())).await;
            while socket.recv().await.is_some() {}
        })
    }));
    let websocket = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    let (events, mut receiver) = tokio::sync::mpsc::channel(16);
    let (_commands, incoming) = tokio::sync::mpsc::channel(16);
    let cancel = tokio_util::sync::CancellationToken::new();
    let worker = tokio::spawn(realtime::run(
        Arc::new(client),
        cancel.clone(),
        events,
        incoming,
    ));
    let result = tokio::time::timeout(std::time::Duration::from_secs(3), async {
        while let Some(event) = receiver.recv().await {
            if matches!(event, realtime::Event::State(_, state) if state == "connected") {
                return true;
            }
        }
        false
    })
    .await;
    cancel.cancel();
    worker.await.unwrap();
    server.abort();
    websocket.abort();
    assert_eq!(
        result,
        Ok(true),
        "Temporary refresh failure permanently stopped realtime"
    );
    assert_eq!(state.refreshes.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn realtime_reconnects_a_silent_connection_without_refreshing_fresh_credentials() {
    use orbitchat::network::realtime;
    let (mut client, state, _, server) = fixture().await;
    client
        .authenticate("fixture", "fixture", None)
        .await
        .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    client.endpoints.realtime = format!("ws://{}/", listener.local_addr().unwrap())
        .parse()
        .unwrap();
    let router = Router::new().fallback(get(|upgrade: axum::extract::WebSocketUpgrade| async move {
        upgrade.protocols(["orbitchat.v1"]).on_upgrade(|mut socket| async move {
            let ready = json!({"version":1,"event_id":uuid::Uuid::new_v4(),"type":"connection.ready","sequence":0,"occurred_at":"2026-10-04T00:00:00Z","data":{"heartbeat_interval_seconds":5}});
            let _ = socket.send(axum::extract::ws::Message::Text(ready.to_string().into())).await;
            // Keep TCP open but never send the server heartbeats promised above.
            while socket.recv().await.is_some() {}
        })
    }));
    let websocket = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    let (events, mut receiver) = tokio::sync::mpsc::channel(16);
    let (_commands, incoming) = tokio::sync::mpsc::channel(16);
    let cancel = tokio_util::sync::CancellationToken::new();
    let worker = tokio::spawn(realtime::run(
        Arc::new(client),
        cancel.clone(),
        events,
        incoming,
    ));
    let result = tokio::time::timeout(std::time::Duration::from_secs(18), async {
        let mut connections = 0;
        while let Some(event) = receiver.recv().await {
            if matches!(event, realtime::Event::State(_, state) if state == "connected") {
                connections += 1;
                if connections == 2 {
                    return true;
                }
            }
        }
        false
    })
    .await;
    cancel.cancel();
    worker.await.unwrap();
    server.abort();
    websocket.abort();
    assert_eq!(
        result,
        Ok(true),
        "Realtime kept displaying a silent connection as connected"
    );
    assert_eq!(state.refreshes.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn concurrent_401_requests_refresh_once_and_preserve_cookie_path() {
    let (client, state, _, server) = fixture().await;
    client
        .authenticate("fixture", "fixture", None)
        .await
        .unwrap();
    let mut tasks = Vec::new();
    for _ in 0..12 {
        let api = client.clone();
        tasks.push(tokio::spawn(async move {
            api.get::<Value>("secure").await.unwrap()
        }));
    }
    for task in tasks {
        assert_eq!(task.await.unwrap()["ok"], true)
    }
    assert_eq!(state.refreshes.load(Ordering::SeqCst), 1);
    server.abort();
}
#[tokio::test]
async fn non_idempotent_post_is_not_replayed_after_401() {
    let (client, state, _, server) = fixture().await;
    client
        .authenticate("fixture", "fixture", None)
        .await
        .unwrap();
    assert!(
        client
            .mutate::<Value>(reqwest::Method::POST, "mutation", Some(json!({})))
            .await
            .is_err()
    );
    assert_eq!(state.posts.load(Ordering::SeqCst), 1);
    assert_eq!(state.refreshes.load(Ordering::SeqCst), 0);
    server.abort();
}

#[tokio::test]
async fn expired_refresh_erases_protected_session_and_old_access() {
    let (client, state, vault, server) = fixture().await;
    client
        .authenticate("fixture", "fixture", None)
        .await
        .unwrap();
    let epoch = client.epoch();
    state.reject_refresh.store(true, Ordering::SeqCst);
    assert_eq!(client.get::<Value>("secure").await.unwrap_err().status, 401);
    assert!(client.epoch() > epoch);
    assert!(client.access_token().await.is_err());
    assert!(vault.read().unwrap().is_none());
    server.abort();
}
#[tokio::test]
async fn logout_cancels_late_responses_and_clears_protected_material() {
    let (client, _, vault, server) = fixture().await;
    client
        .authenticate("fixture", "fixture", None)
        .await
        .unwrap();
    assert!(vault.read().unwrap().is_some());
    let api = client.clone();
    let pending = tokio::spawn(async move { api.get::<Value>("delayed").await });
    tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    client.invalidate().await;
    assert_eq!(pending.await.unwrap().unwrap_err().code, "cancelled");
    assert!(client.access_token().await.is_err());
    assert!(vault.read().unwrap().is_none());
    server.abort();
}
#[tokio::test]
async fn restored_protected_cookie_refreshes_without_storing_access_token() {
    let (client, _, vault, server) = fixture().await;
    client
        .authenticate("fixture", "fixture", None)
        .await
        .unwrap();
    let material = vault.read().unwrap().unwrap();
    assert!(!material.contains("fixture-old"));
    let restored = ApiClient::new(client.endpoints.clone(), vault).unwrap();
    assert!(restored.restore().await.unwrap().is_some());
    server.abort();
}
#[tokio::test]
async fn corrupt_protected_session_is_erased_without_a_network_login_attempt() {
    let (client, state, vault, server) = fixture().await;
    vault.write("{not valid session data}").unwrap();
    assert!(client.restore().await.unwrap().is_none());
    assert!(vault.read().unwrap().is_none());
    assert!(client.access_token().await.is_err());
    assert_eq!(state.refreshes.load(Ordering::SeqCst), 0);
    server.abort();
}
#[tokio::test]
async fn delayed_invalid_restore_cannot_clear_a_newly_authenticated_session() {
    struct LateRead {
        inner: Arc<MemoryVault>,
        first: std::sync::atomic::AtomicBool,
        started: tokio::sync::Notify,
        release: (std::sync::Mutex<bool>, std::sync::Condvar),
    }
    impl SecretStore for LateRead {
        fn read(&self) -> Result<Option<String>, String> {
            let value = self.inner.read()?;
            if self.first.swap(false, Ordering::SeqCst) {
                self.started.notify_one();
                let mut released = self.release.0.lock().unwrap();
                while !*released {
                    released = self.release.1.wait(released).unwrap();
                }
            }
            Ok(value)
        }
        fn write(&self, value: &str) -> Result<(), String> {
            self.inner.write(value)
        }
        fn clear(&self) -> Result<(), String> {
            self.inner.clear()
        }
    }
    let (base, _, _, server) = fixture().await;
    let inner = Arc::new(MemoryVault::default());
    inner.write("invalid old protected session").unwrap();
    let vault = Arc::new(LateRead {
        inner,
        first: std::sync::atomic::AtomicBool::new(true),
        started: tokio::sync::Notify::new(),
        release: (std::sync::Mutex::new(false), std::sync::Condvar::new()),
    });
    let client = ApiClient::new(base.endpoints, vault.clone()).unwrap();
    let restoring = client.clone();
    let restore = tokio::spawn(async move { restoring.restore().await });
    tokio::time::timeout(std::time::Duration::from_secs(2), vault.started.notified())
        .await
        .unwrap();
    client
        .authenticate("fixture", "fixture", None)
        .await
        .unwrap();
    let epoch = client.epoch();
    *vault.release.0.lock().unwrap() = true;
    vault.release.1.notify_one();
    let result = restore.await.unwrap();
    assert!(result.is_err(), "Old restore invalidated the newer sign-in");
    assert_eq!(result.err().unwrap().code, "cancelled");
    assert_eq!(client.epoch(), epoch);
    assert!(client.access_token().await.is_ok());
    assert!(vault.read().unwrap().is_some());
    server.abort();
}
#[tokio::test]
async fn logout_invalidates_immediately_even_while_server_ack_is_delayed() {
    let (client, _, vault, server) = fixture().await;
    client
        .authenticate("fixture", "fixture", None)
        .await
        .unwrap();
    let copy = client.clone();
    let pending = tokio::spawn(async move { copy.logout(false).await });
    tokio::time::sleep(std::time::Duration::from_millis(40)).await;
    assert!(
        client.access_token().await.is_err(),
        "Local session must end before the server acknowledges logout"
    );
    assert!(vault.read().unwrap().is_none());
    let _ = pending.await;
    assert!(vault.read().unwrap().is_none());
    server.abort();
}
