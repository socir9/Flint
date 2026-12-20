//! Adapter from ScreenShare's UI hooks to the unchanged, authenticated API.
use crate::chat::{
    Attachment, CallSnapshot, ChatBackend, ChatEvent, Contact, FriendRequest, Message, Presence,
};
use crate::login::LoginBackend;
use reqwest::Method;
use screenshare::media_join::MediaJoin;
use screenshare::network::{
    api::{ApiClient, UploadAttempt, UploadFile},
    endpoints::Endpoints,
    models, realtime,
    vault::{SecretStore, SystemVault},
};
use serde_json::{json, Value};
use slint::ComponentHandle;
use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;
#[path = "backend/command_lanes.rs"]
mod command_lanes;
#[path = "backend/reconciliation.rs"]
mod reconciliation;
use reconciliation::Key as ReconcileKey;

/// The last session worker may release the Hub on a Tokio thread. Shutdown must
/// not block that thread (Runtime's ordinary Drop would panic there).
pub struct WorkerRuntime(Option<tokio::runtime::Runtime>);
impl std::ops::Deref for WorkerRuntime {
    type Target = tokio::runtime::Runtime;
    fn deref(&self) -> &Self::Target {
        self.0.as_ref().unwrap()
    }
}
impl Drop for WorkerRuntime {
    fn drop(&mut self) {
        if let Some(runtime) = self.0.take() {
            runtime.shutdown_background();
        }
    }
}

#[derive(Default)]
struct Identities {
    next: i32,
    by_server: HashMap<Uuid, i32>,
    by_ui: HashMap<i32, (Uuid, Uuid)>,
}
impl Identities {
    fn map(&mut self, server: Uuid, conversation: Uuid) -> Result<i32, String> {
        if let Some(id) = self.by_server.get(&server) {
            if self
                .by_ui
                .get(id)
                .is_some_and(|(_, scope)| *scope == conversation)
            {
                return Ok(*id);
            }
            return Err("Server message changed conversation identity.".into());
        }
        self.next = self
            .next
            .checked_add(1)
            .ok_or("Message identity capacity reached.")?;
        self.by_server.insert(server, self.next);
        self.by_ui.insert(self.next, (server, conversation));
        Ok(self.next)
    }
    fn server(&self, id: i32, conversation: Uuid) -> Result<Uuid, String> {
        self.by_ui
            .get(&id)
            .filter(|(_, scope)| *scope == conversation)
            .map(|(id, _)| *id)
            .ok_or_else(|| "Message is outside this conversation.".into())
    }
}

struct RememberVault {
    inner: Arc<dyn SecretStore>,
    remember: Arc<AtomicBool>,
}
impl SecretStore for RememberVault {
    fn read(&self) -> Result<Option<String>, String> {
        if self.remember.load(Ordering::Acquire) {
            self.inner.read()
        } else {
            Ok(None)
        }
    }
    fn write(&self, value: &str) -> Result<(), String> {
        if self.remember.load(Ordering::Acquire) {
            self.inner.write(value)
        } else {
            self.inner.clear()
        }
    }
    fn clear(&self) -> Result<(), String> {
        self.inner.clear()
    }
}

#[derive(Clone)]
struct PendingSend {
    reply: Option<Uuid>,
    body: String,
    attachment: Option<Attachment>,
    nonce: Uuid,
    upload: Arc<tokio::sync::Mutex<UploadAttempt>>,
    extra: Vec<Attachment>,
    extra_uploads: Vec<Arc<tokio::sync::Mutex<UploadAttempt>>>,
    cancel: CancellationToken,
    epoch: u64,
    inflight: bool,
    submitted: bool,
}
fn reserve_send(
    pending: &mut HashMap<Uuid, PendingSend>,
    epoch: u64,
    conversation: Uuid,
    body: &str,
    attachment: Option<Attachment>,
) -> Result<PendingSend, String> {
    if pending
        .get(&conversation)
        .is_some_and(|old| old.epoch != epoch)
    {
        pending.remove(&conversation);
    }
    if let Some(old) = pending.get_mut(&conversation) {
        if old.inflight {
            return Err("A message is already being sent in this conversation.".into());
        }
        if old.body != body || old.attachment != attachment {
            return Err(
                "Retry or discard the previous uncertain send before sending a different message."
                    .into(),
            );
        }
        old.inflight = true;
        if old.cancel.is_cancelled() {
            old.cancel = CancellationToken::new();
        }
        return Ok(old.clone());
    }
    let operation = PendingSend {
        reply: None,
        body: body.into(),
        attachment,
        nonce: Uuid::new_v4(),
        upload: Arc::new(tokio::sync::Mutex::new(UploadAttempt::default())),
        extra: vec![],
        extra_uploads: vec![],
        cancel: CancellationToken::new(),
        epoch,
        inflight: true,
        submitted: false,
    };
    pending.insert(conversation, operation.clone());
    Ok(operation)
}
#[derive(Default)]
struct MessageRevisions {
    revision: u64,
    updates: HashMap<Uuid, (u64, Option<Message>)>,
}
impl MessageRevisions {
    fn record(&mut self, id: Uuid, message: Option<Message>) {
        self.revision += 1;
        self.updates.insert(id, (self.revision, message));
    }
    fn reconcile(&self, start: u64, messages: &mut Vec<Message>, identities: &Identities) {
        for (server, (revision, update)) in &self.updates {
            if *revision <= start && update.is_some() {
                continue;
            }
            if let Some(id) = identities.by_server.get(server) {
                messages.retain(|m| m.id != *id);
            }
            if let Some(update) = update {
                messages.push(update.clone());
            }
        }
    }
}
enum Command {
    Refresh,
    DiscardUploads {
        conversation: Uuid,
        attempts: Vec<Arc<tokio::sync::Mutex<UploadAttempt>>>,
    },
    AddFriend(FriendRequest),
    Send {
        reply: Option<Uuid>,
        conversation: Uuid,
        body: String,
        attachment: Option<Attachment>,
        nonce: Uuid,
        upload: Arc<tokio::sync::Mutex<UploadAttempt>>,
        extra: Vec<Attachment>,
        extra_uploads: Vec<Arc<tokio::sync::Mutex<UploadAttempt>>>,
        cancel: CancellationToken,
    },
    Edit {
        conversation: Uuid,
        id: Uuid,
        body: String,
    },
    Delete {
        conversation: Uuid,
        id: Uuid,
    },
    Read {
        conversation: Uuid,
        id: Uuid,
    },
    Call {
        conversation: Uuid,
        call_id: Uuid,
        action: &'static str,
    },
    Reaction {
        conversation: Uuid,
        id: Uuid,
        emoji: String,
        remove: bool,
    },
    Profile(Value),
    RespondFriend { id: Uuid, accept: bool },
    Video(Option<screenshare::rtc::VideoSettings>),
    ScreenAudio { enabled: bool, bitrate: u64 },
}
#[derive(Default)]
struct HistoryCursor {
    next: Option<String>,
    inflight: bool,
}
struct CallState {
    conversation: Uuid,
    id: Uuid,
    state: String,
    started: Instant,
}

type MessagePosition = (chrono::DateTime<chrono::Utc>, Uuid);

#[derive(Clone, Copy)]
struct PeerRead {
    position: MessagePosition,
    at: Option<chrono::DateTime<chrono::Utc>>,
}

