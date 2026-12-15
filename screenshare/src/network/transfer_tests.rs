use super::*;
use crate::network::vault::MemoryVault;
use axum::{
    body::{Body, Bytes},
    extract::{Path, State},
    http::HeaderMap,
    routing::{get, post, put},
    Router,
};
use std::{collections::BTreeMap, path::PathBuf, sync::atomic::AtomicUsize};

#[derive(Clone)]
struct Fixture {
    owner: Uuid,
    id: Uuid,
    address: String,
    size: u64,
    checksum: String,
    parts: Arc<Mutex<BTreeMap<u32, Vec<u8>>>>,
    puts: Arc<Mutex<BTreeMap<u32, usize>>>,
    signed: Arc<AtomicUsize>,
    nonces: Arc<Mutex<Vec<Uuid>>>,
    finished: Arc<std::sync::atomic::AtomicBool>,
    expired: Arc<tokio::sync::Notify>,
}
fn upload(f: &Fixture, state: &str) -> Value {
    json!({"id":f.id,"state":state,"filename":"transfer.bin","detected_content_type":"application/octet-stream",
        "actual_size":if state=="ready" {Some(f.size)} else {None},"checksum_sha256":if state=="ready" {Some(&f.checksum)} else {None},"voice":null,"scan_status":"not_scanned"})
}
async fn status(f: &Fixture) -> Value {
    json!({"upload":upload(f,if f.finished.load(Ordering::SeqCst){"ready"}else{"pending"}),
        "transfer_state":if f.finished.load(Ordering::SeqCst){"ready"}else{"uploading"},
        "part_size":5*1024*1024,"part_count":(f.size+5*1024*1024-1)/(5*1024*1024),
        "verified_bytes":0,"error_code":null,"parts":f.parts.lock().await.iter().map(|(n,bytes)|json!({"number":n,"size":bytes.len(),"etag":"storage-confirmed"})).collect::<Vec<_>>()})
}
async fn fixture_api(address: &str) -> ApiClient {
    let mut endpoints = Endpoints::new(&format!("http://{address}/api/v1/"), true).unwrap();
    endpoints.storage_origin = Url::parse(&format!("http://{address}/")).unwrap();
    let api = ApiClient::new(endpoints, Arc::new(MemoryVault::default())).unwrap();
    api.state.lock().await.token = Some("synthetic-transfer-token".into());
    api
}

