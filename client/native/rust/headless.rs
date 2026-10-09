use std::{fs::File, io::BufWriter, rc::Rc};

use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::{MessageRow, NavRow, OrbitChat, Theme};

struct OffscreenPlatform(Rc<MinimalSoftwareWindow>);

#[cfg(feature = "desktop")]
fn pin_target_visible(
    expected: &str,
    actual: &str,
    row_top: f32,
    row_height: f32,
    viewport_top: f32,
    viewport_height: f32,
) -> bool {
    expected == actual
        && row_height > 0.
        && viewport_height > 0.
        && row_top >= viewport_top - 1.
        && row_top < viewport_top + viewport_height - 1.
}

#[cfg(all(test, feature = "desktop"))]
mod pin_reveal_tests {
    #[test]
    fn visibility_oracle_rejects_above_below_wrong_and_empty_targets() {
        use super::pin_target_visible;
        assert!(pin_target_visible("pin", "pin", 24., 60., 10., 200.));
        assert!(!pin_target_visible("pin", "pin", -50., 60., 10., 200.));
        assert!(!pin_target_visible("pin", "pin", 220., 60., 10., 200.));
        assert!(!pin_target_visible("pin", "other", 24., 60., 10., 200.));
        assert!(!pin_target_visible("pin", "pin", 24., 0., 10., 200.));
    }
}

#[cfg(feature = "desktop")]
pub(crate) fn test_window() -> Result<Rc<MinimalSoftwareWindow>, Box<dyn std::error::Error>> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(OffscreenPlatform(window.clone())))?;
    Ok(window)
}
#[cfg(feature = "desktop")]
pub(crate) type TestWindow = (
    Rc<MinimalSoftwareWindow>,
    std::sync::mpsc::Receiver<Box<dyn FnOnce() + Send>>,
);
#[cfg(feature = "desktop")]
pub(crate) fn test_window_with_queue() -> Result<TestWindow, Box<dyn std::error::Error>> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let (queue, events) = std::sync::mpsc::sync_channel(256);
    slint::platform::set_platform(Box::new(LivePlatform {
        window: window.clone(),
        queue,
        quit: None,
    }))?;
    Ok((window, events))
}

#[cfg(feature = "desktop")]
struct LivePlatform {
    window: Rc<MinimalSoftwareWindow>,
    queue: std::sync::mpsc::SyncSender<Box<dyn FnOnce() + Send>>,
    quit: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
}
#[cfg(feature = "desktop")]
struct QueueProxy(
    std::sync::mpsc::SyncSender<Box<dyn FnOnce() + Send>>,
    Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
);
#[cfg(feature = "desktop")]
impl slint::platform::EventLoopProxy for QueueProxy {
    fn quit_event_loop(&self) -> Result<(), slint::EventLoopError> {
        if let Some(quit) = &self.1 {
            quit.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        Ok(())
    }
    fn invoke_from_event_loop(
        &self,
        event: Box<dyn FnOnce() + Send>,
    ) -> Result<(), slint::EventLoopError> {
        self.0
            .try_send(event)
            .map_err(|_| slint::EventLoopError::EventLoopTerminated)
    }
}
#[cfg(feature = "desktop")]
impl Platform for LivePlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }
    fn new_event_loop_proxy(&self) -> Option<Box<dyn slint::platform::EventLoopProxy>> {
        Some(Box::new(QueueProxy(self.queue.clone(), self.quit.clone())))
    }
}
#[cfg(feature = "desktop")]
pub(crate) fn fixture_window()
-> Result<(TestWindow, std::sync::Arc<std::sync::atomic::AtomicBool>), Box<dyn std::error::Error>> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let (queue, events) = std::sync::mpsc::sync_channel(256);
    let quit = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    slint::platform::set_platform(Box::new(LivePlatform {
        window: window.clone(),
        queue,
        quit: Some(quit.clone()),
    }))?;
    Ok(((window, events), quit))
}

#[cfg(feature = "desktop")]
macro_rules! live_pump {
    ($pump:expr, $condition:expr) => {
        ($pump)(concat!(file!(), ":", line!()), &$condition)
    };
}

