//! Real controller commands through an owned HTTP fixture. No GUI or devices.
use super::*;
use crate::network::{endpoints::Endpoints, vault::MemoryVault};
use axum::{
    Router,
    extract::{Query, State},
    http::{StatusCode, Uri},
    routing::any,
};
use std::sync::{
    Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

fn id(number: u128) -> Uuid {
    Uuid::from_u128(number)
}
#[derive(Default)]
struct Fixture {
    fail: AtomicBool,
    revoked: AtomicBool,
    renamed: AtomicBool,
    queries: Mutex<Vec<(String, HashMap<String, String>)>>,
    assigned: AtomicBool,
    records_changed: AtomicBool,
    read_scopes: Mutex<std::collections::HashSet<String>>,
    read_updates: AtomicUsize,
    mutations: Mutex<Vec<(String, Value)>>,
}
fn roles(renamed: bool) -> Vec<Value> {
    vec![
        json!({"id":id(31),"name":if renamed{"Canonical updated role"}else{"Community member"},"permissions":2,"position":1,"managed":false}),
        json!({"id":id(32),"name":"Moderator","permissions":1073741824u64,"position":10,"managed":false}),
        json!({"id":id(33),"name":"Managed everyone","permissions":0,"position":0,"managed":true}),
    ]
}
async fn fixture(
    State(state): State<Arc<Fixture>>,
    uri: Uri,
    Query(query): Query<HashMap<String, String>>,
    method: axum::http::Method,
    body: axum::body::Bytes,
) -> (StatusCode, axum::Json<Value>) {
    let path = uri.path().trim_start_matches("/api/v1/");
    state
        .queries
        .lock()
        .unwrap()
        .push((path.to_owned(), query.clone()));
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    if method != axum::http::Method::GET {
        state
            .mutations
            .lock()
            .unwrap()
            .push((path.into(), body.clone()));
    }
    if (path.ends_with("/bans") || path.ends_with("/audit-logs"))
        && state.fail.swap(false, Ordering::SeqCst)
    {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            axum::Json(
                json!({"error":{"code":"unavailable","message":"Fixture list unavailable"}}),
            ),
        );
    }
    let conversation = json!({"id":id(92),"participants":[{"id":id(2),"username":"ada","display_name":"Ada"},{"id":id(3),"username":"bob","display_name":"Bob"}],"last_activity_at":"2026-10-05T12:00:00Z"});
    let value = if path == "direct-conversations" {
        if method == axum::http::Method::POST {
            conversation
        } else {
            json!({"items":[conversation]})
        }
    } else if path.ends_with("/read-state") {
        if method == axum::http::Method::PUT {
            state.read_scopes.lock().unwrap().insert(path.into());
            state.read_updates.fetch_add(1, Ordering::SeqCst);
        }
        json!({"unread_count":if state.read_scopes.lock().unwrap().contains(path){0}else{1}})
    } else if path.ends_with("/messages") {
        let dm = path.starts_with("direct-conversations/");
        let mut message = json!({"id":id(if dm{502}else{501}),"author_id":id(3),"channel_id":if dm{Value::Null}else{json!(id(91))},"direct_conversation_id":if dm{json!(id(92))}else{Value::Null},"reply_to_id":null,"content":"Hello @ada","created_at":"2026-10-05T12:00:00Z"});
        if method == axum::http::Method::POST {
            message["id"] = json!(id(503));
            message["author_id"] = json!(id(2));
            message["content"] = body["content"].clone();
            message
        } else {
            json!({"items":[message],"next_cursor":null})
        }
    } else if path.ends_with("/channels") {
        json!({"items":[{"id":id(91),"server_id":id(90),"type":"text","name":"Guild","category_id":null,"position":0,"slowmode_seconds":0}]})
    } else if path == "servers" {
        json!({"items":[{"id":id(90),"owner_id":id(1),"name":"Fixture"}]})
    } else if path.ends_with("/capabilities") {
        json!({"manage_roles":!state.revoked.load(Ordering::SeqCst),"manage_channels":true,"ban_members":true,"view_audit_log":true,"timeout_until":null})
    } else if path.ends_with("/roles") && !path.contains("/members/") {
        json!({"items":roles(state.renamed.load(Ordering::SeqCst))})
    } else if path.contains("/members/") && path.ends_with(&format!("/roles/{}", id(31))) {
        assert_eq!(method, axum::http::Method::PUT);
        state.assigned.store(true, Ordering::SeqCst);
        json!({})
    } else if path.ends_with("/members") {
        json!({"items":[
            {"id":id(21),"user":{"id":id(2),"username":"ada","display_name":"Ada"},"role_ids":[id(32)]},
            {"id":id(22),"user":{"id":id(3),"username":"bob","display_name":"Bob"},"role_ids":if state.assigned.load(Ordering::SeqCst){vec![id(31)]}else{vec![]}}
        ]})
    } else if path.ends_with("/bans") {
        let ban = |n, name| json!({"id":id(n),"user":{"id":id(n+100),"username":name,"display_name":name},"reason":"Reviewed spam"});
        if state.records_changed.load(Ordering::SeqCst) {
            json!({"items":[],"next_cursor":null})
        } else if query.contains_key("search") {
            json!({"items":[ban(12,"Alice & Bob")],"next_cursor":null})
        } else if query.contains_key("cursor") {
            json!({"items":[ban(11,"Bob"),ban(12,"Alice")],"next_cursor":null})
        } else {
            json!({"items":[ban(11,"Bob")],"next_cursor":"ban/page +"})
        }
    } else if path.ends_with("/audit-logs") {
        let reason = if state.records_changed.load(Ordering::SeqCst) {
            "Canonical moderation note"
        } else {
            "Reviewed spam"
        };
        let row = |n, action| json!({"id":id(n),"action":action,"actor_id":id(2),"actor_username":"ada","occurred_at":"2026-10-05T12:00:00Z","metadata_safe":{"reason":reason,"slowmode_seconds":30,"previous_slowmode_seconds":0,"duration_seconds":"600","fields":["state"],"secret":"never expose this"}});
        if query.contains_key("action") {
            json!({"items":[row(42,"channel.updated")],"next_cursor":null})
        } else if query.contains_key("cursor") {
            json!({"items":[row(41,"member.kicked"),row(42,"channel.updated")],"next_cursor":null})
        } else {
            json!({"items":[row(41,"member.kicked")],"next_cursor":"audit/page +"})
        }
    } else {
        json!({"items":[],"next_cursor":null})
    };
    (StatusCode::OK, axum::Json(value))
}