pub struct Hub {
    pub api: Arc<ApiClient>,
    control_api: ApiClient,
    transfer_api: ApiClient,
    reconciliation_api: ApiClient,
    snapshot_api: ApiClient,
    pub runtime: Arc<WorkerRuntime>,
    user: Mutex<Option<models::User>>,
    identities: Mutex<Identities>,
    events: Mutex<VecDeque<(u64, ChatEvent)>>,
    commands: std::sync::OnceLock<command_lanes::Lanes>,
    session_stop: Mutex<CancellationToken>,
    session_apply: Mutex<()>,
    reconciliation: Mutex<reconciliation::State>,
    reconciliation_wake: Arc<tokio::sync::Notify>,
    remember: Arc<AtomicBool>,
    realtime_stop: Mutex<Option<CancellationToken>>,
    realtime_commands: Mutex<Option<tokio::sync::mpsc::Sender<Value>>>,
    desired_presence: Mutex<&'static str>,
    logout_feedback: Mutex<Option<String>>,
    call: Mutex<Option<CallState>>,
    call_revision: AtomicU64,
    call_sync_pending: AtomicBool,
    call_sync_at: Mutex<Instant>,
    files: Mutex<HashMap<Uuid, tempfile::NamedTempFile>>,
    profile_files: Mutex<HashMap<Uuid, tempfile::NamedTempFile>>,
    presence: Mutex<HashMap<Uuid, Presence>>,
    peers: Mutex<HashMap<Uuid, Uuid>>,
    usernames: Mutex<HashMap<Uuid, String>>,
    refresh_pending: AtomicBool,
    refresh_revision: AtomicU64,
    pub profile: PathBuf,
    work: Arc<AtomicUsize>,
    command_active: Arc<AtomicUsize>,
    command_peak: AtomicUsize,
    generation: AtomicU64,
    authenticated_epoch: AtomicU64,
    rtc: Mutex<Option<Arc<screenshare::rtc::Rtc>>>,
    media_join: Mutex<Option<MediaJoin>>,
    pending: Mutex<HashMap<Uuid, PendingSend>>,
    allowed_call: Mutex<Option<Uuid>>,
    revisions: Mutex<MessageRevisions>,
    remote_messages: Mutex<HashMap<Uuid, models::Message>>,
    peer_read: Mutex<HashMap<Uuid, PeerRead>>,
    delivered: Mutex<HashMap<Uuid, (chrono::DateTime<chrono::Utc>, Uuid)>>,
    delivery_queue: Arc<Mutex<HashMap<(u64, Uuid), (chrono::DateTime<chrono::Utc>, Uuid)>>>,
    downloads: Mutex<HashMap<Uuid, CancellationToken>>,
    playback: Mutex<Option<(Uuid, Uuid, screenshare::network::api::RamPlayback)>>,
    history: Mutex<HashMap<Uuid, HistoryCursor>>,
    audio_settings: Mutex<crate::chat::AudioSettings>,
    receive_gains: Mutex<(f32, f32)>,
    profile_read: Mutex<Option<CancellationToken>>,
    profile_image_intents: [AtomicU64; 2],
    profile_image_pending: [AtomicU64; 2],
    profile_image_cancels: [Mutex<Option<CancellationToken>>; 2],
    profile_image_write: tokio::sync::Mutex<()>,
}
impl Hub {
    pub fn new(profile: PathBuf) -> Result<Arc<Self>, String> {
        Self::with_vault(profile.clone(), Endpoints::from_environment()?, None)
    }
    pub fn with_vault(
        profile: PathBuf,
        endpoints: Endpoints,
        fixture: Option<Arc<dyn SecretStore>>,
    ) -> Result<Arc<Self>, String> {
        let remember = Arc::new(AtomicBool::new(true));
        let inner = fixture.unwrap_or_else(|| {
            SystemVault::for_profile(endpoints.api.to_string(), profile.clone())
        });
        let vault = Arc::new(RememberVault {
            inner,
            remember: remember.clone(),
        });
        let api = Arc::new(ApiClient::new(endpoints, vault).map_err(|e| e.to_string())?);
        let runtime = Arc::new(WorkerRuntime(Some(
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(3)
                .enable_all()
                .build()
                .map_err(|_| "Could not initialize network workers.")?,
        )));
        let hub = Arc::new(Self {
            control_api: api.with_request_limit(2),
            transfer_api: api.with_request_limit(2),
            reconciliation_api: api.with_request_limit(4),
            snapshot_api: api.with_request_limit(1),
            api,
            runtime,
            user: Mutex::new(None),
            identities: Mutex::new(Identities::default()),
            events: Mutex::new(VecDeque::new()),
            commands: std::sync::OnceLock::new(),
            session_stop: Mutex::new(CancellationToken::new()),
            session_apply: Mutex::new(()),
            reconciliation: Mutex::new(Default::default()),
            reconciliation_wake: Arc::new(tokio::sync::Notify::new()),
            remember,
            realtime_stop: Mutex::new(None),
            realtime_commands: Mutex::new(None),
            desired_presence: Mutex::new("online"),
            logout_feedback: Mutex::new(None),
            call: Mutex::new(None),
            call_revision: AtomicU64::new(0),
            call_sync_pending: AtomicBool::new(false),
            call_sync_at: Mutex::new(Instant::now()),
            files: Mutex::new(HashMap::new()),
            profile_files: Mutex::new(HashMap::new()),
            presence: Mutex::new(HashMap::new()),
            peers: Mutex::new(HashMap::new()),
            usernames: Mutex::new(HashMap::new()),
            refresh_pending: AtomicBool::new(false),
            refresh_revision: AtomicU64::new(0),
            profile,
            work: Arc::new(AtomicUsize::new(0)),
            command_active: Arc::new(AtomicUsize::new(0)),
            command_peak: AtomicUsize::new(0),
            generation: AtomicU64::new(0),
            authenticated_epoch: AtomicU64::new(u64::MAX),
            rtc: Mutex::new(None),
            media_join: Mutex::new(None),
            pending: Mutex::new(HashMap::new()),
            allowed_call: Mutex::new(None),
            revisions: Mutex::new(MessageRevisions::default()),
            remote_messages: Mutex::new(HashMap::new()),
            delivered: Mutex::new(HashMap::new()),
            delivery_queue: Arc::default(),
            peer_read: Mutex::new(HashMap::new()),
            downloads: Mutex::new(HashMap::new()),
            playback: Mutex::new(None),
            history: Mutex::new(HashMap::new()),
            audio_settings: Mutex::new(Default::default()),
            receive_gains: Mutex::new((1.0, 1.0)),
            profile_read: Mutex::new(None),
            profile_image_intents: [AtomicU64::new(0), AtomicU64::new(0)],
            profile_image_pending: [AtomicU64::new(0), AtomicU64::new(0)],
            profile_image_cancels: [Mutex::new(None), Mutex::new(None)],
            profile_image_write: tokio::sync::Mutex::new(()),
        });
        hub.commands
            .set(command_lanes::Lanes::start(&hub))
            .ok()
            .unwrap();
        Hub::start_reconciliation(&hub);
        Ok(hub)
    }
    async fn run_command(
        self: &Arc<Self>,
        epoch: u64,
        generation: u64,
        stop: CancellationToken,
        command: Command,
    ) {
        let hub = self;
        let failed_send = match &command {
            Command::Send {
                conversation,
                body,
                attachment,
                nonce,
                ..
            } => Some((
                conversation.to_string(),
                body.clone(),
                attachment.clone(),
                *nonce,
            )),
            _ => None,
        };
        let failed_edit = match &command {
            Command::Edit {
                conversation,
                id,
                body,
            } => Some((*conversation, *id, body.clone())),
            _ => None,
        };
        let failed_capture = match &command {
            Command::Video(Some(settings)) => Some(settings.request_cancel.clone()),
            _ => None,
        };
        let failed_call = match &command {
            Command::Call {
                conversation,
                call_id,
                action,
            } if matches!(*action, "start" | "accept") => Some((*conversation, *call_id)),
            _ => None,
        };
        let result = tokio::select! { biased;
            _ = stop.cancelled() => return,
            result = hub.execute(epoch, command) => result,
        };
        if let Err(error) = result {
            if stop.is_cancelled()
                || hub.api.epoch() != epoch
                || hub.generation.load(Ordering::Acquire) != generation
            {
                return;
            }
            if let Some((conversation, id)) = failed_call {
                let mut allowed = hub.allowed_call.lock().unwrap();
                if *allowed != Some(id) {
                    return;
                }
                *allowed = None;
                drop(allowed);
                hub.emit(
                    epoch,
                    ChatEvent::CallEnded {
                        conversation: conversation.to_string(),
                    },
                );
            }
            let event = if let Some((conversation, body, attachment, nonce)) = failed_send {
                if hub.api.epoch() == epoch {
                    if let Ok(scope) = Uuid::parse_str(&conversation) {
                        if let Some(pending) = hub.pending.lock().unwrap().get_mut(&scope) {
                            if pending.nonce == nonce {
                                pending.inflight = false;
                            }
                        }
                    }
                }
                ChatEvent::SendFailed {
                    conversation,
                    body,
                    attachment,
                    error,
                }
            } else if let Some((conversation, server, body)) = failed_edit {
                let id = hub
                    .identities
                    .lock()
                    .unwrap()
                    .map(server, conversation)
                    .unwrap_or_default();
                ChatEvent::EditFailed {
                    conversation: conversation.to_string(),
                    id,
                    body,
                    error,
                }
            } else if let Some(cancel) = failed_capture {
                if cancel.is_cancelled() {
                    return;
                }
                cancel.cancel();
                ChatEvent::CaptureFailed(error)
            } else {
                ChatEvent::Failure(error)
            };
            hub.emit(epoch, event);
        }
    }
    fn account_apply(&self, epoch: u64) -> Result<std::sync::MutexGuard<'_, ()>, String> {
        let guard = self.session_apply.lock().unwrap();
        if self.api.epoch() != epoch || self.current_user().is_none() {
            return Err("Account changed.".into());
        }
        Ok(guard)
    }
    pub fn current_user(&self) -> Option<models::User> {
        self.user.lock().ok()?.clone()
    }
    fn emit(&self, epoch: u64, event: ChatEvent) {
        if self.api.epoch() != epoch || self.current_user().is_none() {
            return;
        }
        if let Ok(mut events) = self.events.lock() {
            if matches!(event, ChatEvent::TransferProgress(_)) {
                events.retain(|(_, queued)| !matches!(queued, ChatEvent::TransferProgress(_)));
            }
            if events.len() >= 2048 {
                events.clear();
                events.push_back((
                    epoch,
                    ChatEvent::Failure(
                        "Realtime updates exceeded the display queue; reconnecting your history."
                            .into(),
                    ),
                ));
                self.request_refresh(epoch);
            }
            events.push_back((epoch, event));
        }
    }
    fn queue(&self, command: Command) -> Result<(), String> {
        self.queue_at(
            self.api.epoch(),
            self.generation.load(Ordering::Acquire),
            command,
        )
    }
    fn queue_at(&self, epoch: u64, generation: u64, command: Command) -> Result<(), String> {
        let _session = self.account_apply(epoch)?;
        if self.generation.load(Ordering::Acquire) != generation {
            return Err("Account changed.".into());
        }
        self.commands.get().unwrap().send(self, epoch, command)
    }
    fn reconcile_call(self:&Arc<Self>) {
        let Some((id,conversation,ringing))=self.call.lock().unwrap().as_ref().filter(|c| c.state=="ringing" || c.state=="accepted").map(|c|(c.id,c.conversation,c.state=="ringing")) else{return};
        let mut last=self.call_sync_at.lock().unwrap();
        if last.elapsed()<Duration::from_secs(if ringing {1}else{5}) || self.call_sync_pending.swap(true,Ordering::AcqRel){return;}
        *last=Instant::now();drop(last);
        let epoch=self.api.epoch();let hub=self.clone();
        self.runtime.spawn(async move {
            let revision = hub.call_revision.load(Ordering::Acquire);
            let result = hub
                .api
                .scoped(epoch)
                .get::<models::Page<models::DirectCall>>("media/direct-calls")
                .await;
            if let Ok(calls) = result {
                if let Some(call) = calls
                    .items
                    .into_iter()
                    .find(|c| c.call_id == id && c.conversation_id == conversation)
                {
                    hub.accept_call_snapshot(epoch, revision, vec![call]);
                }
            }
            hub.call_sync_pending.store(false, Ordering::Release);
        });
    }
    fn request_refresh(&self, epoch: u64) {
        self.refresh_revision.fetch_add(1, Ordering::AcqRel);
        if epoch != self.api.epoch() || self.refresh_pending.swap(true, Ordering::AcqRel) {
            return;
        }
        if self
            .commands
            .get()
            .unwrap()
            .send(self, epoch, Command::Refresh)
            .is_err()
        {
            self.refresh_pending.store(false, Ordering::Release);
        }
    }
    pub fn bind_profile_sync(self: &Arc<Self>, app: &crate::AppWindow) {
        let hub = self.clone();
        let weak = app.as_weak();
        let timer = std::rc::Rc::new(slint::Timer::default());
        app.on_profile_sync_appearance(move |style, primary, secondary| {
            let epoch = hub.api.epoch();
            let hub = hub.clone();
            let weak = weak.clone();
            timer.start(slint::TimerMode::SingleShot, std::time::Duration::from_millis(250), move || {
                if hub.api.epoch() != epoch || !hub.session_alive() { return; }
                if let Err(error) = hub.update_profile(json!({"pill_style":style,"accent_color":primary.as_str(),"pill_secondary_color":secondary.as_str()})) {
                    if let Some(app) = weak.upgrade() { app.set_profile_feedback(error.into()); }
                }
            });
        });
        let hub = self.clone();
        let weak = app.as_weak();
        app.on_profile_sync_image(move |path, banner| {
            if let Err(error) = hub.share_profile_image(PathBuf::from(path.as_str()), banner) {
                if let Some(app) = weak.upgrade() { app.set_profile_feedback(error.into()); }
            }
        });
        let hub = self.clone();
        app.on_profile_sync_remove_picture(move || {
            let _ = hub.change_profile_image(None, false);
        });
    }
    fn retain_profile_file(&self,id:Uuid,file:tempfile::NamedTempFile)->PathBuf {
        // Uploads are immutable. Keep the first verified file alive while UI models
        // refer to its path; a second profile read must not unlink that path.
        self.profile_files.lock().unwrap().entry(id).or_insert(file).path().to_path_buf()
    }
    fn profile_image_intents(&self) -> [u64; 2] {
        std::array::from_fn(|index| self.profile_image_intents[index].load(Ordering::Acquire))
    }
    pub fn sync_self_images(self: &Arc<Self>) {
        let (image_intents, user) = {
            let user = self.user.lock().unwrap();
            if self.profile_image_pending.iter().any(|intent| intent.load(Ordering::Acquire) != 0) {
                return;
            }
            let Some(user) = user.clone() else { return };
            (self.profile_image_intents(), user)
        };
        if user.pill_style.is_none() && user.avatar_storage_id.is_none() && user.banner_storage_id.is_none() { return; }
        let epoch = self.api.epoch();
        let hub = self.clone();
        self.runtime.spawn(async move {
            let api = hub.api.scoped(epoch);
            let cache = hub.profile.join("cache").join(user.id.to_string()).join("profiles");
            if tokio::fs::create_dir_all(&cache).await.is_err() { return; }
            let mut paths = Vec::new();
            for image in [user.avatar_storage_id,user.banner_storage_id] {
                if let Some(id) = image {
                    match api.download_verified_file(id,Some(&cache),CancellationToken::new(),Arc::new(|_,_|{})).await {
                        Ok(download) if hub.api.epoch() == epoch => {
                            paths.push(Some(hub.retain_profile_file(id,download.file)));
                        }
                        _ => return,
                    }
                } else { paths.push(None); }
            }
            if hub.profile_image_intents() == image_intents {
                hub.emit(epoch, ChatEvent::OwnProfileImages {
                    avatar: paths[0].clone(), banner: paths[1].clone(),
                    clear_missing: user.pill_style.is_some(), image_intents,
                });
            }
        });
    }
    pub fn update_profile(&self, patch: Value) -> Result<(), String> {
        self.queue(Command::Profile(patch))
    }
    pub fn share_profile_image(self: &Arc<Self>, path: PathBuf, banner: bool) -> Result<(), String> {
        self.change_profile_image(Some(path), banner)
    }
    fn change_profile_image(self: &Arc<Self>, path: Option<PathBuf>, banner: bool) -> Result<(), String> {
        if !self.session_alive() { return Err("Sign in before sharing a profile image.".into()); }
        let epoch = self.api.epoch();
        let index = usize::from(banner);
        let cancel = CancellationToken::new();
        let intent = {
            let _user = self.user.lock().unwrap();
            let intent = self.profile_image_intents[index].fetch_add(1, Ordering::AcqRel) + 1;
            self.profile_image_pending[index].store(intent, Ordering::Release);
            if let Some(previous) = self.profile_image_cancels[index].lock().unwrap().replace(cancel.clone()) {
                previous.cancel();
            }
            intent
        };
        let hub = self.clone();
        self.work.fetch_add(1, Ordering::AcqRel);
        self.runtime.spawn(async move {
            struct Busy(Arc<Hub>);
            impl Drop for Busy { fn drop(&mut self) { self.0.work.fetch_sub(1, Ordering::AcqRel); } }
            let _busy = Busy(hub.clone());
            let api = hub.api.scoped(epoch);
            let result = async {
                if cancel.is_cancelled() { return Ok::<_, String>(false); }
                let upload = if let Some(path) = path {
                    let image = tokio::task::spawn_blocking(move || screenshare::profile_images::prepare(&path, banner))
                        .await.map_err(|_| "Could not prepare profile image.".to_string())??;
                    Some(api.upload_file(image.path(), "image/png", "avatar", None, cancel.clone())
                        .await.map_err(|e| e.to_string())?.id)
                } else { None };
                // Serialize PATCH requests and their user snapshots; an older upload
                // cannot finish after a newer removal and restore the removed image.
                let _write = hub.profile_image_write.lock().await;
                if hub.api.epoch() != epoch || hub.profile_image_intents[index].load(Ordering::Acquire) != intent {
                    return Ok::<_, String>(false);
                }
                let field = if banner { "banner_upload_id" } else { "avatar_upload_id" };
                let user: models::User = api.mutate(Method::PATCH, "users/me", Some(json!({(field):upload})))
                    .await.map_err(|e| e.to_string())?;
                if hub.api.epoch() == epoch { *hub.user.lock().unwrap() = Some(user); }
                Ok(hub.api.epoch() == epoch && hub.profile_image_intents[index].load(Ordering::Acquire) == intent)
            }.await;
            let _ = hub.profile_image_pending[index].compare_exchange(intent, 0, Ordering::AcqRel, Ordering::Acquire);
            if hub.api.epoch() != epoch || hub.profile_image_intents[index].load(Ordering::Acquire) != intent {
                return;
            }
            match result {
                Ok(true) => {
                    hub.emit(epoch, ChatEvent::ProfileImageShared(Ok(())));
                    hub.sync_self_images();
                }
                Ok(false) => {}
                Err(error) => hub.emit(epoch, ChatEvent::ProfileImageShared(Err(error))),
            }
        });
        Ok(())
    }
    pub fn view_profile(self: &Arc<Self>, contact: &str, request: i32) -> Result<(), String> {
        let conversation = Uuid::parse_str(contact).map_err(|_| "Choose a connected contact.")?;
        let peer = *self.peers.lock().unwrap().get(&conversation).ok_or("Contact is no longer available.")?;
        let owner = self.current_user().ok_or("Sign in to view profiles.")?.id;
        let epoch = self.api.epoch();
        let cancel = CancellationToken::new();
        if let Some(old) = self.profile_read.lock().unwrap().replace(cancel.clone()) { old.cancel(); }
        let contact = contact.to_string();
        let hub = self.clone();
        self.runtime.spawn(async move {
            let api = hub.api.scoped(epoch);
            let result = async {
                let user: models::User = api.get(&format!("users/{peer}/profile")).await.map_err(|e| e.to_string())?;
                let cache = hub.profile.join("cache").join(owner.to_string()).join("profiles");
                tokio::fs::create_dir_all(&cache).await.map_err(|_| "Could not prepare private profile cache.")?;
                let mut paths = Vec::new();
                for image in [user.avatar_storage_id, user.banner_storage_id] {
                    if let Some(id) = image {
                        let download = api.download_verified_file(id, Some(&cache), cancel.clone(), Arc::new(|_,_|{}))
                            .await.map_err(|e| e.to_string())?;
                        if hub.api.epoch() != epoch || cancel.is_cancelled() { return Err("Profile request cancelled.".into()); }
                        paths.push(Some(hub.retain_profile_file(id,download.file)));
                    } else { paths.push(None); }
                }
                Ok::<_, String>(ChatEvent::PublicProfile {
                    contact: contact.clone(), request, user: user.username, name: user.display_name,
                    bio: user.bio, status: user.status_text.unwrap_or_default(),
                    style: user.pill_style.unwrap_or(0),
                    primary: user.accent_color.unwrap_or_else(|| "#3066b8".into()),
                    secondary: user.pill_secondary_color.unwrap_or_else(|| "#532bd4".into()),
                    avatar: paths[0].clone(), banner: paths[1].clone(),
                })
            }.await;
            if cancel.is_cancelled() { return; }
            match result {
                Ok(event) => hub.emit(epoch, event),
                Err(error) => hub.emit(epoch, ChatEvent::PublicProfileFailed { contact, request, error }),
            }
        });
        Ok(())
    }
    pub fn update_presence(&self, selection: i32) -> Result<(), String> {
        let status = match selection {
            // The backend derives offline from disconnect; a connected user
            // choosing the UI's Offline option must publish invisible.
            0 => "online",
            1 => "idle",
            2 => "dnd",
            3 => "invisible",
            _ => return Err("Invalid presence selection.".into()),
        };
        if !self.session_alive() {
            return Err("Sign in before changing your status.".into());
        }
        let commands = self.realtime_commands.lock().unwrap();
        let commands = commands
            .as_ref()
            .ok_or("Presence connection is unavailable.")?;
        commands
            .try_send(json!({"op":"presence.update","status":status}))
            .map_err(|_| "Presence queue is busy. Try again shortly.")?;
        *self.desired_presence.lock().unwrap() = status;
        Ok(())
    }
    pub fn discard_pending_send(&self, conversation: &str) -> Result<(), String> {
        let scope = Uuid::parse_str(conversation).map_err(|_| "Invalid conversation.")?;
        let mut pending = self.pending.lock().unwrap();
        if pending
            .get(&scope)
            .is_some_and(|operation| operation.inflight)
        {
            return Err("Wait for the active send before discarding it.".into());
        }
        if let Some(operation) = pending.get(&scope) {
            let attempts = std::iter::once(operation.upload.clone())
                .chain(operation.extra_uploads.clone())
                .collect();
            self.commands.get().unwrap().send(
                self,
                operation.epoch,
                Command::DiscardUploads {
                    conversation: scope,
                    attempts,
                },
            )?;
            pending.remove(&scope);
        }
        Ok(())
    }
    fn dispatch_end_call(self: &Arc<Self>, epoch: u64, conversation: Uuid, call_id: Uuid) {
        if let Err(error) = self.commands.get().unwrap().send(
            self,
            epoch,
            Command::Call {
                conversation,
                call_id,
                action: "end",
            },
        ) {
            self.emit(epoch, ChatEvent::Failure(error));
        }
    }
    /// Fetch only the selected attachment, without occupying the command worker.
    pub fn request_download(self: &Arc<Self>, conversation: &str, id: i32) -> Result<(), String> {
        self.request_download_at(conversation, id, 0)
    }
    pub fn request_download_at(
        self: &Arc<Self>,
        conversation: &str,
        id: i32,
        index: i32,
    ) -> Result<(), String> {
        self.request_download_with_destination(conversation,id,index,None)
    }
    pub fn request_download_to(self: &Arc<Self>, conversation: &str, id: i32, index: i32, target: std::path::PathBuf) -> Result<(), String> {
        if !target.is_absolute() {return Err("Choose an absolute save destination.".into());}
        self.request_download_with_destination(conversation,id,index,Some(target))
    }
    fn request_download_with_destination(self: &Arc<Self>, conversation: &str, id: i32, index: i32, target: Option<std::path::PathBuf>) -> Result<(), String> {
        if !self.session_alive() {
            return Err("Sign in before downloading attachments.".into());
        }
        let epoch = self.api.epoch();
        let scope = Uuid::parse_str(conversation).map_err(|_| "Invalid conversation.")?;
        let server = self.identities.lock().unwrap().server(id, scope)?;
        if self
            .revisions
            .lock()
            .unwrap()
            .updates
            .get(&server)
            .is_some_and(|(_, message)| message.is_none())
        {
            return Err("This message was deleted.".into());
        }
        let attachment = self.remote_messages.lock().unwrap().get(&server)
            .and_then(|message| message.attachments.get(usize::try_from(index).ok()?).cloned())
            .ok_or("That attachment is unavailable.")?;
        let upload = attachment.upload_id;
        let cancel = CancellationToken::new();
        let user = self.current_user().ok_or("Session unavailable.")?;
        {
            let mut downloads = self.downloads.lock().unwrap();
            if downloads.contains_key(&upload) {
                return Ok(());
            }
            downloads.insert(upload, cancel.clone());
        }
        let hub = self.clone();
        self.work.fetch_add(1, Ordering::AcqRel);
        self.runtime.spawn(async move {
            struct Busy(Arc<Hub>);
            impl Drop for Busy {
                fn drop(&mut self) {
                    self.0.work.fetch_sub(1, Ordering::AcqRel);
                }
            }
            let _busy = Busy(hub.clone());
            let api = hub.api.scoped(epoch);
            let result = async {
                if let Some(target)=target {
                    let parent=target.parent().ok_or("Save destination unavailable")?;
                    // A private staging directory on the destination filesystem permits
                    // atomic publication without chmod'ing the user's Downloads directory.
                    let staging=parent.join(".flint-partials").join(user.id.to_string());
                    tokio::fs::create_dir_all(&staging).await.map_err(|_|"Could not prepare download destination")?;
                    let download=api.download_verified_file(upload,Some(&staging),cancel.clone(),Arc::new(|_,_|{})).await.map_err(|e|e.to_string())?;
                    let current:models::Upload=api.get(&format!("uploads/{upload}")).await.map_err(|e|e.to_string())?;
                    if current.state!="ready" || hub.api.epoch()!=epoch || cancel.is_cancelled() {return Err("Download cancelled".into());}
                    download.file.persist(&target).map_err(|_|"Could not publish verified download")?;
                    hub.emit(epoch,ChatEvent::TransferProgress("Attachment saved.".into()));
                    return Ok::<(),String>(());
                }
                if !hub.files.lock().unwrap().contains_key(&upload) {
                    let cache = hub.profile.join("cache").join(user.id.to_string());
                    tokio::fs::create_dir_all(&cache)
                        .await
                        .map_err(|_| "Could not prepare private attachment cache.".to_string())?;
                    let download = api
                        .cache_chat_attachment(&attachment, Some(&cache), cancel.clone())
                        .await
                        .map_err(|error| error.to_string())?;
                    if hub.api.epoch() != epoch || cancel.is_cancelled() {
                        return Err("Account changed.".into());
                    }
                    hub.files.lock().unwrap().insert(upload, download.file);
                }
                let mut revisions = hub.revisions.lock().unwrap();
                if revisions
                    .updates
                    .get(&server)
                    .is_some_and(|(_, message)| message.is_none())
                {
                    return Err("This message was deleted.".into());
                }
                let latest = hub
                    .remote_messages
                    .lock()
                    .unwrap()
                    .get(&server)
                    .cloned()
                    .ok_or("Attachment is unavailable.")?;
                let message = hub.message(epoch, latest)?;
                revisions.record(server, Some(message.clone()));
                hub.emit(epoch, ChatEvent::MessageUpsert(message));
                Ok::<(), String>(())
            }
            .await;
            if hub.api.epoch() == epoch {
                hub.downloads.lock().unwrap().remove(&upload);
                let conversation = scope.to_string();
                let event = match result {
                    Ok(()) => ChatEvent::AttachmentReady { conversation, id, index },
                    Err(error) => ChatEvent::AttachmentFailed { conversation, id, index, error },
                };
                hub.emit(epoch, event);
            }
        });
        Ok(())
    }
    pub fn pending_work(&self) -> bool {
        self.work.load(Ordering::Acquire) > 0 || self.reconciliation.lock().unwrap().has_work()
    }
    pub fn session_alive(&self) -> bool {
        self.current_user().is_some()
            && self.authenticated_epoch.load(Ordering::Acquire) == self.api.epoch()
    }
    #[cfg(target_os = "android")]
    pub fn end_android_call(self: &Arc<Self>, media_id: &str) {
        let _guard = self.session_apply.lock().unwrap();
        let mut slot = self.rtc.lock().unwrap();
        if !self.session_alive() || !slot.as_ref().is_some_and(|rtc| rtc.belongs_to(media_id)) {
            return;
        }
        if let Some(rtc) = slot.take() {
            rtc.cancel();
        }
        drop(slot);
        self.allowed_call.lock().unwrap().take();
        if let Some(stop) = self.media_join.lock().unwrap().take() {
            stop.cancel();
        }
        if let Some(call) = self.call.lock().unwrap().take() {
            self.emit(
                self.api.epoch(),
                ChatEvent::CallEnded {
                    conversation: call.conversation.to_string(),
                },
            );
            self.dispatch_end_call(self.api.epoch(), call.conversation, call.id);
        }
    }
    #[cfg(target_os = "android")]
    fn resumed_call(&self) -> Option<(String, bool, bool)> {
        let call = self.call.lock().unwrap();
        let call = call.as_ref()?;
        if *self.allowed_call.lock().unwrap() != Some(call.id) || !self.session_alive() {
            return None;
        }
        self.rtc().map(|rtc| {
            rtc.poll();
            (
                call.conversation.to_string(),
                rtc.is_muted(),
                rtc.connected.load(Ordering::Acquire),
            )
        })
    }
    pub fn rtc(&self) -> Option<Arc<screenshare::rtc::Rtc>> {
        self.rtc.lock().unwrap().clone()
    }
    fn clear_local(&self) {
        {
            let mut stop = self.session_stop.lock().unwrap();
            stop.cancel();
            *stop = CancellationToken::new();
        }
        let mut reconciliation = self.reconciliation.lock().unwrap();
        let _session = self.session_apply.lock().unwrap();
        *reconciliation = Default::default();
        for index in 0..2 {
            self.profile_image_intents[index].fetch_add(1, Ordering::AcqRel);
            self.profile_image_pending[index].store(0, Ordering::Release);
            if let Some(cancel) = self.profile_image_cancels[index].lock().unwrap().take() { cancel.cancel(); }
        }
        self.generation.fetch_add(1, Ordering::AcqRel);
        if let Some(stop) = self.media_join.lock().unwrap().take() {
            stop.cancel();
        }
        if let Some(rtc) = self.rtc.lock().unwrap().take() {
            rtc.cancel();
        }
        if let Some(cancel) = self.realtime_stop.lock().unwrap().take() {
            cancel.cancel();
        }
        *self.realtime_commands.lock().unwrap() = None;
        *self.desired_presence.lock().unwrap() = "online";
        *self.logout_feedback.lock().unwrap() = None;
        *self.user.lock().unwrap() = None;
        *self.identities.lock().unwrap() = Identities::default();
        self.files.lock().unwrap().clear();
        self.playback.lock().unwrap().take();
        self.profile_files.lock().unwrap().clear();
        self.events.lock().unwrap().clear();
        self.presence.lock().unwrap().clear();
        self.peers.lock().unwrap().clear();
        self.usernames.lock().unwrap().clear();
        self.refresh_pending.store(false, Ordering::Release);
        for (_, pending) in self.pending.lock().unwrap().drain() {
            pending.cancel.cancel();
        }
        for (_, cancel) in self.downloads.lock().unwrap().drain() {
            cancel.cancel();
        }
        *self.revisions.lock().unwrap() = MessageRevisions::default();
        self.remote_messages.lock().unwrap().clear();
        self.peer_read.lock().unwrap().clear();
        self.delivered.lock().unwrap().clear();
        self.delivery_queue.lock().unwrap().clear();
        self.history.lock().unwrap().clear();
        *self.allowed_call.lock().unwrap() = None;
        *self.call.lock().unwrap() = None;
    }
    fn authenticated(self: &Arc<Self>, user: models::User) {
        *self.user.lock().unwrap() = Some(user);
        let epoch = self.api.epoch();
        self.authenticated_epoch.store(epoch, Ordering::Release);
        self.emit(epoch, ChatEvent::Reset);
        self.request_refresh(epoch);
        let stop = CancellationToken::new();
        *self.realtime_stop.lock().unwrap() = Some(stop.clone());
        let (events, mut receiver) = tokio::sync::mpsc::channel(128);
        let (commands, command_receiver) = tokio::sync::mpsc::channel(32);
        *self.realtime_commands.lock().unwrap() = Some(commands.clone());
        let (progress, applied) = tokio::sync::watch::channel(0);
        self.reconciliation.lock().unwrap().progress = Some(progress);
        let api = Arc::new(self.api.scoped(epoch));
        self.runtime.spawn(realtime::run(
            api,
            stop.clone(),
            events,
            command_receiver,
            applied,
        ));
        let weak = Arc::downgrade(self);
        self.runtime.spawn(async move {
            let _keep_commands = commands;
            while let Some(event) = receiver.recv().await {
                let Some(hub) = weak.upgrade() else { break };
                if stop.is_cancelled() || hub.api.epoch() != epoch || event.epoch() != epoch {
                    break;
                }
                match event {
                    realtime::Event::Envelope(_, envelope) => {
                        if let Err(error) = hub.remote_event(epoch, &envelope).await {
                            hub.emit(epoch, ChatEvent::Failure(error));
                            hub.request_snapshot_for_event(epoch, envelope.sequence);
                            hub.finish_remote_event(epoch, envelope.sequence);
                            hub.request_refresh(epoch);
                        }
                    }
                    realtime::Event::Resync(_, cursor) => {
                        hub.require_snapshot(epoch, cursor);
                    }
                    realtime::Event::State(_, state) if state == "connected" => {
                        hub.retry_failed_reconciliation(epoch);
                        let status = *hub.desired_presence.lock().unwrap();
                        let _ = _keep_commands
                            .try_send(json!({"op":"presence.update","status":status}));
                        hub.request_refresh(epoch);
                    }
                    realtime::Event::State(_, state)
                        if state == "unauthenticated" || state == "session_expired" =>
                    {
                        hub.clear_local();
                        hub.emit(
                            epoch,
                            ChatEvent::Failure("Your session expired. Sign in again.".into()),
                        );
                    }
                    _ => {}
                }
            }
        });
    }
    async fn snapshot(self: &Arc<Self>, epoch: u64) -> Result<(), String> {
        let api = self.snapshot_api.scoped(epoch);
        let start = self.revisions.lock().unwrap().revision;
        let user = self.current_user().ok_or("Sign in again.")?;
        let mut conversations: models::Page<models::Conversation> = api
            .get("direct-conversations")
            .await
            .map_err(|e| e.to_string())?;
        let requests: Value = api.get("friends/requests").await.map_err(|e| e.to_string())?;
        let mut request_rows = Vec::new();
        for item in requests["items"].as_array().into_iter().flatten().filter(|r| r["state"] == "pending") {
            let incoming = item["direction"] == "incoming";
            let peer = &item[if incoming { "sender" } else { "recipient" }];
            request_rows.push(Contact { id:item["id"].as_str().ok_or("Invalid request.")?.into(),name:format!("{} · {}",peer["username"].as_str().unwrap_or("User"),if incoming { "Incoming" } else { "Pending" }),presence:Presence::Unknown,avatar:0,avatar_path:None,unread:if incoming { 1 } else { 0 } });
        }
        self.emit(epoch, ChatEvent::FriendRequests(request_rows));
        let call_revision = self.call_revision.load(Ordering::Acquire);
        let calls: models::Page<models::DirectCall> = api
            .get("media/direct-calls")
            .await
            .map_err(|e| e.to_string())?;
        self.accept_call_snapshot(epoch, call_revision, calls.items);
        let friends: Value = api.get("friends").await.map_err(|e| e.to_string())?;
        for friend in friends["items"].as_array().into_iter().flatten() {
            let peer: models::User = serde_json::from_value(friend["user"].clone())
                .map_err(|_| "Invalid friend response.")?;
            if !conversations
                .items
                .iter()
                .any(|c| c.participants.iter().any(|p| p.id == peer.id))
            {
                let conversation = api
                    .mutate(
                        Method::POST,
                        "direct-conversations",
                        Some(json!({"participant_id":peer.id})),
                    )
                    .await
                    .map_err(|e| e.to_string())?;
                conversations.items.push(conversation);
            }
        }
        let mut contacts = Vec::new();
        let mut messages = Vec::new();
        let mut history_remote = Vec::new();
        let mut peers = HashMap::new();
        for conversation in conversations.items {
            let Some(peer) = conversation.participants.iter().find(|p| p.id != user.id) else {
                continue;
            };
            peers.insert(conversation.id, peer.id);
            {
                let _session = self.account_apply(epoch)?;
                // Bind the authenticated peer before requesting history/receipts.
                // A concurrent event can then advance the marker even while the
                // rest of this snapshot is still loading.
                self.peers.lock().unwrap().insert(conversation.id, peer.id);
                self.usernames
                    .lock()
                    .unwrap()
                    .insert(peer.id, peer.username.clone());
            }
            let avatar_path = if let Some(id) = peer.avatar_storage_id {
                if let Some(file) = self.profile_files.lock().unwrap().get(&id) { Some(file.path().to_path_buf()) } else { None }
            } else { None };
            let avatar_path = if avatar_path.is_some() || peer.avatar_storage_id.is_none() { avatar_path } else {
                let cache = self.profile.join("cache").join(user.id.to_string()).join("profiles");
                tokio::fs::create_dir_all(&cache).await.map_err(|e| e.to_string())?;
                match api.download_verified_file(peer.avatar_storage_id.unwrap(),Some(&cache),CancellationToken::new(),Arc::new(|_,_|{})).await {
                    Ok(download) => Some(self.retain_profile_file(peer.avatar_storage_id.unwrap(),download.file)),
                    Err(_) => None,
                }
            };
            contacts.push(Contact {
                id: conversation.id.to_string(),
                name: peer.display_name.clone(),
                presence: self
                    .presence
                    .lock()
                    .unwrap()
                    .get(&peer.id)
                    .cloned()
                    .unwrap_or(Presence::Unknown),
                avatar: 0,
                avatar_path,
                unread: 0,
            });
            let history: models::Page<models::Message> = api
                .get(&format!(
                    "direct-conversations/{}/messages?limit=100",
                    conversation.id
                ))
                .await
                .map_err(|e| e.to_string())?;
            {
                let _session = self.account_apply(epoch)?;
                self.history.lock().unwrap().insert(
                    conversation.id,
                    HistoryCursor {
                        next: history.next_cursor.clone(),
                        inflight: false,
                    },
                );
            }
            let mut received = None;
            for message in history.items.into_iter().rev() {
                if message.is_deleted || message.deleted_at.is_some() {
                    // Canonical tombstones must also suppress old creation
                    // events replayed concurrently with this snapshot.
                    self.delete_message(epoch, message.id, message.direct_conversation_id)?;
                    continue;
                }
                let newer_than_cache = self
                    .remote_messages
                    .lock()
                    .unwrap()
                    .get(&message.id)
                    .is_some_and(|cached| {
                        message.updated_at.unwrap_or(message.created_at)
                            > cached.updated_at.unwrap_or(cached.created_at)
                    });
                if newer_than_cache {
                    self.upsert_message(epoch, message.clone())?;
                }
                messages.push(self.message(epoch, message.clone())?);
                if message.author_id == Some(peer.id) && message.direct_conversation_id == Some(conversation.id) {
                    received = Some((message.created_at, message.id));
                }
                history_remote.push(message);
            }
            if let Some(id) = received {
                self.queue_delivery(epoch, conversation.id, id);
            }
            if let Ok(data) = api.get::<Value>(&format!("direct-conversations/{}/receipts", conversation.id)).await {
                if data["user_id"] == peer.id.to_string() {
                    self.advance_marker(epoch, conversation.id, &data["delivered"], "message_id", false);
                    self.advance_marker(epoch, conversation.id, &data["read"], "message_id", true);
                }
            }
            let ticket = self
                .reconciliation
                .lock()
                .unwrap()
                .unread_ticket(conversation.id);
            let read: Value = api
                .get(&format!(
                    "direct-conversations/{}/read-state",
                    conversation.id
                ))
                .await
                .map_err(|e| e.to_string())?;
            let unread = read["unread_count"]
                .as_u64()
                .and_then(|count| usize::try_from(count).ok())
                .ok_or("Invalid unread response.")?;
            let mut state = self.reconciliation.lock().unwrap();
            if self.api.epoch() != epoch || self.current_user().is_none() {
                return Err("Account changed.".into());
            }
            if state.unread_versions.get(&conversation.id) == Some(&ticket) {
                state.unread.insert(conversation.id, unread);
            }
            contacts.last_mut().unwrap().unread =
                state.unread.get(&conversation.id).copied().unwrap_or(0);
        }
        let unread_state = self.reconciliation.lock().unwrap();
        let _session = self.session_apply.lock().unwrap();
        if self.api.epoch() != epoch || self.current_user().is_none() {
            return Err("Account changed.".into());
        }
        for contact in &mut contacts {
            if let Ok(scope) = Uuid::parse_str(&contact.id) {
                if let Some(unread) = unread_state.unread.get(&scope) {
                    contact.unread = *unread;
                }
            }
        }
        let revisions = self.revisions.lock().unwrap();
        revisions.reconcile(start, &mut messages, &self.identities.lock().unwrap());
        let identities = self.identities.lock().unwrap();
        let mut remote = self.remote_messages.lock().unwrap();
        for message in history_remote {
            if revisions
                .updates
                .get(&message.id)
                .is_some_and(|(revision, update)| *revision > start || update.is_none())
            {
                continue;
            }
            remote.insert(message.id, message);
        }
        messages.sort_by_key(|message| {
            identities
                .by_ui
                .get(&message.id)
                .and_then(|(server, _)| remote.get(server))
                .map(|m| m.created_at)
        });
        if epoch != self.api.epoch() {
            return Err("Account changed.".into());
        }
        *self.peers.lock().unwrap() = peers;
        self.emit(epoch, ChatEvent::Snapshot { contacts, messages });
        Ok(())
    }
    fn message(&self, epoch: u64, message: models::Message) -> Result<Message, String> {
        let _session = self.session_apply.lock().unwrap();
        self.message_locked(epoch, message)
    }
    fn message_locked(&self, epoch: u64, message: models::Message) -> Result<Message, String> {
        struct Busy<'a>(&'a AtomicUsize);
        impl Drop for Busy<'_> {
            fn drop(&mut self) {
                self.0.fetch_sub(1, Ordering::AcqRel);
            }
        }
        self.work.fetch_add(1, Ordering::AcqRel);
        let _busy = Busy(&self.work);
        if self.api.epoch() != epoch {
            return Err("Account changed.".into());
        }
        let conversation = message
            .direct_conversation_id
            .ok_or("Unsupported conversation response.")?;
        let id = self
            .identities
            .lock()
            .unwrap()
            .map(message.id, conversation)?;
        if let Some(reply) = message.reply_to_id.filter(|reply| *reply != message.id) {
            self.identities.lock().unwrap().map(reply, conversation)?;
        }
        let user = self.current_user().ok_or("Session unavailable.")?;
        let outgoing = message.author_id == Some(user.id);
        let mut attachment = None;
        if let Some(remote) = message.attachments.first() {
            attachment = Some(Attachment {
                #[cfg(target_os = "android")]
                import_lease: None,
                path: self
                    .files
                    .lock()
                    .unwrap()
                    .get(&remote.upload_id)
                    .map(|file| file.path().to_path_buf())
                    .unwrap_or_default(),
                name: remote.filename.clone(),
                bytes: remote.size,
                mime: remote.content_type.clone(),
            });
        }
        Ok(Message {
            id,
            conversation: conversation.to_string(),
            author: if outgoing {
                user.username
            } else if let Some(author) = message.author_id {
                self.usernames
                    .lock()
                    .unwrap()
                    .get(&author)
                    .cloned()
                    .unwrap_or_else(|| "Unknown user".into())
            } else {
                "System".into()
            },
            body: message.content.unwrap_or_default(),
            sent_at: Some(message.created_at.timestamp()),
            time: {
                #[cfg(target_os = "android")]
                {
                    crate::native::request(
                        "formatTime",
                        &message.created_at.timestamp_millis().to_string(),
                    )
                    .unwrap_or_else(|_| message.created_at.format("%H:%M").to_string())
                }
                #[cfg(not(target_os = "android"))]
                {
                    message
                        .created_at
                        .with_timezone(&chrono::Local)
                        .format("%H:%M")
                        .to_string()
                }
            },
            outgoing,
            edited: message.updated_at.is_some(),
            attachment,
        })
    }
    /// Release bulky canonical snapshots and cached files outside the rendered window.
    /// Keep tombstones for this session so delayed realtime cannot resurrect deletions.
    fn retain_display(&self, messages: &[Message]) {
        if self.refresh_pending.load(Ordering::Acquire)
            || self.history.lock().unwrap().values().any(|h| h.inflight)
        {
            return;
        }
        let mut visible: std::collections::HashSet<_> = messages.iter().map(|m| m.id).collect();
        for (_, event) in self.events.lock().unwrap().iter() {
            match event {
                ChatEvent::MessageUpsert(m) => {
                    visible.insert(m.id);
                }
                ChatEvent::OlderPage { messages, .. } | ChatEvent::Snapshot { messages, .. } => {
                    visible.extend(messages.iter().map(|m| m.id));
                }
                _ => {}
            }
        }
        let mut revisions = self.revisions.lock().unwrap();
        let mut identities = self.identities.lock().unwrap();
        let mut remote = self.remote_messages.lock().unwrap();
        let downloads = self.downloads.lock().unwrap();
        remote.retain(|server, message| {
            identities
                .by_server
                .get(server)
                .is_some_and(|id| visible.contains(id))
                || message
                    .attachments
                    .iter()
                    .any(|a| downloads.contains_key(&a.upload_id))
        });
        revisions
            .updates
            .retain(|server, (_, update)| update.is_none() || remote.contains_key(server));
        identities.by_server.retain(|server, _| {
            remote.contains_key(server) || revisions.updates.contains_key(server)
        });
        identities.by_ui.retain(|_, (server, _)| {
            remote.contains_key(server) || revisions.updates.contains_key(server)
        });
        let uploads: std::collections::HashSet<_> = remote
            .values()
            .flat_map(|m| m.attachments.iter().map(|a| a.upload_id))
            .collect();
        self.files
            .lock()
            .unwrap()
            .retain(|id, _| uploads.contains(id) || downloads.contains_key(id));
    }
    fn upsert_message(&self, epoch: u64, remote: models::Message) -> Result<(), String> {
        let _session = self.session_apply.lock().unwrap();
        if self.api.epoch() != epoch || self.current_user().is_none() {
            return Err("Account changed.".into());
        }
        let mut revisions = self.revisions.lock().unwrap();
        if revisions
            .updates
            .get(&remote.id)
            .is_some_and(|(_, message)| message.is_none())
        {
            return Ok(());
        }
        if self
            .remote_messages
            .lock()
            .unwrap()
            .get(&remote.id)
            .is_some_and(|previous| {
                previous.updated_at.unwrap_or(previous.created_at)
                    > remote.updated_at.unwrap_or(remote.created_at)
                    || (previous.updated_at == remote.updated_at
                        && previous.reactions_revision > remote.reactions_revision)
            })
        {
            return Ok(());
        }
        let message = self.message_locked(epoch, remote.clone())?;
        self.remote_messages
            .lock()
            .unwrap()
            .insert(remote.id, remote.clone());
        revisions.record(remote.id, Some(message.clone()));
        self.emit(epoch, ChatEvent::MessageUpsert(message));
        Ok(())
    }
    fn delete_message(
        &self,
        epoch: u64,
        id: Uuid,
        conversation: Option<Uuid>,
    ) -> Result<(), String> {
        let _session = self.session_apply.lock().unwrap();
        if self.api.epoch() != epoch || self.current_user().is_none() {
            return Err("Account changed.".into());
        }
        let mut revisions = self.revisions.lock().unwrap();
        revisions.record(id, None);
        self.remote_messages.lock().unwrap().remove(&id);
        let known = {
            let identities = self.identities.lock().unwrap();
            identities
                .by_server
                .get(&id)
                .and_then(|ui| identities.by_ui.get(ui).map(|(_, scope)| (*ui, *scope)))
        };
        let known = known.or_else(|| {
            conversation.and_then(|scope| {
                self.identities
                    .lock()
                    .unwrap()
                    .map(id, scope)
                    .ok()
                    .map(|ui| (ui, scope))
            })
        });
        if let Some((ui, scope)) = known {
            self.emit(
                epoch,
                ChatEvent::MessageDeleted {
                    conversation: scope.to_string(),
                    id: ui,
                },
            );
        }
        Ok(())
    }
    // One in-flight PUT per session and chat. Never hold the socket reader
    // behind HTTP. A later snapshot retries the watermark after transport loss.
    fn queue_delivery(&self, epoch: u64, scope: Uuid, position: (chrono::DateTime<chrono::Utc>, Uuid)) {
        let Ok(_guard) = self.account_apply(epoch) else { return };
        let queue = self.delivery_queue.clone();
        let key = (epoch, scope);
        {
            let mut pending = queue.lock().unwrap();
            if let Some(latest) = pending.get_mut(&key) {
                *latest = (*latest).max(position);
                return;
            }
            pending.insert(key, position);
        }
        let api = self.api.scoped(epoch);
        self.runtime.spawn(async move {
            loop {
                let Some(sent) = queue.lock().unwrap().get(&key).copied() else { return };
                let _ = api.request::<Value>(
                    Method::PUT, &format!("direct-conversations/{scope}/delivery"),
                    Some(json!({"message_id":sent.1})), None,
                ).await;
                let mut pending = queue.lock().unwrap();
                if pending.get(&key) == Some(&sent) {
                    pending.remove(&key);
                    return;
                }
            }
        });
    }

    fn record_read(&self, scope: Uuid, position: MessagePosition, at: Option<chrono::DateTime<chrono::Utc>>) {
        let marker = PeerRead { position, at };
        self.peer_read.lock().unwrap().entry(scope).and_modify(|old| {
            if position > old.position || (position == old.position && old.at.is_none()) {
                *old = marker;
            }
        }).or_insert(marker);
    }

    fn advance_marker(&self, epoch: u64, scope: Uuid, data: &Value, key: &str, read: bool) {
        let Ok(id) = serde_json::from_value::<Uuid>(data[key].clone()) else { return };
        let Ok(time) = serde_json::from_value::<chrono::DateTime<chrono::Utc>>(data["created_at"].clone()) else { return };
        let Ok(_guard) = self.account_apply(epoch) else { return };
        if read {
            let at = data.get("read_at").or_else(|| data.get("last_read_at"))
                .and_then(|v| serde_json::from_value(v.clone()).ok());
            self.record_read(scope, (time, id), at);
            return;
        }
        self.delivered.lock().unwrap().entry(scope)
            .and_modify(|old| *old = (*old).max((time, id)))
            .or_insert((time, id));
    }

    async fn remote_event(
        self: &Arc<Self>,
        epoch: u64,
        envelope: &realtime::Envelope,
    ) -> Result<(), String> {
        if self.api.epoch() != epoch || self.current_user().is_none() {
            return Err("Account changed.".into());
        }
        if self
            .reconciliation
            .lock()
            .unwrap()
            .is_replay(envelope.sequence)
        {
            return Ok(());
        }
        match envelope.kind.as_str() {
            "message.created" | "message.updated" | "reaction.added" | "reaction.removed" => {
                let value = envelope.data.get("message").unwrap_or(&envelope.data);
                let message: models::Message = if envelope.kind == "message.updated"
                    && envelope.data.get("message_id").is_some()
                {
                    let id = envelope.data["message_id"]
                        .as_str()
                        .and_then(|id| Uuid::parse_str(id).ok())
                        .ok_or("Invalid realtime message identifier.")?;
                    if self
                        .revisions
                        .lock()
                        .unwrap()
                        .updates
                        .get(&id)
                        .is_some_and(|(_, message)| message.is_none())
                    {
                        self.finish_remote_event(epoch, envelope.sequence);
                        return Ok(());
                    }
                    self.request_reconciliation(
                        epoch,
                        ReconcileKey::Message(id),
                        None,
                        envelope.sequence,
                    )?;
                    self.finish_remote_event(epoch, envelope.sequence);
                    return Ok(());
                } else {
                    serde_json::from_value(value.clone())
                        .map_err(|_| "Invalid realtime message.")?
                };
                if message.is_deleted || message.deleted_at.is_some() {
                    self.delete_message(epoch, message.id, message.direct_conversation_id)?;
                } else {
                    let incoming_new = envelope.kind == "message.created"
                        && message.author_id != self.current_user().map(|user| user.id)
                        && !self
                            .remote_messages
                            .lock()
                            .unwrap()
                            .contains_key(&message.id);
                    let scope = message.direct_conversation_id;
                    if incoming_new {
                        if let Some(scope) = scope {
                            self.request_reconciliation(
                                epoch,
                                ReconcileKey::Unread(scope),
                                None,
                                envelope.sequence,
                            )?;
                        }
                    }
                    let position = (message.created_at, message.id);
                    self.upsert_message(epoch, message)?;
                    if let Some(dm) = scope.filter(|_| incoming_new) {
                        self.queue_delivery(epoch, dm, position);
                    }
                }
            }
            "message.deleted" => {
                if let Some(id) = envelope
                    .data
                    .get("message_id")
                    .or_else(|| envelope.data.get("id"))
                    .and_then(Value::as_str)
                    .and_then(|s| Uuid::parse_str(s).ok())
                {
                    let scope = envelope
                        .data
                        .get("direct_conversation_id")
                        .or_else(|| envelope.data.get("conversation_id"))
                        .and_then(Value::as_str)
                        .and_then(|value| Uuid::parse_str(value).ok())
                        .or_else(|| {
                            let identities = self.identities.lock().unwrap();
                            identities
                                .by_server
                                .get(&id)
                                .and_then(|ui| identities.by_ui.get(ui).map(|(_, scope)| *scope))
                        });
                    if let Some(scope) = scope {
                        self.request_reconciliation(
                            epoch,
                            ReconcileKey::Unread(scope),
                            None,
                            envelope.sequence,
                        )?;
                    } else {
                        // This event has no scope in realtime v1. A message
                        // outside the loaded page can still change unread.
                        self.request_snapshot_for_event(epoch, envelope.sequence);
                        self.request_refresh(epoch);
                    }
                    self.delete_message(epoch, id, scope)?;
                }
            }
            "typing.started" | "typing.stopped" => {
                let scope = envelope.data["conversation_id"]
                    .as_str()
                    .and_then(|s| Uuid::parse_str(s).ok());
                let user = envelope.data["user_id"]
                    .as_str()
                    .and_then(|s| Uuid::parse_str(s).ok());
                if let (Some(scope), Some(user)) = (scope, user) {
                    if self.peers.lock().unwrap().get(&scope) == Some(&user) {
                        self.emit(
                            epoch,
                            ChatEvent::TypingChanged {
                                contact_id: scope.to_string(),
                                typing: envelope.kind == "typing.started",
                            },
                        );
                    }
                }
            }
            "conversation.updated" if envelope.data.get("last_delivered_message_id").is_some() => {
                if let (Ok(scope), Ok(user)) = (
                    serde_json::from_value::<Uuid>(envelope.data["conversation_id"].clone()),
                    serde_json::from_value::<Uuid>(envelope.data["user_id"].clone()),
                ) {
                    if self.peers.lock().unwrap().get(&scope) == Some(&user) {
                        self.advance_marker(epoch, scope, &envelope.data, "last_delivered_message_id", false);
                        self.emit(epoch, ChatEvent::DeliveryChanged);
                    }
                }
            }
            "read_state.updated"
                if envelope.data["user_id"].as_str()
                    != self.current_user().map(|u| u.id.to_string()).as_deref() =>
            {
                let scope = envelope.data["scope"]
                    .as_str()
                    .and_then(|s| s.strip_prefix("d:"))
                    .and_then(|s| Uuid::parse_str(s).ok());
                let user = envelope.data["user_id"]
                    .as_str()
                    .and_then(|s| Uuid::parse_str(s).ok());
                let last = envelope.data["last_read_message_id"]
                    .as_str()
                    .and_then(|s| Uuid::parse_str(s).ok());
                if let (Some(scope), Some(user), Some(last)) = (scope, user, last) {
                    if self.peers.lock().unwrap().get(&scope) == Some(&user) {
                        let known = self.remote_messages.lock().unwrap().get(&last).cloned();
                        if let Some(target) = known {
                            let at = serde_json::from_value(envelope.data["last_read_at"].clone()).ok();
                            self.apply_peer_read(epoch, scope, target, at);
                        } else if serde_json::from_value::<chrono::DateTime<chrono::Utc>>(
                            envelope.data["created_at"].clone()
                        ).is_ok() {
                            self.advance_marker(epoch, scope, &envelope.data, "last_read_message_id", true);
                            self.emit(epoch, ChatEvent::DeliveryChanged);
                        } else {
                            self.request_reconciliation(
                                epoch,
                                ReconcileKey::PeerRead(scope),
                                Some(last),
                                envelope.sequence,
                            )?;
                        }
                    }
                }
            }
            "presence.changed" => {
                let _session = self.account_apply(epoch)?;
                if let Some(id) = envelope.data["user_id"]
                    .as_str()
                    .and_then(|s| Uuid::parse_str(s).ok())
                {
                    let status = match envelope.data["status"].as_str().unwrap_or("offline") {
                        "online" => Presence::Online,
                        "idle" => Presence::Away,
                        "dnd" | "busy" => Presence::Busy,
                        _ => Presence::Offline,
                    };
                    self.presence.lock().unwrap().insert(id, status.clone());
                    for (conversation, peer) in self.peers.lock().unwrap().iter() {
                        if *peer == id {
                            self.emit(
                                epoch,
                                ChatEvent::PresenceChanged {
                                    contact_id: conversation.to_string(),
                                    presence: status.clone(),
                                },
                            );
                        }
                    }
                }
            }
            "read_state.updated"
                if envelope.data["user_id"].as_str()
                    == self
                        .current_user()
                        .map(|user| user.id.to_string())
                        .as_deref() =>
            {
                if let Some(scope) = envelope.data["scope"]
                    .as_str()
                    .and_then(|scope| scope.strip_prefix("d:"))
                    .and_then(|scope| Uuid::parse_str(scope).ok())
                {
                    self.request_reconciliation(
                        epoch,
                        ReconcileKey::Unread(scope),
                        None,
                        envelope.sequence,
                    )?;
                }
            }
            "call.state_changed" => {
                let value = envelope.data.get("call").unwrap_or(&envelope.data);
                if let Ok(call) = serde_json::from_value::<models::DirectCall>(value.clone()) {
                    self.accept_call(epoch, call);
                }
            }
            "friend.requested"
            | "friend.request.rejected"
            | "friend.request.accepted"
            | "friend.removed"
            | "conversation.created"
            | "conversation.updated"
            | "user.profile_updated" => {
                if envelope.kind == "user.profile_updated" {
                    if let Some(user) = envelope.data["user"]["id"].as_str()
                        .and_then(|id| Uuid::parse_str(id).ok())
                    {
                        let contact = self.peers.lock().unwrap().iter()
                            .find_map(|(chat, peer)| (*peer == user).then(|| chat.to_string()));
                        if let Some(contact) = contact {
                            self.emit(epoch, ChatEvent::PeerProfileChanged { contact });
                        }
                    }
                }
                self.request_snapshot_for_event(epoch, envelope.sequence);
                self.request_refresh(epoch);
            }
            _ => {}
        }
        self.finish_remote_event(epoch, envelope.sequence);
        Ok(())
    }
    fn accept_call(self: &Arc<Self>, epoch: u64, call: models::DirectCall) {
        let _session = self.session_apply.lock().unwrap();
        self.accept_call_locked(epoch, call);
    }
    fn accept_call_snapshot(
        self: &Arc<Self>,
        epoch: u64,
        revision: u64,
        calls: Vec<models::DirectCall>,
    ) {
        let _session = self.session_apply.lock().unwrap();
        if self.call_revision.load(Ordering::Acquire) == revision {
            for call in calls {
                self.accept_call_locked(epoch, call);
            }
        }
    }
    fn accept_call_locked(self: &Arc<Self>, epoch: u64, call: models::DirectCall) {
        if self.api.epoch() != epoch || self.current_user().is_none() {
            return;
        }
        self.call_revision.fetch_add(1, Ordering::AcqRel);
        let incoming = call.state == "ringing"
            && call.expires_at > chrono::Utc::now()
            && self.current_user().is_some_and(|u| u.id != call.caller_id);
        let accepted = call.state == "accepted";
        let conversation = call.conversation_id;
        let mut current = self.call.lock().unwrap();
        // An older HTTP snapshot/start response must not reverse WebSocket acceptance.
        if current.as_ref().is_some_and(|active| active.id == call.call_id && active.state == "accepted" && call.state == "ringing") { return; }
        if current.as_ref().is_some_and(|active| {
            active.id != call.call_id && *self.allowed_call.lock().unwrap() == Some(active.id)
        }) {
            return;
        }
        if current
            .as_ref()
            .is_none_or(|active| active.id != call.call_id || active.state != call.state)
        {
            let state = match call.state.as_str() {
                "ringing" => "ringing",
                "accepted" => "accepted",
                "declined" => "declined",
                "ended" => "ended",
                "expired" => "expired",
                _ => "unknown",
            };
            crate::diagnostics::record(
                "call_state_received",
                &[
                    ("state", crate::diagnostics::Value::Code(state)),
                    ("incoming", crate::diagnostics::Value::Bool(incoming)),
                ],
            );
        }
        let notify = incoming
            && !current
                .as_ref()
                .is_some_and(|c| c.id == call.call_id && c.state == "ringing");
        let incoming_id = call.call_id;
        let incoming_expires = call.expires_at;
        let caller = call.caller_id;
        if call.state == "ended" || call.state == "declined" || call.state == "expired" {
            if current
                .as_ref()
                .is_some_and(|current| current.id != call.call_id)
            {
                return;
            }
            let newer_intent = self
                .allowed_call
                .lock()
                .unwrap()
                .is_some_and(|id| id != call.call_id);
            if !newer_intent {
                *self.allowed_call.lock().unwrap() = None;
                self.emit(
                    epoch,
                    ChatEvent::CallEnded {
                        conversation: conversation.to_string(),
                    },
                );
            }
            *current = None;
            if let Some(stop) = self.media_join.lock().unwrap().take() {
                stop.cancel();
            }
            if let Some(rtc) = self.rtc.lock().unwrap().take() {
                rtc.cancel();
            }
        } else {
            let started = current
                .as_ref()
                .filter(|c| c.id == call.call_id)
                .map(|c| c.started)
                .unwrap_or_else(Instant::now);
            *current = Some(CallState {
                conversation: call.conversation_id,
                id: call.call_id,
                state: call.state,
                started,
            });
        }
        drop(current);
        if notify {
            self.emit(
                epoch,
                ChatEvent::IncomingCall {
                    conversation: conversation.to_string(),
                    call_id: incoming_id.to_string(),
                    expires_at: incoming_expires,
                    caller: self
                        .usernames
                        .lock()
                        .unwrap()
                        .get(&caller)
                        .cloned()
                        .unwrap_or_else(|| "A friend".into()),
                },
            );
        }
        if !incoming {
            self.emit(
                epoch,
                ChatEvent::CallInvitationClosed {
                    call_id: incoming_id.to_string(),
                },
            );
        }
        let current_id = self.call.lock().unwrap().as_ref().map(|call| call.id);
        let locally_allowed =
            current_id.is_some() && *self.allowed_call.lock().unwrap() == current_id;
        if accepted && locally_allowed && self.rtc().is_none() {
            self.join_call_media(epoch, conversation, incoming_id);
        }
    }
    fn join_call_media(self: &Arc<Self>, epoch: u64, conversation: Uuid, call_id: Uuid) {
            let stop = MediaJoin::new();
            let mut joining = self.media_join.lock().unwrap();
            if joining.is_some() {
                return;
            }
            *joining = Some(stop.clone());
            drop(joining);
            let weak = Arc::downgrade(self);
            self.runtime.spawn(async move {
                let Some(hub) = weak.upgrade() else { return };
                let api = hub.api.scoped(epoch);
                let result = async {
                    #[cfg(target_os = "android")]
                    let codecs = screenshare::rtc::receive_codecs()?;
                    #[cfg(not(target_os = "android"))]
                    let codecs = {
                        let runtime = livekit::rtc_engine::lk_runtime::LkRuntime::instance();
                        let receive = runtime
                            .pc_factory()
                            .get_rtp_receiver_capabilities(libwebrtc::MediaType::Video);
                        let codecs: Vec<String> = ["h264", "h265", "av1", "vp8", "vp9"]
                            .into_iter()
                            .filter(|codec| {
                                receive.codecs.iter().any(|c| {
                                    c.mime_type.eq_ignore_ascii_case(&format!("video/{codec}"))
                                })
                            })
                            .map(str::to_owned)
                            .collect();
                        codecs
                    };
                    crate::diagnostics::record("media_grant_requested", &[]);
                    let grant = api
                        .media_token_with_codecs(
                            conversation,
                            "direct_call",
                            &["microphone", "camera", "screen_share", "screen_share_audio"],
                            Some(&codecs),
                        )
                        .await
                        .map_err(|e| {
                            crate::diagnostics::record(
                                "media_grant_failed",
                                &[("status", crate::diagnostics::Value::Count(e.status as u64))],
                            );
                            e.to_string()
                        })?;
                    crate::diagnostics::record(
                        "media_grant_received",
                        &[(
                            "sources",
                            crate::diagnostics::Value::Count(grant.publish_sources.len() as u64),
                        )],
                    );
                    let audio = hub.audio_settings.lock().unwrap().clone();
                    #[cfg(not(target_os = "android"))]
                    let connect = screenshare::rtc::Rtc::connect_with_muted_microphone(
                        &grant.server_url,
                        &grant.participant_token,
                        &audio.microphone,
                        audio.bitrate_bps,
                        audio.input_volume,
                        stop.token(),
                    );
                    #[cfg(target_os="android")]
                    let connect=
                    screenshare::rtc::Rtc::connect_with_audio_settings(
                        &grant.server_url,
                        &grant.participant_token,
                        // Android publishes only after the UI's current mute
                        // intent is applied, including changes during consent.
                        !cfg!(target_os = "android"),
                        &audio.microphone,
                        audio.bitrate_bps,
                        audio.input_volume,
                        audio.processing,
                        stop.clone(),
                    );
                    connect.await
                }
                .await;
                match result {
                    Ok(rtc) => {
                        // Commit under the same slot lock End clears before a
                        // replacement join. An old completion cannot install its
                        // Rtc after cancellation or clear a newer join below.
                        let joining = hub.media_join.lock().unwrap();
                        if hub.api.epoch() != epoch
                            || stop.is_cancelled()
                            || !joining.as_ref().is_some_and(|join| join.same(&stop))
                        {
                            drop(joining);
                            rtc.cancel();
                            return;
                        }
                        {
                            let gains = *hub.receive_gains.lock().unwrap();
                            rtc.set_receive_volumes(gains.0, gains.1);
                            let settings = hub.audio_settings.lock().unwrap().clone();
                            rtc.set_input_volume(settings.input_volume);
                            #[cfg(not(target_os = "android"))]
                            rtc.set_audio_bitrate(settings.bitrate_bps);
                            #[cfg(target_os = "android")]
                            if let Err(error) = rtc.set_audio_bitrate(settings.bitrate_bps) {
                                *rtc.error.lock().unwrap() = error;
                            }
                            if let Err(error) = rtc.set_audio_processing(settings.processing) {
                                *rtc.error.lock().unwrap() = error;
                            }
                        }
                        *hub.rtc.lock().unwrap() = Some(rtc);
                    }
                    Err(error) if hub.api.epoch() == epoch && !stop.is_cancelled() => {
                        crate::diagnostics::record("media_session_failed", &[]);
                        let mut call = hub.call.lock().unwrap();
                        let mut allowed = hub.allowed_call.lock().unwrap();
                        if call.as_ref().is_some_and(|c| c.id == call_id)
                            && *allowed == Some(call_id)
                        {
                            let mut joining = hub.media_join.lock().unwrap();
                            if !joining.as_ref().is_some_and(|join| join.same(&stop)) {
                                return;
                            }
                            *call = None;
                            *allowed = None;
                            if let Some(join) = joining.take() {
                                join.cancel();
                            }
                            drop(joining);
                            drop(allowed);
                            drop(call);
                            hub.emit(
                                epoch,
                                ChatEvent::CallFailed {
                                    conversation: conversation.to_string(),
                                    error,
                                },
                            );
                            hub.dispatch_end_call(epoch, conversation, call_id);
                        }
                    }
                    Err(_) => {}
                }
                if hub.api.epoch() == epoch && !stop.is_cancelled() {
                    MediaJoin::clear_if_current(&mut hub.media_join.lock().unwrap(), &stop);
                }
            });
    }
    async fn execute(self: &Arc<Self>, epoch: u64, command: Command) -> Result<(), String> {
        let api = match &command {
            Command::Call { .. } | Command::Video(_) => &self.control_api,
            Command::Send {
                attachment, extra, ..
            } if attachment.is_some() || !extra.is_empty() => &self.transfer_api,
            Command::DiscardUploads { .. } => &self.transfer_api,
            _ => &self.api,
        }
        .scoped(epoch);
        struct Busy<'a>(&'a AtomicUsize);
        impl Drop for Busy<'_> {
            fn drop(&mut self) {
                self.0.fetch_sub(1, Ordering::AcqRel);
            }
        }
        self.work.fetch_add(1, Ordering::AcqRel);
        let _busy = Busy(&self.work);
        match command {
            Command::DiscardUploads { attempts, .. } => {
                for attempt in attempts {
                    let _ = api.cancel_upload_attempt(&mut *attempt.lock().await).await;
                }
                #[cfg(target_os = "android")]
                let _ = crate::native::request("importCleanup", "");
            }
            Command::Refresh => {
                let revision = self.refresh_revision.load(Ordering::Acquire);
                let result = self.snapshot(epoch).await;
                if self.api.epoch() == epoch {
                    self.refresh_pending.store(false, Ordering::Release);
                    if result.is_ok() {
                        if self.refresh_revision.load(Ordering::Acquire) == revision {
                            self.snapshot_completed(epoch);
                        } else {
                            self.request_refresh(epoch);
                        }
                    }
                }
                result?;
            }
            Command::Send {
                reply,
                conversation,
                body,
                attachment,
                nonce,
                upload,
                extra,
                extra_uploads,
                cancel,
            } => {
                let mut uploads = Vec::new();
                let mut previews = Vec::new();
                for (file, attempt) in attachment
                    .into_iter()
                    .zip(std::iter::once(upload))
                    .chain(extra.into_iter().zip(extra_uploads))
                {
                    let mime = match file
                        .path
                        .extension()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_lowercase()
                        .as_str()
                    {
                        "png" => "image/png",
                        "jpg" | "jpeg" => "image/jpeg",
                        "webp" => "image/webp",
                        "mp4" => "video/mp4",
                        "wav" => "audio/wav",
                        "mp3" => "audio/mpeg",
                        _ => "application/octet-stream",
                    };
                    let mut attempt = attempt.lock().await;
                    if let Some(user) = self.current_user() {
                        attempt.set_journal_directory(self.profile.join("transfers").join(user.id.to_string()));
                    }
                    let uploaded = api
                        .resume_upload(
                            UploadFile {
                                path: &file.path,
                                content_type: mime,
                                purpose: "attachment",
                                scope: Some(models::Scope::Conversation(conversation)),
                            },
                            &mut attempt,
                            cancel.clone(),
                            {
                                let hub = Arc::downgrade(self);
                                Arc::new(move |done, total| {
                                    if let Some(hub) = hub.upgrade() {
                                        hub.emit(
                                            epoch,
                                            ChatEvent::TransferProgress(if total == 0 {
                                                format!("Verifying attachment: {done} bytes")
                                            } else {
                                                format!("Uploading attachment: {done}/{total} bytes")
                                            }),
                                        );
                                    }
                                })
                            },
                        )
                        .await
                        .map_err(|e| e.to_string())?;
                    if crate::chat::media::kind(std::path::Path::new(&file.name)) == "image" {
                        if let Some(user) = self.current_user() {
                            let cache = self.profile.join("cache").join(user.id.to_string());
                            if let Ok(preview) = api
                                .cache_uploaded_preview(
                                    &file.path,
                                    &uploaded,
                                    &cache,
                                    cancel.clone(),
                                )
                                .await
                            {
                                previews.push((uploaded.id, preview));
                            }
                        }
                    }
                    uploads.push(uploaded.id);
                }
                if cancel.is_cancelled() {
                    return Err("Upload cancelled. Retry or discard this send.".into());
                }
                let message = api
                    .send_message(
                        models::Scope::Conversation(conversation),
                        &body,
                        nonce,
                        reply,
                        &uploads,
                    )
                    .await
                    .map_err(|e| e.to_string())?;
                // Register the remote message before promoting its verified
                // files, so snapshot pruning cannot mistake them for orphans.
                self.upsert_message(epoch, message.clone())?;
                if !previews.is_empty() {
                    {
                        let _session = self.session_apply.lock().unwrap();
                        if self.api.epoch() != epoch || self.current_user().is_none() {
                            return Err("Account changed.".into());
                        }
                        self.files.lock().unwrap().extend(previews);
                    }
                    self.upsert_message(epoch, message)?;
                }
                if self.api.epoch() == epoch {
                    let mut pending = self.pending.lock().unwrap();
                    if pending.get(&conversation).is_some_and(|p| p.nonce == nonce) {
                        pending.remove(&conversation);
                    }
                }
            }
            Command::Edit {
                conversation,
                id,
                body,
            } => {
                let message: models::Message = api
                    .mutate(
                        Method::PATCH,
                        &format!("messages/{id}"),
                        Some(json!({"content":body})),
                    )
                    .await
                    .map_err(|e| e.to_string())?;
                if message.direct_conversation_id != Some(conversation) {
                    return Err("Message scope changed.".into());
                }
                self.upsert_message(epoch, message)?;
            }
            Command::Delete { conversation, id } => {
                let _: Value = api
                    .mutate(Method::DELETE, &format!("messages/{id}"), None)
                    .await
                    .map_err(|e| {
                        if e.status == 403 && e.code == "message_delete_denied" {
                            "The server denied deletion for both people. Check that the server supports deleting received messages.".to_owned()
                        } else {
                            e.to_string()
                        }
                    })?;
                self.delete_message(epoch, id, Some(conversation))?;
            }
            Command::Read { conversation, id } => {
                self.reconciliation
                    .lock()
                    .unwrap()
                    .unread_ticket(conversation);
                let result = api
                    .mutate::<Value>(
                        Method::PUT,
                        &format!("direct-conversations/{conversation}/read-state"),
                        Some(json!({"last_read_message_id":id})),
                    )
                    .await;
                // Restore the canonical counter on failure and include any new
                // messages that arrived after the requested read cursor.
                self.request_reconciliation(epoch, ReconcileKey::Unread(conversation), None, 0)?;
                result.map_err(|e| e.to_string())?;
            }
            Command::AddFriend(request) => {
                let username = match request {
                    FriendRequest::Username(name) => name,
                    FriendRequest::Link(link) => {
                        let url = url::Url::parse(&link)
                            .map_err(|_| "Enter a valid Flint friend link.")?;
                        if !["flint", "screenshare", "shareview"].contains(&url.scheme())
                            || url.host_str() != Some("friend")
                            || url.query().is_some()
                            || url.fragment().is_some()
                        {
                            return Err("Use flint://friend/username.".into());
                        }
                        url.path().trim_start_matches('/').to_string()
                    }
                };
                let username = username.trim().to_string();
                if !(3..=32).contains(&username.chars().count()) { return Err("Enter a username of 3–32 characters.".into()); }
                let users: models::Page<models::User> = api
                    .get(&format!(
                        "users/search?q={}",
                        percent_encoding::utf8_percent_encode(
                            &username,
                            percent_encoding::NON_ALPHANUMERIC
                        )
                    ))
                    .await
                    .map_err(|e| e.to_string())?;
                let peer = users
                    .items
                    .iter()
                    .find(|user| user.username.eq_ignore_ascii_case(&username))
                    .ok_or("No user has that username.")?;
                let requests: Value = api
                    .get("friends/requests?direction=incoming")
                    .await
                    .map_err(|e| e.to_string())?;
                if let Some(request) =
                    requests["items"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .find(|r| {
                            r["sender"]["id"].as_str() == Some(&peer.id.to_string())
                                && r["state"] == "pending"
                        })
                {
                    let id = request["id"]
                        .as_str()
                        .and_then(|id| Uuid::parse_str(id).ok())
                        .ok_or("Invalid friend request.")?;
                    let _: Value = api
                        .mutate(Method::POST, &format!("friends/requests/{id}/accept"), None)
                        .await
                        .map_err(|e| e.to_string())?;
                    self.snapshot(epoch).await?;
                    self.emit(epoch, ChatEvent::Failure("Friend request accepted.".into()));
                } else {
                    let _: Value = api
                        .mutate(
                            Method::POST,
                            "friends/requests",
                            Some(json!({"recipient_id":peer.id})),
                        )
                        .await
                        .map_err(|e| e.to_string())?;
                    self.request_refresh(epoch);
                    self.emit(
                        epoch,
                        ChatEvent::Failure(
                            "Friend request sent. The recipient must accept it.".into(),
                        ),
                    );
                }
            }
            Command::Call {
                conversation,
                call_id,
                action,
            } => {
                if matches!(action, "start" | "accept")
                    && *self.allowed_call.lock().unwrap() != Some(call_id)
                {
                    return Err("Call request was cancelled.".into());
                }
                crate::diagnostics::record(
                    "call_action_sent",
                    &[("action", crate::diagnostics::Value::Code(action))],
                );
                let call: models::DirectCall = api
                    .mutate(
                        Method::POST,
                        &format!("media/direct-calls/{conversation}"),
                        Some(json!({"call_id":call_id,"action":action})),
                    )
                    .await
                    .map_err(|e| {
                        crate::diagnostics::record(
                            "call_action_failed",
                            &[("status", crate::diagnostics::Value::Count(e.status as u64))],
                        );
                        e.to_string()
                    })?;
                if matches!(action, "start" | "accept")
                    && *self.allowed_call.lock().unwrap() != Some(call_id)
                {
                    self.dispatch_end_call(epoch, conversation, call_id);
                    return Ok(());
                }
                self.accept_call(epoch, call);
            }
            Command::Reaction {
                conversation,
                id,
                emoji,
                remove,
            } => {
                let path = if remove {
                    format!(
                        "messages/{id}/reactions/{}",
                        percent_encoding::utf8_percent_encode(
                            &emoji,
                            percent_encoding::NON_ALPHANUMERIC
                        )
                    )
                } else {
                    format!("messages/{id}/reactions")
                };
                let _: Value = api
                    .mutate(
                        if remove { Method::DELETE } else { Method::POST },
                        &path,
                        if remove {
                            None
                        } else {
                            Some(json!({"emoji":emoji}))
                        },
                    )
                    .await
                    .map_err(|e| e.to_string())?;
                let message: models::Message = api
                    .get(&format!("messages/{id}"))
                    .await
                    .map_err(|e| e.to_string())?;
                if message.direct_conversation_id != Some(conversation) {
                    return Err("Reaction scope changed.".into());
                }
                self.upsert_message(epoch, message)?;
            }
            Command::RespondFriend { id, accept } => {
                let _: Value = api.mutate(Method::POST, &format!("friends/requests/{id}/{}",if accept { "accept" } else { "reject" }),None).await.map_err(|e|e.to_string())?;
                self.request_refresh(epoch);
            }
            Command::Profile(patch) => {
                let _write = self.profile_image_write.lock().await;
                let user = api
                    .mutate(Method::PATCH, "users/me", Some(patch))
                    .await
                    .map_err(|e| e.to_string())?;
                let _session = self.session_apply.lock().unwrap();
                if self.api.epoch() == epoch && self.current_user().is_some() {
                    *self.user.lock().unwrap() = Some(user);
                }
            }
            Command::Video(settings) => {
                let rtc = self
                    .rtc()
                    .ok_or("Wait for the media connection before starting capture.")?;
                if let Some(settings) = settings {
                    rtc.start_video(settings).await?;
                } else {
                    rtc.stop_video().await;
                }
            }
            Command::ScreenAudio { enabled, bitrate } => {
                #[cfg(not(target_os = "android"))]
                if let Some(rtc) = self.rtc() {
                    rtc.set_screen_audio(enabled, bitrate).await?;
                }
                #[cfg(target_os = "android")]
                let _ = (enabled, bitrate);
            }
        }
        Ok(())
    }
    pub fn shutdown(&self) {
        self.session_stop.lock().unwrap().cancel();
        if let Some(stop) = self.realtime_stop.lock().unwrap().take() {
            stop.cancel();
        }
        if let Some(stop) = self.media_join.lock().unwrap().take() {
            stop.cancel();
        }
        if let Some(rtc) = self.rtc.lock().unwrap().take() {
            rtc.cancel();
        }
    }
}