#[cfg(feature = "desktop")]
pub fn verify_live(config: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    use orbitchat::network::{api::ApiClient, endpoints::Endpoints, vault::MemoryVault};
    use slint::Model;
    let owner: serde_json::Value = serde_json::from_slice(&std::fs::read(config)?)?;
    let endpoints = Endpoints::new(owner["api"].as_str().ok_or("Missing fixture API")?, true)?;
    if !matches!(endpoints.api.host(),Some(url::Host::Ipv4(ip))if ip.is_loopback()) {
        return Err("Headless live UI requires the owned loopback fixture".into());
    }
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let (queue, receiver) = std::sync::mpsc::sync_channel::<Box<dyn FnOnce() + Send>>(256);
    slint::platform::set_platform(Box::new(LivePlatform {
        window: window.clone(),
        queue,
        quit: None,
    }))?;
    let app = OrbitChat::new()?;
    let directory = tempfile::tempdir()?;
    let writer = crate::settings::bind_with_path(&app, directory.path().join("preferences.json"))?;
    let api = std::sync::Arc::new(ApiClient::new(
        endpoints,
        std::sync::Arc::new(MemoryVault::default()),
    )?);
    let presentation = crate::presentation::start_with_api(&app, api)?;
    app.show()?;
    window.set_size(slint::PhysicalSize::new(1280, 800));
    let pump = |stage: &str,
                condition: &dyn Fn() -> bool|
     -> Result<(), Box<dyn std::error::Error>> {
        println!("VERIFY UI wait: {stage}");
        let start = std::time::Instant::now();
        loop {
            while let Ok(event) = receiver.try_recv() {
                event()
            }
            slint::platform::update_timers_and_animations();
            if condition() {
                let _ = window.take_snapshot()?;
                println!("VERIFY UI ready: {stage}");
                return Ok(());
            }
            if start.elapsed() > std::time::Duration::from_secs(15) {
                let row_titles = app
                    .get_dialog_rows()
                    .iter()
                    .take(12)
                    .map(|row| row.title.chars().take(80).collect::<String>())
                    .collect::<Vec<_>>();
                let actions = app
                    .get_dialog_actions()
                    .iter()
                    .take(24)
                    .map(|action| action.chars().take(80).collect::<String>())
                    .collect::<Vec<_>>();
                return Err(format!(
                    "Headless live UI timed out at {stage}; authenticated={} busy={} connection={:?} server_selected={} scope_selected={} dialog_kind={:?} title_present={} read_only={} dialog_rows={} row_titles={row_titles:?} dialog_actions={actions:?} messages={} navigation={} unread={} mentions={} draft_chars={} error={:?}",
                    app.get_authenticated(), app.get_busy(), app.get_connection(),
                    !app.get_server_id().is_empty(), !app.get_scope_id().is_empty(),
                    app.get_dialog_kind(), !app.get_dialog_title().is_empty(),
                    app.get_dialog_read_only(), app.get_dialog_rows().row_count(),
                    app.get_messages().row_count(), app.get_navigation().row_count(),
                    app.get_unread_total(), app.get_mention_total(),
                    app.get_draft().chars().count(),
                    app.get_error().chars().take(400).collect::<String>(),
                ).into());
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    let suffix = uuid::Uuid::new_v4().simple().to_string();
    app.invoke_authenticate(
        format!("rust_ui_{}", &suffix[..12]).into(),
        format!("RustFixture!A1{suffix}").into(),
        "Synthetic native UI".into(),
        true,
    );
    live_pump!(pump, || app.get_authenticated()
        && !app.get_busy()
        && app.get_connection() == "connected")?;
    assert!(app.get_login_password().is_empty());
    app.invoke_action("add-community".into());
    live_pump!(pump, || app.get_dialog_kind() == "community")?;
    app.set_field_value("Synthetic UI community".into());
    app.invoke_dialog_action("Create community".into());
    live_pump!(pump, || app.get_servers().row_count() > 0
        && !app.get_busy())?;
    app.invoke_select_server(app.get_servers().row_data(0).unwrap().id);
    live_pump!(pump, || !app.get_server_id().is_empty() && !app.get_busy())?;
    app.invoke_action("Create text channel".into());
    live_pump!(pump, || app.get_dialog_kind() == "create-channel")?;
    app.set_field_value("rust-ui".into());
    app.invoke_dialog_action("Create".into());
    live_pump!(pump, || {
        app.get_navigation()
            .iter()
            .any(|row| row.title == "rust-ui")
            && !app.get_busy()
    })?;
    let channel = app
        .get_navigation()
        .iter()
        .find(|row| row.title == "rust-ui")
        .unwrap()
        .id;
    app.invoke_select_scope(channel.clone());
    live_pump!(pump, || !app.get_scope_id().is_empty()
        && !app.get_busy()
        && app.get_can_send())?;
    // Coalesced drafts keep the latest edit without overflowing the actor queue.
    for index in 0..300 {
        app.invoke_draft_changed(format!("Synthetic coalesced draft {index}").into());
    }
    live_pump!(pump, || app.get_draft() == "Synthetic coalesced draft 299")?;
    app.invoke_draft_changed("".into());
    live_pump!(pump, || app.get_draft().is_empty())?;
    app.invoke_focus_composer();
    assert!(
        app.get_dialog_title().is_empty(),
        "Composer must be outside any modal"
    );
    slint::platform::update_timers_and_animations();
    let _ = window.take_snapshot()?;
    for character in "Rust synthetic UI message".chars() {
        let text: SharedString = character.to_string().into();
        window.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.clone() });
        window.dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
    }
    assert_eq!(app.get_draft(), "Rust synthetic UI message");
    window.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: "\n".into() });
    window.dispatch_event(slint::platform::WindowEvent::KeyReleased { text: "\n".into() });
    live_pump!(pump, || app.get_messages().row_count() == 1
        && !app.get_busy())?;
    assert!(app.get_draft().is_empty());
    let message = app.get_messages().row_data(0).unwrap().id;
    app.invoke_message_action(message.clone(), "menu".into());
    live_pump!(pump, || app.get_dialog_kind() == "message")?;
    app.invoke_dialog_action("Pin".into());
    live_pump!(pump, || {
        app.get_messages()
            .row_data(0)
            .is_some_and(|row| row.status.contains("Pinned"))
    })?;
    for index in 0..12 {
        app.invoke_send(format!("Later synthetic history message {index}").into());
        live_pump!(pump, || app.get_messages().row_count() == index + 2
            && !app.get_busy())?;
    }
    let pin_capture =
        std::path::Path::new("artifacts/pin-live").join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir_all(&pin_capture)?;
    app.invoke_focus_composer();
    for character in "Unsent pin draft".chars() {
        let text: SharedString = character.to_string().into();
        window.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.clone() });
        window.dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
    }
    capture_window_views(&window, &pin_capture, "before-open-pin")?;
    let retained_ids: Vec<_> = app.get_messages().iter().map(|row| row.id).collect();
    app.invoke_action("pins".into());
    live_pump!(pump, || {
        app.get_dialog_kind() == "pins"
            && !app.get_dialog_title().is_empty()
            && app.get_dialog_rows().row_count() > 0
    })?;
    app.invoke_dialog_row(app.get_dialog_rows().row_data(0).unwrap().id);
    live_pump!(pump, || app.get_dialog_title().is_empty()
        && !app.get_busy())?;
    // Opening an older pin scrolls to its actual visible row and keeps newer
    // messages. The retired last-row check incorrectly required losing history.
    live_pump!(pump, || pin_target_visible(
        &message,
        &app.get_history_target_id(),
        app.get_history_target_top(),
        app.get_history_target_height(),
        app.get_conversation_top(),
        app.get_conversation_visible_height(),
    ))?;
    assert_eq!(
        app.get_messages()
            .iter()
            .map(|row| row.id)
            .collect::<Vec<_>>(),
        retained_ids,
        "Opening a pin must preserve the complete loaded timeline"
    );
    capture_window_views(&window, &pin_capture, "after-open-pin")?;
    println!("PIN VIEWS: {}", pin_capture.display());
    assert_eq!(
        app.get_draft(),
        "Unsent pin draft",
        "pin navigation lost the draft"
    );
    app.invoke_action("latest-messages".into());
    live_pump!(pump, || {
        app.get_history_focus().is_empty()
            && app.get_messages().row_count() == 13
            && !app.get_busy()
    })?;
    assert_eq!(app.get_draft(), "Unsent pin draft");
    app.invoke_select_scope(channel.clone());
    app.invoke_action("pins".into());
    live_pump!(pump, || {
        app.get_dialog_kind() == "pins"
            && !app.get_dialog_title().is_empty()
            && app.get_dialog_rows().row_count() == 1
    })?;
    app.invoke_dialog_row(app.get_dialog_rows().row_data(0).unwrap().id);
    live_pump!(pump, || {
        app.get_dialog_title().is_empty() && app.get_history_focus() == message && !app.get_busy()
    })?;
    app.invoke_message_action(message.clone(), "menu".into());
    live_pump!(pump, || app.get_dialog_kind() == "message"
        && !app.get_dialog_title().is_empty())?;
    app.invoke_dialog_action("Unpin".into());
    live_pump!(pump, || {
        app.get_dialog_title().is_empty()
            && app
                .get_messages()
                .iter()
                .any(|row| row.id == message && !row.status.contains("Pinned"))
    })?;
    capture_window_views(&window, &pin_capture, "after-unpin")?;
    app.invoke_action("pins".into());
    live_pump!(pump, || {
        app.get_dialog_kind() == "pins"
            && !app.get_dialog_title().is_empty()
            && app.get_dialog_rows().row_count() == 0
    })?;
    app.invoke_close_dialog();
    app.invoke_select_scope(channel);
    app.invoke_action("pins".into());
    live_pump!(pump, || {
        app.get_dialog_kind() == "pins"
            && !app.get_dialog_title().is_empty()
            && app.get_dialog_rows().row_count() == 0
    })?;
    app.invoke_close_dialog();
    let target = presentation.runtime.block_on(async {
        let channel: orbitchat::network::models::Channel = presentation
            .application
            .api
            .mutate(
                reqwest::Method::POST,
                &format!("servers/{}/channels", app.get_server_id()),
                Some(serde_json::json!({"name":"notice-target","type":"text"})),
            )
            .await?;
        presentation
            .application
            .api
            .send_message(
                orbitchat::network::models::Scope::Channel(channel.id),
                "Native notification target",
                uuid::Uuid::new_v4(),
                None,
                &[],
            )
            .await
    })?;
    let original_scope = app.get_scope_id();
    presentation
        .application
        .commands
        .try_send(orbitchat::application::Command::RevealMessage {
            message: target.id,
            epoch: presentation.application.api.epoch(),
        })?;
    live_pump!(pump, || app.get_history_focus() == target.id.to_string()
        && !app.get_busy())?;
    capture_window_views(&window, &pin_capture, "after-notification-cross-scope")?;
    if app.get_members().row_count() == 0 {
        return Err("Notification activation lost the current server member context".into());
    }
    assert!(
        app.get_draft().is_empty(),
        "another conversation received the previous draft"
    );
    app.invoke_select_scope(original_scope.clone());
    live_pump!(pump, || {
        app.get_scope_id() == original_scope
            && app.get_draft() == "Unsent pin draft"
            && !app.get_busy()
    })?;
    presentation
        .application
        .commands
        .try_send(orbitchat::application::Command::RevealMessage {
            message: target.id,
            epoch: presentation.application.api.epoch().wrapping_sub(1),
        })?;
    app.invoke_action("pins".into());
    live_pump!(pump, || app.get_dialog_kind() == "pins"
        && !app.get_dialog_title().is_empty())?;
    assert_eq!(
        app.get_scope_id(),
        original_scope,
        "stale notification command crossed its session"
    );
    app.invoke_close_dialog();
    verify_live_admin(&app, &presentation, &window, &pump)?;
    app.invoke_preference_open();
    app.invoke_preference_command("Toggle 24-hour clock".into());
    app.invoke_close_dialog();
    live_pump!(pump, || {
        app.get_messages()
            .row_data(0)
            .is_some_and(|row| row.time.contains("AM") || row.time.contains("PM"))
    })?;
    let output = pin_capture.join("live-rust-ui.png");
    std::fs::create_dir_all(output.parent().unwrap())?;
    let pixels = window.take_snapshot()?;
    let mut encoder = png::Encoder::new(
        BufWriter::new(File::create(output)?),
        pixels.width(),
        pixels.height(),
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()?
        .write_image_data(pixels.as_bytes())?;
    presentation
        .runtime
        .block_on(presentation.application.api.logout(false))?;
    app.hide()?;
    presentation
        .runtime
        .block_on(presentation.application.shutdown());
    drop(writer);
    println!(
        "PASS: real headless Slint register/auth/session, Rust worker + WebSocket, community/channel, keyboard send, pin/reveal/unpin/reentry with draft preservation, persisted clock presentation and rendered snapshots; synthetic fixture only"
    );
    Ok(())
}

