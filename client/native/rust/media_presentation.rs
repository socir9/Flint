use crate::OrbitChat;
use orbitchat::{
    application::{Command, Dialog},
    media::{
        Frame,
        pipeline::{MicTest, Playback, RecordedFile, Recording},
        rtc::Call,
        video::Publisher,
    },
    network::{
        api::{ApiClient, UploadAttempt, UploadFile},
        models::Scope,
    },
};
use slint::{ComponentHandle, Model};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use tokio::sync::{mpsc, watch};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

#[cfg(test)]
#[path = "media_session_tests.rs"]
mod media_session_tests;

#[path = "media_transfers.rs"]
mod transfers;

#[derive(Debug)]
enum MediaCommand {
    Action(String, String, String, u64, Option<Uuid>, IntentStamp),
    Shutdown,
}
#[derive(Clone, Copy, Debug, Default)]
struct IntentStamp {
    call: u64,
    upload: u64,
}
#[derive(Clone)]
struct PreferenceUpdate {
    value: orbitchat::preferences::Preferences,
    epoch: u64,
}
#[derive(Clone)]
struct MicrophoneRequest {
    muted: bool,
    revision: u64,
    epoch: u64,
    call_intent: u64,
}
#[derive(Clone)]
struct MicTestRequest {
    generation: u64,
    epoch: u64,
    start: bool,
    cancel: CancellationToken,
}
#[derive(Clone)]
struct MicTestControl {
    sender: watch::Sender<MicTestRequest>,
    generation: Arc<AtomicU64>,
}
impl MicTestControl {
    fn new(epoch: u64) -> (Self, watch::Receiver<MicTestRequest>) {
        let (sender, receiver) = watch::channel(MicTestRequest {
            generation: 0,
            epoch,
            start: false,
            cancel: CancellationToken::new(),
        });
        (
            Self {
                sender,
                generation: Arc::new(AtomicU64::new(0)),
            },
            receiver,
        )
    }
    fn request(&self, start: bool, epoch: u64) {
        self.sender.send_if_modified(|previous| {
            if !start && !previous.start && previous.epoch == epoch {
                previous.cancel.cancel();
                return false;
            }
            previous.cancel.cancel();
            let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
            *previous = MicTestRequest {
                generation,
                epoch,
                start,
                cancel: CancellationToken::new(),
            };
            if !start {
                previous.cancel.cancel();
            }
            true
        });
    }
    fn current(&self) -> MicTestRequest {
        self.sender.borrow().clone()
    }
}
async fn watch_changed<T>(
    receiver: &mut Option<watch::Receiver<T>>,
) -> Result<(), watch::error::RecvError> {
    match receiver {
        Some(receiver) => receiver.changed().await,
        None => std::future::pending().await,
    }
}
pub struct MediaPresentation {
    sender: mpsc::Sender<MediaCommand>,
    task: tokio::task::JoinHandle<()>,
    stop: CancellationToken,
    images: tokio::task::JoinHandle<()>,
    mic_control: MicTestControl,
    ringtone: crate::ringtone::Ringtone,
    transmit_track: Arc<Mutex<Option<livekit::track::LocalAudioTrack>>>,
    transmission_gate: Arc<orbitchat::media::audio::TransmissionGate>,
}
#[derive(Default)]
struct Session {
    leave_requests: Option<watch::Receiver<Option<(u64, u64)>>>,
    call_intent_generation: Arc<AtomicU64>,
    upload_intent_generation: Arc<AtomicU64>,
    upload_job: Option<transfers::Job<()>>,
    pending_uploads: std::collections::VecDeque<SelectedUpload>,
    preview_job: Option<transfers::Job<transfers::PreparedPreview>>,
    download_job: Option<transfers::Job<transfers::DownloadOutcome>>,
    download_generation: Arc<AtomicU64>,
    upload_cancel: Arc<Mutex<CancellationToken>>,
    preview_cancel: Arc<Mutex<CancellationToken>>,
    download_cancel: Arc<Mutex<CancellationToken>>,
    assets: Option<crate::media_assets::MediaAssets>,
    synthetic_output: bool,
    sound_control: Option<crate::ringtone::SoundControl>,
    account_epoch: u64,
    call: Option<Call>,
    join_attempt: Option<Uuid>,
    joining: Arc<AtomicBool>,
    camera: Option<Publisher>,
    screen: Option<Publisher>,
    player: Option<Playback>,
    player_error: Option<String>,
    playback_volume: Option<f64>,
    recording: Option<Recording>,
    file: Option<tempfile::TempPath>,
    muted: bool,
    ptt_enabled: bool,
    ptt_held: bool,
    transmit_state: Option<tokio::sync::watch::Receiver<(bool, bool)>>,
    transmit_track: Arc<Mutex<Option<livekit::track::LocalAudioTrack>>>,
    resource: Option<(Uuid, String)>,
    sources: Vec<String>,
    preferences: orbitchat::preferences::Preferences,
    preference_updates: Option<watch::Receiver<PreferenceUpdate>>,
    microphone_updates: Option<watch::Receiver<MicrophoneRequest>>,
    microphone_revision: Arc<AtomicU64>,
    microphone_decided_revision: u64,
    transmission_gate: Arc<orbitchat::media::audio::TransmissionGate>,
    established_call_intent: u64,
    call_session_cancel: CancellationToken,
    mic_updates: Option<watch::Receiver<MicTestRequest>>,
    mic_control: Option<MicTestControl>,
    mic_generation: u64,
    call_generation: Arc<AtomicU64>,
    camera_generation: Arc<AtomicU64>,
    screen_generation: Arc<AtomicU64>,
    player_generation: Arc<AtomicU64>,
    transport_revision: Arc<AtomicU64>,
    transport_applied: u64,
    record_file: Option<tempfile::TempPath>,
    finalized: Option<RecordedFile>,
    record_scope: Option<Scope>,
    retry: Option<SelectedUpload>,
    mic_test: Option<MicTest>,
}
impl Session {
    fn apply_microphone_request(&mut self, request: &MicrophoneRequest) -> Result<bool, String> {
        let previous = self.muted;
        match self.reassert_audio_gate(request.muted) {
            Ok(effective) => {
                self.muted = request.muted;
                self.microphone_decided_revision =
                    self.microphone_decided_revision.max(request.revision);
                Ok(effective)
            }
            Err(error) => {
                self.microphone_decided_revision =
                    self.microphone_decided_revision.max(request.revision);
                self.muted = previous;
                if self.reassert_audio_gate(previous).is_err() {
                    self.muted = true;
                    self.transmission_gate.close();
                }
                Err(error)
            }
        }
    }
    fn latest_audio_gate(&self, fallback: bool) -> bool {
        if self.call_session_cancel.is_cancelled()
            || self.established_call_intent != self.call_intent_generation.load(Ordering::SeqCst)
        {
            return true;
        }
        let manual = self
            .microphone_updates
            .as_ref()
            .map(|rx| rx.borrow().clone())
            .filter(|request| {
                request.epoch == self.account_epoch
                    && request.call_intent == self.established_call_intent
                    && request.revision > self.microphone_decided_revision
            })
            .map(|request| request.muted)
            .unwrap_or(fallback);
        let (enabled, held) = self
            .transmit_state
            .as_ref()
            .map(|rx| *rx.borrow())
            .unwrap_or((self.ptt_enabled, self.ptt_held));
        manual || (enabled && !held)
    }
    fn reassert_audio_gate(&self, manual_mute: bool) -> Result<bool, String> {
        // Share the immediate key-release lock, and read the latest watch value.
        // A slow device switch must not reopen a gate using an earlier held key.
        let track = self
            .transmit_track
            .lock()
            .map_err(|_| "Microphone gate unavailable")?;
        let muted = self.latest_audio_gate(manual_mute);
        if let Some(call) = &self.call {
            call.mute(muted)?;
        } else if let Some(track) = track.as_ref() {
            track.mute();
        }
        let latest = self
            .transmission_gate
            .refresh(|| self.latest_audio_gate(manual_mute));
        if latest != muted {
            self.transmission_gate.close();
            if let Some(call) = &self.call {
                call.mute(true)?;
            }
            return Ok(true);
        }
        if !latest && let Some(track) = track.as_ref() {
            track.enable();
        }
        Ok(latest)
    }
}
#[derive(Clone)]
struct SelectedUpload {
    path: std::path::PathBuf,
    mime: String,
    purpose: String,
    scope: Option<Scope>,
    epoch: u64,
    attempt: Arc<tokio::sync::Mutex<UploadAttempt>>,
}
fn microphone_meter(rms: f32) -> (f32, String) {
    if !rms.is_finite() || rms <= 0.000_001 {
        return (0., "No input signal".into());
    }
    let db = 20. * rms.min(1.).log10();
    (
        ((db + 60.) / 60.).clamp(0., 1.),
        format!("Input level: {db:.0} dBFS"),
    )
}
fn preferences_from_ui(app: &OrbitChat) -> orbitchat::preferences::Preferences {
    orbitchat::preferences::Preferences {
        input_device: (!app.get_input_device().is_empty())
            .then(|| app.get_input_device().to_string()),
        output_device: (!app.get_output_device().is_empty())
            .then(|| app.get_output_device().to_string()),
        camera_device: (!app.get_camera_device().is_empty())
            .then(|| app.get_camera_device().to_string()),
        input_volume: app.get_input_volume(),
        output_volume: app.get_output_volume(),
        notification_sound: app.get_notification_sound(),
        do_not_disturb: app.get_do_not_disturb(),
        camera_quality: app.get_camera_quality().to_string(),
        screen_quality: app.get_screen_quality().to_string(),
        screen_video_bitrate_kbps: app.get_screen_video_bitrate() as u32,
        screen_source_preference: app.get_screen_source_preference().to_string(),
        video_codec: app.get_video_codec().to_string(),
        audio_bitrate: app.get_audio_bitrate() as u32,
        noise_suppression: app.get_noise_suppression(),
        receive_quality: app.get_receive_quality().to_string(),
        ..Default::default()
    }
}
async fn refresh_settings_devices(
    _state: &Session,
    weak: &slint::Weak<OrbitChat>,
    api: &Arc<ApiClient>,
) -> Result<(), String> {
    let (inputs, outputs, cameras) = tokio::task::spawn_blocking(|| {
        use orbitchat::media::audio::list_devices;
        (
            list_devices("input"),
            list_devices("output"),
            list_devices("camera"),
        )
    })
    .await
    .map_err(|_| "Device enumeration failed")?;
    let failures = [
        ("microphone", &inputs),
        ("output", &outputs),
        ("camera", &cameras),
    ]
    .into_iter()
    .filter_map(|(kind, result)| result.is_err().then_some(kind))
    .collect::<Vec<_>>();
    let error = (!failures.is_empty()).then(|| {
        format!(
            "Could not list {} devices. System default remains available; refresh to retry.",
            failures.join(", ")
        )
    });
    let (inputs, outputs, cameras) = (
        inputs.unwrap_or_default(),
        outputs.unwrap_or_default(),
        cameras.unwrap_or_default(),
    );
    let current = api.clone();
    let epoch = api.epoch();
    let _ = weak.upgrade_in_event_loop(move |app| {
        if current.epoch() != epoch {
            return;
        }
        let model = |mut choices: Vec<orbitchat::media::audio::DeviceChoice>,
                     selected: Option<&str>| {
            choices.insert(
                0,
                orbitchat::media::audio::DeviceChoice {
                    id: String::new(),
                    name: "System default".into(),
                },
            );
            if let Some(selected) = selected.filter(|id| !id.is_empty())
                && !choices.iter().any(|choice| choice.id == selected)
            {
                choices.push(orbitchat::media::audio::DeviceChoice {
                    id: selected.into(),
                    name: "Unavailable saved device — choose another".into(),
                });
            }
            let index = choices
                .iter()
                .position(|choice| choice.id == selected.unwrap_or(""))
                .unwrap_or(0) as i32;
            let names = choices
                .iter()
                .map(|choice| slint::SharedString::from(choice.name.as_str()))
                .collect::<Vec<_>>();
            let rows = choices
                .into_iter()
                .map(|choice| crate::NavRow {
                    id: choice.id.into(),
                    title: choice.name.into(),
                    ..Default::default()
                })
                .collect::<Vec<_>>();
            (
                slint::ModelRc::new(slint::VecModel::from(rows)),
                slint::ModelRc::new(slint::VecModel::from(names)),
                index,
            )
        };
        let (rows, names, index) = model(inputs, Some(app.get_input_device().as_str()));
        app.set_input_devices(rows);
        app.set_input_device_names(names);
        app.set_input_device_index(index);
        let (rows, names, index) = model(outputs, Some(app.get_output_device().as_str()));
        app.set_output_devices(rows);
        app.set_output_device_names(names);
        app.set_output_device_index(index);
        let (rows, names, index) = model(cameras, Some(app.get_camera_device().as_str()));
        app.set_camera_devices(rows);
        app.set_camera_device_names(names);
        app.set_camera_device_index(index);
    });
    error.map_or(Ok(()), Err)
}
impl MediaPresentation {
    pub fn bind(
        app: &OrbitChat,
        api: Arc<ApiClient>,
        commands: mpsc::Sender<Command>,
        runtime: &tokio::runtime::Runtime,
    ) -> Self {
        Self::bind_with_output(app, api, commands, runtime, false)
    }
    /// Used only by owned headless verification/benchmark entry points.
    pub fn bind_synthetic(
        app: &OrbitChat,
        api: Arc<ApiClient>,
        commands: mpsc::Sender<Command>,
        runtime: &tokio::runtime::Runtime,
    ) -> Self {
        Self::bind_with_output(app, api, commands, runtime, true)
    }
    fn bind_with_output(
        app: &OrbitChat,
        api: Arc<ApiClient>,
        commands: mpsc::Sender<Command>,
        runtime: &tokio::runtime::Runtime,
        synthetic_output: bool,
    ) -> Self {
        let ringtone = crate::ringtone::Ringtone::bind(app, api.clone(), runtime, synthetic_output);
        let sound_control = ringtone.control();
        let immediate_sound = sound_control.clone();
        let (sender, receiver) = mpsc::channel(32);
        let (image_sender, image_receiver) = mpsc::channel(32);
        let preview_retries = image_sender.clone();
        let assets = crate::media_assets::MediaAssets::new(api.clone());
        let ui_assets = assets.clone();
        let transport_revision = Arc::new(AtomicU64::new(0));
        let transport_intents = transport_revision.clone();
        let (leave_intent, leave_requests) = watch::channel(None::<(u64, u64)>);
        let call_intent_generation = Arc::new(AtomicU64::new(0));
        let call_intent = call_intent_generation.clone();
        let microphone_revision = Arc::new(AtomicU64::new(0));
        let mic_revision = microphone_revision.clone();
        let (microphone_intent, microphone_updates) = watch::channel(MicrophoneRequest {
            muted: false,
            revision: 0,
            epoch: api.epoch(),
            call_intent: 0,
        });
        let upload_intent_generation = Arc::new(AtomicU64::new(0));
        let upload_intent = upload_intent_generation.clone();
        let upload_cancel = Arc::new(Mutex::new(CancellationToken::new()));
        let preview_cancel = Arc::new(Mutex::new(CancellationToken::new()));
        let download_cancel = Arc::new(Mutex::new(CancellationToken::new()));
        let upload_control = upload_cancel.clone();
        let preview_control = preview_cancel.clone();
        let download_control = download_cancel.clone();
        let tx = sender.clone();
        let (preference_sender, preference_updates) = watch::channel(PreferenceUpdate {
            value: preferences_from_ui(app),
            epoch: api.epoch(),
        });
        let (mic_control, mic_updates) = MicTestControl::new(api.epoch());
        let mic_intent = mic_control.clone();
        let (transmit, transmit_rx) = tokio::sync::watch::channel((app.get_ptt_enabled(), false));
        let transmit_track = Arc::new(Mutex::new(None::<livekit::track::LocalAudioTrack>));
        let transmission_gate = orbitchat::media::audio::TransmissionGate::new(true);
        let ptt_privacy = transmission_gate.clone();
        let immediate_privacy = transmission_gate.clone();
        let immediate = transmit_track.clone();
        let weak = app.as_weak();
        app.on_ptt_state_changed(move || {
            if let Some(app) = weak.upgrade() {
                // Publish release before acquiring the shared gate lock. If the
                // worker holds it, this callback mutes after its last reassertion.
                transmit.send_replace((app.get_ptt_enabled(), app.get_ptt_held()));
                if app.get_ptt_enabled() && !app.get_ptt_held() {
                    ptt_privacy.close();
                }
                if app.get_ptt_enabled()
                    && !app.get_ptt_held()
                    && let Ok(track) = immediate.try_lock()
                    && let Some(track) = track.as_ref()
                {
                    // Only the native transmission gate belongs on the UI
                    // thread. SDK mute emits publication callbacks which spawn
                    // Tokio tasks; the media actor applies that state next.
                    track.disable();
                }
            }
        });
        let stop = CancellationToken::new();
        let active = Arc::new(Mutex::new(CancellationToken::new()));
        let operation = active.clone();
        let manual_track = transmit_track.clone();
        let session_api = api.clone();
        let handle = runtime.handle().clone();
        let commands_copy = commands.clone();
        let weak_ui = app.as_weak();
        let joining = Arc::new(AtomicBool::new(false));
        let join_intent = joining.clone();
        let drop_weak = app.as_weak();
        app.on_dropped_file(move |path| {
            let Some(app) = drop_weak.upgrade() else {
                return;
            };
            if app.get_authenticated() && !app.get_scope_id().is_empty() {
                let kind = if app.get_server_id().is_empty() {
                    "conversation"
                } else {
                    "channel"
                };
                app.invoke_media_action(
                    "drop-attachment".into(),
                    path,
                    format!("{kind}:{}", app.get_scope_id()).into(),
                );
            }
        });
        app.on_media_action(move |action, id, kind| {
            if action == "toggle-microphone" {
                let Some(app) = weak_ui.upgrade() else {
                    return;
                };
                if app.get_call_status() != "connected" {
                    return;
                }
                let muted = !app.get_microphone_muted();
                app.set_microphone_muted(muted);
                app.set_microphone_on(!muted && (!app.get_ptt_enabled() || app.get_ptt_held()));
                let revision = mic_revision.fetch_add(1, Ordering::SeqCst) + 1;
                microphone_intent.send_replace(MicrophoneRequest {
                    muted,
                    revision,
                    epoch: session_api.epoch(),
                    call_intent: call_intent.load(Ordering::SeqCst),
                });
                if muted {
                    immediate_privacy.close();
                }
                if muted
                    && let Ok(track) = manual_track.try_lock()
                    && let Some(track) = track.as_ref()
                {
                    track.disable();
                }
                return;
            }
            if action == "notify" {
                if let Some(app) = weak_ui.upgrade() {
                    immediate_sound.update_from_ui(&app, &session_api);
                    immediate_sound.notify();
                }
                return;
            }
            if matches!(
                action.as_str(),
                "join" | "leave-call" | "logout" | "logout-all"
            ) {
                call_intent.fetch_add(1, Ordering::SeqCst);
                immediate_privacy.close();
            }
            if matches!(
                action.as_str(),
                "cancel-upload" | "Cancel upload" | "cancel-context" | "logout" | "logout-all"
            ) {
                upload_intent.fetch_add(1, Ordering::SeqCst);
            }
            if matches!(action.as_str(), "cancel-context" | "logout" | "logout-all") {
                ui_assets.reset();
            }
            let selecting_device = matches!(action.as_str(), "select-device" | "select-camera");
            if let Some(app) = weak_ui.upgrade() {
                if !matches!(
                    action.as_str(),
                    "cache-image" | "retry-image" | "cache-video" | "retry-video" | "notify"
                ) {
                    // User intent is observed synchronously, even when a short
                    // action finishes before the updater's work-state watcher.
                    app.invoke_update_action("work-started".into());
                }
                if (selecting_device || action == "Start local microphone test")
                    && app.get_device_selection_pending()
                {
                    app.set_error(
                        "Wait for device selection to finish before testing the microphone.".into(),
                    );
                    return;
                }
                if selecting_device {
                    app.set_device_selection_pending(true);
                }
            }
            if let Some(app) = weak_ui.upgrade() {
                preference_sender.send_replace(PreferenceUpdate {
                    value: preferences_from_ui(&app),
                    epoch: session_api.epoch(),
                });
            }
            if action == "apply-preferences" {
                return;
            }
            if matches!(
                action.as_str(),
                "Stop local microphone test" | "close-devices"
            ) {
                mic_intent.request(false, session_api.epoch());
                return;
            }
            if matches!(
                action.as_str(),
                "join" | "logout" | "logout-all" | "select-device" | "select-camera"
            ) {
                mic_intent.request(false, session_api.epoch());
            }
            if action == "Start local microphone test" {
                let Some(app) = weak_ui.upgrade() else { return };
                if join_intent.load(Ordering::SeqCst)
                    || app.get_call_status() != "idle"
                    || app.get_direct_call_active()
                {
                    app.set_error(
                        "Leave or cancel the call before starting the local microphone test".into(),
                    );
                    return;
                }
                app.set_error("".into());
                app.set_mic_level_text("Starting microphone…".into());
                app.set_mic_test_active(true); // Includes pending device setup.
                app.set_input_level(0.);
                mic_intent.request(true, session_api.epoch());
                return;
            }
            if matches!(
                action.as_str(),
                "cache-image" | "retry-image" | "cache-video" | "retry-video"
            ) {
                if let Ok(id) = id.parse::<Uuid>() {
                    let _ = image_sender.try_send((
                        id,
                        session_api.epoch(),
                        action.starts_with("retry-"),
                        action.ends_with("video"),
                        ui_assets.generation(),
                    ));
                }
                return;
            }
            if action == "cancel-upload" {
                if let Ok(token) = upload_control.lock() {
                    token.cancel();
                }
                return;
            }
            if action == "cancel-download" {
                if let Ok(token) = download_control.lock() {
                    token.cancel();
                }
                return;
            }
            if action == "close-player" || action == "cancel-context" {
                if let Ok(token) = preview_control.lock() {
                    token.cancel();
                }
                if let Some(app) = weak_ui.upgrade() {
                    clear_player_view(&app);
                }
            }
            if action == "logout" || action == "logout-all" {
                if let Ok(token) = operation.lock() {
                    token.cancel();
                }
                for slot in [&upload_control, &preview_control, &download_control] {
                    if let Ok(token) = slot.lock() {
                        token.cancel();
                    }
                }
                let api = session_api.clone();
                let commands = commands_copy.clone();
                let all = action == "logout-all";
                let logout_epoch = api.epoch().wrapping_add(1);
                handle.spawn(async move {
                    let _ = api.logout(all).await;
                    let _ = commands.send(Command::SessionCleared(logout_epoch)).await;
                });
                if let Some(app) = weak_ui.upgrade() {
                    app.invoke_ptt_reset();
                    app.set_busy(true);
                    app.set_dialog_title("".into());
                    app.set_authenticated(false);
                    app.set_device_selection_pending(false);
                    app.set_media_open(false);
                }
            }
            if action == "leave-call" {
                // Interrupt a pending connection immediately. File jobs have
                // their own tokens and keep running when the user leaves voice.
                if let Ok(token) = operation.lock() {
                    token.cancel();
                }
            }
            if action == "leave-call" {
                // Privacy intent does not wait for an in-flight device/join
                // operation; the actor performs the full cleanup immediately
                // after cancellation. Unmute still follows the normal gate.
                if let Ok(track) = manual_track.try_lock()
                    && let Some(track) = track.as_ref()
                {
                    track.disable();
                }
            }
            if action == "leave-call" {
                // Leave is never lost to the bounded ordinary command queue.
                leave_intent.send_replace(Some((
                    session_api.epoch(),
                    call_intent.load(Ordering::SeqCst),
                )));
                if let Some(app) = weak_ui.upgrade() {
                    app.set_call_status("disconnecting".into());
                    app.set_native_call_scope_id("".into());
                    app.set_native_call_server_id("".into());
                    app.set_call_participants(Default::default());
                    app.set_microphone_on(false);
                    app.set_call_video_visible(false);
                    app.set_local_video_visible(false);
                }
                return;
            }
            if action == "join" {
                if let Some(app) = weak_ui.upgrade() {
                    app.set_native_call_scope_id(if kind == "direct_call" {
                        "".into()
                    } else {
                        id.clone()
                    });
                    app.set_native_call_server_id(if kind == "direct_call" {
                        "".into()
                    } else {
                        app.get_server_id()
                    });
                    app.set_call_title(if app.get_scope_id() == id {
                        app.get_conversation_title()
                    } else {
                        "Voice call".into()
                    });
                    app.set_call_participants(Default::default());
                    app.set_call_status("connecting".into());
                    app.set_call_error("".into());
                }
                join_intent.store(true, Ordering::SeqCst);
            }
            let transport = matches!(action.as_str(), "play" | "pause");
            let revision = transport.then(|| transport_intents.fetch_add(1, Ordering::SeqCst) + 1);
            let sent = tx.try_send(MediaCommand::Action(
                action.to_string(),
                revision.map_or_else(|| id.to_string(), |value| value.to_string()),
                kind.to_string(),
                session_api.epoch(),
                if action == "join" && kind == "direct_call" {
                    weak_ui
                        .upgrade()
                        .and_then(|app| app.get_call_attempt_id().parse().ok())
                } else {
                    None
                },
                IntentStamp {
                    call: call_intent.load(Ordering::SeqCst),
                    upload: upload_intent.load(Ordering::SeqCst),
                },
            ));
            if sent.is_ok()
                && transport
                && let Some(app) = weak_ui.upgrade()
            {
                app.set_media_transport_intent(
                    if action == "play" {
                        "playing"
                    } else {
                        "paused"
                    }
                    .into(),
                );
            }
            if sent.is_err() {
                if let Some(revision) = revision {
                    let _ = transport_intents.compare_exchange(
                        revision,
                        revision - 1,
                        Ordering::SeqCst,
                        Ordering::SeqCst,
                    );
                }
                if action == "join" {
                    join_intent.store(false, Ordering::SeqCst);
                    let attempt = weak_ui
                        .upgrade()
                        .and_then(|app| app.get_call_attempt_id().parse::<Uuid>().ok());
                    if kind == "direct_call"
                        && let (Ok(resource), Some(call)) = (id.parse::<Uuid>(), attempt)
                    {
                        let commands = commands_copy.clone();
                        let current = session_api.clone();
                        let epoch = current.epoch();
                        let weak = weak_ui.clone();
                        if let Some(app) = weak_ui.upgrade() {
                            app.set_call_status("recovering".into());
                        }
                        handle.spawn(async move {
                            let _ = commands
                                .send(Command::MediaJoinFailed {
                                    resource,
                                    epoch,
                                    call,
                                })
                                .await;
                            let _ = weak.upgrade_in_event_loop(move |app| {
                                if current.epoch() == epoch
                                    && app.get_call_attempt_id().as_str() == call.to_string()
                                {
                                    app.set_call_status("idle".into());
                                    app.set_native_call_scope_id("".into());
                                    app.set_native_call_server_id("".into());
                                    app.set_call_error(
                                        "The media command queue is busy. Try connecting again."
                                            .into(),
                                    );
                                }
                            });
                        });
                    } else if let Some(app) = weak_ui.upgrade() {
                        app.set_call_status("idle".into());
                        app.set_native_call_scope_id("".into());
                        app.set_native_call_server_id("".into());
                    }
                }
                if let Some(app) = weak_ui.upgrade() {
                    if selecting_device {
                        app.set_device_selection_pending(false);
                    }
                    app.set_error("Media command queue is busy. Try again.".into());
                }
            }
        });
        let weak = app.as_weak();
        let queue = Arc::new(tokio::sync::Mutex::new(image_receiver));
        let image_cache = Arc::new(Mutex::new(PreviewCache::default()));
        let previews = [
            image_worker(
                queue.clone(),
                weak.clone(),
                api.clone(),
                stop.clone(),
                assets.clone(),
                image_cache.clone(),
                preview_retries.clone(),
            ),
            image_worker(
                queue,
                weak.clone(),
                api.clone(),
                stop.clone(),
                assets.clone(),
                image_cache,
                preview_retries,
            ),
        ];
        let images = runtime.spawn(async move {
            let [first, second] = previews;
            tokio::join!(first, second);
        });
        let preferences = preferences_from_ui(app);
        let account_epoch = api.epoch();
        let ptt_enabled = app.get_ptt_enabled();
        let transmit_state = Some(transmit_rx.clone());
        let task = runtime.spawn(run(
            (receiver, transmit_rx),
            weak,
            api,
            commands,
            active,
            stop.clone(),
            Session {
                leave_requests: Some(leave_requests),
                call_intent_generation,
                upload_intent_generation,
                upload_cancel,
                preview_cancel,
                download_cancel,
                assets: Some(assets),
                transport_revision,
                preferences,
                preference_updates: Some(preference_updates),
                microphone_updates: Some(microphone_updates),
                microphone_revision,
                transmission_gate: transmission_gate.clone(),
                mic_updates: Some(mic_updates),
                mic_control: Some(mic_control.clone()),
                transmit_track: transmit_track.clone(),
                transmit_state,
                ptt_enabled,
                account_epoch,
                joining,
                synthetic_output,
                sound_control: Some(sound_control),
                ..Default::default()
            },
        ));
        Self {
            sender,
            task,
            stop,
            images,
            mic_control,
            ringtone,
            transmit_track,
            transmission_gate,
        }
    }
    pub async fn shutdown(self) {
        self.transmission_gate.close();
        self.mic_control
            .request(false, self.mic_control.current().epoch);
        self.stop.cancel();
        if let Ok(track) = self.transmit_track.lock()
            && let Some(track) = track.as_ref()
        {
            track.mute();
        }
        self.ringtone.shutdown().await;
        let _ = self.sender.send(MediaCommand::Shutdown).await;
        let _ = self.task.await;
        let _ = self.images.await;
    }
}
#[derive(Clone, Copy)]
enum FrameTarget {
    Player,
    Remote,
    Local,
}
fn frames(
    weak: slint::Weak<OrbitChat>,
    api: Arc<ApiClient>,
    epoch: u64,
    generation: Arc<AtomicU64>,
    target: FrameTarget,
) -> Arc<dyn Fn(Frame) + Send + Sync> {
    let stamp = generation.load(Ordering::SeqCst);
    let pending = Arc::new(AtomicBool::new(false));
    let latest = Arc::new(Mutex::new(None));
    Arc::new(move |frame| {
        if !frame.validate() || api.epoch() != epoch || generation.load(Ordering::SeqCst) != stamp {
            return;
        }
        #[cfg(test)]
        if matches!(target, FrameTarget::Player) {
            timing_phase("native_frame");
        }
        if let Ok(mut slot) = latest.lock() {
            *slot = Some(frame)
        }
        if pending.swap(true, Ordering::SeqCst) {
            return;
        }
        let slot = latest.clone();
        let posted = pending.clone();
        let api = api.clone();
        let generation = generation.clone();
        let _ = weak.upgrade_in_event_loop(move |app| {
            posted.store(false, Ordering::SeqCst);
            if api.epoch() != epoch || generation.load(Ordering::SeqCst) != stamp {
                return;
            }
            if let Ok(mut slot) = slot.lock()
                && let Some(frame) = slot.take()
            {
                let pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                    &frame.rgba,
                    frame.width,
                    frame.height,
                );
                match target {
                    FrameTarget::Local => {
                        app.set_local_video_image(slint::Image::from_rgba8(pixels))
                    }
                    FrameTarget::Remote => {
                        app.set_call_video_image(slint::Image::from_rgba8(pixels));
                        app.set_call_video_visible(true);
                    }
                    FrameTarget::Player => {
                        if app.get_media_open() {
                            app.set_media_image(slint::Image::from_rgba8(pixels));
                            #[cfg(test)]
                            timing_phase("slint_frame");
                        }
                    }
                }
            }
        });
    })
}
fn clear_download_view(app: &OrbitChat) {
    app.set_download_active(false);
    app.set_download_label("".into());
    app.set_download_attachment_id("".into());
    app.set_download_status("".into());
    app.set_download_error("".into());
    app.set_download_progress(0.);
}
async fn leave(state: &mut Session) {
    state.transmission_gate.close();
    if let Some(control) = &state.mic_control {
        control.request(false, state.account_epoch);
    }
    state.mic_test.take();
    state.ptt_held = false;
    if let Ok(mut track) = state.transmit_track.lock()
        && let Some(track) = track.take()
    {
        track.mute();
    }
    state.call_generation.fetch_add(1, Ordering::SeqCst);
    state.camera_generation.fetch_add(1, Ordering::SeqCst);
    state.screen_generation.fetch_add(1, Ordering::SeqCst);
    if let Some(publisher) = state.camera.take() {
        let _ = tokio::time::timeout(std::time::Duration::from_secs(4), publisher.close()).await;
    }
    if let Some(publisher) = state.screen.take() {
        let _ = tokio::time::timeout(std::time::Duration::from_secs(4), publisher.close()).await;
    }
    if let Some(call) = state.call.take() {
        let _ = call.close().await;
    }
    state.resource = None;
    state.sources.clear();
}
async fn join(
    state: &mut Session,
    api: &Arc<ApiClient>,
    id: Uuid,
    kind: &str,
    weak: slint::Weak<OrbitChat>,
    sources: Vec<String>,
) -> Result<(), String> {
    state.mic_test.take();
    let current = api.clone();
    let joining_epoch = api.epoch();
    let _ = weak.upgrade_in_event_loop(move |app| {
        if current.epoch() == joining_epoch {
            app.set_mic_test_active(false);
            app.set_input_level(0.);
        }
    });
    let muted = state
        .resource
        .as_ref()
        .is_some_and(|resource| resource.0 == id && resource.1 == kind)
        && state.muted;
    let refs = sources.iter().map(String::as_str).collect::<Vec<_>>();
    let epoch = api.epoch();
    let joining_intent = state.call_intent_generation.load(Ordering::SeqCst);
    let token = api
        .media_token(id, kind, &refs)
        .await
        .map_err(|e| e.message)?;
    leave(state).await;
    state.muted = muted;
    if let Some(latest) = &state.transmit_state {
        state.ptt_enabled = latest.borrow().0;
    }
    let callback = frames(
        weak.clone(),
        api.clone(),
        epoch,
        state.call_generation.clone(),
        FrameTarget::Remote,
    );
    let call = Call::join_controlled(
        token,
        state.synthetic_output,
        callback,
        &state.preferences,
        state.transmission_gate.clone(),
    )
    .await?;
    let call_session_cancel = api.cancel_token().await;
    if api.epoch() != epoch
        || call_session_cancel.is_cancelled()
        || state.call_intent_generation.load(Ordering::SeqCst) != joining_intent
    {
        let _ = call.close().await;
        return Err("Call cancelled by account change".into());
    }
    if let Ok(mut track) = state.transmit_track.lock() {
        *track = call.microphone_track();
    }
    state.call = Some(call);
    state.established_call_intent = joining_intent;
    state.call_session_cancel = call_session_cancel;
    state.resource = Some((id, kind.into()));
    state.sources = sources;
    let transmitting = !state.reassert_audio_gate(state.muted)?;
    let manually_muted = state.muted;
    let current = api.clone();
    let generation = state.call_generation.clone();
    let stamp = generation.load(Ordering::SeqCst);
    let _ = weak.upgrade_in_event_loop(move |app| {
        if current.epoch() != epoch || generation.load(Ordering::SeqCst) != stamp {
            return;
        }
        app.set_call_quality("Unknown".into());
        app.set_mic_test_active(false);
        app.set_input_level(0.0);
        app.set_microphone_on(transmitting);
        app.set_microphone_muted(manually_muted);
        app.invoke_ptt_reset();
        app.set_camera_on(false);
        app.set_sharing_screen(false);
        app.set_local_video_visible(false);
        app.set_local_video_image(Default::default());
    });
    Ok(())
}
async fn run(
    channels: (
        mpsc::Receiver<MediaCommand>,
        tokio::sync::watch::Receiver<(bool, bool)>,
    ),
    weak: slint::Weak<OrbitChat>,
    api: Arc<ApiClient>,
    commands: mpsc::Sender<Command>,
    active: Arc<Mutex<CancellationToken>>,
    stop: CancellationToken,
    mut state: Session,
) {
    let (mut receiver, mut transmit) = channels;
    let mut tick = tokio::time::interval(std::time::Duration::from_millis(250));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        if state.account_epoch != api.epoch() {
            state.upload_job.take();
            state.pending_uploads.clear();
            state.preview_job.take();
            state.download_job.take();
            state.account_epoch = api.epoch();
            state.joining.store(false, Ordering::SeqCst);
            leave(&mut state).await;
            state.player_generation.fetch_add(1, Ordering::SeqCst);
            state.player.take();
            state.file.take();
            state.recording.take();
            state.record_file.take();
            state.finalized.take();
            state.retry.take();
            state.mic_test.take();
            state.preferences = Default::default();
            state.muted = false;
            let current = api.clone();
            let epoch = state.account_epoch;
            let _ = weak.upgrade_in_event_loop(move |app| {
                if current.epoch() != epoch {
                    return;
                }
                app.invoke_ptt_reset();
                app.set_call_status("idle".into());
                app.set_native_call_scope_id("".into());
                app.set_native_call_server_id("".into());
                app.set_call_error("".into());
                app.set_call_participants(Default::default());
                app.set_call_quality("Not in a call".into());
                app.set_mic_test_active(false);
                app.set_call_video_visible(false);
                app.set_call_video_image(Default::default());
                app.set_media_open(false);
                app.set_media_image(Default::default());
                app.set_local_video_image(Default::default());
                app.set_local_video_visible(false);
                app.set_input_level(0.);
                clear_player_view(&app);
                app.set_recording(false);
                app.set_uploading(false);
                clear_download_view(&app);
                app.set_microphone_on(false);
                app.set_camera_on(false);
                app.set_sharing_screen(false);
            });
        }
        let account_cancel = api.cancel_token().await;
        let command = tokio::select! {
            biased;
            _=stop.cancelled()=>break,
            changed=watch_changed(&mut state.leave_requests)=>{
                if changed.is_err(){state.leave_requests=None;continue;}
                let epoch=state.leave_requests.as_mut().and_then(|rx|*rx.borrow_and_update());
                let Some((epoch,intent))=epoch else {continue};
                if epoch!=api.epoch(){continue;}
                Some(MediaCommand::Action("leave-call".into(),String::new(),String::new(),epoch,None,IntentStamp{call:intent,..Default::default()}))
            },
            changed=watch_changed(&mut state.microphone_updates)=>{
                if changed.is_err(){state.microphone_updates=None;continue;}
                let request=state.microphone_updates.as_mut().map(|rx|rx.borrow_and_update().clone());
                let Some(request)=request else {continue};
                if request.epoch!=api.epoch()||request.call_intent!=state.call_intent_generation.load(Ordering::SeqCst){continue;}
                let (effective,error)=match state.apply_microphone_request(&request){
                    Ok(effective)=>(effective,None),
                    Err(error)=>(state.transmission_gate.is_closed(),Some(error)),
                };
                let muted=state.muted;let active=state.call.is_some()&&!effective;let revision=state.microphone_revision.clone();let current=api.clone();let intent=state.call_intent_generation.clone();
                let _=weak.upgrade_in_event_loop(move|app|{if current.epoch()!=request.epoch||revision.load(Ordering::SeqCst)!=request.revision||intent.load(Ordering::SeqCst)!=request.call_intent{return;}app.set_microphone_muted(muted);app.set_microphone_on(active);if let Some(error)=error{app.set_call_error(error.clone().into());app.set_error(error.into());}});
                continue;
            },
            outcome=transfers::finish(&mut state.upload_job)=>{
                state.upload_job.take();
                transfers::finish_upload(&mut state,&weak,&api,&commands,outcome);
                continue;
            },
            outcome=transfers::finish(&mut state.preview_job)=>{
                state.preview_job.take();
                transfers::finish_preview(&mut state,&weak,&api,outcome);
                continue;
            },
            outcome=transfers::finish(&mut state.download_job)=>{
                state.download_job.take();
                transfers::finish_download(&weak,&api,state.download_generation.clone(),outcome);
                continue;
            },
            changed=transmit.changed()=>{
                if changed.is_err(){break;}
                (state.ptt_enabled,state.ptt_held) = *transmit.borrow_and_update();
                let gate=state.reassert_audio_gate(state.muted);
                let current=api.clone();let epoch=api.epoch();let intent=state.call_intent_generation.clone();let call_stamp=intent.load(Ordering::SeqCst);let revision=state.microphone_revision.clone();let mic_stamp=revision.load(Ordering::SeqCst);let privacy=state.transmission_gate.clone();let generation=state.call_generation.clone();let stamp=generation.load(Ordering::SeqCst);
                if let Err(error)=gate{
                    state.transmission_gate.close();
                    state.muted=true;
                    state.ptt_held=false; if let Some(call)=&state.call{let _=call.mute(true);}
                    let _=weak.upgrade_in_event_loop(move|app|{if current.epoch()!=epoch||intent.load(Ordering::SeqCst)!=call_stamp||revision.load(Ordering::SeqCst)!=mic_stamp||generation.load(Ordering::SeqCst)!=stamp{return;}app.set_microphone_on(false);app.set_microphone_muted(true);app.set_error(error.into());});
                } else {
                    let active=state.call.is_some()&&!gate.unwrap_or(true);
                    let _=weak.upgrade_in_event_loop(move|app|{if current.epoch()!=epoch||intent.load(Ordering::SeqCst)!=call_stamp||revision.load(Ordering::SeqCst)!=mic_stamp||generation.load(Ordering::SeqCst)!=stamp{return;}app.set_microphone_on(active&&!privacy.is_closed()&&(!app.get_ptt_enabled()||app.get_ptt_held())&&app.get_call_status()=="connected");});
                }
                continue;
            },
            changed=watch_changed(&mut state.preference_updates)=>{
                if changed.is_err(){state.preference_updates=None;continue;}
                let update=state.preference_updates.as_mut().map(|receiver|receiver.borrow_and_update().clone());
                if let Some(update)=update && update.epoch==api.epoch(){
                    state.preferences=update.value;
                    let result=state.call.as_ref().map(|call|call.apply_preferences(&state.preferences)).unwrap_or(Ok(()));
                    if let Some(test)=&state.mic_test{test.volumes(state.preferences.input_volume,state.preferences.output_volume);test.noise_suppression(state.preferences.noise_suppression);}
                    if let Err(error)=result{let _=weak.upgrade_in_event_loop(move|app|app.set_error(error.into()));}
                }
                continue;
            },
            changed=watch_changed(&mut state.mic_updates)=>{
                if changed.is_err(){state.mic_updates=None;continue;}
                let request=state.mic_updates.as_mut().map(|receiver|receiver.borrow_and_update().clone());
                let Some(request)=request else {continue};
                if request.epoch!=api.epoch(){continue;}
                if !request.start {
                    state.mic_test.take();
                    let current=api.clone();let control=state.mic_control.clone();
                    let _=weak.upgrade_in_event_loop(move|app|{if current.epoch()!=request.epoch||control.as_ref().is_some_and(|control|control.generation.load(Ordering::SeqCst)!=request.generation){return;}app.set_mic_test_active(false);app.set_input_level(0.);});
                    continue;
                }
                Some(MediaCommand::Action("Start local microphone test".into(),request.generation.to_string(),String::new(),request.epoch,None,IntentStamp::default()))
            },
            _=account_cancel.cancelled()=>{
                state.upload_job.take();state.pending_uploads.clear();state.preview_job.take();state.download_job.take();leave(&mut state).await;state.player_generation.fetch_add(1,Ordering::SeqCst);state.player.take();state.file.take();state.recording.take();state.record_file.take();state.finalized.take();state.retry.take();state.mic_test.take();
                let _=weak.upgrade_in_event_loop(|app|{app.invoke_ptt_reset();app.set_device_selection_pending(false);app.set_call_status("idle".into());app.set_native_call_scope_id("".into());app.set_native_call_server_id("".into());app.set_call_participants(Default::default());app.set_call_error("".into());app.set_call_attempt_id("".into());app.set_call_quality("Not in a call".into());app.set_mic_test_active(false);app.set_call_video_visible(false);app.set_call_video_image(Default::default());clear_player_view(&app);app.set_local_video_image(Default::default());app.set_local_video_visible(false);app.set_input_level(0.);app.set_microphone_on(false);app.set_camera_on(false);app.set_sharing_screen(false);app.set_recording(false);app.set_uploading(false);clear_download_view(&app);});continue
            },
            _=tick.tick(),if state.call.is_some()||state.player.is_some()||state.mic_test.is_some()||state.camera.is_some()||state.screen.is_some()=>{
                if state.call.as_ref().is_some_and(Call::is_disconnected) {
                    let resource=state.resource.clone();let attempt=state.join_attempt.take();let epoch=api.epoch();
                    leave(&mut state).await;
                    state.joining.store(false,Ordering::SeqCst);
                    if let (Some((resource,_)),Some(call))=(resource,attempt){let _=commands.try_send(Command::MediaJoinFailed{resource,call,epoch});}
                    let current=api.clone();let generation=state.call_generation.clone();let stamp=generation.load(Ordering::SeqCst);
                    let _=weak.upgrade_in_event_loop(move|app|{if current.epoch()!=epoch||generation.load(Ordering::SeqCst)!=stamp{return;}app.set_call_status("idle".into());app.set_native_call_scope_id("".into());app.set_native_call_server_id("".into());app.set_call_participants(Default::default());app.set_microphone_on(false);app.set_camera_on(false);app.set_sharing_screen(false);app.set_call_video_visible(false);app.set_local_video_visible(false);app.set_call_quality("Not in a call".into());app.set_call_error("The voice connection ended. You can join again.".into());});
                    continue;
                }
                if let Some(call)=&state.call {
                    let quality=call.connection_quality();let error=call.error();let participants=call.participants();let level=call.microphone_level();
                    if error.is_some(){state.muted=true;let _=call.mute(true);}
                    let current=api.clone();let epoch=api.epoch();let generation=state.call_generation.clone();let stamp=generation.load(Ordering::SeqCst);
                    let _=weak.upgrade_in_event_loop(move|app|{if current.epoch()!=epoch||generation.load(Ordering::SeqCst)!=stamp{return;}app.set_call_quality(quality.into());
                        let (fraction,description)=microphone_meter(level);app.set_input_level(fraction);app.set_mic_level_text(description.into());
                        let people=participants.into_iter().map(|person| {
                            let avatar=if person.local {app.get_user_avatar()} else {
                                [app.get_navigation(),app.get_members(),app.get_friends()].into_iter()
                                    .flat_map(|rows| rows.iter().collect::<Vec<_>>()).find(|row| row.id.as_str()==person.identity)
                                    .map(|row| row.avatar).unwrap_or_default()
                            };
                            let name=if person.local {app.get_username().to_string()} else {person.name};
                            crate::CallParticipantRow {id:person.identity.into(),initials:orbitchat::network::models::initials(&name).into(),name:name.into(),avatar,muted:!person.microphone_enabled,speaking:person.speaking,local:person.local}
                        }).collect::<Vec<_>>();
                        app.set_call_participants(slint::ModelRc::new(slint::VecModel::from(people)));
                        if let Some(error)=error{app.set_microphone_on(false);app.set_call_error(error.clone().into());app.set_error(error.into());}});
                }
                if let Some(error)=state.mic_test.as_ref().and_then(MicTest::error){state.mic_test.take();let current=api.clone();let epoch=api.epoch();let control=state.mic_control.clone();let generation=state.mic_generation;let _=weak.upgrade_in_event_loop(move|app|{if current.epoch()!=epoch||control.as_ref().is_some_and(|control|control.generation.load(Ordering::SeqCst)!=generation){return;}app.set_mic_test_active(false);app.set_input_level(0.);app.set_error(error.into());});}
                let camera_error=state.camera.as_ref().and_then(Publisher::error);let screen_error=state.screen.as_ref().and_then(Publisher::error);
                if let Some(error)=camera_error&&let Some(camera)=state.camera.take(){state.camera_generation.fetch_add(1,Ordering::SeqCst);camera.close().await;let _=weak.upgrade_in_event_loop(move|app|{app.set_camera_on(false);app.set_local_video_visible(false);app.set_local_video_image(Default::default());app.set_error(error.into());});}
                if let Some(error)=screen_error&&let Some(screen)=state.screen.take(){state.screen_generation.fetch_add(1,Ordering::SeqCst);screen.close().await;let _=weak.upgrade_in_event_loop(move|app|{app.set_sharing_screen(false);app.set_local_video_visible(false);app.set_local_video_image(Default::default());app.set_error(error.into());});}
                if let Some(test)=&state.mic_test{let level=test.level();let current=api.clone();let epoch=api.epoch();let control=state.mic_control.clone();let generation=state.mic_generation;let _=weak.upgrade_in_event_loop(move|app|{if current.epoch()==epoch&&control.as_ref().is_none_or(|control|control.generation.load(Ordering::SeqCst)==generation){let (fraction, description) = microphone_meter(level); app.set_input_level(fraction); app.set_mic_level_text(description.into());}});}
                if let Some(player)=&state.player{
                    let observed=player.snapshot();let position=observed.position as f32;let duration=observed.duration as f32;
                    if let Some(error)=observed.error{state.player_error=Some(error);}
                    let error=state.player_error.clone();let volume=player.volume_value() as f32;
                    let phase=if error.is_some(){"error"}else{observed.phase};
                    let transport=state.transport_revision.clone();let applied=state.transport_applied;
                    let current=api.clone();let epoch=api.epoch();let generation=state.player_generation.clone();let stamp=generation.load(Ordering::SeqCst);
                    let _=weak.upgrade_in_event_loop(move |app| {
                        if current.epoch()!=epoch || generation.load(Ordering::SeqCst)!=stamp || transport.load(Ordering::SeqCst)!=applied {return;}
                        app.set_media_position(position);app.set_media_duration(duration);app.set_media_volume(volume);
                        app.set_media_state(phase.into());
                        if phase!="starting" {app.set_media_transport_intent("".into());}
                        else {app.set_media_load_text("Starting playback…".into());app.set_media_load_progress(-1.);}
                        if let Some(error)=error {app.set_media_error(error.into());}
                    });
                }
                continue
            },
            value=receiver.recv()=>value
        };
        let Some(MediaCommand::Action(action, id, kind, epoch, attempt, intent)) = command else {
            break;
        };
        // Priority cancellation must invalidate work already in the ordinary
        // queue, not merely the operation that happened to be active in the UI.
        if (action == "join" && intent.call != state.call_intent_generation.load(Ordering::SeqCst))
            || (action == "drop-attachment"
                && intent.upload != state.upload_intent_generation.load(Ordering::SeqCst))
        {
            continue;
        }
        if api.epoch() != epoch && !action.starts_with("logout") {
            if action == "join" {
                state.joining.store(false, Ordering::SeqCst);
            }
            continue;
        }
        if action == "join" {
            state.join_attempt = attempt;
        }
        let cancel = CancellationToken::new();
        if let Ok(mut current) = active.lock() {
            *current = cancel.clone();
        }
        let session = api.cancel_token().await;
        let result = tokio::select! {
            _=stop.cancelled()=>break,
            _=session.cancelled(),if !action.starts_with("logout")=>Err("Operation cancelled by account change".into()),
            _=cancel.cancelled()=>Err("Transfer cancelled; retry is available".into()),
            value=media_action(&mut state,&weak,&api,&commands,(&action,&id,&kind,epoch,intent),cancel.clone())=>value
        };
        if action == "join" && intent.call == state.call_intent_generation.load(Ordering::SeqCst) {
            state.joining.store(false, Ordering::SeqCst);
        }
        if action == "Start local microphone test"
            && result.is_err()
            && let Some(control) = &state.mic_control
        {
            let pending = control.current();
            if id.parse::<u64>().ok() == Some(pending.generation) {
                pending.cancel.cancel();
            }
        }
        if api.epoch() != epoch && !action.starts_with("logout") {
            leave(&mut state).await;
            state.player.take();
            state.file.take();
            state.recording.take();
            state.finalized.take();
            state.record_file.take();
            state.retry.take();
            state.mic_test.take();
        }
        if let Err(error) = result
            && api.epoch() == epoch
        {
            let preview = preview_kind(&action).is_some()
                || action == "Preview recording"
                || matches!(action.as_str(), "play" | "pause");
            if matches!(action.as_str(), "play" | "pause") {
                state.transport_applied = id
                    .parse()
                    .unwrap_or_else(|_| state.transport_revision.load(Ordering::SeqCst));
                state.player_error = Some(error.clone());
            }
            if preview && cancel.is_cancelled() {
                continue;
            }
            let uploading = state.upload_job.is_some();
            let retry = !uploading
                && state.retry.is_some()
                && matches!(
                    action.as_str(),
                    "attach"
                        | "avatar-upload"
                        | "drop-attachment"
                        | "Retry upload"
                        | "Send recording"
                );
            let selection_failed = matches!(action.as_str(), "select-camera" | "select-device");
            let mic_start_failed = action == "Start local microphone test";
            let mic_control = state.mic_control.clone();
            let mic_generation = id.parse::<u64>().ok();
            let current = api.clone();
            let player_generation = state.player_generation.clone();
            let player_stamp = player_generation.load(Ordering::SeqCst);
            let transport = matches!(action.as_str(), "play" | "pause")
                .then(|| (state.transport_revision.clone(), state.transport_applied));
            let _ = weak.upgrade_in_event_loop(move |app| {
                if current.epoch() != epoch
                    || (preview
                        && (cancel.is_cancelled()
                            || player_generation.load(Ordering::SeqCst) != player_stamp))
                    || transport.as_ref().is_some_and(|(revision, applied)| {
                        revision.load(Ordering::SeqCst) != *applied
                    })
                {
                    return;
                }
                if mic_start_failed {
                    if mic_control.as_ref().is_some_and(|control| {
                        Some(control.generation.load(Ordering::SeqCst)) != mic_generation
                    }) {
                        return;
                    }
                    app.set_mic_test_active(false);
                    app.set_input_level(0.);
                }
                if selection_failed {
                    app.set_device_selection_pending(false);
                    // The ComboBox has its own temporary highlighted item.
                    // Reassert the last accepted choice after a failed switch.
                    let input = crate::settings::device_index(
                        app.get_input_devices(),
                        app.get_input_device().as_str(),
                    );
                    let output = crate::settings::device_index(
                        app.get_output_devices(),
                        app.get_output_device().as_str(),
                    );
                    let camera = crate::settings::device_index(
                        app.get_camera_devices(),
                        app.get_camera_device().as_str(),
                    );
                    app.set_input_device_index(-1);
                    app.set_input_device_index(input);
                    app.set_output_device_index(-1);
                    app.set_output_device_index(output);
                    app.set_camera_device_index(-1);
                    app.set_camera_device_index(camera);
                }
                if preview {
                    app.set_media_transport_intent("".into());
                    app.set_media_error(error.into());
                    app.set_media_state("error".into());
                    app.set_media_image(Default::default());
                    app.set_media_open(true);
                } else {
                    app.set_error(error.into());
                }
                app.set_uploading(uploading);
                if retry {
                    crate::presentation::dialog(
                        &app,
                        Dialog {
                            title: "Upload interrupted".into(),
                            kind: "media-upload".into(),
                            description: "The selected file remains available for retry.".into(),
                            actions: vec!["Retry upload".into(), "Cancel upload".into()],
                            ..Default::default()
                        },
                    );
                }
            });
        }
    }
    leave(&mut state).await;
    state.player.take();
    state.file.take();
    state.recording.take();
    state.record_file.take();
    state.finalized.take();
}