pub struct AuthAdapter(pub Arc<Hub>);
impl LoginBackend for AuthAdapter {
    fn login(&self, identifier: &str, password: &str) -> Result<(), String> {
        self.0.clear_local();
        let user = self
            .0
            .runtime
            .block_on(self.0.api.authenticate(identifier, password, None))
            .map_err(|e| e.to_string())?;
        self.0.authenticated(user);
        Ok(())
    }
    fn remembered_session(&self, _: &str) -> Result<Option<String>, String> {
        if !self.0.remember.load(Ordering::Acquire) { return Ok(None); }
        if let Some(error) = self.0.runtime.block_on(async { self.0.api.persistence_error.lock().await.clone() }) {
            return Err(error);
        }
        Ok(Some("flint-session-v1".into()))
    }
    fn restore_without_marker(&self) -> bool { true }
    fn retained_session(&self) -> bool {
        cfg!(target_os = "android") && self.0.session_alive() && self.0.current_user().is_some()
    }
    fn restore_on_startup(&self, _: &str, _: Option<&str>) -> Result<bool, String> {
        if self.retained_session() {
            return Ok(true);
        }
        self.0.clear_local();
        let restored = self.0.runtime.block_on(self.0.api.restore_with_retry());
        match restored {
            Ok(Some(user)) => {
                self.0.authenticated(user);
                screenshare::diagnostics::record("session_restore", &[("result", screenshare::diagnostics::Value::Code("restored"))]);
                Ok(true)
            }
            Ok(None) => {
                let error = self.0.runtime.block_on(async { self.0.api.persistence_error.lock().await.clone() });
                if let Some(error) = error { return Err(error); }
                Ok(false)
            }
            Err(error) => {
                screenshare::diagnostics::record("session_restore", &[
                    ("result", screenshare::diagnostics::Value::Code("failed")),
                    ("http_status", screenshare::diagnostics::Value::Count(error.status as u64)),
                ]);
                Err(format!("Could not restore your saved sign-in: {error}"))
            }
        }
    }
    fn register(&self, username: &str, password: &str) -> Result<(), String> {
        self.0
            .runtime
            .block_on(self.0.api.authenticate(username, password, Some(username)))
            .map_err(|e| e.to_string())?;
        self.0
            .runtime
            .block_on(self.0.api.logout(false))
            .map_err(|e| e.to_string())?;
        self.0.clear_local();
        Ok(())
    }
    fn set_remember(&self, remember: bool) {
        self.0.remember.store(remember, Ordering::Release);
    }
    fn logout(&self) -> Result<(), String> {
        let api = self.0.api.scoped(self.0.api.epoch());
        self.0.clear_local();
        let pending = self
            .0
            .runtime
            .block_on(api.begin_logout(false))
            .map_err(|e| e.to_string())?;
        let local_result = pending
            .local_error()
            .map(|e| Err(e.to_string()))
            .unwrap_or(Ok(()));
        let hub = self.0.clone();
        let generation = hub.generation.load(Ordering::Acquire);
        hub.work.fetch_add(1, Ordering::AcqRel);
        hub.runtime.clone().spawn(async move {
            struct Busy(Arc<Hub>);
            impl Drop for Busy {
                fn drop(&mut self) {
                    self.0.work.fetch_sub(1, Ordering::AcqRel);
                }
            }
            let _busy = Busy(hub.clone());
            if let Err(error) = pending.revoke().await {
                if error.code != "cancelled"
                    && hub.generation.load(Ordering::Acquire) == generation
                    && hub.current_user().is_none()
                {
                    *hub.logout_feedback.lock().unwrap() = Some(error.to_string());
                }
            }
        });
        local_result
    }
    fn poll_feedback(&self) -> Option<String> {
        self.0.logout_feedback.lock().unwrap().take()
    }
    fn current_name(&self) -> Option<String> {
        self.0.current_user().map(|u| u.display_name)
    }
}

