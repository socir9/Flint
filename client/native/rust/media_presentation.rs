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
use slint::ComponentHandle;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

#[cfg(test)]
#[path = "media_session_tests.rs"]
mod media_session_tests;

enum MediaCommand {
    Action(String, String, String, u64),
    Preferences(orbitchat::preferences::Preferences, u64),
    Shutdown,
}
pub struct MediaPresentation {
    sender: mpsc::Sender<MediaCommand>,
    task: tokio::task::JoinHandle<()>,
    stop: CancellationToken,
    images: tokio::task::JoinHandle<()>,
}
#[derive(Default)]
struct Session {
    synthetic_output: bool,
    account_epoch: u64,
    call: Option<Call>,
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
    call_generation: Arc<AtomicU64>,
    camera_generation: Arc<AtomicU64>,
    screen_generation: Arc<AtomicU64>,
    player_generation: Arc<AtomicU64>,
    record_file: Option<tempfile::TempPath>,
    finalized: Option<RecordedFile>,
    record_scope: Option<Scope>,
    retry: Option<SelectedUpload>,
    mic_test: Option<MicTest>,
}
impl Session {
    fn reassert_audio_gate(&self, manual_mute: bool) -> Result<bool, String> {
        // Share the immediate key-release lock, and read the latest watch value.
        // A slow device switch must not reopen a gate using an earlier held key.
        let track = self
            .transmit_track
            .lock()
            .map_err(|_| "Microphone gate unavailable")?;
        let (enabled, held) = self
            .transmit_state
            .as_ref()
            .map(|value| *value.borrow())
            .unwrap_or((self.ptt_enabled, self.ptt_held));
        let muted = manual_mute || (enabled && !held);
        if let Some(call) = &self.call {
            call.mute(muted)?;
        } else if let Some(track) = track.as_ref() {
            track.mute();
        }
        Ok(muted)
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
        let (sender, receiver) = mpsc::channel(32);
        let (image_sender, image_receiver) = mpsc::channel(32);
        let tx = sender.clone();
        let (transmit, transmit_rx) = tokio::sync::watch::channel((app.get_ptt_enabled(), false));
        let transmit_track = Arc::new(Mutex::new(None::<livekit::track::LocalAudioTrack>));
        let immediate = transmit_track.clone();
        let weak = app.as_weak();
        app.on_ptt_state_changed(move || {
            if let Some(app) = weak.upgrade() {
                // Publish release before acquiring the shared gate lock. If the
                // worker holds it, this callback mutes after its last reassertion.
                transmit.send_replace((app.get_ptt_enabled(), app.get_ptt_held()));
                if app.get_ptt_enabled()
                    && !app.get_ptt_held()
                    && let Ok(track) = immediate.lock()
                    && let Some(track) = track.as_ref()
                {
                    track.mute();
                }
            }
        });
        let stop = CancellationToken::new();
        let active = Arc::new(Mutex::new(CancellationToken::new()));
        let operation = active.clone();
        let session_api = api.clone();
        let handle = runtime.handle().clone();
        let commands_copy = commands.clone();
        let weak_ui = app.as_weak();
        app.on_media_action(move |action, id, kind| {
            if action == "cache-image" || action == "retry-image" {
                if let Ok(id) = id.parse::<Uuid>() {
                    let _ =
                        image_sender.try_send((id, session_api.epoch(), action == "retry-image"));
                }
                return;
            }
            if action == "cancel-upload" {
                if let Ok(token) = operation.lock() {
                    token.cancel();
                }
                return;
            }
            if action == "close-player" || action == "cancel-context" {
                if let Ok(token) = operation.lock() {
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
                    app.set_media_open(false);
                }
            }
            if let Some(app) = weak_ui.upgrade() {
                let preferences = orbitchat::preferences::Preferences {
                    input_device: (!app.get_input_device().is_empty())
                        .then(|| app.get_input_device().to_string()),
                    output_device: (!app.get_output_device().is_empty())
                        .then(|| app.get_output_device().to_string()),
                    camera_device: (!app.get_camera_device().is_empty())
                        .then(|| app.get_camera_device().to_string()),
                    ..Default::default()
                };
                let _ = tx.try_send(MediaCommand::Preferences(preferences, session_api.epoch()));
            }
            let _ = tx.try_send(MediaCommand::Action(
                action.to_string(),
                id.to_string(),
                kind.to_string(),
                session_api.epoch(),
            ));
        });
        let weak = app.as_weak();
        let images = runtime.spawn(image_worker(
            image_receiver,
            weak.clone(),
            api.clone(),
            stop.clone(),
        ));
        let preferences = orbitchat::preferences::Preferences {
            input_device: (!app.get_input_device().is_empty())
                .then(|| app.get_input_device().to_string()),
            output_device: (!app.get_output_device().is_empty())
                .then(|| app.get_output_device().to_string()),
            camera_device: (!app.get_camera_device().is_empty())
                .then(|| app.get_camera_device().to_string()),
            ..Default::default()
        };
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
                preferences,
                transmit_track,
                transmit_state,
                ptt_enabled,
                account_epoch,
                synthetic_output,
                ..Default::default()
            },
        ));
        Self {
            sender,
            task,
            stop,
            images,
        }
    }
    pub async fn shutdown(self) {
        self.stop.cancel();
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
                    FrameTarget::Player => app.set_media_image(slint::Image::from_rgba8(pixels)),
                }
            }
        });
    })
}
async fn leave(state: &mut Session) {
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
        publisher.close().await
    }
    if let Some(publisher) = state.screen.take() {
        publisher.close().await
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
    let muted = state
        .resource
        .as_ref()
        .is_some_and(|resource| resource.0 == id && resource.1 == kind)
        && state.muted;
    let refs = sources.iter().map(String::as_str).collect::<Vec<_>>();
    let epoch = api.epoch();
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
    let call = Call::join_with_mute(
        token,
        !state.synthetic_output,
        state.muted || state.ptt_enabled,
        callback,
    )
    .await?;
    if api.epoch() != epoch {
        let _ = call.close().await;
        return Err("Call cancelled by account change".into());
    }
    if let Ok(mut track) = state.transmit_track.lock() {
        *track = call.microphone_track();
    }
    state.call = Some(call);
    for (kind, device) in [
        ("input", state.preferences.input_device.as_deref()),
        ("output", state.preferences.output_device.as_deref()),
    ] {
        if let Some(device) = device
            && let Some(call) = &state.call
            && call.select_device(kind, device).is_err()
        {
            let _ = weak.upgrade_in_event_loop(|app| {
                app.set_error(
                    "A saved audio device is unavailable; the system default is active.".into(),
                )
            });
        }
    }
    state.resource = Some((id, kind.into()));
    state.sources = sources;
    let transmitting = !state.muted && !state.ptt_enabled;
    let current = api.clone();
    let generation = state.call_generation.clone();
    let stamp = generation.load(Ordering::SeqCst);
    let _ = weak.upgrade_in_event_loop(move |app| {
        if current.epoch() != epoch || generation.load(Ordering::SeqCst) != stamp {
            return;
        }
        app.set_microphone_on(transmitting);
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
            state.account_epoch = api.epoch();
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
                app.set_microphone_on(false);
                app.set_camera_on(false);
                app.set_sharing_screen(false);
            });
        }
        let account_cancel = api.cancel_token().await;
        let command = tokio::select! {
            biased;
            _=stop.cancelled()=>break,
            changed=transmit.changed()=>{
                if changed.is_err(){break;}
                (state.ptt_enabled,state.ptt_held) = *transmit.borrow_and_update();
                let gate=state.reassert_audio_gate(state.muted);
                if let Err(error)=gate{
                    state.muted=true;
                    state.ptt_held=false; if let Some(call)=&state.call{let _=call.mute(true);}
                    let _=weak.upgrade_in_event_loop(move|app|{app.set_microphone_on(false);app.set_error(error.into());});
                } else {
                    let active=state.call.is_some()&&!gate.unwrap_or(true);
                    let _=weak.upgrade_in_event_loop(move|app|app.set_microphone_on(active));
                }
                continue;
            },
            _=account_cancel.cancelled()=>{
                leave(&mut state).await;state.player_generation.fetch_add(1,Ordering::SeqCst);state.player.take();state.file.take();state.recording.take();state.record_file.take();state.finalized.take();state.retry.take();state.mic_test.take();
                let _=weak.upgrade_in_event_loop(|app|{app.invoke_ptt_reset();app.set_call_status("idle".into());app.set_call_video_visible(false);app.set_call_video_image(Default::default());clear_player_view(&app);app.set_local_video_image(Default::default());app.set_local_video_visible(false);app.set_input_level(0.);app.set_microphone_on(false);app.set_camera_on(false);app.set_sharing_screen(false);app.set_recording(false);app.set_uploading(false);});continue
            },
            _=tick.tick(),if state.player.is_some()||state.mic_test.is_some()||state.camera.is_some()||state.screen.is_some()=>{
                let camera_error=state.camera.as_ref().and_then(Publisher::error);let screen_error=state.screen.as_ref().and_then(Publisher::error);
                if let Some(error)=camera_error&&let Some(camera)=state.camera.take(){state.camera_generation.fetch_add(1,Ordering::SeqCst);camera.close().await;let _=weak.upgrade_in_event_loop(move|app|{app.set_camera_on(false);app.set_local_video_visible(false);app.set_local_video_image(Default::default());app.set_error(error.into());});}
                if let Some(error)=screen_error&&let Some(screen)=state.screen.take(){state.screen_generation.fetch_add(1,Ordering::SeqCst);screen.close().await;let _=weak.upgrade_in_event_loop(move|app|{app.set_sharing_screen(false);app.set_local_video_visible(false);app.set_local_video_image(Default::default());app.set_error(error.into());});}
                if let Some(test)=&state.mic_test{let level=test.level();let _=weak.upgrade_in_event_loop(move|app|app.set_input_level(level));}
                if let Some(player)=&state.player{
                    let position=player.position() as f32;let duration=player.duration() as f32;
                    if let Some(error)=player.error(){state.player_error=Some(error);}
                    let error=state.player_error.clone();let volume=player.volume_value() as f32;
                    let phase=if error.is_some(){"error"}else if player.playing(){"playing"}else if player.ready(){"paused"}else{"loading"};
                    let current=api.clone();let epoch=api.epoch();let generation=state.player_generation.clone();let stamp=generation.load(Ordering::SeqCst);
                    let _=weak.upgrade_in_event_loop(move|app|{if current.epoch()!=epoch||generation.load(Ordering::SeqCst)!=stamp{return;}app.set_media_position(position);app.set_media_duration(duration);app.set_media_volume(volume);app.set_media_state(phase.into());if let Some(error)=error{app.set_media_error(error.into());}});
                }
                continue
            },
            value=receiver.recv()=>value
        };
        if let Some(MediaCommand::Preferences(preferences, epoch)) = &command {
            if api.epoch() == *epoch {
                state.preferences = preferences.clone();
            }
            continue;
        }
        let Some(MediaCommand::Action(action, id, kind, epoch)) = command else {
            break;
        };
        if api.epoch() != epoch && !action.starts_with("logout") {
            continue;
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
            value=media_action(&mut state,&weak,&api,&commands,(&action,&id,&kind,epoch),cancel.clone())=>value
        };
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
            let preview = preview_kind(&action).is_some() || action == "Preview recording";
            if preview && cancel.is_cancelled() {
                continue;
            }
            let retry = state.retry.is_some();
            let current = api.clone();
            let _ = weak.upgrade_in_event_loop(move |app| {
                if current.epoch() != epoch || (preview && cancel.is_cancelled()) {
                    return;
                }
                if preview {
                    app.set_media_error(error.into());
                    app.set_media_state("error".into());
                    app.set_media_image(Default::default());
                    app.set_media_open(true);
                } else {
                    app.set_error(error.into());
                }
                app.set_uploading(false);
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

fn clear_player_view(app: &OrbitChat) {
    app.set_media_open(false);
    app.set_media_image(Default::default());
    app.set_media_position(0.);
    app.set_media_duration(0.);
    app.set_media_state("idle".into());
    app.set_media_error("".into());
}

fn preview_kind(action: &str) -> Option<&'static str> {
    let mime = action.strip_prefix("attachment:")?;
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
    let _ = weak.upgrade_in_event_loop(move |app| crate::presentation::dialog(&app, value));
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
async fn upload(
    state: &mut Session,
    weak: &slint::Weak<OrbitChat>,
    api: &Arc<ApiClient>,
    commands: &mpsc::Sender<Command>,
    cancel: CancellationToken,
) -> Result<(), String> {
    let selected = state.retry.clone().ok_or("No selected file to retry")?;
    if api.epoch() != selected.epoch {
        return Err("Transfer belongs to a previous account".into());
    }
    let _ = weak.upgrade_in_event_loop(|app| {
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
        let percent = (bytes * 100 / total.max(1)).min(100);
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
            cancel,
            progress,
        )
        .await
        .map_err(|error| error.message)?;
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
    state.retry = None;
    state.finalized = None;
    state.record_file = None;
    state.record_scope = None;
    let _ = weak.upgrade_in_event_loop(|app| {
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
    event: (&str, &str, &str, u64),
    cancel: CancellationToken,
) -> Result<(), String> {
    let (action, id, kind, epoch) = event;
    if state.synthetic_output
        && !(preview_kind(action).is_some()
            || action.starts_with("seek:")
            || action.starts_with("volume:")
            || matches!(
                action,
                "record-voice"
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
            ))
    {
        return Err("Physical device actions are disabled in synthetic verification".into());
    }
    match action {
        "notify" => {
            tokio::task::spawn_blocking(orbitchat::media::pipeline::notification)
                .await
                .map_err(|_| "Notification task failed")??;
        }
        "Start local microphone test" => {
            let input = state.preferences.input_device.clone();
            let output = state.preferences.output_device.clone();
            state.mic_test = Some(
                tokio::task::spawn_blocking(move || {
                    MicTest::start(false, input.as_deref(), output.as_deref())
                })
                .await
                .map_err(|_| "Local microphone test failed")??,
            );
        }
        "Stop local microphone test" | "close-devices" => {
            state.mic_test.take();
            let _ = weak.upgrade_in_event_loop(|app| app.set_input_level(0.));
        }
        "camera-devices" => {
            let rows = tokio::task::spawn_blocking(|| {
                use gstreamer::prelude::*;
                orbitchat::media::pipeline::initialize()?;
                let monitor = gstreamer::DeviceMonitor::new();
                monitor.add_filter(Some("Video/Source"), None);
                monitor.start().map_err(|_| "Camera enumeration failed")?;
                let rows = monitor
                    .devices()
                    .into_iter()
                    .filter_map(|device| {
                        let properties = device.properties()?;
                        let path = properties.get::<String>("device.path").ok()?;
                        Some(
                            serde_json::json!({"id":path,"name":device.display_name().to_string()}),
                        )
                    })
                    .collect();
                monitor.stop();
                Ok::<_, String>(rows)
            })
            .await
            .map_err(|_| "Camera enumeration failed")??;
            show(weak,Dialog{title:"Cameras".into(),kind:"camera-devices".into(),description:"Selecting a camera saves the device. Start the camera from the call controls.".into(),rows,..Default::default()});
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
            if active {
                let callback = frames(
                    weak.clone(),
                    api.clone(),
                    epoch,
                    state.camera_generation.clone(),
                    FrameTarget::Local,
                );
                state.camera = Some(
                    Publisher::camera(
                        state.call.as_ref().ok_or("Call unavailable")?.room.clone(),
                        state.synthetic_output,
                        Some(id),
                        callback,
                    )
                    .await?,
                );
            }
            state.preferences.camera_device = Some(id.into());
            let id = id.to_owned();
            let current = api.clone();
            let generation = state.camera_generation.clone();
            let stamp = generation.load(Ordering::SeqCst);
            let active = state.camera.is_some();
            let _ = weak.upgrade_in_event_loop(move |app| {
                if current.epoch() != epoch || generation.load(Ordering::SeqCst) != stamp {
                    return;
                }
                app.invoke_preference_device("camera".into(), id.into());
                app.set_camera_on(active);
                app.set_local_video_visible(active);
                app.set_dialog_title("".into());
            });
        }
        "join" => {
            let id = id.parse::<Uuid>().map_err(|_| "Invalid call resource")?;
            if state
                .resource
                .as_ref()
                .is_some_and(|resource| resource.0 == id && resource.1 == kind)
            {
                return Ok(());
            }
            let _ = weak.upgrade_in_event_loop(|app| app.set_call_status("connecting".into()));
            if let Err(error) = join(
                state,
                api,
                id,
                kind,
                weak.clone(),
                vec!["microphone".into()],
            )
            .await
            {
                let _ = weak.upgrade_in_event_loop(|app| app.set_call_status("idle".into()));
                return Err(error);
            }
            let _ = weak.upgrade_in_event_loop(|app| {
                app.set_call_status("connected".into());
                app.set_media_status("Live call".into());
            });
        }
        "leave-call" | "logout" | "logout-all" => {
            leave(state).await;
            if action.starts_with("logout") {
                state.player_generation.fetch_add(1, Ordering::SeqCst);
                state.player.take();
                state.file.take();
                state.recording.take();
                state.record_file.take();
                state.finalized.take();
                state.retry.take();
            }
            let _ = weak.upgrade_in_event_loop(|app| {
                app.set_call_status("idle".into());
                app.set_call_video_visible(false);
                app.set_call_video_image(Default::default());
                app.set_microphone_on(false);
                app.set_camera_on(false);
                app.set_sharing_screen(false);
                app.set_local_video_visible(false);
                app.set_local_video_image(Default::default());
                app.set_media_image(Default::default());
                app.set_media_open(false);
                app.set_recording(false);
                app.set_uploading(false);
            });
        }
        "toggle-microphone" => {
            let muted = !state.muted;
            let effective_mute = state.reassert_audio_gate(muted)?;
            state.muted = muted;
            let active = state.call.is_some() && !effective_mute;
            let _ = weak.upgrade_in_event_loop(move |app| app.set_microphone_on(active));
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
                    Publisher::camera(
                        state.call.as_ref().ok_or("Call unavailable")?.room.clone(),
                        state.synthetic_output,
                        state.preferences.camera_device.as_deref(),
                        callback,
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
                let sources=tokio::task::spawn_blocking(||{
                    let mut sources=Publisher::screen_sources(false)?.into_iter().map(|(id,title)|serde_json::json!({"id":format!("screen:{id}"),"name":format!("Screen: {title}")})).collect::<Vec<_>>();
                    sources.extend(Publisher::screen_sources(true)?.into_iter().map(|(id,title)|serde_json::json!({"id":format!("window:{id}"),"name":format!("Window: {title}")})));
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
                Publisher::screen(
                    state.call.as_ref().ok_or("Call unavailable")?.room.clone(),
                    window,
                    selected,
                    callback,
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
            state.player = Some(Playback::open(
                &record.path,
                state.synthetic_output,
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
            upload(state, weak, api, commands, cancel).await?;
        }
        "Cancel recording" | "Cancel upload" | "cancel-context" => {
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
        "Retry upload" => upload(state, weak, api, commands, cancel).await?,
        "attach" | "avatar-upload" => {
            let Some(file) = rfd::AsyncFileDialog::new().pick_file().await else {
                return Ok(());
            };
            let mime = match file
                .path()
                .extension()
                .and_then(|value| value.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase()
                .as_str()
            {
                "png" => "image/png",
                "jpg" | "jpeg" => "image/jpeg",
                "gif" => "image/gif",
                "pdf" => "application/pdf",
                "txt" | "log" | "md" => "text/plain",
                "ogg" => "audio/ogg",
                "wav" => "audio/wav",
                "mp3" => "audio/mpeg",
                "webm" => "video/webm",
                "mp4" => "video/mp4",
                _ => return Err("Unsupported file type".into()),
            };
            if action == "avatar-upload" && !["image/png", "image/jpeg"].contains(&mime) {
                return Err("Choose a PNG or JPEG avatar".into());
            }
            state.retry = Some(SelectedUpload {
                path: file.path().to_path_buf(),
                mime: mime.into(),
                purpose: if action == "avatar-upload" {
                    "avatar"
                } else {
                    "attachment"
                }
                .into(),
                scope: if action == "avatar-upload" {
                    None
                } else {
                    Some(scope(id, kind)?)
                },
                epoch,
                attempt: Default::default(),
            });
            upload(state, weak, api, commands, cancel).await?;
        }
        "close-player" => {
            state.player_generation.fetch_add(1, Ordering::SeqCst);
            state.player.take();
            state.file.take();
            state.player_error = None;
            let _ = weak.upgrade_in_event_loop(|app| clear_player_view(&app));
        }
        "play" => {
            if let Some(player) = &state.player {
                player.play()?
            }
        }
        "pause" => {
            if let Some(player) = &state.player {
                player.pause()?
            }
        }
        "audio-devices" => {
            let rows=tokio::task::spawn_blocking(||{
                let audio=livekit::PlatformAudio::new().map_err(|_|"Audio device enumeration failed")?;
                let mut rows=audio.recording_devices().map(|device|serde_json::json!({"id":format!("input:{}",device.id.as_str()),"name":format!("Input: {}",device.name)})).collect::<Vec<_>>();
                rows.extend(audio.playout_devices().map(|device|serde_json::json!({"id":format!("output:{}",device.id.as_str()),"name":format!("Output: {}",device.name)})));
                Ok::<_,String>(rows)
            }).await.map_err(|_|"Device enumeration failed")??;
            show(weak,Dialog{title:"Audio devices".into(),kind:"audio-devices".into(),description:"Selecting a device applies it to the call and saves the choice. Refresh the list after connecting a device.".into(),actions:vec!["Refresh devices".into(),"Start local microphone test".into(),"Stop local microphone test".into()],rows,..Default::default()});
        }
        "select-device" => {
            let (kind, device) = id.split_once(':').ok_or("Invalid device choice")?;
            if let Some(call) = &state.call {
                let selection = call.select_device(kind, device);
                // Reassert even after a failed switch. Only an accepted switch
                // with a safe gate may update the account's saved preference.
                let gate = state.reassert_audio_gate(state.muted);
                selection?;
                gate?;
            }
            match kind {
                "input" => state.preferences.input_device = Some(device.into()),
                "output" => state.preferences.output_device = Some(device.into()),
                _ => return Err("Invalid audio device".into()),
            }
            let kind = kind.to_owned();
            let device = device.to_owned();
            let current = api.clone();
            let _ = weak.upgrade_in_event_loop(move |app| {
                if current.epoch() != epoch {
                    return;
                }
                app.invoke_preference_device(kind.into(), device.into());
                app.set_dialog_title("".into());
            });
        }
        value if value.starts_with("attachment:") => {
            state.player_generation.fetch_add(1, Ordering::SeqCst);
            state.player.take();
            state.file.take();
            state.player_error = None;
            let upload = id.parse::<Uuid>().map_err(|_| "Invalid attachment")?;
            let preview = preview_kind(value);
            if let Some(media_kind) = preview {
                let title = kind.to_owned();
                let current = api.clone();
                let operation = cancel.clone();
                let _ = weak.upgrade_in_event_loop(move |app| {
                    if current.epoch() != epoch || operation.is_cancelled() {
                        return;
                    }
                    app.set_media_image(Default::default());
                    app.set_media_position(0.);
                    app.set_media_duration(0.);
                    app.set_media_error("".into());
                    app.set_media_kind(media_kind.into());
                    app.set_media_status(title.into());
                    app.set_media_state("loading".into());
                    app.set_dialog_title("".into());
                    app.set_media_open(true);
                });
            }
            let bytes = api
                .download(upload, 100 * 1024 * 1024)
                .await
                .map_err(|error| error.message)?;
            if !value[11..].starts_with("image/")
                && !value[11..].starts_with("audio/")
                && !value[11..].starts_with("video/")
            {
                if let Some(file) = rfd::AsyncFileDialog::new()
                    .set_file_name(kind)
                    .save_file()
                    .await
                {
                    tokio::fs::write(file.path(), &bytes)
                        .await
                        .map_err(|_| "Could not save the selected attachment")?;
                }
                return Ok(());
            }
            let callback = frames(
                weak.clone(),
                api.clone(),
                epoch,
                state.player_generation.clone(),
                FrameTarget::Player,
            );
            if value[11..].starts_with("image/") {
                let image = tokio::task::spawn_blocking(move || decode_image(bytes, 1920, 1080))
                    .await
                    .map_err(|_| "Image decoding failed")??;
                callback(image);
            } else {
                let suffix = if value[11..].starts_with("audio/") {
                    ".ogg"
                } else {
                    ".video"
                };
                let file = tempfile::Builder::new()
                    .suffix(suffix)
                    .tempfile()
                    .map_err(|_| "Private media staging failed")?
                    .into_temp_path();
                tokio::fs::write(&file, &bytes)
                    .await
                    .map_err(|_| "Private media staging failed")?;
                state.player = Some(Playback::open(&file, state.synthetic_output, callback)?);
                state
                    .player
                    .as_ref()
                    .unwrap()
                    .volume(state.playback_volume.unwrap_or(1.));
                state.file = Some(file);
                // Opening an attachment is a preview. Playback starts only on Play.
            }
            let title = kind.to_owned();
            let current = api.clone();
            let _ = weak.upgrade_in_event_loop(move |app| {
                if current.epoch() != epoch || cancel.is_cancelled() {
                    return;
                }
                app.set_media_status(title.into());
                app.set_media_state(
                    if preview == Some("image") {
                        "ready"
                    } else {
                        "loading"
                    }
                    .into(),
                );
                app.set_media_open(true);
                app.set_dialog_title("".into());
            });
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
fn decode_image(bytes: Vec<u8>, width: u32, height: u32) -> Result<Frame, String> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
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

async fn image_worker(
    mut receiver: mpsc::Receiver<(Uuid, u64, bool)>,
    weak: slint::Weak<OrbitChat>,
    api: Arc<ApiClient>,
    stop: CancellationToken,
) {
    use slint::Model;
    let mut cache = std::collections::HashMap::<Uuid, Arc<Frame>>::new();
    let mut order = std::collections::VecDeque::new();
    let mut failed = std::collections::HashSet::new();
    let mut account = api.epoch();
    loop {
        let account_cancel = api.cancel_token().await;
        if account != api.epoch() {
            cache.clear();
            order.clear();
            failed.clear();
            account = api.epoch();
        }
        let request = tokio::select! {
            _=stop.cancelled()=>break,
            _=account_cancel.cancelled()=>continue,
            value=receiver.recv()=>value
        };
        let Some((id, epoch, retry)) = request else {
            break;
        };
        if epoch != account || api.epoch() != epoch {
            continue;
        }
        if retry {
            failed.remove(&id);
        }
        if !retry && (failed.contains(&id) || (failed.len() >= 128 && !cache.contains_key(&id))) {
            thumbnail_state(&weak, &api, id, epoch, "error");
            continue;
        }
        let frame = if let Some(frame) = cache.get(&id) {
            frame.clone()
        } else {
            thumbnail_state(&weak, &api, id, epoch, "loading");
            let result = tokio::select! {_=stop.cancelled()=>break,_=account_cancel.cancelled()=>continue,value=api.download(id,25*1024*1024)=>value};
            let frame = match result {
                Ok(bytes) => tokio::task::spawn_blocking(move || decode_image(bytes, 256, 256))
                    .await
                    .ok()
                    .and_then(Result::ok),
                Err(_) => None,
            };
            let Some(frame) = frame else {
                if failed.len() < 128 {
                    failed.insert(id);
                }
                thumbnail_state(&weak, &api, id, epoch, "error");
                continue;
            };
            if api.epoch() != epoch {
                continue;
            }
            let frame = Arc::new(frame);
            cache.insert(id, frame.clone());
            order.push_back(id);
            while cache.len() > 32 {
                if let Some(old) = order.pop_front() {
                    cache.remove(&old);
                }
            }
            frame
        };
        let current = api.clone();
        let key = id.to_string();
        let _ = weak.upgrade_in_event_loop(move |app| {
            if current.epoch() != epoch {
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
            if app.get_user_avatar_key() == key {
                app.set_user_avatar(avatar.clone());
            }
            for model in [app.get_navigation(), app.get_friends(), app.get_members()] {
                for index in 0..model.row_count() {
                    if let Some(mut row) = model.row_data(index)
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
                    if row.avatar_key == key {
                        row.avatar = avatar.clone();
                        changed = true
                    }
                    if row.thumbnail_key == key {
                        row.thumbnail = image.clone();
                        row.thumbnail_state = "ready".into();
                        changed = true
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
    id: Uuid,
    epoch: u64,
    state: &'static str,
) {
    use slint::Model;
    let current = api.clone();
    let key = id.to_string();
    let _ = weak.upgrade_in_event_loop(move |app| {
        if current.epoch() != epoch {
            return;
        }
        let model = app.get_messages();
        for index in 0..model.row_count() {
            if let Some(mut row) = model.row_data(index)
                && row.thumbnail_key == key
            {
                row.thumbnail_state = state.into();
                model.set_row_data(index, row);
            }
        }
    });
}