fn acknowledge_transport(
    state: &mut Session,
    weak: &slint::Weak<OrbitChat>,
    api: &Arc<ApiClient>,
    epoch: u64,
    id: &str,
    phase: &'static str,
) {
    state.player_error = None;
    state.transport_applied = id
        .parse()
        .unwrap_or_else(|_| state.transport_revision.load(Ordering::SeqCst));
    let applied = state.transport_applied;
    let transport = state.transport_revision.clone();
    let generation = state.player_generation.clone();
    let stamp = generation.load(Ordering::SeqCst);
    let api = api.clone();
    let _ = weak.upgrade_in_event_loop(move |app| {
        if api.epoch() == epoch
            && generation.load(Ordering::SeqCst) == stamp
            && transport.load(Ordering::SeqCst) == applied
            && app.get_media_open()
        {
            app.set_media_state("starting".into());
            app.set_media_load_text(
                if phase == "playing" {
                    "Starting playback…"
                } else {
                    "Pausing…"
                }
                .into(),
            );
            app.set_media_load_progress(-1.);
            app.set_media_transport_intent(phase.into());
        }
    });
}

#[cfg(test)]
type MediaTimings = Vec<(&'static str, std::time::Instant)>;
fn playback_timing(phase: &'static str, started: std::time::Instant) {
    orbitchat::diagnostics::record(
        "media_preparation",
        &[
            ("phase", orbitchat::diagnostics::Value::Code(phase)),
            (
                "elapsed_ms",
                orbitchat::diagnostics::Value::Count(started.elapsed().as_millis() as u64),
            ),
        ],
    );
}
#[cfg(test)]
static MEDIA_TIMINGS: std::sync::OnceLock<Mutex<MediaTimings>> = std::sync::OnceLock::new();
#[cfg(test)]
fn timing_phase(phase: &'static str) {
    let mut trace = MEDIA_TIMINGS.get_or_init(Default::default).lock().unwrap();
    if !trace.iter().any(|(name, _)| *name == phase) {
        trace.push((phase, std::time::Instant::now()));
    }
}
#[cfg(test)]
pub(crate) fn take_media_timings() -> Vec<(&'static str, std::time::Instant)> {
    std::mem::take(&mut *MEDIA_TIMINGS.get_or_init(Default::default).lock().unwrap())
}

fn clear_player_view(app: &OrbitChat) {
    app.set_media_transport_intent("".into());
    app.set_media_load_progress(-1.);
    app.set_media_load_text("".into());
    app.set_media_open(false);
    app.set_media_inline(false);
    app.set_media_attachment_id("".into());
    app.set_image_zoom(1.0);
    app.set_media_image(Default::default());
    app.set_media_position(0.);
    app.set_media_duration(0.);
    app.set_media_state("idle".into());
    app.set_media_error("".into());
}

fn preview_kind(action: &str) -> Option<&'static str> {
    let mime = action
        .strip_prefix("attachment:")
        .or_else(|| action.strip_prefix("inline-attachment:"))?;
    if mime.starts_with("image/") {
        Some("image")
    } else if mime.starts_with("audio/") {
        Some("audio")
    } else if mime.starts_with("video/") {
        Some("video")
    } else {
        None
    }
}

