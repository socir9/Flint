//! Incoming-call and message audio lifecycle, isolated from call/message actors.

use crate::OrbitChat;
use orbitchat::{
    media::sounds::{SoundEngine, SoundState},
    network::api::ApiClient,
};
use slint::ComponentHandle;
use std::{
    sync::{Arc, Condvar, Mutex},
    time::Duration,
};
use uuid::Uuid;

#[derive(Default)]
struct Desired {
    state: SoundState,
    revision: u64,
    notification: u64,
    closed: bool,
}
#[derive(Default)]
struct Shared {
    desired: Mutex<Desired>,
    changed: Condvar,
}

#[derive(Clone)]
pub struct SoundControl(Arc<Shared>);
impl SoundControl {
    fn update(&self, state: SoundState) {
        let mut desired = self
            .0
            .desired
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if desired.closed || desired.state == state {
            return;
        }
        desired.state = state;
        desired.revision = desired.revision.wrapping_add(1);
        self.0.changed.notify_one();
    }
    pub fn notify(&self) {
        let mut desired = self
            .0
            .desired
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if desired.closed {
            return;
        }
        desired.notification = desired.notification.wrapping_add(1);
        self.0.changed.notify_one();
    }
    pub fn update_from_ui(&self, app: &OrbitChat, api: &ApiClient) {
        let session_key = app.get_session_key().to_string();
        // Workspace owns this UUID:epoch stamp. Never re-stamp old UI state
        // after invalidation merely because a volume/device callback arrived.
        let session_epoch = session_key.split_once(':').and_then(|(user, epoch)| {
            Uuid::parse_str(user).ok()?;
            epoch.parse::<u64>().ok()
        });
        let actual_epoch = api.epoch();
        self.update(SoundState {
            incoming_call: Uuid::parse_str(app.get_incoming_call_id().as_str()).ok(),
            dismissed_call: Uuid::parse_str(app.get_ringtone_dismissed_call().as_str()).ok(),
            authenticated: app.get_authenticated() && session_epoch == Some(actual_epoch),
            session_key,
            epoch: session_epoch.unwrap_or(actual_epoch),
            notification_sound: app.get_notification_sound(),
            do_not_disturb: app.get_do_not_disturb(),
            output_device: (!app.get_output_device().is_empty())
                .then(|| app.get_output_device().to_string()),
            output_volume: app.get_output_volume(),
        });
    }
    fn close(&self) {
        let mut desired = self
            .0
            .desired
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        desired.closed = true;
        desired.revision = desired.revision.wrapping_add(1);
        self.0.changed.notify_one();
    }
}

pub struct Ringtone {
    control: SoundControl,
    task: Option<tokio::task::JoinHandle<()>>,
}
impl Ringtone {
    pub fn bind(
        app: &OrbitChat,
        api: Arc<ApiClient>,
        runtime: &tokio::runtime::Runtime,
        synthetic_output: bool,
    ) -> Self {
        let control = SoundControl(Arc::new(Shared::default()));
        control.update_from_ui(app, &api);
        let callback = control.clone();
        let weak = app.as_weak();
        let current = api.clone();
        app.on_ringtone_state_changed(move || {
            if let Some(app) = weak.upgrade() {
                callback.update_from_ui(&app, &current);
            }
        });
        let shared = control.0.clone();
        // The thread owns GStreamer and its teardown. UI callbacks only replace
        // one desired state and signal a condition variable; no unbounded queue.
        let task = runtime.spawn_blocking(move || run(shared, synthetic_output, || api.epoch()));
        Self {
            control,
            task: Some(task),
        }
    }
    pub fn control(&self) -> SoundControl {
        self.control.clone()
    }
    pub async fn shutdown(mut self) {
        self.control.close();
        if let Some(task) = self.task.take() {
            let _ = task.await;
        }
    }
}
impl Drop for Ringtone {
    fn drop(&mut self) {
        self.control.close();
    }
}