fn moderation_event() -> realtime::Event {
    realtime::Event::Envelope(
        0,
        realtime::Envelope {
            version: 1,
            event_id: Uuid::new_v4(),
            kind: "member.updated".into(),
            sequence: 1,
            occurred_at: "2026-10-05T12:00:00Z".into(),
            data: json!({"server_id":id(90),"member_id":id(22)}),
        },
    )
}

#[tokio::test]
async fn readiness_person_message_restores_dm_draft_and_uses_conversation_command_context() {
    let (mut worker, fixture, task, _) = worker().await;
    let guild = Scope::Channel(id(91));
    let dm = Scope::Conversation(id(92));
    worker.state.scope = Some(guild);
    worker.state.draft = "Guild unsent Żółw".into();
    worker.state.reply = Some(id(501));
    worker.state.uploads = vec![id(601)];
    worker.state.history_focus = Some(id(501));
    worker.state.typing.insert(id(3), Utc::now());
    worker.drafts.set(id(2), dm, "Saved direct draft 🦀");
    worker.selected_message = Some(id(3));
    worker.dialog = Dialog {
        kind: "person".into(),
        ..Default::default()
    };
    worker.dialog_action("Message", "", "").await.unwrap();
    assert!(worker.state.scope == Some(dm));
    assert!(
        worker.state.server.is_none(),
        "profile Message retained the guild and produced Channel(DM_ID) UI commands"
    );
    assert!(worker.state.capabilities.is_null());
    assert_eq!(worker.drafts.get(id(2), guild), "Guild unsent Żółw");
    assert_eq!(worker.state.draft, "Saved direct draft 🦀");
    assert!(
        worker.state.reply.is_none()
            && worker.state.uploads.is_empty()
            && worker.state.history_focus.is_none()
            && worker.state.typing.is_empty()
    );
    let ui_scope = if worker.state.server.is_some() {
        Scope::Channel(dm.id())
    } else {
        dm
    };
    let (events, _) = mpsc::channel(8);
    worker
        .command(
            Command::Scoped {
                user: id(2),
                epoch: 0,
                scope: ui_scope,
                command: Box::new(Command::Send("Scoped profile DM".into())),
            },
            events,
        )
        .await
        .unwrap();
    assert!(
        fixture
            .mutations
            .lock()
            .unwrap()
            .iter()
            .any(|(path, body)| path == &format!("{}/messages", dm.path())
                && body["content"] == "Scoped profile DM")
    );
    task.abort();
}