#[cfg(feature = "desktop")]
type LiveCheck = Result<(), Box<dyn std::error::Error>>;
#[cfg(feature = "desktop")]
type LivePump<'a> = dyn Fn(&str, &dyn Fn() -> bool) -> LiveCheck + 'a;
#[cfg(feature = "desktop")]
fn verify_live_admin(
    app: &OrbitChat,
    presentation: &crate::presentation::Presentation,
    window: &MinimalSoftwareWindow,
    pump: &LivePump<'_>,
) -> LiveCheck {
    use orbitchat::network::{
        api::ApiClient,
        models::{Channel, Page, Server},
        realtime,
        vault::MemoryVault,
    };
    use serde_json::{Value, json};
    use slint::Model;
    use std::{cell::RefCell, collections::HashMap, sync::Arc};
    use tokio_util::sync::CancellationToken;
    use uuid::Uuid;
    let original_server = app.get_server_id();
    let original_scope = app.get_scope_id();
    let captures =
        std::path::Path::new("artifacts/live-native-admin").join(Uuid::new_v4().to_string());
    std::fs::create_dir_all(&captures)?;
    let user: Uuid = app
        .get_session_key()
        .split_once(':')
        .ok_or("Missing UI account")?
        .0
        .parse()?;
    let owner = Arc::new(ApiClient::new(
        presentation.application.api.endpoints.clone(),
        Arc::new(MemoryVault::default()),
    )?);
    let victim = ApiClient::new(
        presentation.application.api.endpoints.clone(),
        Arc::new(MemoryVault::default()),
    )?;
    let suffix = Uuid::new_v4().simple().to_string();
    let password = format!("RustFixture!A1{suffix}");
    let victim_name = format!("rust_admin_member_{}", &suffix[..10]);
    let mask = [
        "MANAGE_ROLES",
        "MANAGE_CHANNELS",
        "BAN_MEMBERS",
        "VIEW_AUDIT_LOG",
    ]
    .iter()
    .map(|key| {
        orbitchat::permissions::registry()
            .iter()
            .find(|p| p.key == *key)
            .expect("shared permission")
            .bit
    })
    .fold(0, |a, b| a | b);
    let (server,alpha,beta,role,moderator,invite,victim_user)=presentation.runtime.block_on(async {
        owner.authenticate(&format!("rust_admin_owner_{}",&suffix[..10]),&password,Some("Synthetic admin owner")).await?;
        let victim_user=victim.authenticate(&victim_name,&password,Some("Synthetic named member")).await?;
        let server:Server=owner.mutate(reqwest::Method::POST,"servers",Some(json!({"name":"Native live admin fixture"}))).await?;
        let role:Value=owner.mutate(reqwest::Method::POST,&format!("servers/{}/roles",server.id),Some(json!({"name":"Native UI editable","permissions":2}))).await?;
        let moderator:Value=owner.mutate(reqwest::Method::POST,&format!("servers/{}/roles",server.id),Some(json!({"name":"Native UI moderator","permissions":mask}))).await?;
        // Guarantee real audit pagination before the UI account joins this fixture.
        for index in 0..51 {
            let _:Value=owner.mutate(reqwest::Method::PATCH,&format!("roles/{}",role["id"].as_str().unwrap()),Some(json!({"name":if index==50{"Native UI editable".to_owned()}else{format!("Owned audit revision {index}")}}))).await?;
        }
        let alpha:Channel=owner.mutate(reqwest::Method::POST,&format!("servers/{}/channels",server.id),Some(json!({"name":"admin-alpha","type":"text"}))).await?;
        let beta:Channel=owner.mutate(reqwest::Method::POST,&format!("servers/{}/channels",server.id),Some(json!({"name":"admin-beta","type":"text"}))).await?;
        let invitation:Value=owner.mutate(reqwest::Method::POST,&format!("servers/{}/invites",server.id),Some(json!({}))).await?;
        let invite=invitation["code"].as_str().unwrap().to_owned();
        let _:Value=victim.mutate(reqwest::Method::POST,&format!("invites/{invite}/join"),None).await?;
        let _:Value=presentation.application.api.mutate(reqwest::Method::POST,"friends/requests",Some(json!({"recipient_id":victim_user.id}))).await?;
        let requests:Page<Value>=victim.get("friends/requests").await?;
        let request=requests.items.first().and_then(|row|row["id"].as_str()).ok_or_else(||orbitchat::network::api::ApiError::local("fixture","Owned friend request missing"))?;
        let _:Value=victim.mutate(reqwest::Method::POST,&format!("friends/requests/{request}/accept"),None).await?;
        Ok::<_,orbitchat::network::api::ApiError>((server,alpha,beta,role,moderator,invite,victim_user))
    })?;
    let role: Uuid = role["id"].as_str().ok_or("Role missing")?.parse()?;
    let moderator: Uuid = moderator["id"]
        .as_str()
        .ok_or("Moderator role missing")?
        .parse()?;
    app.invoke_action("add-community".into());
    live_pump!(pump, || app.get_dialog_kind() == "community"
        && !app.get_dialog_title().is_empty())?;
    app.set_field_value(invite.clone().into());
    app.invoke_dialog_action("Join invitation".into());
    live_pump!(pump, || {
        app.get_servers()
            .iter()
            .any(|row| row.id == server.id.to_string())
            && !app.get_busy()
    })?;
    let members: Page<Value> = presentation
        .runtime
        .block_on(owner.get(&format!("servers/{}/members", server.id)))?;
    let member = members
        .items
        .iter()
        .find(|row| row["user"]["id"] == user.to_string())
        .and_then(|row| row["id"].as_str())
        .ok_or("UI membership missing")?
        .to_owned();
    let victim_member = members
        .items
        .iter()
        .find(|row| row["user"]["id"] == victim_user.id.to_string())
        .and_then(|row| row["id"].as_str())
        .ok_or("Synthetic member missing")?
        .to_owned();
    let _: Value = presentation.runtime.block_on(owner.mutate(
        reqwest::Method::PUT,
        &format!("servers/{}/members/{member}/roles/{moderator}", server.id),
        None,
    ))?;
    app.invoke_select_server(server.id.to_string().into());
    live_pump!(pump, || {
        app.get_server_id() == server.id.to_string()
            && app
                .get_server_actions()
                .iter()
                .any(|action| action == "Roles")
            && !app.get_busy()
    })?;
    app.invoke_select_scope(alpha.id.to_string().into());
    live_pump!(pump, || app.get_scope_id() == alpha.id.to_string()
        && app.get_can_send()
        && !app.get_busy())?;

    let cancel = CancellationToken::new();
    let (send, events) = tokio::sync::mpsc::channel(512);
    let (_commands, commands) = tokio::sync::mpsc::channel(16);
    let stream =
        presentation
            .runtime
            .spawn(realtime::run(owner.clone(), cancel.clone(), send, commands));
    let events = RefCell::new(events);
    let seen = RefCell::new(HashMap::<String, usize>::new());
    let count = |kind: &str| {
        while let Ok(event) = events.borrow_mut().try_recv() {
            if let realtime::Event::Envelope(_, event) = event
                && (event.kind == "connection.ready"
                    || event.data["server_id"] == server.id.to_string())
            {
                *seen.borrow_mut().entry(event.kind).or_default() += 1;
            }
        }
        seen.borrow().get(kind).copied().unwrap_or(0)
    };
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        live_pump!(pump, || count("connection.ready") > 0)?;
        // Profile Message must leave guild context and restore each scope's draft.
        app.invoke_draft_changed("Owned guild draft Żółw".into());
        live_pump!(pump, || app.get_draft() == "Owned guild draft Żółw")?;
        app.invoke_action(format!("user:{}", victim_user.id).into());
        live_pump!(pump, || app.get_dialog_kind() == "person")?;
        app.invoke_dialog_action("Message".into());
        live_pump!(pump, || {
            app.get_server_id().is_empty()
                && app.get_dialog_title().is_empty()
                && !app.get_scope_id().is_empty()
                && app.get_draft().is_empty()
                && !app.get_busy()
        })?;
        let dm: Uuid = app.get_scope_id().parse()?;
        app.invoke_draft_changed("Owned direct draft 🦀".into());
        live_pump!(pump, || app.get_draft() == "Owned direct draft 🦀")?;
        app.invoke_select_server(server.id.to_string().into());
        live_pump!(pump, || app.get_server_id() == server.id.to_string()
            && !app.get_busy())?;
        app.invoke_select_scope(alpha.id.to_string().into());
        live_pump!(pump, || {
            app.get_scope_id() == alpha.id.to_string()
                && app.get_draft() == "Owned guild draft Żółw"
                && !app.get_busy()
        })?;
        app.invoke_action(format!("user:{}", victim_user.id).into());
        live_pump!(pump, || app.get_dialog_kind() == "person")?;
        app.invoke_dialog_action("Message".into());
        live_pump!(pump, || {
            app.get_server_id().is_empty()
                && app.get_scope_id() == dm.to_string()
                && app.get_draft() == "Owned direct draft 🦀"
                && app.get_dialog_title().is_empty()
                && !app.get_busy()
        })?;
        app.invoke_send("Owned profile scoped DM".into());
        live_pump!(pump, || {
            app.get_messages()
                .iter()
                .any(|row| row.content == "Owned profile scoped DM")
                && !app.get_busy()
        })?;
        let delivered: Page<orbitchat::network::models::Message> = presentation
            .runtime
            .block_on(victim.get(&format!("direct-conversations/{dm}/messages")))?;
        assert!(
            delivered
                .items
                .iter()
                .any(|row| row.content.as_deref() == Some("Owned profile scoped DM"))
        );
        app.invoke_action("profile".into());
        live_pump!(pump, || app.get_dialog_kind() == "profile"
            && !app.get_dialog_title().is_empty())?;
        assert!(app.get_settings_open());
        app.invoke_settings_close();
        crate::presentation::dialog(
            app,
            orbitchat::application::Dialog {
                kind: "profile".into(),
                title: "Delayed profile".into(),
                ..Default::default()
            },
        );
        assert!(
            app.get_dialog_title().is_empty(),
            "Late profile reopened closed settings"
        );
        app.invoke_preference_open();
        live_pump!(pump, || app.get_settings_open()
            && app.get_dialog_kind() == "profile")?;
        app.invoke_settings_navigate("voice".into());
        crate::presentation::dialog(
            app,
            orbitchat::application::Dialog {
                kind: "profile".into(),
                title: "Delayed profile".into(),
                ..Default::default()
            },
        );
        assert!(app.get_dialog_title().is_empty());
        assert!(
            !presentation
                .application
                .view_visible
                .load(std::sync::atomic::Ordering::SeqCst),
            "Settings must not acknowledge hidden chat messages"
        );
        let me: orbitchat::network::models::User = presentation
            .runtime
            .block_on(presentation.application.api.get("users/me"))?;
        let text = format!("Owned modal mention @{}", me.username);
        let _: orbitchat::network::models::Message =
            presentation.runtime.block_on(victim.send_message(
                orbitchat::network::models::Scope::Conversation(dm),
                &text,
                Uuid::new_v4(),
                None,
                &[],
            ))?;
        live_pump!(pump, || {
            app.get_messages().iter().any(|row| row.content == text)
                && app
                    .get_navigation()
                    .iter()
                    .any(|row| row.id == dm.to_string() && row.unread > 0)
        })?;
        let counter: Value = presentation.runtime.block_on(
            presentation
                .application
                .api
                .get(&format!("direct-conversations/{dm}/read-state")),
        )?;
        assert!(
            counter["unread_count"].as_u64().unwrap_or_default() > 0,
            "modal message was acknowledged before viewing"
        );
        presentation
            .application
            .commands
            .try_send(orbitchat::application::Command::Refresh)?;
        // Pins follows Refresh in the actor queue, proving the hidden reload ended.
        app.invoke_action("pins".into());
        live_pump!(pump, || {
            app.get_dialog_kind() == "pins"
                && app
                    .get_navigation()
                    .iter()
                    .any(|row| row.id == dm.to_string() && row.unread > 0)
                && !app.get_busy()
        })?;
        let counter: Value = presentation.runtime.block_on(
            presentation
                .application
                .api
                .get(&format!("direct-conversations/{dm}/read-state")),
        )?;
        assert!(
            counter["unread_count"].as_u64().unwrap_or_default() > 0,
            "hidden refresh erased unread"
        );
        app.invoke_close_dialog();
        assert!(
            app.get_settings_open(),
            "Closing the secondary dialog must preserve the settings page"
        );
        assert!(
            !presentation
                .application
                .view_visible
                .load(std::sync::atomic::Ordering::SeqCst)
        );
        app.invoke_settings_close();
        live_pump!(pump, || {
            app.get_navigation()
                .iter()
                .any(|row| row.id == dm.to_string() && row.unread == 0)
        })?;
        app.invoke_select_server(server.id.to_string().into());
        live_pump!(pump, || app.get_server_id() == server.id.to_string()
            && !app.get_busy())?;
        app.invoke_select_scope(alpha.id.to_string().into());
        live_pump!(pump, || {
            app.get_scope_id() == alpha.id.to_string()
                && app.get_draft() == "Owned guild draft Żółw"
                && !app.get_busy()
        })?;
        println!(
            "PASS: actual Slint profile Message uses DM scope, preserves guild/direct drafts and scoped send; modal realtime/Refresh keeps unread until visible"
        );
        // Human role picker uses the rendered member/role names, not typed IDs.
        app.invoke_action("Members".into());
        live_pump!(pump, || app.get_dialog_kind() == "members"
            && !app.get_busy())?;
        app.invoke_dialog_row(victim_member.clone().into());
        live_pump!(pump, || app.get_dialog_kind() == "member-command")?;
        assert_eq!(app.get_field_label(), "Nickname");
        app.invoke_dialog_action("Assign role".into());
        live_pump!(pump, || {
            app.get_dialog_kind() == "member-role-assign"
                && app
                    .get_dialog_rows()
                    .iter()
                    .any(|row| row.title == "Native UI editable")
        })?;
        assert!(
            !app.get_dialog_rows()
                .iter()
                .any(|row| row.title == "Native UI moderator")
        );
        app.invoke_dialog_row(role.to_string().into());
        live_pump!(pump, || app.get_dialog_title().is_empty()
            && !app.get_busy())?;
        let assigned: Page<Value> = presentation
            .runtime
            .block_on(owner.get(&format!("servers/{}/members", server.id)))?;
        assert!(assigned.items.iter().any(|row| {
            row["id"] == victim_member
                && row["role_ids"]
                    .as_array()
                    .is_some_and(|ids| ids.contains(&json!(role)))
        }));
        app.invoke_action("Members".into());
        live_pump!(pump, || app.get_dialog_kind() == "members"
            && !app.get_busy())?;
        app.invoke_dialog_row(victim_member.clone().into());
        live_pump!(pump, || app.get_dialog_kind() == "member-command")?;
        app.invoke_dialog_action("Remove role".into());
        live_pump!(pump, || {
            app.get_dialog_kind() == "member-role-remove"
                && app
                    .get_dialog_rows()
                    .iter()
                    .any(|row| row.id == role.to_string())
        })?;
        app.invoke_dialog_row(role.to_string().into());
        live_pump!(pump, || app.get_dialog_title().is_empty()
            && !app.get_busy())?;
        app.invoke_action("Members".into());
        live_pump!(pump, || app.get_dialog_kind() == "members"
            && !app.get_busy())?;
        app.invoke_dialog_row(victim_member.clone().into());
        live_pump!(pump, || app.get_dialog_kind() == "member-command")?;
        app.set_second_value("Synthetic native UI ban".into());
        app.invoke_dialog_action("Ban".into());
        live_pump!(pump, || app.get_dialog_title().is_empty()
            && !app.get_busy())?;
        app.invoke_action("Bans".into());
        live_pump!(pump, || {
            app.get_dialog_kind() == "bans"
                && app.get_dialog_rows().row_count() > 0
                && !app.get_busy()
        })?;
        assert_eq!(app.get_field_label(), "Search bans");
        app.set_field_value(victim_name.clone().into());
        app.invoke_dialog_action("Search bans".into());
        live_pump!(pump, || app.get_dialog_rows().row_count() == 1
            && !app.get_busy())?;
        assert!(
            app.get_dialog_rows()
                .row_data(0)
                .unwrap()
                .subtitle
                .contains("Synthetic native UI ban")
        );
        app.invoke_dialog_row(app.get_dialog_rows().row_data(0).unwrap().id);
        live_pump!(pump, || app.get_dialog_kind() == "ban-command")?;
        app.set_second_value("Unsaved live appeal Żółw".into());
        let before = count("member.updated");
        let _: Value = presentation.runtime.block_on(owner.mutate(
            reqwest::Method::POST,
            &format!("servers/{}/bans/{}/unban", server.id, victim_user.id),
            Some(json!({"reason":"Synthetic external appeal"})),
        ))?;
        live_pump!(pump, || app.get_dialog_read_only()
            && count("member.updated") > before)?;
        assert_eq!(app.get_second_value(), "Unsaved live appeal Żółw");
        assert!(
            !app.get_dialog_actions()
                .iter()
                .any(|action| action == "Unban")
        );
        app.invoke_close_dialog();
        app.invoke_action("Bans".into());
        live_pump!(pump, || {
            app.get_dialog_kind() == "bans"
                && app.get_dialog_rows().row_count() == 0
                && !app.get_busy()
        })?;
        app.set_field_value(victim_name.clone().into());
        app.set_busy(true);
        app.invoke_dialog_action("Search bans".into());
        live_pump!(pump, || app.get_dialog_rows().row_count() == 0
            && !app.get_busy())?;
        let _: Value = presentation.runtime.block_on(victim.mutate(
            reqwest::Method::POST,
            &format!("invites/{invite}/join"),
            None,
        ))?;
        let current: Page<Value> = presentation
            .runtime
            .block_on(owner.get(&format!("servers/{}/members", server.id)))?;
        let target = current
            .items
            .iter()
            .find(|row| row["user"]["id"] == victim_user.id.to_string())
            .and_then(|row| row["id"].as_str())
            .ok_or("Rejoined member missing")?;
        // Ban broadcasts member.left to active members; member.updated is the
        // separate unban event. Keep the second authorized WebSocket assertion.
        let before = count("member.left");
        let _: Value = presentation.runtime.block_on(owner.mutate(
            reqwest::Method::POST,
            &format!("servers/{}/members/{target}/ban", server.id),
            Some(json!({"reason":"Synthetic canonical reban"})),
        ))?;
        live_pump!(pump, || {
            app.get_dialog_rows()
                .iter()
                .any(|row| row.subtitle.contains("Synthetic canonical reban"))
                && count("member.left") > before
        })?;
        assert_eq!(app.get_field_value(), victim_name);
        app.invoke_dialog_row(app.get_dialog_rows().row_data(0).unwrap().id);
        live_pump!(pump, || app.get_dialog_kind() == "ban-command"
            && !app.get_dialog_read_only())?;
        app.set_second_value("Synthetic native UI appeal".into());
        app.invoke_dialog_action("Unban".into());
        live_pump!(pump, || app.get_dialog_title().is_empty()
            && !app.get_busy())?;
        let bans: Page<Value> = presentation
            .runtime
            .block_on(owner.get(&format!("servers/{}/bans", server.id)))?;
        assert!(bans.items.is_empty());

        // Keep the audit observer authorized. Unban leaves the victim outside
        // the server, so rejoin and resolve its current active membership.
        let _: Value = presentation.runtime.block_on(victim.mutate(
            reqwest::Method::POST,
            &format!("invites/{invite}/join"),
            None,
        ))?;
        let audit_members: Page<Value> = presentation
            .runtime
            .block_on(owner.get(&format!("servers/{}/members", server.id)))?;
        let audit_target = audit_members
            .items
            .iter()
            .find(|row| row["user"]["id"] == victim_user.id.to_string() && row["state"] == "active")
            .and_then(|row| row["id"].as_str())
            .ok_or("Active audit target missing after rejoin")?
            .to_owned();
        app.invoke_action("Audit log".into());
        live_pump!(pump, || {
            app.get_dialog_kind() == "audit-logs"
                && app.get_dialog_rows().row_count() == 50
                && !app.get_busy()
        })?;
        app.invoke_dialog_action("More audit entries".into());
        live_pump!(pump, || app.get_dialog_rows().row_count() > 50
            && !app.get_busy())?;
        app.invoke_dialog_action("Choose action".into());
        live_pump!(pump, || app.get_dialog_kind() == "audit-actions")?;
        app.invoke_dialog_row(
            app.get_dialog_rows()
                .iter()
                .find(|row| row.title == "Timeouts")
                .ok_or("Timeout filter missing")?
                .id,
        );
        live_pump!(pump, || {
            app.get_dialog_kind() == "audit-logs"
                && app.get_dialog_rows().row_count() == 0
                && !app.get_busy()
        })?;
        app.invoke_dialog_action("Choose actor".into());
        live_pump!(pump, || app.get_dialog_kind() == "audit-actors")?;
        let owner_actor = app
            .get_dialog_rows()
            .iter()
            .find(|row| row.title == "Synthetic admin owner")
            .ok_or("Owned moderator picker missing")?
            .id;
        app.invoke_dialog_row(owner_actor.clone());
        live_pump!(pump, || {
            app.get_dialog_kind() == "audit-logs"
                && app.get_dialog_rows().row_count() == 0
                && !app.get_busy()
        })?;
        let before = count("member.updated");
        let _: Value = presentation.runtime.block_on(owner.mutate(
            reqwest::Method::PUT,
            &format!("servers/{}/members/{audit_target}/timeout", server.id),
            Some(json!({"duration_seconds":600,"reason":"Live filtered audit refresh"})),
        ))?;
        live_pump!(pump, || {
            app.get_dialog_rows()
                .iter()
                .any(|row| row.subtitle.contains("Live filtered audit refresh"))
                && count("member.updated") > before
        })?;
        assert_eq!(app.get_field_value(), "member.timed_out");
        assert_eq!(app.get_second_value(), owner_actor);
        let clear_events = count("member.updated");
        let _: Value = presentation.runtime.block_on(owner.mutate(
            reqwest::Method::DELETE,
            &format!("servers/{}/members/{audit_target}/timeout", server.id),
            Some(json!({"reason":"Live filtered audit clear"})),
        ))?;
        live_pump!(pump, || app.get_can_send()
            && count("member.updated") > clear_events)?;
        app.set_busy(true);
        app.invoke_dialog_action("Clear filters".into());
        live_pump!(pump, || app.get_dialog_rows().row_count() == 50
            && !app.get_busy())?;
        app.invoke_dialog_action("Choose action".into());
        live_pump!(pump, || app.get_dialog_kind() == "audit-actions")?;
        app.invoke_dialog_row(
            app.get_dialog_rows()
                .iter()
                .find(|row| row.title == "Bans")
                .ok_or("Ban filter missing")?
                .id,
        );
        live_pump!(pump, || {
            app.get_dialog_kind() == "audit-logs"
                && app.get_dialog_rows().row_count() == 2
                && !app.get_busy()
        })?;
        app.invoke_dialog_action("Choose actor".into());
        live_pump!(pump, || app.get_dialog_kind() == "audit-actors")?;
        let actor = app
            .get_dialog_rows()
            .iter()
            .find(|row| row.title == app.get_username())
            .ok_or("Human actor picker missing")?
            .id;
        app.invoke_dialog_row(actor);
        live_pump!(pump, || {
            app.get_dialog_kind() == "audit-logs"
                && app.get_dialog_rows().row_count() == 1
                && !app.get_busy()
        })?;
        assert!(
            app.get_dialog_rows()
                .row_data(0)
                .unwrap()
                .subtitle
                .contains("Synthetic native UI ban")
        );
        app.invoke_dialog_row(app.get_dialog_rows().row_data(0).unwrap().id);
        live_pump!(pump, || app.get_dialog_kind() == "audit-entry")?;
        assert!(
            app.get_dialog_description()
                .contains("Synthetic native UI ban")
        );
        capture_window_views(window, &captures, "safe-audit-details")?;
        app.invoke_close_dialog();

        // The other client's actual server stream drives category/order refresh.
        let category: Channel = presentation.runtime.block_on(owner.mutate(
            reqwest::Method::POST,
            &format!("servers/{}/channels", server.id),
            Some(json!({"name":"Native live category","type":"category"})),
        ))?;
        for channel in [&alpha, &beta] {
            let _: Channel = presentation.runtime.block_on(owner.mutate(
                reqwest::Method::PATCH,
                &format!("channels/{}", channel.id),
                Some(json!({"category_id":category.id})),
            ))?;
        }
        let canonical_alpha: Channel = presentation
            .runtime
            .block_on(owner.get(&format!("channels/{}", alpha.id)))?;
        let _: Channel = presentation.runtime.block_on(owner.mutate(
            reqwest::Method::PATCH,
            &format!("channels/{}", beta.id),
            Some(json!({"position":canonical_alpha.position})),
        ))?;
        live_pump!(pump, || {
            let rows = app.get_navigation().iter().collect::<Vec<_>>();
            let first = rows.iter().position(|row| row.id == beta.id.to_string());
            let second = rows.iter().position(|row| row.id == alpha.id.to_string());
            rows.iter()
                .any(|row| row.category && row.id == category.id.to_string())
                && first.zip(second).is_some_and(|(a, b)| a < b)
                && count("channel.updated") > 0
        })?;
        let timeout_events = count("member.updated");
        let _: Value = presentation.runtime.block_on(owner.mutate(
            reqwest::Method::PUT,
            &format!("servers/{}/members/{member}/timeout", server.id),
            Some(json!({"duration_seconds":600,"reason":"Synthetic UI timeout refresh"})),
        ))?;
        live_pump!(pump, || !app.get_can_send()
            && count("member.updated") > timeout_events)?;
        let clear_events = count("member.updated");
        let _: Value = presentation.runtime.block_on(owner.mutate(
            reqwest::Method::DELETE,
            &format!("servers/{}/members/{member}/timeout", server.id),
            Some(json!({"reason":"Synthetic UI timeout clear"})),
        ))?;
        live_pump!(pump, || app.get_can_send()
            && count("member.updated") > clear_events)?;

        app.invoke_action("Roles".into());
        live_pump!(pump, || {
            app.get_dialog_kind() == "roles"
                && app
                    .get_dialog_rows()
                    .iter()
                    .any(|row| row.id == role.to_string())
                && !app.get_busy()
        })?;
        let roles: Page<Value> = presentation
            .runtime
            .block_on(owner.get(&format!("servers/{}/roles", server.id)))?;
        let managed = roles
            .items
            .iter()
            .find(|row| row["managed"] == true)
            .and_then(|row| row["id"].as_str())
            .ok_or("Managed role missing")?;
        app.invoke_dialog_row(managed.into());
        live_pump!(pump, || app.get_dialog_kind() == "edit-role"
            && app.get_dialog_read_only())?;
        let managed_name = app.get_field_value();
        let managed_mask = app.get_second_value();
        app.invoke_focus_dialog();
        window.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: "x".into() });
        window.dispatch_event(slint::platform::WindowEvent::KeyReleased { text: "x".into() });
        assert_eq!(
            app.get_field_value(),
            managed_name,
            "managed field accepted typing"
        );
        assert_eq!(app.get_second_value(), managed_mask);
        assert!(
            !app.get_dialog_actions()
                .iter()
                .any(|action| action == "Save role")
        );
        app.invoke_dialog_action("Save role".into());
        live_pump!(pump, || !app.get_error().is_empty() && !app.get_busy())?;
        capture_window_views(window, &captures, "managed-role-disabled")?;
        app.invoke_action("Roles".into());
        live_pump!(pump, || app.get_dialog_kind() == "roles" && !app.get_busy())?;
        let role_events = count("role.updated");
        let _: Value = presentation.runtime.block_on(owner.mutate(
            reqwest::Method::PATCH,
            &format!("roles/{role}"),
            Some(json!({"name":"Canonical UI role"})),
        ))?;
        live_pump!(pump, || {
            app.get_dialog_rows()
                .iter()
                .any(|row| row.title == "Canonical UI role")
                && count("role.updated") > role_events
        })?;
        app.invoke_dialog_row(role.to_string().into());
        live_pump!(pump, || app.get_dialog_kind() == "edit-role"
            && !app.get_dialog_read_only())?;
        assert_eq!(app.get_field_label(), "Role name");
        app.set_field_value("Unsaved native Żółw".into());
        capture_window_views(window, &captures, "before-role-revocation")?;
        let unsaved_mask = app.get_second_value();
        let before = count("member.updated");
        let _: Value = presentation.runtime.block_on(owner.mutate(
            reqwest::Method::DELETE,
            &format!("servers/{}/members/{member}/roles/{moderator}", server.id),
            None,
        ))?;
        live_pump!(pump, || app.get_dialog_read_only()
            && count("member.updated") > before)?;
        assert_eq!(app.get_field_value(), "Unsaved native Żółw");
        assert_eq!(app.get_second_value(), unsaved_mask);
        capture_window_views(window, &captures, "after-role-revocation")?;
        app.invoke_focus_dialog();
        window.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: "x".into() });
        window.dispatch_event(slint::platform::WindowEvent::KeyReleased { text: "x".into() });
        assert_eq!(
            app.get_field_value(),
            "Unsaved native Żółw",
            "disabled role editor accepted typing"
        );
        app.invoke_dialog_action("Save role".into());
        live_pump!(pump, || !app.get_error().is_empty() && !app.get_busy())?;
        let canonical: Page<Value> = presentation
            .runtime
            .block_on(owner.get(&format!("servers/{}/roles", server.id)))?;
        let canonical = canonical
            .items
            .iter()
            .find(|row| row["id"] == role.to_string())
            .ok_or("Canonical role missing")?;
        assert_eq!(canonical["name"], "Canonical UI role");
        assert_eq!(canonical["permissions"], 2);
        app.invoke_close_dialog();
        let current = count("role.updated");
        let _: Value = presentation.runtime.block_on(owner.mutate(
            reqwest::Method::PATCH,
            &format!("roles/{role}"),
            Some(json!({"name":"Closed editor canonical"})),
        ))?;
        live_pump!(pump, || count("role.updated") > current)?;
        assert!(
            app.get_dialog_title().is_empty(),
            "realtime refresh reopened a closed admin dialog"
        );
        Ok(())
    })();
    cancel.cancel();
    presentation.runtime.block_on(stream)?;
    result?;
    app.invoke_select_server(original_server.clone());
    live_pump!(pump, || app.get_server_id() == original_server
        && !app.get_busy())?;
    app.invoke_select_scope(original_scope.clone());
    live_pump!(pump, || app.get_scope_id() == original_scope
        && !app.get_busy())?;
    println!(
        "PASS: actual Slint named role assign/remove, bans search/unban/private reasons, 50-entry audit pagination/action/actor filters, second-client native WS category/order/timeout/role refresh, permission revocation preserving dirty Unicode and disabled typing, closed editor stays closed"
    );
    println!("ADMIN VIEWS: {}", captures.display());
    Ok(())
}

