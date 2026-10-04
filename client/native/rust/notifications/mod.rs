//! Opt-in native notifications. OS payloads contain no private message content.
use crate::OrbitChat;
use orbitchat::{application::Command, network::api::ApiClient};
use slint::{ComponentHandle, winit_030::WinitWindowAccessor};
use std::sync::Arc;
use tokio::sync::{mpsc, watch};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "windows")]
mod windows;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Notice {
    pub epoch: u64,
    pub message: Uuid,
}
#[derive(Clone, Copy)]
pub(super) struct State {
    pub enabled: bool,
    pub epoch: u64,
}
pub(super) type Activation = Arc<dyn Fn(Notice) + Send + Sync>;
pub(super) type Reporter = Arc<dyn Fn(u64) + Send + Sync>;

pub struct Notifications {
    stop: CancellationToken,
    #[cfg(target_os = "linux")]
    task: tokio::task::JoinHandle<()>,
    #[cfg(target_os = "windows")]
    task: std::thread::JoinHandle<()>,
}
impl Notifications {
    pub fn start(
        app: &OrbitChat,
        api: Arc<ApiClient>,
        commands: mpsc::Sender<Command>,
        runtime: &tokio::runtime::Runtime,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let (sender, receiver) = mpsc::channel(32);
        let (state, changes) = watch::channel(State {
            enabled: false,
            epoch: api.epoch(),
        });
        let stop = CancellationToken::new();
        let activate = activation(app, api.clone(), commands);
        let weak = app.as_weak();
        let current = api.clone();
        let report: Reporter = Arc::new(move |epoch| {
            let api = current.clone();
            let _ = weak.upgrade_in_event_loop(move |app| {
                if api.epoch() == epoch && app.get_desktop_notifications() {
                    app.set_error("Desktop notifications are unavailable in this session.".into());
                }
            });
        });
        bind(app, api.clone(), sender, state);
        #[cfg(target_os = "linux")]
        let task = runtime.spawn(linux::run(
            api,
            receiver,
            changes,
            stop.clone(),
            activate,
            report,
        ));
        #[cfg(target_os = "windows")]
        let task = {
            let _ = runtime;
            let cancel = stop.clone();
            std::thread::Builder::new()
                .name("desktop-notifications".into())
                .spawn(move || windows::run(api, receiver, changes, cancel, activate, report))?
        };
        Ok(Self { stop, task })
    }
    pub async fn shutdown(self) {
        self.stop.cancel();
        #[cfg(target_os = "linux")]
        let _ = self.task.await;
        #[cfg(target_os = "windows")]
        let _ = tokio::task::spawn_blocking(move || self.task.join()).await;
    }
}
fn state(app: &OrbitChat, api: &ApiClient) -> State {
    State {
        enabled: app.get_authenticated()
            && app.get_desktop_notifications()
            && !app.get_do_not_disturb(),
        epoch: api.epoch(),
    }
}
fn bind(
    app: &OrbitChat,
    api: Arc<ApiClient>,
    sender: mpsc::Sender<Notice>,
    status: watch::Sender<State>,
) {
    let weak = app.as_weak();
    let current = api.clone();
    let update = status.clone();
    app.on_notifications_state_changed(move || {
        if let Some(app) = weak.upgrade() {
            update.send_replace(state(&app, &current));
        }
    });
    status.send_replace(state(app, &api));
    let weak = app.as_weak();
    app.on_desktop_notification(move |message, epoch| {
        let Some(app) = weak.upgrade() else { return };
        if message.len() > 36 || epoch.len() > 20 {
            return;
        }
        let (Ok(message), Ok(epoch)) = (message.parse::<Uuid>(), epoch.parse::<u64>()) else {
            return;
        };
        let current = state(&app, &api);
        status.send_replace(current);
        let focused = app.window().is_visible()
            && app
                .window()
                .with_winit_window(|window| window.has_focus())
                .unwrap_or(true);
        if current.enabled && current.epoch == epoch && !focused {
            let _ = sender.try_send(Notice { message, epoch });
        }
    });
}
fn activation(app: &OrbitChat, api: Arc<ApiClient>, commands: mpsc::Sender<Command>) -> Activation {
    let weak = app.as_weak();
    Arc::new(move |notice| {
        let api = api.clone();
        let commands = commands.clone();
        let _ = weak.upgrade_in_event_loop(move |app| {
            if api.epoch() != notice.epoch || !app.get_authenticated() {
                return;
            }
            app.window().set_minimized(false);
            let _ = app.show();
            app.window()
                .with_winit_window(|window| window.focus_window());
            if !app.get_dialog_title().is_empty()
                || app.get_media_open()
                || app.get_recording()
                || app.get_uploading()
                || app.get_has_attachments()
            {
                return;
            }
            app.invoke_scroll_to_bottom();
            let _ = commands.try_send(Command::RevealMessage {
                message: notice.message,
                epoch: notice.epoch,
            });
        });
    })
}