pub struct ChatAdapter {
    hub: Arc<Hub>,
    contacts: Vec<Contact>,
    messages: Vec<Message>,
    epoch: u64,
    generation: u64,
    historical: std::collections::HashSet<String>,
}
impl ChatAdapter {
    pub fn new(hub: Arc<Hub>) -> Self {
        let epoch = hub.api.epoch();
        let generation = hub.generation.load(Ordering::Acquire);
        Self {
            hub,
            contacts: Vec::new(),
            messages: Vec::new(),
            epoch,
            generation,
            historical: Default::default(),
        }
    }
}
impl ChatBackend for ChatAdapter {
    fn play_attachment(&mut self, conversation: &str, id: i32, index: i32) -> Result<Option<String>, String> {
        if !self.hub.session_alive() { return Err("Sign in before playing attachments.".into()); }
        let scope=Uuid::parse_str(conversation).map_err(|_|"Invalid conversation")?;
        let server=self.hub.identities.lock().unwrap().server(id,scope)?;
        let message=self.hub.remote_messages.lock().unwrap().get(&server).cloned().ok_or("Attachment unavailable")?;
        if self.hub.revisions.lock().unwrap().updates.get(&server).is_some_and(|(_,m)|m.is_none()) {return Err("Message was deleted".into());}
        let attachment=message.attachments.get(usize::try_from(index).map_err(|_|"Invalid attachment")?).ok_or("Attachment unavailable")?;
        if !matches!(screenshare::media_types::filename(std::path::Path::new(&attachment.filename)),"video"|"audio") {return Ok(None);}
        let _runtime=self.hub.runtime.enter();
        let stream=screenshare::network::api::RamPlayback::start(self.hub.api.scoped(self.hub.api.epoch()),attachment.upload_id,&attachment.filename)?;
        let url=stream.url.clone();
        *self.hub.playback.lock().unwrap()=Some((server,attachment.upload_id,stream));
        Ok(Some(url))
    }
    fn playback_state(&mut self, path: &str, paused: bool, completed: bool) -> bool {
        let mut slot=self.hub.playback.lock().unwrap();
        let Some((message,upload,stream))=slot.as_ref() else {return true};
        if stream.url!=path {slot.take();return true;}
        let deleted=self.hub.revisions.lock().unwrap().updates.get(message).is_some_and(|(_,m)|m.is_none());
        let attached=self.hub.remote_messages.lock().unwrap().get(message).is_some_and(|m|m.attachments.iter().any(|a|a.upload_id==*upload));
        if !self.hub.session_alive() || deleted || !attached {slot.take();return false;}
        stream.pause(paused);
        if completed {
            let _runtime=self.hub.runtime.enter();
            stream.clear();
        }
        true
    }
    #[cfg(target_os = "android")]
    fn resumed_call(&self) -> Option<(String, bool, bool)> {
        self.hub.resumed_call()
    }