#[cfg(feature = "desktop")]
pub(crate) fn capture_window_views(
    window: &MinimalSoftwareWindow,
    directory: &std::path::Path,
    phase: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    for (width, height) in [(800, 600), (1280, 800), (1920, 1080)] {
        window.set_size(slint::PhysicalSize::new(width, height));
        slint::platform::update_timers_and_animations();
        let pixels = window.take_snapshot()?;
        image::save_buffer(
            directory.join(format!("{phase}-{width}x{height}.png")),
            pixels.as_bytes(),
            pixels.width(),
            pixels.height(),
            image::ColorType::Rgba8,
        )?;
    }
    window.set_size(slint::PhysicalSize::new(1280, 800));
    Ok(())
}

impl Platform for OffscreenPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

pub fn snapshot(
    path: &str,
    width: u32,
    height: u32,
    scene: &str,
    scale: f32,
) -> Result<(), Box<dyn std::error::Error>> {
    if !(640..=3840).contains(&width)
        || !(480..=2160).contains(&height)
        || !scale.is_finite()
        || !(1.0..=2.0).contains(&scale)
        || width as f32 * scale > 3840.0
        || height as f32 * scale > 2160.0
    {
        return Err("Snapshot dimensions exceed the supported test bounds".into());
    }
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(OffscreenPlatform(window.clone())))?;
    let app = OrbitChat::new()?;
    let directory = tempfile::tempdir()?;
    let writer = crate::settings::bind_with_path(&app, directory.path().join("preferences.json"))?;
    if !scene.starts_with("login") {
        seed(&app);
    }
    if scene.contains("settings") {
        app.invoke_action("settings".into());
    }
    if scene.contains("light") {
        app.invoke_dialog_action("Light".into());
    }
    if scene.contains("navy") {
        app.invoke_dialog_action("Navy".into());
    }
    if scene.contains("large") {
        for _ in 0..4 {
            app.invoke_dialog_action("Larger text".into());
        }
    }
    if scene.contains("about") {
        app.invoke_dialog_action("About OrbitChat".into());
    }
    if scene.starts_with("login") {
        app.invoke_close_dialog();
    }
    app.show()?;
    window.dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged {
        scale_factor: scale,
    });
    window.set_size(slint::PhysicalSize::new(
        (width as f32 * scale) as u32,
        (height as f32 * scale) as u32,
    ));
    slint::platform::update_timers_and_animations();
    crate::ux_scenes::apply(&app, scene);
    slint::platform::update_timers_and_animations();
    if scene == "settings-bottom" {
        window.dispatch_event(slint::platform::WindowEvent::PointerScrolled {
            position: slint::LogicalPosition::new(width as f32 / 2., height as f32 / 2.),
            delta_x: 0.,
            delta_y: -1200.,
        });
        std::thread::sleep(std::time::Duration::from_millis(250));
        slint::platform::update_timers_and_animations();
    }
    if scene == "emoji-picker" && !app.get_emoji_open() {
        return Err("Requested emoji picker did not remain open for the actual screenshot".into());
    }
    let pixels = window.take_snapshot()?;
    let mut encoder = png::Encoder::new(
        BufWriter::new(File::create(path)?),
        pixels.width(),
        pixels.height(),
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()?
        .write_image_data(pixels.as_bytes())?;
    app.hide()?;
    drop(writer);
    println!(
        "Rendered actual Slint scene {scene}: {width}x{height} logical, scale={scale}, offscreen software backend"
    );
    Ok(())
}