pub fn verify() -> Result<(), Box<dyn std::error::Error>> {
    use orbitchat::network::{endpoints::Endpoints, vault::MemoryVault};
    let (window, events) = crate::headless::test_window_with_queue()?;
    let app = OrbitChat::new()?;
    let directory = tempfile::tempdir()?;
    let writer = crate::settings::bind_with_path(&app, directory.path().join("prefs.json"))?;
    crate::headless::seed(&app);
    app.show()?;
    window.set_size(slint::PhysicalSize::new(800, 600));
    let runtime = tokio::runtime::Runtime::new()?;
    let api = Arc::new(ApiClient::new(
        Endpoints::new("http://127.0.0.1:9/api/v1/", true)?,
        Arc::new(MemoryVault::default()),
    )?);
    let (tx, mut rx) = mpsc::channel(16);
    let (state, _) = watch::channel(State {
        enabled: false,
        epoch: 0,
    });
    bind(&app, api.clone(), tx, state);
    let id = Uuid::from_u128(42);
    let request =
        || app.invoke_desktop_notification(id.to_string().into(), api.epoch().to_string().into());
    app.hide()?;
    request();
    assert!(rx.try_recv().is_err(), "notifications must be opt-in");
    app.invoke_preference_command("Toggle desktop notifications".into());
    app.invoke_close_dialog();
    app.show()?;
    request();
    assert!(rx.try_recv().is_err(), "foreground notice escaped the gate");
    app.hide()?;
    request();
    let notice = rx.try_recv()?;
    assert!(notice.message == id && notice.epoch == 0);
    app.set_do_not_disturb(true);
    request();
    assert!(rx.try_recv().is_err());
    app.set_do_not_disturb(false);
    app.set_authenticated(false);
    request();
    assert!(rx.try_recv().is_err());
    app.set_authenticated(true);
    app.invoke_desktop_notification("bad-id".into(), "0".into());
    assert!(rx.try_recv().is_err());
    runtime.block_on(api.invalidate());
    app.invoke_desktop_notification(id.to_string().into(), "0".into());
    assert!(rx.try_recv().is_err());
    let (commands, mut received) = mpsc::channel(4);
    let activate = activation(&app, api.clone(), commands);
    let pump = || {
        while let Ok(event) = events.try_recv() {
            event();
        }
        slint::platform::update_timers_and_animations();
    };
    activate(notice);
    pump();
    assert!(!app.window().is_visible());
    assert!(received.try_recv().is_err());
    app.set_dialog_title("Unsent profile edit".into());
    let notice = Notice {
        epoch: api.epoch(),
        message: id,
    };
    activate(notice);
    pump();
    assert!(app.window().is_visible());
    assert_eq!(app.get_dialog_title(), "Unsent profile edit");
    assert!(received.try_recv().is_err());
    app.invoke_close_dialog();
    app.hide()?;
    activate(notice);
    pump();
    assert!(app.window().is_visible());
    assert!(
        matches!(received.try_recv()?,Command::RevealMessage{message,epoch}if message==id && epoch==api.epoch())
    );
    app.hide()?;
    drop(writer);
    assert!(
        orbitchat::preferences::Preferences::load(&directory.path().join("prefs.json"))?
            .desktop_notifications
    );
    println!(
        "PASS: actual Slint notification opt-in/foreground/DND/logout/epoch gates, persisted setting, stale activation rejection and modal-safe typed message activation; no host notification backend started"
    );
    Ok(())
}
#[cfg(target_os = "linux")]
pub fn verify_system() -> Result<(), Box<dyn std::error::Error>> {
    linux::verify_system()
}
