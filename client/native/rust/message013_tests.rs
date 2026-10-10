use super::*;
use crate::network::{endpoints::Endpoints, vault::MemoryVault};
use axum::{
    body::Bytes,
    http::{Method, StatusCode, Uri},
    response::IntoResponse,
};
use std::sync::Mutex;

#[derive(Clone, Debug)]
struct Request {
    method: Method,
    path: String,
    body: Value,
}
struct Fixture {
    worker: Worker,
    requests: Arc<Mutex<Vec<Request>>>,
    updates: Arc<Mutex<Vec<Update>>>,
    canonical: Arc<Mutex<Value>>,
    fail: Arc<std::sync::atomic::AtomicBool>,
    delay: Arc<std::sync::atomic::AtomicBool>,
    entered: Arc<tokio::sync::Notify>,
    release: Arc<tokio::sync::Notify>,
    task: tokio::task::JoinHandle<()>,
    id: Uuid,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn fixture() -> Fixture {
    let id = Uuid::from_u128(10);
    let user = Uuid::from_u128(1);
    let scope = Uuid::from_u128(2);
    let canonical = Arc::new(Mutex::new(
        json!({"id":id,"author_id":user,"direct_conversation_id":scope,"content":"Original message","created_at":"2026-10-09T10:00:00Z","reactions":[],"reactions_revision":0}),
    ));
    let requests = Arc::new(Mutex::new(Vec::new()));
    let fail = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let delay = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let entered = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let delayed = delay.clone();
    let started = entered.clone();
    let gate = release.clone();
    let records = requests.clone();
    let message = canonical.clone();
    let failure = fail.clone();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let router=axum::Router::new().fallback(axum::routing::any(move |method:Method,uri:Uri,body:Bytes| {
        let records=records.clone();let message=message.clone();let failure=failure.clone();
        let delayed=delayed.clone();let started=started.clone();let gate=gate.clone();
        async move {
            let value=serde_json::from_slice(&body).unwrap_or(Value::Null);
            records.lock().unwrap().push(Request {method:method.clone(),path:uri.path().into(),body:value.clone()});
            if method==Method::POST && uri.path().ends_with("/messages") && delayed.swap(false,std::sync::atomic::Ordering::SeqCst) {
                started.notify_one();gate.notified().await;
            }
            if failure.load(std::sync::atomic::Ordering::SeqCst) && method != Method::GET {
                return (StatusCode::FORBIDDEN,axum::Json(json!({"error":{"code":"permission_denied","message":"Synthetic permission failure"}}))).into_response();
            }
            if uri.path().contains("/reactions/") && method == Method::DELETE {
                let mut current=message.lock().unwrap();current["reactions"]=json!([]);current["reactions_revision"]=json!(2);
                return StatusCode::NO_CONTENT.into_response();
            }
            let mut current=message.lock().unwrap();
            if uri.path().ends_with("/read-state") {return axum::Json(json!({"unread_count":0,"last_read_message_id":null})).into_response();}
            if method==Method::POST && uri.path().ends_with("/messages") {current["content"]=value["content"].clone();}
            if uri.path().ends_with("/reactions") && method == Method::POST {
                current["reactions"]=json!([{"emoji":value["emoji"],"user_id":user,"created_at":"2026-10-09T10:00:00Z"}]);
                current["reactions_revision"]=json!(1);
                return axum::Json(current["reactions"][0].clone()).into_response();
            }
            if method == Method::PATCH {current["content"]=value["content"].clone();}
            if method == Method::DELETE {current["is_deleted"]=json!(true);current["content"]=Value::Null;}
            if method == Method::GET && uri.path().ends_with("/messages") {
                return axum::Json(json!({"items":[current.clone()],"next_cursor":null})).into_response();
            }
            axum::Json(current.clone()).into_response()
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
    let seen = updates.clone();
    let mut worker = Worker::new(
        api,
        Arc::new(move |update| seen.lock().unwrap().push(update)),
    );
    worker.state.user = Some(User {
        id: user,
        ..Default::default()
    });
    worker.state.scope = Some(Scope::Conversation(scope));
    worker.state.messages =
        vec![serde_json::from_value(canonical.lock().unwrap().clone()).unwrap()];
    worker
        .state
        .profiles
        .insert(user, worker.state.user.clone().unwrap());
    Fixture {
        worker,
        requests,
        updates,
        canonical,
        fail,
        delay,
        entered,
        release,
        task,
        id,
    }
}

#[tokio::test]
async fn delete_requires_confirmation_before_any_server_mutation() {
    let mut f = fixture().await;
    f.worker.message_action(f.id, "menu").await.unwrap();
    f.worker.dialog_action("Delete", "", "").await.unwrap();
    assert!(
        f.requests.lock().unwrap().is_empty(),
        "opening Delete already deleted the message"
    );
    assert_eq!(f.worker.dialog.kind, "delete-message");
    f.worker.dialog_action("Cancel", "", "").await.unwrap();
    assert!(f.requests.lock().unwrap().is_empty());
    f.worker.message_action(f.id, "menu").await.unwrap();
    f.worker.dialog_action("Delete", "", "").await.unwrap();
    f.worker
        .dialog_action("Delete message", "", "")
        .await
        .unwrap();
    assert_eq!(
        f.requests
            .lock()
            .unwrap()
            .iter()
            .filter(|r| r.method == Method::DELETE)
            .count(),
        1
    );
    assert!(f.worker.state.messages[0].is_deleted);
}

#[tokio::test]
async fn supported_multicodepoint_reaction_toggles_mine_and_reads_canonical_state() {
    let mut f = fixture().await;
    f.worker.message_action(f.id, "reaction:❤️").await.unwrap();
    assert!(f.updates.lock().unwrap().iter().any(|update| matches!(
        update, Update::ReactionUsed { user, emoji, .. } if *user == Uuid::from_u128(1) && emoji == "❤️"
    )));
    assert_eq!(f.worker.state.messages[0].reactions[0]["emoji"], "❤️");
    assert_eq!(f.requests.lock().unwrap()[0].body["emoji"], "❤️");
    f.worker.message_action(f.id, "reaction:❤️").await.unwrap();
    assert!(f.worker.state.messages[0].reactions.is_empty());
    assert!(
        f.requests.lock().unwrap().iter().any(
            |r| r.method == Method::DELETE && r.path.ends_with("/reactions/%E2%9D%A4%EF%B8%8F")
        ),
        "remove did not preserve the full Unicode emoji in its encoded path"
    );
    f.fail.store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(f.worker.message_action(f.id, "reaction:👍").await.is_err());
    assert!(
        f.worker.state.messages[0].reactions.is_empty(),
        "failed reaction was shown optimistically"
    );
    assert_eq!(
        f.updates
            .lock()
            .unwrap()
            .iter()
            .filter(|update| matches!(update, Update::ReactionUsed { .. }))
            .count(),
        1,
        "Removing or failing a reaction must not change recent additions"
    );
}

#[tokio::test]
async fn direct_edit_opens_inline_and_unsupported_actions_do_not_fake_success() {
    let mut f = fixture().await;
    f.worker.message_action(f.id, "Edit").await.unwrap();
    assert!(f.updates.lock().unwrap().iter().any(
        |u| matches!(u,Update::Dialog(d) if d.kind=="inline-edit" && d.field=="Original message")
    ));
    f.worker.message_action(f.id, "menu").await.unwrap();
    let error = f.worker.dialog_action("Forward", "", "").await.unwrap_err();
    assert_eq!(error.code, "unavailable");
    assert!(f.requests.lock().unwrap().is_empty());
    f.worker.dialog_action("View source", "", "").await.unwrap();
    assert_eq!(f.worker.dialog.kind, "message-source");
    assert!(f.worker.dialog.read_only);
    assert_eq!(f.worker.dialog.field, "Original message");
}

#[tokio::test]
async fn failed_inline_edit_keeps_original_and_another_author_cannot_patch_it() {
    let mut f = fixture().await;
    f.fail.store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(f.worker.edit_message(f.id, "Changed text").await.is_err());
    assert_eq!(
        f.worker.state.messages[0].content.as_deref(),
        Some("Original message")
    );
    assert!(f.updates.lock().unwrap().iter().any(|u|matches!(u,Update::Dialog(d) if d.kind=="inline-edit-result" && d.field=="Changed text" && !d.description.is_empty())));
    f.fail.store(false, std::sync::atomic::Ordering::SeqCst);
    f.worker.edit_message(f.id, "Changed text").await.unwrap();
    assert_eq!(
        f.worker.state.messages[0].content.as_deref(),
        Some("Changed text")
    );
    let requests = f.requests.lock().unwrap().len();
    f.worker.state.user.as_mut().unwrap().id = Uuid::from_u128(99);
    let error = f
        .worker
        .edit_message(f.id, "Another user's edit")
        .await
        .unwrap_err();
    assert_eq!(error.code, "permission");
    assert_eq!(
        f.requests.lock().unwrap().len(),
        requests,
        "unauthorized edit reached the API"
    );
}

#[tokio::test]
async fn stale_scoped_edit_and_reaction_commands_do_not_mutate_another_destination() {
    let mut f = fixture().await;
    let scope = f.worker.state.scope.unwrap();
    let user = f.worker.state.user.as_ref().unwrap().id;
    let (events, _) = mpsc::channel(4);
    for (actor, epoch, target) in [
        (Uuid::from_u128(99), 0, scope),
        (user, 1, scope),
        (user, 0, Scope::Conversation(Uuid::from_u128(99))),
    ] {
        for command in [
            Command::EditMessage {
                message: f.id,
                content: "Stale edit".into(),
            },
            Command::MessageAction {
                message: f.id,
                action: "reaction:❤️".into(),
            },
        ] {
            f.worker
                .command(
                    Command::Scoped {
                        user: actor,
                        epoch,
                        scope: target,
                        command: Box::new(command),
                    },
                    events.clone(),
                )
                .await
                .unwrap();
        }
    }
    assert!(f.requests.lock().unwrap().is_empty());
    assert_eq!(
        f.worker.state.messages[0].content.as_deref(),
        Some("Original message")
    );
}

#[tokio::test]
async fn realtime_reactions_use_canonical_state_and_ignore_older_revisions() {
    let mut f = fixture().await;
    let mut canonical = f.canonical.lock().unwrap().clone();
    canonical["reactions_revision"] = json!(3);
    canonical["reactions"] = json!([{"emoji":"❤️","user_id":Uuid::from_u128(1)},{"emoji":"❤️","user_id":Uuid::from_u128(2)}]);
    let event = |message: Value, sequence| {
        realtime::Event::Envelope(
            0,
            realtime::Envelope {
                version: 1,
                event_id: Uuid::new_v4(),
                kind: "reaction.added".into(),
                sequence,
                occurred_at: "2026-10-09T10:00:00Z".into(),
                data: json!({"message":message}),
            },
        )
    };
    f.worker.event(event(canonical.clone(), 1)).await;
    assert_eq!(f.worker.state.messages[0].reactions.len(), 2);
    canonical["reactions_revision"] = json!(2);
    canonical["reactions"] = json!([]);
    f.worker.event(event(canonical.clone(), 2)).await;
    assert_eq!(
        f.worker.state.messages[0].reactions.len(),
        2,
        "old reaction event replaced current counts"
    );
    canonical["reactions_revision"] = json!(4);
    canonical["reactions"] = json!([{"emoji":"❤️","user_id":Uuid::from_u128(2)}]);
    f.worker.event(event(canonical, 3)).await;
    assert_eq!(f.worker.state.messages[0].reactions.len(), 1);
    let requests = f.requests.lock().unwrap();
    assert!(
        requests
            .iter()
            .all(|r| r.method == Method::GET && r.path.ends_with("/read-state")),
        "canonical reaction event fetched message content instead of using its snapshot: {requests:?}"
    );
    assert_eq!(
        requests.len(),
        3,
        "realtime events did not refresh authoritative read counters"
    );
}

#[tokio::test]
async fn delayed_http_send_emits_exact_scoped_ack_then_next_send_posts_only_new_content() {
    let mut f = fixture().await;
    f.delay.store(true, std::sync::atomic::Ordering::SeqCst);
    f.worker.state.draft = "First".into();
    let (events, _) = mpsc::channel(4);
    let updates = f.updates.clone();
    let entered = f.entered.clone();
    let release = f.release.clone();
    let check = async move {
        tokio::time::timeout(std::time::Duration::from_secs(3), entered.notified())
            .await
            .expect("delayed POST did not begin");
        assert!(
            !updates
                .lock()
                .unwrap()
                .iter()
                .any(|u| matches!(u, Update::Sent { .. })),
            "ACK was emitted before HTTP completed"
        );
        release.notify_one();
    };
    let (result, ()) = tokio::join!(
        f.worker
            .command(Command::Send("First".into()), events.clone()),
        check
    );
    result.unwrap();
    assert!(f.updates.lock().unwrap().iter().any(|u|matches!(u,Update::Sent {user,epoch,scope,content} if *user==Uuid::from_u128(1) && *epoch==0 && *scope==Scope::Conversation(Uuid::from_u128(2)) && content=="First")));
    assert_eq!(f.worker.state.draft, "");
    // The actual UI ACK regression supplies this prefix-free watched draft.
    f.worker
        .command(Command::Draft("next".into()), events.clone())
        .await
        .unwrap();
    f.worker
        .command(Command::Send("next".into()), events)
        .await
        .unwrap();
    let posted = f
        .requests
        .lock()
        .unwrap()
        .iter()
        .filter(|r| r.method == Method::POST && r.path.ends_with("/messages"))
        .map(|r| r.body["content"].as_str().unwrap().to_string())
        .collect::<Vec<_>>();
    assert_eq!(posted, vec!["First", "next"]);
}