fn run(shared: Arc<Shared>, synthetic_output: bool, epoch: impl Fn() -> u64) {
    let mut engine = SoundEngine::new(synthetic_output);
    loop {
        let (state, revision, notification) = {
            let desired = shared
                .desired
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            if desired.closed {
                return;
            }
            (
                desired.state.clone(),
                desired.revision,
                desired.notification,
            )
        };
        engine.update(&state, epoch(), notification, || {
            let current = shared
                .desired
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            !current.closed && current.revision == revision && epoch() == state.epoch
        });
        let desired = shared
            .desired
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if desired.closed {
            return;
        }
        if desired.revision == revision && desired.notification == notification {
            // Signals wake cancellation immediately. The short deadline also
            // catches API epoch changes and native EOS without UI polling.
            let _ = shared
                .changed
                .wait_timeout(desired, Duration::from_millis(25));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_slint_sound_state_callback_deduplicates_and_shutdown_is_prompt() {
        const NAME: &str = "ringtone::tests::actual_slint_sound_state_callback_deduplicates_and_shutdown_is_prompt";
        if std::env::var("ORBITCHAT_RINGTONE_CHILD").as_deref() != Ok(NAME) {
            let mut command = std::process::Command::new(std::env::current_exe().unwrap());
            command
                .args(["--exact", NAME, "--nocapture"])
                .env("ORBITCHAT_RINGTONE_CHILD", NAME);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                command.creation_flags(0x08000000);
            }
            assert!(command.status().unwrap().success());
            return;
        }
        use orbitchat::network::{endpoints::Endpoints, vault::MemoryVault};
        use slint::platform::{
            Platform, WindowAdapter,
            software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        };
        use std::rc::Rc;
        struct Offscreen(Rc<MinimalSoftwareWindow>);
        impl Platform for Offscreen {
            fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
                Ok(self.0.clone())
            }
        }
        slint::platform::set_platform(Box::new(Offscreen(MinimalSoftwareWindow::new(
            RepaintBufferType::NewBuffer,
        ))))
        .unwrap();
        let app = OrbitChat::new().unwrap();
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let api = Arc::new(
            ApiClient::new(
                Endpoints::new("http://127.0.0.1:9/api/v1/", true).unwrap(),
                Arc::new(MemoryVault::default()),
            )
            .unwrap(),
        );
        app.set_authenticated(true);
        let user = Uuid::new_v4();
        app.set_session_key(format!("{user}:{}", api.epoch()).into());
        app.set_notification_sound(true);
        app.set_output_volume(0.25);
        app.set_output_device("must-not-open-a-physical-device".into());
        let call = Uuid::new_v4();
        app.set_incoming_call_id(call.to_string().into());
        let bound = Ringtone::bind(&app, api.clone(), &runtime, true);
        let control = bound.control();
        app.invoke_ringtone_state_changed();
        let revision = control.0.desired.lock().unwrap().revision;
        for _ in 0..20 {
            app.invoke_ringtone_state_changed();
        }
        {
            let desired = control.0.desired.lock().unwrap();
            assert_eq!(desired.revision, revision);
            assert_eq!(desired.state.incoming_call, Some(call));
            assert_eq!(desired.state.output_volume, 0.25);
        }
        // An unrelated UI callback after session invalidation must not re-stamp
        // the old Workspace as belonging to the newer API session.
        let prior_epoch = api.epoch();
        runtime.block_on(api.invalidate());
        app.set_output_volume(0.35);
        app.invoke_ringtone_state_changed();
        {
            let desired = control.0.desired.lock().unwrap();
            assert_eq!(desired.state.epoch, prior_epoch);
            assert!(!desired.state.authenticated);
        }
        // Accept/Decline publish this dismissal immediately, before HTTP completion.
        app.set_ringtone_dismissed_call(call.to_string().into());
        app.invoke_ringtone_state_changed();
        assert_eq!(
            control.0.desired.lock().unwrap().state.dismissed_call,
            Some(call)
        );
        app.set_do_not_disturb(true);
        app.invoke_ringtone_state_changed();
        assert!(control.0.desired.lock().unwrap().state.do_not_disturb);
        app.set_authenticated(false);
        app.invoke_ringtone_state_changed();
        assert!(!control.0.desired.lock().unwrap().state.authenticated);
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(1), bound.shutdown())
                .await
                .unwrap();
        });
        assert!(control.0.desired.lock().unwrap().closed);
        let notices = control.0.desired.lock().unwrap().notification;
        control.notify();
        assert_eq!(control.0.desired.lock().unwrap().notification, notices);
    }
}