    #[cfg(not(target_os = "android"))]
    fn search_chat(&self, query: crate::chat::browse::Query) -> Result<crate::chat::browse::SearchReceiver, String> {
        use crate::chat::browse::{Hit, Kind};

        #[derive(serde::Deserialize)]
        struct SearchItem {
            message_id: Uuid,
            direct_conversation_id: Option<Uuid>,
            author: Option<models::User>,
            created_at: chrono::DateTime<chrono::Utc>,
            excerpt: String,
            #[serde(default)]
            attachment_count: usize,
            #[serde(default)]
            attachment_summaries: Vec<SearchAttachment>,
        }
        #[derive(serde::Deserialize)]
        struct SearchAttachment { filename: String, kind: Option<String> }
        let scope = Uuid::parse_str(&query.conversation).map_err(|_| "Conversation unavailable.")?;
        let mut filters = url::form_urlencoded::Serializer::new(String::new());
        filters.append_pair("conversation_id", &scope.to_string());
        if !query.text.is_empty() { filters.append_pair("q", &query.text); }
        if query.kind.uses_attachments() { filters.append_pair("has_attachments", "true"); }
        if let Some(cursor) = &query.cursor { filters.append_pair("cursor", cursor); }
        let path = format!("messages/search?{}", filters.finish());
        let epoch = self.hub.api.epoch();
        let hub = self.hub.clone();
        let (sender, receiver) = std::sync::mpsc::channel();
        self.hub.runtime.spawn(async move {
            let response = hub.api.scoped(epoch).get::<models::Page<SearchItem>>(&path).await;
            if hub.api.epoch() != epoch { return; }
            let result = response.map(|page| {
                let mut hits = Vec::new();
                for item in page.items {
                    if item.direct_conversation_id != Some(scope) {
                        continue;
                    }
                    let author = item.author.map(|user| user.display_name).unwrap_or_else(|| "Unknown sender".into());
                    let date = item.created_at.with_timezone(&chrono::Local).format("%b %-d, %Y · %H:%M");
                    let detail = format!("{author} · {date}");
                    let conversation = scope.to_string();
                    let key = item.message_id.to_string();
                    if query.kind == Kind::Media {
                        for (index, file) in item.attachment_summaries.into_iter().enumerate() {
                            let named = screenshare::media_types::filename(std::path::Path::new(&file.filename));
                            let kind = file.kind.as_deref().filter(|kind| *kind != "file").unwrap_or(named);
                            if matches!(kind, "image" | "video" | "audio") {
                                let kind = kind.to_owned();
                                hits.push(Hit {
                                    conversation: conversation.clone(),
                                    key: key.clone(),
                                    title: file.filename,
                                    detail: detail.clone(),
                                    media: Some((index, kind)),
                                });
                            }
                        }
                        continue;
                    }
                    let title = if query.kind == Kind::Links {
                        let links = crate::chat::browse::shared_links(&item.excerpt).collect::<Vec<_>>().join(", ");
                        if links.is_empty() { continue; }
                        links
                    } else if query.kind.uses_attachments() || item.excerpt.is_empty() {
                        let names = item.attachment_summaries.into_iter()
                            .map(|file| file.filename).collect::<Vec<_>>().join(", ");
                        if names.is_empty() { format!("{} attachments", item.attachment_count) } else { names }
                    } else { item.excerpt };
                    hits.push(Hit { conversation, key, title, detail, media: None });
                }
                (hits, page.next_cursor.filter(|cursor| Some(cursor) != query.cursor.as_ref()))
            }).map_err(|error| error.to_string());
            let _ = sender.send(result);
        });
        Ok(receiver)
    }
    #[cfg(not(target_os = "android"))]
    fn preload_attachment(&self, conversation: &str, id: i32, index: i32) -> bool {
        self.hub.request_download_at(conversation, id, index).is_ok()
    }
    #[cfg(not(target_os = "android"))]
    fn browse_preview(
        &self,
        conversation: &str,
        key: &str,
        index: usize,
        kind: &str,
        cancel: CancellationToken,
    ) -> Option<crate::chat::browse::PreviewReceiver> {
        use crate::chat::browse::MAX_PREVIEW_BYTES;

        let scope = Uuid::parse_str(conversation).ok()?;
        let id = Uuid::parse_str(key).ok()?;
        let kind = kind.to_owned();
        let hub = self.hub.clone();
        let epoch = hub.api.epoch();
        let (sender, receiver) = std::sync::mpsc::channel();
        self.hub.runtime.spawn(async move {
            let pixels = async {
                let api = hub.api.scoped(epoch);
                let cached = hub.remote_messages.lock().unwrap().get(&id).map(|message| {
                    (message.direct_conversation_id == Some(scope) && !message.is_deleted)
                        .then(|| message.attachments.get(index).cloned()).flatten()
                });
                let attachment = match cached {
                    Some(attachment) => attachment?,
                    None => {
                        let path = format!("messages/{id}");
                        let message = tokio::select! {
                            _ = cancel.cancelled() => return None,
                            result = api.get::<models::Message>(&path) => result.ok()?,
                        };
                        if message.id != id || message.direct_conversation_id != Some(scope) || message.is_deleted {
                            return None;
                        }
                        message.attachments.into_iter().nth(index)?
                    }
                };
                if (kind != "video" && attachment.size > MAX_PREVIEW_BYTES) || cancel.is_cancelled() {
                    return None;
                }
                let cached_path = hub.files.lock().unwrap().get(&attachment.upload_id)
                    .map(|file| file.path().to_owned());
                if kind == "video" && !cached_path.as_ref().is_some_and(|path| path.is_file()) {
                    let stream = screenshare::network::api::RamPlayback::poster(
                        api, attachment.upload_id, &attachment.filename,
                    ).ok()?;
                    let url = stream.url.clone();
                    let decode = tokio::task::spawn_blocking(move || {
                        crate::chat::media::browse_thumbnail(std::path::Path::new(&url), "video").ok()
                    });
                    return tokio::select! {
                        _ = cancel.cancelled() => None,
                        result = decode => result.ok().flatten(),
                    };
                }
                let downloaded = if cached_path.as_ref().is_some_and(|path| path.is_file()) {
                    None
                } else {
                    Some(api.cache_chat_attachment(&attachment, None, cancel.clone()).await.ok()?)
                };
                if cancel.is_cancelled() {
                    return None;
                }
                tokio::task::spawn_blocking(move || {
                    let path = downloaded.as_ref().map(|download| download.file.path())
                        .or(cached_path.as_deref())?;
                    crate::chat::media::browse_thumbnail(path, &kind).ok()
                }).await.ok().flatten()
            }.await;
            if hub.api.epoch() == epoch && !cancel.is_cancelled() {
                let _ = sender.send(pixels);
            }
        });
        Some(receiver)
    }
    #[cfg(not(target_os = "android"))]
    fn message_key(&self, conversation: &str, id: i32) -> Option<String> {
        let scope = Uuid::parse_str(conversation).ok()?;
        self.hub.identities.lock().unwrap().server(id, scope).ok().map(|id| id.to_string())
    }
    #[cfg(not(target_os = "android"))]
    fn resolve_message_key(&self, conversation: &str, key: &str) -> Option<i32> {
        let scope = Uuid::parse_str(conversation).ok()?;
        let server = Uuid::parse_str(key).ok()?;
        let identities = self.hub.identities.lock().unwrap();
        let id = *identities.by_server.get(&server)?;
        (identities.server(id, scope).ok()? == server).then_some(id)
    }
    #[cfg(not(target_os = "android"))]
    fn reply_key(&self, conversation: &str, id: i32) -> Option<String> {
        let scope = Uuid::parse_str(conversation).ok()?;
        let server = self.hub.identities.lock().unwrap().server(id, scope).ok()?;
        self.hub.remote_messages.lock().unwrap().get(&server)?.reply_to_id.map(|id| id.to_string())
    }

    fn respond_friend(&mut self, id: &str, accept: bool) -> Result<(), String> {
        self.hub.queue_at(
            self.epoch,
            self.generation,
            Command::RespondFriend {
                id: Uuid::parse_str(id).map_err(|_| "Invalid request.")?,
                accept,
            },
        )
    }
    fn view_profile(&mut self, contact: &str, request: i32) -> Result<(), String> {
        self.hub.view_profile(contact, request)
    }
    fn poll_events(&mut self) -> Vec<ChatEvent> {
        self.hub.reconcile_call();
        self.hub.retain_display(&self.messages);
        let epoch = self.hub.api.epoch();
        let mut output = Vec::new();
        let generation = self.hub.generation.load(Ordering::Acquire);
        if self.epoch != epoch || self.generation != generation {
            self.epoch = epoch;
            self.generation = generation;
            output.push(ChatEvent::Reset);
        }
        output.extend(
            self.hub
                .events
                .lock()
                .unwrap()
                .drain(..)
                .filter(|(generation, event)| {
                    *generation == epoch && match event {
                        ChatEvent::OwnProfileImages { image_intents, .. } =>
                            *image_intents == self.hub.profile_image_intents()
                                && self.hub.profile_image_pending.iter().all(|pending| pending.load(Ordering::Acquire) == 0),
                        _ => true,
                    }
                })
                .map(|(_, event)| event),
        );
        output
    }
    fn apply_event(&mut self, event: ChatEvent) -> Result<(), String> {
        match event {
            ChatEvent::DeliveryChanged | ChatEvent::TypingChanged { .. } | ChatEvent::MessagesRead { .. } => {}
            ChatEvent::ProfileImageShared(_)
            | ChatEvent::FriendRequests(_)
            | ChatEvent::OwnProfileImages { .. }
            | ChatEvent::PeerProfileChanged { .. }
            | ChatEvent::PublicProfile { .. }
            | ChatEvent::PublicProfileFailed { .. } => {}
            ChatEvent::Reset => {
                self.contacts.clear();
                self.messages.clear();
                self.historical.clear();
            }
            ChatEvent::OlderPage {
                conversation,
                messages,
            } => {
                self.historical.insert(conversation.clone());
                let existing: std::collections::HashSet<_> =
                    self.messages.iter().map(|m| m.id).collect();
                let mut older: Vec<_> = messages
                    .into_iter()
                    .filter(|m| !existing.contains(&m.id))
                    .collect();
                older.append(&mut self.messages);
                self.messages = older;
                // Bound rendered history. Latest can be reloaded explicitly.
                let mut count = 0;
                self.messages.retain(|m| {
                    if m.conversation != conversation {
                        return true;
                    }
                    count += 1;
                    count <= 500
                });
            }
            ChatEvent::Snapshot { contacts, messages } => {
                self.contacts = contacts;
                self.messages = messages;
                self.historical.clear();
            }
            ChatEvent::ContactUpsert(contact) => {
                if let Some(old) = self.contacts.iter_mut().find(|c| c.id == contact.id) {
                    *old = contact;
                } else {
                    self.contacts.push(contact);
                }
            }
            ChatEvent::MessageUpsert(message) => {
                if let Some(old) = self
                    .messages
                    .iter_mut()
                    .find(|m| m.id == message.id && m.conversation == message.conversation)
                {
                    *old = message;
                } else {
                    if !message.outgoing {
                        if let Some(contact) = self
                            .contacts
                            .iter_mut()
                            .find(|c| c.id == message.conversation)
                        {
                            contact.unread += 1;
                        }
                    }
                    let scope = message.conversation.clone();
                    let count = self
                        .messages
                        .iter()
                        .filter(|m| m.conversation == scope)
                        .count();
                    if count >= 500 && self.historical.contains(&scope) {
                        // Keep the historical viewport stable; latest is fetched explicitly.
                        return Ok(());
                    }
                    self.messages.push(message);
                    if count >= 500 {
                        if let Some(oldest) =
                            self.messages.iter().position(|m| m.conversation == scope)
                        {
                            self.messages.remove(oldest);
                        }
                        // Refresh the opaque cursor along with canonical latest messages.
                        self.hub.request_refresh(self.hub.api.epoch());
                    }
                }
            }
            ChatEvent::MessageDeleted { conversation, id } => self
                .messages
                .retain(|m| m.conversation != conversation || m.id != id),
            ChatEvent::PresenceChanged {
                contact_id,
                presence,
            } => {
                if let Some(contact) = self.contacts.iter_mut().find(|c| c.id == contact_id) {
                    contact.presence = presence;
                }
            }
            ChatEvent::UnreadChanged { contact_id, unread } => {
                if let Some(contact) = self.contacts.iter_mut().find(|c| c.id == contact_id) {
                    contact.unread = unread;
                }
            }
            ChatEvent::Failure(_)
            | ChatEvent::TransferProgress(_)
            | ChatEvent::SendFailed { .. }
            | ChatEvent::EditFailed { .. }
            | ChatEvent::AttachmentReady { .. }
            | ChatEvent::AttachmentFailed { .. }
            | ChatEvent::CaptureFailed(_) => {}
            ChatEvent::IncomingCall { .. }
            | ChatEvent::CallInvitationClosed { .. }
            | ChatEvent::CallFailed { .. }
            | ChatEvent::CallEnded { .. } => {}
        }
        Ok(())
    }
    fn attachments(&self, conversation: &str, id: i32) -> Vec<Attachment> {
        let Ok(scope) = Uuid::parse_str(conversation) else {
            return vec![];
        };
        let Ok(server) = self.hub.identities.lock().unwrap().server(id, scope) else {
            return vec![];
        };
        let remote = self.hub.remote_messages.lock().unwrap();
        let Some(message) = remote.get(&server) else {
            return vec![];
        };
        let files = self.hub.files.lock().unwrap();
        message
            .attachments
            .iter()
            .map(|a| Attachment {
                #[cfg(target_os = "android")]
                import_lease: None,
                path: files
                    .get(&a.upload_id)
                    .map(|f| f.path().to_path_buf())
                    .unwrap_or_default(),
                name: a.filename.clone(),
                bytes: a.size,
                mime: a.content_type.clone(),
            })
            .collect()
    }
    fn pending_extras(&self, conversation: &str) -> Vec<Attachment> {
        Uuid::parse_str(conversation)
            .ok()
            .and_then(|id| {
                self.hub
                    .pending
                    .lock()
                    .unwrap()
                    .get(&id)
                    .map(|p| p.extra.clone())
            })
            .unwrap_or_default()
    }
    fn pending_attachments(&self, conversation: &str) -> Vec<Attachment> {
        Uuid::parse_str(conversation)
            .ok()
            .and_then(|id| {
                self.hub
                    .pending
                    .lock()
                    .unwrap()
                    .get(&id)
                    .map(|p| p.attachment.iter().chain(p.extra.iter()).cloned().collect())
            })
            .unwrap_or_default()
    }
    fn cancel_send(&mut self, conversation: &str) -> Result<(), String> {
        let scope = Uuid::parse_str(conversation).map_err(|_| "Invalid conversation.")?;
        if let Some(pending) = self.hub.pending.lock().unwrap().get(&scope) {
            pending.cancel.cancel();
        }
        let remote = self.hub.remote_messages.lock().unwrap();
        let downloads = self.hub.downloads.lock().unwrap();
        for message in remote
            .values()
            .filter(|m| m.direct_conversation_id == Some(scope))
        {
            for attachment in &message.attachments {
                if let Some(cancel) = downloads.get(&attachment.upload_id) {
                    cancel.cancel();
                }
            }
        }
        Ok(())
    }
    fn transfers_active(&self, conversation: &str) -> bool {
        if self.is_sending(conversation) {
            return true;
        }
        let Ok(scope) = Uuid::parse_str(conversation) else {
            return false;
        };
        let remote = self.hub.remote_messages.lock().unwrap();
        let downloads = self.hub.downloads.lock().unwrap();
        remote
            .values()
            .filter(|m| m.direct_conversation_id == Some(scope))
            .any(|m| {
                m.attachments
                    .iter()
                    .any(|a| downloads.contains_key(&a.upload_id))
            })
    }
    fn send_many(
        &mut self,
        conversation: &str,
        body: &str,
        files: Vec<Attachment>,
    ) -> Result<(), String> {
        self.send_many_reply(conversation, body, files, None)
    }
    fn send_many_reply(
        &mut self,
        conversation: &str,
        body: &str,
        mut files: Vec<Attachment>,
        reply_to: Option<i32>,
    ) -> Result<(), String> {
        if files.len() > 10 {
            return Err("A message can have at most 10 attachments.".into());
        }
        let scope = Uuid::parse_str(conversation).map_err(|_| "Invalid conversation.")?;
        let reply = reply_to
            .map(|id| self.hub.identities.lock().unwrap().server(id, scope))
            .transpose()?;
        if let Some(reply) = reply {
            if !self
                .hub
                .remote_messages
                .lock()
                .unwrap()
                .get(&reply)
                .is_some_and(|m| {
                    !m.is_deleted
                        && m.deleted_at.is_none()
                        && m.direct_conversation_id == Some(scope)
                })
            {
                return Err("The message you are replying to is no longer available.".into());
            }
        }
        let first = if files.is_empty() {
            None
        } else {
            Some(files.remove(0))
        };
        {
            let _session = self.hub.account_apply(self.epoch)?;
            if self.generation != self.hub.generation.load(Ordering::Acquire) {
                return Err("Account changed.".into());
            }
            let mut pending = self.hub.pending.lock().unwrap();
            if let Some(old) = pending.get(&scope) {
                if old.extra != files || old.reply != reply {
                    return Err(
                        "Retry or discard the previous send before changing attachments.".into(),
                    );
                }
            }
            let mut operation = reserve_send(&mut pending, self.epoch, scope, body, first.clone())?;
            operation.inflight = false;
            operation.reply = reply;
            operation.extra = files;
            operation
                .extra_uploads
                .resize_with(operation.extra.len(), || {
                    Arc::new(tokio::sync::Mutex::new(UploadAttempt::default()))
                });
            operation.cancel = CancellationToken::new();
            pending.insert(scope, operation);
        }
        self.send(conversation, body, first)
    }
    #[cfg(not(target_os = "android"))]
    fn microphone_monitor(&self) -> Option<screenshare::microphone::Monitor> {
        self.hub.rtc()?.microphone_monitor()
    }
    fn set_audio_settings(
        &mut self,
        _contact: &str,
        settings: crate::chat::AudioSettings,
    ) -> Result<(), String> {
        #[cfg(not(target_os="android"))]
        {
            let previous=self.hub.audio_settings.lock().unwrap().clone();
            let mut applied=previous.clone();
            let rtc=self.hub.rtc();
            commit_audio_settings(&mut applied,settings,|previous,requested|{
                if let Some(rtc)=rtc.as_ref(){
                    rtc.set_input_volume(requested.input_volume);
                    rtc.set_audio_processing(requested.processing)?;
                    if previous.microphone!=requested.microphone||rtc.microphone_needs_selection(&requested.microphone){
                        rtc.select_microphone(&requested.microphone)?;
                    }
                }
                Ok(())
            })?;
            if let Some(rtc) = rtc {
                rtc.set_audio_bitrate(applied.bitrate_bps);
            }
            *self.hub.audio_settings.lock().unwrap()=applied;
            return Ok(());
        }
        #[cfg(target_os="android")]
        {
            let previous = self.hub.audio_settings.lock().unwrap().clone();
            if let Some(rtc) = self.hub.rtc() {
                if previous.microphone != settings.microphone {
                    rtc.select_microphone(&settings.microphone)?;
                }
                rtc.set_input_volume(settings.input_volume);
                rtc.set_audio_processing(settings.processing)?;
                if previous.bitrate_bps != settings.bitrate_bps {
                    rtc.set_audio_bitrate(settings.bitrate_bps)?;
                }
            }
            *self.hub.audio_settings.lock().unwrap() = settings;
            Ok(())
        }
    }
    fn has_older(&self, conversation: &str) -> bool {
        Uuid::parse_str(conversation).ok().is_some_and(|id| {
            self.hub
                .history
                .lock()
                .unwrap()
                .get(&id)
                .is_some_and(|h| h.next.is_some())
        })
    }
    fn load_latest(&mut self) -> Result<(), String> {
        self.hub.request_refresh(self.hub.api.epoch());
        Ok(())
    }
    fn load_older(&mut self, conversation: &str) -> Result<(), String> {
        if self.hub.refresh_pending.load(Ordering::Acquire) {
            return Ok(());
        }
        let scope = Uuid::parse_str(conversation).map_err(|_| "Invalid conversation.")?;
        let cursor = {
            let mut history = self.hub.history.lock().unwrap();
            let Some(page) = history.get_mut(&scope) else {
                return Ok(());
            };
            if page.inflight {
                return Ok(());
            }
            let Some(cursor) = page.next.clone() else {
                return Ok(());
            };
            page.inflight = true;
            cursor
        };
        let hub = self.hub.clone();
        let epoch = hub.api.epoch();
        self.hub.runtime.spawn(async move {
            let result = async {
                let encoded = percent_encoding::utf8_percent_encode(
                    &cursor,
                    percent_encoding::NON_ALPHANUMERIC,
                );
                let page: models::Page<models::Message> = hub
                    .api
                    .scoped(epoch)
                    .get(&format!(
                        "direct-conversations/{scope}/messages?limit=100&cursor={encoded}"
                    ))
                    .await
                    .map_err(|e| e.to_string())?;
                if hub.api.epoch() != epoch {
                    return Err("Account changed.".into());
                }
                let mut messages = Vec::new();
                for remote in page.items.into_iter().rev() {
                    if remote.direct_conversation_id != Some(scope) {
                        return Err("History scope changed.".into());
                    }
                    if remote.is_deleted || remote.deleted_at.is_some() {
                        hub.delete_message(epoch, remote.id, Some(scope))?;
                        continue;
                    }
                    let mut revisions = hub.revisions.lock().unwrap();
                    if let Some((_, update)) = revisions.updates.get(&remote.id) {
                        if let Some(message) = update {
                            messages.push(message.clone());
                        }
                        continue;
                    }
                    let message = hub.message(epoch, remote.clone())?;
                    hub.remote_messages
                        .lock()
                        .unwrap()
                        .insert(remote.id, remote);
                    revisions.record(
                        hub.identities.lock().unwrap().server(message.id, scope)?,
                        Some(message.clone()),
                    );
                    messages.push(message);
                }
                let mut history = hub.history.lock().unwrap();
                let Some(state) = history.get_mut(&scope) else {
                    return Ok(());
                };
                if state.next.as_deref() != Some(cursor.as_str()) {
                    return Ok(());
                };
                state.next = page.next_cursor.filter(|next| next != &cursor);
                drop(history);
                hub.emit(
                    epoch,
                    ChatEvent::OlderPage {
                        conversation: scope.to_string(),
                        messages,
                    },
                );
                Ok::<(), String>(())
            }
            .await;
            if hub.api.epoch() == epoch {
                if let Some(state) = hub.history.lock().unwrap().get_mut(&scope) {
                    state.inflight = false;
                }
                if let Err(error) = result {
                    hub.emit(epoch, ChatEvent::Failure(error));
                }
            }
        });
        Ok(())
    }
    fn reactions(&self, conversation: &str, id: i32) -> Vec<crate::chat::Reaction> {
        let Ok(scope) = Uuid::parse_str(conversation) else {
            return vec![];
        };
        let Ok(server) = self.hub.identities.lock().unwrap().server(id, scope) else {
            return vec![];
        };
        let own = self.hub.current_user().map(|u| u.id.to_string());
        let remote = self.hub.remote_messages.lock().unwrap();
        let Some(message) = remote.get(&server) else {
            return vec![];
        };
        let mut groups: std::collections::BTreeMap<String, crate::chat::Reaction> =
            Default::default();
        for reaction in &message.reactions {
            let Some(emoji) = reaction["emoji"].as_str() else {
                continue;
            };
            let group = groups
                .entry(emoji.into())
                .or_insert_with(|| crate::chat::Reaction {
                    emoji: emoji.into(),
                    ..Default::default()
                });
            group.count += 1;
            group.own |= reaction["user_id"].as_str() == own.as_deref();
        }
        groups.into_values().collect()
    }
    fn toggle_reaction(&mut self, conversation: &str, id: i32, emoji: &str) -> Result<(), String> {
        if ![
            "✨", "🌿", "💫", "👍", "❤️", "🎉", "😺", "🚀", "👋", "🔥", "😂", "👎",
        ]
        .contains(&emoji)
        {
            return Err("Unsupported reaction emoji.".into());
        }
        let remove = self
            .reactions(conversation, id)
            .iter()
            .any(|r| r.emoji == emoji && r.own);
        let conversation = Uuid::parse_str(conversation).map_err(|_| "Invalid conversation.")?;
        let id = self
            .hub
            .identities
            .lock()
            .unwrap()
            .server(id, conversation)?;
        self.hub.queue_at(
            self.epoch,
            self.generation,
            Command::Reaction {
                conversation,
                id,
                emoji: emoji.into(),
                remove,
            },
        )
    }
    fn contacts(&self) -> Vec<Contact> {
        self.contacts.clone()
    }
    fn messages(&self, conversation: &str) -> Vec<Message> {
        self.messages
            .iter()
            .filter(|m| m.conversation == conversation)
            .cloned()
            .collect()
    }
    fn mark_read(&mut self, conversation: &str) {
        if let Some(contact) = self.contacts.iter().find(|c| c.id == conversation) {
            if contact.unread == 0 {
                return;
            }
        }
        if let Some(message) = self
            .messages
            .iter()
            .rev()
            .find(|m| m.conversation == conversation)
        {
            if let Ok(scope) = Uuid::parse_str(conversation) {
                // Release identities before session admission (session_apply
                // precedes identities in state-application lock order).
                let server = self
                    .hub
                    .identities
                    .lock()
                    .unwrap()
                    .server(message.id, scope);
                if let Ok(id) = server {
                    match self.hub.queue_at(
                        self.epoch,
                        self.generation,
                        Command::Read {
                            conversation: scope,
                            id,
                        },
                    ) {
                        Ok(()) => {
                            if let Some(contact) =
                                self.contacts.iter_mut().find(|c| c.id == conversation)
                            {
                                contact.unread = 0;
                            }
                        }
                        Err(error) => self
                            .hub
                            .emit(self.hub.api.epoch(), ChatEvent::Failure(error)),
                    }
                }
            }
        }
    }
    fn set_typing(&mut self, conversation: &str, typing: bool) -> Result<(), String> {
        let scope = Uuid::parse_str(conversation).map_err(|_| "Invalid conversation.")?;
        if !self.hub.peers.lock().unwrap().contains_key(&scope) {
            return Err("Conversation unavailable.".into());
        }
        let commands = self
            .hub
            .realtime_commands
            .lock()
            .unwrap()
            .clone()
            .ok_or("Realtime unavailable.")?;
        commands.try_send(json!({"op": if typing {"typing.start"} else {"typing.stop"}, "conversation_id": scope})).map_err(|_| "Typing update queue is busy.".into())
    }
    fn message_delivered(&self, conversation: &str, id: i32) -> bool {
        let Ok(scope) = Uuid::parse_str(conversation) else {
            return false;
        };
        let Ok(server) = self.hub.identities.lock().unwrap().server(id, scope) else {
            return false;
        };
        let cutoff = self.hub.delivered.lock().unwrap().get(&scope).copied();
        let own = self.hub.current_user().map(|u| u.id);
        self.hub
            .remote_messages
            .lock()
            .unwrap()
            .get(&server)
            .is_some_and(|message| {
                message.author_id == own && cutoff.is_some_and(|time| (message.created_at, message.id) <= time)
            })
    }
    fn peer_read_at(&self, conversation: &str) -> Option<chrono::DateTime<chrono::Utc>> {
        let scope = Uuid::parse_str(conversation).ok()?;
        self.hub.peer_read.lock().unwrap().get(&scope)?.at
    }
    fn message_read(&self, conversation: &str, id: i32) -> bool {
        let Ok(scope) = Uuid::parse_str(conversation) else {
            return false;
        };
        let Ok(server) = self.hub.identities.lock().unwrap().server(id, scope) else {
            return false;
        };
        let cutoff = self.hub.peer_read.lock().unwrap().get(&scope).map(|p| p.position);
        let own = self.hub.current_user().map(|u| u.id);
        self.hub
            .remote_messages
            .lock()
            .unwrap()
            .get(&server)
            .is_some_and(|message| {
                message.author_id == own && cutoff.is_some_and(|time| (message.created_at, message.id) <= time)
            })
    }
    fn reply_to(&self, conversation: &str, id: i32) -> Option<i32> {
        let scope = Uuid::parse_str(conversation).ok()?;
        let server = self.hub.identities.lock().unwrap().server(id, scope).ok()?;
        let reply = self
            .hub
            .remote_messages
            .lock()
            .unwrap()
            .get(&server)?
            .reply_to_id?;
        self.hub
            .identities
            .lock()
            .unwrap()
            .by_server
            .get(&reply)
            .copied()
    }
    fn pending_reply(&self, conversation: &str) -> Option<i32> {
        let scope = Uuid::parse_str(conversation).ok()?;
        let reply = self.hub.pending.lock().unwrap().get(&scope)?.reply?;
        self.hub
            .identities
            .lock()
            .unwrap()
            .by_server
            .get(&reply)
            .copied()
    }
    fn add_contact(&mut self, name: &str) -> Result<String, String> {
        self.add_friend(FriendRequest::Username(name.into()))
    }
    fn add_friend(&mut self, request: FriendRequest) -> Result<String, String> {
        self.hub
            .queue_at(self.epoch, self.generation, Command::AddFriend(request))?;
        Ok(String::new())
    }
    fn send(
        &mut self,
        conversation: &str,
        body: &str,
        attachment: Option<Attachment>,
    ) -> Result<(), String> {
        if body.trim().is_empty() && attachment.is_none() {
            return Err("Write a message or attach a file.".into());
        }
        let conversation = Uuid::parse_str(conversation).map_err(|_| "Invalid conversation.")?;
        let epoch = self.epoch;
        let _session = self.hub.account_apply(epoch)?;
        if self.generation != self.hub.generation.load(Ordering::Acquire) {
            return Err("Account changed.".into());
        }
        let operation = reserve_send(
            &mut self.hub.pending.lock().unwrap(),
            epoch,
            conversation,
            body,
            attachment,
        )?;
        let result = self.hub.commands.get().unwrap().send(
            &self.hub,
            epoch,
            Command::Send {
                reply: operation.reply,
                conversation,
                body: operation.body,
                attachment: operation.attachment,
                nonce: operation.nonce,
                upload: operation.upload,
                extra: operation.extra,
                extra_uploads: operation.extra_uploads,
                cancel: operation.cancel,
            },
        );
        let mut pending = self.hub.pending.lock().unwrap();
        if let Some(operation) = pending.get_mut(&conversation) {
            if result.is_ok() {
                operation.submitted = true;
            } else if operation.submitted {
                operation.inflight = false;
            } else {
                pending.remove(&conversation);
            }
        }
        result
    }
    fn is_sending(&self, conversation: &str) -> bool {
        let epoch = self.hub.api.epoch();
        let Ok(scope) = Uuid::parse_str(conversation) else {
            return false;
        };
        self.hub
            .pending
            .lock()
            .unwrap()
            .get(&scope)
            .is_some_and(|operation| operation.epoch == epoch && operation.inflight)
    }
    fn can_discard_send(&self, conversation: &str) -> bool {
        let Ok(scope) = Uuid::parse_str(conversation) else {
            return false;
        };
        self.hub
            .pending
            .lock()
            .unwrap()
            .get(&scope)
            .is_some_and(|operation| operation.epoch == self.hub.api.epoch() && !operation.inflight)
    }
    fn discard_send(&mut self, conversation: &str) -> Result<(), String> {
        self.hub.discard_pending_send(conversation)
    }
    fn edit(&mut self, conversation: &str, id: i32, body: &str) -> Result<(), String> {
        let conversation = Uuid::parse_str(conversation).map_err(|_| "Invalid conversation.")?;
        if !self
            .messages
            .iter()
            .any(|m| m.id == id && m.conversation == conversation.to_string() && m.outgoing)
        {
            return Err("Only your own messages can be edited.".into());
        }
        let id = self
            .hub
            .identities
            .lock()
            .unwrap()
            .server(id, conversation)?;
        self.hub.queue_at(
            self.epoch,
            self.generation,
            Command::Edit {
                conversation,
                id,
                body: body.into(),
            },
        )
    }
    fn delete(&mut self, conversation: &str, id: i32) -> Result<(), String> {
        let conversation = Uuid::parse_str(conversation).map_err(|_| "Invalid conversation.")?;
        if !self
            .messages
            .iter()
            .any(|m| m.id == id && m.conversation == conversation.to_string())
        {
            return Err("Message not found in this conversation.".into());
        }
        let id = self
            .hub
            .identities
            .lock()
            .unwrap()
            .server(id, conversation)?;
        self.hub.queue_at(
            self.epoch,
            self.generation,
            Command::Delete { conversation, id },
        )
    }
    fn start_call(&mut self, contact: &str) -> Result<(), String> {
        let conversation = Uuid::parse_str(contact).map_err(|_| "Invalid call contact.")?;
        // Treat both paths as user actions from this adapter's session.
        // Keep account changes and incoming call snapshots out of the decision.
        let _session = self.hub.account_apply(self.epoch)?;
        if self.generation != self.hub.generation.load(Ordering::Acquire) {
            return Err("Account changed.".into());
        }
        let current = self.hub.call.lock().unwrap();
        let same_contact = current.as_ref().filter(|c| c.conversation == conversation);
        let (call_id, action) = match same_contact {
            // A restored call is already accepted. A new invitation would be busy.
            Some(call) if call.state == "accepted" => {
                *self.hub.allowed_call.lock().unwrap() = Some(call.id);
                if self.hub.rtc().is_none() {
                    self.hub.join_call_media(self.epoch, conversation, call.id);
                }
                return Ok(());
            }
            Some(call) if call.state == "ringing" => (call.id, "accept"),
            _ => (Uuid::new_v4(), "start"),
        };
        drop(current);
        *self.hub.allowed_call.lock().unwrap() = Some(call_id);
        let result = self.hub.commands.get().unwrap().send(
            &self.hub,
            self.epoch,
            Command::Call {
                conversation,
                call_id,
                action,
            },
        );
        if result.is_err() {
            *self.hub.allowed_call.lock().unwrap() = None;
        }
        result
    }
    fn answer_call(&mut self, contact: &str, call_id: &str, accept: bool) -> Result<(), String> {
        let conversation = Uuid::parse_str(contact).map_err(|_| "Invalid call contact.")?;
        let call_id = Uuid::parse_str(call_id).map_err(|_| "Invalid call invitation.")?;
        if !self.hub.call.lock().unwrap().as_ref().is_some_and(|c| {
            c.conversation == conversation && c.id == call_id && c.state == "ringing"
        }) {
            return Err("This incoming call is no longer available.".into());
        }
        if accept {
            *self.hub.allowed_call.lock().unwrap() = Some(call_id);
        }
        let result = self.hub.queue_at(
            self.epoch,
            self.generation,
            Command::Call {
                conversation,
                call_id,
                action: if accept { "accept" } else { "decline" },
            },
        );
        if result.is_err() && accept {
            *self.hub.allowed_call.lock().unwrap() = None;
        }
        result
    }
    fn call_snapshot(&self, contact: &str) -> Option<CallSnapshot> {
        let rtc = self.hub.rtc();
        self.hub
            .call
            .lock()
            .ok()?
            .as_ref()
            .filter(|c| c.conversation.to_string() == contact)
            .map(|c| CallSnapshot {
                accepted: c.state == "accepted",
                connected: rtc
                    .as_ref()
                    .is_some_and(|rtc| rtc.connected.load(Ordering::Acquire))
                    && c.state == "accepted",
                elapsed_seconds: c.started.elapsed().as_secs(),
                remote_sharing: rtc
                    .as_ref()
                    .is_some_and(|rtc| rtc.remote_sharing.load(Ordering::Acquire)),
                screen_error: rtc
                    .as_ref()
                    .map(|rtc| {
                        #[cfg(not(target_os="android"))]
                        {rtc.media_error()}
                        #[cfg(target_os="android")]
                        {rtc.error.lock().unwrap().clone()}
                    })
                    .unwrap_or_default(),
            })
    }
    fn local_screen_audio_active(&self) -> bool {
        #[cfg(target_os = "android")]
        {
            self.hub
                .rtc()
                .is_some_and(|rtc| rtc.screen_audio_active.load(Ordering::Acquire))
        }
        #[cfg(not(target_os = "android"))]
        {
            false
        }
    }
    fn local_capture_phases(&self) -> Option<(String, String)> {
        #[cfg(target_os = "android")]
        {
            self.hub.rtc().map(|rtc| rtc.capture_phases())
        }
        #[cfg(not(target_os = "android"))]
        {
            None
        }
    }
    fn start_screen_share(
        &mut self,
        _contact: &str,
        settings: crate::chat::capture_settings::CaptureSettings,
    ) -> Result<(), String> {
        let rtc = self
            .hub
            .rtc()
            .filter(|rtc| rtc.connected.load(Ordering::Acquire))
            .ok_or("Wait for the media connection before starting capture.")?;
        #[cfg(target_os = "android")]
        let (request_cancel, request_id) = rtc.capture_request_for(false);
        #[cfg(not(target_os = "android"))]
        let (request_cancel, request_id) = rtc.capture_request();
        let queued = self.hub.queue_at(
            self.epoch,
            self.generation,
            Command::Video(Some(screenshare::rtc::VideoSettings {
                #[cfg(feature = "synthetic-media-tests")]
                synthetic: false,
                device: settings.monitor,
                resolution: settings.resolution,
                frame_rate: settings.frame_rate,
                bitrate_bps: settings.bitrate_bps,
                codec: screenshare::video_policy::Codec::setting(&settings.codec)?,
                camera: false,
                capture_audio: settings.capture_audio,
                audio_bitrate_bps: settings.audio.bitrate_bps,
                request_cancel,
                request_id,
            })),
        );
        #[cfg(target_os = "android")]
        if queued.is_err() {
            rtc.cancel_capture_for(false);
        }
        queued
    }
    fn stop_screen_share(&mut self, _contact: &str) -> Result<(), String> {
        if let Some(rtc) = self.hub.rtc() {
            #[cfg(target_os = "android")]
            rtc.cancel_capture_for(false);
            #[cfg(not(target_os = "android"))]
            {
                let stopped_id = rtc.cancel_capture();
                self.hub.runtime.spawn(async move {
                    rtc.stop_video_before(stopped_id).await;
                });
            }
        }
        Ok(())
    }
    fn set_camera(
        &mut self,
        _contact: &str,
        settings: Option<crate::chat::capture_settings::CameraSettings>,
    ) -> Result<(), String> {
        if settings.is_none() {
            if let Some(rtc) = self.hub.rtc() {
                #[cfg(target_os = "android")]
                rtc.cancel_capture_for(true);
                #[cfg(not(target_os = "android"))]
                {
                    let stopped_id = rtc.cancel_capture();
                    self.hub.runtime.spawn(async move {
                        rtc.stop_video_before(stopped_id).await;
                    });
                }
            }
            return Ok(());
        }
        let rtc = self
            .hub
            .rtc()
            .filter(|rtc| rtc.connected.load(Ordering::Acquire))
            .ok_or("Wait for the media connection before starting capture.")?;
        #[cfg(target_os = "android")]
        let (request_cancel, request_id) = rtc.capture_request_for(true);
        #[cfg(not(target_os = "android"))]
        let (request_cancel, request_id) = rtc.capture_request();
        let queued = self.hub.queue_at(
            self.epoch,
            self.generation,
            Command::Video(settings.map(|settings| screenshare::rtc::VideoSettings {
                #[cfg(feature = "synthetic-media-tests")]
                synthetic: false,
                device: settings.device,
                resolution: settings.resolution,
                frame_rate: 30,
                bitrate_bps: 2_000_000,
                codec: screenshare::video_policy::Codec::H264,
                camera: true,
                capture_audio: false,
                audio_bitrate_bps: 128_000,
                request_cancel,
                request_id,
            })),
        );
        #[cfg(target_os = "android")]
        if queued.is_err() {
            rtc.cancel_capture_for(true);
        }
        queued
    }
    fn local_screen_preview(&self, _contact: &str) -> Option<slint::Image> {
        self.hub
            .rtc()
            .and_then(|rtc| rtc.local.lock().unwrap().clone())
            .map(frame_image)
    }
    fn stream_diagnostics(&self, _contact: &str) -> crate::chat::StreamDiagnostics {
        crate::chat::StreamDiagnostics {
            native: self.hub.rtc().map(|rtc| {
                if rtc.capture_requested() {
                    rtc.stats.lock().unwrap().clone()
                } else {
                    rtc.receive_stats.lock().unwrap().clone()
                }
            }),
            ..Default::default()
        }
    }
    fn set_call_volumes(&mut self, _contact: &str, screen: f32, voice: f32) -> Result<(), String> {
        *self.hub.receive_gains.lock().unwrap() = (screen, voice);
        if let Some(rtc) = self.hub.rtc() {
            rtc.set_receive_volumes(screen, voice);
        }
        Ok(())
    }
    fn set_screen_audio(&mut self, _contact: &str, enabled: bool, bitrate: u64) -> Result<(), String> {
        self.hub.queue_at(
            self.epoch,
            self.generation,
            Command::ScreenAudio { enabled, bitrate },
        )
    }
    fn end_call(&mut self, contact: &str) -> Result<(), String> {
        let intent = self.hub.allowed_call.lock().unwrap().take();
        if let Some(stop) = self.hub.media_join.lock().unwrap().take() {
            stop.cancel();
        }
        if let Some(rtc) = self.hub.rtc.lock().unwrap().take() {
            rtc.cancel();
        }
        let conversation = Uuid::parse_str(contact).map_err(|_| "Invalid call contact.")?;
        let call_id = self
            .hub
            .call
            .lock()
            .unwrap()
            .as_ref()
            .filter(|c| c.conversation == conversation)
            .map(|c| c.id)
            .or(intent);
        if let Some(call_id) = call_id {
            self.hub
                .dispatch_end_call(self.hub.api.epoch(), conversation, call_id);
        }
        Ok(())
    }
}

