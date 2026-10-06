//! Controlled HTTP/storage failures: no production service or real user data.
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use orbitchat::network::{
    api::{ApiClient, ApiError, UploadAttempt, UploadFile},
    endpoints::Endpoints,
    models::Upload,
    vault::MemoryVault,
};
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

#[derive(Clone)]
struct Fixture {
    origin: String,
    prepares: Arc<AtomicUsize>,
    transfers: Arc<AtomicUsize>,
    completions: Arc<AtomicUsize>,
    ready: Arc<AtomicBool>,
    lose_prepare: Arc<AtomicBool>,
    block_storage: Arc<AtomicBool>,
    release: Arc<tokio::sync::Notify>,
}
async fn prepare(State(state): State<Fixture>) -> (StatusCode, Json<Value>) {
    let number = state.prepares.fetch_add(1, Ordering::SeqCst) + 1;
    let id = Uuid::from_u128(number as u128);
    if state.lose_prepare.load(Ordering::SeqCst) {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"error":{"code":"response_lost"}})),
        );
    }
    (
        StatusCode::OK,
        Json(
            json!({"id":id,"upload_url":format!("{}/storage/{id}",state.origin),"upload_method":"POST","upload_fields":{}}),
        ),
    )
}
async fn store(State(state): State<Fixture>, body: axum::body::Bytes) -> StatusCode {
    assert!(!body.is_empty());
    state.transfers.fetch_add(1, Ordering::SeqCst);
    if state.block_storage.swap(false, Ordering::SeqCst) {
        state.release.notified().await;
    }
    StatusCode::NO_CONTENT
}
fn upload(id: &str, ready: bool) -> Value {
    json!({"id":id,"state":if ready {"ready"} else {"pending"},"filename":"fixture.ogg"})
}
async fn complete(
    Path(id): Path<String>,
    State(state): State<Fixture>,
) -> (StatusCode, Json<Value>) {
    state.ready.store(true, Ordering::SeqCst);
    if state.completions.fetch_add(1, Ordering::SeqCst) == 0 {
        // Server committed success; the proxy lost the successful response.
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"error":{"code":"upstream_response_lost"}})),
        )
    } else {
        (StatusCode::OK, Json(upload(&id, true)))
    }
}
async fn status(Path(id): Path<String>, State(state): State<Fixture>) -> Json<Value> {
    Json(upload(&id, state.ready.load(Ordering::SeqCst)))
}
struct Harness {
    api: ApiClient,
    state: Fixture,
    task: tokio::task::JoinHandle<()>,
    directory: tempfile::TempDir,
}
impl Drop for Harness {
    fn drop(&mut self) {
        self.task.abort();
    }
}
impl Harness {
    async fn new() -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let state = Fixture {
            origin: format!("http://{}", listener.local_addr().unwrap()),
            prepares: Default::default(),
            transfers: Default::default(),
            completions: Default::default(),
            ready: Default::default(),
            lose_prepare: Default::default(),
            block_storage: Default::default(),
            release: Default::default(),
        };
        let router = Router::new()
            .route("/api/v1/uploads/prepare", post(prepare))
            .route("/storage/{id}", post(store))
            .route("/api/v1/uploads/{id}/complete", post(complete))
            .route("/api/v1/uploads/{id}", get(status))
            .with_state(state.clone());
        let task = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        let api = ApiClient::new(
            Endpoints::new(&format!("{}/api/v1/", state.origin), true).unwrap(),
            Arc::new(MemoryVault::default()),
        )
        .unwrap();
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(
            directory.path().join("fixture.ogg"),
            b"synthetic upload fixture",
        )
        .unwrap();
        Self {
            api,
            state,
            task,
            directory,
        }
    }
    async fn resume(
        &self,
        attempt: &mut UploadAttempt,
        cancel: CancellationToken,
    ) -> Result<Upload, ApiError> {
        self.api
            .resume_upload(
                UploadFile {
                    path: &self.directory.path().join("fixture.ogg"),
                    content_type: "audio/ogg",
                    purpose: "attachment",
                    scope: None,
                },
                attempt,
                cancel,
                Arc::new(|_, _| {}),
            )
            .await
    }
}
#[tokio::test]
async fn retry_after_lost_completion_reuses_one_private_upload() {
    let h = Harness::new().await;
    let mut attempt = UploadAttempt::default();
    assert!(
        h.resume(&mut attempt, CancellationToken::new())
            .await
            .is_err()
    );
    let received = h
        .resume(&mut attempt, CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(
        h.state.prepares.load(Ordering::SeqCst),
        1,
        "Retry prepared a duplicate private upload"
    );
    assert_eq!(
        h.state.transfers.load(Ordering::SeqCst),
        1,
        "Already committed bytes were uploaded again"
    );
    assert_eq!(received.id, Uuid::from_u128(1));
}
#[tokio::test]
async fn unconfirmed_prepare_is_not_blindly_replayed() {
    let h = Harness::new().await;
    h.state.lose_prepare.store(true, Ordering::SeqCst);
    let mut attempt = UploadAttempt::default();
    assert!(
        h.resume(&mut attempt, CancellationToken::new())
            .await
            .is_err()
    );
    let error = h
        .resume(&mut attempt, CancellationToken::new())
        .await
        .err()
        .unwrap();
    assert_eq!(error.code, "upload_prepare_unconfirmed");
    assert_eq!(h.state.prepares.load(Ordering::SeqCst), 1);
}
#[tokio::test]
async fn file_change_cannot_reuse_prepared_upload() {
    let h = Harness::new().await;
    let mut attempt = UploadAttempt::default();
    assert!(
        h.resume(&mut attempt, CancellationToken::new())
            .await
            .is_err()
    );
    std::fs::write(
        h.directory.path().join("fixture.ogg"),
        b"changed synthetic content",
    )
    .unwrap();
    assert_eq!(
        h.resume(&mut attempt, CancellationToken::new())
            .await
            .err()
            .unwrap()
            .code,
        "upload_changed"
    );
    assert_eq!(h.state.prepares.load(Ordering::SeqCst), 1);
    assert_eq!(h.state.transfers.load(Ordering::SeqCst), 1);
}
#[tokio::test]
async fn retry_cannot_cross_session_boundary() {
    let h = Harness::new().await;
    let mut attempt = UploadAttempt::default();
    assert!(
        h.resume(&mut attempt, CancellationToken::new())
            .await
            .is_err()
    );
    h.api.invalidate().await;
    assert_eq!(
        h.resume(&mut attempt, CancellationToken::new())
            .await
            .err()
            .unwrap()
            .code,
        "upload_session"
    );
    assert_eq!(h.state.prepares.load(Ordering::SeqCst), 1);
}
#[tokio::test]
async fn cancel_before_prepare_has_no_remote_side_effect() {
    let h = Harness::new().await;
    let cancel = CancellationToken::new();
    cancel.cancel();
    assert_eq!(
        h.resume(&mut UploadAttempt::default(), cancel)
            .await
            .err()
            .unwrap()
            .code,
        "cancelled"
    );
    assert_eq!(h.state.prepares.load(Ordering::SeqCst), 0);
}
#[tokio::test]
async fn cancelled_storage_can_resume_same_prepared_attempt() {
    let h = Harness::new().await;
    h.state.block_storage.store(true, Ordering::SeqCst);
    h.state.completions.store(1, Ordering::SeqCst);
    let cancel = CancellationToken::new();
    let token = cancel.clone();
    let count = h.state.transfers.clone();
    let trigger = tokio::spawn(async move {
        while count.load(Ordering::SeqCst) == 0 {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        token.cancel();
    });
    let mut attempt = UploadAttempt::default();
    let result = tokio::time::timeout(
        std::time::Duration::from_secs(2),
        h.resume(&mut attempt, cancel),
    )
    .await
    .unwrap();
    trigger.await.unwrap();
    h.state.release.notify_waiters();
    assert_eq!(result.err().unwrap().code, "cancelled");
    assert_eq!(
        h.resume(&mut attempt, CancellationToken::new())
            .await
            .unwrap()
            .id,
        Uuid::from_u128(1)
    );
    assert_eq!(h.state.prepares.load(Ordering::SeqCst), 1);
}
