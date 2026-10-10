use crate::network::{
    api::{ApiClient, ApiError},
    models::*,
    realtime,
};
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;
#[path = "admin_verification.rs"]
mod admin_verification;
#[path = "administration.rs"]
mod administration;
#[path = "unread.rs"]
mod unread;
pub use admin_verification::verify_admin;
// This is the server's existing Unicode reaction palette, including the full
// two-codepoint heart. Composer emoji choices are deliberately independent.
pub const SUPPORTED_REACTIONS: [&str; 12] = [
    "✨", "🌿", "💫", "👍", "❤️", "🎉", "😺", "🚀", "👋", "🔥", "😂", "👎",
];
#[cfg(test)]
#[path = "friend_page_tests.rs"]
mod friend_page_tests;
#[cfg(test)]
#[path = "message013_tests.rs"]
mod message013_tests;

#[derive(Clone, Default)]
pub struct Workspace {
    pub epoch: u64,
    pub user: Option<User>,
    pub servers: Vec<Server>,
    pub conversations: Vec<Conversation>,
    pub friends: Vec<User>,
    pub channels: Vec<Channel>,
    pub members: Vec<User>,
    pub scope: Option<Scope>,
    pub server: Option<Uuid>,
    pub messages: Vec<Message>,
    pub history_focus: Option<Uuid>,
    pub profiles: HashMap<Uuid, User>,
    pub next_cursor: Option<String>,
    pub connection: String,
    pub busy: bool,
    pub error: String,
    pub session_warning: String,
    pub draft: String,
    pub reply: Option<Uuid>,
    pub uploads: Vec<Uuid>,
    pub calls: Vec<DirectCall>,
    pub typing: HashMap<Uuid, DateTime<Utc>>,
    pub unread: HashMap<Scope, u32>,
    pub mentions: HashMap<Scope, u32>,
    pub capabilities: Value,
    pub collapsed_categories: std::collections::HashSet<Uuid>,
    pub member_roles: HashMap<Uuid, Vec<Uuid>>,
    pub send_wait_seconds: u64,
}
#[derive(Clone, Default)]
pub struct Dialog {
    pub preserve_fields: bool,
    pub read_only: bool,
    pub next_cursor: Option<String>,
    pub title: String,
    pub kind: String,
    pub description: String,
    pub field_label: String,
    pub field: String,
    pub second_label: String,
    pub second: String,
    pub actions: Vec<String>,
    pub rows: Vec<Value>,
}
#[derive(Clone)]
pub enum Update {
    Workspace(Box<Workspace>),
    Dialog(Dialog),
    CloseDialog,
    ReactionUsed {
        user: Uuid,
        epoch: u64,
        emoji: String,
    },
    Sent {
        user: Uuid,
        epoch: u64,
        scope: Scope,
        content: String,
    },
    Error(String),
    Media {
        action: String,
        id: Uuid,
        kind: String,
    },
    MediaJoin {
        resource: Uuid,
        call: Uuid,
        epoch: u64,
    },
    Download {
        bytes: Vec<u8>,
        name: String,
    },
    ProfileImage {
        user: Uuid,
        bytes: Vec<u8>,
    },
    Notification {
        epoch: u64,
        message: Uuid,
        scope: Option<Scope>,
        server: Option<Uuid>,
        mention: bool,
    },
}
#[derive(Clone)]
pub enum Command {
    ReadVisible {
        scope: Scope,
        epoch: u64,
    },
    Scoped {
        user: Uuid,
        epoch: u64,
        scope: Scope,
        command: Box<Command>,
    },
    Restore,
    RetryProtectedStorage {
        user: Uuid,
        epoch: u64,
    },
    OpenCall {
        resource: Uuid,
        direct: bool,
        server: Option<Uuid>,
    },
    Login {
        username: String,
        password: String,
        display: Option<String>,
    },
    Logout(bool),
    SelectServer(Option<Uuid>),
    SelectScope(Scope),
    Send(String),
    Draft(String),
    Earlier,
    Refresh,
    Action(String),
    MessageAction {
        message: Uuid,
        action: String,
    },
    EditMessage {
        message: Uuid,
        content: String,
    },
    DialogAction {
        action: String,
        field: String,
        second: String,
    },
    DialogRow(Uuid),
    MessageSearch(String),
    CancelMessageSearch {
        close: bool,
    },
    CancelReply,
    Shutdown,
    AttachmentReady {
        upload: Uuid,
        scope: Scope,
        epoch: u64,
    },
    SessionCleared(u64),
    MediaJoinFailed {
        resource: Uuid,
        epoch: u64,
        call: Uuid,
    },
    RevealMessage {
        message: Uuid,
        epoch: u64,
    },
}
pub struct Application {
    pub api: Arc<ApiClient>,
    pub commands: mpsc::Sender<Command>,
    pub draft_changes: tokio::sync::watch::Sender<Option<Command>>,
    pub view_visible: Arc<std::sync::atomic::AtomicBool>,
    task: tokio::task::JoinHandle<()>,
}