#[tokio::test]
async fn readiness_moderation_events_reload_bans_and_audit_with_active_filters() {
    let (mut worker, fixture, task, updates) = worker().await;
    worker.action("Bans").await.unwrap();
    worker
        .dialog_action("Search bans", "Alice & Bob", "")
        .await
        .unwrap();
    fixture.records_changed.store(true, Ordering::SeqCst);
    fixture.queries.lock().unwrap().clear();
    worker.event(moderation_event()).await;
    assert!(
        worker.dialog.rows.is_empty(),
        "another moderator's unban left the open ban list stale"
    );
    assert_eq!(worker.dialog.field, "Alice & Bob");
    assert!(
        fixture
            .queries
            .lock()
            .unwrap()
            .iter()
            .any(|(path, q)| path.ends_with("/bans")
                && q.get("search").map(String::as_str) == Some("Alice & Bob"))
    );
    fixture.records_changed.store(false, Ordering::SeqCst);
    worker.action("Audit log").await.unwrap();
    worker
        .dialog_action("Apply audit filters", "channel.updated", &id(2).to_string())
        .await
        .unwrap();
    fixture.records_changed.store(true, Ordering::SeqCst);
    fixture.queries.lock().unwrap().clear();
    worker.event(moderation_event()).await;
    assert_eq!(
        worker.dialog.rows[0]["metadata_safe"]["reason"],
        "Canonical moderation note"
    );
    assert_eq!(worker.dialog.field, "channel.updated");
    assert_eq!(worker.dialog.second, id(2).to_string());
    assert!(
        fixture
            .queries
            .lock()
            .unwrap()
            .iter()
            .any(|(path, q)| path.ends_with("/audit-logs")
                && q.get("action").map(String::as_str) == Some("channel.updated")
                && q.get("actor_id") == Some(&id(2).to_string()))
    );
    assert!(updates.lock().unwrap().iter().any(
        |update| matches!(update,Update::Dialog(d) if d.kind=="audit-logs"&&d.preserve_fields)
    ));
    task.abort();
}

#[tokio::test]
async fn readiness_unban_confirmation_reconciles_removal_without_losing_unsaved_reason() {
    let (mut worker, fixture, task, updates) = worker().await;
    worker.action("Bans").await.unwrap();
    worker
        .dialog_action("Search bans", "Alice & Bob", "")
        .await
        .unwrap();
    worker.dialog_row(id(12)).await.unwrap();
    worker.dialog.second = "Unsaved appeal Żółw".into();
    fixture.records_changed.store(true, Ordering::SeqCst);
    worker.event(moderation_event()).await;
    assert!(
        worker.dialog.read_only,
        "confirmation still offered Unban for a canonically removed record"
    );
    assert!(!worker.dialog.actions.iter().any(|action| action == "Unban"));
    assert_eq!(worker.dialog.second, "Unsaved appeal Żółw");
    assert!(updates.lock().unwrap().iter().any(|update|matches!(update,Update::Dialog(d) if d.kind=="ban-command"&&d.preserve_fields&&d.read_only)));
    task.abort();
}

#[tokio::test]
async fn readiness_audit_entry_reloads_selected_canonical_record_without_exposing_unknown_metadata()
{
    let (mut worker, fixture, task, _) = worker().await;
    worker.action("Audit log").await.unwrap();
    worker
        .dialog_action("Apply audit filters", "channel.updated", &id(2).to_string())
        .await
        .unwrap();
    worker.dialog_row(id(42)).await.unwrap();
    fixture.records_changed.store(true, Ordering::SeqCst);
    worker.event(moderation_event()).await;
    assert!(
        worker
            .dialog
            .description
            .contains("Canonical moderation note"),
        "open audit detail was not reconciled"
    );
    assert!(!worker.dialog.description.contains("never expose this"));
    assert_eq!(worker.dialog.field, "channel.updated");
    assert_eq!(worker.dialog.second, id(2).to_string());
    task.abort();
}