fn show(weak: &slint::Weak<OrbitChat>, value: Dialog) {
    let _ = weak.upgrade_in_event_loop(move |app| {
        if app.get_settings_open()
            && matches!(value.kind.as_str(), "audio-devices" | "camera-devices")
        {
            return;
        }
        crate::presentation::dialog(&app, value);
    });
}
fn scope(id: &str, kind: &str) -> Result<Scope, String> {
    let id = id
        .parse::<Uuid>()
        .map_err(|_| "Select a conversation or channel first")?;
    Ok(if kind == "channel" || kind == "voice_channel" {
        Scope::Channel(id)
    } else {
        Scope::Conversation(id)
    })
}
async fn upload_selected(
    selected: SelectedUpload,
    weak: &slint::Weak<OrbitChat>,
    api: &Arc<ApiClient>,
    commands: &mpsc::Sender<Command>,
    cancel: CancellationToken,
) -> Result<(), String> {
    if api.epoch() != selected.epoch {
        return Err("Transfer belongs to a previous account".into());
    }
    let current = api.clone();
    let upload_epoch = selected.epoch;
    let _ = weak.upgrade_in_event_loop(move |app| {
        if current.epoch() != upload_epoch {
            return;
        }
        app.set_uploading(true);
        app.set_upload_progress(0.);
        app.set_error("".into());
        app.set_dialog_title("".into());
    });
    let last = Arc::new(AtomicU64::new(0));
    let ui = weak.clone();
    let current = api.clone();
    let epoch = selected.epoch;
    let progress = Arc::new(move |bytes: u64, total: u64| {
        let percent = ((bytes as f64 / total.max(1) as f64) * 100.).clamp(0., 100.) as u64;
        if last.swap(percent, Ordering::SeqCst) == percent {
            return;
        }
        let current = current.clone();
        let _ = ui.upgrade_in_event_loop(move |app| {
            if current.epoch() == epoch {
                app.set_upload_progress(percent as f32 / 100.);
            }
        });
    });
    let mut attempt = selected.attempt.lock().await;
    let uploaded = api
        .resume_upload(
            UploadFile {
                path: &selected.path,
                content_type: &selected.mime,
                purpose: &selected.purpose,
                scope: selected.scope,
            },
            &mut attempt,
            cancel.clone(),
            progress,
        )
        .await
        .map_err(|error| error.message)?;
    if api.epoch() != epoch || cancel.is_cancelled() {
        return Err("Upload cancelled".into());
    }
    if let Some(scope) = selected.scope {
        commands
            .send(Command::AttachmentReady {
                upload: uploaded.id,
                scope,
                epoch,
            })
            .await
            .map_err(|_| "Application stopped")?;
        if selected.purpose == "voice_message" {
            let current = api.clone();
            let _ = weak.upgrade_in_event_loop(move |app| {
                if current.epoch() == epoch && app.get_scope_id() == scope.id().to_string() {
                    app.invoke_send(app.get_draft());
                }
            });
        }
    } else {
        let _: serde_json::Value = api
            .mutate(
                reqwest::Method::PATCH,
                "users/me",
                Some(serde_json::json!({"avatar_upload_id":uploaded.id})),
            )
            .await
            .map_err(|error| error.message)?;
        let _ = commands.send(Command::Refresh).await;
    }
    let current = api.clone();
    let _ = weak.upgrade_in_event_loop(move |app| {
        if current.epoch() != epoch {
            return;
        }
        app.set_uploading(false);
        app.set_recording(false);
        app.set_dialog_title("".into());
    });
    Ok(())
}
async fn require_source(
    state: &mut Session,
    weak: &slint::Weak<OrbitChat>,
    api: &Arc<ApiClient>,
    source: &str,
) -> Result<(), String> {
    if state.sources.iter().any(|value| value == source) {
        return Ok(());
    }
    let (id, kind) = state.resource.clone().ok_or("Join a call first")?;
    let mut sources = state.sources.clone();
    sources.push(source.into());
    join(state, api, id, &kind, weak.clone(), sources).await
}
async fn media_action(
    state: &mut Session,
    weak: &slint::Weak<OrbitChat>,
    api: &Arc<ApiClient>,
    commands: &mpsc::Sender<Command>,
    event: (&str, &str, &str, u64, IntentStamp),
    _cancel: CancellationToken,
) -> Result<(), String> {
    let (action, id, kind, epoch, intent) = event;
    if state.synthetic_output
        && !(preview_kind(action).is_some()
            || action.starts_with("seek:")
            || action.starts_with("volume:")
            || matches!(
                action,
                "record-voice"
                    | "notify"
                    | "join"
                    | "leave-call"
                    | "logout"
                    | "logout-all"
                    | "toggle-microphone"
                    | "toggle-camera"
                    | "select-camera"
                    | "select-device"
                    | "Preview recording"
                    | "Send recording"
                    | "Cancel recording"
                    | "Cancel upload"
                    | "Retry upload"
                    | "cancel-context"
                    | "close-player"
                    | "play"
                    | "pause"
                    | "refresh-codecs"
                    | "apply-preferences"
                    | "drop-attachment"
                    | "expand-player"
                    | "collapse-player"
                    | "close-devices"
                    | "Start local microphone test"
                    | "Stop local microphone test"
            ))
    {
        return Err("Physical device actions are disabled in synthetic verification".into());
    }
    match action {
        "apply-preferences" => {
            if let Some(call) = &state.call {
                call.apply_preferences(&state.preferences)?;
            }
            if let Some(test) = &state.mic_test {
                test.volumes(
                    state.preferences.input_volume,
                    state.preferences.output_volume,
                );
                test.noise_suppression(state.preferences.noise_suppression);
            }
        }
        "refresh-codecs" => {
            let codecs = tokio::task::spawn_blocking(orbitchat::media::video::codec_support)
                .await
                .map_err(|_| "Video codec query failed")?;
            let current = api.clone();
            let _ = weak.upgrade_in_event_loop(move |app| {
                if current.epoch() != epoch { return; }
                let names = codecs.iter().map(|codec| slint::SharedString::from(format!("{}{}", codec.label, if codec.can_encode { "" } else { " · encoder unavailable" }))).collect::<Vec<_>>();
                app.set_video_codec_labels(slint::ModelRc::new(slint::VecModel::from(names)));
                let available = codecs.iter().filter(|codec| codec.can_encode).map(|codec| codec.label).collect::<Vec<_>>().join(", ");
                app.set_video_codec_status(format!("Encoders in this runtime: {available}. Unavailable preferences are kept, but cannot be published on this device.").into());
            });
        }
        "refresh-settings-devices" => {
            refresh_settings_devices(state, weak, api).await?;
        }
        "notify" => {
            state
                .sound_control
                .as_ref()
                .ok_or("Notification controller unavailable")?
                .notify();
        }
        "Start local microphone test" => {
            let request = state
                .mic_control
                .as_ref()
                .map(MicTestControl::current)
                .unwrap_or_else(|| MicTestRequest {
                    generation: 0,
                    epoch,
                    start: true,
                    cancel: CancellationToken::new(),
                });
            if !request.start
                || request.cancel.is_cancelled()
                || (!id.is_empty() && id.parse::<u64>().ok() != Some(request.generation))
            {
                return Ok(());
            }
            if state.call.is_some() || state.joining.load(Ordering::SeqCst) {
                return Err(
                    "Leave or cancel the call before starting the local microphone test".into(),
                );
            }
            state.mic_test.take();
            state.mic_generation = request.generation;
            let input = state.preferences.input_device.clone();
            let output = state.preferences.output_device.clone();
            let input_volume = state.preferences.input_volume;
            let output_volume = state.preferences.output_volume;
            let noise_suppression = state.preferences.noise_suppression;
            let startup_cancel = request.cancel.clone();
            let synthetic = state.synthetic_output;
            let startup = tokio::task::spawn_blocking(move || {
                MicTest::start_cancellable_with_noise(
                    synthetic,
                    input.as_deref(),
                    output.as_deref(),
                    input_volume,
                    output_volume,
                    startup_cancel,
                    noise_suppression,
                )
            });
            let result = tokio::select! {
                biased;
                _ = request.cancel.cancelled() => return Ok(()),
                result = startup => result.map_err(|_| "Local microphone test failed")?,
            };
            if request.cancel.is_cancelled() {
                return Ok(());
            }
            let monitor = result?;
            if state.joining.load(Ordering::SeqCst) {
                request.cancel.cancel();
                return Err("Call setup cancelled the local microphone test".into());
            }
            state.mic_test = Some(monitor);
            let current = api.clone();
            let control = state.mic_control.clone();
            let _ = weak.upgrade_in_event_loop(move |app| {
                if current.epoch() == epoch
                    && !request.cancel.is_cancelled()
                    && control.as_ref().is_none_or(|control| {
                        control.generation.load(Ordering::SeqCst) == request.generation
                    })
                {
                    app.set_mic_test_active(true);
                }
            });
        }
        "Stop local microphone test" | "close-devices" => {
            if let Some(control) = &state.mic_control {
                control.request(false, epoch);
            }
            state.mic_test.take();
            let _ = weak.upgrade_in_event_loop(|app| {
                app.set_input_level(0.);
                app.set_mic_test_active(false);
            });
        }
        "camera-devices" => {
            refresh_settings_devices(state, weak, api).await?;
            let rows = tokio::task::spawn_blocking(|| {
                let mut rows = vec![serde_json::json!({"id":"","name":"System default"})];
                rows.extend(
                    orbitchat::media::audio::list_devices("camera")?
                        .into_iter()
                        .map(|device| serde_json::json!({"id":device.id,"name":device.name})),
                );
                Ok::<_, String>(rows)
            })
            .await
            .map_err(|_| "Camera enumeration failed")??;
            show(weak, Dialog { title:"Cameras".into(),kind:"camera-devices".into(),description:"Selecting a camera saves the device. Start the camera from the call controls.".into(),rows,..Default::default() });
        }
        "select-camera" => {
            let active = state.camera.is_some();
            state.camera_generation.fetch_add(1, Ordering::SeqCst);
            let current = api.clone();
            let generation = state.camera_generation.clone();
            let stamp = generation.load(Ordering::SeqCst);
            let screen_active = state.screen.is_some();
            let _ = weak.upgrade_in_event_loop(move |app| {
                if current.epoch() != epoch || generation.load(Ordering::SeqCst) != stamp {
                    return;
                }
                app.set_camera_on(false);
                if !screen_active {
                    app.set_local_video_visible(false);
                    app.set_local_video_image(Default::default());
                }
            });
            if let Some(camera) = state.camera.take() {
                camera.close().await;
            }
            if !state.synthetic_output {
                orbitchat::media::audio::validate_device("camera", id)?;
            }
            if active {
                let callback = frames(
                    weak.clone(),
                    api.clone(),
                    epoch,
                    state.camera_generation.clone(),
                    FrameTarget::Local,
                );
                state.camera = Some(
                    Publisher::camera_with_preferences(
                        state.call.as_ref().ok_or("Call unavailable")?.room.clone(),
                        state.synthetic_output,
                        (!id.is_empty()).then_some(id),
                        callback,
                        &state.preferences.camera_quality,
                        &state.preferences.video_codec,
                    )
                    .await?,
                );
            }
            state.preferences.camera_device = (!id.is_empty()).then(|| id.into());
            let id = id.to_owned();
            let current = api.clone();
            let generation = state.camera_generation.clone();
            let stamp = generation.load(Ordering::SeqCst);
            let active = state.camera.is_some();
            let _ = weak.upgrade_in_event_loop(move |app| {
                if current.epoch() != epoch {
                    return;
                }
                // The single-flight selection was accepted for this account.
                // A later call leave/toggle only invalidates its preview, not
                // persistence or completion of the accepted dropdown request.
                app.set_error("".into());
                app.set_device_selection_pending(false);
                app.invoke_preference_device("camera".into(), id.clone().into());
                app.set_camera_device_index(crate::settings::device_index(
                    app.get_camera_devices(),
                    &id,
                ));
                if generation.load(Ordering::SeqCst) != stamp {
                    return;
                }
                app.set_camera_on(active);
                app.set_local_video_visible(active);
                app.set_dialog_title("".into());
            });
        }
        "join" => {
            let call_intent = state.call_intent_generation.clone();
            if call_intent.load(Ordering::SeqCst) != intent.call {
                return Ok(());
            }
            let id = id.parse::<Uuid>().map_err(|_| "Invalid call resource")?;
            if state
                .resource
                .as_ref()
                .is_some_and(|resource| resource.0 == id && resource.1 == kind)
            {
                return Ok(());
            }
            state.joining.store(true, Ordering::SeqCst);
            let _ = weak.upgrade_in_event_loop(|app| {
                app.set_call_error("".into());
                app.set_call_status("connecting".into());
            });
            let result = join(
                state,
                api,
                id,
                kind,
                weak.clone(),
                vec!["microphone".into()],
            )
            .await;
            state.joining.store(false, Ordering::SeqCst);
            if let Err(error) = result {
                if kind == "direct_call"
                    && let Some(call) = state.join_attempt
                {
                    // Queue recovery before enabling the explicit retry UI.
                    let _ = commands
                        .send(Command::MediaJoinFailed {
                            resource: id,
                            epoch,
                            call,
                        })
                        .await;
                }
                let message = error.clone();
                let current = api.clone();
                let attempt = state.join_attempt;
                let _ = weak.upgrade_in_event_loop(move |app| {
                    if current.epoch() != epoch
                        || attempt.is_some_and(|call| {
                            app.get_call_attempt_id().as_str() != call.to_string()
                        })
                    {
                        return;
                    }
                    app.set_call_error(message.into());
                    app.set_call_status("idle".into());
                    app.set_native_call_scope_id("".into());
                    app.set_native_call_server_id("".into());
                    app.set_call_quality("Not in a call".into());
                    app.set_mic_test_active(false);
                    app.set_input_level(0.);
                });
                return Err(error);
            }
            let current = api.clone();
            let attempt = state.join_attempt;
            let _ = weak.upgrade_in_event_loop(move |app| {
                if current.epoch() != epoch
                    || call_intent.load(Ordering::SeqCst) != intent.call
                    || attempt
                        .is_some_and(|call| app.get_call_attempt_id().as_str() != call.to_string())
                {
                    return;
                }
                app.set_call_status("connected".into());
            });
        }
        "leave-call" | "logout" | "logout-all" => {
            state.joining.store(false, Ordering::SeqCst);
            leave(state).await;
            state.join_attempt = None;
            if action.starts_with("logout") {
                state.pending_uploads.clear();
                state.player_generation.fetch_add(1, Ordering::SeqCst);
                state.player.take();
                state.file.take();
                state.recording.take();
                state.record_file.take();
                state.finalized.take();
                state.retry.take();
            }
            let signing_out = action.starts_with("logout");
            let uploading = state.upload_job.is_some();
            let current = api.clone();
            let call_intent = state.call_intent_generation.clone();
            let call_stamp = intent.call;
            let _ = weak.upgrade_in_event_loop(move |app| {
                if current.epoch() != epoch
                    || (!signing_out && call_intent.load(Ordering::SeqCst) != call_stamp)
                {
                    return;
                }
                app.set_call_status("idle".into());
                app.set_native_call_scope_id("".into());
                app.set_native_call_server_id("".into());
                app.set_call_quality("Not in a call".into());
                app.set_mic_test_active(false);
                app.set_call_video_visible(false);
                app.set_call_video_image(Default::default());
                app.set_microphone_on(false);
                app.set_camera_on(false);
                app.set_sharing_screen(false);
                app.set_local_video_visible(false);
                app.set_local_video_image(Default::default());
                if signing_out {
                    clear_player_view(&app);
                    app.set_recording(false);
                    app.set_uploading(false);
                    clear_download_view(&app);
                } else {
                    app.set_uploading(uploading);
                }
            });
        }
        "toggle-microphone" => {
            let muted = !state.muted;
            let effective_mute = state.reassert_audio_gate(muted)?;
            state.muted = muted;
            let active = state.call.is_some() && !effective_mute;
            let _ = weak.upgrade_in_event_loop(move |app| {
                app.set_microphone_on(active);
                app.set_microphone_muted(muted);
            });
        }
        "toggle-camera" => {
            state.camera_generation.fetch_add(1, Ordering::SeqCst);
            if let Some(camera) = state.camera.take() {
                camera.close().await;
            } else {
                require_source(state, weak, api, "camera").await?;
                let callback = frames(
                    weak.clone(),
                    api.clone(),
                    epoch,
                    state.camera_generation.clone(),
                    FrameTarget::Local,
                );
                state.camera = Some(
                    Publisher::camera_with_preferences(
                        state.call.as_ref().ok_or("Call unavailable")?.room.clone(),
                        state.synthetic_output,
                        state.preferences.camera_device.as_deref(),
                        callback,
                        &state.preferences.camera_quality,
                        &state.preferences.video_codec,
                    )
                    .await?,
                );
            }
            let active = state.camera.is_some();
            let current = api.clone();
            let generation = state.camera_generation.clone();
            let stamp = generation.load(Ordering::SeqCst);
            let _ = weak.upgrade_in_event_loop(move |app| {
                if current.epoch() != epoch || generation.load(Ordering::SeqCst) != stamp {
                    return;
                }
                app.set_camera_on(active);
                app.set_local_video_visible(active);
                if !active {
                    app.set_local_video_image(Default::default());
                }
            });
        }
        "screen-share" | "share-source" => {
            if action == "screen-share"
                && let Some(screen) = state.screen.take()
            {
                state.screen_generation.fetch_add(1, Ordering::SeqCst);
                screen.close().await;
                let _ = weak.upgrade_in_event_loop(|app| {
                    app.set_sharing_screen(false);
                    app.set_local_video_visible(false);
                    app.set_local_video_image(Default::default());
                });
                return Ok(());
            }
            let portal = orbitchat::media::screen_policy::current(false)
                == orbitchat::media::screen_policy::Route::Portal;
            if action == "screen-share" && !portal {
                let preferred = state.preferences.screen_source_preference.clone();
                let sources=tokio::task::spawn_blocking(move||{
                    let mut sources=Publisher::screen_sources(false)?.into_iter().map(|(id,title)|serde_json::json!({"id":format!("screen:{id}"),"name":format!("Screen: {title}")})).collect::<Vec<_>>();
                    sources.extend(Publisher::screen_sources(true)?.into_iter().map(|(id,title)|serde_json::json!({"id":format!("window:{id}"),"name":format!("Window: {title}")})));
                    sources.retain(|source| preferred=="ask" || source["id"].as_str().is_some_and(|id|id.starts_with(&format!("{preferred}:"))));
                    Ok::<_,String>(sources)
                }).await.map_err(|_|"Source picker failed")??;
                show(weak,Dialog{title:"Choose a screen or window".into(),kind:"screen-picker".into(),description:"Sharing starts after choosing a source. On Wayland the system portal asks for consent.".into(),rows:sources,..Default::default()});
                return Ok(());
            }
            let (window, selected) = if portal {
                (false, None)
            } else {
                let (kind, value) = id.split_once(':').ok_or("Invalid share source")?;
                (
                    kind == "window",
                    Some(value.parse::<u64>().map_err(|_| "Invalid share source")?),
                )
            };
            require_source(state, weak, api, "screen_share").await?;
            state.screen_generation.fetch_add(1, Ordering::SeqCst);
            let callback = frames(
                weak.clone(),
                api.clone(),
                epoch,
                state.screen_generation.clone(),
                FrameTarget::Local,
            );
            state.screen = Some(
                Publisher::screen_with_bitrate_preferences(
                    state.call.as_ref().ok_or("Call unavailable")?.room.clone(),
                    window,
                    selected,
                    callback,
                    &state.preferences.screen_quality,
                    &state.preferences.video_codec,
                    state.preferences.screen_video_bitrate_kbps,
                )
                .await?,
            );
            let _ = weak.upgrade_in_event_loop(|app| {
                app.set_sharing_screen(true);
                app.set_local_video_visible(true);
                app.set_dialog_title("".into());
            });
        }
        "record-voice" => {
            let synthetic = state.synthetic_output;
            if let Some(recording) = state.recording.take() {
                state.finalized = Some(
                    tokio::task::spawn_blocking(move || recording.finalize(synthetic))
                        .await
                        .map_err(|_| "Recording finalization failed")??,
                );
                let _ = weak.upgrade_in_event_loop(|app| app.set_recording(false));
                show(weak,Dialog{title:"Voice message ready".into(),kind:"voice-preview".into(),description:"Preview uses the finalized recording. Sending attaches it to the original conversation.".into(),actions:vec!["Preview recording".into(),"Send recording".into(),"Cancel recording".into()],..Default::default()});
            } else {
                state.record_scope = Some(scope(id, kind)?);
                state.finalized = None;
                let path = tempfile::Builder::new()
                    .suffix(".ogg")
                    .tempfile()
                    .map_err(|_| "Private recording staging failed")?
                    .into_temp_path();
                let destination = path.to_path_buf();
                let device = state.preferences.input_device.clone();
                state.recording = Some(
                    tokio::task::spawn_blocking(move || {
                        Recording::start(destination, synthetic, device.as_deref())
                    })
                    .await
                    .map_err(|_| "Recording could not start")??,
                );
                state.record_file = Some(path);
                let _ = weak.upgrade_in_event_loop(|app| app.set_recording(true));
            }
        }
        "Preview recording" => {
            let record = state.finalized.as_ref().ok_or("No finalized recording")?;
            state.player_generation.fetch_add(1, Ordering::SeqCst);
            state.player_error = None;
            state.player = Some(Playback::open_with_output(
                &record.path,
                state.synthetic_output,
                state.preferences.output_device.as_deref(),
                frames(
                    weak.clone(),
                    api.clone(),
                    epoch,
                    state.player_generation.clone(),
                    FrameTarget::Player,
                ),
            )?);
            state
                .player
                .as_ref()
                .unwrap()
                .volume(state.playback_volume.unwrap_or(1.));
            state.player.as_ref().unwrap().play()?;
            let _ = weak.upgrade_in_event_loop(|app| {
                app.set_media_image(Default::default());
                app.set_media_status("Voice preview".into());
                app.set_media_kind("audio".into());
                app.set_media_state("loading".into());
                app.set_media_error("".into());
                app.set_media_open(true);
            });
        }
        "Send recording" => {
            if state.upload_job.is_some() || !state.pending_uploads.is_empty() {
                return Err("A file is already uploading; finish or cancel it first".into());
            }
            let record = state.finalized.as_ref().ok_or("No finalized recording")?;
            state.player.take();
            state.retry = Some(SelectedUpload {
                path: record.path.clone(),
                mime: record.content_type.clone(),
                purpose: "voice_message".into(),
                scope: state.record_scope,
                epoch,
                attempt: Default::default(),
            });
            transfers::start_upload(state, weak, api, commands)?;
        }
        "Cancel recording" | "Cancel upload" | "cancel-context" => {
            state.upload_job.take();
            state.pending_uploads.clear();
            state.preview_job.take();
            state.player_generation.fetch_add(1, Ordering::SeqCst);
            state.player.take();
            state.file.take();
            state.player_error = None;
            let _ = weak.upgrade_in_event_loop(|app| clear_player_view(&app));
            state.recording.take();
            state.finalized.take();
            state.record_file.take();
            state.record_scope = None;
            state.retry = None;
            let _ = weak.upgrade_in_event_loop(|app| {
                app.set_recording(false);
                app.set_uploading(false);
                app.set_dialog_title("".into());
            });
        }
        "Retry upload" => transfers::start_upload(state, weak, api, commands)?,
        "attach" | "avatar-upload" | "drop-attachment" => {
            if action != "drop-attachment"
                && (state.upload_job.is_some() || !state.pending_uploads.is_empty())
            {
                return Err("A file is already uploading; finish or cancel it first".into());
            }
            let (path, target) = if action == "drop-attachment" {
                let (scope_kind, resource) = kind.split_once(':').ok_or("Invalid drop target")?;
                (
                    std::path::PathBuf::from(id),
                    Some(scope(resource, scope_kind)?),
                )
            } else {
                let Some(file) = rfd::AsyncFileDialog::new().pick_file().await else {
                    return Ok(());
                };
                (
                    file.path().to_path_buf(),
                    if action == "avatar-upload" {
                        None
                    } else {
                        Some(scope(id, kind)?)
                    },
                )
            };
            if !tokio::fs::metadata(&path)
                .await
                .map_err(|_| "Selected file cannot be read")?
                .is_file()
            {
                return Err("Drop a regular file rather than a directory".into());
            }
            let mime = selected_attachment_mime(&path).await?;
            if action == "drop-attachment"
                && (api.epoch() != epoch
                    || state.upload_intent_generation.load(Ordering::SeqCst) != intent.upload)
            {
                return Ok(());
            }
            if action == "avatar-upload" && !["image/png", "image/jpeg"].contains(&mime) {
                return Err("Choose a PNG or JPEG avatar".into());
            }
            let selected = SelectedUpload {
                path,
                mime: mime.into(),
                purpose: if action == "avatar-upload" {
                    "avatar"
                } else {
                    "attachment"
                }
                .into(),
                scope: target,
                epoch,
                attempt: Default::default(),
            };
            if action == "drop-attachment" {
                transfers::queue_upload(state, weak, api, commands, selected)?;
            } else {
                state.retry = Some(selected);
                transfers::start_upload(state, weak, api, commands)?;
            }
        }
        "expand-player" => {
            let _ = weak.upgrade_in_event_loop(|app| app.set_media_inline(false));
        }
        "collapse-player" => {
            let _ = weak.upgrade_in_event_loop(|app| app.set_media_inline(true));
        }
        "close-player" => {
            state.preview_job.take();
            state.player_generation.fetch_add(1, Ordering::SeqCst);
            state.player.take();
            state.file.take();
            state.player_error = None;
            let _ = weak.upgrade_in_event_loop(|app| clear_player_view(&app));
        }
        "play" => {
            state.player.as_ref().ok_or("No active player")?.play()?;
            acknowledge_transport(state, weak, api, epoch, id, "playing");
        }
        "pause" => {
            state.player.as_ref().ok_or("No active player")?.pause()?;
            acknowledge_transport(state, weak, api, epoch, id, "paused");
        }
        "audio-devices" => {
            refresh_settings_devices(state, weak, api).await?;
            let rows=tokio::task::spawn_blocking(||{
                let mut rows=Vec::new();
                for kind in ["input", "output"] {
                    rows.push(serde_json::json!({"id":format!("{kind}:"),"name":format!("{kind}: System default")}));
                    rows.extend(orbitchat::media::audio::list_devices(kind)?.into_iter().map(|device|serde_json::json!({"id":format!("{kind}:{}",device.id),"name":format!("{kind}: {}",device.name)})));
                }
                Ok::<_,String>(rows)
            }).await.map_err(|_|"Device enumeration failed")??;
            show(weak,Dialog{title:"Audio devices".into(),kind:"audio-devices".into(),description:"Selecting a device applies it to the call and saves the choice. Refresh the list after connecting a device.".into(),actions:vec!["Refresh devices".into(),"Start local microphone test".into(),"Stop local microphone test".into()],rows,..Default::default()});
        }
        "select-device" => {
            let (kind, device) = id.split_once(':').ok_or("Invalid device choice")?;
            if !state.synthetic_output {
                orbitchat::media::audio::validate_device(kind, device)?;
            }
            state.mic_test.take();
            let _ = weak.upgrade_in_event_loop(|app| {
                app.set_mic_test_active(false);
                app.set_input_level(0.);
            });
            if let Some(call) = &state.call {
                let selection = call.select_device(kind, device);
                // Reassert even after a failed switch. Only an accepted switch
                // with a safe gate may update the account's saved preference.
                let gate = state.reassert_audio_gate(state.muted);
                selection?;
                gate?;
            }
            match kind {
                "input" => {
                    state.preferences.input_device = (!device.is_empty()).then(|| device.into())
                }
                "output" => {
                    state.preferences.output_device = (!device.is_empty()).then(|| device.into())
                }
                _ => return Err("Invalid audio device".into()),
            }
            let kind = kind.to_owned();
            let device = device.to_owned();
            let current = api.clone();
            let _ = weak.upgrade_in_event_loop(move |app| {
                if current.epoch() != epoch {
                    return;
                }
                app.set_error("".into());
                app.invoke_preference_device(kind.clone().into(), device.clone().into());
                app.set_device_selection_pending(false);
                if kind == "input" {
                    app.set_input_device_index(crate::settings::device_index(
                        app.get_input_devices(),
                        &device,
                    ));
                }
                if kind == "output" {
                    app.set_output_device_index(crate::settings::device_index(
                        app.get_output_devices(),
                        &device,
                    ));
                }
                app.set_dialog_title("".into());
            });
        }
        value if value == "save-attachment" || value.starts_with("download-attachment:") => {
            transfers::start_download(
                state,
                weak,
                api,
                id.parse::<Uuid>().map_err(|_| "Invalid attachment")?,
                kind,
                epoch,
            )?
        }
        value if value.starts_with("attachment:") || value.starts_with("inline-attachment:") => {
            transfers::start_preview(state, weak, api, value, id, kind, epoch)?;
        }
        value if value.starts_with("seek:") => {
            if let Some(player) = &state.player {
                player.seek(value[5..].parse().map_err(|_| "Invalid seek position")?)?
            }
        }
        value if value.starts_with("volume:") => {
            let volume: f64 = value[7..].parse().map_err(|_| "Invalid volume")?;
            if !volume.is_finite() {
                return Err("Invalid volume".into());
            }
            state.playback_volume = Some(volume.clamp(0., 1.));
            if let Some(player) = &state.player {
                player.volume(volume)
            }
        }
        _ => {}
    }
    Ok(())
}
struct SharedBody(Arc<Vec<u8>>);
impl AsRef<[u8]> for SharedBody {
    fn as_ref(&self) -> &[u8] {
        self.0.as_slice()
    }
}
fn decode_image<T: AsRef<[u8]>>(bytes: T, width: u32, height: u32) -> Result<Frame, String> {
    decode_image_reader(std::io::Cursor::new(bytes), width, height)
}
fn decode_image_reader<R: std::io::BufRead + std::io::Seek>(
    source: R,
    width: u32,
    height: u32,
) -> Result<Frame, String> {
    let mut reader = image::ImageReader::new(source)
        .with_guessed_format()
        .map_err(|_| "Image format not supported")?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let image = reader
        .decode()
        .map_err(|_| "Image exceeds decoding limits or is damaged")?
        .thumbnail(width, height)
        .to_rgba8();
    Ok(Frame {
        width: image.width(),
        height: image.height(),
        rgba: image.into_raw(),
        timestamp_us: 0,
    })
}

