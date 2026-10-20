//! Real loopback HTTP with an explicitly advanced Tokio transport clock.
use super::*;
use crate::network::vault::MemoryVault;
use axum::{
    response::IntoResponse,
    routing::{get, post},
    Router,
};
use std::sync::atomic::AtomicUsize;

struct Fixture {
    api: ApiClient,
    posts: Arc<AtomicUsize>,
    prepares: Arc<AtomicUsize>,
    stores: Arc<AtomicUsize>,
    entered: Arc<tokio::sync::Notify>,
    release: tokio::sync::watch::Sender<bool>,
    server: tokio::task::JoinHandle<()>,
    root: tempfile::TempDir,
    id: Uuid,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.server.abort();
    }
}
impl Fixture {
    async fn new(status: u16, pending: bool) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}/", listener.local_addr().unwrap());
        let id = Uuid::new_v4();
        let posts = Arc::new(AtomicUsize::new(0));
        let prepares = Arc::new(AtomicUsize::new(0));
        let stores = Arc::new(AtomicUsize::new(0));
        let prepared = json!({"id":id,"upload_method":"POST","upload_url":format!("{base}storage"),"upload_fields":{}});
        let prepare_count = prepares.clone();
        let storage_count = stores.clone();
        let entered = Arc::new(tokio::sync::Notify::new());
        let (release, _) = tokio::sync::watch::channel(false);
        let (count, notice, gate) = (posts.clone(), entered.clone(), release.clone());
        let value = json!({"id":id,"state":"ready","filename":"owned.bin"});
        let ready = value.clone();
        let app = Router::new()
            .route("/api/v1/uploads/prepare",post(move || {
                let (count,value)=(prepare_count.clone(),prepared.clone());async move {count.fetch_add(1,Ordering::SeqCst);axum::Json(value)}
            }))
            .route("/storage",post(move |_:axum::body::Bytes| {
                let count=storage_count.clone();async move {count.fetch_add(1,Ordering::SeqCst);StatusCode::NO_CONTENT}
            }))
            .route("/api/v1/uploads/{id}/complete", post(move || {
                let (count, notice, gate, mut value) = (count.clone(), notice.clone(), gate.clone(), value.clone());
                async move {
                    let previous=count.fetch_add(1, Ordering::SeqCst);
                    if status==401 && previous==0 {
                        return (StatusCode::UNAUTHORIZED, axum::Json(json!({}))).into_response();
                    }
                    notice.notify_one();
                    let mut released=gate.subscribe();
                    while !*released.borrow_and_update() { released.changed().await.unwrap(); }
                    if pending { value["state"] = "verifying".into(); }
                    if status==0 {
                        return axum::response::Response::builder().status(200)
                            .body(axum::body::Body::from_stream(futures_util::stream::iter([
                                Err::<String,_>(std::io::Error::new(std::io::ErrorKind::ConnectionReset,"owned fixture disconnected after POST"))
                            ]))).unwrap();
                    }
                    (StatusCode::from_u16(if status==401 {200} else {status}).unwrap(), axum::Json(value)).into_response()
                }
            }))
            .route("/api/v1/auth/refresh", post(||async {
                axum::Json(json!({"access_token":"synthetic-renewed-completion", "expires_in":900,"session":{}}))
            }))
            .route("/api/v1/uploads/{id}", get(move || { let value=ready.clone(); async move { axum::Json(value) } }));
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        let mut endpoints = Endpoints::new(&(base.clone() + "api/v1/"), true).unwrap();
        endpoints.storage_origin = Url::parse(&base).unwrap();
        let api = ApiClient::new(endpoints, Arc::new(MemoryVault::default())).unwrap();
        api.state.lock().await.token = Some("synthetic-completion-token".into());
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("owned.bin"), b"owned fixture").unwrap();
        Self {
            api,
            posts,
            prepares,
            stores,
            entered,
            release,
            server,
            root,
            id,
        }
    }
    fn attempt(&self) -> UploadAttempt {
        UploadAttempt {
            stored: true,
            prepared: Some(PreparedUpload {
                id: self.id,
                upload_url: self.api.endpoints.storage_origin.to_string(),
                upload_method: "POST".into(),
                upload_fields: Default::default(),
            }),
            ..Default::default()
        }
    }
    async fn send(
        &self,
        attempt: &mut UploadAttempt,
        cancel: CancellationToken,
    ) -> Result<Upload, ApiError> {
        self.api
            .resume_upload(
                UploadFile {
                    path: &self.root.path().join("owned.bin"),
                    content_type: "application/octet-stream",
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
async fn complete_survives_ordinary_30s_timeout_but_enforces_300s() {
    for seconds in [1, 31, 299, 301] {
        let f = Fixture::new(200, false).await;
        let mut attempt = f.attempt();
        let operation = f.send(&mut attempt, CancellationToken::new());
        tokio::pin!(operation);
        tokio::select! { _=f.entered.notified()=>{}, result=&mut operation=>panic!("early result: {:?}",result.err()) }
        tokio::time::pause();
        tokio::time::advance(Duration::from_secs(seconds)).await;
        // Poll the actual request timeout while the server remains gated.
        if seconds > 300 {
            assert_eq!(operation.await.err().unwrap().code, "network");
            tokio::time::resume();
        } else {
            assert!(futures_util::poll!(&mut operation).is_pending());
            tokio::time::resume();
            f.release.send_replace(true);
            assert_eq!(operation.await.unwrap().state, "ready");
        }
        assert_eq!(f.posts.load(Ordering::SeqCst), 1);
    }
}

#[tokio::test]
async fn uncertain_complete_retry_reconciles_get_without_reposting_or_reuploading() {
    let f = Fixture::new(504, false).await;
    let mut attempt = f.attempt();
    f.release.send_replace(true);
    assert_eq!(
        f.send(&mut attempt, CancellationToken::new())
            .await
            .err()
            .unwrap()
            .status,
        504
    );
    f.release.send_replace(true);
    assert_eq!(
        f.send(&mut attempt, CancellationToken::new())
            .await
            .unwrap()
            .state,
        "ready"
    );
    assert_eq!(
        f.posts.load(Ordering::SeqCst),
        1,
        "ambiguous POST must never be repeated"
    );
}

#[tokio::test]
async fn cancellation_and_logout_during_complete_do_not_cross_accounts() {
    for logout in [false, true] {
        let f = Fixture::new(200, false).await;
        let mut attempt = f.attempt();
        let cancel = CancellationToken::new();
        {
            let operation = f.send(&mut attempt, cancel.clone());
            tokio::pin!(operation);
            tokio::select! {_=f.entered.notified()=>{}, _=&mut operation=>panic!("not gated")}
            if logout {
                f.api.begin_logout(false).await.unwrap();
            } else {
                cancel.cancel();
            }
            assert_eq!(operation.await.err().unwrap().code, "cancelled");
        }
        if logout {
            f.api.state.lock().await.token = Some("synthetic-different-account".into());
            assert_eq!(
                f.send(&mut attempt, CancellationToken::new())
                    .await
                    .err()
                    .unwrap()
                    .code,
                "upload_session"
            );
        } else {
            f.release.send_replace(true);
            assert_eq!(
                f.send(&mut attempt, CancellationToken::new())
                    .await
                    .unwrap()
                    .state,
                "ready"
            );
        }
        assert_eq!(f.posts.load(Ordering::SeqCst), 1);
    }
}

#[tokio::test]
async fn verification_pending_uses_get_and_keeps_one_complete() {
    let f = Fixture::new(200, true).await;
    let mut attempt = f.attempt();
    f.release.send_replace(true);
    assert_eq!(
        f.send(&mut attempt, CancellationToken::new())
            .await
            .unwrap()
            .state,
        "ready"
    );
    assert_eq!(f.posts.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn explicit_401_refresh_keeps_file_client_and_300s_deadline() {
    let f = Fixture::new(401, false).await;
    let mut attempt = f.attempt();
    let operation = f.send(&mut attempt, CancellationToken::new());
    tokio::pin!(operation);
    tokio::select! {_=f.entered.notified()=>{}, result=&mut operation=>panic!("auth retry failed: {:?}",result.err())}
    assert_eq!(f.posts.load(Ordering::SeqCst), 2);
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(31)).await;
    assert!(futures_util::poll!(&mut operation).is_pending());
    tokio::time::resume();
    f.release.send_replace(true);
    assert_eq!(operation.await.unwrap().state, "ready");
    assert_eq!(
        f.api.access_token().await.unwrap(),
        "synthetic-renewed-completion"
    );
}
#[tokio::test]
async fn lost_connection_after_post_reconciles_known_id_without_duplicate() {
    let f = Fixture::new(0, false).await;
    let mut attempt = f.attempt();
    f.release.send_replace(true);
    assert_eq!(
        f.send(&mut attempt, CancellationToken::new())
            .await
            .err()
            .unwrap()
            .code,
        "network"
    );
    assert_eq!(
        f.posts.load(Ordering::SeqCst),
        1,
        "no automatic transport retry"
    );
    assert_eq!(
        f.send(&mut attempt, CancellationToken::new())
            .await
            .unwrap()
            .state,
        "ready"
    );
    assert_eq!(f.posts.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn full_small_upload_uncertain_complete_never_duplicates_prepare_storage_or_completion() {
    let f = Fixture::new(504, false).await;
    let mut attempt = UploadAttempt::default();
    f.release.send_replace(true);
    assert_eq!(
        f.send(&mut attempt, CancellationToken::new())
            .await
            .err()
            .unwrap()
            .status,
        504
    );
    assert_eq!(
        f.send(&mut attempt, CancellationToken::new())
            .await
            .unwrap()
            .state,
        "ready"
    );
    assert_eq!(f.prepares.load(Ordering::SeqCst), 1);
    assert_eq!(f.stores.load(Ordering::SeqCst), 1);
    assert_eq!(f.posts.load(Ordering::SeqCst), 1);
}
