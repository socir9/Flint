//! Real authenticated UI-hook acceptance against an explicitly owned fixture.
//! Software window only; media/picker/notification callbacks are never invoked.
use reqwest::Method;
use screenshare::network::{
    api::ApiClient,
    endpoints::Endpoints,
    models::{Conversation, Message, Page, Scope},
    vault::MemoryVault,
};
pub use screenshare::process;
use serde_json::{json, Value};
use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, WindowAdapter,
    },
    ComponentHandle, Model,
};
use std::{
    error::Error,
    path::PathBuf,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};
use uuid::Uuid;
slint::include_modules!();
#[cfg(all(test, not(target_os = "android")))]
#[path = "../android/src/mobile_downloads.rs"]
mod android_downloads;
#[path = "../src/backend.rs"]
mod backend;
#[path = "../src/chat.rs"]
pub mod chat;
#[path = "../src/login.rs"]
pub mod login;
#[cfg(all(test, not(target_os = "android")))]
#[path = "../tests/support/android_save_boundary.rs"]
mod native;
#[path = "../src/profile.rs"]
pub mod profile;

type Result<T = ()> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
fn config_dir() -> PathBuf {
    panic!("Fixture must use an explicit owned temporary profile path")
}
struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(
        &self,
    ) -> std::result::Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