#[tokio::test]
async fn multipart_restart_skips_confirmed_parts_renews_expired_urls_and_checks_md5() {
    use sha2::{Digest, Sha256};
    let data = vec![17u8; 16 * 1024 * 1024 + 3];
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let f = Fixture {
        owner: Uuid::new_v4(),
        id: Uuid::new_v4(),
        address: address.clone(),
        size: data.len() as u64,
        checksum: format!("{:x}", Sha256::digest(&data)),
        parts: Default::default(),
        puts: Default::default(),
        signed: Default::default(),
        nonces: Default::default(),
        finished: Default::default(),
        expired: Default::default(),
    };
    let app=Router::new()
        .route("/api/v1/users/me",get(|State(f):State<Fixture>|async move{axum::Json(json!({"id":f.owner,"username":"fixture","display_name":"Fixture"}))}))
        .route("/api/v1/uploads/multipart",post(|State(f):State<Fixture>,axum::Json(body):axum::Json<Value>|async move{
            f.nonces.lock().await.push(Uuid::parse_str(body["client_nonce"].as_str().unwrap()).unwrap());axum::Json(status(&f).await)
        }))
        .route("/api/v1/uploads/{id}/multipart/parts",post(|State(f):State<Fixture>,axum::Json(body):axum::Json<Value>|async move {
            let sign=f.signed.fetch_add(1,Ordering::SeqCst);
            axum::Json(json!(body["numbers"].as_array().unwrap().iter().map(|number| {
                let n=number.as_u64().unwrap();
                json!({"number":n,"url":format!("http://{}/storage/{n}?sign={sign}",f.address)})
            }).collect::<Vec<_>>()))
        }))
        .route("/api/v1/uploads/{id}/multipart",get(|State(f):State<Fixture>|async move {axum::Json(status(&f).await)}))
        .route("/api/v1/uploads/{id}/multipart/finalize",post(|State(f):State<Fixture>|async move{
            f.finished.store(true,Ordering::SeqCst);axum::Json(status(&f).await)
        }))
        .route("/storage/{number}",put(|State(f):State<Fixture>,Path(number):Path<u32>,headers:HeaderMap,bytes:Bytes|async move {
            if number==2 && f.signed.load(Ordering::SeqCst)<=3 {
                tokio::time::timeout(Duration::from_secs(5),async {
                    while !f.parts.lock().await.contains_key(&1) {tokio::task::yield_now().await;}
                }).await.unwrap();
                f.expired.notify_one();return (StatusCode::FORBIDDEN,[("etag","expired")]);
            }
            use md5::{Digest,Md5};use base64::Engine;
            assert_eq!(headers.get("Content-MD5").unwrap().to_str().unwrap(),base64::engine::general_purpose::STANDARD.encode(Md5::digest(&bytes)));
            *f.puts.lock().await.entry(number).or_default()+=1;
            f.parts.lock().await.insert(number,bytes.to_vec());
            (StatusCode::OK,[("etag","confirmed")])
        }))
        .layer(axum::extract::DefaultBodyLimit::max(6*1024*1024)).with_state(f.clone());
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("transfer.bin");
    tokio::fs::write(&file, &data).await.unwrap();
    let journal = root.path().join("resume");
    let cancel = CancellationToken::new();
    let stop = cancel.clone();
    let api = fixture_api(&address).await;
    let mut attempt = UploadAttempt::default();
    attempt.set_journal_directory(journal.clone());
    let selected = |path: PathBuf| async move {
        api.resume_upload(
            UploadFile {
                path: &path,
                content_type: "application/octet-stream",
                purpose: "attachment",
                scope: Some(Scope::Conversation(Uuid::nil())),
            },
            &mut attempt,
            stop,
            Arc::new(|_, _| {}),
        )
        .await
    };
    let task = tokio::spawn(selected(file.clone()));
    tokio::time::timeout(Duration::from_secs(10), f.expired.notified())
        .await
        .unwrap();
    cancel.cancel();
    assert_eq!(task.await.unwrap().err().unwrap().code, "cancelled");
    assert_eq!(f.parts.lock().await.len(), 1);
    let api = fixture_api(&address).await; // new client, restored account, fresh attempt
    let mut attempt = UploadAttempt::default();
    attempt.set_journal_directory(journal.clone());
    let complete = api
        .resume_upload(
            UploadFile {
                path: &file,
                content_type: "application/octet-stream",
                purpose: "attachment",
                scope: Some(Scope::Conversation(Uuid::nil())),
            },
            &mut attempt,
            CancellationToken::new(),
            Arc::new(|_, _| {}),
        )
        .await
        .unwrap();
    assert_eq!(complete.actual_size, Some(data.len() as u64));
    let nonces = f.nonces.lock().await;
    assert_eq!(nonces[0], nonces[1]);
    assert_eq!(f.puts.lock().await.get(&1), Some(&1));
    assert_eq!(
        f.parts
            .lock()
            .await
            .values()
            .flatten()
            .copied()
            .collect::<Vec<_>>(),
        data
    );
    assert!(std::fs::read_dir(journal).unwrap().next().is_none());
    server.abort();
}