pub fn verify() -> Result<(), Box<dyn std::error::Error>> {
    use orbitchat::preferences::{Preferences, ThemeChoice};
    use slint::platform::{Key, WindowEvent};
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(OffscreenPlatform(window.clone())))?;
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("preferences.json");
    let app = OrbitChat::new()?;
    let writer = crate::settings::bind_with_path(&app, path.clone())?;
    seed(&app);
    app.show()?;
    window.set_size(slint::PhysicalSize::new(1280, 800));
    let key = |text: SharedString| {
        window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        window.dispatch_event(WindowEvent::KeyReleased { text });
    };
    app.invoke_focus_composer();
    key("z".into());
    assert_eq!(
        app.get_draft().as_str(),
        "z",
        "first character must reach the actual composer"
    );
    app.invoke_action("settings".into());
    assert!(
        app.get_settings_open(),
        "Preferences must open the full settings page"
    );
    assert!(
        app.get_dialog_title().is_empty(),
        "Preferences must not open the old action modal"
    );
    key("k".into());
    assert_eq!(
        app.get_draft().as_str(),
        "z",
        "modal focus must not leak typing to the composer"
    );
    app.invoke_dialog_action("Light".into());
    assert!(app.global::<Theme>().get_light());
    app.invoke_dialog_action("Navy".into());
    assert!(!app.global::<Theme>().get_light());
    assert!(app.global::<Theme>().get_navy());
    app.invoke_dialog_action("Dark".into());
    assert!(!app.global::<Theme>().get_navy());
    app.invoke_dialog_action("Toggle 24-hour clock".into());
    key(Key::Escape.into());
    assert!(
        !app.get_settings_open() && app.get_dialog_title().is_empty(),
        "Escape closes the actual settings page"
    );
    key("q".into());
    assert_eq!(
        app.get_draft().as_str(),
        "zq",
        "focus and draft survive modal close"
    );
    let sent = Rc::new(std::cell::Cell::new(0));
    let observed = sent.clone();
    app.on_send(move |_| observed.set(observed.get() + 1));
    key("\n".into());
    assert_eq!(sent.get(), 1, "Enter emits one send callback");
    app.set_busy(true);
    key("\n".into());
    assert_eq!(sent.get(), 1, "busy state blocks repeated sends");
    app.hide()?;
    drop(writer);
    let restored = Preferences::load(&path)?;
    assert_eq!(restored.theme, ThemeChoice::Dark);
    assert!(!restored.clock_24h);
    let writer = crate::settings::bind_with_path(&app, path.clone())?;
    app.invoke_preference_value("input-volume".into(), "0.35".into());
    app.invoke_preference_value("output-volume".into(), "0.6".into());
    app.invoke_preference_value("camera-quality".into(), "1080p".into());
    app.invoke_preference_value("screen-quality".into(), "720p".into());
    app.invoke_preference_value("video-codec".into(), "av1".into());
    app.invoke_preference_value("screen-video-bitrate".into(), "8000".into());
    app.invoke_preference_value("audio-bitrate".into(), "192".into());
    app.invoke_preference_value("noise-suppression".into(), "false".into());
    assert!(!app.get_noise_suppression());
    app.invoke_preference_value("noise-suppression".into(), "unsupported".into());
    assert!(
        !app.get_noise_suppression(),
        "Invalid noise mode must preserve the last choice"
    );
    app.invoke_preference_value("receive-quality".into(), "low".into());
    app.invoke_preference_value("screen-source-preference".into(), "window".into());
    app.invoke_preference_value("input-volume".into(), "NaN".into());
    assert!(
        (app.get_input_volume() - 0.35).abs() < 0.001,
        "Invalid gain must preserve the last valid value"
    );
    drop(writer);
    let restored = Preferences::load(&path)?;
    assert!((restored.output_volume - 0.6).abs() < 0.001);
    assert_eq!(restored.camera_quality, "1080p");
    assert_eq!(restored.screen_quality, "720p");
    assert_eq!(restored.video_codec, "av1");
    assert_eq!(restored.screen_video_bitrate_kbps, 8000);
    assert_eq!(restored.audio_bitrate, 192);
    assert!(!restored.noise_suppression);
    assert_eq!(restored.receive_quality, "low");
    assert_eq!(restored.screen_source_preference, "window");
    app.set_input_devices(ModelRc::new(VecModel::from(vec![
        NavRow::default(),
        NavRow {
            id: "saved-input".into(),
            title: "Saved microphone".into(),
            ..Default::default()
        },
    ])));
    app.set_output_devices(ModelRc::new(VecModel::from(vec![
        NavRow::default(),
        NavRow {
            id: "saved-output".into(),
            title: "Saved speakers".into(),
            ..Default::default()
        },
    ])));
    let writer = crate::settings::bind_with_path(&app, path.clone())?;
    app.invoke_preference_device("input".into(), "saved-input".into());
    app.invoke_preference_device("output".into(), "saved-output".into());
    drop(writer);
    app.set_input_device_index(0);
    app.set_output_device_index(0);
    let writer = crate::settings::bind_with_path(&app, path.clone())?;
    assert_eq!(app.get_input_device(), "saved-input");
    assert_eq!(app.get_output_device(), "saved-output");
    assert_eq!(
        app.get_input_device_index(),
        1,
        "Persisted input selection must survive restart"
    );
    assert_eq!(
        app.get_output_device_index(),
        1,
        "Persisted output selection must survive restart"
    );
    drop(writer);
    app.set_error("".into());
    // Actual settings callbacks snapshot the immutable account destination.
    let a = uuid::Uuid::new_v4().to_string();
    let b = uuid::Uuid::new_v4().to_string();
    let writer = crate::settings::bind_with_path(&app, path.clone())?;
    app.invoke_preference_account(a.clone().into());
    app.invoke_preference_quiet_command("Light".into());
    app.invoke_preference_device("input".into(), "alice-mic".into());
    app.invoke_preference_command("notification-target:global".into());
    app.invoke_dialog_action("Notify for mentions".into());
    assert!(!crate::settings::notification_allowed(
        &app, None, None, false
    ));
    assert!(crate::settings::notification_allowed(
        &app, None, None, true
    ));

    app.invoke_preference_account(b.clone().into());
    assert!(
        !app.global::<Theme>().get_light(),
        "Bob must not inherit Alice's theme"
    );
    assert!(
        app.get_input_device().is_empty(),
        "Bob must not inherit Alice's device"
    );
    assert!(
        crate::settings::notification_allowed(&app, None, None, false),
        "Bob must not inherit Alice notification mode"
    );
    app.invoke_preference_quiet_command("Navy".into());
    app.invoke_preference_account(a.clone().into());
    assert!(app.global::<Theme>().get_light());
    assert_eq!(app.get_input_device(), "alice-mic");
    assert!(
        !crate::settings::notification_allowed(&app, None, None, false),
        "Account rule must restore"
    );
    app.invoke_preference_account("".into());
    assert_eq!(
        app.get_input_device(),
        "saved-input",
        "Logout restores the signed-out profile's saved device"
    );
    drop(writer);
    let writer = crate::settings::bind_with_path(&app, path.clone())?;
    app.invoke_preference_account(a.clone().into());
    assert!(app.global::<Theme>().get_light());
    assert_eq!(app.get_input_device(), "alice-mic");
    assert!(
        !crate::settings::notification_allowed(&app, None, None, false),
        "Account rule must restore"
    );
    app.invoke_preference_account(b.into());
    assert!(app.global::<Theme>().get_navy());
    assert!(app.get_input_device().is_empty());
    drop(writer);
    verify_chat_media_controls(&app, &window)?;
    println!(
        "PASS: real Slint composer focus, first key, modal isolation, Escape, draft restoration, Enter send, busy guard, themes, preference writer shutdown/restart, image zoom and guarded native file drop"
    );
    Ok(())
}