#[derive(Default)]
struct PreviewCache {
    scope: (u64, u64),
    frames: std::collections::HashMap<(Uuid, bool), Arc<Frame>>,
    pending: std::collections::HashSet<(Uuid, bool)>,
    failed: std::collections::HashSet<(Uuid, bool)>,
    order: std::collections::VecDeque<(Uuid, bool)>,
}
fn loading_progress(
    weak: slint::Weak<OrbitChat>,
    api: Arc<ApiClient>,
    assets: crate::media_assets::MediaAssets,
    epoch: u64,
    generation: u64,
    id: Option<Uuid>,
    player: Arc<AtomicU64>,
) -> Arc<dyn Fn(u64, Option<u64>) + Send + Sync> {
    let player_stamp = player.load(Ordering::SeqCst);
    Arc::new(move |received, total| {
        let ratio = total
            .filter(|value| *value > 0)
            .map(|value| (received as f32 / value as f32).min(1.))
            .unwrap_or(-1.);
        let text = if let Some(total) = total {
            format!(
                "Loading {:.1} / {:.1} MB",
                received as f64 / 1048576.,
                total as f64 / 1048576.
            )
        } else {
            format!("Loading {:.1} MB", received as f64 / 1048576.)
        };
        let api = api.clone();
        let assets = assets.clone();
        let player = player.clone();
        let _ = weak.upgrade_in_event_loop(move |app| {
            if api.epoch() != epoch || assets.generation() != generation {
                return;
            }
            if let Some(id) = id {
                let model = app.get_messages();
                for index in 0..model.row_count() {
                    if let Some(row) = model.row_data(index) {
                        for item in 0..row.attachments.row_count() {
                            if let Some(mut attachment) = row.attachments.row_data(item)
                                && attachment.id == id.to_string()
                            {
                                attachment.preview_progress = ratio;
                                attachment.preview_text = text.clone().into();
                                row.attachments.set_row_data(item, attachment);
                            }
                        }
                    }
                }
            } else if player.load(Ordering::SeqCst) == player_stamp
                && app.get_media_state() == "loading"
            {
                app.set_media_load_progress(ratio);
                app.set_media_load_text(text.into());
            }
        });
    })
}
type PreviewRequest = (Uuid, u64, bool, bool, u64);

