mod common;
use axum::{
    Router,
    body::Body,
    http::{Response, StatusCode},
    routing::get,
};
use common::*;
use orbitchat_update_core::{
    download,
    manifest::{self, Distribution},
    store::Store,
};
use serde_json::json;
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;

async fn server(mode: &str) -> (String, tokio::task::JoinHandle<()>) {
    let mode = mode.to_string();
    let router = Router::new().route(
        "/native/test.zip",
        get(move || {
            let mode = mode.clone();
            async move {
                match mode.as_str() {
                    "hash" => Response::new(Body::from("BAD")),
                    "size" => Response::new(Body::from("toolong")),
                    "redirect" => Response::builder()
                        .status(StatusCode::FOUND)
                        .header("location", "/outside.zip")
                        .body(Body::empty())
                        .unwrap(),
                    "interrupted" => {
                        let stream = futures_util::stream::iter(vec![
                            Ok::<_, std::io::Error>(b"z".to_vec()),
                            Err(std::io::Error::other("deliberate interrupted fixture")),
                        ]);
                        Response::new(Body::from_stream(stream))
                    }
                    "slow" => {
                        tokio::time::sleep(std::time::Duration::from_secs(10)).await;
                        Response::new(Body::from("zip"))
                    }
                    _ => Response::new(Body::from("zip")),
                }
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let source = format!("http://{}/native/", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    (source, task)
}
fn current_release(source: &str) -> manifest::VerifiedRelease {
    progress_release(source, b"zip", Distribution::WindowsZip, "0.2.0")
}
fn progress_release(
    source: &str,
    bytes: &[u8],
    distribution: Distribution,
    version: &str,
) -> manifest::VerifiedRelease {
    let mut v = payload(source, bytes);
    v["releaseVersion"] = json!(version);
    if distribution == Distribution::LinuxPacman {
        let artifact = v["artifacts"]
            .as_object_mut()
            .unwrap()
            .remove("windows-zip")
            .unwrap();
        v["artifacts"]["linux-pacman"] = artifact;
    }
    let now = chrono::Utc::now();
    v["publishedAt"] = json!((now - chrono::Duration::minutes(1)).to_rfc3339());
    v["expiresAt"] = json!((now + chrono::Duration::days(1)).to_rfc3339());
    manifest::verify(&sign(v), &trust(source), now).unwrap()
}

/// The next HTTP body chunk is withheld until its predecessor has actually been
/// observed. This guarantees intermediate samples without relying on sleeps or
/// assuming that TCP/reqwest preserves the server's individual chunk boundaries.
struct ChunkServer {
    source: String,
    gate: Arc<Semaphore>,
    boundaries: Vec<u64>,
    task: tokio::task::JoinHandle<()>,
}
impl ChunkServer {
    async fn start(chunks: Vec<Vec<u8>>) -> Self {
        assert!(!chunks.is_empty());
        let mut boundaries = Vec::new();
        let mut received = 0;
        for chunk in chunks.iter().take(chunks.len() - 1) {
            received += chunk.len() as u64;
            boundaries.push(received);
        }
        let gate = Arc::new(Semaphore::new(1));
        let body_gate = gate.clone();
        let router = Router::new().route(
            "/native/test.zip",
            get(move || {
                let chunks = chunks.clone().into_iter();
                let gate = body_gate.clone();
                async move {
                    let stream = futures_util::stream::unfold(
                        (chunks, gate),
                        |(mut chunks, gate)| async move {
                            let chunk = chunks.next()?;
                            gate.acquire().await.unwrap().forget();
                            Some((Ok::<_, std::io::Error>(chunk), (chunks, gate)))
                        },
                    );
                    Response::new(Body::from_stream(stream))
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let source = format!("http://{}/native/", listener.local_addr().unwrap());
        let task = tokio::spawn(async move {
            axum::serve(listener, router).await.unwrap();
        });
        Self {
            source,
            gate,
            boundaries,
            task,
        }
    }

    fn record(&self, samples: &Mutex<Vec<download::Progress>>, progress: download::Progress) {
        samples.lock().unwrap().push(progress);
        if self.boundaries.contains(&progress.received) {
            self.gate.add_permits(1);
        }
    }
}
impl Drop for ChunkServer {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn progress_chunks() -> Vec<Vec<u8>> {
    vec![vec![b'a'; 23], vec![b'b'; 41], vec![b'c'; 67]]
}

fn assert_completed_progress(samples: &[download::Progress], total: u64) {
    assert_eq!(
        samples.first(),
        Some(&download::Progress { received: 0, total })
    );
    assert_eq!(
        samples.last(),
        Some(&download::Progress {
            received: total,
            total
        })
    );
    assert!(
        samples
            .iter()
            .all(|p| p.total == total && p.received <= total)
    );
    assert!(
        samples
            .windows(2)
            .all(|pair| pair[0].received <= pair[1].received)
    );
    for expected in [23, 64] {
        assert!(
            samples.iter().any(|p| p.received == expected),
            "missing observed chunk boundary {expected}"
        );
    }
}

#[tokio::test]
async fn progress_reports_zero_actual_intermediate_bytes_and_signed_size() {
    let chunks = progress_chunks();
    let bytes = chunks.concat();
    let server = ChunkServer::start(chunks).await;
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open(&temp.path().join("updates")).unwrap();
    let release = progress_release(&server.source, &bytes, Distribution::WindowsZip, "0.2.0");
    let samples = Mutex::new(Vec::new());
    let observer = |p| server.record(&samples, p);
    let staged = tokio::time::timeout(
        Duration::from_secs(5),
        store.download_with_progress(
            &"0.1.0".parse().unwrap(),
            &release,
            Distribution::WindowsZip,
            &trust(&server.source),
            &CancellationToken::new(),
            &observer,
        ),
    )
    .await
    .expect("controlled download stalled")
    .unwrap();
    assert_completed_progress(&samples.lock().unwrap(), bytes.len() as u64);
    let mut package = Vec::new();
    std::io::Read::read_to_end(&mut staged.open_verified_package().unwrap(), &mut package).unwrap();
    assert_eq!(package, bytes);
    assert!(
        store
            .recover_staging(&trust(&server.source), chrono::Utc::now())
            .unwrap()[0]
            .ready
    );
}

#[tokio::test]
async fn progress_reaching_signed_size_does_not_make_tampered_bytes_ready() {
    let signed_bytes = progress_chunks().concat();
    let mut tampered = progress_chunks();
    tampered[1][0] ^= 1;
    let server = ChunkServer::start(tampered).await;
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open(&temp.path().join("updates")).unwrap();
    let release = progress_release(
        &server.source,
        &signed_bytes,
        Distribution::WindowsZip,
        "0.2.0",
    );
    let samples = Mutex::new(Vec::new());
    let observer = |p| server.record(&samples, p);
    let error = tokio::time::timeout(
        Duration::from_secs(5),
        store.download_with_progress(
            &"0.1.0".parse().unwrap(),
            &release,
            Distribution::WindowsZip,
            &trust(&server.source),
            &CancellationToken::new(),
            &observer,
        ),
    )
    .await
    .expect("controlled tamper download stalled")
    .err()
    .unwrap();
    assert_eq!(error.code, "hash");
    assert_completed_progress(&samples.lock().unwrap(), signed_bytes.len() as u64);
    let recovery = store
        .recover_staging(&trust(&server.source), chrono::Utc::now())
        .unwrap();
    assert_eq!(recovery.len(), 1);
    assert!(!recovery[0].ready);
    let directory = temp.path().join("updates").join(recovery[0].id.to_string());
    assert!(directory.join("package.part").exists());
    assert!(!directory.join("package").exists());
    assert_eq!(store.floor().unwrap().unwrap(), "0.2.0".parse().unwrap());
}

#[tokio::test]
async fn cancelling_from_intermediate_progress_preserves_partial_and_retries_fresh() {
    let chunks = progress_chunks();
    let bytes = chunks.concat();
    let server = ChunkServer::start(chunks).await;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("updates");
    let store = Store::open(&root).unwrap();
    let release = progress_release(&server.source, &bytes, Distribution::WindowsZip, "0.2.0");
    let cancel = CancellationToken::new();
    let samples = Mutex::new(Vec::new());
    let observer = |p: download::Progress| {
        samples.lock().unwrap().push(p);
        if p.received == 23 {
            cancel.cancel();
        }
    };
    let error = tokio::time::timeout(
        Duration::from_secs(5),
        store.download_with_progress(
            &"0.1.0".parse().unwrap(),
            &release,
            Distribution::WindowsZip,
            &trust(&server.source),
            &cancel,
            &observer,
        ),
    )
    .await
    .expect("progress cancellation stalled")
    .err()
    .unwrap();
    assert_eq!(error.code, "cancelled");
    assert_eq!(samples.lock().unwrap().first().unwrap().received, 0);
    assert_eq!(samples.lock().unwrap().last().unwrap().received, 23);
    assert!(
        samples
            .lock()
            .unwrap()
            .iter()
            .all(|p| p.received < p.total && p.total == bytes.len() as u64)
    );
    let recovery = store
        .recover_staging(&trust(&server.source), chrono::Utc::now())
        .unwrap();
    assert_eq!(recovery.len(), 1);
    assert!(!recovery[0].ready);
    let cancelled_id = recovery[0].id;
    let partial = root.join(cancelled_id.to_string()).join("package.part");
    assert_eq!(std::fs::read(&partial).unwrap(), bytes[..23]);
    assert!(!root.join(cancelled_id.to_string()).join("package").exists());
    assert_eq!(store.floor().unwrap().unwrap(), "0.2.0".parse().unwrap());

    let retry_server = ChunkServer::start(progress_chunks()).await;
    let retry_release = progress_release(
        &retry_server.source,
        &bytes,
        Distribution::WindowsZip,
        "0.2.0",
    );
    let retry_samples = Mutex::new(Vec::new());
    let retry_observer = |p| retry_server.record(&retry_samples, p);
    let staged = tokio::time::timeout(
        Duration::from_secs(5),
        store.download_with_progress(
            &"0.1.0".parse().unwrap(),
            &retry_release,
            Distribution::WindowsZip,
            &trust(&retry_server.source),
            &CancellationToken::new(),
            &retry_observer,
        ),
    )
    .await
    .expect("controlled retry stalled")
    .unwrap();
    assert_ne!(staged.id, cancelled_id);
    assert_completed_progress(&retry_samples.lock().unwrap(), bytes.len() as u64);
    assert_eq!(std::fs::read(partial).unwrap(), bytes[..23]);
    let recovered = store
        .recover_staging(&trust(&retry_server.source), chrono::Utc::now())
        .unwrap();
    assert_eq!(recovered.len(), 2);
    assert_eq!(recovered.iter().filter(|stage| stage.ready).count(), 1);
}

#[tokio::test]
async fn rollback_progress_retains_exact_version_and_observed_floor_guards() {
    let chunks = progress_chunks();
    let bytes = chunks.concat();
    let server = ChunkServer::start(chunks).await;
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open(&temp.path().join("updates")).unwrap();
    let installed = "0.2.0".parse().unwrap();
    let newer = progress_release(&server.source, &bytes, Distribution::LinuxPacman, "0.3.0");
    store.observe(&installed, &newer).unwrap();
    let rollback = progress_release(&server.source, &bytes, Distribution::LinuxPacman, "0.2.0");
    let samples = Mutex::new(Vec::new());
    let observer = |p| server.record(&samples, p);
    let rejected = store
        .download_rollback_with_progress(
            &"0.1.0".parse().unwrap(),
            &rollback,
            &trust(&server.source),
            &CancellationToken::new(),
            &observer,
        )
        .await
        .err()
        .unwrap();
    assert_eq!(rejected.code, "rollback");
    assert!(samples.lock().unwrap().is_empty());

    let staged = tokio::time::timeout(
        Duration::from_secs(5),
        store.download_rollback_with_progress(
            &installed,
            &rollback,
            &trust(&server.source),
            &CancellationToken::new(),
            &observer,
        ),
    )
    .await
    .expect("controlled rollback download stalled")
    .unwrap();
    assert_completed_progress(&samples.lock().unwrap(), bytes.len() as u64);
    let cached = store
        .download_rollback_with_progress(
            &installed,
            &rollback,
            &trust(&server.source),
            &CancellationToken::new(),
            &|_| panic!("rollback package already present"),
        )
        .await
        .unwrap();
    assert_eq!(cached.id, staged.id);
    assert_eq!(store.floor().unwrap().unwrap(), "0.3.0".parse().unwrap());
    assert!(
        store
            .staged(staged.id, &trust(&server.source), chrono::Utc::now())
            .is_err()
    );
    assert!(
        store
            .rollback_stage(
                staged.id,
                &trust(&server.source),
                chrono::Utc::now(),
                &installed
            )
            .is_ok()
    );
}
#[tokio::test]
async fn repeat_scan_reuses_only_an_intact_package_for_the_exact_signed_manifest() {
    let (source, task) = server("valid").await;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("updates");
    let store = Store::open(&root).unwrap();
    let current = "0.1.0".parse().unwrap();
    let release = current_release(&source);
    let trust = trust(&source);
    let cancel = CancellationToken::new();
    let fetch = || {
        store.download(
            &current,
            &release,
            Distribution::WindowsZip,
            &trust,
            &cancel,
        )
    };
    let first = fetch().await.unwrap().id;
    let repeat = store
        .download_with_progress(
            &current,
            &release,
            Distribution::WindowsZip,
            &trust,
            &cancel,
            &|_| panic!("second scan must not transfer the package"),
        )
        .await
        .unwrap()
        .id;
    assert_eq!(repeat, first);
    let file = root.join(first.to_string()).join("package");
    std::fs::write(&file, b"BAD").unwrap();
    let retry = fetch().await.unwrap().id;
    assert_ne!(retry, first);
    assert_eq!(std::fs::read(file).unwrap(), b"BAD");
    let changed = progress_release(&source, b"zip", Distribution::WindowsZip, "0.2.1");
    let updated = store
        .download(
            &current,
            &changed,
            Distribution::WindowsZip,
            &trust,
            &cancel,
        )
        .await
        .unwrap()
        .id;
    assert_ne!(updated, retry);
    assert!(matches!(fetch().await, Err(e) if e.code == "downgrade"));
    task.abort();
}

#[tokio::test]
async fn real_http_download_and_recovery_revalidate_hashes() {
    let (source, task) = server("valid").await;
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open(&temp.path().join("updates")).unwrap();
    let staged = store
        .download(
            &"0.1.0".parse().unwrap(),
            &current_release(&source),
            Distribution::WindowsZip,
            &trust(&source),
            &CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(
        staged
            .open_verified_package()
            .unwrap()
            .metadata()
            .unwrap()
            .len(),
        3
    );
    #[cfg(windows)]
    {
        let pinned = staged.open_verified_package().unwrap();
        let package = temp
            .path()
            .join("updates")
            .join(staged.id.to_string())
            .join("package");
        assert!(
            std::fs::OpenOptions::new()
                .write(true)
                .open(&package)
                .is_err()
        );
        assert!(std::fs::rename(&package, package.with_extension("other")).is_err());
        drop(pinned);
        assert!(
            std::fs::OpenOptions::new()
                .write(true)
                .open(&package)
                .is_ok()
        );
    }
    let id = staged.id;
    drop(staged);
    drop(store);
    let store = Store::open(&temp.path().join("updates")).unwrap();
    assert!(
        store
            .recover_staging(&trust(&source), chrono::Utc::now())
            .unwrap()[0]
            .ready
    );
    std::fs::write(
        temp.path()
            .join("updates")
            .join(id.to_string())
            .join("package"),
        b"bad",
    )
    .unwrap();
    assert!(
        store
            .staged(id, &trust(&source), chrono::Utc::now())
            .is_err()
    );
    assert!(
        !store
            .recover_staging(&trust(&source), chrono::Utc::now())
            .unwrap()[0]
            .ready
    );
    task.abort();
}
#[tokio::test]
async fn bad_hash_size_redirect_and_interruption_never_become_ready() {
    for mode in ["hash", "size", "redirect", "interrupted"] {
        let (source, task) = server(mode).await;
        let temp = tempfile::tempdir().unwrap();
        let store = Store::open(&temp.path().join("updates")).unwrap();
        let error = store
            .download(
                &"0.1.0".parse().unwrap(),
                &current_release(&source),
                Distribution::WindowsZip,
                &trust(&source),
                &CancellationToken::new(),
            )
            .await
            .err()
            .expect(mode);
        if mode == "hash" {
            assert_eq!(error.code, "hash");
        }
        if mode == "size" {
            assert_eq!(error.code, "size");
        }
        let recovered = store
            .recover_staging(&trust(&source), chrono::Utc::now())
            .unwrap();
        assert_eq!(recovered.len(), 1);
        assert!(!recovered[0].ready, "{mode}");
        assert_eq!(store.floor().unwrap().unwrap().to_string(), "0.2.0");
        task.abort();
    }
}
#[tokio::test]
async fn cancelled_staging_is_recoverable_and_retry_uses_a_fresh_directory() {
    let (source, task) = server("slow").await;
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("updates");
    let store = Store::open(&path).unwrap();
    let cancel = CancellationToken::new();
    let worker = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(80)).await;
        worker.cancel();
    });
    let error = store
        .download(
            &"0.1.0".parse().unwrap(),
            &current_release(&source),
            Distribution::WindowsZip,
            &trust(&source),
            &cancel,
        )
        .await
        .err()
        .unwrap();
    assert_eq!(error.code, "cancelled");
    drop(store);
    task.abort();
    let store = Store::open(&path).unwrap();
    assert!(
        !store
            .recover_staging(&trust(&source), chrono::Utc::now())
            .unwrap()[0]
            .ready
    );
    let (new_source, task) = server("valid").await;
    let staged = store
        .download(
            &"0.1.0".parse().unwrap(),
            &current_release(&new_source),
            Distribution::WindowsZip,
            &trust(&new_source),
            &CancellationToken::new(),
        )
        .await
        .unwrap();
    let recovered = store
        .recover_staging(&trust(&new_source), chrono::Utc::now())
        .unwrap();
    assert_eq!(recovered.len(), 2);
    assert_eq!(recovered.iter().filter(|r| r.ready).count(), 1);
    assert!(recovered.iter().any(|r| r.id == staged.id && r.ready));
    task.abort();
}
#[tokio::test]
async fn manifest_fetch_is_bounded_and_verifies_actual_response() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let source = format!("http://{}/native/", listener.local_addr().unwrap());
    let bytes = current_release(&source).envelope().to_vec();
    let router = Router::new().route(
        "/native/native-update-manifest.json",
        get(move || {
            let bytes = bytes.clone();
            async move { bytes }
        }),
    );
    let task = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    let release = download::fetch(&trust(&source), &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(release.payload().release_version.to_string(), "0.2.0");
    task.abort();
}
#[tokio::test]
async fn cleanup_removes_only_recognized_partial_bytes_and_preserves_operator_files() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open(&temp.path().join("updates")).unwrap();
    let source = "https://updates.invalid/native/";
    let id = uuid::Uuid::new_v4();
    let stage = temp.path().join("updates").join(id.to_string());
    std::fs::create_dir(&stage).unwrap();
    std::fs::write(
        stage.join("manifest.json"),
        current_release(source).envelope(),
    )
    .unwrap();
    std::fs::write(
        stage.join("stage.json"),
        b"{\"schema\":1,\"distribution\":\"windows-zip\"}",
    )
    .unwrap();
    std::fs::write(stage.join("package.part"), b"truncated").unwrap();
    std::fs::write(stage.join("operator.txt"), b"preserve").unwrap();
    assert!(
        store
            .cleanup_partial_staging(&trust(source))
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        std::fs::read(stage.join("package.part")).unwrap(),
        b"truncated"
    );
    std::fs::remove_file(stage.join("operator.txt")).unwrap();
    assert_eq!(
        store.cleanup_partial_staging(&trust(source)).unwrap(),
        vec![id]
    );
    assert!(!stage.join("package.part").exists());
    assert!(stage.join("recovery.json").is_file());
    assert!(stage.join("manifest.json").is_file());
}
