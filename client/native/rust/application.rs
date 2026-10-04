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
    pub draft: String,
    pub reply: Option<Uuid>,
    pub uploads: Vec<Uuid>,
    pub calls: Vec<DirectCall>,
    pub typing: HashMap<Uuid, DateTime<Utc>>,
    pub unread: HashMap<Scope, u32>,
    pub capabilities: Value,
}
#[derive(Clone, Default)]
pub struct Dialog {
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
    Error(String),
    Media {
        action: String,
        id: Uuid,
        kind: String,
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
    },
}
pub enum Command {
    Restore,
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
    DialogAction {
        action: String,
        field: String,
        second: String,
    },
    DialogRow(Uuid),
    CancelReply,
    Shutdown,
    AttachmentReady {
        upload: Uuid,
        scope: Scope,
        epoch: u64,
    },
    SessionCleared,
    RevealMessage {
        message: Uuid,
        epoch: u64,
    },
}
pub struct Application {
    pub api: Arc<ApiClient>,
    pub commands: mpsc::Sender<Command>,
    task: tokio::task::JoinHandle<()>,
}
impl Application {
    pub fn start(api: Arc<ApiClient>, notify: impl Fn(Update) + Send + Sync + 'static) -> Self {
        let (commands, receiver) = mpsc::channel(64);
        let notify = Arc::new(notify);
        let worker = Worker::new(api.clone(), notify);
        let task = tokio::spawn(worker.run(receiver));
        Self {
            api,
            commands,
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
    drafts: HashMap<(Uuid, Scope), String>,
    pending: HashMap<Scope, (String, Uuid)>,
    dialog: Dialog,
    selected_message: Option<Uuid>,
    rtc_cancel: CancellationToken,
    ws_commands: Option<mpsc::Sender<Value>>,
    ws_task: Option<tokio::task::JoinHandle<()>>,
    joined_call: Option<Uuid>,
    call_intent: Option<Uuid>,
    replay_barrier: Option<u64>,
    notified_messages: std::collections::HashSet<Uuid>,
    notification_order: std::collections::VecDeque<Uuid>,
    last_typing: Option<(Scope, std::time::Instant)>,
}
impl Worker {
    fn reset_notifications(&mut self) {
        self.replay_barrier = None;
        self.notified_messages.clear();
        self.notification_order.clear();
    }
    fn new(api: Arc<ApiClient>, notify: Arc<dyn Fn(Update) + Send + Sync>) -> Self {
        Self {
            api,
            state: Workspace::default(),
            notify,
            drafts: HashMap::new(),
            pending: HashMap::new(),
            dialog: Dialog::default(),
            selected_message: None,
            rtc_cancel: CancellationToken::new(),
            ws_commands: None,
            ws_task: None,
            joined_call: None,
            call_intent: None,
            replay_barrier: None,
            notified_messages: Default::default(),
            notification_order: Default::default(),
            last_typing: None,
        }
    }
    fn publish(&self) {
        (self.notify)(Update::Workspace(Box::new(self.state.clone())))
    }
    fn error(&mut self, error: ApiError) {
        if error.code != "cancelled" {
            self.state.error = error.message;
            self.publish();
        }
    }
    fn dialog(&mut self, dialog: Dialog) {
        self.dialog = dialog.clone();
        (self.notify)(Update::Dialog(dialog))
    }
    async fn run(mut self, mut commands: mpsc::Receiver<Command>) {
        let (events, mut receiver) = mpsc::channel(128);
        let mut expiry = tokio::time::interval(std::time::Duration::from_secs(1));
        expiry.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                command=commands.recv()=>{let Some(command)=command else{break};if matches!(command,Command::Shutdown){break}
                    let block_ui=!matches!(command,Command::Draft(_)|Command::CancelReply|Command::AttachmentReady{..});
                    self.state.busy=block_ui;if block_ui{self.publish();}let result=self.command(command,events.clone()).await;self.state.busy=false;
                    if let Err(error)=result{self.error(error)}self.sync_session();self.publish();
                },
                event=receiver.recv()=>{if let Some(event)=event{self.event(event).await;self.sync_session();self.publish()}},
                _=expiry.tick(),if !self.state.typing.is_empty()||self.last_typing.is_some()=>{
                    self.state.typing.retain(|_,time|Utc::now().signed_duration_since(*time).num_seconds()<8);
                    if self.last_typing.is_some_and(|(_,time)|time.elapsed()>std::time::Duration::from_secs(8)){self.stop_typing();}
                    self.publish();
                },
            }
        }
        self.rtc_cancel.cancel();
        if let Some(task) = self.ws_task.take() {
            let _ = task.await;
        }
    }
    fn sync_session(&mut self) {
        if self.state.user.is_some() && self.state.epoch != self.api.epoch() {
            self.reset_notifications();
            self.rtc_cancel.cancel();
            self.state = Workspace {
                epoch: self.api.epoch(),
                error: "Session ended. Sign in again.".into(),
                ..Default::default()
            };
            self.drafts.clear();
            self.pending.clear();
            self.joined_call = None;
            self.call_intent = None;
            self.last_typing = None;
        }
    }
    async fn command(
        &mut self,
        command: Command,
        events: mpsc::Sender<realtime::Event>,
    ) -> Result<(), ApiError> {
        match command {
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
                self.reset_notifications();
                self.rtc_cancel.cancel();
                let result = self.api.logout(all).await;
                self.state = Workspace::default();
                self.drafts.clear();
                self.pending.clear();
                self.joined_call = None;
                self.call_intent = None;
                (self.notify)(Update::CloseDialog);
                result?
            }
            Command::SessionCleared => {
                self.reset_notifications();
                self.rtc_cancel.cancel();
                self.state = Workspace::default();
                self.drafts.clear();
                self.pending.clear();
                self.joined_call = None;
                self.call_intent = None;
                self.last_typing = None;
                (self.notify)(Update::CloseDialog);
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
                self.state.history_focus = None;
                self.save_draft();
                self.state.server = server;
                self.state.scope = None;
                self.state.messages.clear();
                self.state.channels.clear();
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
                    self.state.channels = channels.items;
                    self.state.channels.sort_by_key(|c| c.position);
                    self.state.members = members
                        .items
                        .into_iter()
                        .filter_map(|item| serde_json::from_value(item["user"].clone()).ok())
                        .collect();
                    for user in &self.state.members {
                        self.state.profiles.insert(user.id, user.clone());
                    }
                }
            }
            Command::SelectScope(scope) => {
                self.state.history_focus = None;
                self.stop_typing();
                self.save_draft();
                self.state.scope = Some(scope);
                self.state.typing.clear();
                self.state.unread.remove(&scope);
                self.state.reply = None;
                self.state.uploads.clear();
                self.state.draft = self
                    .state
                    .user
                    .as_ref()
                    .and_then(|user| self.drafts.get(&(user.id, scope)))
                    .cloned()
                    .unwrap_or_default();
                self.messages(false).await?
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
                self.state.draft.clear();
                self.state.reply = None;
                self.state.uploads.clear();
                self.save_draft();
                self.stop_typing();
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
            Command::DialogAction {
                action,
                field,
                second,
            } => self.dialog_action(&action, &field, &second).await?,
            Command::DialogRow(id) => self.dialog_row(id).await?,
            Command::CancelReply => self.state.reply = None,
            Command::Shutdown => {}
            Command::AttachmentReady {
                upload,
                scope,
                epoch,
            } => {
                if self.state.epoch == epoch
                    && self.state.scope == Some(scope)
                    && self.state.uploads.len() < 10
                    && !self.state.uploads.contains(&upload)
                {
                    self.state.uploads.push(upload);
                }
            }
        }
        Ok(())
    }
    async fn session(
        &mut self,
        user: User,
        events: mpsc::Sender<realtime::Event>,
    ) -> Result<(), ApiError> {
        self.rtc_cancel.cancel();
        if let Some(task) = self.ws_task.take() {
            task.abort();
        }
        self.state = Workspace {
            epoch: self.api.epoch(),
            user: Some(user.clone()),
            ..Workspace::default()
        };
        self.state.profiles.insert(user.id, user);
        self.joined_call = None;
        self.call_intent = None;
        self.replay_barrier = None;
        self.notified_messages.clear();
        self.notification_order.clear();
        self.state.error = self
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
        if let Some(server) = self.state.server {
            let channels: Page<Channel> =
                self.api.get(&format!("servers/{server}/channels")).await?;
            self.state.channels = channels.items;
            self.state.channels.sort_by_key(|channel| channel.position);
            self.state.capabilities = self
                .api
                .get(&format!("servers/{server}/capabilities"))
                .await?;
        }
        for user in self.state.friends.iter().chain(
            self.state
                .conversations
                .iter()
                .flat_map(|c| &c.participants),
        ) {
            self.state.profiles.insert(user.id, user.clone());
        }
        Ok(())
    }
    fn save_draft(&mut self) {
        if let (Some(user), Some(scope)) = (&self.state.user, self.state.scope) {
            if self.drafts.len() >= 100
                && !self.drafts.contains_key(&(user.id, scope))
                && let Some(key) = self.drafts.keys().next().copied()
            {
                self.drafts.remove(&key);
            }
            self.drafts
                .insert((user.id, scope), self.state.draft.clone());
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
        if let Some(last) = self.state.messages.last() {
            let _: Value = self
                .api
                .mutate(
                    reqwest::Method::PUT,
                    &format!("{}/read-state", scope.path()),
                    Some(json!({"last_read_message_id":last.id})),
                )
                .await?;
        }
        Ok(())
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
                                    (self.notify)(Update::Notification {
                                        epoch: self.state.epoch,
                                        message: message.id,
                                    });
                                }
                                let current = self.state.scope.is_some_and(|scope| {
                                    message.channel_id == Some(scope.id())
                                        || message.direct_conversation_id == Some(scope.id())
                                });
                                if !current
                                    && event.kind == "message.created"
                                    && let Some(scope) =
                                        message.channel_id.map(Scope::Channel).or_else(|| {
                                            message.direct_conversation_id.map(Scope::Conversation)
                                        })
                                {
                                    let count = self.state.unread.entry(scope).or_default();
                                    *count = count.saturating_add(1);
                                }
                                if current && let Err(error) = self.merge(message).await {
                                    self.error(error)
                                }
                            }
                            Err(error) => self.error(error),
                        }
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
                            (self.notify)(Update::Media {
                                action: "join".into(),
                                id: call.conversation_id,
                                kind: "direct_call".into(),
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
                    && let Err(error) = self.bootstrap().await
                {
                    self.error(error)
                }
            }
        }
    }
    async fn action(&mut self, action: &str) -> Result<(), ApiError> {
        match action {
            "latest-messages" => {
                self.state.history_focus = None;
                self.messages(false).await?;
            }
            "friends" => self.bootstrap().await?,
            "requests" => {
                let page: Page<Value> = self.api.get("friends/requests").await?;
                self.dialog(Dialog {
                    title: "Friend requests".into(),
                    kind: "requests".into(),
                    rows: page.items,
                    ..Default::default()
                })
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
                        field_label: "Text or attachment filename".into(),
                        actions: vec!["Search".into()],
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
                        (self.notify)(Update::Media {
                            action: "join".into(),
                            id: call.conversation_id,
                            kind: "direct_call".into(),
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
                        actions: if endpoint == "invites" {
                            vec!["Create invite".into()]
                        } else if endpoint == "roles"
                            && self.state.capabilities["manage_roles"] == true
                        {
                            vec!["Create role".into()]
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
                    second: match action {
                        "Create voice channel" => "voice",
                        "Create category" => "category",
                        _ => "text",
                    }
                    .into(),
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
            "uploads" => {}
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
                    self.state.server = None;
                    self.state.scope = Some(Scope::Conversation(conversation.id));
                    self.messages(false).await?;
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
        self.selected_message = Some(id);
        if action == "menu" {
            let Some(message) = self.state.messages.iter().find(|m| m.id == id) else {
                return Ok(());
            };
            let mut actions = vec![
                "Reply".into(),
                if message.is_pinned { "Unpin" } else { "Pin" }.into(),
                "React".into(),
            ];
            if message.author_id == self.state.user.as_ref().map(|u| u.id) {
                actions.extend(["Edit".into(), "Delete".into()]);
            }
            for attachment in &message.attachments {
                actions.push(format!("Open {}", attachment.filename));
            }
            self.dialog(Dialog {
                title: "Message actions".into(),
                kind: "message".into(),
                actions,
                ..Default::default()
            });
        }
        Ok(())
    }
    async fn dialog_action(
        &mut self,
        action: &str,
        field: &str,
        second: &str,
    ) -> Result<(), ApiError> {
        match (self.dialog.kind.as_str(), action) {
            ("roles", "Create role") => {
                self.dialog(Dialog {
                    title: "Create role".into(),
                    kind: "create-role".into(),
                    field_label: "Role name".into(),
                    second_label: "Permission bitmask (integer)".into(),
                    second: "0".into(),
                    actions: vec!["Save role".into()],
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
                "Kick" | "Ban" | "Timeout 10 minutes" | "Clear timeout" | "Save nickname"
                | "Assign role" | "Remove role",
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
                    "Assign role" | "Remove role" => {
                        let role = field
                            .parse::<Uuid>()
                            .map_err(|_| ApiError::local("role", "Enter a valid role ID"))?;
                        (
                            if action == "Assign role" {
                                reqwest::Method::PUT
                            } else {
                                reqwest::Method::DELETE
                            },
                            format!("{base}/roles/{role}"),
                            None,
                        )
                    }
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
                let page: Page<Value> = self
                    .api
                    .get(&format!(
                        "users/search?q={}",
                        percent_encoding::utf8_percent_encode(
                            field,
                            percent_encoding::NON_ALPHANUMERIC
                        )
                    ))
                    .await?;
                self.dialog.rows = page.items;
                (self.notify)(Update::Dialog(self.dialog.clone()));
                return Ok(());
            }
            ("search", "Search") => {
                let scope = self
                    .state
                    .scope
                    .ok_or_else(|| ApiError::local("scope", "Select a conversation first"))?;
                let path = format!(
                    "messages/search?q={}&{}={}",
                    percent_encoding::utf8_percent_encode(
                        field,
                        percent_encoding::NON_ALPHANUMERIC
                    ),
                    if matches!(scope, Scope::Channel(_)) {
                        "channel_id"
                    } else {
                        "conversation_id"
                    },
                    scope.id()
                );
                let page: Page<Value> = self.api.get(&path).await?;
                self.dialog.rows = page.items;
                (self.notify)(Update::Dialog(self.dialog.clone()));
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
                    self.state.scope = Some(Scope::Conversation(conversation.id));
                    self.messages(false).await?
                }
            }
            ("person", "Add friend") => {
                if let Some(id) = self.selected_message {
                    let _: Value = self
                        .api
                        .mutate(
                            reqwest::Method::POST,
                            "friends/requests",
                            Some(json!({"recipient_id":id})),
                        )
                        .await?;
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
                            Some(json!({"name":field,"type":self.dialog.second})),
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
            ("request-command", "Accept" | "Decline") => {
                if let Some(id) = self.selected_message {
                    let _: Value = self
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
                        .await?;
                    self.bootstrap().await?;
                }
            }
            ("message", "Edit" | "React") => {
                if let Some(id) = self.selected_message {
                    let content = self
                        .state
                        .messages
                        .iter()
                        .find(|m| m.id == id)
                        .and_then(|m| m.content.clone())
                        .unwrap_or_default();
                    self.dialog(Dialog {
                        title: action.into(),
                        kind: if action == "Edit" {
                            "edit-message"
                        } else {
                            "react-message"
                        }
                        .into(),
                        field_label: if action == "Edit" { "Message" } else { "Emoji" }.into(),
                        field: if action == "Edit" {
                            content
                        } else {
                            String::new()
                        },
                        actions: vec!["Save".into()],
                        ..Default::default()
                    });
                    return Ok(());
                }
            }
            ("message", "Delete") => {
                if let Some(id) = self.selected_message {
                    let _: Value = self
                        .api
                        .mutate(reqwest::Method::DELETE, &format!("messages/{id}"), None)
                        .await?;
                    self.messages(false).await?
                }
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
                self.dialog(Dialog {
                    title: format!("Role {}", id),
                    kind: "edit-role".into(),
                    field_label: "Role name".into(),
                    field: row["name"].as_str().unwrap_or_default().into(),
                    second_label: "Permission bitmask".into(),
                    second: row["permissions"].as_u64().unwrap_or_default().to_string(),
                    actions: if self.state.capabilities["manage_roles"] == true {
                        vec!["Save role".into(), "Delete role".into()]
                    } else {
                        Vec::new()
                    },
                    ..Default::default()
                });
                return Ok(());
            }
            "members" => {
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
                    title: "Member actions".into(),
                    kind: "member-command".into(),
                    field_label: "Nickname or role ID for assignment".into(),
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
                self.selected_message = row["user_id"]
                    .as_str()
                    .and_then(|id| id.parse().ok())
                    .or(Some(id));
                self.dialog(Dialog {
                    title: "Server ban".into(),
                    kind: "ban-command".into(),
                    second_label: "Reason".into(),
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
                let _: Value = self
                    .api
                    .mutate(
                        reqwest::Method::POST,
                        "friends/requests",
                        Some(json!({"recipient_id":id})),
                    )
                    .await?;
                self.bootstrap().await?;
            }
            "requests" => {
                self.selected_message = Some(id);
                self.dialog(Dialog {
                    title: "Friend request".into(),
                    kind: "request-command".into(),
                    actions: vec!["Accept".into(), "Decline".into()],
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

    async fn reveal_message(&mut self, id: Uuid) -> Result<(), ApiError> {
        let message: Message = self.api.get(&format!("messages/{id}")).await?;
        let scope = message
            .channel_id
            .map(Scope::Channel)
            .or_else(|| message.direct_conversation_id.map(Scope::Conversation))
            .ok_or_else(|| ApiError::local("scope", "The message has no conversation"))?;
        if self.state.scope != Some(scope) {
            if !self.state.uploads.is_empty() {
                return Err(ApiError::local(
                    "draft",
                    "Send or remove the current attachments before opening another conversation",
                ));
            }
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
                .and_then(|user| self.drafts.get(&(user.id, scope)))
                .cloned()
                .unwrap_or_default();
            self.bootstrap().await?;
        }
        if !self.state.messages.iter().any(|row| row.id == id) {
            self.state.messages.clear();
            self.state.next_cursor = None;
        }
        self.merge(message).await?;
        self.state.history_focus = Some(id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::{endpoints::Endpoints, vault::MemoryVault};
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
                .filter(|update| matches!(update,Update::Media{action,..}if action=="join"))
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