/// Actual keyboard events against the compiled view; no network or OS devices.
pub fn verify_ux() -> Result<(), Box<dyn std::error::Error>> {
    use slint::platform::{Key, WindowEvent};
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(OffscreenPlatform(window.clone())))?;
    let app = OrbitChat::new()?;
    let directory = tempfile::tempdir()?;
    let _writer = crate::settings::bind_with_path(&app, directory.path().join("prefs.json"))?;
    seed(&app);
    app.show()?;
    window.set_size(slint::PhysicalSize::new(800, 600));
    let key = |text: SharedString| {
        window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        window.dispatch_event(WindowEvent::KeyReleased { text });
    };
    let mut failures = Vec::new();
    app.set_draft("saved draft".into());
    app.invoke_focus_composer();
    app.invoke_action("settings".into());
    let _ = window.take_snapshot()?;
    for _ in 0..80 {
        key(Key::Tab.into());
        key("q".into());
    }
    if app.get_draft() != "saved draft" {
        failures.push("modal Tab traversal leaked typing into the background composer");
    }
    key(Key::Escape.into());
    if app.get_settings_open() || !app.get_dialog_title().is_empty() {
        failures.push("Escape must close settings after repeated Tab traversal");
    }
    app.invoke_close_dialog();
    app.set_draft("saved draft".into());
    let weak = app.as_weak();
    app.on_media_action(move |action, _, _| {
        if action == "close-player"
            && let Some(app) = weak.upgrade()
        {
            app.set_media_open(false);
            app.invoke_focus_composer();
        }
    });
    app.set_media_open(true);
    let _ = window.take_snapshot()?;
    key("x".into());
    if app.get_draft() != "saved draft" {
        failures.push("media overlay leaked typing into the background composer");
    }
    key(Key::Escape.into());
    if app.get_media_open() {
        failures.push("Escape did not invoke the media close action");
    }
    app.set_media_open(false);
    app.set_draft("saved draft".into());
    app.invoke_focus_composer();
    // No action below may open services or a real account. Only view callbacks.
    app.on_action(|_| {});
    let selected = Rc::new(std::cell::Cell::new(0));
    let observed = selected.clone();
    app.on_select_scope(move |_| observed.set(observed.get() + 1));
    for _ in 0..80 {
        key(Key::Tab.into());
        slint::platform::update_timers_and_animations();
        let pixels = window.take_snapshot()?;
        // Tab through the real controls without activating unrelated popups.
        // Enter on the emoji button returns focus to the composer and prevents
        // this traversal from ever reaching the seeded conversation rows.
        let row_focus_pixels = (112..225)
            .flat_map(|y| (76..291).map(move |x| (x, y)))
            .filter(|(x, y)| {
                let pixel = pixels.as_slice()[(y * pixels.width() + x) as usize];
                pixel.r.abs_diff(131) < 3 && pixel.g.abs_diff(239) < 3 && pixel.b.abs_diff(207) < 3
            })
            .count();
        if row_focus_pixels > 20 {
            key("\n".into());
            break;
        }
    }
    if selected.get() == 0 {
        failures.push("conversation rows cannot be selected with Tab and Enter");
    }
    app.set_draft("ab".into());
    app.invoke_focus_composer();
    key(Key::End.into());
    key(Key::LeftArrow.into());
    app.invoke_open_emoji();
    let _ = window.take_snapshot()?;
    if !app.get_emoji_open() {
        failures.push("emoji picker did not open");
    }
    // The picker focuses its search field; Enter inserts the first match.
    key("sparkles".into());
    key("\n".into());
    slint::platform::update_timers_and_animations();
    if app.get_draft() != "a✨b" || app.get_emoji_open() {
        failures.push("keyboard emoji selection did not insert at the native caret and close");
    }
    let draft = app.get_draft();
    app.invoke_open_emoji();
    let _ = window.take_snapshot()?;
    key(Key::Escape.into());
    if app.get_emoji_open() || app.get_draft() != draft {
        failures.push("emoji Escape must close without changing the draft");
    }
    app.invoke_open_emoji();
    let _ = window.take_snapshot()?;
    window.dispatch_event(WindowEvent::PointerPressed {
        position: slint::LogicalPosition::new(1., 1.),
        button: slint::platform::PointerEventButton::Left,
    });
    window.dispatch_event(WindowEvent::PointerReleased {
        position: slint::LogicalPosition::new(1., 1.),
        button: slint::platform::PointerEventButton::Left,
    });
    if app.get_emoji_open() {
        failures.push("outside click did not close the emoji picker");
    }
    app.invoke_close_emoji();
    let original_scope = app.get_scope_id();
    app.invoke_open_emoji();
    app.invoke_pick_emoji("✨".into());
    app.set_scope_id("other-scope".into());
    slint::platform::update_timers_and_animations();
    if app.get_draft() != draft {
        failures.push("deferred emoji crossed a conversation change");
    }
    app.set_scope_id(original_scope);
    app.invoke_close_emoji();
    let session = app.get_session_key();
    app.invoke_open_emoji();
    app.invoke_pick_emoji("✨".into());
    app.set_session_key("another-account:2".into());
    slint::platform::update_timers_and_animations();
    if app.get_draft() != draft {
        failures.push("deferred emoji crossed an account/session change");
    }
    app.set_session_key(session);
    let sends = Rc::new(std::cell::Cell::new(0));
    let observed = sends.clone();
    app.on_send(move |_| observed.set(observed.get() + 1));
    app.invoke_open_emoji();
    app.invoke_pick_emoji("\n".into());
    slint::platform::update_timers_and_animations();
    if sends.get() != 0 || app.get_draft() != draft {
        failures.push("unlisted emoji/control input reached the editor");
    }
    app.invoke_close_emoji();
    let full_draft: SharedString = "x".repeat(4000).into();
    app.set_draft(full_draft.clone());
    app.invoke_open_emoji();
    app.invoke_pick_emoji("✨".into());
    slint::platform::update_timers_and_animations();
    if app.get_draft() != full_draft {
        failures.push("emoji insertion truncated an existing full draft");
    }
    app.set_draft(draft);
    app.set_error("".into());
    crate::ux_scenes::apply(&app, "avatars");
    let pixels = window.take_snapshot()?;
    if let Err(error) = crate::ux_pixels::round_avatars(&pixels) {
        eprintln!("PIXELS: {error}");
        failures.push("actual portrait/landscape/square avatar pixels are not circular");
    }
    for scale in [1.0_f32, 1.5, 2.0] {
        for (width, height) in [(800, 600), (1280, 800), (1920, 1080)] {
            window.dispatch_event(WindowEvent::ScaleFactorChanged {
                scale_factor: scale,
            });
            window.set_size(slint::PhysicalSize::new(
                (width as f32 * scale) as u32,
                (height as f32 * scale) as u32,
            ));
            app.invoke_close_dialog();
            app.invoke_close_emoji();
            app.set_draft("".into());
            app.invoke_focus_composer();
            key("Żółw 日本語".into());
            key(Key::Backspace.into());
            if app.get_draft() != "Żółw 日本" {
                failures.push("scaled native editor lost Unicode input or deletion");
            }
            app.invoke_preference_open();
            key("q".into());
            key(Key::Escape.into());
            key("!".into());
            if app.get_draft() != "Żółw 日本!" || !app.get_dialog_title().is_empty() {
                failures.push("scale change broke modal isolation or composer focus restoration");
            }
            let pixels = window.take_snapshot()?;
            if pixels.width() != (width as f32 * scale) as u32
                || pixels.height() != (height as f32 * scale) as u32
            {
                failures
                    .push("scale factor did not produce the actual requested physical viewport");
            }
        }
    }
    #[cfg(feature = "desktop")]
    {
        app.invoke_preference_command("Toggle close to tray".into());
        if !app.get_close_to_tray() {
            failures.push("close-to-tray preference is not wired");
        }
        app.invoke_preference_command("Toggle desktop notifications".into());
        if !app.get_desktop_notifications() {
            failures.push("desktop notification preference is not wired");
        }
        app.invoke_preference_quiet_command("Toggle do not disturb".into());
        if !app.get_do_not_disturb() {
            failures.push("quiet tray DND action is not wired");
        }
        app.invoke_close_dialog();
        let notices = Rc::new(std::cell::Cell::new(0));
        let observed = notices.clone();
        app.on_media_action(move |action, _, _| {
            if action == "notify" {
                observed.set(observed.get() + 1);
            }
        });
        app.set_authenticated(true);
        app.set_notification_sound(true);
        app.set_do_not_disturb(false);
        crate::presentation::notify(&app, 7, 7);
        app.set_notification_sound(false);
        crate::presentation::notify(&app, 7, 7);
        app.set_notification_sound(true);
        app.set_do_not_disturb(true);
        crate::presentation::notify(&app, 7, 7);
        app.set_do_not_disturb(false);
        crate::presentation::notify(&app, 6, 7);
        app.set_authenticated(false);
        crate::presentation::notify(&app, 7, 7);
        if notices.get() != 1 {
            failures.push("mute/DND/epoch/logout gates did not suppress the actual sound action");
        }
    }
    app.hide()?;
    for failure in &failures {
        eprintln!("FAIL: {failure}");
    }
    if !failures.is_empty() {
        return Err(format!("{} actual Slint UX regressions", failures.len()).into());
    }
    println!(
        "PASS: modal/media isolation, keyboard navigation, native-caret emoji, Escape/outside close, context/limit guards, circular avatar pixels, Unicode/focus at 100/150/200% DPI and mute/DND/epoch/logout gates"
    );
    Ok(())
}