async fn image_worker(
    receiver: Arc<tokio::sync::Mutex<mpsc::Receiver<PreviewRequest>>>,
    weak: slint::Weak<OrbitChat>,
    api: Arc<ApiClient>,
    stop: CancellationToken,
    assets: crate::media_assets::MediaAssets,
    cache: Arc<Mutex<PreviewCache>>,
    retries: mpsc::Sender<PreviewRequest>,
) {
    loop {
        let account_cancel = api.cancel_token().await;
        let view_cancel = assets.token();
        let request = tokio::select! {
            _=stop.cancelled()=>break,
            _=account_cancel.cancelled()=>continue,
            _=view_cancel.cancelled()=>continue,
            value=async {receiver.lock().await.recv().await}=>value,
        };
        let Some((id, epoch, retry, video, generation)) = request else {
            break;
        };
        if epoch != api.epoch() || generation != assets.generation() {
            continue;
        }
        let key = (id, video);
        let (frame, failed) = {
            let mut state = cache.lock().unwrap();
            if state.scope != (epoch, generation) {
                *state = PreviewCache {
                    scope: (epoch, generation),
                    ..Default::default()
                };
            }
            if retry {
                state.failed.remove(&key);
            }
            let failed = state.failed.contains(&key)
                || state.failed.len() >= 128 && !state.frames.contains_key(&key);
            let frame = state.frames.get(&key).cloned();
            if !failed && frame.is_none() && !state.pending.insert(key) {
                continue;
            }
            (frame, failed)
        };
        if failed {
            thumbnail_state(&weak, &api, &assets, generation, id, epoch, "error");
            continue;
        }
        let frame = if let Some(frame) = frame {
            frame
        } else {
            thumbnail_state(&weak, &api, &assets, generation, id, epoch, "loading");
            let limit = if video {
                100 * 1024 * 1024
            } else {
                25 * 1024 * 1024
            };
            let progress = loading_progress(
                weak.clone(),
                api.clone(),
                assets.clone(),
                epoch,
                generation,
                Some(id),
                Arc::new(AtomicU64::new(0)),
            );
            let loaded = tokio::select! {
                _=stop.cancelled()=>break,
                _=account_cancel.cancelled()=>continue,
                _=view_cancel.cancelled()=>continue,
                value=assets.load_with_limit(id,crate::media_assets::Priority::Preview,limit,view_cancel.clone(),progress)=>value,
            };
            if loaded
                .as_ref()
                .err()
                .is_some_and(|error| crate::media_assets::was_preempted(error))
            {
                if assets.generation() == generation && api.epoch() == epoch {
                    cache.lock().unwrap().pending.remove(&key);
                    thumbnail_state(&weak, &api, &assets, generation, id, epoch, "queued");
                    let _ = assets.wait_for_foreground(view_cancel.clone()).await;
                    tokio::select! {
                        _=stop.cancelled()=>break,
                        _=view_cancel.cancelled()=>continue,
                        _=account_cancel.cancelled()=>continue,
                        _=tokio::time::sleep(std::time::Duration::from_millis(150))=>{},
                    }
                    if let Err(tokio::sync::mpsc::error::TrySendError::Full(request)) =
                        retries.try_send((id, epoch, false, video, generation))
                    {
                        let retry_queue = retries.clone();
                        let ending = stop.clone();
                        let view = view_cancel.clone();
                        tokio::spawn(async move {
                            tokio::select! {
                                _=ending.cancelled()=>{}, _=view.cancelled()=>{}, _=retry_queue.send(request)=>{},
                            }
                        });
                    }
                }
                continue;
            }
            let frame = if let Ok(bytes) = loaded {
                thumbnail_state(&weak, &api, &assets, generation, id, epoch, "decoding");
                let cancelled = view_cancel.child_token();
                let decoder_cancel = cancelled.clone();
                let operation = tokio::task::spawn_blocking(move || {
                    if video {
                        let file = tempfile::Builder::new()
                            .suffix(".video")
                            .tempfile()
                            .map_err(|_| "Private preview staging failed".to_owned())?;
                        std::fs::write(file.path(), bytes.as_slice())
                            .map_err(|_| "Private preview staging failed".to_owned())?;
                        drop(bytes);
                        orbitchat::media::pipeline::video_thumbnail(file.path(), &cancelled)
                    } else {
                        decode_image(SharedBody(bytes), 256, 256)
                    }
                });
                tokio::select! {
                    _=stop.cancelled()=>{decoder_cancel.cancel();break;},
                    _=account_cancel.cancelled()=>{decoder_cancel.cancel();continue;},
                    _=view_cancel.cancelled()=>continue,
                    decoded=operation=>decoded.ok().and_then(Result::ok),
                }
            } else {
                None
            };
            if api.epoch() != epoch || assets.generation() != generation {
                continue;
            }
            let mut state = cache.lock().unwrap();
            state.pending.remove(&key);
            let Some(frame) = frame else {
                if state.failed.len() < 128 {
                    state.failed.insert(key);
                }
                drop(state);
                thumbnail_state(&weak, &api, &assets, generation, id, epoch, "error");
                continue;
            };
            let frame = Arc::new(frame);
            state.frames.insert(key, frame.clone());
            state.order.push_back(key);
            while state.frames.len() > 32 {
                if let Some(old) = state.order.pop_front() {
                    state.frames.remove(&old);
                }
            }
            frame
        };
        let current = api.clone();
        let current_assets = assets.clone();
        let key = id.to_string();
        let _ = weak.upgrade_in_event_loop(move |app| {
            if current.epoch() != epoch || current_assets.generation() != generation {
                return;
            }
            let pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                &frame.rgba,
                frame.width,
                frame.height,
            );
            let image = slint::Image::from_rgba8(pixels);
            let avatar = orbitchat::avatar::as_image(frame.width, frame.height, &frame.rgba)
                .unwrap_or_default();
            if !video && app.get_user_avatar_key() == key {
                app.set_user_avatar(avatar.clone());
            }
            for model in [app.get_navigation(), app.get_friends(), app.get_members()] {
                for index in 0..model.row_count() {
                    if !video
                        && let Some(mut row) = model.row_data(index)
                        && row.avatar_key == key
                    {
                        row.avatar = avatar.clone();
                        model.set_row_data(index, row);
                    }
                }
            }
            let model = app.get_messages();
            for index in 0..model.row_count() {
                if let Some(mut row) = model.row_data(index) {
                    let mut changed = false;
                    if !video && row.avatar_key == key {
                        row.avatar = avatar.clone();
                        changed = true
                    }
                    if row.thumbnail_key == key {
                        row.thumbnail = image.clone();
                        row.thumbnail_state = "ready".into();
                        changed = true
                    }
                    for attachment_index in 0..row.attachments.row_count() {
                        if let Some(mut attachment) = row.attachments.row_data(attachment_index)
                            && attachment.id == key
                        {
                            attachment.poster = image.clone();
                            attachment.preview_state = "ready".into();
                            row.attachments.set_row_data(attachment_index, attachment);
                            changed = true;
                        }
                    }
                    if changed {
                        model.set_row_data(index, row);
                    }
                }
            }
        });
    }
}