#[derive(Clone, PartialEq, Eq)]
struct MessageSearchTag {
    generation: u64,
    user: Uuid,
    epoch: u64,
    scope: Scope,
    query: String,
}
struct MessageSearchReply {
    tag: MessageSearchTag,
    result: Result<Page<Value>, ApiError>,
}
struct MessageSearchJob {
    tag: MessageSearchTag,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for MessageSearchJob {
    fn drop(&mut self) {
        // Dropping a JoinHandle alone detaches its task. Search must also stop
        // when its actor is dropped before the normal shutdown path completes.
        self.task.abort();
    }
}

impl Application {
    pub fn start(api: Arc<ApiClient>, notify: impl Fn(Update) + Send + Sync + 'static) -> Self {
        Self::start_with_drafts(api, crate::drafts::DraftStore::default(), None, notify)
    }
    pub fn start_with_drafts(
        api: Arc<ApiClient>,
        drafts: crate::drafts::DraftStore,
        path: Option<std::path::PathBuf>,
        notify: impl Fn(Update) + Send + Sync + 'static,
    ) -> Self {
        let (commands, receiver) = mpsc::channel(64);
        let (draft_changes, draft_receiver) = tokio::sync::watch::channel(None);
        let notify = Arc::new(notify);
        let mut worker = Worker::new(api.clone(), notify);
        worker.drafts = drafts;
        worker.draft_path = path;
        let view_visible = worker.view_visible.clone();
        let task = tokio::spawn(worker.run(receiver, draft_receiver));
        Self {
            api,
            commands,
            draft_changes,
            view_visible,
            task,
        }
    }
    pub async fn shutdown(self) {
        let _ = self.commands.send(Command::Shutdown).await;
        let _ = self.task.await;
    }
}
struct Worker {
    api: Arc<ApiClient>,
    state: Workspace,
    notify: Arc<dyn Fn(Update) + Send + Sync>,
    drafts: crate::drafts::DraftStore,
    draft_path: Option<std::path::PathBuf>,
    draft_dirty: bool,
    pending: HashMap<Scope, (String, Uuid)>,
    dialog: Dialog,
    message_search_generation: u64,
    message_search: Option<MessageSearchJob>,
    message_search_sender: mpsc::Sender<MessageSearchReply>,
    message_search_receiver: mpsc::Receiver<MessageSearchReply>,
    selected_message: Option<Uuid>,
    selected_request: Option<(Uuid, bool)>,
    rtc_cancel: CancellationToken,
    ws_commands: Option<mpsc::Sender<Value>>,
    ws_task: Option<tokio::task::JoinHandle<()>>,
    joined_call: Option<Uuid>,
    call_intent: Option<Uuid>,
    replay_barrier: Option<u64>,
    notified_messages: std::collections::HashSet<Uuid>,
    notification_order: std::collections::VecDeque<Uuid>,
    last_typing: Option<(Scope, std::time::Instant)>,
    last_sent: HashMap<Scope, std::time::Instant>,
    send_cooldowns: HashMap<Scope, std::time::Instant>,
    timeout_refresh: Option<std::time::Instant>,
    view_visible: Arc<std::sync::atomic::AtomicBool>,
    last_read: HashMap<Scope, Uuid>,
}
impl Worker {
    fn reset_notifications(&mut self) {
        self.replay_barrier = None;
        self.notified_messages.clear();
        self.notification_order.clear();
    }
    fn new(api: Arc<ApiClient>, notify: Arc<dyn Fn(Update) + Send + Sync>) -> Self {
        let (message_search_sender, message_search_receiver) = mpsc::channel(1);
        Self {
            api,
            state: Workspace::default(),
            notify,
            drafts: Default::default(),
            draft_path: None,
            draft_dirty: false,
            pending: HashMap::new(),
            dialog: Dialog::default(),
            message_search_generation: 0,
            message_search: None,
            message_search_sender,
            message_search_receiver,
            selected_message: None,
            selected_request: None,
            rtc_cancel: CancellationToken::new(),
            ws_commands: None,
            ws_task: None,
            joined_call: None,
            call_intent: None,
            replay_barrier: None,
            notified_messages: Default::default(),
            notification_order: Default::default(),
            last_typing: None,
            last_sent: HashMap::new(),
            send_cooldowns: HashMap::new(),
            timeout_refresh: None,
            view_visible: Default::default(),
            last_read: Default::default(),
        }
    }
    fn publish(&self) {
        (self.notify)(Update::Workspace(Box::new(self.state.clone())))
    }
    fn error(&mut self, error: ApiError) {
        if error.code == "channel_slowmode"
            && let (Some(scope), Some(seconds)) = (self.state.scope, error.retry_after_seconds)
        {
            self.send_cooldowns.insert(
                scope,
                std::time::Instant::now() + std::time::Duration::from_secs(seconds),
            );
        }
        if error.code != "cancelled" {
            self.state.error = error.message;
            self.publish();
        }
    }
    fn dialog(&mut self, dialog: Dialog) {
        self.cancel_message_search(false);
        self.dialog = dialog.clone();
        (self.notify)(Update::Dialog(dialog))
    }
    fn command_blocks_ui(&self, command: &Command) -> bool {
        match command {
            Command::Scoped { command, .. } => self.command_blocks_ui(command),
            Command::Draft(_)
            | Command::CancelReply
            | Command::AttachmentReady { .. }
            | Command::MessageSearch(_)
            | Command::CancelMessageSearch { .. } => false,
            Command::DialogAction { action, .. }
                if self.dialog.kind == "search"
                    && matches!(action.as_str(), "Search" | "More results") =>
            {
                false
            }
            _ => true,
        }
    }
    async fn run(
        mut self,
        mut commands: mpsc::Receiver<Command>,
        mut drafts: tokio::sync::watch::Receiver<Option<Command>>,
    ) {
        let (events, mut receiver) = mpsc::channel(128);
        let mut expiry = tokio::time::interval(std::time::Duration::from_secs(1));
        expiry.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                biased;
                changed=drafts.changed()=>{
                    if changed.is_err(){break;}
                    let command=drafts.borrow_and_update().clone();
                    if let Some(command)=command{if let Err(e)=self.command(command,events.clone()).await{self.error(e);}self.sync_session();self.publish();}
                },
                command=commands.recv()=>{let Some(command)=command else{break};if matches!(command,Command::Shutdown){break}
                    let block_ui=self.command_blocks_ui(&command);
                    self.state.busy=block_ui;if block_ui{self.publish();}let result=self.command(command,events.clone()).await;self.state.busy=false;
                    if let Err(error)=result{self.error(error)}self.sync_session();self.refresh_restrictions();self.publish();
                },
                event=receiver.recv()=>{if let Some(event)=event{self.event(event).await;self.sync_session();self.refresh_restrictions();self.publish()}},
                reply=self.message_search_receiver.recv()=>{if let Some(reply)=reply{self.complete_message_search(reply);self.sync_session();self.publish()}},
                _=expiry.tick(),if !self.state.typing.is_empty()||self.last_typing.is_some()||self.draft_dirty||!self.send_cooldowns.is_empty()||self.timeout_refresh.is_some()=>{
                    self.flush_drafts().await;
                    if self.timeout_refresh.is_some_and(|t|std::time::Instant::now()>=t){self.timeout_refresh=None;if let Err(e)=self.bootstrap().await{self.error(e);}}
                    self.refresh_restrictions();
                    self.state.typing.retain(|_,time|Utc::now().signed_duration_since(*time).num_seconds()<8);
                    if self.last_typing.is_some_and(|(_,time)|time.elapsed()>std::time::Duration::from_secs(8)){self.stop_typing();}
                    self.publish();
                },
            }
        }
        self.cancel_message_search(true);
        self.flush_drafts().await;
        self.rtc_cancel.cancel();
        if let Some(task) = self.ws_task.take() {
            let _ = task.await;
        }
    }
    fn sync_session(&mut self) {
        if self
            .message_search
            .as_ref()
            .is_some_and(|job| !self.message_search_current(&job.tag))
        {
            self.cancel_message_search(true);
        }
        if self.state.user.is_some() && self.state.epoch != self.api.epoch() {
            self.reset_notifications();
            self.rtc_cancel.cancel();
            self.state = Workspace {
                epoch: self.api.epoch(),
                error: "Session ended. Sign in again.".into(),
                ..Default::default()
            };
            self.pending.clear();
            self.joined_call = None;
            self.call_intent = None;
            self.selected_request = None;
            self.last_typing = None;
        }
    }
    async fn command(
        &mut self,
        command: Command,
        events: mpsc::Sender<realtime::Event>,
    ) -> Result<(), ApiError> {
        let command = if let Command::Scoped {
            user,
            epoch,
            scope,
            command,
        } = command
        {
            if self.api.epoch() != epoch
                || self.state.epoch != epoch
                || self.state.user.as_ref().map(|u| u.id) != Some(user)
                || self.state.scope != Some(scope)
            {
                return Ok(());
            }
            *command
        } else {
            command
        };
        // Background reads, typing and replay must not dismiss a failed action.
        // A completed explicit action clears its obsolete global error.
        let clear_error_on_success = matches!(
            &command,
            Command::Login { .. }
                | Command::SelectServer(_)
                | Command::SelectScope(_)
                | Command::OpenCall { .. }
                | Command::RetryProtectedStorage { .. }
                | Command::Send(_)
                | Command::Earlier
                | Command::Refresh
                | Command::Action(_)
                | Command::MessageAction { .. }
                | Command::EditMessage { .. }
                | Command::DialogAction { .. }
                | Command::DialogRow(_)
                | Command::RevealMessage { .. }
        );
        match command {
            Command::OpenCall {
                resource,
                direct,
                server,
            } => {
                self.cancel_message_search(true);
                if direct {
                    if self.state.calls.iter().any(|call| {
                        call.conversation_id == resource
                            && matches!(call.state.as_str(), "accepted" | "ringing")
                    }) {
                        self.select_scope(Scope::Conversation(resource)).await?;
                    }
                } else if let Some(server) = server {
                    self.save_draft();
                    self.stop_typing();
                    let channels: Page<Channel> =
                        self.api.get(&format!("servers/{server}/channels")).await?;
                    if !channels
                        .items
                        .iter()
                        .any(|channel| channel.id == resource && channel.kind == "voice")
                    {
                        return Err(ApiError::local(
                            "call_channel_missing",
                            "This voice channel is no longer available.",
                        ));
                    }
                    self.state.server = Some(server);
                    self.state.channels = channels.items;
                    self.state.scope = Some(Scope::Channel(resource));
                    self.state.history_focus = None;
                    self.state.next_cursor = None;
                    self.state.messages.clear();
                    self.state.draft.clear();
                    self.state.reply = None;
                    self.state.uploads.clear();
                    self.state.typing.clear();
                    self.state.members.clear();
                    self.state.member_roles.clear();
                    self.state.capabilities = Value::Null;
                }
            }
            Command::RetryProtectedStorage { user, epoch } => {
                if self.api.epoch() != epoch || self.state.user.as_ref().map(|u| u.id) != Some(user)
                {
                    return Ok(());
                }
                let result = self.api.retry_protected_storage().await;
                self.state.session_warning = self
                    .api
                    .persistence_error
                    .lock()
                    .await
                    .clone()
                    .unwrap_or_default();
                result?;
            }
            Command::ReadVisible { scope, epoch } => {
                if self.api.epoch() == epoch
                    && self.state.epoch == epoch
                    && self.state.scope == Some(scope)
                {
                    self.mark_visible_read().await?;
                }
            }
            Command::Scoped { .. } => {}
            Command::Restore => {
                if let Some(user) = self.api.restore().await? {
                    self.session(user, events).await?
                }
            }
            Command::Login {
                username,
                password,
                display,
            } => {
                let user = self
                    .api
                    .authenticate(&username, &password, display.as_deref())
                    .await?;
                self.session(user, events).await?
            }
            Command::Logout(all) => {
                self.cancel_message_search(true);
                self.flush_drafts().await;
                self.reset_notifications();
                self.rtc_cancel.cancel();
                let result = self.api.logout(all).await;
                self.state = Workspace::default();
                self.pending.clear();
                self.joined_call = None;
                self.call_intent = None;
                self.selected_request = None;
                (self.notify)(Update::CloseDialog);
                result?
            }
            Command::SessionCleared(epoch) => {
                if epoch != self.api.epoch() {
                    return Ok(());
                }
                self.cancel_message_search(true);
                self.flush_drafts().await;
                self.reset_notifications();
                self.rtc_cancel.cancel();
                self.state = Workspace::default();
                self.pending.clear();
                self.joined_call = None;
                self.call_intent = None;
                self.selected_request = None;
                self.last_typing = None;
                (self.notify)(Update::CloseDialog);
            }
            Command::MediaJoinFailed {
                resource,
                epoch,
                call,
            } => {
                if epoch == self.api.epoch()
                    && epoch == self.state.epoch
                    && self.joined_call == Some(call)
                    && self
                        .state
                        .calls
                        .iter()
                        .any(|record| record.conversation_id == resource && record.call_id == call)
                {
                    // Keep the server's accepted call. Only explicit retry may
                    // restore intent; replay cannot restart capture after failure.
                    self.joined_call = None;
                    self.call_intent = None;
                }
            }
            Command::RevealMessage { message, epoch } => {
                if self.state.user.is_some()
                    && self.state.epoch == epoch
                    && self.api.epoch() == epoch
                {
                    self.reveal_message(message).await?;
                }
            }
            Command::SelectServer(server) => {
                self.dialog = Dialog::default();
                self.cancel_message_search(true);
                self.state.history_focus = None;
                self.state.next_cursor = None;
                self.save_draft();
                self.state.server = server;
                self.state.scope = None;
                self.state.messages.clear();
                self.state.channels.clear();
                self.state.capabilities = Value::Null;
                self.state.member_roles.clear();
                self.state.members.clear();
                self.state.typing.clear();
                self.state.reply = None;
                self.state.uploads.clear();
                if let Some(id) = server {
                    let path = format!("servers/{id}");
                    let channels_path = format!("{path}/channels");
                    let members_path = format!("{path}/members");
                    let capabilities_path = format!("{path}/capabilities");
                    let (channels, members, capabilities) = tokio::try_join!(
                        self.api.get::<Page<Channel>>(&channels_path),
                        self.api.get::<Page<Value>>(&members_path),
                        self.api.get::<Value>(&capabilities_path)
                    )?;
                    self.state.capabilities = capabilities;
                    self.timeout_deadline();
                    self.state.channels = channels.items;
                    self.state.channels.sort_by_key(|c| c.position);
                    self.member_snapshot(members.items);
                    self.timeout_deadline();
                }
                self.refresh_unread().await?;
            }
            Command::SelectScope(scope) => {
                self.dialog = Dialog::default();
                self.select_scope(scope).await?;
            }
            Command::Send(content) => {
                let Some(scope) = self.state.scope else {
                    return Ok(());
                };
                if content.trim().is_empty() && self.state.uploads.is_empty() {
                    return Ok(());
                }
                let nonce = self
                    .pending
                    .entry(scope)
                    .and_modify(|(previous, nonce)| {
                        let fingerprint =
                            json!([content, self.state.reply, self.state.uploads]).to_string();
                        if previous != &fingerprint {
                            *previous = fingerprint;
                            *nonce = Uuid::new_v4();
                        }
                    })
                    .or_insert_with(|| {
                        (
                            json!([content, self.state.reply, self.state.uploads]).to_string(),
                            Uuid::new_v4(),
                        )
                    })
                    .1;
                let message = self
                    .api
                    .send_message(
                        scope,
                        &content,
                        nonce,
                        self.state.reply,
                        &self.state.uploads,
                    )
                    .await?;
                self.merge(message).await?;
                self.pending.remove(&scope);
                self.last_sent.insert(scope, std::time::Instant::now());
                if let Some(channel) = self
                    .state
                    .channels
                    .iter()
                    .find(|c| c.id == scope.id() && c.slowmode_seconds > 0)
                    && !self.state.capabilities["manage_messages_channel_ids"]
                        .as_array()
                        .is_some_and(|ids| {
                            ids.iter()
                                .any(|id| id.as_str() == Some(scope.id().to_string().as_str()))
                        })
                {
                    self.send_cooldowns.insert(
                        scope,
                        std::time::Instant::now()
                            + std::time::Duration::from_secs(channel.slowmode_seconds),
                    );
                }

                self.state.draft.clear();
                self.state.reply = None;
                self.state.uploads.clear();
                self.save_draft();
                self.stop_typing();
                if let Some(user) = self.state.user.as_ref() {
                    (self.notify)(Update::Sent {
                        user: user.id,
                        epoch: self.state.epoch,
                        scope,
                        content,
                    });
                }
            }
            Command::Draft(value) => {
                self.state.draft = value.chars().take(4000).collect();
                self.save_draft();
                if let (Some(scope), Some(sender)) = (self.state.scope, &self.ws_commands) {
                    if !self.state.draft.is_empty()
                        && self.last_typing.is_some_and(|(previous, time)| {
                            previous == scope && time.elapsed() < std::time::Duration::from_secs(4)
                        })
                    {
                        return Ok(());
                    }
                    let mut value = scope.target();
                    value["op"] = if self.state.draft.is_empty() {
                        "typing.stop"
                    } else {
                        "typing.start"
                    }
                    .into();
                    let _ = sender.try_send(value);
                    self.last_typing =
                        (!self.state.draft.is_empty()).then(|| (scope, std::time::Instant::now()));
                }
            }
            Command::Earlier => self.messages(true).await?,
            Command::Refresh => {
                self.bootstrap().await?;
                if self.state.scope.is_some() {
                    self.messages(false).await?
                }
            }
            Command::Action(action) => self.action(&action).await?,
            Command::MessageAction { message, action } => {
                self.message_action(message, &action).await?
            }
            Command::EditMessage { message, content } => {
                self.edit_message(message, &content).await?
            }
            Command::DialogAction {
                action,
                field,
                second,
            } => self.dialog_action(&action, &field, &second).await?,
            Command::DialogRow(id) => self.dialog_row(id).await?,
            Command::MessageSearch(query) => {
                if self.dialog.kind == "search" {
                    self.search_messages(&query, false)?;
                }
            }
            Command::CancelMessageSearch { close } => self.cancel_message_search(close),
            Command::CancelReply => self.state.reply = None,
            Command::Shutdown => {}
            Command::AttachmentReady {
                upload,
                scope,
                epoch,
            } => {
                if self.state.epoch != epoch || self.api.epoch() != epoch {
                    return Ok(());
                }
                let Some(user) = self.state.user.as_ref().map(|user| user.id) else {
                    return Ok(());
                };
                if self.state.scope == Some(scope) {
                    if !self.state.uploads.contains(&upload) {
                        if self.state.uploads.len() >= 10 {
                            return Err(ApiError::local(
                                "attachments",
                                "This draft already has 10 attachments. Send or remove attachments before uploading more.",
                            ));
                        }
                        self.state.uploads.push(upload);
                        self.save_draft();
                    }
                } else {
                    let mut uploads = self.drafts.uploads(user, scope);
                    if !uploads.contains(&upload) {
                        if uploads.len() >= 10 {
                            return Err(ApiError::local(
                                "attachments",
                                "The original draft already has 10 attachments. Open that conversation to review them.",
                            ));
                        }
                        uploads.push(upload);
                        let text = self.drafts.get(user, scope);
                        self.drafts.set_with_uploads(user, scope, &text, &uploads);
                        self.draft_dirty = self.draft_path.is_some();
                    }
                }
            }
        }
        if clear_error_on_success {
            self.state.error.clear();
        }
        Ok(())
    }
    async fn session(
        &mut self,
        user: User,
        events: mpsc::Sender<realtime::Event>,
    ) -> Result<(), ApiError> {
        self.cancel_message_search(true);
        self.rtc_cancel.cancel();
        if let Some(task) = self.ws_task.take() {
            task.abort();
        }
        self.state = Workspace {
            epoch: self.api.epoch(),
            user: Some(user.clone()),
            ..Workspace::default()
        };
        self.pending.clear();
        self.last_read.clear();
        self.last_sent.clear();
        self.send_cooldowns.clear();
        self.timeout_refresh = None;
        self.selected_message = None;
        self.selected_request = None;
        self.dialog = Dialog::default();
        (self.notify)(Update::CloseDialog);
        self.state.profiles.insert(user.id, user);
        self.joined_call = None;
        self.call_intent = None;
        self.replay_barrier = None;
        self.notified_messages.clear();
        self.notification_order.clear();
        self.state.session_warning = self
            .api
            .persistence_error
            .lock()
            .await
            .clone()
            .unwrap_or_default();
        self.bootstrap().await?;
        let (tx, rx) = mpsc::channel(64);
        self.ws_commands = Some(tx);
        self.rtc_cancel = CancellationToken::new();
        self.ws_task = Some(tokio::spawn(realtime::run(
            self.api.clone(),
            self.rtc_cancel.clone(),
            events,
            rx,
        )));
        Ok(())
    }
    async fn bootstrap(&mut self) -> Result<(), ApiError> {
        let (servers, conversations, friends, calls) = tokio::try_join!(
            self.api.get::<Page<Server>>("servers"),
            self.api.get::<Page<Conversation>>("direct-conversations"),
            self.api.get::<Page<Value>>("friends"),
            self.api.get::<Page<DirectCall>>("media/direct-calls")
        )?;
        self.state.servers = servers.items;
        self.state.conversations = conversations.items;
        self.state.friends = friends
            .items
            .into_iter()
            .filter_map(|item| serde_json::from_value(item["user"].clone()).ok())
            .collect();
        self.state.calls = calls.items;
        if self
            .state
            .server
            .is_some_and(|id| !self.state.servers.iter().any(|s| s.id == id))
        {
            self.cancel_message_search(true);
            self.save_draft();
            self.state.server = None;
            self.state.scope = None;
            self.state.draft.clear();
            self.state.uploads.clear();
            self.state.channels.clear();
            self.state.messages.clear();
            self.state.members.clear();
            self.state.capabilities = Value::Null;
            (self.notify)(Update::Media {
                action: "leave-call".into(),
                id: Uuid::nil(),
                kind: String::new(),
            });
            (self.notify)(Update::CloseDialog);
        }
        if let Some(server) = self.state.server {
            let channels: Page<Channel> =
                self.api.get(&format!("servers/{server}/channels")).await?;
            self.state.channels = channels.items;
            self.state.channels.sort_by_key(|channel| channel.position);
            self.state.capabilities = self
                .api
                .get(&format!("servers/{server}/capabilities"))
                .await?;
            let members: Page<Value> = self.api.get(&format!("servers/{server}/members")).await?;
            self.member_snapshot(members.items);
            self.timeout_deadline();
        }
        for user in self.state.friends.iter().chain(
            self.state
                .conversations
                .iter()
                .flat_map(|c| &c.participants),
        ) {
            self.state.profiles.insert(user.id, user.clone());
        }
        self.refresh_restrictions();
        self.refresh_unread().await?;
        Ok(())
    }
    fn member_snapshot(&mut self, rows: Vec<Value>) {
        self.state.member_roles.clear();
        self.state.members.clear();
        for row in rows {
            if let Ok(user) = serde_json::from_value::<User>(row["user"].clone()) {
                self.state.member_roles.insert(
                    user.id,
                    serde_json::from_value(row["role_ids"].clone()).unwrap_or_default(),
                );
                self.state.profiles.insert(user.id, user.clone());
                self.state.members.push(user);
            }
        }
    }
    fn refresh_restrictions(&mut self) {
        let now = std::time::Instant::now();
        self.send_cooldowns.retain(|scope, deadline| {
            *deadline > now
                && self.state.channels.iter().any(|c| {
                    Some(c.id) == self.state.scope.map(|s| s.id())
                        && c.id == scope.id()
                        && c.slowmode_seconds > 0
                })
        });
        self.state.send_wait_seconds = self
            .state
            .scope
            .and_then(|s| self.send_cooldowns.get(&s))
            .map(|t| t.saturating_duration_since(now).as_secs() + 1)
            .unwrap_or(0);
    }
    fn timeout_deadline(&mut self) {
        self.timeout_refresh = self.state.capabilities["timeout_until"]
            .as_str()
            .and_then(|s| s.parse::<DateTime<Utc>>().ok())
            .zip(
                self.state.capabilities["server_time"]
                    .as_str()
                    .and_then(|s| s.parse::<DateTime<Utc>>().ok()),
            )
            .and_then(|(until, server)| until.signed_duration_since(server).to_std().ok())
            .map(|d| std::time::Instant::now() + d);
    }
    fn save_draft(&mut self) {
        if let (Some(user), Some(scope)) = (&self.state.user, self.state.scope) {
            self.drafts
                .set_with_uploads(user.id, scope, &self.state.draft, &self.state.uploads);
            self.draft_dirty = self.draft_path.is_some();
        }
    }
    async fn flush_drafts(&mut self) {
        if !self.draft_dirty {
            return;
        }
        let Some(path) = self.draft_path.clone() else {
            return;
        };
        let mut store = self.drafts.clone();
        match tokio::task::spawn_blocking(move || store.save(&path).map(|()| store)).await {
            Ok(Ok(store)) => {
                self.drafts = store;
                self.draft_dirty = false;
            }
            _ => self.state.error =
                "Draft could not be saved. Keep this window open and check the profile directory."
                    .into(),
        }
    }
    fn stop_typing(&mut self) {
        if let Some((scope, _)) = self.last_typing.take()
            && let Some(sender) = &self.ws_commands
        {
            let mut value = scope.target();
            value["op"] = "typing.stop".into();
            let _ = sender.try_send(value);
        }
    }
    async fn select_scope(&mut self, scope: Scope) -> Result<(), ApiError> {
        if self
            .state
            .channels
            .iter()
            .any(|channel| channel.id == scope.id() && channel.kind == "category")
        {
            return Ok(());
        }
        self.cancel_message_search(true);
        self.stop_typing();
        self.save_draft();
        if matches!(scope, Scope::Conversation(_)) {
            self.state.server = None;
            self.state.capabilities = Value::Null;
            self.state.channels.clear();
            self.state.members.clear();
            self.state.member_roles.clear();
            self.timeout_refresh = None;
        }
        self.state.scope = Some(scope);
        self.state.messages.clear();
        self.state.next_cursor = None;
        self.state.history_focus = None;
        self.state.reply = None;
        self.state.uploads = self
            .state
            .user
            .as_ref()
            .map(|user| self.drafts.uploads(user.id, scope))
            .unwrap_or_default();
        self.state.typing.clear();
        self.state.draft = self
            .state
            .user
            .as_ref()
            .map(|user| self.drafts.get(user.id, scope))
            .unwrap_or_default();
        self.messages(false).await
    }
    async fn messages(&mut self, earlier: bool) -> Result<(), ApiError> {
        let Some(scope) = self.state.scope else {
            return Ok(());
        };
        let mut path = format!("{}/messages?limit=50", scope.path());
        if earlier {
            let Some(cursor) = &self.state.next_cursor else {
                return Ok(());
            };
            path.push_str("&cursor=");
            path.push_str(
                &percent_encoding::utf8_percent_encode(cursor, percent_encoding::NON_ALPHANUMERIC)
                    .to_string(),
            );
        }
        let page: Page<Message> = self.api.get(&path).await?;
        self.state.next_cursor = page.next_cursor;
        if !earlier {
            self.state.messages.clear();
        }
        for message in page.items {
            self.merge(message).await?
        }
        self.mark_visible_read().await
    }
    async fn merge(&mut self, message: Message) -> Result<(), ApiError> {
        if let Some(id) = message.author_id
            && !self.state.profiles.contains_key(&id)
        {
            if self.state.profiles.len() >= 512 {
                self.state
                    .profiles
                    .retain(|id, _| self.state.user.as_ref().is_some_and(|user| &user.id == id));
            }
            if let Ok(user) = self.api.get::<User>(&format!("users/{id}")).await {
                self.state.profiles.insert(id, user);
            }
        }
        if let Some(row) = self
            .state
            .messages
            .iter_mut()
            .find(|row| row.id == message.id)
        {
            if message.reactions_revision < row.reactions_revision {
                return Ok(());
            }
            *row = message
        } else {
            self.state.messages.push(message)
        }
        self.state.messages.sort_by_key(|m| (m.created_at, m.id));
        while self.state.messages.len() > 512 {
            // Keep the explicitly revealed message while live traffic advances
            // the bounded history. Returning to latest clears the focus.
            let index = usize::from(
                self.state
                    .messages
                    .first()
                    .is_some_and(|row| Some(row.id) == self.state.history_focus),
            );
            self.state.messages.remove(index);
        }
        Ok(())
    }
    async fn event(&mut self, event: realtime::Event) {
        if event.epoch() != self.state.epoch || event.epoch() != self.api.epoch() {
            return;
        }
        match event {
            realtime::Event::State(_, value) => self.state.connection = value,
            realtime::Event::Resync(_) => {
                if let Err(error) = self.bootstrap().await {
                    self.error(error)
                } else if let Err(error) = self.administration_refresh().await {
                    self.error(error)
                }
                if let Err(error) = self.messages(false).await {
                    self.error(error)
                }
            }
            realtime::Event::Envelope(_, event) => {
                if self.state.epoch != self.api.epoch() {
                    return;
                }
                if event.kind == "connection.ready" {
                    self.replay_barrier = event.data["current_sequence"].as_u64();
                }
                if event.kind.starts_with("message.") || event.kind.starts_with("reaction.") {
                    let id = event
                        .data
                        .get("id")
                        .or_else(|| event.data.get("message_id"))
                        .or_else(|| event.data.get("message").and_then(|m| m.get("id")))
                        .and_then(Value::as_str)
                        .and_then(|s| s.parse::<Uuid>().ok());
                    if let Some(id) = id {
                        let canonical = event.data.get("message").and_then(|value| {
                            serde_json::from_value::<Message>(value.clone()).ok()
                        });
                        let result = if let Some(message) = canonical {
                            Ok(message)
                        } else {
                            self.api.get::<Message>(&format!("messages/{id}")).await
                        };
                        match result {
                            Ok(message) => {
                                if event.kind == "message.created"
                                    && message.author_id
                                        != self.state.user.as_ref().map(|user| user.id)
                                    && self
                                        .replay_barrier
                                        .is_some_and(|barrier| event.sequence > barrier)
                                    && self.notified_messages.insert(message.id)
                                {
                                    self.notification_order.push_back(message.id);
                                    if self.notification_order.len() > 4096
                                        && let Some(old) = self.notification_order.pop_front()
                                    {
                                        self.notified_messages.remove(&old);
                                    }
                                    let server = if let Some(id) = message.channel_id {
                                        if let Some(channel) =
                                            self.state.channels.iter().find(|c| c.id == id)
                                        {
                                            Some(channel.server_id)
                                        } else {
                                            // The active navigation may belong to another community.
                                            // Resolve the authorized parent before applying its mute policy.
                                            match self
                                                .api
                                                .get::<Channel>(&format!("channels/{id}"))
                                                .await
                                            {
                                                Ok(channel) => Some(channel.server_id),
                                                Err(_) => return,
                                            }
                                        }
                                    } else {
                                        None
                                    };
                                    (self.notify)(Update::Notification {
                                        epoch: self.state.epoch,
                                        message: message.id,
                                        scope: message.channel_id.map(Scope::Channel).or_else(
                                            || {
                                                message
                                                    .direct_conversation_id
                                                    .map(Scope::Conversation)
                                            },
                                        ),
                                        server,
                                        mention: self.state.user.as_ref().is_some_and(|u| {
                                            crate::notification_policy::direct_mention(
                                                message.content.as_deref().unwrap_or_default(),
                                                &u.username,
                                            )
                                        }),
                                    });
                                }
                                let current = self.state.scope.is_some_and(|scope| {
                                    message.channel_id == Some(scope.id())
                                        || message.direct_conversation_id == Some(scope.id())
                                });
                                let scope = message.channel_id.map(Scope::Channel).or_else(|| {
                                    message.direct_conversation_id.map(Scope::Conversation)
                                });
                                if current {
                                    if let Err(e) = self.merge(message).await {
                                        self.error(e);
                                    }
                                    if let Err(e) = self.mark_visible_read().await {
                                        self.error(e);
                                    }
                                }
                                if let Some(scope) = scope
                                    && let Err(e) = self.refresh_scope_unread(scope).await
                                {
                                    self.error(e);
                                }
                            }
                            Err(error) => self.error(error),
                        }
                    }
                } else if event.kind == "read_state.updated" {
                    if let Err(e) = self.refresh_unread().await {
                        self.error(e);
                    }
                } else if event.kind.starts_with("typing.") {
                    let current = self.state.scope.is_some_and(|scope| {
                        event
                            .data
                            .get(if matches!(scope, Scope::Channel(_)) {
                                "channel_id"
                            } else {
                                "conversation_id"
                            })
                            .and_then(Value::as_str)
                            == Some(scope.id().to_string().as_str())
                    });
                    if current
                        && let Some(id) = event
                            .data
                            .get("user_id")
                            .and_then(Value::as_str)
                            .and_then(|s| s.parse().ok())
                    {
                        if event.kind == "typing.stopped" {
                            self.state.typing.remove(&id);
                        } else {
                            self.state.typing.insert(id, Utc::now());
                        }
                    }
                } else if event.kind == "call.state_changed" {
                    if let Some(value) = event.data.get("call")
                        && let Ok(call) = serde_json::from_value::<DirectCall>(value.clone())
                    {
                        self.state
                            .calls
                            .retain(|row| row.conversation_id != call.conversation_id);
                        if call.state == "accepted"
                            && self.call_intent == Some(call.call_id)
                            && self.joined_call != Some(call.call_id)
                        {
                            self.joined_call = Some(call.call_id);
                            (self.notify)(Update::MediaJoin {
                                resource: call.conversation_id,
                                call: call.call_id,
                                epoch: self.state.epoch,
                            });
                        } else if ["declined", "ended"].contains(&call.state.as_str())
                            && (self.joined_call == Some(call.call_id)
                                || self.call_intent == Some(call.call_id))
                        {
                            self.joined_call = None;
                            self.call_intent = None;
                            (self.notify)(Update::Media {
                                action: "leave-call".into(),
                                id: call.conversation_id,
                                kind: "direct_call".into(),
                            });
                        }
                        self.state.calls.push(call);
                    }
                } else if !event.kind.starts_with("connection.")
                    && event.kind != "presence.changed"
                    && event.kind != "read_state.updated"
                {
                    if let Err(error) = self.bootstrap().await {
                        self.error(error);
                    } else if let Err(error) = self.administration_refresh().await {
                        self.error(error);
                    } else if self.dialog.kind == "requests"
                        && event.kind.starts_with("friend.")
                        && let Err(error) = self.refresh_requests(true).await
                    {
                        self.error(error);
                    }
                }
            }
        }
    }
    async fn action(&mut self, action: &str) -> Result<(), ApiError> {
        if self.administration_action(action).await? {
            return Ok(());
        }
        match action {
            "latest-messages" => {
                self.state.history_focus = None;
                self.messages(false).await?;
            }
            "friends" => {
                self.dialog = Dialog::default();
                (self.notify)(Update::CloseDialog);
                self.cancel_message_search(true);
                self.save_draft();
                self.stop_typing();
                self.state.server = None;
                self.state.scope = None;
                self.state.history_focus = None;
                self.state.next_cursor = None;
                self.state.messages.clear();
                self.state.channels.clear();
                self.state.members.clear();
                self.state.member_roles.clear();
                self.state.capabilities = Value::Null;
                self.state.typing.clear();
                self.state.reply = None;
                self.state.uploads.clear();
                self.state.draft.clear();
                self.bootstrap().await?;
            }
            "dismiss-error" => self.state.error.clear(),
            "requests" => {
                self.refresh_requests(false).await?;
            }
            "add-friend" => self.dialog(Dialog {
                title: "Add friend".into(),
                kind: "user-search".into(),
                field_label: "Username or display name".into(),
                actions: vec!["Search".into()],
                ..Default::default()
            }),
            "profile" => {
                if let Some(user) = &self.state.user {
                    self.dialog(Dialog {
                        title: user.display_name.clone(),
                        kind: "profile".into(),
                        field_label: "Display name".into(),
                        field: user.display_name.clone(),
                        second_label: "About you".into(),
                        second: user.bio.clone(),
                        actions: vec![
                            "Save profile".into(),
                            "Avatar".into(),
                            "Sign out".into(),
                            "Sign out all sessions".into(),
                        ],
                        ..Default::default()
                    })
                }
            }
            "add-community" => self.dialog(Dialog {
                title: "Add a community".into(),
                kind: "community".into(),
                field_label: "Community name or invite code".into(),
                actions: vec!["Create community".into(), "Join invitation".into()],
                ..Default::default()
            }),
            "search" | "pins" => {
                let Some(scope) = self.state.scope else {
                    return Ok(());
                };
                if action == "pins" {
                    let page: Page<Value> = self.api.get(&format!("{}/pins", scope.path())).await?;
                    self.dialog(Dialog {
                        title: "Pinned messages".into(),
                        kind: "pins".into(),
                        rows: page.items,
                        ..Default::default()
                    })
                } else {
                    self.dialog(Dialog {
                        title: "Search messages".into(),
                        kind: "search".into(),
                        field_label: "Message text".into(),
                        description: "Type to find messages in this conversation.".into(),
                        ..Default::default()
                    })
                }
            }
            "cancel-reply" => self.state.reply = None,
            "join-voice" => {
                if let Some(scope) = self.state.scope {
                    (self.notify)(Update::Media {
                        action: "join".into(),
                        id: scope.id(),
                        kind: "voice_channel".into(),
                    })
                }
            }
            "start-direct-call" => {
                if let Some(Scope::Conversation(id)) = self.state.scope {
                    let call: DirectCall = self
                        .api
                        .mutate(
                            reqwest::Method::POST,
                            &format!("media/direct-calls/{id}"),
                            Some(json!({"action":"start","call_id":Uuid::new_v4()})),
                        )
                        .await?;
                    self.state.calls.retain(|row| row.conversation_id != id);
                    self.call_intent = Some(call.call_id);
                    self.state.calls.push(call)
                }
            }
            "retry-direct-call" => {
                let Some(Scope::Conversation(conversation)) = self.state.scope else {
                    return Err(ApiError::local(
                        "call_retry",
                        "Select the conversation before retrying its call.",
                    ));
                };
                if self.joined_call.is_some() {
                    return Err(ApiError::local(
                        "call_active",
                        "Leave the current call attempt before retrying.",
                    ));
                }
                let call = self
                    .state
                    .calls
                    .iter()
                    .find(|call| call.conversation_id == conversation && call.state == "accepted")
                    .ok_or_else(|| {
                        ApiError::local(
                            "call_retry",
                            "This call is no longer available. Start a new call.",
                        )
                    })?;
                self.call_intent = Some(call.call_id);
                self.joined_call = Some(call.call_id);
                (self.notify)(Update::MediaJoin {
                    resource: conversation,
                    call: call.call_id,
                    epoch: self.state.epoch,
                });
            }
            "accept-call" | "decline-call" => {
                if let Some(call) = self
                    .state
                    .calls
                    .iter()
                    .find(|call| {
                        call.state == "ringing"
                            && Some(call.caller_id) != self.state.user.as_ref().map(|user| user.id)
                    })
                    .cloned()
                {
                    let command = if action == "accept-call" {
                        "accept"
                    } else {
                        "decline"
                    };
                    let _: DirectCall = self
                        .api
                        .mutate(
                            reqwest::Method::POST,
                            &format!("media/direct-calls/{}", call.conversation_id),
                            Some(json!({"action":command,"call_id":call.call_id})),
                        )
                        .await?;
                    if action == "accept-call" {
                        self.call_intent = Some(call.call_id);
                        self.joined_call = Some(call.call_id);
                        (self.notify)(Update::MediaJoin {
                            resource: call.conversation_id,
                            call: call.call_id,
                            epoch: self.state.epoch,
                        })
                    }
                }
            }
            "leave-call" | "toggle-microphone" | "toggle-camera" | "screen-share"
            | "audio-devices" | "camera-devices" | "record-voice" => {
                if action == "leave-call" {
                    let call = self
                        .state
                        .calls
                        .iter()
                        .find(|call| {
                            Some(call.call_id) == self.joined_call || call.state == "ringing"
                        })
                        .cloned();
                    if let Some(call) = call {
                        (self.notify)(Update::Media {
                            action: action.into(),
                            id: call.conversation_id,
                            kind: "direct_call".into(),
                        });
                        self.joined_call = None;
                        self.call_intent = None;
                        self.state.calls.retain(|row| row.call_id != call.call_id);
                        self.publish();
                        let ended: DirectCall = self
                            .api
                            .mutate(
                                reqwest::Method::POST,
                                &format!("media/direct-calls/{}", call.conversation_id),
                                Some(json!({"action":"end","call_id":call.call_id})),
                            )
                            .await?;
                        self.state
                            .calls
                            .retain(|row| row.conversation_id != ended.conversation_id);
                        self.state.calls.push(ended);
                        return Ok(());
                    }
                }
                if let Some(scope) = self.state.scope {
                    (self.notify)(Update::Media {
                        action: action.into(),
                        id: scope.id(),
                        kind: if matches!(scope, Scope::Channel(_)) {
                            "voice_channel"
                        } else {
                            "direct_call"
                        }
                        .into(),
                    })
                }
            }
            "Roles" | "roles" | "Invites" | "invites" | "Members" | "members" | "Audit log"
            | "Bans" => {
                if let Some(server) = self.state.server {
                    let endpoint = match action {
                        "Roles" | "roles" => "roles",
                        "Invites" | "invites" => "invites",
                        "Audit log" => "audit-logs",
                        "Bans" => "bans",
                        _ => "members",
                    };
                    let page: Page<Value> = self
                        .api
                        .get(&format!("servers/{server}/{endpoint}"))
                        .await?;
                    self.dialog(Dialog {
                        title: action.into(),
                        kind: endpoint.into(),
                        rows: page.items,
                        next_cursor: page.next_cursor.clone(),
                        actions: if endpoint == "invites" {
                            vec!["Create invite".into()]
                        } else if endpoint == "roles"
                            && self.state.capabilities["manage_roles"] == true
                        {
                            vec!["Create role".into()]
                        } else if endpoint == "audit-logs" && page.next_cursor.is_some() {
                            vec!["More audit entries".into()]
                        } else {
                            Vec::new()
                        },
                        ..Default::default()
                    })
                }
            }
            "Create text channel" | "Create voice channel" | "Create category" => {
                self.dialog(Dialog {
                    title: action.into(),
                    kind: "create-channel".into(),
                    field_label: "Channel name".into(),
                    second_label: String::new(),
                    actions: vec!["Create".into()],
                    ..Default::default()
                })
            }
            "attach" => {
                if let Some(scope) = self.state.scope {
                    (self.notify)(Update::Media {
                        action: "attach".into(),
                        id: scope.id(),
                        kind: if matches!(scope, Scope::Channel(_)) {
                            "channel"
                        } else {
                            "conversation"
                        }
                        .into(),
                    });
                }
            }
            "uploads" => {
                if !self.state.uploads.is_empty() {
                    self.dialog(Dialog {
                        title: "Draft attachments".into(),
                        kind: "draft-attachments".into(),
                        description: format!("{} attachment(s) are ready in this conversation's draft. They will be sent only when you send the message.", self.state.uploads.len()),
                        actions: vec!["Remove attachments".into()],
                        ..Default::default()
                    });
                }
            }
            value if value.starts_with("open-dm:") => {
                if let Ok(id) = value[8..].parse::<Uuid>() {
                    let conversation: Conversation = self
                        .api
                        .mutate(
                            reqwest::Method::POST,
                            "direct-conversations",
                            Some(json!({"participant_id":id})),
                        )
                        .await?;
                    self.bootstrap().await?;
                    self.select_scope(Scope::Conversation(conversation.id))
                        .await?;
                }
            }
            value if value.starts_with("user:") => {
                if let Ok(id) = value[5..].parse::<Uuid>() {
                    let user: User = self.api.get(&format!("users/{id}")).await?;
                    self.selected_message = Some(id);
                    self.dialog(Dialog {
                        title: user.display_name,
                        kind: "person".into(),
                        description: user.bio,
                        actions: vec!["Message".into(), "Add friend".into(), "Block".into()],
                        ..Default::default()
                    })
                }
            }
            _ => {}
        }
        Ok(())
    }
    async fn message_action(&mut self, id: Uuid, action: &str) -> Result<(), ApiError> {
        let message = self
            .state
            .messages
            .iter()
            .find(|m| m.id == id)
            .cloned()
            .ok_or_else(|| {
                ApiError::local("message_not_found", "This message is no longer available")
            })?;
        if self.state.user.is_none()
            || self.state.scope.is_none()
            || message
                .channel_id
                .map(Scope::Channel)
                .or_else(|| message.direct_conversation_id.map(Scope::Conversation))
                .is_some_and(|scope| Some(scope) != self.state.scope)
        {
            return Err(ApiError::cancelled());
        }
        self.selected_message = Some(id);
        if let Some(emoji) = action.strip_prefix("reaction:") {
            if message.is_deleted
                || message.deleted_at.is_some()
                || !SUPPORTED_REACTIONS.contains(&emoji)
            {
                return Err(ApiError::local(
                    "reaction",
                    "Choose an available Unicode reaction",
                ));
            }
            let mine = message.reactions.iter().any(|reaction| {
                reaction["emoji"].as_str() == Some(emoji)
                    && reaction["user_id"]
                        .as_str()
                        .and_then(|id| id.parse::<Uuid>().ok())
                        == self.state.user.as_ref().map(|user| user.id)
            });
            if mine {
                let encoded = percent_encoding::utf8_percent_encode(
                    emoji,
                    percent_encoding::NON_ALPHANUMERIC,
                );
                let _: Value = self
                    .api
                    .mutate(
                        reqwest::Method::DELETE,
                        &format!("messages/{id}/reactions/{encoded}"),
                        None,
                    )
                    .await?;
            } else {
                let _: Value = self
                    .api
                    .mutate(
                        reqwest::Method::POST,
                        &format!("messages/{id}/reactions"),
                        Some(json!({"emoji":emoji})),
                    )
                    .await?;
                if let Some(user) = &self.state.user {
                    (self.notify)(Update::ReactionUsed {
                        user: user.id,
                        epoch: self.state.epoch,
                        emoji: emoji.into(),
                    });
                }
            }
            let canonical: Message = self.api.get(&format!("messages/{id}")).await?;
            self.merge(canonical).await?;
            if self.dialog.kind == "react-message" {
                (self.notify)(Update::CloseDialog);
            }
            return Ok(());
        }
        let mut actions = vec!["View source".into()];
        if !message.is_deleted && message.deleted_at.is_none() {
            actions.extend(["Reply".into(), "React".into()]);
            let manage = self.state.capabilities["manage_messages_channel_ids"]
                .as_array()
                .is_some_and(|ids| {
                    self.state.scope.is_some_and(|scope| {
                        ids.iter()
                            .any(|id| id.as_str() == Some(scope.id().to_string().as_str()))
                    })
                });
            if matches!(self.state.scope, Some(Scope::Conversation(_))) || manage {
                actions.push(if message.is_pinned { "Unpin" } else { "Pin" }.into());
            }
            if message.author_id == self.state.user.as_ref().map(|u| u.id) {
                actions.extend(["Edit".into(), "Delete".into()]);
            }
            if manage && message.author_id != self.state.user.as_ref().map(|u| u.id) {
                actions.push("Delete as moderator".into());
            }
        }
        self.dialog = Dialog {
            title: "Message actions".into(),
            kind: "message".into(),
            actions,
            ..Default::default()
        };
        if action == "menu" {
            self.dialog(Dialog {
                ..self.dialog.clone()
            });
        } else {
            self.dialog_action(action, "", "").await?;
        }
        Ok(())
    }
    fn inline_edit_notice(&self, id: Uuid, kind: &str, content: &str, error: &str) {
        (self.notify)(Update::Dialog(Dialog {
            kind: kind.into(),
            field: content.into(),
            description: error.into(),
            rows: vec![
                json!({"id":id,"user":self.state.user.as_ref().map(|u|u.id),"epoch":self.state.epoch,"scope":self.state.scope.map(|s|s.id())}),
            ],
            ..Default::default()
        }));
    }
    async fn edit_message(&mut self, id: Uuid, content: &str) -> Result<(), ApiError> {
        let allowed = self.state.messages.iter().any(|m| {
            m.id == id
                && !m.is_deleted
                && m.deleted_at.is_none()
                && self
                    .state
                    .user
                    .as_ref()
                    .is_some_and(|u| m.author_id == Some(u.id))
        });
        let result = if !allowed {
            Err(ApiError::local(
                "permission",
                "Only your available messages can be edited",
            ))
        } else if content.trim().is_empty() || content.chars().count() > 4000 {
            Err(ApiError::local(
                "message_content",
                "Use a message of 1–4000 characters",
            ))
        } else {
            self.api
                .mutate::<Message>(
                    reqwest::Method::PATCH,
                    &format!("messages/{id}"),
                    Some(json!({"content":content})),
                )
                .await
        };
        match result {
            Ok(message) => {
                self.merge(message).await?;
                self.inline_edit_notice(id, "inline-edit-result", content, "");
                Ok(())
            }
            Err(error) => {
                self.inline_edit_notice(id, "inline-edit-result", content, &error.message);
                Err(error)
            }
        }
    }
    async fn dialog_action(
        &mut self,
        action: &str,
        field: &str,
        second: &str,
    ) -> Result<(), ApiError> {
        if matches!(action, "Forward" | "Share" | "Report" | "Thread") {
            return Err(ApiError::local(
                "unavailable",
                "This action is not available",
            ));
        }
        if action == "Cancel" {
            (self.notify)(Update::CloseDialog);
            return Ok(());
        }
        if self.dialog.kind == "message"
            && !self.dialog.actions.iter().any(|allowed| allowed == action)
        {
            return Err(ApiError::local(
                "permission",
                "This message action is unavailable",
            ));
        }
        if self.dialog.read_only {
            return Err(ApiError::local("permission", "This editor is read-only"));
        }
        if matches!(self.dialog.kind.as_str(), "create-role" | "edit-role")
            && let Some(permission) = crate::permissions::registry().iter().find(|p| {
                second
                    .parse::<u64>()
                    .is_ok_and(|mask| action == crate::permissions::action(mask, p))
            })
        {
            let mask = second.parse::<u64>().map_err(|_| {
                ApiError::local("permissions", "Permission bitmask must be an integer")
            })?;
            let mask = crate::permissions::toggle(mask, permission.bit);
            self.dialog.field = field.into();
            self.dialog.second = mask.to_string();
            self.dialog.actions = vec!["Save role".into()];
            if self.dialog.kind == "edit-role" {
                self.dialog.actions.push("Delete role".into());
            }
            self.dialog
                .actions
                .extend(crate::permissions::actions(mask));
            (self.notify)(Update::Dialog(self.dialog.clone()));
            return Ok(());
        }
        if self.administration_dialog(action, field, second).await? {
            return Ok(());
        }
        match (self.dialog.kind.as_str(), action) {
            ("draft-attachments", "Remove attachments") => {
                self.state.uploads.clear();
                self.save_draft();
            }
            ("roles", "Create role") => {
                self.dialog(Dialog {
                    title: "Create role".into(),
                    kind: "create-role".into(),
                    field_label: "Role name".into(),
                    second_label: String::new(),
                    second: "0".into(),
                    description:"Choose which actions this role allows. Administrator grants all permissions and bypasses ordinary channel restrictions.".into(),
                    actions: std::iter::once("Save role".into()).chain(crate::permissions::actions(0)).collect(),
                    ..Default::default()
                });
                return Ok(());
            }
            ("create-role" | "edit-role", "Save role") => {
                let permissions = second.parse::<u64>().map_err(|_| {
                    ApiError::local("permissions", "Permission bitmask must be an integer")
                })?;
                let (path, method) = if self.dialog.kind == "create-role" {
                    (
                        format!(
                            "servers/{}/roles",
                            self.state
                                .server
                                .ok_or_else(|| ApiError::local("server", "Select a server"))?
                        ),
                        reqwest::Method::POST,
                    )
                } else {
                    (
                        format!(
                            "roles/{}",
                            self.selected_message.ok_or_else(ApiError::cancelled)?
                        ),
                        reqwest::Method::PATCH,
                    )
                };
                let _: Value = self
                    .api
                    .mutate(
                        method,
                        &path,
                        Some(json!({"name":field,"permissions":permissions})),
                    )
                    .await?;
            }
            ("edit-role", "Delete role") => {
                let _: Value = self
                    .api
                    .mutate(
                        reqwest::Method::DELETE,
                        &format!(
                            "roles/{}",
                            self.selected_message.ok_or_else(ApiError::cancelled)?
                        ),
                        None,
                    )
                    .await?;
            }
            (
                "member-command",
                "Kick" | "Ban" | "Timeout 10 minutes" | "Clear timeout" | "Save nickname",
            ) => {
                let member = self.selected_message.ok_or_else(ApiError::cancelled)?;
                let server = self.state.server.ok_or_else(ApiError::cancelled)?;
                let base = format!("servers/{server}/members/{member}");
                let (method, path, body) = match action {
                    "Kick" => (
                        reqwest::Method::POST,
                        format!("{base}/kick"),
                        Some(json!({"reason":second})),
                    ),
                    "Ban" => (
                        reqwest::Method::POST,
                        format!("{base}/ban"),
                        Some(json!({"reason":second})),
                    ),
                    "Timeout 10 minutes" => (
                        reqwest::Method::PUT,
                        format!("{base}/timeout"),
                        Some(json!({"duration_seconds":600,"reason":second})),
                    ),
                    "Clear timeout" => (
                        reqwest::Method::DELETE,
                        format!("{base}/timeout"),
                        Some(json!({"reason":second})),
                    ),
                    _ => (
                        reqwest::Method::PATCH,
                        base,
                        Some(json!({"nickname":field})),
                    ),
                };
                let _: Value = self.api.mutate(method, &path, body).await?;
                self.bootstrap().await?;
            }
            ("ban-command", "Unban") => {
                let server = self.state.server.ok_or_else(ApiError::cancelled)?;
                let user = self.selected_message.ok_or_else(ApiError::cancelled)?;
                let _: Value = self
                    .api
                    .mutate(
                        reqwest::Method::POST,
                        &format!("servers/{server}/bans/{user}/unban"),
                        Some(json!({"reason":second})),
                    )
                    .await?;
            }
            ("invite-command", "Revoke invite") => {
                let _: Value = self
                    .api
                    .mutate(
                        reqwest::Method::DELETE,
                        &format!(
                            "invites/{}",
                            self.selected_message.ok_or_else(ApiError::cancelled)?
                        ),
                        None,
                    )
                    .await?;
            }
            ("profile", "Save profile") => {
                let user: User = self
                    .api
                    .mutate(
                        reqwest::Method::PATCH,
                        "users/me",
                        Some(json!({"display_name":field,"bio":second})),
                    )
                    .await?;
                self.state.profiles.insert(user.id, user.clone());
                self.state.user = Some(user)
            }
            ("profile", "Sign out") => (self.notify)(Update::Media {
                action: "logout".into(),
                id: Uuid::nil(),
                kind: "session".into(),
            }),
            ("profile", "Avatar") => (self.notify)(Update::Media {
                action: "avatar-upload".into(),
                id: Uuid::nil(),
                kind: "avatar".into(),
            }),
            ("profile", "Sign out all sessions") => (self.notify)(Update::Media {
                action: "logout-all".into(),
                id: Uuid::nil(),
                kind: "session".into(),
            }),
            ("community", "Create community") => {
                let _: Server = self
                    .api
                    .mutate(
                        reqwest::Method::POST,
                        "servers",
                        Some(json!({"name":field})),
                    )
                    .await?;
                self.bootstrap().await?
            }
            ("community", "Join invitation") => {
                let _: Value = self
                    .api
                    .mutate(
                        reqwest::Method::POST,
                        &format!(
                            "invites/{}/join",
                            percent_encoding::utf8_percent_encode(
                                field,
                                percent_encoding::NON_ALPHANUMERIC
                            )
                        ),
                        None,
                    )
                    .await?;
                self.bootstrap().await?
            }
            ("user-search", "Search") => {
                let query = field.trim();
                self.dialog.field = field.into();
                self.dialog.preserve_fields = true;
                if query.is_empty() {
                    self.dialog.rows.clear();
                    (self.notify)(Update::Dialog(self.dialog.clone()));
                    return Ok(());
                }
                let page: Page<Value> = self
                    .api
                    .get(&format!(
                        "users/search?q={}",
                        percent_encoding::utf8_percent_encode(
                            query,
                            percent_encoding::NON_ALPHANUMERIC
                        )
                    ))
                    .await?;
                self.dialog.rows = page.items;
                (self.notify)(Update::Dialog(self.dialog.clone()));
                return Ok(());
            }
            ("search", "Search") => {
                self.search_messages(field, false)?;
                return Ok(());
            }
            ("search", "More results") => {
                self.search_messages(field, true)?;
                return Ok(());
            }
            ("person", "Message") => {
                if let Some(id) = self.selected_message {
                    let conversation: Conversation = self
                        .api
                        .mutate(
                            reqwest::Method::POST,
                            "direct-conversations",
                            Some(json!({"participant_id":id})),
                        )
                        .await?;
                    self.bootstrap().await?;
                    self.select_scope(Scope::Conversation(conversation.id))
                        .await?;
                }
            }
            ("person", "Add friend") => {
                if let Some(id) = self.selected_message {
                    self.send_friend_request(id).await?;
                }
            }
            ("person", "Block") => {
                if let Some(id) = self.selected_message {
                    let _: Value = self
                        .api
                        .mutate(reqwest::Method::POST, &format!("blocks/{id}"), None)
                        .await?;
                }
            }
            ("create-channel", "Create") => {
                if let Some(server) = self.state.server {
                    let _: Channel = self
                        .api
                        .mutate(
                            reqwest::Method::POST,
                            &format!("servers/{server}/channels"),
                            Some(json!({"name":field,"type":if self.dialog.title=="Create voice channel"{"voice"}else if self.dialog.title=="Create category"{"category"}else{"text"},"category_id":if second.is_empty(){Value::Null}else{serde_json::to_value(second.parse::<Uuid>().map_err(|_|ApiError::local("category","Enter a valid category ID"))?).expect("UUID")}})),
                        )
                        .await?;
                    self.bootstrap().await?;
                }
            }
            ("invites", "Create invite") => {
                if let Some(server) = self.state.server {
                    let invite: Value = self
                        .api
                        .mutate(
                            reqwest::Method::POST,
                            &format!("servers/{server}/invites"),
                            Some(json!({})),
                        )
                        .await?;
                    self.dialog.description = format!(
                        "Invite code: {}",
                        invite["code"].as_str().unwrap_or_default()
                    );
                    (self.notify)(Update::Dialog(self.dialog.clone()));
                    return Ok(());
                }
            }
            ("message", "Reply") => self.state.reply = self.selected_message,
            ("message", "Pin" | "Unpin") => {
                if let Some(id) = self.selected_message {
                    let _: Value = self
                        .api
                        .mutate(
                            if action == "Pin" {
                                reqwest::Method::PUT
                            } else {
                                reqwest::Method::DELETE
                            },
                            &format!("messages/{id}/pin"),
                            None,
                        )
                        .await?;
                    let message: Message = self.api.get(&format!("messages/{id}")).await?;
                    self.merge(message).await?
                }
            }
            ("requests", "Accept" | "Decline") => {
                let id = field.parse::<Uuid>().map_err(|_| ApiError::cancelled())?;
                let incoming = self.dialog.rows.iter().any(|row| {
                    row["id"].as_str().and_then(|id| id.parse::<Uuid>().ok()) == Some(id)
                        && row["direction"] == "incoming"
                        && row["state"] == "pending"
                });
                if !incoming {
                    return Err(ApiError::local(
                        "friend_request_direction",
                        "Only incoming pending requests can be accepted or declined.",
                    ));
                }
                self.selected_request = Some((id, true));
                return self.respond_friend_request(id, action).await;
            }
            ("request-command", "Accept" | "Decline") => {
                if let Some(id) = self.selected_message {
                    return self.respond_friend_request(id, action).await;
                }
            }
            ("message", "View source") => {
                let message = self
                    .state
                    .messages
                    .iter()
                    .find(|m| Some(m.id) == self.selected_message)
                    .ok_or_else(ApiError::cancelled)?;
                self.dialog(Dialog {
                    title: "Message source".into(),
                    kind: "message-source".into(),
                    read_only: true,
                    field: message.content.clone().unwrap_or_default(),
                    description: "Original message text".into(),
                    ..Default::default()
                });
                return Ok(());
            }
            ("message", "Edit") => {
                if let Some(id) = self.selected_message {
                    let content = self
                        .state
                        .messages
                        .iter()
                        .find(|m| m.id == id)
                        .and_then(|m| m.content.as_deref())
                        .unwrap_or_default();
                    self.inline_edit_notice(id, "inline-edit", content, "");
                    return Ok(());
                }
            }
            ("message", "React") => {
                if let Some(id) = self.selected_message {
                    let content = self
                        .state
                        .messages
                        .iter()
                        .find(|m| m.id == id)
                        .and_then(|m| m.content.clone())
                        .unwrap_or_default();
                    self.dialog(Dialog {
                        title: "Add reaction".into(),
                        kind: "react-message".into(),
                        field: content,
                        rows: vec![json!({"id":id})],
                        ..Default::default()
                    });
                    return Ok(());
                }
            }
            ("message", "Delete") => {
                self.dialog(Dialog {
                    title: "Delete message?".into(),
                    kind: "delete-message".into(),
                    description: "This permanently removes the message and its attachments.".into(),
                    actions: vec!["Cancel".into(), "Delete message".into()],
                    ..Default::default()
                });
                return Ok(());
            }
            ("delete-message", "Delete message") => {
                if let Some(id) = self.selected_message {
                    if !self.state.messages.iter().any(|m| {
                        m.id == id
                            && self
                                .state
                                .user
                                .as_ref()
                                .is_some_and(|user| m.author_id == Some(user.id))
                    }) {
                        return Err(ApiError::local(
                            "permission",
                            "Only your messages can be deleted here",
                        ));
                    }
                    let _: Value = self
                        .api
                        .mutate(reqwest::Method::DELETE, &format!("messages/{id}"), None)
                        .await?;
                    self.messages(false).await?
                }
            }
            ("message", "Delete as moderator") => {
                self.dialog(Dialog {
                    title: "Delete message as moderator".into(),
                    kind: "moderator-delete".into(),
                    field_label: "Moderation reason".into(),
                    actions: vec!["Delete message".into()],
                    ..Default::default()
                });
                return Ok(());
            }
            ("moderator-delete", "Delete message") => {
                let id = self.selected_message.ok_or_else(ApiError::cancelled)?;
                let _: Value = self
                    .api
                    .mutate(
                        reqwest::Method::POST,
                        &format!("messages/{id}/moderator-delete"),
                        Some(json!({"reason":field})),
                    )
                    .await?;
                self.messages(false).await?;
            }
            ("edit-message", "Save") => {
                if let Some(id) = self.selected_message {
                    let message: Message = self
                        .api
                        .mutate(
                            reqwest::Method::PATCH,
                            &format!("messages/{id}"),
                            Some(json!({"content":field})),
                        )
                        .await?;
                    self.merge(message).await?
                }
            }
            ("react-message", "Save") => {
                if let Some(id) = self.selected_message {
                    let _: Value = self
                        .api
                        .mutate(
                            reqwest::Method::POST,
                            &format!("messages/{id}/reactions"),
                            Some(json!({"emoji":field})),
                        )
                        .await?;
                }
            }
            (_, value) if value.starts_with("Open ") => {
                if let Some(id) = self.selected_message
                    && let Some(attachment) = self
                        .state
                        .messages
                        .iter()
                        .find(|m| m.id == id)
                        .and_then(|m| {
                            m.attachments
                                .iter()
                                .find(|a| value == format!("Open {}", a.filename))
                        })
                        .cloned()
                {
                    (self.notify)(Update::Media {
                        action: format!("attachment:{}", attachment.content_type),
                        id: attachment.upload_id,
                        kind: attachment.filename,
                    });
                }
                return Ok(());
            }
            _ => {}
        }
        (self.notify)(Update::CloseDialog);
        Ok(())
    }
    async fn dialog_row(&mut self, id: Uuid) -> Result<(), ApiError> {
        if self.dialog.kind == "channel-category" {
            let channel = self.selected_message.ok_or_else(ApiError::cancelled)?;
            if !id.is_nil()
                && !self
                    .state
                    .channels
                    .iter()
                    .any(|c| c.id == id && c.kind == "category")
            {
                return Err(ApiError::local("category", "Choose an available category"));
            }
            let _:Channel=self.api.mutate(reqwest::Method::PATCH,&format!("channels/{channel}"),Some(json!({"category_id":if id.is_nil(){Value::Null}else{serde_json::to_value(id).expect("UUID")}}))).await?;
            self.bootstrap().await?;
            (self.notify)(Update::CloseDialog);
            return Ok(());
        }
        if self.administration_row(id).await? {
            return Ok(());
        }
        match self.dialog.kind.as_str() {
            "roles" => {
                let row = self
                    .dialog
                    .rows
                    .iter()
                    .find(|value| value["id"].as_str() == Some(id.to_string().as_str()))
                    .cloned()
                    .unwrap_or(Value::Null);
                self.selected_message = Some(id);
                let read_only = self.role_read_only(&row, &self.dialog.rows);
                self.dialog(Dialog {
                    read_only,
                    description:if read_only{"Managed roles and roles at or above your highest role are read-only."}else{"Administrator grants all permissions and bypasses ordinary restrictions. Choose permissions below. Changes apply after you save."}.into(),
                    title: format!("Role {}", row["name"].as_str().unwrap_or("Unavailable")),
                    kind: "edit-role".into(),
                    field_label: "Role name".into(),
                    field: row["name"].as_str().unwrap_or_default().into(),
                    second_label: String::new(),
                    second: row["permissions"].as_u64().unwrap_or_default().to_string(),
                    actions: if !read_only {
                        ["Save role".into(), "Delete role".into()].into_iter().chain(crate::permissions::actions(row["permissions"].as_u64().unwrap_or_default())).collect()
                    } else {
                        crate::permissions::actions(row["permissions"].as_u64().unwrap_or_default())
                    },
                    ..Default::default()
                });
                return Ok(());
            }
            "members" => {
                let row = self
                    .dialog
                    .rows
                    .iter()
                    .find(|row| row["id"] == id.to_string())
                    .cloned()
                    .ok_or_else(ApiError::cancelled)?;
                self.selected_message = Some(id);
                let mut actions = vec!["Save nickname".into()];
                for (capability, action) in [
                    ("kick_members", "Kick"),
                    ("ban_members", "Ban"),
                    ("moderate_members", "Timeout 10 minutes"),
                    ("moderate_members", "Clear timeout"),
                    ("manage_roles", "Assign role"),
                    ("manage_roles", "Remove role"),
                ] {
                    if self.state.capabilities[capability] == true {
                        actions.push(action.into());
                    }
                }
                self.dialog(Dialog {
                    title: format!(
                        "Member {}",
                        row["user"]["display_name"].as_str().unwrap_or("actions")
                    ),
                    kind: "member-command".into(),
                    field_label: "Nickname".into(),
                    field: row["nickname"].as_str().unwrap_or_default().into(),
                    second_label: "Moderation reason".into(),
                    actions,
                    ..Default::default()
                });
                return Ok(());
            }
            "bans" => {
                let row = self
                    .dialog
                    .rows
                    .iter()
                    .find(|row| row["id"].as_str() == Some(id.to_string().as_str()))
                    .cloned()
                    .unwrap_or(Value::Null);
                self.selected_message = row["user"]["id"]
                    .as_str()
                    .and_then(|id| id.parse().ok())
                    .or_else(|| row["user_id"].as_str().and_then(|id| id.parse().ok()));
                self.dialog(Dialog {
                    title: "Server ban".into(),
                    kind: "ban-command".into(),
                    description: row["reason"]
                        .as_str()
                        .unwrap_or("No reason supplied")
                        .into(),
                    second_label: "Reason".into(),
                    field: self.dialog.field.clone(),
                    actions: vec!["Unban".into()],
                    ..Default::default()
                });
                return Ok(());
            }
            "invites" => {
                self.selected_message = Some(id);
                self.dialog(Dialog {
                    title: "Invite".into(),
                    kind: "invite-command".into(),
                    actions: vec!["Revoke invite".into()],
                    ..Default::default()
                });
                return Ok(());
            }
            "user-search" => {
                if !self.dialog.rows.iter().any(|row| {
                    row["id"].as_str().and_then(|id| id.parse::<Uuid>().ok()) == Some(id)
                }) {
                    return Err(ApiError::local(
                        "friend_search_changed",
                        "Search again before sending this request.",
                    ));
                }
                self.send_friend_request(id).await?;
                self.dialog.rows.retain(|row| {
                    row["id"]
                        .as_str()
                        .and_then(|value| value.parse::<Uuid>().ok())
                        != Some(id)
                });
                self.dialog.description =
                    "Friend request sent. Find another person or check Requests.".into();
                self.dialog.preserve_fields = true;
                (self.notify)(Update::Dialog(self.dialog.clone()));
                return Ok(());
            }
            "requests" => {
                let request = self
                    .dialog
                    .rows
                    .iter()
                    .find(|row| {
                        row.get("id")
                            .and_then(Value::as_str)
                            .and_then(|value| value.parse::<Uuid>().ok())
                            == Some(id)
                    })
                    .ok_or_else(|| {
                        ApiError::local(
                            "friend_request_not_found",
                            "This request is no longer available. Refresh the request list.",
                        )
                    })?;
                let incoming = request["direction"] == "incoming" && request["state"] == "pending";
                self.selected_message = Some(id);
                self.selected_request = Some((id, incoming));
                self.dialog(Dialog {
                    title: "Friend request".into(),
                    kind: "request-command".into(),
                    description: if incoming {
                        "Respond to this incoming request."
                    } else {
                        "Your outgoing request is pending. The recipient can accept or decline it."
                    }
                    .into(),
                    actions: if incoming {
                        vec!["Accept".into(), "Decline".into()]
                    } else {
                        Vec::new()
                    },
                    ..Default::default()
                });
                return Ok(());
            }
            "search" | "pins" => self.reveal_message(id).await?,
            _ => {}
        }
        (self.notify)(Update::CloseDialog);
        Ok(())
    }

    async fn respond_friend_request(&mut self, id: Uuid, action: &str) -> Result<(), ApiError> {
        let preserve_page = self.dialog.kind == "requests";
        if self.selected_request != Some((id, true)) {
            return Err(ApiError::local(
                "friend_request_direction",
                "Only incoming pending requests can be accepted or declined.",
            ));
        }
        let response: Result<Value, ApiError> = self
            .api
            .mutate(
                reqwest::Method::POST,
                &format!(
                    "friends/requests/{id}/{}",
                    if action == "Accept" {
                        "accept"
                    } else {
                        "reject"
                    }
                ),
                None,
            )
            .await;
        if let Err(error) = response {
            if matches!(
                error.code.as_str(),
                "friend_request_not_pending" | "friend_request_not_found" | "already_friends"
            ) {
                let _ = self.bootstrap().await;
                let _ = self.refresh_requests(preserve_page).await;
            }
            return Err(error);
        }
        self.bootstrap().await?;
        self.refresh_requests(preserve_page).await?;
        Ok(())
    }

    async fn refresh_requests(&mut self, preserve_fields: bool) -> Result<(), ApiError> {
        let page: Page<Value> = self.api.get("friends/requests").await?;
        self.selected_request = None;
        self.dialog(Dialog {
            title: "Friend requests".into(),
            kind: "requests".into(),
            rows: page.items,
            preserve_fields,
            ..Default::default()
        });
        Ok(())
    }

    async fn send_friend_request(&mut self, recipient: Uuid) -> Result<(), ApiError> {
        let result: Result<Value, ApiError> = self
            .api
            .mutate(
                reqwest::Method::POST,
                "friends/requests",
                Some(json!({"recipient_id": recipient})),
            )
            .await;
        if let Err(error) = result {
            if matches!(
                error.code.as_str(),
                "friend_request_pending" | "already_friends"
            ) {
                let _ = self.bootstrap().await;
                let _ = self.action("requests").await;
            }
            return Err(error);
        }
        self.bootstrap().await
    }

    fn cancel_message_search(&mut self, close: bool) {
        self.message_search_generation = self.message_search_generation.wrapping_add(1);
        self.message_search = None;
        while self.message_search_receiver.try_recv().is_ok() {}
        if close && self.dialog.kind == "search" {
            self.dialog = Dialog::default();
        }
    }

    fn message_search_current(&self, tag: &MessageSearchTag) -> bool {
        tag.generation == self.message_search_generation
            && tag.epoch == self.api.epoch()
            && tag.epoch == self.state.epoch
            && self.state.user.as_ref().map(|user| user.id) == Some(tag.user)
            && self.state.scope == Some(tag.scope)
            && self.dialog.kind == "search"
            && self.dialog.field == tag.query
    }

    fn complete_message_search(&mut self, reply: MessageSearchReply) {
        if !self.message_search_current(&reply.tag)
            || self
                .message_search
                .as_ref()
                .is_none_or(|job| job.tag != reply.tag)
        {
            return;
        }
        self.message_search = None;
        match reply.result {
            Ok(page) => {
                for row in page.items {
                    if !self
                        .dialog
                        .rows
                        .iter()
                        .any(|old| old["message_id"] == row["message_id"])
                    {
                        self.dialog.rows.push(row);
                    }
                }
                self.dialog.next_cursor = page.next_cursor;
                self.dialog.description = if self.dialog.rows.is_empty() {
                    "No matching messages.".into()
                } else {
                    format!(
                        "{} matching {}",
                        self.dialog.rows.len(),
                        if self.dialog.rows.len() == 1 {
                            "message"
                        } else {
                            "messages"
                        }
                    )
                };
                if self.dialog.next_cursor.is_some() {
                    self.dialog.actions.push("More results".into());
                }
            }
            Err(error) => self.dialog.description = error.message,
        }
        (self.notify)(Update::Dialog(self.dialog.clone()));
    }

    fn search_messages(&mut self, field: &str, append: bool) -> Result<(), ApiError> {
        if self.dialog.kind != "search"
            || (append && (self.dialog.field != field || self.dialog.next_cursor.is_none()))
        {
            return Ok(());
        }
        let scope = self
            .state
            .scope
            .ok_or_else(|| ApiError::local("scope", "Select a conversation first"))?;
        let user = self
            .state
            .user
            .as_ref()
            .map(|user| user.id)
            .ok_or_else(ApiError::cancelled)?;
        if self.state.epoch != self.api.epoch() {
            return Err(ApiError::cancelled());
        }
        let mut path = format!(
            "messages/search?q={}&{}={}",
            percent_encoding::utf8_percent_encode(field.trim(), percent_encoding::NON_ALPHANUMERIC),
            if matches!(scope, Scope::Channel(_)) {
                "channel_id"
            } else {
                "conversation_id"
            },
            scope.id()
        );
        if append && let Some(cursor) = self.dialog.next_cursor.as_deref() {
            path.push_str("&cursor=");
            path.push_str(
                &percent_encoding::utf8_percent_encode(cursor, percent_encoding::NON_ALPHANUMERIC)
                    .to_string(),
            );
        }
        self.cancel_message_search(false);
        if !append {
            self.dialog.rows.clear();
            self.dialog.next_cursor = None;
        }
        self.dialog.field = field.into();
        self.dialog.preserve_fields = true;
        self.dialog.actions.clear();
        if field.trim().is_empty() {
            self.dialog.description = "Type to find messages in this conversation.".into();
            (self.notify)(Update::Dialog(self.dialog.clone()));
        } else {
            let tag = MessageSearchTag {
                generation: self.message_search_generation,
                user,
                epoch: self.state.epoch,
                scope,
                query: field.into(),
            };
            let api = self.api.clone();
            let sender = self.message_search_sender.clone();
            let reply_tag = tag.clone();
            let task = tokio::spawn(async move {
                let result = api.get::<Page<Value>>(&path).await;
                let _ = sender
                    .send(MessageSearchReply {
                        tag: reply_tag,
                        result,
                    })
                    .await;
            });
            self.message_search = Some(MessageSearchJob { tag, task });
        }
        Ok(())
    }

    async fn reveal_message(&mut self, id: Uuid) -> Result<(), ApiError> {
        self.cancel_message_search(true);
        let message: Message = self.api.get(&format!("messages/{id}")).await?;
        let scope = message
            .channel_id
            .map(Scope::Channel)
            .or_else(|| message.direct_conversation_id.map(Scope::Conversation))
            .ok_or_else(|| ApiError::local("scope", "The message has no conversation"))?;
        if self.state.scope != Some(scope) {
            let server = if let Scope::Channel(channel) = scope {
                let channel: Channel = self.api.get(&format!("channels/{channel}")).await?;
                Some(channel.server_id)
            } else {
                None
            };
            let members = if self.state.server != server {
                let users = if let Some(server) = server {
                    let page: Page<Value> =
                        self.api.get(&format!("servers/{server}/members")).await?;
                    page.items
                        .into_iter()
                        .filter_map(|item| {
                            serde_json::from_value::<User>(item["user"].clone()).ok()
                        })
                        .collect::<Vec<_>>()
                } else {
                    Vec::new()
                };
                Some(users)
            } else {
                None
            };
            self.stop_typing();
            self.save_draft();
            self.state.scope = Some(scope);
            self.state.server = server;
            self.state.messages.clear();
            self.state.next_cursor = None;
            self.state.reply = None;
            self.state.typing.clear();
            if let Some(members) = members {
                for user in &members {
                    self.state.profiles.insert(user.id, user.clone());
                }
                self.state.members = members;
                self.state.capabilities = Value::Null;
            }
            self.state.channels.clear();
            self.state.draft = self
                .state
                .user
                .as_ref()
                .map(|user| self.drafts.get(user.id, scope))
                .unwrap_or_default();
            self.state.uploads = self
                .state
                .user
                .as_ref()
                .map(|user| self.drafts.uploads(user.id, scope))
                .unwrap_or_default();
            self.bootstrap().await?;
        }
        // Revealing an older search/pin/notification target must retain the
        // currently loaded conversation and its pagination cursor.
        let previous_focus = self.state.history_focus.replace(id);
        if let Err(error) = self.merge(message).await {
            self.state.history_focus = previous_focus;
            return Err(error);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::{endpoints::Endpoints, vault::MemoryVault};

    #[tokio::test]
    async fn polish012_reveal_keeps_an_unloaded_target_at_history_capacity() {
        let scope = Scope::Conversation(Uuid::from_u128(90));
        let target = Uuid::from_u128(95);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let router = axum::Router::new().fallback(axum::routing::get(move || async move {
            axum::Json(json!({"id":target,"direct_conversation_id":scope.id(),"content":"Older result","created_at":"2026-10-09T08:00:00Z"}))
        }));
        let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        let api = Arc::new(
            ApiClient::new(
                Endpoints::new(&format!("http://{address}/api/v1/"), true).unwrap(),
                Arc::new(MemoryVault::default()),
            )
            .unwrap(),
        );
        let mut worker = Worker::new(api, Arc::new(|_| {}));
        worker.state.scope = Some(scope);
        worker.state.messages = (100..612)
            .map(|id| {
                serde_json::from_value(json!({
                    "id":Uuid::from_u128(id),"direct_conversation_id":scope.id(),
                    "content":"Loaded message","created_at":"2026-10-09T09:00:00Z"
                }))
                .unwrap()
            })
            .collect();
        worker.state.next_cursor = Some("keep-pagination".into());
        worker.state.draft = "Unsent text".into();
        worker.state.uploads = vec![Uuid::from_u128(800)];
        worker.reveal_message(target).await.unwrap();
        assert!(
            worker.state.messages.iter().any(|row| row.id == target),
            "The bounded merge evicted the older search result before it could be revealed"
        );
        assert_eq!(worker.state.messages.len(), 512);
        assert_eq!(worker.state.history_focus, Some(target));
        assert_eq!(worker.state.next_cursor.as_deref(), Some("keep-pagination"));
        assert_eq!(worker.state.draft, "Unsent text");
        assert_eq!(worker.state.uploads, vec![Uuid::from_u128(800)]);
        server.abort();
    }

    #[tokio::test]
    async fn polish012_slow_search_does_not_block_actor_commands_or_newer_queries() {
        use std::time::Duration;
        let delayed = Arc::new(tokio::sync::Notify::new());
        let gate = delayed.clone();
        let (requested, mut requests) = mpsc::unbounded_channel();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let router = axum::Router::new().fallback(axum::routing::get(
            move |axum::extract::Query(query): axum::extract::Query<HashMap<String, String>>| {
                let gate = gate.clone();
                let requested = requested.clone();
                async move {
                    let query = query.get("q").cloned().unwrap_or_default();
                    requested.send(query.clone()).unwrap();
                    if matches!(query.as_str(), "slow" | "closed") { gate.notified().await; }
                    axum::Json(json!({"items":[{"message_id":Uuid::from_u128(95),"excerpt":query}],"next_cursor":null}))
                }
            },
        ));
        let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        let api = Arc::new(
            ApiClient::new(
                Endpoints::new(&format!("http://{address}/api/v1/"), true).unwrap(),
                Arc::new(MemoryVault::default()),
            )
            .unwrap(),
        );
        let (notify, mut updates) = mpsc::unbounded_channel();
        let mut worker = Worker::new(
            api,
            Arc::new(move |update| {
                let _ = notify.send(update);
            }),
        );
        worker.state.user = Some(User {
            id: Uuid::from_u128(1),
            ..Default::default()
        });
        worker.state.scope = Some(Scope::Conversation(Uuid::from_u128(90)));
        worker.dialog = Dialog {
            title: "Search messages".into(),
            kind: "search".into(),
            ..Default::default()
        };
        let (commands, receiver) = mpsc::channel(8);
        let (_drafts, draft_receiver) = tokio::sync::watch::channel(None);
        let actor = tokio::spawn(worker.run(receiver, draft_receiver));
        commands
            .send(Command::MessageSearch("slow".into()))
            .await
            .unwrap();
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(2), requests.recv())
                .await
                .unwrap()
                .unwrap(),
            "slow"
        );
        commands
            .send(Command::Draft("Typing while search is pending".into()))
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(1), async {
            loop {
                if let Update::Workspace(state) = updates.recv().await.unwrap() {
                    assert!(!state.busy, "A live search disabled the composer");
                    if state.draft == "Typing while search is pending" {
                        break;
                    }
                }
            }
        })
        .await
        .expect("The slow HTTP search blocked the application's command loop");
        commands
            .send(Command::MessageSearch("newer".into()))
            .await
            .unwrap();
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(1), requests.recv())
                .await
                .unwrap()
                .unwrap(),
            "newer"
        );
        tokio::time::timeout(Duration::from_secs(1), async {
            loop {
                if let Update::Dialog(dialog) = updates.recv().await.unwrap()
                    && !dialog.rows.is_empty()
                {
                    assert_eq!(dialog.field, "newer");
                    assert_eq!(dialog.rows[0]["excerpt"], "newer");
                    break;
                }
            }
        })
        .await
        .unwrap();
        commands
            .send(Command::MessageSearch("closed".into()))
            .await
            .unwrap();
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(1), requests.recv())
                .await
                .unwrap()
                .unwrap(),
            "closed"
        );
        commands
            .send(Command::CancelMessageSearch { close: true })
            .await
            .unwrap();
        commands
            .send(Command::Draft("Search closed".into()))
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(1), async {
            loop {
                if let Update::Workspace(state) = updates.recv().await.unwrap() {
                    assert!(!state.busy, "Search cancellation disabled the composer");
                    if state.draft == "Search closed" {
                        break;
                    }
                }
            }
        })
        .await
        .unwrap();
        delayed.notify_waiters();
        commands
            .send(Command::MessageSearch("queued-after-close".into()))
            .await
            .unwrap();
        assert!(
            tokio::time::timeout(Duration::from_millis(100), requests.recv())
                .await
                .is_err(),
            "A queued query issued HTTP after the search dialog was closed"
        );
        while let Ok(update) = updates.try_recv() {
            if let Update::Dialog(dialog) = update {
                assert!(
                    !matches!(dialog.field.as_str(), "slow" | "closed"),
                    "A cancelled HTTP response was published"
                );
            }
        }
        commands.send(Command::Shutdown).await.unwrap();
        tokio::time::timeout(Duration::from_secs(1), actor)
            .await
            .unwrap()
            .unwrap();
        server.abort();
    }

    #[tokio::test]
    async fn polish012_search_reply_guards_cover_cancel_replacement_scope_user_and_epoch() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let router = axum::Router::new().fallback(axum::routing::get(|| async {
            axum::Json(json!({"items":[{"message_id":Uuid::from_u128(95),"excerpt":"Old reply"}],"next_cursor":null}))
        }));
        let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        let api = Arc::new(
            ApiClient::new(
                Endpoints::new(&format!("http://{address}/api/v1/"), true).unwrap(),
                Arc::new(MemoryVault::default()),
            )
            .unwrap(),
        );
        let (events, _) = mpsc::channel(2);
        for change in 0..7 {
            let (notify, mut updates) = mpsc::unbounded_channel();
            let mut worker = Worker::new(
                api.clone(),
                Arc::new(move |update| {
                    let _ = notify.send(update);
                }),
            );
            worker.state.user = Some(User {
                id: Uuid::from_u128(1),
                ..Default::default()
            });
            worker.state.epoch = api.epoch();
            worker.state.scope = Some(Scope::Conversation(Uuid::from_u128(90)));
            worker.dialog(Dialog {
                title: "Search messages".into(),
                kind: "search".into(),
                ..Default::default()
            });
            worker.search_messages("old", false).unwrap();
            let reply = tokio::time::timeout(
                std::time::Duration::from_secs(2),
                worker.message_search_receiver.recv(),
            )
            .await
            .unwrap()
            .unwrap();
            match change {
                0 => worker.search_messages("newer", false).unwrap(),
                1 => {
                    worker
                        .command(
                            Command::CancelMessageSearch { close: false },
                            events.clone(),
                        )
                        .await
                        .unwrap();
                    assert_eq!(
                        worker.dialog.kind, "search",
                        "Editing must retain the search dialog"
                    );
                }
                2 => worker
                    .command(Command::CancelMessageSearch { close: true }, events.clone())
                    .await
                    .unwrap(),
                3 => worker.dialog(Dialog {
                    title: "Pins".into(),
                    kind: "pins".into(),
                    ..Default::default()
                }),
                4 => worker.state.scope = Some(Scope::Conversation(Uuid::from_u128(91))),
                5 => worker.state.user.as_mut().unwrap().id = Uuid::from_u128(2),
                _ => api.invalidate().await,
            }
            while updates.try_recv().is_ok() {}
            worker.complete_message_search(reply);
            assert!(
                worker.dialog.rows.is_empty(),
                "Stale result survived context change {change}"
            );
            assert!(
                updates.try_recv().is_err(),
                "Stale result was published for context change {change}"
            );
            worker.sync_session();
            if change == 0 {
                assert!(
                    worker.message_search.is_some(),
                    "Old completion cancelled the newer query"
                );
            } else {
                assert!(
                    worker.message_search.is_none(),
                    "Obsolete task survived context change {change}"
                );
            }
            worker.cancel_message_search(true);
        }
        server.abort();
    }

    #[tokio::test]
    async fn polish012_search_and_reveal_preserve_scope_draft_and_loaded_history() {
        let requests = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let observed = requests.clone();
        let scope_id = Uuid::from_u128(90);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let router=axum::Router::new().fallback(axum::routing::get(move|uri:axum::http::Uri|{
            let observed=observed.clone();
            async move {
                observed.lock().unwrap().push(uri.to_string());
                axum::Json(if uri.path().ends_with("/messages/search") {
                    json!({"items":[{"message_id":Uuid::from_u128(95),"excerpt":"Found needle in context","scope_name":"Synthetic chat"}],"next_cursor":"page-two"})
                } else {
                    json!({"id":Uuid::from_u128(95),"direct_conversation_id":scope_id,"content":"Found needle in context","created_at":"2026-10-09T08:00:00Z"})
                })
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
        let mut worker = Worker::new(api, Arc::new(|_| {}));
        worker.state.user = Some(User {
            id: Uuid::from_u128(1),
            ..Default::default()
        });
        worker.state.scope = Some(Scope::Conversation(scope_id));
        worker.state.draft = "Unsent draft".into();
        worker.state.uploads = vec![Uuid::from_u128(777)];
        worker.state.next_cursor = Some("keep-older-cursor".into());
        worker.state.messages=(100..104).map(|id|serde_json::from_value(json!({"id":Uuid::from_u128(id),"direct_conversation_id":scope_id,"content":"Existing message","created_at":"2026-10-09T08:10:00Z"})).unwrap()).collect();
        worker.dialog = Dialog {
            kind: "search".into(),
            title: "Search messages".into(),
            ..Default::default()
        };
        let (events, _) = mpsc::channel(2);
        worker
            .command(
                Command::DialogAction {
                    action: "Search".into(),
                    field: "needle".into(),
                    second: String::new(),
                },
                events.clone(),
            )
            .await
            .unwrap();
        let reply = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            worker.message_search_receiver.recv(),
        )
        .await
        .unwrap()
        .unwrap();
        worker.complete_message_search(reply);
        assert_eq!(worker.dialog.field, "needle");
        assert!(worker.dialog.preserve_fields);
        assert_eq!(worker.dialog.rows[0]["excerpt"], "Found needle in context");
        assert_eq!(worker.dialog.actions, vec!["More results"]);
        assert!(requests.lock().unwrap()[0].contains(&format!("conversation_id={scope_id}")));
        worker
            .command(
                Command::DialogAction {
                    action: "More results".into(),
                    field: "needle".into(),
                    second: String::new(),
                },
                events.clone(),
            )
            .await
            .unwrap();
        let reply = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            worker.message_search_receiver.recv(),
        )
        .await
        .unwrap()
        .unwrap();
        worker.complete_message_search(reply);
        assert_eq!(
            worker.dialog.rows.len(),
            1,
            "Pagination must deduplicate a repeated hit"
        );
        assert!(requests.lock().unwrap()[1].contains("cursor=page%2Dtwo"));
        worker.reveal_message(Uuid::from_u128(95)).await.unwrap();
        assert_eq!(worker.state.messages.len(), 5);
        assert_eq!(
            worker.state.next_cursor.as_deref(),
            Some("keep-older-cursor")
        );
        assert_eq!(worker.state.draft, "Unsent draft");
        assert_eq!(worker.state.uploads, vec![Uuid::from_u128(777)]);
        let count = requests.lock().unwrap().len();
        worker
            .command(
                Command::Scoped {
                    user: Uuid::from_u128(1),
                    epoch: 0,
                    scope: Scope::Conversation(Uuid::from_u128(999)),
                    command: Box::new(Command::MessageSearch("other scope".into())),
                },
                events,
            )
            .await
            .unwrap();
        assert_eq!(
            requests.lock().unwrap().len(),
            count,
            "A queued query escaped its conversation fence"
        );
        worker.search_messages("", false).unwrap();
        assert!(worker.dialog.rows.is_empty());
        assert_eq!(
            requests.lock().unwrap().len(),
            count,
            "Empty queries must not fetch the entire history"
        );
        task.abort();
    }
    type UploadDraftFixture = (
        Worker,
        tokio::task::JoinHandle<()>,
        Arc<std::sync::Mutex<Vec<Value>>>,
    );
    async fn upload_draft_worker() -> UploadDraftFixture {
        let submitted = Arc::new(std::sync::Mutex::new(Vec::<Value>::new()));
        let observed = submitted.clone();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let router = axum::Router::new().fallback(axum::routing::any(move |method: axum::http::Method, uri: axum::http::Uri, body: axum::body::Bytes| {
            let observed = observed.clone();
            async move {
                let value = if method == axum::http::Method::POST && uri.path().ends_with("/messages") {
                    let value: Value = serde_json::from_slice(&body).unwrap();
                    observed.lock().unwrap().push(value.clone());
                    json!({"id":Uuid::new_v4(),"author_id":null,"content":value["content"],"created_at":"2026-10-08T10:00:00Z"})
                } else { json!({"items":[],"next_cursor":null}) };
                axum::Json(value)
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
        let worker = Worker::new(api, Arc::new(|_| {}));
        (worker, task, submitted)
    }
    #[tokio::test]
    async fn attachment_completion_after_navigation_is_restored_durably_only_to_its_owner() {
        let (mut worker, task, submitted) = upload_draft_worker().await;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("drafts.json");
        worker.draft_path = Some(path.clone());
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let source = Scope::Conversation(Uuid::new_v4());
        let other = Scope::Conversation(Uuid::new_v4());
        let first = Uuid::new_v4();
        let second = Uuid::new_v4();
        let unrelated = Uuid::new_v4();
        worker.state.user = Some(User {
            id: a,
            ..Default::default()
        });
        worker.state.scope = Some(source);
        worker.state.draft = "Original text".into();
        worker.state.uploads = vec![first];
        worker.select_scope(other).await.unwrap();
        worker.state.draft = "Other chat".into();
        worker.state.uploads = vec![unrelated];
        worker.save_draft();
        let (events, _) = mpsc::channel(8);
        for _ in 0..2 {
            worker
                .command(
                    Command::AttachmentReady {
                        upload: second,
                        scope: source,
                        epoch: 0,
                    },
                    events.clone(),
                )
                .await
                .unwrap();
        }
        assert_eq!(worker.state.draft, "Other chat");
        assert_eq!(worker.state.uploads, vec![unrelated]);
        assert_eq!(worker.drafts.uploads(a, source), vec![first, second]);
        assert!(
            submitted.lock().unwrap().is_empty(),
            "completed upload posted itself into a chat"
        );
        worker.select_scope(source).await.unwrap();
        assert_eq!(worker.state.draft, "Original text");
        assert_eq!(worker.state.uploads, vec![first, second]);
        worker
            .command(Command::SessionCleared(0), events.clone())
            .await
            .unwrap();
        assert!(worker.state.user.is_none());
        assert!(worker.state.uploads.is_empty());
        worker
            .command(
                Command::AttachmentReady {
                    upload: Uuid::new_v4(),
                    scope: source,
                    epoch: 0,
                },
                events.clone(),
            )
            .await
            .unwrap();
        let disk = crate::drafts::DraftStore::load(&path).unwrap();
        assert_eq!(disk.uploads(a, source), vec![first, second]);
        assert_eq!(disk.uploads(a, other), vec![unrelated]);
        assert!(disk.uploads(b, source).is_empty());
        worker.drafts = disk;
        worker.state.user = Some(User {
            id: b,
            ..Default::default()
        });
        worker.select_scope(source).await.unwrap();
        assert!(worker.state.draft.is_empty());
        assert!(worker.state.uploads.is_empty());
        worker.state.epoch = 1;
        worker
            .command(
                Command::AttachmentReady {
                    upload: Uuid::new_v4(),
                    scope: source,
                    epoch: 0,
                },
                events.clone(),
            )
            .await
            .unwrap();
        worker
            .command(
                Command::AttachmentReady {
                    upload: Uuid::new_v4(),
                    scope: source,
                    epoch: 1,
                },
                events,
            )
            .await
            .unwrap();
        assert!(
            worker.state.uploads.is_empty(),
            "state and API epoch both must match before accepting an upload"
        );
        worker.state.user = Some(User {
            id: a,
            ..Default::default()
        });
        worker.state.scope = None;
        worker.state.epoch = 0;
        worker.select_scope(source).await.unwrap();
        assert_eq!(worker.state.uploads, vec![first, second]);
        task.abort();
    }
    #[tokio::test]
    async fn attachment_only_draft_survives_friends_and_successful_send_or_discard_clears_disk_ids()
    {
        let (mut worker, task, submitted) = upload_draft_worker().await;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("drafts.json");
        worker.draft_path = Some(path.clone());
        let account = Uuid::new_v4();
        let scope = Scope::Conversation(Uuid::new_v4());
        let upload = Uuid::new_v4();
        worker.state.user = Some(User {
            id: account,
            ..Default::default()
        });
        worker.state.scope = Some(scope);
        let (events, _) = mpsc::channel(8);
        worker.action("friends").await.unwrap();
        worker
            .command(
                Command::AttachmentReady {
                    upload,
                    scope,
                    epoch: 0,
                },
                events.clone(),
            )
            .await
            .unwrap();
        worker.flush_drafts().await;
        assert_eq!(
            crate::drafts::DraftStore::load(&path)
                .unwrap()
                .uploads(account, scope),
            vec![upload]
        );
        assert!(worker.state.scope.is_none());
        assert!(worker.state.uploads.is_empty());
        worker.select_scope(scope).await.unwrap();
        assert_eq!(worker.state.uploads, vec![upload]);
        assert!(worker.state.draft.is_empty());
        worker
            .command(Command::Send(String::new()), events.clone())
            .await
            .unwrap();
        worker.flush_drafts().await;
        assert_eq!(
            submitted.lock().unwrap()[0]["attachment_ids"],
            json!([upload])
        );
        assert!(worker.state.uploads.is_empty());
        assert!(
            crate::drafts::DraftStore::load(&path)
                .unwrap()
                .uploads(account, scope)
                .is_empty()
        );
        worker
            .command(
                Command::AttachmentReady {
                    upload,
                    scope,
                    epoch: 0,
                },
                events.clone(),
            )
            .await
            .unwrap();
        worker
            .command(Command::Draft("Keep this text".into()), events)
            .await
            .unwrap();
        worker.action("uploads").await.unwrap();
        worker
            .dialog_action("Remove attachments", "", "")
            .await
            .unwrap();
        worker.flush_drafts().await;
        let disk = crate::drafts::DraftStore::load(&path).unwrap();
        assert!(disk.uploads(account, scope).is_empty());
        assert_eq!(disk.get(account, scope), "Keep this text");
        task.abort();
    }
    #[tokio::test]
    async fn stale_user_scope_and_epoch_commands_cannot_overwrite_or_send_another_accounts_draft() {
        let api = Arc::new(
            ApiClient::new(
                Endpoints::new("http://127.0.0.1:9/api/v1/", true).unwrap(),
                Arc::new(MemoryVault::default()),
            )
            .unwrap(),
        );
        let mut worker = Worker::new(api, Arc::new(|_| {}));
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let scope = Scope::Conversation(Uuid::new_v4());
        worker.state.user = Some(User {
            id: b,
            ..Default::default()
        });
        worker.state.scope = Some(scope);
        worker.state.draft = "Bob".into();
        let (events, _) = mpsc::channel(128);
        for (user, epoch, target) in [
            (a, 0, scope),
            (b, 9, scope),
            (b, 0, Scope::Conversation(Uuid::new_v4())),
        ] {
            for command in [
                Command::Draft("Alice secret".into()),
                Command::Send("Alice secret".into()),
            ] {
                worker
                    .command(
                        Command::Scoped {
                            user,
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
        worker
            .command(Command::SessionCleared(9), events.clone())
            .await
            .unwrap();
        assert_eq!(worker.state.user.as_ref().unwrap().id, b);
        assert_eq!(worker.state.draft, "Bob");
        assert!(worker.state.messages.is_empty());
        assert_eq!(worker.drafts.get(b, scope), "");
        worker
            .event(realtime::Event::State(9, "stale connection".into()))
            .await;
        assert!(worker.state.connection.is_empty());
    }
    #[tokio::test]
    async fn native_actor_flushes_a_durable_draft_on_logout_and_restores_only_its_owner() {
        let api = Arc::new(
            ApiClient::new(
                Endpoints::new("http://127.0.0.1:9/api/v1/", true).unwrap(),
                Arc::new(MemoryVault::default()),
            )
            .unwrap(),
        );
        let mut worker = Worker::new(api, Arc::new(|_| {}));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("drafts.json");
        worker.draft_path = Some(path.clone());
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let scope = Scope::Conversation(Uuid::new_v4());
        worker.state.user = Some(User {
            id: a,
            ..Default::default()
        });
        worker.state.scope = Some(scope);
        let (events, _) = mpsc::channel(128);
        worker
            .command(Command::Draft("Alice 🦀".into()), events.clone())
            .await
            .unwrap();
        worker
            .command(Command::SessionCleared(0), events.clone())
            .await
            .unwrap();
        assert!(worker.state.user.is_none());
        assert!(worker.state.draft.is_empty());
        let disk = crate::drafts::DraftStore::load(&path).unwrap();
        assert_eq!(disk.get(a, scope), "Alice 🦀");
        assert_eq!(disk.get(b, scope), "");
        worker.state.user = Some(User {
            id: a,
            ..Default::default()
        });
        worker.state.scope = Some(scope);
        worker
            .command(Command::Draft("".into()), events)
            .await
            .unwrap();
        worker.flush_drafts().await;
        assert_eq!(
            crate::drafts::DraftStore::load(&path)
                .unwrap()
                .get(a, scope),
            ""
        );
    }
    #[tokio::test]
    async fn live_history_stays_bounded_without_evicting_revealed_message() {
        let api = Arc::new(
            ApiClient::new(
                Endpoints::new("http://127.0.0.1:9/api/v1/", true).unwrap(),
                Arc::new(MemoryVault::default()),
            )
            .unwrap(),
        );
        let mut worker = Worker::new(api, Arc::new(|_| {}));
        worker.state.history_focus = Some(Uuid::from_u128(1));
        for id in 1..=600 {
            let message=serde_json::from_value(json!({"id":Uuid::from_u128(id),"created_at":"2026-10-04T00:00:00Z","content":"Synthetic bounded history"})).unwrap();
            worker.merge(message).await.unwrap();
        }
        assert_eq!(worker.state.messages.len(), 512);
        assert_eq!(worker.state.messages[0].id, Uuid::from_u128(1));
        assert_eq!(
            worker.state.messages.last().unwrap().id,
            Uuid::from_u128(600)
        );
    }
    #[tokio::test]
    async fn notification_replay_barrier_and_message_identity_survive_reconnect() {
        let api = Arc::new(
            ApiClient::new(
                Endpoints::new("http://127.0.0.1:9/api/v1/", true).unwrap(),
                Arc::new(MemoryVault::default()),
            )
            .unwrap(),
        );
        let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let observed = count.clone();
        let mut worker = Worker::new(
            api,
            Arc::new(move |update| {
                if matches!(update, Update::Notification { .. }) {
                    observed.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                }
            }),
        );
        worker.state.user = Some(User {
            id: Uuid::from_u128(1),
            ..Default::default()
        });
        let ready = |sequence| {
            realtime::Event::Envelope(
                0,
                realtime::Envelope {
                    version: 1,
                    event_id: Uuid::new_v4(),
                    kind: "connection.ready".into(),
                    sequence: 0,
                    occurred_at: "2026-10-04T00:00:00Z".into(),
                    data: json!({"current_sequence":sequence}),
                },
            )
        };
        let message = |sequence, id, author| {
            realtime::Event::Envelope(
                0,
                realtime::Envelope {
                    version: 1,
                    event_id: Uuid::new_v4(),
                    kind: "message.created".into(),
                    sequence,
                    occurred_at: "2026-10-04T00:00:00Z".into(),
                    data: json!({"message":{"id":Uuid::from_u128(id),"author_id":Uuid::from_u128(author),"created_at":"2026-10-04T00:00:00Z","content":"Synthetic notice"}}),
                },
            )
        };
        worker.event(ready(10)).await;
        worker.event(message(5, 5, 2)).await;
        assert_eq!(
            count.load(std::sync::atomic::Ordering::SeqCst),
            0,
            "initial history sounded"
        );
        worker.event(message(11, 11, 2)).await;
        assert_eq!(count.load(std::sync::atomic::Ordering::SeqCst), 1);
        worker.event(ready(20)).await;
        worker.event(message(12, 12, 2)).await;
        worker.event(message(21, 21, 2)).await;
        worker.event(message(22, 21, 2)).await;
        worker.event(message(23, 23, 1)).await;
        assert_eq!(
            count.load(std::sync::atomic::Ordering::SeqCst),
            2,
            "reconnect replay or repeated canonical message sounded twice"
        );
    }
    #[tokio::test]
    async fn successful_explicit_action_clears_old_error_but_keeps_session_warning() {
        let api = Arc::new(
            ApiClient::new(
                Endpoints::new("http://127.0.0.1:9/api/v1/", true).unwrap(),
                Arc::new(MemoryVault::default()),
            )
            .unwrap(),
        );
        let mut worker = Worker::new(api, Arc::new(|_| {}));
        worker.state.error = "Previous request failed".into();
        worker.state.session_warning = "Protected persistence is unavailable".into();
        let (events, _) = mpsc::channel(4);
        worker
            .command(Command::Action("add-friend".into()), events.clone())
            .await
            .unwrap();
        assert!(worker.state.error.is_empty());
        assert_eq!(
            worker.state.session_warning,
            "Protected persistence is unavailable"
        );
        worker.state.error = "Keep this until a successful action".into();
        assert!(
            worker
                .command(Command::Action("retry-direct-call".into()), events)
                .await
                .is_err()
        );
        assert_eq!(worker.state.error, "Keep this until a successful action");
    }

    #[tokio::test]
    async fn failed_direct_join_is_epoch_resource_and_call_scoped_and_needs_explicit_retry() {
        let api = Arc::new(
            ApiClient::new(
                Endpoints::new("http://127.0.0.1:9/api/v1/", true).unwrap(),
                Arc::new(MemoryVault::default()),
            )
            .unwrap(),
        );
        let updates = Arc::new(std::sync::Mutex::new(Vec::new()));
        let observed = updates.clone();
        let mut worker = Worker::new(
            api.clone(),
            Arc::new(move |update| observed.lock().unwrap().push(update)),
        );
        let conversation = Uuid::new_v4();
        let call = Uuid::new_v4();
        worker.state.epoch = api.epoch();
        worker.state.scope = Some(Scope::Conversation(conversation));
        worker.state.calls.push(DirectCall {
            conversation_id: conversation,
            call_id: call,
            caller_id: Uuid::new_v4(),
            state: "accepted".into(),
            expires_at: "2099-01-01T00:00:00Z".parse().unwrap(),
        });
        worker.joined_call = Some(call);
        worker.call_intent = Some(call);
        let (events, _) = mpsc::channel(4);
        for (resource, epoch) in [
            (conversation, api.epoch().wrapping_add(1)),
            (Uuid::new_v4(), api.epoch()),
        ] {
            worker
                .command(
                    Command::MediaJoinFailed {
                        resource,
                        epoch,
                        call,
                    },
                    events.clone(),
                )
                .await
                .unwrap();
            assert_eq!(worker.joined_call, Some(call));
        }
        worker
            .command(
                Command::MediaJoinFailed {
                    resource: conversation,
                    epoch: api.epoch(),
                    call,
                },
                events.clone(),
            )
            .await
            .unwrap();
        assert!(worker.joined_call.is_none() && worker.call_intent.is_none());
        assert_eq!(
            worker.state.calls.len(),
            1,
            "Local failure changed the server call record"
        );
        let event = realtime::Event::Envelope(
            api.epoch(),
            realtime::Envelope {
                version: 1,
                event_id: Uuid::new_v4(),
                kind: "call.state_changed".into(),
                sequence: 1,
                occurred_at: "2026-10-07T00:00:00Z".into(),
                data: json!({"call":{"conversation_id":conversation,"call_id":call,"caller_id":Uuid::new_v4(),"state":"accepted","expires_at":"2099-01-01T00:00:00Z"}}),
            },
        );
        worker.event(event).await;
        assert!(
            updates
                .lock()
                .unwrap()
                .iter()
                .all(|u| !matches!(u, Update::MediaJoin { .. }))
        );
        worker
            .command(Command::Action("retry-direct-call".into()), events.clone())
            .await
            .unwrap();
        assert_eq!(worker.joined_call, Some(call));
        assert_eq!(worker.call_intent, Some(call));
        assert_eq!(updates.lock().unwrap().iter().filter(|u| matches!(u, Update::MediaJoin {resource,call:attempt,epoch} if *resource == conversation && *attempt == call && *epoch == api.epoch())).count(), 1);
        // A late failure must not clear a replacement accepted call in the
        // same conversation and epoch, even though the resource still matches.
        let replacement = Uuid::new_v4();
        worker.state.calls[0].call_id = replacement;
        worker.joined_call = Some(replacement);
        worker.call_intent = Some(replacement);
        worker
            .command(
                Command::MediaJoinFailed {
                    resource: conversation,
                    epoch: api.epoch(),
                    call,
                },
                events.clone(),
            )
            .await
            .unwrap();
        assert_eq!(
            worker.joined_call,
            Some(replacement),
            "Old call failure cleared a newer accepted call in the same conversation"
        );
        assert_eq!(worker.call_intent, Some(replacement));
        assert_eq!(worker.state.calls[0].call_id, replacement);
        worker
            .command(
                Command::MediaJoinFailed {
                    resource: conversation,
                    epoch: api.epoch(),
                    call: replacement,
                },
                events,
            )
            .await
            .unwrap();
        assert!(worker.joined_call.is_none() && worker.call_intent.is_none());
        assert_eq!(
            worker.state.calls[0].call_id, replacement,
            "Local failure changed the replacement server record"
        );
    }

    #[tokio::test]
    async fn outgoing_requests_cannot_offer_or_send_recipient_only_actions() {
        let api = Arc::new(
            ApiClient::new(
                Endpoints::new("http://127.0.0.1:9/api/v1/", true).unwrap(),
                Arc::new(MemoryVault::default()),
            )
            .unwrap(),
        );
        let mut worker = Worker::new(api, Arc::new(|_| {}));
        let id = Uuid::new_v4();
        worker.dialog = Dialog {
            kind: "requests".into(),
            rows: vec![json!({"id":id,"direction":"outgoing","state":"pending"})],
            ..Default::default()
        };
        worker.dialog_row(id).await.unwrap();
        assert!(worker.dialog.actions.is_empty());
        let error = worker.dialog_action("Accept", "", "").await.unwrap_err();
        assert_eq!(error.code, "friend_request_direction");
        worker.dialog = Dialog {
            kind: "requests".into(),
            rows: vec![json!({"id":id,"direction":"incoming","state":"pending"})],
            ..Default::default()
        };
        worker.dialog_row(id).await.unwrap();
        assert_eq!(worker.dialog.actions, vec!["Accept", "Decline"]);
    }

    #[tokio::test]
    async fn replay_cannot_enable_media_without_user_intent_or_end_a_new_attempt() {
        let api = Arc::new(
            ApiClient::new(
                Endpoints::new("http://127.0.0.1:9/api/v1/", true).unwrap(),
                Arc::new(MemoryVault::default()),
            )
            .unwrap(),
        );
        let updates = Arc::new(std::sync::Mutex::new(Vec::new()));
        let observed = updates.clone();
        let mut worker = Worker::new(
            api.clone(),
            Arc::new(move |update| observed.lock().unwrap().push(update)),
        );
        let conversation = Uuid::new_v4();
        let call = Uuid::new_v4();
        let envelope = |state: &str| {
            realtime::Event::Envelope(
                api.epoch(),
                realtime::Envelope {
                    version: 1,
                    event_id: Uuid::new_v4(),
                    kind: "call.state_changed".into(),
                    sequence: 1,
                    occurred_at: "2026-10-04T00:00:00Z".into(),
                    data: json!({"call":{"conversation_id":conversation,"call_id":call,"caller_id":Uuid::new_v4(),"state":state,"expires_at":"2099-01-01T00:00:00Z"}}),
                },
            )
        };
        worker.event(envelope("accepted")).await;
        assert!(
            updates.lock().unwrap().is_empty(),
            "Historical accepted calls must not enable a microphone at login"
        );
        worker.call_intent = Some(call);
        worker.event(envelope("accepted")).await;
        worker.event(envelope("accepted")).await;
        assert_eq!(
            updates
                .lock()
                .unwrap()
                .iter()
                .filter(|update| matches!(update, Update::MediaJoin {resource,call:attempt,epoch} if *resource == conversation && *attempt == call && *epoch == api.epoch()))
                .count(),
            1,
            "Explicit current attempt joins exactly once"
        );
        updates.lock().unwrap().clear();
        worker.joined_call = Some(Uuid::new_v4());
        worker.call_intent = worker.joined_call;
        worker.event(envelope("ended")).await;
        assert!(
            updates.lock().unwrap().is_empty(),
            "A previous attempt cannot close the new call"
        );
    }
}