#[tokio::test]
async fn chat_cache_uses_one_request_and_verifies_modern_and_legacy_downloads() {
    use sha2::{Digest, Sha256};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let content = "fixture bytes";
    let size = content.len() as u64;
    let checksum = format!("{:x}", Sha256::digest(content));
    let tag = format!("\"sha256:{checksum}\"");
    let modern = Uuid::new_v4();
    let legacy = Uuid::new_v4();
    let corrupt = Uuid::new_v4();
    let metadata_calls = Arc::new(AtomicUsize::new(0));
    let calls = metadata_calls.clone();
    let app = Router::new()
        .route("/api/v1/uploads/{id}", get(move |Path(id): Path<Uuid>| {
            let checksum = checksum.clone();
            let calls = calls.clone();
            async move {
                assert_eq!(id, legacy);
                calls.fetch_add(1, Ordering::SeqCst);
                axum::Json(json!({
                    "id": id, "state": "ready", "filename": "fixture.jpg",
                    "actual_size": size, "checksum_sha256": checksum
                }))
            }
        }))
        .route("/api/v1/uploads/{id}/content", get(move |Path(id): Path<Uuid>, headers: HeaderMap| {
            let tag = tag.clone();
            async move {
                assert_eq!(headers.get(header::AUTHORIZATION).unwrap(), "Bearer synthetic-transfer-token");
                let mut response_headers = HeaderMap::new();
                if id != legacy {
                    response_headers.insert(header::ETAG, tag.parse().unwrap());
                }
                (response_headers, if id == corrupt { "changed bytes" } else { content })
            }
        }));
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let api = fixture_api(&address).await;
    let attachment = |upload_id, size| Attachment {
        id: Uuid::new_v4(),
        upload_id,
        filename: "fixture.jpg".into(),
        content_type: "image/jpeg".into(),
        size,
        scan_status: String::new(),
        voice: None,
    };
    for (id, expected_metadata_calls) in [(modern, 0), (legacy, 1)] {
        let file = api.cache_chat_attachment(&attachment(id, size), None, CancellationToken::new()).await.unwrap();
        assert_eq!(std::fs::read(file.file.path()).unwrap(), content.as_bytes());
        assert_eq!(metadata_calls.load(Ordering::SeqCst), expected_metadata_calls);
    }
    for (id, length, error) in [(modern, size + 1, "media_size"), (corrupt, size, "media_integrity")] {
        assert_eq!(
            api.cache_chat_attachment(&attachment(id, length), None, CancellationToken::new())
                .await.err().unwrap().code,
            error,
        );
    }
    server.abort();
}

