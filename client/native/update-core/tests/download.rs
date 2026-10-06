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
    let mut v = payload(source, b"zip");
    let now = chrono::Utc::now();
    v["publishedAt"] = json!((now - chrono::Duration::minutes(1)).to_rfc3339());
    v["expiresAt"] = json!((now + chrono::Duration::days(1)).to_rfc3339());
    manifest::verify(&sign(v), &trust(source), now).unwrap()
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
