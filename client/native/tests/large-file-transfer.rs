//! Owned loopback fixtures. Large bodies are generated/consumed in chunks.
use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::{Request, State},
    http::StatusCode,
    routing::{get, post},
};
use orbitchat::network::{api::ApiClient, endpoints::Endpoints, vault::MemoryVault};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::sync::{
    Arc,
    atomic::{AtomicU64, AtomicUsize, Ordering},
};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

const LARGE: u64 = 101 * 1024 * 1024 + 17;
const CHUNK: &[u8] = &[0u8; 65536];
fn checksum(size: u64) -> String {
    let mut hash = Sha256::new();
    let mut remaining = size;
    while remaining > 0 {
        let n = remaining.min(CHUNK.len() as u64);
        hash.update(&CHUNK[..n as usize]);
        remaining -= n;
    }
    format!("{:x}", hash.finalize())
}
#[derive(Clone)]
struct Fixture {
    origin: String,
    size: u64,
    digest: String,
    mode: Arc<AtomicUsize>,
    prepares: Arc<AtomicUsize>,
    uploaded: Arc<AtomicU64>,
    started: Arc<tokio::sync::Notify>,
    release: Arc<tokio::sync::Notify>,
}
struct Harness {
    api: ApiClient,
    state: Fixture,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for Harness {
    fn drop(&mut self) {
        self.task.abort();
    }
}
fn descriptor(f: &Fixture) -> Value {
    json!({"id":Uuid::from_u128(1),"state":"ready","filename":"fixture.bin","actual_size":f.size,"checksum_sha256":f.digest,"scan_status":"not_scanned_size"})
}
impl Harness {
    async fn new(size: u64) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let state = Fixture {
            origin: format!("http://{}", listener.local_addr().unwrap()),
            size,
            digest: checksum(size),
            mode: Default::default(),
            prepares: Default::default(),
            uploaded: Default::default(),
            started: Default::default(),
            release: Default::default(),
        };
        let router = Router::new()
            .route("/api/v1/uploads/prepare", post(prepare))
            .route("/storage", post(store))
            .route(
                "/api/v1/uploads/{id}/complete",
                post(|State(f): State<Fixture>| async move { Json(descriptor(&f)) }),
            )
            .route(
                "/api/v1/uploads/{id}",
                get(|State(f): State<Fixture>| async move { Json(descriptor(&f)) }),
            )
            .route("/api/v1/uploads/{id}/content", get(content))
            .with_state(state.clone());
        let task = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        let api = ApiClient::new(
            Endpoints::new(&format!("{}/api/v1/", state.origin), true).unwrap(),
            Arc::new(MemoryVault::default()),
        )
        .unwrap();
        Self { api, state, task }
    }
}
async fn prepare(State(f): State<Fixture>, Json(value): Json<Value>) -> Json<Value> {
    assert_eq!(value["size"], f.size);
    assert_eq!(value["checksum_sha256"], f.digest);
    f.prepares.fetch_add(1, Ordering::SeqCst);
    Json(
        json!({"id":Uuid::from_u128(1),"upload_url":format!("{}/storage",f.origin),"upload_method":"POST","upload_fields":{}}),
    )
}
async fn store(State(f): State<Fixture>, request: Request) -> StatusCode {
    use futures_util::StreamExt;
    let mut stream = request.into_body().into_data_stream();
    let mut prefix = Vec::new();
    let mut header_done = false;
    let mut received = 0u64;
    let mut hash = Sha256::new();
    let mut trailer = 0usize;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.unwrap();
        let bytes = if !header_done {
            prefix.extend_from_slice(&chunk);
            let Some(offset) = prefix.windows(4).position(|bytes| bytes == b"\r\n\r\n") else {
                assert!(prefix.len() < 16384);
                continue;
            };
            header_done = true;
            Bytes::copy_from_slice(&prefix[offset + 4..])
        } else {
            chunk
        };
        let count = (f.size - received).min(bytes.len() as u64) as usize;
        hash.update(&bytes[..count]);
        received += count as u64;
        trailer += bytes.len() - count;
    }
    assert_eq!(received, f.size);
    assert_eq!(format!("{:x}", hash.finalize()), f.digest);
    assert!((6..1024).contains(&trailer));
    f.uploaded.store(received, Ordering::SeqCst);
    StatusCode::NO_CONTENT
}
async fn content(State(f): State<Fixture>) -> axum::response::Response {
    let size = f.size;
    let mode = f.mode.load(Ordering::SeqCst);
    let stream = futures_util::stream::unfold((f, 0u64), move |(f, offset)| async move {
        if offset >= f.size {
            return None;
        }
        if mode == 2 && offset > 0 {
            f.started.notify_one();
            f.release.notified().await;
        }
        let count = (f.size - offset).min(CHUNK.len() as u64) as usize;
        let bytes = if mode == 1 && offset == 0 {
            let mut b = CHUNK[..count].to_vec();
            b[0] = 1;
            Bytes::from(b)
        } else {
            Bytes::from_static(&CHUNK[..count])
        };
        Some((
            Ok::<_, std::convert::Infallible>(bytes),
            (f, offset + count as u64),
        ))
    });
    axum::http::Response::builder()
        .header("content-length", size)
        .body(Body::from_stream(stream))
        .unwrap()
}