#[tokio::test]
async fn private_download_restart_uses_range_and_rejects_corruption() {
    use sha2::{Digest, Sha256};
    let bytes = vec![31u8; 9 * 1024 * 1024 + 7];
    let id = Uuid::new_v4();
    let owner = Uuid::new_v4();
    let checksum = format!("{:x}", Sha256::digest(&bytes));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let ranges = Arc::new(Mutex::new(Vec::<u64>::new()));
    let data = Arc::new(bytes.clone());
    let metadata = json!({"id":id,"state":"ready","filename":"transfer.bin","actual_size":bytes.len(),"checksum_sha256":checksum,"voice":null,"detected_content_type":"application/octet-stream"});
    let sent = Arc::new(tokio::sync::Notify::new());
    let observe = sent.clone();
    let seen = ranges.clone();
    let content = data.clone();
    let app = Router::new()
        .route(
            "/api/v1/users/me",
            get(move || async move {
                axum::Json(json!({"id":owner,"username":"fixture","display_name":"Fixture"}))
            }),
        )
        .route(
            "/api/v1/uploads/{id}",
            get(move || {
                let m = metadata.clone();
                async move { axum::Json(m) }
            }),
        )
        .route(
            "/api/v1/uploads/{id}/content",
            get(move |headers: HeaderMap| {
                let data = content.clone();
                let ranges = seen.clone();
                let sent = observe.clone();
                async move {
                    let offset = headers
                        .get(header::RANGE)
                        .map(|v| {
                            v.to_str()
                                .unwrap()
                                .trim_start_matches("bytes=")
                                .trim_end_matches('-')
                                .parse::<u64>()
                                .unwrap()
                        })
                        .unwrap_or(0);
                    let first = {
                        let mut ranges = ranges.lock().await;
                        ranges.push(offset);
                        ranges.len() == 1
                    };
                    if offset == 0 && first {
                        let length = data.len();
                        let (sender, receiver) =
                            tokio::sync::mpsc::channel::<Result<Bytes, std::io::Error>>(1);
                        tokio::spawn(async move {
                            sender
                                .send(Ok(Bytes::copy_from_slice(&data[..8 * 1024 * 1024])))
                                .await
                                .unwrap();
                            sent.notify_one();
                            tokio::time::sleep(Duration::from_secs(30)).await;
                        });
                        let stream = futures_util::stream::unfold(receiver, |mut r| async move {
                            r.recv().await.map(|b| (b, r))
                        });
                        axum::response::Response::builder()
                            .status(200)
                            .header(header::CONTENT_LENGTH, length)
                            .body(Body::from_stream(stream))
                            .unwrap()
                    } else {
                        axum::response::Response::builder()
                            .status(206)
                            .header(
                                header::CONTENT_RANGE,
                                format!("bytes {offset}-{}/{}", data.len() - 1, data.len()),
                            )
                            .header(header::CONTENT_LENGTH, data.len() - offset as usize)
                            .body(Body::from(data[offset as usize..].to_vec()))
                            .unwrap()
                    }
                }
            }),
        );
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let root = tempfile::tempdir().unwrap();
    let path = root.path().to_path_buf();
    let directory = path.clone();
    let api = fixture_api(&address).await;
    let cancel = CancellationToken::new();
    let stop = cancel.clone();
    let (committed, ready) = tokio::sync::oneshot::channel();
    let signal = Arc::new(std::sync::Mutex::new(Some(committed)));
    let task = tokio::spawn(async move {
        api.download_resumable_file(
            id,
            &directory,
            stop,
            Arc::new(move |n, _| {
                if n >= 8 * 1024 * 1024 {
                    if let Some(s) = signal.lock().unwrap().take() {
                        let _ = s.send(());
                    }
                }
            }),
        )
        .await
    });
    tokio::time::timeout(Duration::from_secs(10), ready)
        .await
        .unwrap()
        .unwrap();
    // The callback reports received bytes, not a durable checkpoint. Wait for
    // the journal to commit the 8 MiB before cancelling, otherwise the resume
    // may legitimately restart from the last committed offset.
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        let committed = std::fs::read_dir(&path)
            .unwrap()
            .filter_map(|entry| {
                let entry = entry.ok()?;
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if !(name.starts_with(".download-") && name.ends_with(".json")) {
                    return None;
                }
                let bytes = std::fs::read(entry.path()).ok()?;
                serde_json::from_slice::<serde_json::Value>(&bytes)
                    .ok()?
                    .get("committed")?
                    .as_u64()
            })
            .max()
            .unwrap_or(0);
        if committed >= 8 * 1024 * 1024 {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "partial download checkpoint was not committed"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    cancel.cancel();
    assert_eq!(task.await.unwrap().err().unwrap().code, "cancelled");
    let api = fixture_api(&address).await;
    let result = api
        .download_resumable_file(id, &path, CancellationToken::new(), Arc::new(|_, _| {}))
        .await
        .unwrap();
    assert_eq!(std::fs::read(result.file.path()).unwrap(), bytes);
    assert_eq!(*ranges.lock().await, vec![0, 8 * 1024 * 1024]);
    assert_eq!(result.bytes, 9 * 1024 * 1024 + 7);
    // Keep the first returned verified file alive while a second transfer uses
    // the same account/object identity; their final paths must be independent.
    let second = api
        .download_resumable_file(id, &path, CancellationToken::new(), Arc::new(|_, _| {}))
        .await
        .unwrap();
    assert_ne!(result.file.path(), second.file.path());
    assert_eq!(std::fs::read(result.file.path()).unwrap(), bytes);
    assert_eq!(std::fs::read(second.file.path()).unwrap(), bytes);
    server.abort();
}

#[tokio::test]
async fn discard_clears_local_journal_when_remote_is_offline() {
    let api = fixture_api("127.0.0.1:9").await;
    let root = tempfile::tempdir().unwrap();
    let journal = root.path().join("resume.json");
    std::fs::write(&journal, b"synthetic nonsecret journal").unwrap();
    let mut attempt = UploadAttempt::default();
    attempt.multipart = Some(Uuid::new_v4());
    attempt.multipart_nonce = Some(Uuid::new_v4());
    attempt.journal = Some(journal.clone());
    assert!(api.cancel_upload_attempt(&mut attempt).await.is_err());
    assert!(!journal.exists());
    assert!(attempt.multipart.is_none() && attempt.multipart_nonce.is_none());
}

#[tokio::test]
#[ignore = "requires the explicitly configured isolated real FastAPI/MinIO fixture"]
async fn real_fastapi_minio_rust_transfer_roundtrip() {
    let endpoint = std::env::var("FLINT_TEST_API").expect("isolated fixture URL required");
    assert!(endpoint.starts_with("http://127.0.0.1:8000/"));
    let mut endpoints = Endpoints::new(&endpoint, true).unwrap();
    endpoints.storage_origin = Url::parse("http://minio-test:9000/").unwrap();
    let api = ApiClient::new(endpoints, Arc::new(MemoryVault::default())).unwrap();
    let username = format!("transfer.{}", &Uuid::new_v4().simple().to_string()[..12]);
    let user = api
        .authenticate(
            &username,
            "Owned-test-only-Passphrase-761!",
            Some("Transfer fixture"),
        )
        .await
        .unwrap();
    let server: Value = api
        .mutate(
            Method::POST,
            "servers",
            Some(json!({"name":"Transfer fixture"})),
        )
        .await
        .unwrap();
    let channel: Value = api
        .mutate(
            Method::POST,
            &format!("servers/{}/channels", server["id"].as_str().unwrap()),
            Some(json!({"type":"text","name":"files"})),
        )
        .await
        .unwrap();
    let channel = Uuid::parse_str(channel["id"].as_str().unwrap()).unwrap();
    let root = tempfile::tempdir().unwrap();
    let selected = root.path().join("transfer.bin");
    let bytes = vec![83u8; 19 * 1024 * 1024 + 31];
    tokio::fs::write(&selected, &bytes).await.unwrap();
    let mut attempt = UploadAttempt::default();
    attempt.set_journal_directory(root.path().join(user.id.to_string()));
    let uploaded = api
        .resume_upload(
            UploadFile {
                path: &selected,
                content_type: "application/octet-stream",
                purpose: "attachment",
                scope: Some(Scope::Channel(channel)),
            },
            &mut attempt,
            CancellationToken::new(),
            Arc::new(|_, _| {}),
        )
        .await
        .unwrap();
    assert_eq!(uploaded.scan_status, "not_scanned");
    assert_eq!(uploaded.actual_size, Some(bytes.len() as u64));
    tokio::fs::write(&selected, &bytes[..1024 * 1024])
        .await
        .unwrap();
    let small = api
        .upload_file(
            &selected,
            "application/octet-stream",
            "attachment",
            Some(Scope::Channel(channel)),
            CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(small.actual_size, Some(1024 * 1024));
    let downloaded = api
        .download_resumable_file(
            uploaded.id,
            &root.path().join("downloads"),
            CancellationToken::new(),
            Arc::new(|_, _| {}),
        )
        .await
        .unwrap();
    assert_eq!(
        tokio::fs::read(downloaded.file.path()).await.unwrap(),
        bytes
    );
}

#[tokio::test]
async fn resumable_download_rejects_wrong_whole_sha_and_resets_checkpoint() {
    let id = Uuid::new_v4();
    let owner = Uuid::new_v4();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let metadata = json!({"id":id,"state":"ready","filename":"bad.bin","actual_size":3,"checksum_sha256":"0".repeat(64),"voice":null,"detected_content_type":"application/octet-stream"});
    let app = Router::new()
        .route(
            "/api/v1/users/me",
            get(move || async move {
                axum::Json(json!({"id":owner,"username":"fixture","display_name":"Fixture"}))
            }),
        )
        .route(
            "/api/v1/uploads/{id}",
            get(move || {
                let m = metadata.clone();
                async move { axum::Json(m) }
            }),
        )
        .route(
            "/api/v1/uploads/{id}/content",
            get(|| async { Body::from("bad") }),
        );
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let api = fixture_api(&address).await;
    let root = tempfile::tempdir().unwrap();
    let error = api
        .download_resumable_file(
            id,
            root.path(),
            CancellationToken::new(),
            Arc::new(|_, _| {}),
        )
        .await
        .err()
        .unwrap();
    assert_eq!(error.code, "media_integrity");
    for file in std::fs::read_dir(root.path()).unwrap() {
        let file = file.unwrap();
        if file.path().extension().is_some_and(|e| e == "part") {
            assert_eq!(file.metadata().unwrap().len(), 0);
        }
        if file.path().extension().is_some_and(|e| e == "json") {
            let metadata: Value =
                serde_json::from_slice(&std::fs::read(file.path()).unwrap()).unwrap();
            assert_eq!(metadata["committed"], 0);
        }
    }
    server.abort();
}