pub fn verify_fonts() -> Result<(), Box<dyn std::error::Error>> {
    use sha2::{Digest, Sha256};
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(OffscreenPlatform(window.clone())))?;
    let probe = crate::GlyphProbe::new()?;
    probe.show()?;
    window.set_size(slint::PhysicalSize::new(128, 80));
    probe.set_glyph("\u{10ffff}".into());
    let missing = window.take_snapshot()?;
    let missing_hash = Sha256::digest(missing.as_bytes());
    let mut failures = Vec::new();
    let mut hashes = std::collections::BTreeSet::new();
    let glyphs = ["A", "2", "😀", "🐧", "🎉", "❤️", "👍🏽", "日", "本", "語"]
        .into_iter()
        .chain(crate::editor::EMOJI.iter().map(|(glyph, _)| *glyph))
        .collect::<std::collections::BTreeSet<_>>();
    for glyph in &glyphs {
        probe.set_glyph((*glyph).into());
        let pixels = window.take_snapshot()?;
        let ink = pixels
            .as_bytes()
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[0] > 32 || p[1] > 32 || p[2] > 32)
            .count();
        let hash = Sha256::digest(pixels.as_bytes());
        if ink < 30 || hash == missing_hash {
            failures.push(*glyph);
        }
        hashes.insert(hash.to_vec());
        println!(
            "{}",
            serde_json::json!({"glyph":glyph,"actual_ink_pixels":ink,"missing_glyph_match":hash==missing_hash})
        );
    }
    // A monochrome skin-tone variant may intentionally share an outline.
    if hashes.len() + 1 < glyphs.len() {
        failures.push("repeated placeholder glyphs");
    }
    probe.hide()?;
    if !failures.is_empty() {
        return Err(
            format!("Missing or substituted actual Slint emoji glyphs: {failures:?}").into(),
        );
    }
    println!("PASS: actual Slint Latin, digits, emoji, skin-tone and CJK glyph pixels");
    Ok(())
}