pub fn frame_image(frame: screenshare::rtc::Frame) -> slint::Image {
    #[cfg(target_os = "android")]
    let pixels = slint::SharedPixelBuffer::clone_from_slice(&frame.rgba, frame.width, frame.height);
    #[cfg(not(target_os = "android"))]
    let pixels = frame.rgba;
    slint::Image::from_rgba8(pixels)
}

#[cfg(not(target_os="android"))]
fn commit_audio_settings(
    current:&mut crate::chat::AudioSettings,
    requested:crate::chat::AudioSettings,
    apply:impl FnOnce(&crate::chat::AudioSettings,&crate::chat::AudioSettings)->Result<(),String>,
)->Result<(),String>{
    apply(current,&requested)?;
    *current=requested;
    Ok(())
}
#[cfg(all(test, not(target_os = "android")))]
#[path = "backend/android_attachment_tests.rs"]
mod android_attachment_tests;
#[cfg(test)]
#[path = "backend/stage_b_tests.rs"]
mod stage_b_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use slint::Model;
    #[test]
    fn failed_microphone_switch_does_not_commit_and_same_preference_retries(){
        let mut active=crate::chat::AudioSettings{microphone:"owned-old".into(),..Default::default()};
        let requested=crate::chat::AudioSettings{microphone:"owned-yeti".into(),..Default::default()};
        let mut attempts=0;
        let failed=commit_audio_settings(&mut active,requested.clone(),|previous,next|{
            assert_ne!(previous.microphone,next.microphone);attempts+=1;
            Err("Owned device disappeared".into())
        });
        assert!(failed.is_err());assert_eq!(active.microphone,"owned-old");
        commit_audio_settings(&mut active,requested,|previous,next|{
            assert_ne!(previous.microphone,next.microphone);attempts+=1;Ok(())
        }).unwrap();
        assert_eq!(attempts,2);assert_eq!(active.microphone,"owned-yeti");
    }
    pub(super) fn fixture_message(scope: Uuid, server: Uuid, content: &str) -> models::Message {
        serde_json::from_value(json!({"id":server,"author_id":Uuid::nil(),"direct_conversation_id":scope,"channel_id":null,"content":content,"reply_to_id":null,"created_at":"2026-10-10T12:00:00Z"})).unwrap()
    }
    pub(super) fn fixture_hub(profile: PathBuf, api: &str) -> Arc<Hub> {
        let hub = Hub::with_vault(
            profile,
            Endpoints::new(api, true).unwrap(),
            Some(Arc::new(screenshare::network::vault::MemoryVault::default())),
        )
        .unwrap();
        *hub.user.lock().unwrap() = Some(models::User {
            id: Uuid::nil(),
            username: "fixture".into(),
            display_name: "Fixture".into(),
            ..Default::default()
        });
        hub.authenticated_epoch
            .store(hub.api.epoch(), Ordering::Release);
        hub
    }

    #[test]
    fn gui_zip_reply_typing_receipts_keep_scope_and_account_boundaries() {
        let directory = tempfile::tempdir().unwrap();
        let hub = fixture_hub(directory.path().into(), "http://127.0.0.1:1/api/v1/");
        let scope = Uuid::new_v4();
        let other = Uuid::new_v4();
        let peer = Uuid::new_v4();
        hub.peers.lock().unwrap().insert(scope, peer);
        let target = fixture_message(scope, Uuid::new_v4(), "target");
        hub.upsert_message(0, target.clone()).unwrap();
        let id = hub.identities.lock().unwrap().by_server[&target.id];
        let mut reply = fixture_message(scope, Uuid::new_v4(), "reply");
        reply.reply_to_id = Some(target.id);
        reply.created_at += chrono::Duration::seconds(1);
        hub.upsert_message(0, reply.clone()).unwrap();
        let ui = hub.identities.lock().unwrap().by_server[&reply.id];
        let mut adapter = ChatAdapter::new(hub.clone());
        assert_eq!(adapter.reply_to(&scope.to_string(), ui), Some(id));
        assert_eq!(adapter.reply_to(&other.to_string(), ui), None);
        assert!(!adapter.message_read(&scope.to_string(), ui));
        let (commands, mut outbound) = tokio::sync::mpsc::channel(4);
        *hub.realtime_commands.lock().unwrap() = Some(commands);
        adapter.set_typing(&scope.to_string(), true).unwrap();
        assert_eq!(
            outbound.try_recv().unwrap(),
            json!({"op":"typing.start","conversation_id":scope})
        );
        assert!(adapter.set_typing(&other.to_string(), true).is_err());
        let event = |kind: &str, user: Uuid, data: Value| realtime::Envelope {
            version: 1,
            event_id: Uuid::new_v4(),
            kind: kind.into(),
            sequence: 0,
            occurred_at: "2026-10-14T12:00:00Z".into(),
            data: {
                let mut data = data;
                data["user_id"] = user.to_string().into();
                data
            },
        };
        hub.runtime.block_on(async {
            hub.remote_event(
                0,
                &event("typing.started", peer, json!({"conversation_id":scope})),
            )
            .await
            .unwrap();
            hub.remote_event(
                0,
                &event(
                    "read_state.updated",
                    Uuid::new_v4(),
                    json!({"scope":format!("d:{scope}"),"last_read_message_id":reply.id}),
                ),
            )
            .await
            .unwrap();
            assert!(!adapter.message_read(&scope.to_string(), ui));
            hub.remote_event(0, &event("conversation.updated", peer, json!({
                "conversation_id":scope, "last_delivered_message_id":reply.id, "created_at":reply.created_at
            }))).await.unwrap();
            assert!(adapter.message_delivered(&scope.to_string(), ui));
            assert!(!adapter.message_read(&scope.to_string(), ui));
            hub.remote_event(
                0,
                &event(
                    "read_state.updated",
                    peer,
                    json!({"scope":format!("d:{scope}"),"last_read_message_id":reply.id,
                           "last_read_at":"2026-10-14T12:05:00Z"}),
                ),
            )
            .await
            .unwrap();
        });
        assert!(adapter.message_read(&scope.to_string(), ui));
        assert_eq!(adapter.peer_read_at(&scope.to_string()).unwrap().to_rfc3339(), "2026-10-14T12:05:00+00:00");
        assert!(adapter.peer_read_at(&other.to_string()).is_none());
        // A slower, older REST snapshot must not overwrite the live read time.
        hub.advance_marker(0, scope, &json!({
            "message_id": target.id, "created_at": target.created_at,
            "read_at":"2026-10-14T12:04:00Z"
        }), "message_id", true);
        assert_eq!(adapter.peer_read_at(&scope.to_string()).unwrap().to_rfc3339(), "2026-10-14T12:05:00+00:00");
        assert!(!adapter.message_read(&other.to_string(), ui));
        assert!(adapter
            .poll_events()
            .iter()
            .any(|e| matches!(e, ChatEvent::TypingChanged { typing: true, .. })));
        assert!(adapter
            .send_many_reply(&other.to_string(), "cross-scope", vec![], Some(id))
            .is_err());
        hub.clear_local();
        assert!(hub.peer_read.lock().unwrap().is_empty());
    }

    #[test]
    fn queued_profile_download_does_not_overwrite_a_newer_image_choice() {
        let directory = tempfile::tempdir().unwrap();
        let hub = fixture_hub(directory.path().into(), "http://127.0.0.1:1/api/v1/");
        let mut adapter = ChatAdapter::new(hub.clone());
        hub.emit(0, ChatEvent::OwnProfileImages {
            avatar: Some(directory.path().join("old.png")), banner: None,
            clear_missing: true, image_intents: [0, 0],
        });
        hub.profile_image_intents[0].fetch_add(1, Ordering::AcqRel);
        assert!(!adapter.poll_events().iter().any(|event| matches!(event, ChatEvent::OwnProfileImages { .. })));
        hub.profile_image_pending[0].store(1, Ordering::Release);
        hub.emit(0, ChatEvent::OwnProfileImages {
            avatar: Some(directory.path().join("new.png")), banner: None,
            clear_missing: true, image_intents: [1, 0],
        });
        assert!(!adapter.poll_events().iter().any(|event| matches!(event, ChatEvent::OwnProfileImages { .. })));
        hub.profile_image_pending[0].store(0, Ordering::Release);
        hub.emit(0, ChatEvent::OwnProfileImages {
            avatar: Some(directory.path().join("new.png")), banner: None,
            clear_missing: true, image_intents: [1, 0],
        });
        assert!(adapter.poll_events().iter().any(|event| matches!(event,
            ChatEvent::OwnProfileImages { avatar: Some(path), .. } if path.ends_with("new.png"))));
    }

    #[test]
    fn repair_profile_reloads_keep_contact_and_dialog_file_alive() {
        let directory=tempfile::tempdir().unwrap();let hub=fixture_hub(directory.path().into(),"http://127.0.0.1:1/api/v1/");let id=Uuid::new_v4();
        let first=tempfile::Builder::new().suffix(".png").tempfile().unwrap();image::RgbImage::from_pixel(16,16,image::Rgb([180,20,50])).save(first.path()).unwrap();
        let contact_path=hub.retain_profile_file(id,first);
        let second=tempfile::Builder::new().suffix(".png").tempfile().unwrap();image::RgbImage::from_pixel(16,16,image::Rgb([180,20,50])).save(second.path()).unwrap();
        let dialog_path=hub.retain_profile_file(id,second);assert_eq!(contact_path,dialog_path);assert!(contact_path.is_file());assert!(screenshare::profile_images::load(&contact_path).is_ok());
        hub.retain_display(&[]);
        assert!(contact_path.is_file(), "Pruning message attachments must not unlink a contact avatar");
        hub.clear_local();assert!(!contact_path.exists());
    }
    #[test]
    fn delivery_friend_request_snapshot_and_response_use_existing_routes() {
        use axum::{routing::get, Json, Router};
        let directory=tempfile::tempdir().unwrap();let listener=std::net::TcpListener::bind("127.0.0.1:0").unwrap();listener.set_nonblocking(true).unwrap();
        let hub=fixture_hub(directory.path().into(),&format!("http://{}/api/v1/",listener.local_addr().unwrap()));
        let runtime=hub.runtime.clone();
        runtime.block_on(async {
            let id=Uuid::new_v4(); let pending=Arc::new(AtomicBool::new(true)); let state=pending.clone();let response=pending.clone();
            let app=Router::new()
                .route("/api/v1/direct-conversations",get(||async{Json(json!({"items":[]}))}))
                .route("/api/v1/friends",get(||async{Json(json!({"items":[]}))}))
                .route("/api/v1/media/direct-calls",get(||async{Json(json!({"items":[]}))}))
                .route("/api/v1/friends/requests",get(move||{let state=state.clone();async move{Json(json!({"items":if state.load(Ordering::Acquire){vec![json!({"id":id,"direction":"incoming","state":"pending","sender":{"username":"alice"}})]}else{vec![]}}))}}))
                .route("/api/v1/friends/requests/{id}/accept",axum::routing::post(move|axum::extract::Path(actual):axum::extract::Path<Uuid>|{let response=response.clone();async move{assert_eq!(actual,id);response.store(false,Ordering::Release);Json(json!({"state":"accepted"}))}}));
            let listener=tokio::net::TcpListener::from_std(listener).unwrap();let server=tokio::spawn(async move{axum::serve(listener,app).await.unwrap();});
            hub.snapshot(0).await.unwrap();
            assert!(hub.events.lock().unwrap().iter().any(|(_,e)|matches!(e,ChatEvent::FriendRequests(rows) if rows.len()==1 && rows[0].id==id.to_string() && rows[0].name.contains("alice") && rows[0].unread==1)));
            hub.execute(0,Command::RespondFriend{id,accept:true}).await.unwrap();hub.snapshot(0).await.unwrap();
            assert!(!pending.load(Ordering::Acquire));
            assert!(hub.events.lock().unwrap().iter().any(|(_,e)|matches!(e,ChatEvent::FriendRequests(rows) if rows.is_empty())));
            server.abort();
        });
    }
    #[test]
    fn repair_call_resync_recovers_acceptance_and_clears_failed_join() {
        use axum::{routing::get,Json,Router};
        let directory=tempfile::tempdir().unwrap();let listener=std::net::TcpListener::bind("127.0.0.1:0").unwrap();listener.set_nonblocking(true).unwrap();
        let hub=fixture_hub(directory.path().into(),&format!("http://{}/api/v1/",listener.local_addr().unwrap()));
        let id=Uuid::new_v4();let conversation=Uuid::new_v4();
        *hub.call.lock().unwrap()=Some(CallState{conversation,id,state:"ringing".into(),started:Instant::now()});
        *hub.allowed_call.lock().unwrap()=Some(id);
        let runtime=hub.runtime.clone();runtime.block_on(async {
            let attempted=Arc::new(AtomicBool::new(false));let seen=attempted.clone();let grant_release=Arc::new(tokio::sync::Notify::new());let release=grant_release.clone();
            let app=Router::new().route("/api/v1/media/direct-calls",get(move||async move{Json(json!({"items":[{"conversation_id":conversation,"call_id":id,"caller_id":Uuid::nil(),"state":"accepted","expires_at":"2099-01-01T00:00:00Z"}]}))}))
                .route("/api/v1/media/token",axum::routing::post(move||{let seen=seen.clone();let release=release.clone();async move{seen.store(true,Ordering::Release);release.notified().await;(axum::http::StatusCode::FORBIDDEN,Json(json!({"error":{"code":"fixture_denied","message":"No physical audio in this signaling test"}})))}}));
            let listener=tokio::net::TcpListener::from_std(listener).unwrap();let server=tokio::spawn(async move{axum::serve(listener,app).await.unwrap();});
            *hub.call_sync_at.lock().unwrap()=Instant::now()-Duration::from_secs(2);hub.reconcile_call();
            tokio::time::timeout(Duration::from_secs(8),async{while !attempted.load(Ordering::Acquire){tokio::time::sleep(Duration::from_millis(10)).await;}}).await.unwrap();
            let adapter=ChatAdapter::new(hub.clone());let status=adapter.call_snapshot(&conversation.to_string()).unwrap();assert!(status.accepted);assert!(!status.connected);
            let call=|state:&str|models::DirectCall{conversation_id:conversation,call_id:id,caller_id:Uuid::nil(),state:state.into(),expires_at:chrono::Utc::now()+chrono::Duration::hours(1)};
            hub.accept_call(0,call("ringing"));assert_eq!(hub.call.lock().unwrap().as_ref().unwrap().state,"accepted");
            grant_release.notify_one();
            tokio::time::timeout(Duration::from_secs(3),async{while hub.call.lock().unwrap().is_some(){tokio::time::sleep(Duration::from_millis(10)).await;}}).await.unwrap();
            assert!(hub.allowed_call.lock().unwrap().is_none());assert!(hub.events.lock().unwrap().iter().any(|(_,e)|matches!(e,ChatEvent::CallFailed{..})));server.abort();
        });
    }
    #[test]
    fn restored_accepted_call_rejects_stale_account_adapter() {
        let directory = tempfile::tempdir().unwrap();
        let hub = fixture_hub(directory.path().into(), "http://127.0.0.1:0/api/v1/");
        let mut stale = ChatAdapter::new(hub.clone());
        hub.generation.fetch_add(1, Ordering::AcqRel);
        let conversation = Uuid::new_v4();
        *hub.call.lock().unwrap() = Some(CallState {
            conversation,
            id: Uuid::new_v4(),
            state: "accepted".into(),
            started: Instant::now(),
        });

        assert_eq!(
            stale.start_call(&conversation.to_string()),
            Err("Account changed.".into())
        );
        assert!(hub.allowed_call.lock().unwrap().is_none());
        assert!(hub.media_join.lock().unwrap().is_none());
    }
    #[test]
    fn restored_accepted_call_rejoins_instead_of_starting_busy_invitation() {
        use axum::{routing::post, Json, Router};
        let directory = tempfile::tempdir().unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let hub = fixture_hub(
            directory.path().into(),
            &format!("http://{}/api/v1/", listener.local_addr().unwrap()),
        );
        let call_id = Uuid::new_v4();
        let conversation = Uuid::new_v4();
        // Restored from the server after a restart: accepted, without local intent.
        *hub.call.lock().unwrap() = Some(CallState { conversation, id: call_id, state: "accepted".into(), started: Instant::now() });
        let runtime = hub.runtime.clone();
        runtime.block_on(async {
            let token_requested = Arc::new(AtomicBool::new(false));
            let seen = token_requested.clone();
            let invitations = Arc::new(AtomicUsize::new(0));
            let count = invitations.clone();
            let app = Router::new()
                .route("/api/v1/media/token", post(move |Json(body): Json<Value>| {
                    let seen = seen.clone();
                    async move {
                        assert_eq!(body["resource_type"], "direct_call");
                        assert_eq!(body["resource_id"], conversation.to_string());
                        seen.store(true, Ordering::Release);
                        (axum::http::StatusCode::FORBIDDEN, Json(json!({"error": {"code": "fixture_denied", "message": "No physical audio in this signaling test"}})))
                    }
                }))
                .route("/api/v1/media/direct-calls/{id}", post(move |Json(body): Json<Value>| {
                    let count = count.clone();
                    async move {
                        if body["action"] == "start" || body["action"] == "accept" {
                            count.fetch_add(1, Ordering::AcqRel);
                        }
                        Json(json!({"conversation_id": conversation, "call_id": body["call_id"], "caller_id": Uuid::nil(), "state": "ended", "expires_at": "2099-01-01T00:00:00Z"}))
                    }
                }));
            let listener = tokio::net::TcpListener::from_std(listener).unwrap();
            let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap(); });
            let mut adapter = ChatAdapter::new(hub.clone());
            adapter.start_call(&conversation.to_string()).unwrap();
            tokio::time::timeout(Duration::from_secs(8), async {
                while !token_requested.load(Ordering::Acquire) { tokio::time::sleep(Duration::from_millis(10)).await; }
            }).await.unwrap();
            assert_eq!(invitations.load(Ordering::Acquire), 0, "a restored accepted call must be rejoined, not started again");
            server.abort();
        });
    }
    #[test]
    fn social_friend_request_uses_actual_api_query_contract() {
        use axum::{extract::Query, routing::get, Json, Router};
        let directory=tempfile::tempdir().unwrap();
        let listener=std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();let address=listener.local_addr().unwrap();
        let hub=fixture_hub(directory.path().into(),&format!("http://{address}/api/v1/"));
        let runtime=hub.runtime.clone();
        runtime.block_on(async {
            let peer=Uuid::new_v4();
            let user=models::User{id:peer,username:"bob.one".into(),display_name:"Bob".into(),..Default::default()};
            let received=Arc::new(std::sync::atomic::AtomicBool::new(false));let seen=received.clone();
            let app=Router::new()
                .route("/api/v1/users/search",get(move |Query(query):Query<HashMap<String,String>>|{let user=user.clone();async move {
                    assert_eq!(query.get("q").map(String::as_str),Some("bob.one"));
                    assert!(!query.contains_key("query"));Json(json!({"items":[user]}))
                }}))
                .route("/api/v1/friends/requests",get(||async{Json(json!({"items":[]}))}).post(move|Json(body):Json<Value>|{let seen=seen.clone();async move {
                    assert_eq!(body["recipient_id"],peer.to_string());seen.store(true,Ordering::Release);Json(json!({}))
                }}));
            let listener=tokio::net::TcpListener::from_std(listener).unwrap();
            let server=tokio::spawn(async move{axum::serve(listener,app).await.unwrap();});
            hub.execute(0,Command::AddFriend(FriendRequest::Username("  bob.one  ".into()))).await.unwrap();
            assert!(received.load(Ordering::Acquire));server.abort();
        });
    }
    #[test]
    fn delivery_profile_avatar_refresh_and_logout_images() {
        use slint::platform::{software_renderer::{MinimalSoftwareWindow,RepaintBufferType},Platform,WindowAdapter};
        use std::rc::Rc;
        struct Headless(Rc<MinimalSoftwareWindow>);
        impl Platform for Headless { fn create_window_adapter(&self)->Result<Rc<dyn WindowAdapter>,slint::PlatformError>{Ok(self.0.clone())} }
        let window=MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window))).unwrap();
        let directory=tempfile::tempdir().unwrap();let photo=directory.path().join("profile.png");
        image::RgbImage::from_pixel(16,16,image::Rgb([160,60,220])).save(&photo).unwrap();
        let app=crate::AppWindow::new().unwrap();app.set_login_visible(false);app.set_page(1);
        crate::profile::setup_at(&app,directory.path().join("local-profile.json"));
        let runtime=crate::chat::setup(&app);
        runtime.events.send(ChatEvent::ContactUpsert(Contact{id:"avatar-peer".into(),name:"Avatar peer".into(),presence:Presence::Online,avatar:0,avatar_path:Some(photo.clone()),unread:0})).unwrap();
        for _ in 0..8 {std::thread::sleep(Duration::from_millis(15));slint::platform::update_timers_and_animations();}
        assert_eq!(app.get_chat_contacts().iter().find(|c|c.id=="avatar-peer").unwrap().avatar.size().width,16);
        let changed=directory.path().join("changed.png");image::RgbImage::from_pixel(32,32,image::Rgb([20,220,80])).save(&changed).unwrap();
        runtime.events.send(ChatEvent::ContactUpsert(Contact{id:"avatar-peer".into(),name:"Avatar peer".into(),presence:Presence::Online,avatar:0,avatar_path:Some(changed),unread:0})).unwrap();
        for _ in 0..8 {std::thread::sleep(Duration::from_millis(15));slint::platform::update_timers_and_animations();}
        assert_eq!(app.get_chat_contacts().iter().find(|c|c.id=="avatar-peer").unwrap().avatar.size().width,32);

        app.set_peer_profile_open(true);app.set_peer_profile_request(2);app.set_peer_profile_contact("fixture".into());
        let event=|request,name:&str|ChatEvent::PublicProfile{contact:"fixture".into(),request,user:"peer".into(),name:name.into(),bio:"Shared biography".into(),status:"Hello".into(),style:2,primary:"#a140e8".into(),secondary:"#ef70ff".into(),avatar:Some(photo.clone()),banner:Some(photo.clone())};
        runtime.events.send(event(1,"Stale peer")).unwrap();
        runtime.events.send(event(2,"Correct peer")).unwrap();
        for _ in 0..15 {slint::platform::update_timers_and_animations();std::thread::sleep(std::time::Duration::from_millis(10));}
        assert_eq!(app.get_peer_profile_name().as_str(),"Correct peer");
        assert_eq!(app.get_peer_profile_bio().as_str(),"Shared biography");
        assert!(app.get_peer_profile_has_picture());assert_eq!(app.get_peer_profile_background().size().width,16);
        runtime.events.send(ChatEvent::PeerProfileChanged { contact: "elsewhere".into() }).unwrap();
        runtime.events.send(ChatEvent::PeerProfileChanged { contact: "fixture".into() }).unwrap();
        runtime.events.send(event(3, "Updated peer")).unwrap();
        runtime.events.send(event(2, "Stale response")).unwrap();
        for _ in 0..15 { slint::platform::update_timers_and_animations(); std::thread::sleep(std::time::Duration::from_millis(10)); }
        assert_eq!(app.get_peer_profile_request(), 3);
        assert_eq!(app.get_peer_profile_name().as_str(), "Updated peer");
        runtime.events.send(ChatEvent::Reset).unwrap();
        for _ in 0..10 {slint::platform::update_timers_and_animations();std::thread::sleep(std::time::Duration::from_millis(10));}
        assert!(!app.get_peer_profile_open());assert_eq!(app.get_peer_profile_picture().size().width,0);
    }

    #[test]
    fn issue167_incoming_call_is_deduplicated_and_acceptance_clears_invitation() {
        let directory = tempfile::tempdir().unwrap();
        let hub = fixture_hub(directory.path().to_owned(), "http://127.0.0.1:1/api/v1/");
        let mut call = models::DirectCall {
            conversation_id: Uuid::new_v4(),
            call_id: Uuid::new_v4(),
            caller_id: Uuid::new_v4(),
            state: "ringing".into(),
            expires_at: chrono::Utc::now() + chrono::Duration::seconds(90),
        };
        hub.accept_call(0, call.clone());
        hub.accept_call(0, call.clone());
        assert_eq!(
            hub.events
                .lock()
                .unwrap()
                .iter()
                .filter(|(_, e)| matches!(e, ChatEvent::IncomingCall { .. }))
                .count(),
            1
        );
        call.state = "accepted".into();
        hub.accept_call(0, call.clone());
        assert!(
            hub.rtc().is_none(),
            "Remote acceptance must not capture without local consent"
        );
        assert!(hub.events.lock().unwrap().iter().any(|(_, e)| matches!(e, ChatEvent::CallInvitationClosed { call_id } if call_id == &call.call_id.to_string())));
        hub.shutdown();
    }

    #[test]
    fn message_authors_use_usernames_for_both_sides_of_a_direct_chat() {
        let directory = tempfile::tempdir().unwrap();
        let hub = fixture_hub(directory.path().to_owned(), "http://127.0.0.1:1/api/v1/");
        let scope = Uuid::new_v4();
        let peer = Uuid::new_v4();
        hub.usernames.lock().unwrap().insert(peer, "socir".into());
        let mut incoming = fixture_message(scope, Uuid::new_v4(), "hello");
        incoming.author_id = Some(peer);
        assert_eq!(hub.message(0, incoming.clone()).unwrap().author, "socir");
        incoming.author_id = Some(hub.current_user().unwrap().id);
        assert_eq!(hub.message(0, incoming).unwrap().author, "fixture");
    }
    #[test]
    fn old_reaction_replay_cannot_restore_removed_reactions() {
        let dir = tempfile::tempdir().unwrap();
        let hub = fixture_hub(dir.path().into(), "http://127.0.0.1:9/api/v1/");
        let scope = Uuid::new_v4();
        let id = Uuid::new_v4();
        let mut old = fixture_message(scope, id, "reaction target");
        old.reactions_revision = 1;
        old.reactions = vec![json!({"emoji":"👍", "user_id":Uuid::nil()})];
        hub.upsert_message(0, old.clone()).unwrap();
        let mut removed = old.clone();
        removed.reactions.clear();
        removed.reactions_revision = 2;
        hub.upsert_message(0, removed).unwrap();
        hub.upsert_message(0, old).unwrap();
        assert!(hub.remote_messages.lock().unwrap()[&id]
            .reactions
            .is_empty());
    }

    #[test]
    fn older_pages_deduplicate_and_release_evicted_canonical_snapshots() {
        let dir = tempfile::tempdir().unwrap();
        let hub = fixture_hub(dir.path().into(), "http://127.0.0.1:9/api/v1/");
        let scope = Uuid::new_v4();
        let mut adapter = ChatAdapter::new(hub.clone());
        let mut page = vec![];
        for index in 0..700 {
            let remote = fixture_message(scope, Uuid::new_v4(), &format!("message {index}"));
            hub.upsert_message(0, remote.clone()).unwrap();
            page.push(hub.message(0, remote).unwrap());
        }
        hub.events.lock().unwrap().clear();
        adapter.messages = page[600..].to_vec();
        adapter
            .apply_event(ChatEvent::OlderPage {
                conversation: scope.to_string(),
                messages: page,
            })
            .unwrap();
        let _ = adapter.poll_events();
        assert_eq!(adapter.messages.len(), 500);
        assert_eq!(hub.remote_messages.lock().unwrap().len(), 500);
        assert_eq!(hub.identities.lock().unwrap().by_ui.len(), 500);
        let overlap = adapter.messages[..100].to_vec();
        adapter
            .apply_event(ChatEvent::OlderPage {
                conversation: scope.to_string(),
                messages: overlap,
            })
            .unwrap();
        assert_eq!(adapter.messages.len(), 500);
        let ids: std::collections::HashSet<_> = adapter.messages.iter().map(|m| m.id).collect();
        assert_eq!(ids.len(), 500);
        let before = adapter.messages[0].id;
        let arrival = fixture_message(scope, Uuid::new_v4(), "new while reading old history");
        hub.upsert_message(0, arrival.clone()).unwrap();
        let incoming = hub.message(0, arrival).unwrap();
        adapter
            .apply_event(ChatEvent::MessageUpsert(incoming))
            .unwrap();
        assert_eq!(adapter.messages.len(), 500);
        assert_eq!(
            adapter.messages[0].id, before,
            "realtime must not displace the historical viewport"
        );
    }

    #[test]
    fn received_message_delete_uses_the_mapped_dm_and_waits_for_the_server() {
        let directory = tempfile::tempdir().unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let hub = fixture_hub(directory.path().into(), &format!("http://{address}/api/v1/"));
        let scope = Uuid::new_v4();
        let remote_id = Uuid::new_v4();
        let mut incoming = fixture_message(scope, remote_id, "received");
        incoming.author_id = Some(Uuid::new_v4());
        hub.upsert_message(0, incoming).unwrap();
        let mut adapter = ChatAdapter::new(hub.clone());
        for event in adapter.poll_events() {
            adapter.apply_event(event).unwrap();
        }
        let id = adapter.messages[0].id;
        assert!(!adapter.messages[0].outgoing);
        assert!(adapter.delete(&Uuid::new_v4().to_string(), id).is_err());
        assert!(adapter.edit(&scope.to_string(), id, "edited").is_err());
        hub.runtime.block_on(async {
            let deny = Arc::new(AtomicBool::new(true));
            let router = axum::Router::new().route(
                &format!("/api/v1/messages/{remote_id}"),
                axum::routing::delete(move || {
                    let denied = deny.swap(false, Ordering::SeqCst);
                    async move {
                        if denied {
                            (axum::http::StatusCode::FORBIDDEN, r#"{"error":{"code":"message_delete_denied"}}"#)
                        } else {
                            (axum::http::StatusCode::NO_CONTENT, "")
                        }
                    }
                }),
            );
            let listener = tokio::net::TcpListener::from_std(listener).unwrap();
            let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
            adapter.delete(&scope.to_string(), id).unwrap();
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    for event in adapter.poll_events() {
                        if let ChatEvent::Failure(reason) = event {
                            assert!(reason.contains("server denied deletion"));
                            assert!(!reason.contains(&remote_id.to_string()));
                            return;
                        }
                        adapter.apply_event(event).unwrap();
                    }
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            }).await.unwrap();
            assert_eq!(adapter.messages.len(), 1);
            adapter.delete(&scope.to_string(), id).unwrap();
            assert_eq!(adapter.messages.len(), 1);
            tokio::time::timeout(Duration::from_secs(5), async {
                while !adapter.messages.is_empty() {
                    for event in adapter.poll_events() {
                        assert!(!matches!(event, ChatEvent::Failure(_)));
                        adapter.apply_event(event).unwrap();
                    }
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            }).await.unwrap();
            server.abort();
        });
        assert!(adapter.delete(&scope.to_string(), id).is_err());
    }

    #[test]
    fn compact_realtime_edit_loads_canonical_message_and_keeps_tombstones() {
        use axum::{routing::get, Router};
        let directory = tempfile::tempdir().unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let hub = fixture_hub(
            directory.path().into(),
            &format!("http://{address}/api/v1/"),
        );
        let runtime = hub.runtime.clone();
        runtime.block_on(async {
            let scope = Uuid::new_v4();
            let id = Uuid::new_v4();
            hub.upsert_message(0, fixture_message(scope, id, "before edit")).unwrap();
            let mut edited = fixture_message(scope, id, "edited by peer");
            edited.updated_at = Some("2026-10-10T12:01:00Z".parse().unwrap());
            let app = Router::new().route("/api/v1/messages/{id}", get(move || {
                let edited = edited.clone();
                async move { axum::Json(edited) }
            }));
            let listener = tokio::net::TcpListener::from_std(listener).unwrap();
            let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap(); });
            let event = realtime::Envelope {
                version: 1, event_id: Uuid::new_v4(), kind: "message.updated".into(), sequence: 1,
                occurred_at: "2026-10-10T12:01:00Z".into(),
                data: json!({"message_id":id,"content":"edited by peer","edited_at":"2026-10-10T12:01:00Z"}),
            };
            hub.remote_event(0, &event).await.unwrap();
            // Compact events now reconcile off the ordered realtime pump.
            tokio::time::timeout(Duration::from_secs(5), async {
                while hub.pending_work() { tokio::task::yield_now().await; }
            }).await.unwrap();
            assert_eq!(hub.remote_messages.lock().unwrap()[&id].content.as_deref(), Some("edited by peer"));
            hub.delete_message(0, id, Some(scope)).unwrap();
            hub.remote_event(0, &event).await.unwrap();
            assert!(!hub.remote_messages.lock().unwrap().contains_key(&id));
            server.abort();
        });
    }

    #[test]
    fn snapshot_restores_server_unread_and_presence_does_not_reload_history() {
        use axum::{routing::get, Router};
        let directory = tempfile::tempdir().unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let hub = fixture_hub(
            directory.path().into(),
            &format!("http://{address}/api/v1/"),
        );
        let runtime = hub.runtime.clone();
        runtime.block_on(async {
            let scope = Uuid::new_v4();
            let peer = Uuid::new_v4();
            let deleted_id = Uuid::new_v4();
            let receipt_id = Uuid::new_v4();
            let reached = Arc::new(tokio::sync::Notify::new());
            let resume = Arc::new(tokio::sync::Notify::new());
            let signal = reached.clone();
            let gate = resume.clone();
            let old_creation = fixture_message(scope, deleted_id, "historical deleted content");
            let mut tombstone = old_creation.clone();
            tombstone.content = None;
            tombstone.deleted_at = Some("2026-10-10T12:01:00Z".parse().unwrap());
            let conversations = json!({"items":[{"id":scope,"participants":[hub.current_user().unwrap(),{"id":peer,"username":"peer","display_name":"Peer","avatar_storage_id":null}],"last_activity_at":"2026-10-10T12:00:00Z"}]});
            let app = Router::new()
                .route("/api/v1/direct-conversations", get(move || {
                    let conversations = conversations.clone();
                    async move { axum::Json(conversations) }
                }))
                .route("/api/v1/media/direct-calls", axum::routing::get(||async{axum::Json(json!({"items":[]}))}))
                .route("/api/v1/friends", get(|| async { axum::Json(json!({"items":[]})) }))
                .route("/api/v1/friends/requests", get(|| async { axum::Json(json!({"items":[]})) }))
                .route("/api/v1/direct-conversations/{id}/messages", get(move || {
                    let tombstone = tombstone.clone();
                    async move { axum::Json(json!({"items":[tombstone]})) }
                }))
                .route("/api/v1/direct-conversations/{id}/receipts", get(move || async move {
                    axum::Json(json!({"user_id":peer,"read":null,"delivered":null}))
                }))
                .route("/api/v1/direct-conversations/{id}/read-state", get(move || {
                    let signal = signal.clone();
                    let gate = gate.clone();
                    async move {
                        signal.notify_one();
                        gate.notified().await;
                        axum::Json(json!({"unread_count":7,"last_read_message_id":null}))
                    }
                }));
            let listener = tokio::net::TcpListener::from_std(listener).unwrap();
            let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap(); });
            let during_snapshot = async {
                reached.notified().await;
                let event = realtime::Envelope {
                    version: 1, event_id: Uuid::new_v4(), kind: "conversation.updated".into(),
                    sequence: 0, occurred_at: "2026-10-10T12:01:00Z".into(),
                    data: json!({"user_id":peer,"conversation_id":scope,
                        "last_delivered_message_id":receipt_id,"created_at":"2026-10-10T12:00:00Z"}),
                };
                hub.remote_event(0, &event).await.unwrap();
                resume.notify_one();
            };
            tokio::time::timeout(std::time::Duration::from_secs(8), async {
                tokio::join!(hub.snapshot(0), during_snapshot).0.unwrap();
            }).await.unwrap();
            assert_eq!(hub.delivered.lock().unwrap().get(&scope).map(|p| p.1), Some(receipt_id));
            let mut adapter = ChatAdapter::new(hub.clone());
            for event in adapter.poll_events() { adapter.apply_event(event).unwrap(); }
            assert_eq!(adapter.contacts()[0].unread, 7);
            hub.upsert_message(0, old_creation).unwrap();
            assert!(!hub.remote_messages.lock().unwrap().contains_key(&deleted_id));
            assert!(!adapter.poll_events().iter().any(|event| matches!(event, ChatEvent::MessageUpsert(_))));
            let presence = realtime::Envelope {
                version: 1, event_id: Uuid::new_v4(), kind: "presence.changed".into(), sequence: 0,
                occurred_at: "2026-10-10T12:01:00Z".into(), data: json!({"user_id":peer,"status":"dnd"}),
            };
            hub.remote_event(0, &presence).await.unwrap();
            let events = adapter.poll_events();
            assert!(events.iter().any(|event| matches!(event, ChatEvent::PresenceChanged {contact_id, presence:Presence::Busy} if contact_id == &scope.to_string())));
            for event in events { adapter.apply_event(event).unwrap(); }
            assert_eq!(adapter.contacts()[0].presence, Presence::Busy);
            assert_eq!(adapter.contacts()[0].unread, 7);
            let mut away = presence.clone();
            away.data["status"] = json!("idle");
            hub.remote_event(0, &away).await.unwrap();
            for event in adapter.poll_events() { adapter.apply_event(event).unwrap(); }
            assert_eq!(adapter.contacts()[0].presence, Presence::Away);
            server.abort();
        });
    }

    #[test]
    fn stale_edit_response_cannot_replace_a_newer_realtime_revision() {
        let directory = tempfile::tempdir().unwrap();
        let hub = fixture_hub(directory.path().into(), "http://127.0.0.1:9/api/v1/");
        let id = Uuid::new_v4();
        let mut latest = fixture_message(Uuid::new_v4(), id, "latest edit");
        latest.updated_at = Some("2026-10-10T12:02:00Z".parse().unwrap());
        hub.upsert_message(0, latest.clone()).unwrap();
        let mut stale = latest;
        stale.content = Some("late HTTP response".into());
        stale.updated_at = Some("2026-10-10T12:01:00Z".parse().unwrap());
        hub.upsert_message(0, stale).unwrap();
        assert_eq!(
            hub.remote_messages.lock().unwrap()[&id].content.as_deref(),
            Some("latest edit")
        );
    }

    #[test]
    fn presence_selection_uses_valid_commands_and_resets_on_logout() {
        let directory = tempfile::tempdir().unwrap();
        let hub = fixture_hub(directory.path().into(), "http://127.0.0.1:9/api/v1/");
        let (commands, mut receiver) = tokio::sync::mpsc::channel(8);
        *hub.realtime_commands.lock().unwrap() = Some(commands);
        for (selection, expected) in [(0, "online"), (1, "idle"), (2, "dnd"), (3, "invisible")] {
            hub.update_presence(selection).unwrap();
            assert_eq!(receiver.try_recv().unwrap()["status"], expected);
            assert_eq!(*hub.desired_presence.lock().unwrap(), expected);
        }
        assert!(hub.update_presence(4).is_err());
        hub.clear_local();
        assert!(hub.update_presence(0).is_err());
        assert_eq!(*hub.desired_presence.lock().unwrap(), "online");
    }

    #[test]
    fn rejected_read_queue_keeps_the_unread_counter() {
        let directory = tempfile::tempdir().unwrap();
        let hub = fixture_hub(directory.path().into(), "http://127.0.0.1:9/api/v1/");
        let scope = Uuid::new_v4();
        let mut adapter = ChatAdapter::new(hub.clone());
        adapter.contacts.push(Contact {
            id: scope.to_string(),
            name: "Peer".into(),
            presence: Presence::Unknown,
            avatar: 0,
            avatar_path: None,
            unread: 1,
        });
        adapter.messages.push(
            hub.message(0, fixture_message(scope, Uuid::new_v4(), "unread"))
                .unwrap(),
        );
        let reserved = hub.commands.get().unwrap().reserve_interactive();
        adapter.mark_read(&scope.to_string());
        assert_eq!(adapter.contacts()[0].unread, 1);
        assert!(adapter
            .poll_events()
            .iter()
            .any(|event| matches!(event, ChatEvent::Failure(_))));
        drop(reserved);
    }

    #[test]
    fn logout_adapter_returns_after_local_signout_while_remote_refresh_is_blocked() {
        use axum::{
            routing::{get, post},
            Router,
        };
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let directory = tempfile::tempdir().unwrap();
        let vault = Arc::new(screenshare::network::vault::MemoryVault::default());
        let hub = Hub::with_vault(
            directory.path().into(),
            Endpoints::new(&format!("http://{address}/api/v1/"), true).unwrap(),
            Some(vault.clone()),
        )
        .unwrap();
        let entered = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        let request_entered = entered.clone();
        let request_release = release.clone();
        let app = Router::new()
            .route("/api/v1/auth/login", post(|| async {
                ([("set-cookie", "orbitchat_refresh=owned-refresh; Path=/api/v1/auth; Max-Age=3600")],
                 axum::Json(json!({"access_token":"owned-access", "expires_in":1,
                    "session":{"expires_at":"2099-01-01T00:00:00Z"}})))
            }))
            .route("/api/v1/users/me", get(|| async { axum::Json(models::User {
                id: Uuid::nil(), username: "owned".into(), display_name: "Owned".into(), ..Default::default()
            }) }))
            .route("/api/v1/auth/refresh", post(move || {
                let entered = request_entered.clone();
                let release = request_release.clone();
                async move {
                    entered.notify_one(); release.notified().await;
                    axum::Json(json!({"access_token":"owned-revocation", "expires_in":900, "session":{}}))
                }
            }))
            .route("/api/v1/auth/logout", post(|| async { axum::http::StatusCode::NO_CONTENT }));
        let server = hub.runtime.spawn(async move {
            axum::serve(tokio::net::TcpListener::from_std(listener).unwrap(), app)
                .await
                .unwrap();
        });
        let user = hub
            .runtime
            .block_on(hub.api.authenticate("owned", "owned-password", None))
            .unwrap();
        *hub.user.lock().unwrap() = Some(user);
        let old = hub.api.scoped(hub.api.epoch());
        let cancel = hub.runtime.block_on(old.cancel_token());
        let send = reserve_send(
            &mut hub.pending.lock().unwrap(),
            hub.api.epoch(),
            Uuid::new_v4(),
            "owned",
            None,
        )
        .unwrap();
        assert!(vault.read().unwrap().is_some());

        AuthAdapter(hub.clone()).logout().unwrap();
        assert!(hub.current_user().is_none());
        assert!(cancel.is_cancelled());
        assert!(send.cancel.is_cancelled());
        assert!(vault.read().unwrap().is_none());
        assert_eq!(
            hub.runtime.block_on(old.access_token()).unwrap_err().code,
            "cancelled"
        );
        hub.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(2), entered.notified())
                .await
                .unwrap();
            release.notify_one();
            tokio::time::timeout(Duration::from_secs(2), async {
                while hub.pending_work() {
                    tokio::task::yield_now().await;
                }
            })
            .await
            .unwrap();
        });
        server.abort();
    }

    #[test]
    fn auth_adapter_reports_unconfirmed_logout_after_clearing_the_ui_account() {
        let directory = tempfile::tempdir().unwrap();
        let hub = fixture_hub(directory.path().into(), "http://127.0.0.1:9/api/v1/");
        let adapter = AuthAdapter(hub.clone());
        adapter.logout().unwrap();
        assert!(hub.current_user().is_none());
        hub.runtime.block_on(async {
            tokio::time::timeout(std::time::Duration::from_secs(3), async {
                while hub.pending_work() {
                    tokio::task::yield_now().await;
                }
            })
            .await
            .unwrap();
        });
        assert!(adapter
            .poll_feedback()
            .unwrap()
            .contains("Signed out locally"));
        assert!(adapter.poll_feedback().is_none());
    }

    #[test]
    fn pending_send_is_one_operation_until_retry_or_explicit_discard() {
        let mut pending = HashMap::new();
        let conversation = Uuid::new_v4();
        let a = reserve_send(&mut pending, 1, conversation, "A", None).unwrap();
        assert!(reserve_send(&mut pending, 1, conversation, "A", None).is_err());
        assert!(reserve_send(&mut pending, 1, conversation, "B", None).is_err());
        pending.get_mut(&conversation).unwrap().inflight = false;
        assert!(reserve_send(&mut pending, 1, conversation, "B", None).is_err());
        let retry = reserve_send(&mut pending, 1, conversation, "A", None).unwrap();
        assert_eq!(retry.nonce, a.nonce);
        assert!(Arc::ptr_eq(&retry.upload, &a.upload));
        pending.remove(&conversation);
        let intentional = reserve_send(&mut pending, 1, conversation, "A", None).unwrap();
        assert_ne!(intentional.nonce, a.nonce);
        let other_account = reserve_send(&mut pending, 2, conversation, "A", None).unwrap();
        assert_ne!(other_account.nonce, intentional.nonce);
    }

    #[test]
    fn attachment_metadata_is_visible_without_network_or_cache_side_effects() {
        let directory = tempfile::tempdir().unwrap();
        let hub = fixture_hub(directory.path().into(), "http://127.0.0.1:9/api/v1/");
        let scope = Uuid::new_v4();
        let mut remote = fixture_message(scope, Uuid::new_v4(), "attachment remains visible");
        remote.attachments.push(models::Attachment {
            id: Uuid::new_v4(),
            upload_id: Uuid::new_v4(),
            filename: "visible.bin".into(),
            content_type: "application/octet-stream".into(),
            size: 500_000_000,
            scan_status: "clean".into(),
            voice: None,
        });
        let message = hub.message(0, remote).unwrap();
        let attachment = message.attachment.unwrap();
        assert_eq!(attachment.name, "visible.bin");
        assert_eq!(attachment.bytes, 500_000_000);
        assert!(attachment.path.as_os_str().is_empty());
        assert!(!directory.path().join("cache").exists());
        assert_eq!(hub.work.load(Ordering::Acquire), 0);
    }

    #[test]
    fn blocked_download_does_not_stall_commands_or_hide_metadata_on_failure() {
        use axum::{
            routing::{get, patch},
            Router,
        };
        let directory = tempfile::tempdir().unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let hub = fixture_hub(
            directory.path().into(),
            &format!("http://{address}/api/v1/"),
        );
        let runtime = hub.runtime.clone();
        runtime.block_on(async {
            let scope = Uuid::new_v4();
            let mut attachment = fixture_message(scope, Uuid::new_v4(), "visible while downloading");
            let upload = Uuid::new_v4();
            attachment.attachments.push(models::Attachment {id:Uuid::new_v4(),upload_id:upload,filename:"broken.bin".into(),content_type:"application/octet-stream".into(),size:4,scan_status:"clean".into(),voice:None});
            hub.upsert_message(0, attachment.clone()).unwrap();
            let ui = hub.identities.lock().unwrap().by_server[&attachment.id];
            let entered = Arc::new(tokio::sync::Notify::new());
            let release = Arc::new(tokio::sync::Notify::new());
            let profile_done = Arc::new(tokio::sync::Notify::new());
            let content_entered = entered.clone();
            let content_release = release.clone();
            let profile_observed = profile_done.clone();
            let user = hub.current_user().unwrap();
            let app = Router::new()
                .route("/api/v1/uploads/{id}", get(move || async move {axum::Json(json!({"id":upload,"state":"ready","filename":"broken.bin","detected_content_type":null,"actual_size":4,"checksum_sha256":"0000000000000000000000000000000000000000000000000000000000000000","voice":null}))}))
                .route("/api/v1/uploads/{id}/content", get(move || {let entered=content_entered.clone();let release=content_release.clone();async move {entered.notify_one();release.notified().await; "fail"}}))
                .route("/api/v1/users/me", patch(move || {let observed=profile_observed.clone();let user=user.clone();async move {observed.notify_one();axum::Json(user)}}));
            let listener = tokio::net::TcpListener::from_std(listener).unwrap();
            let server = tokio::spawn(async move {axum::serve(listener, app).await.unwrap();});
            hub.request_download(&scope.to_string(), ui).unwrap();
            tokio::time::timeout(std::time::Duration::from_secs(5), entered.notified()).await.unwrap();
            let text = fixture_message(scope, Uuid::new_v4(), "independent realtime text");
            hub.upsert_message(0, text).unwrap();
            hub.update_profile(json!({"bio":"fixture"})).unwrap();
            tokio::time::timeout(std::time::Duration::from_secs(5), profile_done.notified()).await.unwrap();
            assert!(hub.pending_work(), "The blocked download should still be active");
            assert!(hub.events.lock().unwrap().iter().any(|(_, event)| matches!(event, ChatEvent::MessageUpsert(message) if message.body == "independent realtime text")));
            release.notify_one();
            tokio::time::timeout(std::time::Duration::from_secs(5), async {while hub.pending_work() {tokio::task::yield_now().await;}}).await.unwrap();
            let mut adapter = ChatAdapter::new(hub.clone());
            let events = adapter.poll_events();
            assert!(events.iter().any(|event| matches!(event, ChatEvent::AttachmentFailed { .. })));
            assert!(!events.iter().any(|event| matches!(event, ChatEvent::AttachmentReady {..})));
            for event in events {adapter.apply_event(event).unwrap();}
            let messages = adapter.messages(&scope.to_string());
            let remaining = messages.iter().find(|message| message.id == ui).unwrap();
            assert_eq!(remaining.attachment.as_ref().unwrap().name, "broken.bin");
            assert!(remaining.attachment.as_ref().unwrap().path.as_os_str().is_empty());
            assert!(hub.files.lock().unwrap().is_empty());
            server.abort();
        });
    }

    #[test]
    fn cancelled_queued_start_sends_no_rpc_and_hangup_bypasses_blocked_worker() {
        use axum::{
            routing::{get, post},
            Router,
        };
        let directory = tempfile::tempdir().unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let hub = fixture_hub(
            directory.path().into(),
            &format!("http://{address}/api/v1/"),
        );
        let scope = Uuid::new_v4();
        let call_id = Uuid::new_v4();
        let entered = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        let ended = Arc::new(tokio::sync::Notify::new());
        let call_requests = Arc::new(AtomicUsize::new(0));
        let runtime = hub.runtime.clone();
        runtime.block_on(async {
            let user = hub.current_user().unwrap();
            let peer = models::User {id:Uuid::new_v4(),display_name:"Contact".into(),..Default::default()};
            let conversations = json!({"items":[{"id":scope,"participants":[user,peer],"last_activity_at":"2026-10-10T12:00:00Z"}]});
            let history_entered = entered.clone();
            let history_release = release.clone();
            let end_observed = ended.clone();
            let count = call_requests.clone();
            let app = Router::new()
                .route("/api/v1/direct-conversations", get(move || {let value=conversations.clone();async move {axum::Json(value)}}))
                .route("/api/v1/media/direct-calls", axum::routing::get(||async{axum::Json(json!({"items":[]}))}))
                .route("/api/v1/friends", get(|| async {axum::Json(json!({"items":[]}))}))
                .route("/api/v1/direct-conversations/{id}/read-state", get(|| async {axum::Json(json!({"unread_count":0,"last_read_message_id":null}))}))
                .route("/api/v1/friends/requests", get(|| async {axum::Json(json!({"items":[]}))}))
                .route("/api/v1/direct-conversations/{id}/messages", get(move || {let entered=history_entered.clone();let release=history_release.clone();async move {entered.notify_one();release.notified().await;axum::Json(json!({"items":[]}))}}))
                .route("/api/v1/media/direct-calls/{id}", post(move |axum::Json(body): axum::Json<Value>| {let observed=end_observed.clone();let count=count.clone();async move {count.fetch_add(1,Ordering::AcqRel);assert_eq!(body["action"],"end");observed.notify_one();axum::Json(json!({"conversation_id":scope,"call_id":call_id,"caller_id":Uuid::nil(),"state":"ended","expires_at":"2026-10-10T12:10:00Z"}))}}));
            let listener = tokio::net::TcpListener::from_std(listener).unwrap();
            let server = tokio::spawn(async move {axum::serve(listener,app).await.unwrap();});
            let error = hub.execute(0, Command::Call {conversation:scope,call_id,action:"start"}).await.unwrap_err();
            assert_eq!(error,"Call request was cancelled.");
            assert_eq!(call_requests.load(Ordering::Acquire),0);
            hub.queue(Command::Refresh).unwrap();
            tokio::time::timeout(std::time::Duration::from_secs(5),entered.notified()).await.unwrap();
            *hub.call.lock().unwrap() = Some(CallState {conversation:scope,id:call_id,state:"accepted".into(),started:Instant::now()});
            *hub.allowed_call.lock().unwrap() = Some(call_id);
            let mut adapter = ChatAdapter::new(hub.clone());
            adapter.end_call(&scope.to_string()).unwrap();
            tokio::time::timeout(std::time::Duration::from_secs(5),ended.notified()).await.unwrap();
            assert_eq!(call_requests.load(Ordering::Acquire),1);
            assert!(hub.pending_work(),"The history request must remain blocked");
            assert!(hub.allowed_call.lock().unwrap().is_none());
            release.notify_one();
            tokio::time::timeout(std::time::Duration::from_secs(5),async {while hub.pending_work() {tokio::task::yield_now().await;}}).await.unwrap();
            assert!(hub.call.lock().unwrap().is_none());
            assert!(hub.events.lock().unwrap().iter().any(|(_,event)| matches!(event,ChatEvent::CallEnded {conversation} if conversation == &scope.to_string())));
            server.abort();
        });
    }

    #[test]
    fn delayed_snapshot_replays_create_edit_delete_and_preserves_unread() {
        use axum::{routing::get, Router};
        let directory = tempfile::tempdir().unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let hub = fixture_hub(
            directory.path().into(),
            &format!("http://{address}/api/v1/"),
        );
        let scope = Uuid::new_v4();
        let edited = fixture_message(scope, Uuid::new_v4(), "old edit");
        let deleted = fixture_message(scope, Uuid::new_v4(), "deleted content");
        let created = fixture_message(scope, Uuid::new_v4(), "new create");
        let fresh = fixture_message(scope, Uuid::new_v4(), "fresh history body");
        hub.upsert_message(0, fixture_message(scope, fresh.id, "older cached body"))
            .unwrap();
        let entered = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        let runtime = hub.runtime.clone();
        runtime.block_on(async {
            let history = json!({"items":[edited.clone(), deleted.clone(), fresh.clone()]});
            let history_entered = entered.clone();
            let history_release = release.clone();
            let peer = models::User { id: Uuid::new_v4(), display_name: "Contact".into(), ..Default::default() };
            let conversations = json!({"items":[{"id":scope,"participants":[hub.current_user().unwrap(),peer],"last_activity_at":"2026-10-10T12:00:00Z"}]});
            let app = Router::new()
                .route("/api/v1/direct-conversations", get(move || { let value=conversations.clone(); async move {axum::Json(value)} }))
                .route("/api/v1/media/direct-calls", axum::routing::get(||async{axum::Json(json!({"items":[]}))}))
                .route("/api/v1/friends", get(|| async {axum::Json(json!({"items":[]}))}))
                .route("/api/v1/direct-conversations/{id}/read-state", get(|| async {axum::Json(json!({"unread_count":7,"last_read_message_id":null}))}))
                .route("/api/v1/friends/requests", get(|| async {axum::Json(json!({"items":[]}))}))
                .route("/api/v1/direct-conversations/{id}/messages", get(move || { let value=history.clone(); let entered=history_entered.clone(); let release=history_release.clone(); async move { entered.notify_one(); release.notified().await; axum::Json(value) } }));
            let listener = tokio::net::TcpListener::from_std(listener).unwrap();
            let server = tokio::spawn(async move {axum::serve(listener, app).await.unwrap();});
            let snapshot_hub = hub.clone();
            let snapshot = tokio::spawn(async move {snapshot_hub.snapshot(0).await});
            tokio::time::timeout(std::time::Duration::from_secs(5), entered.notified()).await.unwrap();
            let mut changed = edited.clone();
            changed.content = Some("new edit".into());
            hub.upsert_message(0, created.clone()).unwrap();
            hub.upsert_message(0, changed).unwrap();
            hub.delete_message(0, deleted.id, None).unwrap();
            release.notify_one();
            snapshot.await.unwrap().unwrap();
            let mut adapter = ChatAdapter::new(hub.clone());
            adapter.contacts.push(Contact { id:scope.to_string(), name:"Contact".into(), presence:Presence::Unknown, avatar:0, avatar_path: None, unread:7 });
            for event in adapter.poll_events() { adapter.apply_event(event).unwrap(); }
            let messages = adapter.messages(&scope.to_string());
            assert_eq!(messages.len(), 3);
            assert!(messages.iter().any(|m| m.body == "new create"));
            assert!(messages.iter().any(|m| m.body == "new edit"));
            assert!(messages.iter().any(|m| m.body == "fresh history body"));
            assert!(!messages.iter().any(|m| m.body == "deleted content" || m.body == "old edit"));
            assert_eq!(adapter.contacts[0].unread, 7);
            let remote = hub.remote_messages.lock().unwrap();
            assert_eq!(remote[&edited.id].content.as_deref(), Some("new edit"));
            assert_eq!(remote[&fresh.id].content.as_deref(), Some("fresh history body"));
            assert!(!remote.contains_key(&deleted.id));
            drop(remote);
            // A later stale snapshot is still unable to resurrect a tombstone.
            let stale = hub.message(0, deleted.clone()).unwrap();
            let mut old_history = vec![stale];
            let revisions = hub.revisions.lock().unwrap();
            revisions.reconcile(revisions.revision, &mut old_history, &hub.identities.lock().unwrap());
            assert!(old_history.is_empty());
            server.abort();
        });
    }
    #[test]
    fn uuid_mapping_is_stable_and_scope_checked() {
        let mut ids = Identities::default();
        let scope = Uuid::new_v4();
        let server = Uuid::new_v4();
        let id = ids.map(server, scope).unwrap();
        assert_eq!(id, ids.map(server, scope).unwrap());
        assert_eq!(server, ids.server(id, scope).unwrap());
        assert!(ids.server(id, Uuid::new_v4()).is_err());
    }
    #[test]
    fn different_servers_never_share_an_ui_identity() {
        let mut ids = Identities::default();
        let scope = Uuid::new_v4();
        assert_ne!(
            ids.map(Uuid::new_v4(), scope).unwrap(),
            ids.map(Uuid::new_v4(), scope).unwrap()
        );
    }
    #[test]
    fn disabling_remember_clears_protected_cookie_storage() {
        let inner = Arc::new(screenshare::network::vault::MemoryVault::default());
        let remember = Arc::new(AtomicBool::new(true));
        let vault = RememberVault {
            inner: inner.clone(),
            remember: remember.clone(),
        };
        vault.write("fixture cookie").unwrap();
        assert!(inner.read().unwrap().is_some());
        remember.store(false, Ordering::Release);
        vault.write("new fixture cookie").unwrap();
        assert!(inner.read().unwrap().is_none());
        assert!(vault.read().unwrap().is_none());
    }
}
