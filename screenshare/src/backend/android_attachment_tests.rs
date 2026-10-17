//! Mobile save callbacks -> production Hub/HTTP/hash verification -> fake SAF.
//! Only loopback HTTP and owned bytes; the app and chat event pump are real.
use super::*;
use sha2::{Digest, Sha256};
use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        EventLoopProxy, Platform, WindowAdapter,
    },
    Model,
};
use std::{rc::Rc, sync::mpsc};

type Task = Box<dyn FnOnce() + Send>;
struct Proxy(mpsc::Sender<Task>);
impl EventLoopProxy for Proxy {
    fn quit_event_loop(&self) -> Result<(), slint::EventLoopError> {
        Ok(())
    }
    fn invoke_from_event_loop(&self, task: Task) -> Result<(), slint::EventLoopError> {
        self.0
            .send(task)
            .map_err(|_| slint::EventLoopError::EventLoopTerminated)
    }
}
struct Headless(mpsc::Sender<Task>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer))
    }
    fn new_event_loop_proxy(&self) -> Option<Box<dyn EventLoopProxy>> {
        Some(Box::new(Proxy(self.0.clone())))
    }
}
#[track_caller]
fn pump_until(tasks: &mpsc::Receiver<Task>, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        for task in tasks.try_iter() {
            task();
        }
        slint::platform::update_timers_and_animations();
        if done() {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "Headless Android attachment flow timed out"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}
#[track_caller]
fn await_save(
    tasks: &mpsc::Receiver<Task>,
    saves: &mpsc::Receiver<crate::native::Save>,
) -> crate::native::Save {
    let mut save = None;
    pump_until(tasks, || {
        save = saves.try_recv().ok();
        save.is_some()
    });
    save.unwrap()
}

#[test]
fn android_attachment_save_flow_preserves_verification_retry_and_explicit_save_intent() {
    use axum::{
        extract::Path,
        http::HeaderMap,
        routing::{get, post},
        Router,
    };
    let (sender, tasks) = mpsc::channel();
    slint::platform::set_platform(Box::new(Headless(sender))).unwrap();
    let app = crate::AppWindow::new().unwrap();
    let saves = crate::native::install();
    let directory = tempfile::tempdir().unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let address = listener.local_addr().unwrap();
    let hub = super::tests::fixture_hub(
        directory.path().into(),
        &format!("http://{address}/api/v1/"),
    );
    let scope = Uuid::new_v4();
    let other_scope = Uuid::new_v4();
    let uploads: Vec<_> = (0..10).map(|_| Uuid::new_v4()).collect();
    let bytes = b"owned opaque PDF/ZIP bytes\0\xff".to_vec();
    let checksum = format!("{:x}", Sha256::digest(&bytes));
    let mode = Arc::new(AtomicUsize::new(0)); // 0 good, 1 corrupt hash, 2 wrong length
    let entered = Arc::new(AtomicUsize::new(0));
    let gate = Arc::new(tokio::sync::Semaphore::new(0));
    let server = hub.runtime.block_on(async {
        let metadata_ids = uploads.clone();
        let checksum = checksum.clone();
        let content_gate = gate.clone();
        let content_entered = entered.clone();
        let content_mode = mode.clone();
        let content_bytes = bytes.clone();
        let router = Router::new()
            .route("/api/v1/auth/login", post(|| async { axum::Json(json!({"access_token":"owned-attachment-token", "expires_in":900, "session":{}})) }))
            .route("/api/v1/users/me", get(|| async { axum::Json(json!({"id":Uuid::nil(), "username":"fixture", "display_name":"Fixture"})) }))
            .route("/api/v1/uploads/{id}", get(move |Path(id): Path<Uuid>, headers: HeaderMap| {
                assert_eq!(headers["authorization"], "Bearer owned-attachment-token");
                assert!(metadata_ids.contains(&id));
                let checksum = checksum.clone();
                async move { axum::Json(json!({"id":id, "state":"ready", "filename":"opaque.bin", "actual_size":28, "checksum_sha256":checksum})) }
            }))
            .route("/api/v1/uploads/{id}/content", get(move |headers: HeaderMap| {
                assert_eq!(headers["authorization"], "Bearer owned-attachment-token");
                let gate = content_gate.clone(); let entered = content_entered.clone();
                let mode = content_mode.clone(); let bytes = content_bytes.clone();
                async move {
                    entered.fetch_add(1, Ordering::SeqCst);
                    gate.acquire().await.unwrap().forget();
                    match mode.load(Ordering::SeqCst) {
                        1 => vec![0; bytes.len()],
                        2 => b"too short".to_vec(),
                        _ => bytes,
                    }
                }
            }));
        let listener = tokio::net::TcpListener::from_std(listener).unwrap();
        let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap(); });
        let user = hub.api.authenticate("fixture", "owned-password", None).await.unwrap();
        *hub.user.lock().unwrap() = Some(user);
        hub.authenticated_epoch.store(hub.api.epoch(), Ordering::Release);
        server.abort_handle()
    });
    assert_eq!(bytes.len(), 28);
    let epoch = hub.api.epoch();
    let mut remote = super::tests::fixture_message(scope, Uuid::new_v4(), "");
    remote.attachments = uploads
        .iter()
        .enumerate()
        .map(|(index, upload)| models::Attachment {
            id: Uuid::new_v4(),
            upload_id: *upload,
            filename: if index == 0 {
                "document.pdf".into()
            } else {
                format!("archive-{index}.zip")
            },
            content_type: "application/octet-stream".into(),
            size: bytes.len() as u64,
            scan_status: "not_scanned".into(),
            voice: None,
        })
        .collect();
    hub.upsert_message(epoch, remote.clone()).unwrap();
    let message = hub.message(epoch, remote).unwrap();
    let id = message.id;
    let mut adapter = ChatAdapter::new(hub.clone());
    adapter.contacts = [scope, other_scope]
        .into_iter()
        .map(|scope| Contact {
            id: scope.to_string(),
            name: "Owned peer".into(),
            presence: Presence::Offline,
            avatar: 0,
            avatar_path: None,
            unread: 0,
        })
        .collect();
    adapter.messages = vec![message];
    app.set_login_visible(false);
    app.set_page(1);
    let _chat = crate::chat::setup_with_backend(&app, Box::new(adapter));
    let _downloads = crate::android_downloads::setup(&app);
    let request_hub = hub.clone();
    let weak = app.as_weak();
    app.on_chat_fetch_attachment_at(move |id, index| {
        let app = weak.upgrade().unwrap();
        if let Err(error) =
            request_hub.request_download_at(app.get_chat_active_id().as_str(), id, index)
        {
            app.set_chat_status(error.into());
        }
    });
    assert_eq!(
        app.get_chat_messages()
            .row_data(0)
            .unwrap()
            .extra_attachments
            .row_count(),
        9
    );
    app.invoke_chat_download_attachment(id);
    pump_until(&tasks, || entered.load(Ordering::SeqCst) == 1);
    assert!(saves.try_recv().is_err(), "SAF cannot see unverified bytes");
    gate.add_permits(1);
    let save = await_save(&tasks, &saves);
    assert_eq!(save.payload["name"], "document.pdf");
    assert_eq!(save.bytes, bytes);
    save.reply.send(Ok(None)).unwrap();
    pump_until(&tasks, || app.get_chat_status() == "Save cancelled.");
    app.invoke_chat_download_attachment(id);
    let save = await_save(&tasks, &saves);
    save.reply.send(Err("Owned SAF failure".into())).unwrap();
    pump_until(&tasks, || app.get_chat_status() == "Owned SAF failure");
    app.invoke_chat_download_attachment(id);
    let save = await_save(&tasks, &saves);
    save.reply.send(Ok(Some("owned-uri".into()))).unwrap();
    pump_until(&tasks, || app.get_chat_status() == "Attachment saved.");

    // A user Save must supersede an already-running preview for this index.
    app.invoke_chat_preview_attachment_at(id, 9);
    pump_until(&tasks, || entered.load(Ordering::SeqCst) == 2);
    app.invoke_chat_download_attachment_at(id, 9);
    gate.add_permits(1);
    let save = await_save(&tasks, &saves);
    assert_eq!(save.payload["name"], "archive-9.zip");
    assert_eq!(save.bytes, bytes);
    save.reply.send(Ok(None)).unwrap();
    pump_until(&tasks, || app.get_chat_status() == "Save cancelled.");

    for (index, failure_mode) in [(8, 1), (7, 2)] {
        mode.store(failure_mode, Ordering::SeqCst);
        app.invoke_chat_download_attachment_at(id, index);
        gate.add_permits(1);
        pump_until(&tasks, || {
            !hub.pending_work()
                && (app.get_chat_status().contains("checksum")
                    || app.get_chat_status().contains("verified size"))
        });
        assert!(
            saves.try_recv().is_err(),
            "Corrupt or truncated content cannot be saved"
        );
        assert!(!hub
            .files
            .lock()
            .unwrap()
            .contains_key(&uploads[index as usize]));
        let message = app.get_chat_messages().row_data(0).unwrap();
        assert!(message
            .extra_attachments
            .iter()
            .find(|a| a.index == index)
            .unwrap()
            .path
            .is_empty());
        mode.store(0, Ordering::SeqCst);
        app.invoke_chat_download_attachment_at(id, index);
        gate.add_permits(1);
        let save = await_save(&tasks, &saves);
        assert_eq!(save.payload["name"], format!("archive-{index}.zip"));
        assert_eq!(save.bytes, bytes);
        save.reply.send(Ok(None)).unwrap();
        pump_until(&tasks, || app.get_chat_status() == "Save cancelled.");
    }

    // The existing Cancel action aborts a blocked download and permits retry.
    let before = entered.load(Ordering::SeqCst);
    app.invoke_chat_download_attachment_at(id, 6);
    pump_until(&tasks, || entered.load(Ordering::SeqCst) > before);
    app.invoke_chat_cancel_send();
    pump_until(&tasks, || !hub.pending_work());
    assert!(saves.try_recv().is_err());
    assert!(!hub.files.lock().unwrap().contains_key(&uploads[6]));
    gate.add_permits(2); // Finish any old HTTP handler as well as the retry.
    app.invoke_chat_download_attachment_at(id, 6);
    let save = await_save(&tasks, &saves);
    assert_eq!(save.payload["name"], "archive-6.zip");
    assert_eq!(save.bytes, bytes);
    save.reply.send(Ok(None)).unwrap();
    pump_until(&tasks, || app.get_chat_status() == "Save cancelled.");
    while let Ok(permit) = gate.try_acquire() {
        permit.forget();
    }

    // Completion in another conversation must not save a different row there.
    let before = entered.load(Ordering::SeqCst);
    app.invoke_chat_download_attachment_at(id, 4);
    pump_until(&tasks, || entered.load(Ordering::SeqCst) > before);
    app.invoke_chat_select_contact(other_scope.to_string().into());
    gate.add_permits(1);
    pump_until(&tasks, || {
        !hub.pending_work() && app.get_chat_status().contains("Return to its conversation")
    });
    assert!(saves.try_recv().is_err());
    assert_eq!(app.get_chat_active_id(), other_scope.to_string());
    app.invoke_chat_select_contact(scope.to_string().into());
    app.invoke_chat_download_attachment_at(id, 4);
    let save = await_save(&tasks, &saves);
    assert_eq!(save.payload["name"], "archive-4.zip");
    assert_eq!(save.bytes, bytes);
    save.reply.send(Ok(None)).unwrap();
    pump_until(&tasks, || app.get_chat_status() == "Save cancelled.");

    // Session invalidation drops the old continuation before its bytes arrive.
    let before = entered.load(Ordering::SeqCst);
    app.invoke_chat_download_attachment_at(id, 5);
    pump_until(&tasks, || entered.load(Ordering::SeqCst) > before);
    hub.runtime.block_on(hub.api.invalidate());
    hub.clear_local();
    gate.add_permits(1);
    pump_until(&tasks, || {
        !hub.pending_work() && app.get_chat_messages().row_count() == 0
    });
    assert!(saves.try_recv().is_err());
    assert!(hub.files.lock().unwrap().is_empty());
    server.abort();
}