pub fn seed(app: &OrbitChat) {
    app.set_authenticated(true);
    app.set_session_key("fixture-user:1".into());
    app.set_username("Synthetic test account".into());
    app.set_user_initials("ST".into());
    app.set_scope_id("fixture-conversation".into());
    app.set_conversation_title("Design discussion".into());
    app.set_connection("connected".into());
    app.set_can_send(true);
    app.set_can_submit(true);
    let row = |id: &str, title: &str, initials: &str| NavRow {
        id: id.into(),
        title: title.into(),
        initials: initials.into(),
        ..Default::default()
    };
    app.set_servers(ModelRc::new(VecModel::from(vec![row(
        "s",
        "Orbit community",
        "OC",
    )])));
    app.set_navigation(ModelRc::new(VecModel::from(vec![
        row("fixture-conversation", "Design discussion", "DD"),
        row("other", "Development", "DV"),
    ])));
    app.set_members(ModelRc::new(VecModel::from(vec![
        row("test-a", "Ada", "AD"),
        row("test-b", "Lin", "LN"),
    ])));
    app.set_messages(ModelRc::new(VecModel::from(vec![
        MessageRow { id: "fixture-1".into(), author: "Ada".into(), initials: "AD".into(), time: "20:36".into(), content: "A neutral dark workspace, with readable panels and clear controls.".into(), ..Default::default() },
        MessageRow { id: "fixture-2".into(), author: "Lin".into(), initials: "LN".into(), time: "20:37".into(), content: "This fixture is rendered by the supplied Slint UI. No network or physical devices are used.".into(), ..Default::default() },
    ])));
}

#[cfg(feature = "desktop")]
pub fn verify_ptt() -> Result<(), Box<dyn std::error::Error>> {
    use slint::platform::{Key, WindowEvent};
    let window = test_window()?;
    let app = OrbitChat::new()?;
    let directory = tempfile::tempdir()?;
    let _settings = crate::settings::bind_with_path(&app, directory.path().join("prefs.json"))?;
    crate::ptt_ui::bind(&app);
    seed(&app);
    app.show()?;
    window.set_size(slint::PhysicalSize::new(1280, 800));
    crate::ptt_ui::window_event(
        &app,
        &slint::winit_030::winit::event::WindowEvent::Focused(true),
    );
    app.set_call_status("connected".into());
    app.invoke_preference_quiet_command("Toggle push to talk".into());
    assert!(
        app.get_ptt_enabled(),
        "PTT fixture must use the persisted preference"
    );
    app.set_draft("".into());
    app.invoke_focus_composer();
    let key = |text: SharedString, pressed: bool| {
        window.dispatch_event(if pressed {
            WindowEvent::KeyPressed { text }
        } else {
            WindowEvent::KeyReleased { text }
        });
    };
    key("v".into(), true);
    key("v".into(), false);
    assert_eq!(app.get_draft(), "v");
    assert!(!app.get_ptt_held(), "Typing must not transmit");
    key(Key::Tab.into(), true);
    key(Key::Tab.into(), false);
    let _ = window.take_snapshot()?;
    assert!(!app.get_composer_editing());
    key("b".into(), true);
    assert!(!app.get_ptt_held());
    key("b".into(), false);
    key("v".into(), true);
    assert!(app.get_ptt_held());
    key("v".into(), true);
    assert!(app.get_ptt_held());
    key("v".into(), false);
    assert!(!app.get_ptt_held());
    key("v".into(), true);
    app.invoke_open_emoji();
    assert!(
        !app.get_ptt_held(),
        "Opening emoji while held must close transmit immediately"
    );
    app.invoke_close_emoji();
    app.set_composer_editing(false);
    key("v".into(), true);
    crate::ptt_ui::window_event(
        &app,
        &slint::winit_030::winit::event::WindowEvent::Focused(false),
    );
    assert!(!app.get_ptt_held());
    key("v".into(), true);
    assert!(!app.get_ptt_held(), "Unfocused window must not transmit");
    crate::ptt_ui::window_event(
        &app,
        &slint::winit_030::winit::event::WindowEvent::Focused(true),
    );
    key("v".into(), true);
    app.invoke_preference_open();
    assert!(!app.get_ptt_held());
    key("v".into(), true);
    assert!(!app.get_ptt_held());
    app.invoke_close_dialog();
    assert!(
        !app.get_settings_open(),
        "PTT resumes only after settings closes"
    );
    assert!(
        app.get_ptt_enabled(),
        "Settings close must preserve saved PTT mode"
    );
    app.set_composer_editing(false);
    // Exercise the same physical-code adapter used by native Winit, including
    // modified digits whose logical text is '$' on common layouts.
    use slint::winit_030::winit::keyboard::{KeyCode, ModifiersState};
    for (code, name, mods) in [
        (KeyCode::Space, "space", ModifiersState::empty()),
        (KeyCode::F1, "f1", ModifiersState::empty()),
        (KeyCode::F12, "f12", ModifiersState::empty()),
        (
            KeyCode::Digit4,
            "4",
            ModifiersState::CONTROL | ModifiersState::SHIFT,
        ),
    ] {
        app.set_ptt_key_name(name.into());
        app.set_ptt_control(mods.control_key());
        app.set_ptt_shift(mods.shift_key());
        assert!(crate::ptt_ui::physical_key(&app, code, true, false, mods));
        assert!(app.get_ptt_held());
        crate::ptt_ui::window_event(
            &app,
            &slint::winit_030::winit::event::WindowEvent::Focused(false),
        );
        crate::ptt_ui::window_event(
            &app,
            &slint::winit_030::winit::event::WindowEvent::Focused(true),
        );
        crate::ptt_ui::physical_key(&app, code, true, true, mods);
        assert!(!app.get_ptt_held(), "repeat reopened after blur/refocus");
        crate::ptt_ui::physical_key_event(&app, code, true, false, true, mods);
        assert!(
            !app.get_ptt_held(),
            "synthetic focus press reopened transmission"
        );
        crate::ptt_ui::physical_key(&app, code, true, false, mods);
        crate::ptt_ui::physical_key(&app, code, false, false, ModifiersState::empty());
        assert!(
            !app.get_ptt_held(),
            "modified physical key release stayed open"
        );
    }
    app.set_ptt_key_name("v".into());
    app.set_ptt_control(false);
    app.set_ptt_shift(false);
    assert!(app.invoke_ptt_key("v".into(), true, false, false, false, false));
    app.set_call_status("idle".into());
    let _ = window.take_snapshot()?;
    assert!(!app.get_ptt_held());
    app.set_call_status("connected".into());
    app.set_composer_editing(false);
    app.invoke_ptt_key("v".into(), true, false, false, false, false);
    app.set_authenticated(false);
    let _ = window.take_snapshot()?;
    assert!(!app.get_ptt_held());
    println!(
        "PASS: actual Slint focused PTT shortcut/typing/repeat/release, native blur adapter, modal/call-end/logout cleanup; no physical devices"
    );
    Ok(())
}

fn verify_chat_media_controls(
    app: &OrbitChat,
    window: &Rc<MinimalSoftwareWindow>,
) -> Result<(), Box<dyn std::error::Error>> {
    use slint::platform::WindowEvent;
    app.set_settings_open(false);
    app.set_dialog_title("".into());
    app.set_media_inline(false);
    app.set_media_kind("image".into());
    app.set_media_open(true);
    let mut pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(80, 40);
    for (index, pixel) in pixels.make_mut_slice().iter_mut().enumerate() {
        *pixel = if index % 80 < 40 {
            slint::Rgba8Pixel::new(230, 40, 50, 255)
        } else {
            slint::Rgba8Pixel::new(40, 100, 230, 255)
        };
    }
    app.set_media_image(slint::Image::from_rgba8(pixels));
    app.set_image_zoom(1.0);
    slint::platform::update_timers_and_animations();
    let _ = window.take_snapshot()?;
    window.dispatch_event(WindowEvent::PointerScrolled {
        position: slint::LogicalPosition::new(640., 320.),
        delta_x: 0.,
        delta_y: 120.,
    });
    slint::platform::update_timers_and_animations();
    let _ = window.take_snapshot()?;
    assert!(
        app.get_image_zoom() > 1.0 && app.get_image_zoom() <= 8.0,
        "Real image scroll did not zoom the preview"
    );
    app.set_media_open(false);
    app.set_media_inline(false);
    #[cfg(feature = "desktop")]
    {
        use slint::winit_030::winit::event::WindowEvent as NativeEvent;
        let dropped = Rc::new(std::cell::Cell::new(0));
        let observed = dropped.clone();
        app.on_dropped_file(move |_| observed.set(observed.get() + 1));
        let event = NativeEvent::DroppedFile(std::path::PathBuf::from("synthetic-file.txt"));
        app.set_authenticated(false);
        crate::ptt_ui::window_event(app, &event);
        assert_eq!(dropped.get(), 0);
        app.set_authenticated(true);
        app.set_scope_id(uuid::Uuid::from_u128(41).to_string().into());
        crate::ptt_ui::window_event(app, &event);
        assert_eq!(dropped.get(), 1);
        app.set_dialog_title("Synthetic blocking dialog".into());
        crate::ptt_ui::window_event(app, &event);
        assert_eq!(dropped.get(), 1);
        app.set_dialog_title("".into());
    }
    Ok(())
}