async fn hidden_history_remains_unread(load: &str) {
    let (mut worker, fixture, task, _) = worker().await;
    let scope = Scope::Channel(id(91));
    worker.view_visible.store(false, Ordering::SeqCst);
    let (events, _) = mpsc::channel(8);
    match load {
        "select" => worker
            .command(Command::SelectScope(scope), events.clone())
            .await
            .unwrap(),
        "resync" => {
            worker.state.scope = Some(scope);
            worker.event(realtime::Event::Resync(0)).await;
        }
        _ => {
            worker.state.scope = Some(scope);
            worker.dialog = Dialog {
                kind: "roles".into(),
                ..Default::default()
            };
            worker.messages(false).await.unwrap();
        }
    }
    assert!(
        !worker.state.messages.is_empty(),
        "owned history fixture did not load"
    );
    assert_eq!(
        fixture.read_updates.load(Ordering::SeqCst),
        0,
        "hidden {load} history issued a read-state mutation"
    );
    assert_eq!(worker.state.unread.get(&scope).copied(), Some(1));
    assert_eq!(worker.state.mentions.get(&scope).copied(), Some(1));
    worker.view_visible.store(true, Ordering::SeqCst);
    worker
        .command(Command::ReadVisible { scope, epoch: 0 }, events.clone())
        .await
        .unwrap();
    assert_eq!(fixture.read_updates.load(Ordering::SeqCst), 1);
    assert_eq!(
        worker.state.unread.get(&scope).copied().unwrap_or_default(),
        0
    );
    assert_eq!(
        worker
            .state
            .mentions
            .get(&scope)
            .copied()
            .unwrap_or_default(),
        0
    );
    worker
        .command(Command::ReadVisible { scope, epoch: 0 }, events)
        .await
        .unwrap();
    assert_eq!(
        fixture.read_updates.load(Ordering::SeqCst),
        1,
        "visible read acknowledgement was duplicated"
    );
    task.abort();
}
#[tokio::test]
async fn readiness_background_scope_selection_preserves_unread_until_visible() {
    hidden_history_remains_unread("select").await;
}
#[tokio::test]
async fn readiness_background_resync_preserves_unread_until_visible() {
    hidden_history_remains_unread("resync").await;
}
#[tokio::test]
async fn readiness_modal_history_load_preserves_unread_until_visible() {
    hidden_history_remains_unread("modal").await;
}
type WorkerFixture = (
    Worker,
    Arc<Fixture>,
    tokio::task::JoinHandle<()>,
    Arc<Mutex<Vec<Update>>>,
);
async fn worker() -> WorkerFixture {
    let state = Arc::new(Fixture::default());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let router = Router::new()
        .fallback(any(fixture))
        .with_state(state.clone());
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
    let observed = updates.clone();
    let mut worker = Worker::new(
        api,
        Arc::new(move |update| observed.lock().unwrap().push(update)),
    );
    worker.state.user = Some(User {
        id: id(2),
        username: "ada".into(),
        display_name: "Ada".into(),
        ..Default::default()
    });
    worker.state.server = Some(id(90));
    worker.bootstrap().await.unwrap();
    (worker, state, task, updates)
}
fn event() -> realtime::Event {
    realtime::Event::Envelope(
        0,
        realtime::Envelope {
            version: 1,
            event_id: Uuid::new_v4(),
            kind: "role.updated".into(),
            sequence: 1,
            occurred_at: "2026-10-05T12:00:00Z".into(),
            data: json!({"server_id":id(90)}),
        },
    )
}