fn thumbnail_state(
    weak: &slint::Weak<OrbitChat>,
    api: &Arc<ApiClient>,
    assets: &crate::media_assets::MediaAssets,
    generation: u64,
    id: Uuid,
    epoch: u64,
    state: &'static str,
) {
    use slint::Model;
    let current = api.clone();
    let current_assets = assets.clone();
    let key = id.to_string();
    let _ = weak.upgrade_in_event_loop(move |app| {
        if current.epoch() != epoch || current_assets.generation() != generation {
            return;
        }
        let model = app.get_messages();
        for index in 0..model.row_count() {
            if let Some(mut row) = model.row_data(index) {
                let mut changed = false;
                if row.thumbnail_key == key {
                    row.thumbnail_state = state.into();
                    changed = true;
                }
                for attachment_index in 0..row.attachments.row_count() {
                    if let Some(mut attachment) = row.attachments.row_data(attachment_index)
                        && attachment.id == key
                    {
                        attachment.preview_state = state.into();
                        row.attachments.set_row_data(attachment_index, attachment);
                        changed = true;
                    }
                }
                if changed {
                    model.set_row_data(index, row);
                }
            }
        }
    });
}

fn attachment_mime(path: &std::path::Path) -> Result<&'static str, String> {
    match path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "png" => Ok("image/png"),
        "jpg" | "jpeg" | "jpe" => Ok("image/jpeg"),
        "gif" => Ok("image/gif"),
        "pdf" => Ok("application/pdf"),
        "txt" | "log" | "md" => Ok("text/plain"),
        "ogg" | "opus" => Ok("audio/ogg"),
        "wav" | "wave" => Ok("audio/wav"),
        "mp3" => Ok("audio/mpeg"),
        "webm" => Ok("video/webm"),
        "mp4" | "m4v" => Ok("video/mp4"),
        // Arbitrary attachments are opaque downloads. The server still owns
        // authorization, integrity checks, quarantine and scan policy; no
        // extension grants inline rendering or execution privileges.
        _ => Ok("application/octet-stream"),
    }
}

fn webm_mime(header: &[u8]) -> &'static str {
    // An advisory declaration only: server MIME/track inspection is still
    // mandatory. Opus-only WebM needs the server's audio/webm declaration.
    if header.windows(6).any(|chunk| chunk == b"A_OPUS")
        && !header.windows(2).any(|chunk| chunk == b"V_")
    {
        "audio/webm"
    } else {
        "video/webm"
    }
}

async fn selected_attachment_mime(path: &std::path::Path) -> Result<&'static str, String> {
    let mime = attachment_mime(path)?;
    if mime != "video/webm" {
        return Ok(mime);
    }
    use tokio::io::AsyncReadExt;
    let file = tokio::fs::File::open(path)
        .await
        .map_err(|_| "Selected file cannot be read")?;
    let mut header = Vec::new();
    file.take(65_536)
        .read_to_end(&mut header)
        .await
        .map_err(|_| "File header cannot be read")?;
    Ok(webm_mime(&header))
}