fn endpoints() -> Result<Endpoints> {
    if std::env::var("SCREENSHARE_TEST_DISPOSABLE").as_deref() != Ok("1") {
        return Err("UI acceptance requires an OWN disposable backend flag.".into());
    }
    let api = std::env::var("SCREENSHARE_TEST_API")?;
    let mut endpoints = Endpoints::new(&api, true).map_err(|_| "Invalid owned API endpoint")?;
    for url in [&endpoints.api, &endpoints.realtime] {
        let local = matches!(url.host(),Some(url::Host::Ipv4(ip)) if ip.is_loopback())
            || matches!(url.host(),Some(url::Host::Ipv6(ip)) if ip.is_loopback())
            || matches!(url.host(), Some(url::Host::Domain("localhost")));
        if !local {
            return Err("UI fixture must never contact non-loopback services.".into());
        }
    }
    for (value, websocket) in [
        (std::env::var("SCREENSHARE_TEST_MEDIA_ORIGIN")?, true),
        (std::env::var("SCREENSHARE_TEST_STORAGE_ORIGIN")?, false),
    ] {
        let url = url::Url::parse(&value)?;
        let local = matches!(url.host(),Some(url::Host::Ipv4(ip)) if ip.is_loopback())
            || matches!(url.host(),Some(url::Host::Ipv6(ip)) if ip.is_loopback())
            || matches!(url.host(), Some(url::Host::Domain("localhost")));
        if !local
            || url.scheme() != if websocket { "ws" } else { "http" }
            || url.path() != "/"
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return Err("Unsafe UI fixture service origin.".into());
        }
        if websocket {
            endpoints.media_origin = url;
        } else {
            endpoints.storage_origin = url;
        }
    }
    Ok(endpoints)
}
fn pump_until(condition: impl Fn() -> bool, failure: &'static str) -> Result {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !condition() {
        if Instant::now() >= deadline {
            return Err(failure.into());
        }
        std::thread::sleep(Duration::from_millis(10));
        slint::platform::update_timers_and_animations();
    }
    Ok(())
}
fn render(window: &MinimalSoftwareWindow) -> Result {
    let size = window.window().size();
    let mut pixels = vec![slint::Rgb8Pixel::default(); size.width as usize * size.height as usize];
    let mut rendered = false;
    window.window().request_redraw();
    window.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, size.width as usize);
        rendered = true;
    });
    if !rendered
        || pixels
            .iter()
            .all(|pixel| pixel.r == 0 && pixel.g == 0 && pixel.b == 0)
    {
        return Err("Authenticated UI did not render in the headless software window.".into());
    }
    Ok(())
}
fn main() -> Result {
    let endpoints = endpoints()?;
    let owned = tempfile::tempdir()?;
    let seed_runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    let suffix = Uuid::new_v4().simple().to_string();
    let alice_name = format!("ui_a_{}", &suffix[..16]);
    let bob_name = format!("ui_b_{}", &suffix[..16]);
    let outsider_name = format!("ui_c_{}", &suffix[..16]);
    let password = format!("Fixture-only!{}#z8", Uuid::new_v4().simple());
    // The third synthetic identity has no relationship or DM: it detects actual
    // cross-account display leaks that two participants of a shared DM cannot.
    let (alice_id, outsider_id, peer, conversation) = seed_runtime.block_on(async {
        let alice = ApiClient::new(endpoints.clone(), Arc::new(MemoryVault::default()))?;
        let bob = Arc::new(ApiClient::new(
            endpoints.clone(),
            Arc::new(MemoryVault::default()),
        )?);
        let outsider = ApiClient::new(endpoints.clone(), Arc::new(MemoryVault::default()))?;
        let alice_user = alice
            .authenticate(&alice_name, &password, Some("Acceptance A"))
            .await?;
        let bob_user = bob
            .authenticate(&bob_name, &password, Some("Acceptance B"))
            .await?;
        let outsider_user = outsider
            .authenticate(&outsider_name, &password, Some("Acceptance C"))
            .await?;
        let request: Value = alice
            .mutate(
                Method::POST,
                "friends/requests",
                Some(json!({"recipient_id":bob_user.id})),
            )
            .await?;
        let request_id = request["id"]
            .as_str()
            .and_then(|id| Uuid::parse_str(id).ok())
            .ok_or("Fixture friend request missing identifier")?;
        let _: Value = bob
            .mutate(
                Method::POST,
                &format!("friends/requests/{request_id}/accept"),
                None,
            )
            .await?;
        let conversation: Conversation = alice
            .mutate(
                Method::POST,
                "direct-conversations",
                Some(json!({"participant_id":bob_user.id})),
            )
            .await?;
        bob.send_message(
            Scope::Conversation(conversation.id),
            "fixture incoming message",
            Uuid::new_v4(),
            None,
            &[],
        )
        .await?;
        alice.logout(false).await?;
        outsider.logout(false).await?;
        Ok::<_, Box<dyn Error + Send + Sync>>((
            alice_user.id,
            outsider_user.id,
            bob,
            conversation.id,
        ))
    })?;
    let hub = backend::Hub::with_vault(
        owned.path().join("profile"),
        endpoints,
        Some(Arc::new(MemoryVault::default())),
    )
    .map_err(std::io::Error::other)?;
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone())))?;
    let app = AppWindow::new()?;
    let _chat = chat::setup_with_backend(&app, Box::new(backend::ChatAdapter::new(hub.clone())));
    let weak = app.as_weak();
    app.on_session_cleared(move || {
        if let Some(app) = weak.upgrade() {
            app.set_profile_name("".into());
            app.set_profile_email("".into());
            app.set_profile_has_picture(false);
        }
    });
    let _login = login::setup_with_backend(
        &app,
        owned.path().join("login.json"),
        Arc::new(backend::AuthAdapter(hub.clone())),
    );
    window.set_size(slint::LogicalSize::new(1100.0, 740.0));
    app.show()?;
    render(&window)?;
    pump_until(
        || app.get_login_visible() && !app.get_login_busy(),
        "Fresh fixture did not finish its startup session check",
    )?;
    app.set_login_identifier(alice_name.clone().into());
    app.set_login_password(password.clone().into());
    app.set_login_remember(true);
    app.invoke_login_submitted();
    pump_until(
        || {
            !app.get_login_visible()
                && !app.get_login_busy()
                && app.get_chat_contacts().row_count() == 1
        },
        "Real login/snapshot did not reach supplied UI",
    )?;
    assert!(
        hub.current_user().is_some_and(|user| user.id == alice_id),
        "UI login selected the wrong account"
    );
    assert!(
        app.get_login_password().is_empty(),
        "Login password was retained in UI state"
    );
    assert_eq!(
        app.get_chat_contacts().row_data(0).unwrap().unread,
        1,
        "Initial unread count must come from the real backend"
    );
    app.set_page(1);
    app.invoke_chat_select_contact(conversation.to_string().into());
    pump_until(
        || {
            app.get_chat_messages()
                .iter()
                .any(|message| message.body == "fixture incoming message")
        },
        "Real backend history did not reach UI model",
    )?;
    render(&window)?;
    let incoming: Page<Message> = seed_runtime.block_on(peer.get(&format!(
        "direct-conversations/{conversation}/messages?limit=100"
    )))?;
    let incoming_id = incoming
        .items
        .iter()
        .find(|message| message.content.as_deref() == Some("fixture incoming message"))
        .ok_or("Incoming fixture identity missing")?
        .id;
    let _: Message = seed_runtime.block_on(peer.mutate(
        Method::PATCH,
        &format!("messages/{incoming_id}"),
        Some(json!({"content":"fixture incoming message edited by peer"})),
    ))?;
    pump_until(
        || {
            app.get_chat_messages().iter().any(|message| {
                message.body == "fixture incoming message edited by peer" && message.edited
            })
        },
        "Compact peer edit event did not update the supplied UI",
    )?;
    app.invoke_chat_send_message("UI authenticated delivery".into());
    pump_until(
        || {
            app.get_chat_messages()
                .iter()
                .any(|message| message.body == "UI authenticated delivery" && message.outgoing)
        },
        "UI send did not return through real server/realtime",
    )?;
    let received: Page<Message> = seed_runtime.block_on(peer.get(&format!(
        "direct-conversations/{conversation}/messages?limit=100"
    )))?;
    assert!(
        received
            .items
            .iter()
            .filter(
                |message| message.content.as_deref() == Some("UI authenticated delivery")
                    && message.author_id == Some(alice_id)
            )
            .count()
            == 1,
        "Peer did not read back exactly one real UI message"
    );
    let server_message = received
        .items
        .iter()
        .find(|message| message.content.as_deref() == Some("UI authenticated delivery"))
        .ok_or("Peer did not retain UI message identity")?
        .id;
    let ui_message = app
        .get_chat_messages()
        .iter()
        .find(|message| message.body == "UI authenticated delivery" && message.outgoing)
        .ok_or("Own UI message missing its identity")?
        .id;
    app.invoke_chat_edit_message(ui_message);
    assert!(
        app.get_chat_editing(),
        "UI did not enter edit state for its own message"
    );
    app.invoke_chat_send_message("UI edited delivery".into());
    let edit_result = pump_until(
        || {
            app.get_chat_messages().iter().any(|message| {
                message.id == ui_message && message.body == "UI edited delivery" && message.edited
            })
        },
        "UI edit did not persist through backend/realtime",
    );
    if edit_result.is_err() {
        let readback: Message =
            seed_runtime.block_on(peer.get(&format!("messages/{server_message}")))?;
        println!("UI_EDIT_DIAGNOSTIC api_body_updated={} api_edited_time={} ui_body_updated={} ui_edited_flag={} ui_status_present={} session_alive={} pending_work={}",
            readback.content.as_deref()==Some("UI edited delivery"), readback.updated_at.is_some(),
            app.get_chat_messages().iter().any(|message|message.id==ui_message && message.body=="UI edited delivery"),
            app.get_chat_messages().iter().any(|message|message.id==ui_message && message.edited),
            !app.get_chat_status().is_empty(), hub.session_alive(), hub.pending_work());
    }
    edit_result?;
    let edited: Message = seed_runtime.block_on(peer.get(&format!("messages/{server_message}")))?;
    assert!(
        edited.content.as_deref() == Some("UI edited delivery") && edited.updated_at.is_some(),
        "Independent peer did not read edited UI content"
    );
    app.invoke_chat_delete_message(ui_message);
    pump_until(
        || {
            !app.get_chat_messages()
                .iter()
                .any(|message| message.id == ui_message)
        },
        "UI delete did not remove its message",
    )?;
    let deleted: Message =
        seed_runtime.block_on(peer.get(&format!("messages/{server_message}")))?;
    assert!(
        deleted.deleted_at.is_some() && deleted.content.is_none(),
        "Independent peer did not read deleted UI tombstone"
    );
    // Real TextInput updates its bound property before emitting the callback.
    app.set_chat_draft("private unfinished A draft".into());
    app.invoke_chat_draft_updated("private unfinished A draft".into());
    assert!(
        !app.get_chat_draft().is_empty(),
        "Draft fixture was not active"
    );
    let saved = std::fs::read_to_string(owned.path().join("login.json"))?;
    assert!(
        !saved.contains(&password),
        "Login preferences persisted a password"
    );
    app.invoke_login_signed_out();
    pump_until(
        || {
            app.get_login_visible()
                && app.get_chat_contacts().row_count() == 0
                && app.get_chat_messages().row_count() == 0
                && app.get_chat_draft().is_empty()
                && hub.current_user().is_none()
        },
        "Logout did not clear authenticated UI/session/drafts",
    )?;
    assert!(
        app.get_profile_name().is_empty(),
        "Logout retained previous account identity"
    );
    // Wait for the bounded logout task before starting another authentication.
    pump_until(
        || !hub.pending_work(),
        "Logout network work remained active",
    )?;
    app.set_login_identifier(alice_name.into());
    app.set_login_password(password.clone().into());
    app.invoke_login_submitted();
    pump_until(
        || {
            !app.get_login_visible()
                && !app.get_login_busy()
                && app.get_chat_contacts().row_count() == 1
        },
        "Relogin did not restore its authorized conversation",
    )?;
    app.set_page(1);
    app.invoke_chat_select_contact(conversation.to_string().into());
    pump_until(
        || {
            app.get_chat_messages()
                .iter()
                .any(|message| message.body == "fixture incoming message edited by peer")
        },
        "Relogin did not restore non-deleted history",
    )?;
    if app.get_chat_messages().row_count() != 1 || !app.get_chat_draft().is_empty() {
        println!(
            "UI_RELOGIN_DIAGNOSTIC rows={} draft_empty={} outgoing_rows={} pending_work={}",
            app.get_chat_messages().row_count(),
            app.get_chat_draft().is_empty(),
            app.get_chat_messages()
                .iter()
                .filter(|message| message.outgoing)
                .count(),
            hub.pending_work()
        );
    }
    assert!(
        app.get_chat_messages().row_count() == 1 && app.get_chat_draft().is_empty(),
        "Deleted messages or prior drafts reappeared after relogin"
    );
    app.set_page(0);
    let unread_peer = seed_runtime.block_on(peer.send_message(
        Scope::Conversation(conversation),
        "unread peer deletion fixture",
        Uuid::new_v4(),
        None,
        &[],
    ))?;
    pump_until(
        || {
            app.get_chat_contacts()
                .row_data(0)
                .is_some_and(|contact| contact.unread == 1)
        },
        "Hidden conversation did not acquire its real unread count",
    )?;
    let _: Value = seed_runtime.block_on(peer.mutate(
        Method::DELETE,
        &format!("messages/{}", unread_peer.id),
        None,
    ))?;
    pump_until(
        || {
            app.get_chat_contacts()
                .row_data(0)
                .is_some_and(|contact| contact.unread == 0)
        },
        "Peer deletion left a stale unread count in the hidden conversation",
    )?;
    app.invoke_login_signed_out();
    pump_until(
        || {
            app.get_login_visible()
                && app.get_chat_contacts().row_count() == 0
                && app.get_chat_messages().row_count() == 0
                && hub.current_user().is_none()
        },
        "Second logout did not reset UI before switching accounts",
    )?;
    app.set_login_identifier(outsider_name.into());
    app.set_login_password(password.into());
    app.invoke_login_submitted();
    pump_until(
        || {
            !app.get_login_visible()
                && !app.get_login_busy()
                && hub
                    .current_user()
                    .is_some_and(|user| user.id == outsider_id)
        },
        "Unrelated account did not sign in through AuthAdapter",
    )?;
    let settle = Instant::now() + Duration::from_millis(500);
    pump_until(|| Instant::now() >= settle, "Model settling deadline")?;
    assert!(
        app.get_chat_contacts().row_count() == 0
            && app.get_chat_messages().row_count() == 0
            && app.get_chat_draft().is_empty(),
        "Unrelated account inherited previous contacts/messages/drafts"
    );
    assert!(
        app.get_profile_name() == "Acceptance C",
        "Unrelated account inherited previous profile identity"
    );
    app.invoke_login_signed_out();
    pump_until(
        || hub.current_user().is_none() && app.get_login_visible(),
        "Final fixture logout failed",
    )?;
    hub.shutdown();
    seed_runtime.block_on(peer.logout(true))?;
    app.hide()?;
    println!("PASS: real AuthAdapter login, supplied headless UI history/send/edit/delete/realtime, independent peer readback, deleted-history relogin, logout/reset and unrelated-account isolation; only owned synthetic accounts and MemoryVault, no host media/pickers/notifications.");
    Ok(())
}
use screenshare::diagnostics;