#[tokio::test]
async fn bans_paginate_deduplicate_search_and_retry_real_http_requests() {
    let (mut worker, fixture, task, _) = worker().await;
    worker.action("Bans").await.unwrap();
    assert_eq!(worker.dialog.field_label, "Search bans");
    assert!(worker.dialog.actions.iter().any(|a| a == "Load more bans"));
    worker
        .dialog_action("Load more bans", "", "")
        .await
        .unwrap();
    assert_eq!(
        worker.dialog.rows.len(),
        2,
        "duplicate page entries were retained"
    );
    worker
        .dialog_action("Search bans", " Alice & Bob ", "")
        .await
        .unwrap();
    assert_eq!(worker.dialog.rows.len(), 1);
    assert!(worker.dialog.next_cursor.is_none());
    assert!(
        fixture
            .queries
            .lock()
            .unwrap()
            .iter()
            .any(|(path, query)| path.ends_with("/bans")
                && query.get("search").map(String::as_str) == Some("Alice & Bob"))
    );
    fixture.fail.store(true, Ordering::SeqCst);
    assert!(
        worker
            .dialog_action("Search bans", "Bob", "")
            .await
            .is_err()
    );
    assert_eq!(worker.dialog.kind, "bans");
    assert!(worker.dialog.actions.iter().any(|a| a == "Retry bans"));
    worker.dialog_action("Retry bans", "Bob", "").await.unwrap();
    assert_eq!(worker.dialog.rows.len(), 1);
    task.abort();
}
#[tokio::test]
async fn audit_projects_allowlisted_metadata_and_keeps_filters_across_pages() {
    let (mut worker, fixture, task, _) = worker().await;
    worker.action("Audit log").await.unwrap();
    assert_eq!(
        worker.dialog.rows[0]["metadata_safe"]["reason"],
        "Reviewed spam"
    );
    assert!(
        worker.dialog.rows[0]["metadata_safe"]
            .get("secret")
            .is_none()
    );
    assert!(
        worker.dialog.rows[0]["metadata_safe"]
            .get("fields")
            .is_none()
    );
    worker.dialog_row(id(41)).await.unwrap();
    assert_eq!(worker.dialog.kind, "audit-entry");
    assert!(worker.dialog.description.contains("Reviewed spam"));
    assert!(worker.dialog.description.contains("0 → 30 seconds"));
    assert!(worker.dialog.description.contains("600 seconds"));
    assert!(!worker.dialog.description.contains("never expose this"));
    worker
        .dialog_action("Back to activity", "", "")
        .await
        .unwrap();
    worker
        .dialog_action("More audit entries", "", "")
        .await
        .unwrap();
    assert_eq!(worker.dialog.rows.len(), 2);
    worker
        .dialog_action("Apply audit filters", "channel.updated", &id(2).to_string())
        .await
        .unwrap();
    assert_eq!(worker.dialog.rows.len(), 1);
    {
        let requests = fixture.queries.lock().unwrap();
        assert!(
            requests
                .iter()
                .any(|(path, q)| path.ends_with("/audit-logs")
                    && q.get("action").map(String::as_str) == Some("channel.updated")
                    && q.get("actor_id") == Some(&id(2).to_string()))
        );
    }
    fixture.fail.store(true, Ordering::SeqCst);
    assert!(
        worker
            .dialog_action("Retry activity", "channel.updated", &id(2).to_string())
            .await
            .is_err()
    );
    assert!(worker.dialog.actions.iter().any(|a| a == "Retry activity"));
    worker
        .dialog_action("Retry activity", "channel.updated", &id(2).to_string())
        .await
        .unwrap();
    task.abort();
}
#[tokio::test]
async fn canonical_role_event_refreshes_list_and_revokes_editor_without_erasing_dirty_fields() {
    let (mut worker, fixture, task, updates) = worker().await;
    worker.action("Roles").await.unwrap();
    fixture.renamed.store(true, Ordering::SeqCst);
    worker.event(event()).await;
    assert_eq!(worker.dialog.rows[0]["name"], "Canonical updated role");
    worker.dialog_row(id(31)).await.unwrap();
    assert!(!worker.dialog.read_only);
    worker.dialog.field = "Unsaved Unicode Żółw".into();
    worker.dialog.second = "4".into();
    fixture.revoked.store(true, Ordering::SeqCst);
    worker.event(event()).await;
    assert!(
        worker.dialog.read_only,
        "canonical capability revocation left the editor writable"
    );
    assert_eq!(worker.dialog.field, "Unsaved Unicode Żółw");
    assert_eq!(worker.dialog.second, "4");
    assert!(
        updates
            .lock()
            .unwrap()
            .iter()
            .any(|u| matches!(u,Update::Dialog(d) if d.preserve_fields && d.read_only))
    );
    assert!(
        worker
            .dialog_action("Save role", "forbidden", "4")
            .await
            .is_err()
    );
    fixture.revoked.store(false, Ordering::SeqCst);
    fixture.renamed.store(false, Ordering::SeqCst);
    worker.event(realtime::Event::Resync(0)).await;
    assert!(
        !worker.dialog.read_only,
        "resync did not restore canonical editor access"
    );
    assert_eq!(worker.dialog.field, "Unsaved Unicode Żółw");
    assert_eq!(worker.dialog.second, "4");
    worker.action("Roles").await.unwrap();
    fixture.renamed.store(true, Ordering::SeqCst);
    worker.event(realtime::Event::Resync(0)).await;
    assert_eq!(
        worker.dialog.rows[0]["name"], "Canonical updated role",
        "resync left an open role list stale"
    );
    task.abort();
}
#[tokio::test]
async fn member_role_selection_uses_named_rows_and_never_accepts_an_unoffered_id() {
    let (mut worker, fixture, task, _) = worker().await;
    worker.action("Members").await.unwrap();
    worker.dialog_row(id(22)).await.unwrap();
    assert_eq!(worker.dialog.field_label, "Nickname");
    worker.dialog_action("Assign role", "", "").await.unwrap();
    assert_eq!(worker.dialog.kind, "member-role-assign");
    assert_eq!(
        worker.dialog.rows.len(),
        1,
        "managed or higher roles were offered"
    );
    assert_eq!(worker.dialog.rows[0]["name"], "Community member");
    assert!(worker.dialog_row(id(33)).await.is_err());
    assert!(!fixture.assigned.load(Ordering::SeqCst));
    worker.dialog_row(id(31)).await.unwrap();
    assert!(fixture.assigned.load(Ordering::SeqCst));
    task.abort();
}
