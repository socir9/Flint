//! Local HTTP regressions for the inline friends/request actions.
use super::*;
use crate::network::{endpoints::Endpoints, vault::MemoryVault};
use axum::{
    body::Bytes,
    http::{Method, StatusCode, Uri},
    response::IntoResponse,
};
use std::sync::Mutex;

struct Fixture {
    worker: Worker,
    writes: Arc<Mutex<Vec<String>>>,
    updates: Arc<Mutex<Vec<Update>>>,
    fail: Arc<std::sync::atomic::AtomicBool>,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.task.abort();
    }
}
async fn fixture() -> Fixture {
    let writes = Arc::new(Mutex::new(Vec::new()));
    let fail = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let seen = writes.clone();
    let failure = fail.clone();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let router = axum::Router::new().fallback(axum::routing::any(move |method: Method, uri: Uri, _body: Bytes| {
        let seen = seen.clone(); let failure = failure.clone();
        async move {
            if method == Method::POST {
                seen.lock().unwrap().push(uri.path().into());
                if failure.load(std::sync::atomic::Ordering::SeqCst) {
                    return (StatusCode::SERVICE_UNAVAILABLE, axum::Json(json!({"error":{"code":"unavailable","message":"Synthetic request failure"}}))).into_response();
                }
                return axum::Json(json!({})).into_response();
            }
            axum::Json(json!({"items":[], "next_cursor":null})).into_response()
        }
    }));
    let task = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    let api = Arc::new(
        ApiClient::new(
            Endpoints::new(&format!("http://{address}/api/v1/"), true).unwrap(),
            Arc::new(MemoryVault::default()),
        )
        .unwrap(),
    );
    let updates = Arc::new(Mutex::new(Vec::new()));
    let output = updates.clone();
    let worker = Worker::new(
        api,
        Arc::new(move |update| output.lock().unwrap().push(update)),
    );
    Fixture {
        worker,
        writes,
        updates,
        fail,
        task,
    }
}

#[tokio::test]
async fn requests_respond_directly_and_refresh_without_a_detail_dialog() {
    let mut f = fixture().await;
    let id = Uuid::from_u128(10);
    for (action, endpoint) in [("Accept", "accept"), ("Decline", "reject")] {
        f.worker.dialog = Dialog {
            kind: "requests".into(),
            rows: vec![json!({"id":id,"direction":"incoming","state":"pending"})],
            ..Default::default()
        };
        f.worker
            .dialog_action(action, &id.to_string(), "")
            .await
            .unwrap();
        assert_eq!(
            f.writes.lock().unwrap().last().unwrap(),
            &format!("/api/v1/friends/requests/{id}/{endpoint}")
        );
        assert_eq!(f.worker.dialog.kind, "requests");
        assert!(f.worker.dialog.rows.is_empty());
        assert!(f.updates.lock().unwrap().iter().all(
            |update| !matches!(update, Update::Dialog(dialog) if dialog.kind == "request-command")
        ));
    }
}

#[tokio::test]
async fn outgoing_resolved_missing_and_malformed_request_actions_never_write() {
    let mut f = fixture().await;
    let id = Uuid::from_u128(11);
    for (direction, state, target) in [
        ("outgoing", "pending", id.to_string()),
        ("incoming", "accepted", id.to_string()),
        ("incoming", "pending", Uuid::from_u128(12).to_string()),
        ("incoming", "pending", "invalid".into()),
    ] {
        f.worker.dialog = Dialog {
            kind: "requests".into(),
            rows: vec![json!({"id":id,"direction":direction,"state":state})],
            ..Default::default()
        };
        for action in ["Accept", "Decline"] {
            assert!(f.worker.dialog_action(action, &target, "").await.is_err());
            assert!(f.writes.lock().unwrap().is_empty());
        }
    }
}

#[tokio::test]
async fn failed_inline_request_preserves_the_list_for_retry() {
    let mut f = fixture().await;
    let id = Uuid::from_u128(13);
    f.worker.dialog = Dialog {
        kind: "requests".into(),
        rows: vec![json!({"id":id,"direction":"incoming","state":"pending"})],
        ..Default::default()
    };
    f.fail.store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(
        f.worker
            .dialog_action("Accept", &id.to_string(), "")
            .await
            .is_err()
    );
    assert_eq!(f.worker.dialog.rows.len(), 1);
    assert_eq!(f.worker.dialog.kind, "requests");
    f.fail.store(false, std::sync::atomic::Ordering::SeqCst);
    f.worker
        .dialog_action("Accept", &id.to_string(), "")
        .await
        .unwrap();
    assert!(f.worker.dialog.rows.is_empty());
}

#[tokio::test]
async fn adding_a_friend_keeps_search_open_and_removes_the_sent_result() {
    let mut f = fixture().await;
    let id = Uuid::from_u128(14);
    f.worker.dialog = Dialog {
        kind: "user-search".into(),
        field: "alex".into(),
        rows: vec![json!({"id":id,"display_name":"Alex"})],
        ..Default::default()
    };
    f.worker.dialog_row(id).await.unwrap();
    assert_eq!(f.worker.dialog.kind, "user-search");
    assert_eq!(f.worker.dialog.field, "alex");
    assert!(f.worker.dialog.rows.is_empty());
    assert!(f.worker.dialog.description.contains("Friend request sent"));
    assert!(f.worker.dialog.preserve_fields);
    assert!(
        !f.updates
            .lock()
            .unwrap()
            .iter()
            .any(|update| matches!(update, Update::CloseDialog))
    );
    assert!(
        f.worker.dialog_row(id).await.is_err(),
        "A stale Add click sent another request"
    );
    assert_eq!(f.writes.lock().unwrap().len(), 1);
}