#[tokio::test]
async fn upload_and_verified_disk_download_exceed_the_retired_hundred_mib_cap() {
    let h = Harness::new(LARGE).await;
    let source = tempfile::NamedTempFile::new().unwrap();
    source.as_file().set_len(LARGE).unwrap();
    let result = h
        .api
        .upload_file(
            source.path(),
            "application/octet-stream",
            "attachment",
            None,
            CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(result.scan_status, "not_scanned_size");
    assert_eq!(h.state.uploaded.load(Ordering::SeqCst), LARGE);
    assert_eq!(h.state.prepares.load(Ordering::SeqCst), 1);
    let directory = tempfile::tempdir().unwrap();
    let count = Arc::new(AtomicU64::new(0));
    let observer = count.clone();
    let file = h
        .api
        .download_verified_file(
            Uuid::from_u128(1),
            Some(directory.path()),
            CancellationToken::new(),
            Arc::new(move |bytes, total| {
                assert_eq!(total, Some(LARGE));
                observer.store(bytes, Ordering::SeqCst);
            }),
        )
        .await
        .unwrap();
    assert_eq!(file.bytes, LARGE);
    assert_eq!(count.load(Ordering::SeqCst), LARGE);
    assert_eq!(file.file.as_file().metadata().unwrap().len(), LARGE);
    use std::io::Read;
    let mut reader = file.file.reopen().unwrap();
    let mut hash = Sha256::new();
    let mut buf = [0; 65536];
    loop {
        let n = reader.read(&mut buf).unwrap();
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    assert_eq!(format!("{:x}", hash.finalize()), h.state.digest);
    drop(file);
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 0);
}

#[tokio::test]
async fn corrupt_or_cancelled_download_never_exposes_a_partial_file() {
    let h = Harness::new(3 * 65536).await;
    let directory = tempfile::tempdir().unwrap();
    h.state.mode.store(1, Ordering::SeqCst);
    assert!(
        h.api
            .download_verified_file(
                Uuid::from_u128(1),
                Some(directory.path()),
                CancellationToken::new(),
                Arc::new(|_, _| {})
            )
            .await
            .is_err()
    );
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 0);
    h.state.mode.store(2, Ordering::SeqCst);
    let cancel = CancellationToken::new();
    let api = h.api.clone();
    let dir = directory.path().to_owned();
    let operation = cancel.clone();
    let task = tokio::spawn(async move {
        api.download_verified_file(
            Uuid::from_u128(1),
            Some(&dir),
            operation,
            Arc::new(|_, _| {}),
        )
        .await
    });
    tokio::time::timeout(
        std::time::Duration::from_secs(5),
        h.state.started.notified(),
    )
    .await
    .unwrap();
    cancel.cancel();
    assert!(task.await.unwrap().is_err());
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 0);
}

#[tokio::test]
async fn empty_attachment_upload_and_verified_download_are_valid_files() {
    let h = Harness::new(0).await;
    let source = tempfile::NamedTempFile::new().unwrap();
    let upload = h
        .api
        .upload_file(
            source.path(),
            "application/octet-stream",
            "attachment",
            None,
            CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(upload.actual_size, Some(0));
    assert_eq!(h.state.prepares.load(Ordering::SeqCst), 1);
    assert_eq!(h.state.uploaded.load(Ordering::SeqCst), 0);
    let destination = tempfile::tempdir().unwrap();
    let download = h
        .api
        .download_verified_file(
            Uuid::from_u128(1),
            Some(destination.path()),
            CancellationToken::new(),
            Arc::new(|bytes, total| {
                assert_eq!(bytes, 0);
                assert_eq!(total, Some(0));
            }),
        )
        .await
        .unwrap();
    assert_eq!(download.bytes, 0);
    assert_eq!(download.file.as_file().metadata().unwrap().len(), 0);
    assert_eq!(
        h.api
            .upload_file(
                source.path(),
                "image/png",
                "avatar",
                None,
                CancellationToken::new()
            )
            .await
            .err()
            .unwrap()
            .code,
        "size"
    );
    assert_eq!(
        h.state.prepares.load(Ordering::SeqCst),
        1,
        "Empty avatars must not reach preparation"
    );
}

#[tokio::test]
async fn account_change_and_pre_cancel_do_not_finish_old_downloads() {
    let h = Harness::new(3 * 65536).await;
    let directory = tempfile::tempdir().unwrap();
    let cancelled = CancellationToken::new();
    cancelled.cancel();
    assert_eq!(
        h.api
            .download_verified_file(
                Uuid::from_u128(1),
                Some(directory.path()),
                cancelled,
                Arc::new(|_, _| {})
            )
            .await
            .err()
            .unwrap()
            .code,
        "cancelled"
    );
    h.state.mode.store(2, Ordering::SeqCst);
    let api = h.api.clone();
    let dir = directory.path().to_owned();
    let task = tokio::spawn(async move {
        api.download_verified_file(
            Uuid::from_u128(1),
            Some(&dir),
            CancellationToken::new(),
            Arc::new(|_, _| {}),
        )
        .await
    });
    tokio::time::timeout(
        std::time::Duration::from_secs(5),
        h.state.started.notified(),
    )
    .await
    .unwrap();
    h.api.invalidate().await;
    assert_eq!(task.await.unwrap().err().unwrap().code, "cancelled");
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 0);
}
