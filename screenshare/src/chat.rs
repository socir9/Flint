//! Chat state and UI adapter. `ChatBackend` is the boundary for a future transport.
//! The demo backend owns local data only; no messages or files are transmitted.
use crate::{AppWindow, ChatContact, ChatMessage};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
#[cfg(not(any(windows, target_os = "android")))]
use std::process::Command;
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    rc::Rc,
    time::Instant,
};
#[cfg(not(target_os = "android"))]
#[path = "audio.rs"]
pub mod audio;
#[cfg(target_os = "android")]
#[path = "../android/src/mobile_audio.rs"]
pub mod audio;
#[path = "capture_settings.rs"]
pub mod capture_settings;
#[cfg(not(target_os = "android"))]
#[path = "downloads.rs"]
pub mod downloads;
#[cfg(target_os = "android")]
#[path = "../android/src/mobile_downloads.rs"]
pub mod downloads;
#[path = "emoji.rs"]
pub mod emoji;
#[cfg(not(target_os = "android"))]
#[path = "media.rs"]
pub mod media;
#[cfg(target_os = "android")]
#[path = "../android/src/mobile_media.rs"]
pub mod media;
#[path = "thumbnail_ui.rs"]
pub mod thumbnail_ui;
pub use capture_settings::CaptureSettings;
#[path = "chat/conversation.rs"]
mod conversation;
#[path = "chat/avatar_cache.rs"]
mod avatar_cache;
#[cfg(not(target_os = "android"))]
#[path = "chat/history_window.rs"]
mod history_window;
#[cfg(not(target_os = "android"))]
#[path = "chat/browse.rs"]
pub mod browse;
pub use capture_settings::{AudioSettings, CameraSettings};

#[derive(Clone, Debug, Default)]
pub struct StreamDiagnostics {
    pub ping_ms: Option<u64>,
    pub packets_sent: Option<u64>,
    pub packets_lost: Option<u64>,
    pub bitrate_bps: Option<u64>,
    pub frames_per_second: Option<f32>,
    pub native: Option<screenshare::media_stats::MediaStats>,
}
impl StreamDiagnostics {
    fn label(&self) -> String {
        if let Some(native) = &self.native {
            return native.label();
        }
        let number = |n: Option<u64>| n.map(|v| v.to_string()).unwrap_or("—".into());
        format!(
            "Ping: {} ms · Packets: {} · Lost: {}\nBitrate: {} · FPS: {}",
            number(self.ping_ms),
            number(self.packets_sent),
            number(self.packets_lost),
            self.bitrate_bps
                .map(|v| format!("{:.2} Mbps", v as f64 / 1_000_000.0))
                .unwrap_or("—".into()),
            self.frames_per_second
                .map(|v| format!("{v:.1}"))
                .unwrap_or("—".into())
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Presence {
    Online,
    Away,
    Busy,
    Offline,
    Unknown,
}
impl Presence {
    fn label(&self) -> &'static str {
        match self {
            Self::Online => "online",
            Self::Away => "away",
            Self::Busy => "busy",
            Self::Offline => "offline",
            Self::Unknown => "unknown",
        }
    }
}
#[derive(Clone, Debug)]
pub struct Contact {
    pub id: String,
    pub name: String,
    pub presence: Presence,
    pub avatar: usize,
    pub avatar_path: Option<PathBuf>,
    pub unread: usize,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attachment {
    #[cfg(target_os = "android")]
    pub import_lease: Option<std::sync::Arc<crate::import_lease::ImportLease>>,
    pub path: PathBuf,
    pub name: String,
    pub bytes: u64,
    pub mime: String,
}
impl Attachment {
    pub fn from_path(path: PathBuf) -> Result<Self, String> {
        #[cfg(target_os = "android")]
        let import_lease = {
            let imports = crate::import_lease::root()?;
            if path.starts_with(&imports) {
                Some(crate::import_lease::ImportLease::claim(&path)?)
            } else {
                None
            }
        };
        let metadata = std::fs::metadata(&path).map_err(|_| "That file is no longer available.")?;
        if !metadata.is_file() {
            return Err("Choose a file, rather than a folder.".into());
        }
        let name = path
            .file_name()
            .ok_or("Choose a file with a name.")?
            .to_string_lossy()
            .into_owned();
        Ok(Self {
            #[cfg(target_os = "android")]
            import_lease,
            path,
            name,
            bytes: metadata.len(),
            mime: String::new(),
        })
    }
    fn preview_kind(&self) -> &'static str {
        let named = screenshare::media_types::filename(Path::new(&self.name));
        if named != "file" { named }
        else if screenshare::media_types::mime(&self.mime) != "file" { screenshare::media_types::mime(&self.mime) }
        else if !self.path.as_os_str().is_empty() { media::kind(&self.path) }
        else { "file" }
    }
    fn size_label(&self) -> String {
        if self.bytes < 1024 {
            format!("{} B", self.bytes)
        } else if self.bytes < 1024 * 1024 {
            format!("{:.1} KB", self.bytes as f64 / 1024.0)
        } else {
            format!("{:.1} MB", self.bytes as f64 / (1024.0 * 1024.0))
        }
    }
}
#[derive(Clone, Debug)]
pub struct Message {
    pub id: i32,
    pub conversation: String,
    pub author: String,
    pub body: String,
    pub time: String,
    pub sent_at: Option<i64>,
    pub outgoing: bool,
    pub edited: bool,
    pub attachment: Option<Attachment>,
}

#[cfg(not(target_os = "android"))]
fn notification_preview(message: &Message) -> (slint::SharedString, slint::SharedString) {
    fn line(text: &str, limit: usize, fallback: &str) -> slint::SharedString {
        let mut chars = text.trim().chars().map(|c| if c.is_control() { ' ' } else { c });
        let mut preview: String = chars.by_ref().take(limit).collect();
        if chars.next().is_some() {
            preview.push('…');
        }
        let preview = preview.trim();
        if preview.is_empty() { fallback.into() } else { preview.into() }
    }
    let fallback = if message.attachment.is_some() { "Attachment" } else { "Message" };
    (line(&message.author, 80, "Flint"), line(&message.body, 240, fallback))
}

fn same_message_group(first: &Message, current: &Message) -> bool {
    if first.conversation != current.conversation
        || first.outgoing != current.outgoing
        || first.author != current.author
    {
        return false;
    }
    match (first.sent_at, current.sent_at) {
        (Some(before), Some(after)) => after
            .checked_sub(before)
            .is_some_and(|seconds| (0..=300).contains(&seconds)),
        (None, None) => {
            let minutes = |label: &str| {
                let (hour, minute) = label.split_once(':')?;
                let hour = hour.parse::<i64>().ok()?;
                let minute = minute.parse::<i64>().ok()?;
                (hour < 24 && minute < 60).then_some(hour * 60 + minute)
            };
            minutes(&first.time)
                .zip(minutes(&current.time))
                .is_some_and(|(before, after)| (0..=5).contains(&(after - before)))
        }
        _ => false,
    }
}

fn grouped_within_five_minutes(group_start: &mut Option<Message>, current: &Message) -> bool {
    let grouped = group_start
        .as_ref()
        .is_some_and(|first| same_message_group(first, current));
    if !grouped {
        *group_start = Some(current.clone());
    }
    grouped
}

#[cfg(test)]
mod message_group_tests {
    use super::{grouped_within_five_minutes, same_message_group, Message};

    fn message(author: &str, time: &str, sent_at: Option<i64>) -> Message {
        Message {
            id: 1,
            conversation: "chat".into(),
            author: author.into(),
            body: "hello".into(),
            time: time.into(),
            sent_at,
            outgoing: false,
            edited: false,
            attachment: None,
        }
    }

    #[test]
    fn consecutive_messages_group_for_five_minutes_only() {
        let first = message("alex", "23:58", Some(86_280));
        assert!(same_message_group(&first, &message("alex", "00:03", Some(86_580))));
        assert!(!same_message_group(&first, &message("alex", "00:03", Some(86_581))));
        assert!(!same_message_group(&first, &message("alex", "23:57", Some(86_279))));
        assert!(!same_message_group(&first, &message("mika", "00:00", Some(86_400))));
        assert!(!same_message_group(&first, &message("alex", "23:59", Some(172_740))));

        let demo = message("alex", "10:54", None);
        assert!(same_message_group(&demo, &message("alex", "10:59", None)));
        assert!(!same_message_group(&demo, &message("alex", "11:00", None)));

        let mut group_start = None;
        assert!(!grouped_within_five_minutes(&mut group_start, &message("alex", "10:00", Some(0))));
        assert!(grouped_within_five_minutes(&mut group_start, &message("alex", "10:04", Some(240))));
        assert!(!grouped_within_five_minutes(&mut group_start, &message("alex", "10:06", Some(360))));
        assert!(grouped_within_five_minutes(&mut group_start, &message("alex", "10:07", Some(420))));
    }
}

/// Events accepted from a future network worker. The UI thread applies them.
#[derive(Clone, Debug)]
pub enum ChatEvent {
    DeliveryChanged,
    TypingChanged {
        contact_id: String,
        typing: bool,
    },
    MessagesRead {
        conversation: String,
        message_ids: Vec<i32>,
    },
    CallFailed {
        conversation: String,
        error: String,
    },
    ProfileImageShared(Result<(), String>),
    FriendRequests(Vec<Contact>),
    OwnProfileImages { avatar: Option<PathBuf>, banner: Option<PathBuf>, clear_missing: bool, image_intents: [u64; 2] },
    PeerProfileChanged { contact: String },
    PublicProfile {
        contact: String, request: i32, user: String, name: String, bio: String,
        status: String, style: i32, primary: String, secondary: String,
        avatar: Option<PathBuf>, banner: Option<PathBuf>,
    },
    PublicProfileFailed { contact: String, request: i32, error: String },
    Reset,
    OlderPage {
        conversation: String,
        messages: Vec<Message>,
    },
    Snapshot {
        contacts: Vec<Contact>,
        messages: Vec<Message>,
    },
    Failure(String),
    TransferProgress(String),
    AttachmentReady {
        conversation: String,
        id: i32,
        index: i32,
    },
    AttachmentFailed {
        conversation: String,
        id: i32,
        index: i32,
        error: String,
    },
    EditFailed {
        conversation: String,
        id: i32,
        body: String,
        error: String,
    },
    CaptureFailed(String),
    IncomingCall {
        conversation: String,
        call_id: String,
        caller: String,
        expires_at: chrono::DateTime<chrono::Utc>,
    },
    CallInvitationClosed {
        call_id: String,
    },
    CallEnded {
        conversation: String,
    },
    SendFailed {
        conversation: String,
        body: String,
        attachment: Option<Attachment>,
        error: String,
    },
    MessageUpsert(Message),
    MessageDeleted {
        conversation: String,
        id: i32,
    },
    PresenceChanged {
        contact_id: String,
        presence: Presence,
    },
    UnreadChanged {
        contact_id: String,
        unread: usize,
    },
    ContactUpsert(Contact),
}

/// Preserve the entered identifier/link for resolution by a real service.
#[derive(Clone, Debug)]
pub enum FriendRequest {
    Username(String),
    Link(String),
}

/// Replace this implementation when connecting a service. Stable IDs identify
/// conversations/messages independently of the order of displayed rows.
/// Methods must not block the UI: network adapters should cache snapshots and
/// dispatch results/incoming events to the Slint event loop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallSnapshot {
    pub connected: bool,
    pub accepted: bool,
    pub elapsed_seconds: u64,
    pub remote_sharing: bool,
    pub screen_error: String,
}
fn demo_call_snapshot(contact: &str, elapsed: std::time::Duration) -> CallSnapshot {
    let connected = contact != "mika" && elapsed.as_secs() >= 2;
    let remote_sharing = contact == "ren" && elapsed.as_secs() >= 3;
    CallSnapshot {
        accepted: connected,
        connected,
        elapsed_seconds: if connected { elapsed.as_secs() - 2 } else { 0 },
        remote_sharing,
        screen_error: if remote_sharing {
            "Issue with screenshare. Please contact support.".into()
        } else {
            String::new()
        },
    }
}
fn capture_pending_or_active(phase: &str) -> bool {
    matches!(phase, "requested" | "starting" | "active")
}
fn capture_phase_label(phase: &str) -> &str {
    match phase {
        "requested" => "permission/request pending",
        "starting" => "starting",
        "active" => "active",
        "stopping" => "stopping",
        "failed" => "failed — retry after checking permissions",
        _ => "off",
    }
}
fn call_duration(seconds: u64) -> String {
    if seconds >= 3600 {
        format!(
            "{:02}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        )
    } else {
        format!("{:02}:{:02}", seconds / 60, seconds % 60)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Reaction {
    pub emoji: String,
    pub count: i32,
    pub own: bool,
}
pub trait ChatBackend {
    fn resumed_call(&self) -> Option<(String, bool, bool)> {
        None
    }
    #[cfg(not(target_os = "android"))]
    fn search_chat(&self, query: browse::Query) -> Result<browse::SearchReceiver, String> {
        Ok(browse::search_loaded(self, query))
    }
    #[cfg(not(target_os = "android"))]
    fn preload_attachment(&self, _conversation: &str, _id: i32, _index: i32) -> bool {
        false
    }
    #[cfg(not(target_os = "android"))]
    fn browse_preview(
        &self,
        conversation: &str,
        key: &str,
        index: usize,
        _kind: &str,
        cancel: tokio_util::sync::CancellationToken,
    ) -> Option<browse::PreviewReceiver> {
        let id = self.resolve_message_key(conversation, key)?;
        let file = self.attachments(conversation, id).into_iter().nth(index)?;
        browse::local_preview(file, cancel)
    }
    #[cfg(not(target_os = "android"))]
    fn message_key(&self, _conversation: &str, id: i32) -> Option<String> { Some(id.to_string()) }
    #[cfg(not(target_os = "android"))]
    fn resolve_message_key(&self, _conversation: &str, key: &str) -> Option<i32> { key.parse().ok() }
    #[cfg(not(target_os = "android"))]
    fn reply_key(&self, conversation: &str, id: i32) -> Option<String> {
        self.reply_to(conversation, id).and_then(|reply| self.message_key(conversation, reply))
    }
    fn message_delivered(&self, _conversation: &str, _id: i32) -> bool {
        false
    }
    fn peer_read_at(&self, _conversation: &str) -> Option<chrono::DateTime<chrono::Utc>> {
        None
    }
    fn message_read(&self, _conversation: &str, _id: i32) -> bool {
        false
    }
    fn set_typing(&mut self, _conversation: &str, _typing: bool) -> Result<(), String> {
        Ok(())
    }
    fn reply_to(&self, _conversation: &str, _id: i32) -> Option<i32> {
        None
    }
    fn pending_reply(&self, _conversation: &str) -> Option<i32> {
        None
    }
    fn send_many_reply(
        &mut self,
        conversation: &str,
        body: &str,
        files: Vec<Attachment>,
        reply_to: Option<i32>,
    ) -> Result<(), String> {
        if reply_to.is_some() {
            return Err("Replies are unavailable in this adapter.".into());
        }
        self.send_many(conversation, body, files)
    }
    fn view_profile(&mut self, _contact: &str, _request: i32) -> Result<(), String> {
        Err("Public profiles require a connected account.".into())
    }
    fn load_older(&mut self, _conversation: &str) -> Result<(), String> {
        Ok(())
    }
    fn has_older(&self, _conversation: &str) -> bool {
        false
    }
    fn load_latest(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn attachments(&self, conversation: &str, id: i32) -> Vec<Attachment> {
        self.messages(conversation)
            .into_iter()
            .find(|m| m.id == id)
            .and_then(|m| m.attachment)
            .into_iter()
            .collect()
    }
    fn additional_attachments(&self, conversation: &str, id: i32) -> Vec<Attachment> {
        self.attachments(conversation, id).into_iter().skip(1).collect()
    }
    /// A streaming source is separate from attachment paths used by Save.
    fn play_attachment(&mut self, _conversation: &str, _id: i32, _index: i32) -> Result<Option<String>, String> {
        Ok(None)
    }
    fn playback_state(&mut self, _path: &str, _paused: bool, _completed: bool) -> bool { true }
    fn send_many(
        &mut self,
        conversation: &str,
        body: &str,
        files: Vec<Attachment>,
    ) -> Result<(), String> {
        if files.len() > 1 {
            return Err("This adapter supports one attachment.".into());
        }
        self.send(conversation, body, files.into_iter().next())
    }
    fn pending_extras(&self, _conversation: &str) -> Vec<Attachment> {
        vec![]
    }
    fn pending_attachments(&self, _conversation: &str) -> Vec<Attachment> {
        vec![]
    }
    fn cancel_send(&mut self, _conversation: &str) -> Result<(), String> {
        Err("No active upload.".into())
    }
    fn reactions(&self, _conversation: &str, _id: i32) -> Vec<Reaction> {
        vec![]
    }
    fn toggle_reaction(
        &mut self,
        _conversation: &str,
        _id: i32,
        _emoji: &str,
    ) -> Result<(), String> {
        Err("Reactions are unavailable in this adapter.".into())
    }

    fn transfers_active(&self, conversation: &str) -> bool {
        self.is_sending(conversation)
    }
    fn is_sending(&self, _conversation: &str) -> bool {
        false
    }
    fn can_discard_send(&self, _conversation: &str) -> bool {
        false
    }
    fn discard_send(&mut self, _conversation: &str) -> Result<(), String> {
        Err("No failed send to discard.".into())
    }
    fn poll_events(&mut self) -> Vec<ChatEvent> {
        Vec::new()
    }
    fn apply_event(&mut self, event: ChatEvent) -> Result<(), String>;
    fn contacts(&self) -> Vec<Contact>;
    fn respond_friend(&mut self, _id: &str, _accept: bool) -> Result<(), String> { Err("Friend requests unavailable.".into()) }
    /// Queue a call for this stable contact ID; return immediately.
    fn start_call(&mut self, _contact: &str) -> Result<(), String> {
        Err("Calling is not connected yet. A call service is needed to start this call.".into())
    }
    /// Native capture state, confirmed by the owning media SDK. Desktop keeps its existing path.
    fn local_capture_phases(&self) -> Option<(String, String)> {
        None
    }
    fn local_screen_audio_active(&self) -> bool {
        false
    }
    /// Return cached call state without blocking the UI.
    fn call_snapshot(&self, _contact: &str) -> Option<CallSnapshot> {
        None
    }
    /// Queue local capture and transmission using this complete settings snapshot.
    fn start_screen_share(
        &mut self,
        _contact: &str,
        _settings: CaptureSettings,
    ) -> Result<(), String> {
        Err("Screen sharing is not connected to a capture/transport backend yet.".into())
    }
    fn stop_screen_share(&mut self, _contact: &str) -> Result<(), String> {
        Err("Screen sharing is not connected to a capture/transport backend yet.".into())
    }
    /// Cached outgoing video frame for local preview; no capture on the UI thread.
    fn local_screen_preview(&self, _contact: &str) -> Option<slint::Image> {
        None
    }
    fn local_screen_preview_status(&self, _contact: &str) -> String {
        "Waiting for your screen preview…".into()
    }
    fn stream_diagnostics(&self, _contact: &str) -> StreamDiagnostics {
        StreamDiagnostics::default()
    }
    #[cfg(not(target_os = "android"))]
    fn microphone_monitor(&self) -> Option<screenshare::microphone::Monitor> {
        None
    }
    fn set_audio_settings(
        &mut self,
        _contact: &str,
        _settings: AudioSettings,
    ) -> Result<(), String> {
        Ok(())
    }
    fn set_camera(
        &mut self,
        _contact: &str,
        _settings: Option<CameraSettings>,
    ) -> Result<(), String> {
        Err("Camera capture is not connected to a call backend yet.".into())
    }
    /// Queue independent receive gains, normalized to 0..1.
    fn set_call_volumes(
        &mut self,
        _contact: &str,
        _screen: f32,
        _voice: f32,
    ) -> Result<(), String> {
        Ok(())
    }
    /// Apply the screen-audio toggle to a running share.
    fn set_screen_audio(
        &mut self,
        _contact: &str,
        _enabled: bool,
        _bitrate: u64,
    ) -> Result<(), String> {
        Ok(())
    }
    fn answer_call(&mut self, _contact: &str, _call_id: &str, _accept: bool) -> Result<(), String> {
        Err("This incoming call is no longer available.".into())
    }
    /// Cancel ringing or hang up an established call.
    fn end_call(&mut self, _contact: &str) -> Result<(), String> {
        Ok(())
    }
    fn messages(&self, conversation: &str) -> Vec<Message>;
    fn mark_read(&mut self, conversation: &str);
    fn add_contact(&mut self, name: &str) -> Result<String, String>;
    fn add_friend(&mut self, request: FriendRequest) -> Result<String, String>;
    fn send(
        &mut self,
        conversation: &str,
        body: &str,
        attachment: Option<Attachment>,
    ) -> Result<(), String>;
    fn edit(&mut self, conversation: &str, id: i32, body: &str) -> Result<(), String>;
    fn delete(&mut self, conversation: &str, id: i32) -> Result<(), String>;
}

pub struct DemoBackend {
    contacts: Vec<Contact>,
    messages: Vec<Message>,
    replies: HashMap<(String, i32), i32>,
    reactions: HashMap<(String, i32), Vec<Reaction>>,
    next_id: i32,
    active_call: Option<String>,
    incoming_call: Option<(String, String)>,
    call_started: Option<Instant>,
    pub sharing_settings: Option<CaptureSettings>,
    camera_settings: Option<CameraSettings>,
    audio_settings: AudioSettings,
}
impl DemoBackend {
    pub fn new() -> Self {
        let contacts = [
            ("alex", Presence::Online, 0),
            ("mika", Presence::Busy, 1),
            ("ren", Presence::Online, 2),
            ("kai", Presence::Offline, 3),
        ]
        .into_iter()
        .map(|(name, presence, avatar)| Contact {
            id: name.into(),
            name: name.into(),
            presence,
            avatar,
            avatar_path: None,
            unread: 0,
        })
        .collect();
        let samples = [
            (
                "alex",
                false,
                "yo can you share your screen real quick?",
                "12:14",
            ),
            ("alex", true, "sure, one sec", "12:15"),
            ("alex", false, "i need to see that too", "12:15"),
            ("alex", true, "sharing now", "12:16"),
            ("alex", false, "looks good", "12:17"),
            ("alex", false, "can you zoom in a bit?", "12:17"),
            (
                "mika",
                false,
                "Hey! Are you free for a quick walkthrough?",
                "11:42",
            ),
            (
                "mika",
                true,
                "Absolutely. Send me what you're working on.",
                "11:43",
            ),
            ("ren", false, "The new design looks great 👀", "10:30"),
            (
                "ren",
                true,
                "Thanks! I'll show you the latest version.",
                "10:32",
            ),
            ("kai", false, "Let's catch up later today.", "09:18"),
        ];
        let messages = samples
            .into_iter()
            .enumerate()
            .map(|(i, (contact, outgoing, body, time))| Message {
                id: i as i32 + 1,
                conversation: contact.into(),
                author: if outgoing { "You" } else { contact }.into(),
                body: body.into(),
                time: time.into(),
                sent_at: None,
                outgoing,
                edited: false,
                attachment: None,
            })
            .collect();
        Self {
            contacts,
            messages,
            next_id: 12,
            active_call: None,
            incoming_call: None,
            call_started: None,
            sharing_settings: None,
            camera_settings: None,
            audio_settings: AudioSettings::default(),
            replies: HashMap::new(),
            reactions: HashMap::new(),
        }
    }
    fn contact_exists(&self, id: &str) -> bool {
        self.contacts.iter().any(|c| c.id == id)
    }
    fn own_message(&self, conversation: &str, id: i32) -> Result<usize, String> {
        self.messages
            .iter()
            .position(|m| m.conversation == conversation && m.id == id && m.outgoing)
            .ok_or_else(|| "Only your own messages can be changed.".into())
    }
}
impl ChatBackend for DemoBackend {
    fn additional_attachments(&self, _conversation: &str, _id: i32) -> Vec<Attachment> {
        // Demo messages carry at most the primary attachment.
        Vec::new()
    }
    fn reactions(&self, conversation: &str, id: i32) -> Vec<Reaction> {
        self.reactions.get(&(conversation.into(), id)).cloned().unwrap_or_default()
    }
    fn toggle_reaction(&mut self, conversation: &str, id: i32, emoji: &str) -> Result<(), String> {
        if !self.messages.iter().any(|m| m.conversation == conversation && m.id == id) {
            return Err("Message not found.".into());
        }
        let reactions = self.reactions.entry((conversation.into(), id)).or_default();
        if let Some(index) = reactions.iter().position(|r| r.emoji == emoji) {
            reactions.remove(index);
        } else {
            reactions.push(Reaction { emoji: emoji.into(), count: 1, own: true });
        }
        Ok(())
    }

    fn reply_to(&self, conversation: &str, id: i32) -> Option<i32> {
        self.replies.get(&(conversation.into(), id)).copied()
    }
    fn send_many_reply(
        &mut self,
        conversation: &str,
        body: &str,
        files: Vec<Attachment>,
        reply: Option<i32>,
    ) -> Result<(), String> {
        if let Some(id) = reply {
            if !self
                .messages
                .iter()
                .any(|m| m.conversation == conversation && m.id == id)
            {
                return Err("Message unavailable.".into());
            }
        }
        self.send_many(conversation, body, files)?;
        if let Some(reply) = reply {
            if let Some(message) = self
                .messages
                .iter()
                .rev()
                .find(|m| m.conversation == conversation && m.outgoing)
            {
                self.replies
                    .insert((conversation.into(), message.id), reply);
            }
        }
        Ok(())
    }
    fn local_screen_preview_status(&self, _contact: &str) -> String {
        "Preview unavailable in this demo call.".into()
    }
    fn set_audio_settings(&mut self, contact: &str, settings: AudioSettings) -> Result<(), String> {
        if self.active_call.as_deref() != Some(contact) {
            return Err("No active call with this friend.".into());
        }
        self.audio_settings = settings;
        Ok(())
    }
    fn set_camera(
        &mut self,
        contact: &str,
        settings: Option<CameraSettings>,
    ) -> Result<(), String> {
        if self.active_call.as_deref() != Some(contact) {
            return Err("No active call with this friend.".into());
        }
        self.camera_settings = settings;
        Ok(())
    }
    fn start_screen_share(
        &mut self,
        contact: &str,
        settings: CaptureSettings,
    ) -> Result<(), String> {
        if self.active_call.as_deref() != Some(contact) {
            return Err("No active call with this friend.".into());
        }
        self.sharing_settings = Some(settings);
        Ok(())
    }
    fn stop_screen_share(&mut self, contact: &str) -> Result<(), String> {
        if self.active_call.as_deref() != Some(contact) {
            return Err("No active call with this friend.".into());
        }
        self.sharing_settings = None;
        Ok(())
    }
    fn answer_call(&mut self, contact: &str, call_id: &str, accept: bool) -> Result<(), String> {
        if self.incoming_call.as_ref() != Some(&(contact.to_owned(), call_id.to_owned())) {
            return Err("This demo invitation is no longer available.".into());
        }
        self.incoming_call = None;
        if accept {
            self.start_call(contact)
        } else {
            Ok(())
        }
    }
    fn start_call(&mut self, contact: &str) -> Result<(), String> {
        if self.active_call.is_some() {
            return Err("A call is already active.".into());
        }
        let friend = self
            .contacts
            .iter()
            .find(|c| c.id == contact)
            .ok_or("Contact not found.")?;
        if friend.presence == Presence::Offline {
            return Err("This friend is offline.".into());
        }
        self.active_call = Some(contact.into());
        self.call_started = Some(Instant::now());
        Ok(())
    }
    fn call_snapshot(&self, contact: &str) -> Option<CallSnapshot> {
        if self.active_call.as_deref() != Some(contact) {
            return None;
        }
        Some(demo_call_snapshot(contact, self.call_started?.elapsed()))
    }
    fn end_call(&mut self, contact: &str) -> Result<(), String> {
        if self.active_call.as_deref().is_some_and(|id| id != contact) {
            return Err("That is not the active call.".into());
        }
        self.active_call = None;
        self.call_started = None;
        self.sharing_settings = None;
        self.camera_settings = None;
        Ok(())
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
            ChatEvent::IncomingCall {
                conversation,
                call_id,
                ..
            } => {
                self.incoming_call = Some((conversation, call_id));
            }
            ChatEvent::CallInvitationClosed { call_id } => {
                if self
                    .incoming_call
                    .as_ref()
                    .is_some_and(|(_, id)| id == &call_id)
                {
                    self.incoming_call = None;
                }
            }
            ChatEvent::Reset => {
                self.incoming_call = None;
                self.contacts.clear();
                self.messages.clear();
            }
            ChatEvent::OlderPage { messages, .. } => {
                for message in messages {
                    if !self.messages.iter().any(|m| m.id == message.id) {
                        self.messages.insert(0, message);
                    }
                }
            }
            ChatEvent::Snapshot { contacts, messages } => {
                self.contacts = contacts;
                self.messages = messages;
            }
            ChatEvent::Failure(_)
            | ChatEvent::TransferProgress(_)
            | ChatEvent::SendFailed { .. }
            | ChatEvent::EditFailed { .. }
            | ChatEvent::CaptureFailed(_)
            | ChatEvent::AttachmentReady { .. }
            | ChatEvent::AttachmentFailed { .. }
            | ChatEvent::CallFailed { .. }
            | ChatEvent::CallEnded { .. } => {}
            ChatEvent::MessageUpsert(message) => {
                if !self.contact_exists(&message.conversation) {
                    return Err("Conversation not found.".into());
                }
                if let Some(existing) = self
                    .messages
                    .iter_mut()
                    .find(|m| m.id == message.id && m.conversation == message.conversation)
                {
                    *existing = message;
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
                    self.next_id = self.next_id.max(message.id + 1);
                    self.messages.push(message);
                }
            }
            ChatEvent::MessageDeleted { conversation, id } => self
                .messages
                .retain(|m| !(m.conversation == conversation && m.id == id)),
            ChatEvent::PresenceChanged {
                contact_id,
                presence,
            } => {
                self.contacts
                    .iter_mut()
                    .find(|c| c.id == contact_id)
                    .ok_or("Contact not found.")?
                    .presence = presence;
            }
            ChatEvent::ContactUpsert(contact) => {
                if let Some(existing) = self.contacts.iter_mut().find(|c| c.id == contact.id) {
                    *existing = contact;
                } else {
                    self.contacts.push(contact);
                }
            }
            ChatEvent::UnreadChanged { contact_id, unread } => {
                if let Some(contact) = self.contacts.iter_mut().find(|c| c.id == contact_id) {
                    contact.unread = unread;
                }
            }
        }
        Ok(())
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
        if let Some(c) = self.contacts.iter_mut().find(|c| c.id == conversation) {
            c.unread = 0;
        }
    }
    fn add_contact(&mut self, name: &str) -> Result<String, String> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 40 {
            return Err("Enter a name between 1 and 40 characters.".into());
        }
        if let Some(c) = self
            .contacts
            .iter()
            .find(|c| c.name.to_lowercase() == name.to_lowercase())
        {
            return Ok(c.id.clone());
        }
        let id = format!("local-{}", self.contacts.len() + 1);
        self.contacts.push(Contact {
            id: id.clone(),
            name: name.into(),
            presence: Presence::Offline,
            avatar: 3,
            avatar_path: None,
            unread: 0,
        });
        Ok(id)
    }
    fn add_friend(&mut self, request: FriendRequest) -> Result<String, String> {
        let username = match &request {
            FriendRequest::Username(value) => value.trim(),
            FriendRequest::Link(value) => value
                .trim()
                .strip_prefix("flint://friend/")
                .or_else(|| value.trim().strip_prefix("shareview://friend/"))
                .ok_or("Use a friend link like flint://friend/alex.")?,
        };
        if username.is_empty()
            || username.len() > 40
            || !username
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))
        {
            return Err("Use 1–40 letters, numbers, dots, underscores, or hyphens.".into());
        }
        self.add_contact(username)
    }
    fn send(
        &mut self,
        conversation: &str,
        body: &str,
        attachment: Option<Attachment>,
    ) -> Result<(), String> {
        if !self.contact_exists(conversation) {
            return Err("Conversation not found.".into());
        }
        let body = body.trim();
        if body.is_empty() && attachment.is_none() {
            return Err("Write a message or attach a file first.".into());
        }
        self.messages.push(Message {
            id: self.next_id,
            conversation: conversation.into(),
            author: "You".into(),
            body: body.into(),
            time: now_label(),
            sent_at: Some(chrono::Utc::now().timestamp()),
            outgoing: true,
            edited: false,
            attachment,
        });
        self.next_id += 1;
        Ok(())
    }
    fn edit(&mut self, conversation: &str, id: i32, body: &str) -> Result<(), String> {
        let index = self.own_message(conversation, id)?;
        if body.trim().is_empty() && self.messages[index].attachment.is_none() {
            return Err("A message cannot be empty.".into());
        }
        self.messages[index].body = body.trim().into();
        self.messages[index].edited = true;
        Ok(())
    }
    fn delete(&mut self, conversation: &str, id: i32) -> Result<(), String> {
        let index = self.messages.iter()
            .position(|m| m.conversation == conversation && m.id == id)
            .ok_or("Message not found in this conversation.")?;
        self.messages.remove(index);
        Ok(())
    }
}
fn now_label() -> String {
    #[cfg(target_os = "android")]
    if let Ok(value) = crate::native::request("clock", "") {
        return value;
    }
    chrono::Local::now().format("%H:%M").to_string()
}

#[cfg(test)]
mod clock_format_regression {
    #[test]
    fn chat_clock_uses_twenty_four_hour_label() {
        let label = super::now_label();
        assert!(chrono::NaiveTime::parse_from_str(&label, "%H:%M").is_ok());
        assert_eq!(label.len(), 5);
    }
}

#[derive(Clone, Default)]
struct Draft {
    reply_to: Option<i32>,
    text: String,
    attachment: Option<Attachment>,
    extra: Vec<Attachment>,
    previous_extra: Vec<Attachment>,
    editing: Option<i32>,
    previous: Option<(String, Option<Attachment>)>,
}
pub struct ChatController {
    avatars: std::cell::OnceCell<[slint::Image; 4]>,
    backend: Box<dyn ChatBackend>,
    ringing_started: Option<Instant>,
    active: String,
    drafts: HashMap<String, Draft>,
    revision: i32,
    prepend_revision: i32,
    picker_busy: bool,
    status: String,
    picker_timer: slint::Timer,
    picker_generation: u64,
    viewing: bool,
    follow_incoming: bool,
    hidden_messages: HashSet<(String, i32)>,
    read_messages: HashSet<(String, i32)>,
    typing: HashMap<String, Instant>,
    local_typing: Option<(String, Instant, Instant)>,
    avatar_cache: RefCell<avatar_cache::AvatarCache>,
}
// Preserve delegate identity while transfer progress or thumbnails update data.
// Replacing ModelRc cancels a TouchArea press before its release event arrives.
fn stable_rows<T: Clone + PartialEq + 'static>(
    current: &ModelRc<T>,
    rows: Vec<T>,
    allow_tail_append: bool,
) -> ModelRc<T> {
    stable_rows_tracking(current, rows, allow_tail_append, |_| {})
}

fn stable_rows_tracking<T: Clone + PartialEq + 'static>(
    current: &ModelRc<T>,
    rows: Vec<T>,
    allow_tail_append: bool,
    mut changed: impl FnMut(usize),
) -> ModelRc<T> {
    if let Some(model) = current.as_any().downcast_ref::<VecModel<T>>() {
        let existing_count = model.row_count();
        if existing_count == rows.len() || (allow_tail_append && existing_count < rows.len()) {
            let mut rows = rows.into_iter();
            for (index, row) in rows.by_ref().take(existing_count).enumerate() {
                if model.row_data(index).as_ref() != Some(&row) {
                    model.set_row_data(index, row);
                    changed(index);
                }
            }
            if !rows.as_slice().is_empty() {
                model.extend(rows);
            }
            return current.clone();
        }
    }
    ModelRc::new(VecModel::from(rows))
}

impl ChatController {
    pub fn new(backend: Box<dyn ChatBackend>) -> Self {
        let active = backend
            .contacts()
            .first()
            .map(|c| c.id.clone())
            .unwrap_or_default();
        Self {
            avatars: std::cell::OnceCell::new(),
            backend,
            ringing_started: None,
            active,
            drafts: HashMap::new(),
            revision: 0,
            prepend_revision: 0,
            picker_busy: false,
            status: String::new(),
            picker_timer: slint::Timer::default(),
            picker_generation: 0,
            viewing: false,
            follow_incoming: true,
            hidden_messages: HashSet::new(),
            read_messages: HashSet::new(),
            typing: HashMap::new(),
            local_typing: None,
            avatar_cache: RefCell::new(avatar_cache::AvatarCache::default()),
        }
    }
    fn draft(&mut self) -> &mut Draft {
        self.drafts.entry(self.active.clone()).or_default()
    }
    fn select(&mut self, id: &str) -> Result<(), String> {
        if !self.backend.contacts().iter().any(|c| c.id == id) {
            return Err("Conversation not found.".into());
        }
        self.stop_typing();
        self.active = id.into();
        self.backend.mark_read(id);
        self.status.clear();
        self.revision += 1;
        Ok(())
    }
    /// Stage dropped files in their original conversation. Upload only on Send.
    #[cfg(not(target_os = "android"))]
    fn stage_dropped(&mut self, conversation: &str, files: Vec<Attachment>) -> Result<(), String> {
        if !self.backend.contacts().iter().any(|c| c.id == conversation) {
            return Err("Open a chat before attaching files.".into());
        }
        if self.backend.is_sending(conversation) {
            return Err("Wait for the pending message before attaching files.".into());
        }
        let draft = self.drafts.entry(conversation.into()).or_default();
        if draft.editing.is_some() { return Err("Finish editing before attaching files.".into()); }
        for file in files {
            if draft.attachment.iter().chain(draft.extra.iter()).any(|a| a.path == file.path) { continue; }
            if draft.attachment.is_none() { draft.attachment = Some(file); }
            else { draft.extra.push(file); }
        }
        Ok(())
    }
    fn begin_edit(&mut self, id: i32) -> Result<(), String> {
        self.stop_typing();
        if self.backend.is_sending(&self.active) {
            return Err("Wait for the pending message before editing.".into());
        }
        let message = self
            .backend
            .messages(&self.active)
            .into_iter()
            .find(|m| m.id == id && m.outgoing)
            .ok_or("Only your own messages can be edited.")?;
        self.cancel_edit();
        let draft = self.draft();
        draft.previous_extra = std::mem::take(&mut draft.extra);
        draft.previous = Some((draft.text.clone(), draft.attachment.take()));
        draft.text = message.body;
        draft.editing = Some(id);
        self.status.clear();
        Ok(())
    }
    fn cancel_edit(&mut self) {
        let draft = self.draft();
        if draft.editing.take().is_some() {
            let (text, attachment) = draft.previous.take().unwrap_or_default();
            draft.text = text;
            draft.attachment = attachment;
            draft.extra = std::mem::take(&mut draft.previous_extra);
        }
    }
    fn send(&mut self, text: &str) -> Result<(), String> {
        self.draft().text = text.into();
        let draft = self.draft().clone();
        if let Some(id) = draft.editing {
            self.backend.edit(&self.active, id, text)?;
            self.cancel_edit();
            self.status = "Message updated.".into();
        } else {
            if let Some(a) = &draft.attachment {
                if !a.path.is_file() {
                    return Err(
                        "The attached file is no longer available. Remove it or choose another."
                            .into(),
                    );
                }
            }
            let files = draft
                .attachment
                .into_iter()
                .chain(draft.extra)
                .collect::<Vec<_>>();
            if files.iter().any(|file| !file.path.is_file()) {
                return Err("An attached file is no longer available.".into());
            }
            self.backend
                .send_many_reply(&self.active, text, files, draft.reply_to)?;
            self.stop_typing();
            *self.draft() = Draft::default();
            self.status.clear();
            self.revision += 1;
        }
        Ok(())
    }
    fn delete(&mut self, id: i32) -> Result<(), String> {
        self.backend.delete(&self.active, id)?;
        if self.draft().editing == Some(id) {
            self.cancel_edit();
        }
        self.status.clear();
        Ok(())
    }
    fn visible_messages(&self) -> Vec<Message> {
        let mut messages = self.backend.messages(&self.active);
        if !self.hidden_messages.is_empty() {
            messages.retain(|m| {
                !self.hidden_messages.contains(&(m.conversation.clone(), m.id))
            });
        }
        messages
    }
    fn hide_message(&mut self, id: i32) -> Result<(), String> {
        let message = self
            .backend
            .messages(&self.active)
            .into_iter()
            .find(|m| m.id == id)
            .ok_or("Message not found.")?;
        if message.outgoing {
            return Err("Use Delete for everyone for your own messages.".into());
        }
        self.hidden_messages.insert((self.active.clone(), id));
        self.status = "Message deleted for you.".into();
        Ok(())
    }
    fn should_notify(&self, event: &ChatEvent) -> bool {
        match event {
            ChatEvent::MessageUpsert(message) => {
                !message.outgoing
                    && !message.edited
                    && !self
                        .hidden_messages
                        .contains(&(message.conversation.clone(), message.id))
                    && !self
                        .backend
                        .messages(&message.conversation)
                        .iter()
                        .any(|old| old.id == message.id)
            }
            _ => false,
        }
    }
    fn receive(&mut self, event: ChatEvent) -> Result<(), String> {
        match &event {
            ChatEvent::TypingChanged { contact_id, typing } => {
                if self.backend.contacts().iter().any(|c| &c.id == contact_id) {
                    if *typing {
                        self.typing.insert(contact_id.clone(), Instant::now());
                    } else {
                        self.typing.remove(contact_id);
                    }
                }
                return Ok(());
            }
            ChatEvent::MessagesRead {
                conversation,
                message_ids,
            } => {
                for message in self.backend.messages(conversation) {
                    if message.outgoing && message_ids.contains(&message.id) {
                        self.read_messages
                            .insert((conversation.clone(), message.id));
                    }
                }
                return Ok(());
            }
            ChatEvent::MessageUpsert(m) if !m.outgoing => {
                self.typing.remove(&m.conversation);
            }
            _ => {}
        }
        match &event {
            ChatEvent::OlderPage { conversation, .. } if conversation == &self.active => {
                self.prepend_revision += 1;
            }
            ChatEvent::CallInvitationClosed { .. } | ChatEvent::IncomingCall { .. } => {
                return self.backend.apply_event(event);
            }
            ChatEvent::AttachmentReady { .. } | ChatEvent::AttachmentFailed { .. } | ChatEvent::CallFailed { .. } | ChatEvent::CallEnded { .. } => {
                return Ok(());
            }
            ChatEvent::TransferProgress(label) => {
                self.status = label.clone();
                return Ok(());
            }
            ChatEvent::CaptureFailed(error) => {
                self.status = error.clone();
                return Ok(());
            }
            ChatEvent::EditFailed {
                conversation,
                id,
                body,
                error,
            } => {
                let draft = self.drafts.entry(conversation.clone()).or_default();
                if draft.editing.is_none() {
                    draft.previous = Some((draft.text.clone(), draft.attachment.take()));
                    draft.previous_extra = std::mem::take(&mut draft.extra);
                    draft.editing = Some(*id);
                    draft.text = body.clone();
                }
                self.status = error.clone();
                return Ok(());
            }
            ChatEvent::Reset => {
                self.picker_generation = self.picker_generation.wrapping_add(1);
                // stop() retains its callback, including an undelivered picker
                // result. Drop the timer to release that old-session source.
                self.picker_timer = slint::Timer::default();
                self.picker_busy = false;
                self.active.clear();
                self.drafts.clear();
                self.hidden_messages.clear();
                self.read_messages.clear();
                self.typing.clear();
                self.local_typing = None;
                self.avatar_cache.borrow_mut().reset();
                self.status.clear();
                self.ringing_started = None;
                self.revision += 1;
            }
            ChatEvent::Failure(error) => {
                self.status = error.clone();
                return Ok(());
            }
            ChatEvent::SendFailed {
                conversation,
                body,
                attachment,
                error,
            } => {
                let reply = self.backend.pending_reply(conversation);
                let extras = self.backend.pending_extras(conversation);
                let draft = self.drafts.entry(conversation.clone()).or_default();
                if draft.text.is_empty() && draft.attachment.is_none() {
                    draft.reply_to = reply;
                    draft.extra = extras;
                    draft.text = body.clone();
                    draft.attachment = attachment.clone();
                }
                self.status = error.clone();
                return Ok(());
            }
            _ => {}
        }
        let new_active_message = match &event {
            ChatEvent::MessageUpsert(m) => {
                m.conversation == self.active
                    && !self
                        .backend
                        .messages(&self.active)
                        .iter()
                        .any(|old| old.id == m.id)
            }
            _ => false,
        };
        self.backend.apply_event(event)?;
        if self.active.is_empty() {
            self.active = self
                .backend
                .contacts()
                .first()
                .map(|c| c.id.clone())
                .unwrap_or_default();
        }
        if self.viewing {
            self.backend.mark_read(&self.active);
        }
        // Remote deletion can invalidate an edit in an inactive conversation.
        for (conversation, draft) in &mut self.drafts {
            if draft.editing.is_some_and(|id| {
                !self
                    .backend
                    .messages(conversation)
                    .iter()
                    .any(|m| m.id == id)
            }) {
                let (text, attachment) = draft.previous.take().unwrap_or_default();
                draft.text = text;
                draft.attachment = attachment;
                draft.extra = std::mem::take(&mut draft.previous_extra);
                draft.editing = None;
            }
        }
        if new_active_message && self.viewing && self.follow_incoming {
            self.revision += 1;
        }
        Ok(())
    }
    fn publish(&self, app: &AppWindow) {
        app.set_chat_media_revision(app.get_chat_media_revision().wrapping_add(1));
        let same_conversation = app.get_chat_active_id().as_str() == self.active;
        #[cfg(not(target_os = "android"))]
        let windowed = app.get_chat_history_virtual();
        #[cfg(target_os = "android")]
        let windowed = false;
        let history_visible = app.get_page() == 1 && !app.get_login_visible();
        let current_messages = app.get_chat_messages();
        let previous_messages: HashMap<_, _> = if same_conversation {
            current_messages.iter().map(|m| (m.id, m)).collect()
        } else {
            HashMap::new()
        };
        let mut previews = HashMap::new();
        for message in current_messages.iter() {
            if message.attachment_preview.size().width > 0 {
                previews.insert(message.attachment_path, message.attachment_preview);
            }
            for file in message.extra_attachments.iter() {
                if file.preview.size().width > 0 {
                    previews.insert(file.path, file.preview);
                }
            }
        }
        for file in app.get_chat_draft_attachments().iter() {
            if file.preview.size().width > 0 {
                previews.insert(file.path, file.preview);
            }
        }
        let attachment_model = |index: usize, a: &Attachment| crate::ChatAttachment {
            index: index as i32,
            name: a.name.clone().into(),
            size: a.size_label().into(),
            path: a.path.to_string_lossy().into_owned().into(),
            kind: a.preview_kind().into(),
            preview: previews
                .get(a.path.to_string_lossy().as_ref())
                .cloned()
                .unwrap_or_default(),
        };
        app.set_chat_reply_label(
            self.drafts
                .get(&self.active)
                .filter(|d| d.editing.is_none())
                .and_then(|d| d.reply_to)
                .map(|id| self.quote_label(id))
                .unwrap_or_default()
                .into(),
        );
        app.set_chat_typing_name(
            if self.typing.contains_key(&self.active) {
                self.backend
                    .contacts()
                    .iter()
                    .find(|c| c.id == self.active)
                    .map(|c| c.name.clone())
                    .unwrap_or_default()
            } else {
                String::new()
            }
            .into(),
        );
        app.set_chat_sending(self.backend.is_sending(&self.active));
        app.set_chat_transferring(self.backend.transfers_active(&self.active));
        app.set_chat_can_discard(self.backend.can_discard_send(&self.active));
        let avatars = self.avatars.get_or_init(|| {
            [
                slint::Image::load_from_svg_data(include_bytes!("../ui/avatars/alex.svg")).unwrap(),
                slint::Image::load_from_svg_data(include_bytes!("../ui/avatars/mika.svg")).unwrap(),
                slint::Image::load_from_svg_data(include_bytes!("../ui/avatars/ren.svg")).unwrap(),
                slint::Image::load_from_svg_data(include_bytes!("../ui/avatars/kai.svg")).unwrap(),
            ]
        });
        let contacts = self.backend.contacts();
        let contact_rows = {
            let mut avatar_cache = self.avatar_cache.borrow_mut();
            avatar_cache.retain_contacts(&contacts);
            contacts.iter().map(|contact| ChatContact {
                id: contact.id.clone().into(),
                name: contact.name.clone().into(),
                presence: contact.presence.label().into(),
                avatar: contact.avatar_path.as_deref()
                    .and_then(|path| avatar_cache.get(path))
                    .unwrap_or_else(|| avatars[contact.avatar.min(3)].clone()),
                unread: contact.unread as i32,
            }).collect::<Vec<_>>()
        };
        let active_avatar = contact_rows.iter()
            .find(|contact| contact.id.as_str() == self.active)
            .map(|contact| contact.avatar.clone())
            .unwrap_or_default();
        app.set_chat_unread_count(
            contacts
                .iter()
                .fold(0usize, |sum, c| sum.saturating_add(c.unread))
                .min(i32::MAX as usize) as i32,
        );
        let active = contacts.iter().find(|c| c.id == self.active);
        app.set_chat_contacts(ModelRc::new(VecModel::from(contact_rows)));
        if !app.get_call_active() {
            if let Some((id, muted, connected)) = self.backend.resumed_call() {
                let peer = app
                    .get_chat_contacts()
                    .iter()
                    .find(|c| c.id.as_str() == id)
                    .unwrap_or_else(|| ChatContact {
                        id: id.into(),
                        name: "Active call".into(),
                        ..ChatContact::default()
                    });
                app.set_call_peer(peer);
                app.set_call_muted(muted);
                app.set_call_active(true);
                app.set_call_connected(connected);
                // A restored call already has a peer. Keep the start dialog closed.
                app.set_call_open(false);
            }
        }
        if app.get_call_active() {
            let id = app.get_call_peer().id;
            if let Some(peer) = app.get_chat_contacts().iter().find(|c| c.id == id) {
                app.set_call_peer(peer);
            }
        }
        app.set_chat_active_id(self.active.clone().into());
        app.set_chat_active_name(active.map(|c| c.name.clone()).unwrap_or_default().into());
        app.set_chat_active_avatar(active_avatar);
        let visible_messages = self.visible_messages();
        let latest_outgoing = visible_messages
            .iter()
            .rev()
            .find(|m| m.outgoing)
            .map(|m| m.id);
        let last_read_outgoing = visible_messages.iter().rev().find(|m| {
            m.outgoing && (self.backend.message_read(&self.active, m.id)
                || self.read_messages.contains(&(self.active.clone(), m.id)))
        }).map(|m| m.id);
        let mut group_start: Option<Message> = None;
        let mut previous_day = None;
        let today = chrono::Local::now().date_naive();
        let mut changed_rows = Vec::new();
        let messages = visible_messages
            .into_iter()
            .enumerate()
            .map(|(index, m)| {
                let day = m.sent_at.and_then(|ts| chrono::DateTime::from_timestamp(ts, 0))
                    .map(|date| date.with_timezone(&chrono::Local).date_naive());
                let day_changed = previous_day != Some(day);
                previous_day = Some(day);
                let grouped = !day_changed && grouped_within_five_minutes(&mut group_start, &m);
                if day_changed { group_start = Some(m.clone()); }
                let date_label = if day_changed {
                    match day {
                        Some(day) if day == today => "Today".into(),
                        Some(day) if today.pred_opt() == Some(day) => "Yesterday".into(),
                        Some(day) => day.format("%b %-d, %Y").to_string(),
                        None => String::new(),
                    }
                } else { String::new() };
                let old = previous_messages.get(&m.id);
                let (emoji_only, emoji_font, emoji_images) = match old {
                    Some(old) if old.body.as_str() == m.body
                        && old.attachment.is_empty() == m.attachment.is_none() =>
                    {
                        (old.emoji_only, old.emoji_font, old.emoji_images.clone())
                    }
                    _ => {
                        let emoji_font = emoji::contains_emoji(&m.body);
                        let emoji_only = m.attachment.is_none() && emoji::is_emoji_only(&m.body);
                        let images = if emoji_only {
                            emoji::message_images(&m.body)
                        } else {
                            ModelRc::default()
                        };
                        (emoji_only, emoji_font, images)
                    }
                };
                let reply_label = self.backend.reply_to(&self.active, m.id)
                    .map(|id| self.quote_label(id)).unwrap_or_default();
                #[cfg(not(target_os = "android"))]
                let (reply_key, reply_label) = {
                    let key = self.backend.reply_key(&self.active, m.id).unwrap_or_default();
                    if !key.is_empty() && reply_label.is_empty() {
                        (key, "View earlier message".into())
                    } else { (key, reply_label) }
                };
                ChatMessage {
                    date_label: date_label.into(),
                    #[cfg(not(target_os = "android"))]
                    reply_key: reply_key.into(),
                    reply_label: reply_label.into(),
                    receipt: if last_read_outgoing == Some(m.id) {
                        "Read"
                    } else if latest_outgoing == Some(m.id) {
                        if self.backend.message_delivered(&self.active, m.id) { "Delivered" } else { "Sent" }
                    } else {
                        ""
                    }.into(),
                    extra_attachments: stable_rows_tracking(
                        &old.map(|row| row.extra_attachments.clone()).unwrap_or_default(),
                        self.backend
                            .additional_attachments(&m.conversation, m.id)
                            .into_iter()
                            .enumerate()
                            .map(|(index, a)| {
                                let mut file = attachment_model(index + 1, &a);
                                if windowed {
                                    file.preview = old
                                        .filter(|_| history_visible)
                                        .and_then(|row| row.extra_attachments.iter().find(|extra|
                                            extra.index == file.index && extra.path == file.path))
                                        .map(|extra| extra.preview)
                                        .unwrap_or_default();
                                }
                                file
                            })
                            .collect::<Vec<_>>(),
                        false,
                        |_| {
                            if windowed {
                                changed_rows.push(index as i32);
                            }
                        },
                    ),
                    reactions: stable_rows(
                        &old.map(|row| row.reactions.clone()).unwrap_or_default(),
                        self.backend
                            .reactions(&m.conversation, m.id)
                            .into_iter()
                            .map(|r| crate::ChatReaction {
                                emoji: r.emoji.into(),
                                count: r.count,
                                own: r.own,
                            })
                            .collect::<Vec<_>>(),
                        false,
                    ),
                    id: m.id,
                    author: m.author.into(),
                    emoji_only,
                    emoji_font,
                    emoji_images,
                    body: m.body.into(),
                    time: m.time.into(),
                    outgoing: m.outgoing,
                    edited: m.edited,
                    grouped,
                    attachment: m
                        .attachment
                        .as_ref()
                        .map(|a| a.name.clone())
                        .unwrap_or_default()
                        .into(),
                    attachment_size: m
                        .attachment
                        .as_ref()
                        .map(Attachment::size_label)
                        .unwrap_or_default()
                        .into(),
                    attachment_path: m
                        .attachment
                        .as_ref()
                        .map(|a| a.path.to_string_lossy().into_owned())
                        .unwrap_or_default()
                        .into(),
                    attachment_kind: m
                        .attachment
                        .as_ref()
                        .map(Attachment::preview_kind)
                        .unwrap_or("file")
                        .into(),
                    attachment_preview: m.attachment.as_ref().and_then(|attachment| {
                        let path = attachment.path.to_string_lossy();
                        if windowed {
                            old.filter(|row| history_visible && row.attachment_path.as_str() == path)
                                .map(|row| &row.attachment_preview)
                        } else {
                            previews.get(path.as_ref())
                        }
                    }).cloned().unwrap_or_default(),
                }
            })
            .collect::<Vec<_>>();
        // Changing an existing row's index can retarget an in-flight press.
        // On desktop, appending at the tail preserves every existing index.
        let current_count = current_messages.row_count();
        let tail_append = cfg!(not(target_os = "android")) && current_count < messages.len();
        let keeps_row_order = same_conversation
            && (current_count == messages.len() || tail_append)
            && current_messages
                .iter()
                .zip(messages.iter())
                .all(|(old, new)| old.id == new.id);
        app.set_chat_messages(if keeps_row_order {
            stable_rows_tracking(&current_messages, messages, tail_append, |index| {
                if windowed {
                    changed_rows.push(index as i32);
                }
            })
        } else {
            ModelRc::new(VecModel::from(messages))
        });
        let draft = self.drafts.get(&self.active).cloned().unwrap_or_default();
        let mut draft_files: Vec<_> = draft
            .attachment
            .iter()
            .chain(draft.extra.iter())
            .cloned()
            .collect();
        if draft_files.is_empty() && self.backend.is_sending(&self.active) {
            draft_files = self.backend.pending_attachments(&self.active);
        }
        app.set_chat_draft_attachments(stable_rows(
            &app.get_chat_draft_attachments(),
            draft_files
                .iter()
                .enumerate()
                .map(|(index, a)| attachment_model(index, a))
                .collect::<Vec<_>>(),
            false,
        ));
        app.set_chat_draft(draft.text.into());
        app.set_chat_editing(draft.editing.is_some());
        app.set_chat_attachment(
            draft
                .attachment
                .map(|a| {
                    let mut labels = vec![format!("{} · {}", a.name, a.size_label())];
                    labels.extend(
                        draft
                            .extra
                            .iter()
                            .map(|a| format!("{} · {}", a.name, a.size_label())),
                    );
                    labels.join("; ")
                })
                .unwrap_or_default()
                .into(),
        );
        app.set_chat_picking_attachment(self.picker_busy);
        app.set_chat_status(self.status.clone().into());
        app.set_chat_scroll_revision(self.revision);
        app.set_chat_prepend_revision(self.prepend_revision);
        app.set_chat_has_older(self.backend.has_older(&self.active));
        #[cfg(not(target_os = "android"))]
        if windowed {
            app.invoke_chat_history_published(ModelRc::new(VecModel::from(changed_rows)));
        }
        #[cfg(target_os = "android")]
        app.set_chat_content_revision(app.get_chat_content_revision().wrapping_add(1));
    }
}

/// All native file selection runs off the UI thread. No file is read/uploaded.
fn choose_attachment(media_only: bool) -> Result<Option<Attachment>, String> {
    #[cfg(target_os = "android")]
    return crate::native::pick(if media_only { "image/video" } else { "*/*" })
        .and_then(|p| p.map(Attachment::from_path).transpose());
    #[cfg(not(target_os = "android"))]
    let _ = media_only;
    #[cfg(windows)]
    {
        return rfd::FileDialog::new()
            .set_title("Attach a file")
            .pick_file()
            .map(Attachment::from_path)
            .transpose();
    }
    #[cfg(not(any(windows, target_os = "android")))]
    {
        let output = Command::new("zenity")
            .args(["--file-selection", "--title=Attach a file to your message"])
            .output()
            .or_else(|_| {
                Command::new("kdialog")
                    .args(["--getopenfilename", ".", "*", "--title", "Attach a file"])
                    .output()
            })
            .map_err(|_| "Install zenity or kdialog to use the native file chooser.".to_string())?;
        match output.status.code() {
            Some(0) => {
                let path = String::from_utf8(output.stdout)
                    .map_err(|_| "The file path could not be read.".to_string())?;
                let path = path.trim_end_matches(['\r', '\n']);
                if path.is_empty() {
                    Ok(None)
                } else {
                    Attachment::from_path(PathBuf::from(path)).map(Some)
                }
            }
            Some(1) => Ok(None),
            _ => Err("The file chooser could not open. Try again.".into()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AttachmentIntent {
    Preload,
    Preview,
    Save,
}

// Keep automatic interest below explicit user actions, and register intent before
// invoking the indexed fetch callback (which may complete synchronously).
fn dispatch_attachment_preloads(
    conversation: &str,
    mut candidates: Vec<(i32, i32, usize)>,
    attempted: &mut HashSet<(String, i32, usize)>,
    intents: &RefCell<HashMap<(String, i32, i32), AttachmentIntent>>,
    mut fetch: impl FnMut(i32, i32),
) {
    candidates.sort_by_key(|(priority, _, _)| *priority);
    for (_, id, index) in candidates
        .into_iter()
        .filter(|(priority, _, _)| *priority < 2)
        .take(4)
    {
        attempted.insert((conversation.to_owned(), id, index));
        intents
            .borrow_mut()
            .entry((conversation.to_owned(), id, index as i32))
            .or_insert(AttachmentIntent::Preload);
        fetch(id, index as i32);
    }
}

/// Retain this runtime while the app runs. Network workers may clone `events`
/// and send updates from any thread. The timer publishes them on the UI thread.
pub struct ChatRuntime {
    pub events: std::sync::mpsc::Sender<ChatEvent>,
    _incoming_timer: slint::Timer,
    #[cfg(not(target_os = "android"))]
    _browse: browse::Runtime,
    _media: media::Runtime,
    _downloads: downloads::Runtime,
    _audio: audio::Runtime,
}
fn refresh_call_contacts(app: &AppWindow) {
    let query = app.get_call_search().trim().to_lowercase();
    let contacts: Vec<_> = app
        .get_chat_contacts()
        .iter()
        .filter(|contact| contact.name.to_lowercase().contains(&query))
        .collect();
    let selected_id = app.get_call_selected_id();
    let selected = contacts
        .iter()
        .find(|c| c.id == selected_id)
        .or_else(|| contacts.first());
    app.set_call_selected_id(selected.map(|c| c.id.clone()).unwrap_or_default());
    app.set_call_selected_name(selected.map(|c| c.name.clone()).unwrap_or_default());
    app.set_call_can_start(selected.is_some_and(|c| c.presence != "offline"));
    if selected.is_some_and(|c| c.presence == "offline") {
        app.set_call_status("This friend is offline. Choose another friend to call.".into());
    } else if app.get_call_status().starts_with("This friend is offline.") {
        app.set_call_status("".into());
    }
    app.set_call_contacts(ModelRc::new(VecModel::from(contacts)));
}

fn ringing_expired(started: Option<Instant>, connected: bool, now: Instant) -> bool {
    !connected && started.is_some_and(|start| now.saturating_duration_since(start).as_secs() >= 30)
}

fn clear_call(app: &AppWindow) {
    if app.get_call_fullscreen() {
        app.window().set_fullscreen(false);
        app.set_call_fullscreen(false);
    }
    app.set_call_volumes_open(false);
    app.set_call_active(false);
    app.set_call_connected(false);
    app.set_call_duration("00:00".into());
    app.set_call_remote_sharing(false);
    app.set_call_screen_error("".into());
    app.set_call_muted(cfg!(target_os = "android"));
    app.set_call_camera(false);
    app.set_call_sharing(false);
    app.set_call_capture_status("".into());
    app.set_call_local_preview(slint::Image::default());
    app.set_call_local_preview_status("".into());
    app.set_call_stream_diagnostics("".into());
    app.set_calling_feedback("".into());
}

pub fn setup(app: &AppWindow) -> ChatRuntime {
    setup_with_backend(app, Box::new(DemoBackend::new()))
}
pub fn setup_with_backend(app: &AppWindow, backend: Box<dyn ChatBackend>) -> ChatRuntime {
    emoji::setup(app);
    #[cfg(not(target_os = "android"))]
    history_window::setup(app);

    let state = Rc::new(RefCell::new(ChatController::new(backend)));
    state.borrow().publish(app);
    conversation::setup(app, state.clone());
    #[cfg(not(target_os = "android"))]
    let browsing = browse::setup(app, state.clone());
    let weak_response = app.as_weak();
    let response_state = state.clone();
    app.on_chat_respond_friend(move |id, accept| {
        if let Err(error) = response_state.borrow_mut().backend.respond_friend(id.as_str(), accept) {
            if let Some(app) = weak_response.upgrade() { app.set_chat_status(error.into()); }
        }
    });
    let weak = app.as_weak();
    app.on_start_clicked(move || {
        if let Some(app) = weak.upgrade() {
            if app.get_call_active() {
                app.set_page(0);
                return;
            }
            app.set_call_search("".into());
            app.set_call_selected_id(app.get_chat_active_id());
            app.set_call_status("".into());
            refresh_call_contacts(&app);
            app.set_call_open(true);
        }
    });
    let weak = app.as_weak();
    app.on_call_searched(move |value| {
        if let Some(app) = weak.upgrade() {
            app.set_call_search(value);
            app.set_call_status("".into());
            refresh_call_contacts(&app);
        }
    });
    let weak = app.as_weak();
    app.on_call_selected(move |id| {
        if let Some(app) = weak.upgrade() {
            if !app
                .get_call_contacts()
                .iter()
                .any(|contact| contact.id == id)
            {
                return;
            }
            app.set_call_selected_id(id);
            app.set_call_status("".into());
            refresh_call_contacts(&app);
        }
    });
    let weak = app.as_weak();
    let call_state = state.clone();
    app.on_call_requested(move |id| {
        let Some(app) = weak.upgrade() else { return };
        if !app.get_call_open() || app.get_call_active() || id != app.get_call_selected_id() {
            return;
        }
        let mut state = call_state.borrow_mut();
        let contacts = state.backend.contacts();
        let Some(contact) = contacts.iter().find(|c| c.id == id.as_str()) else {
            app.set_call_status("This friend is no longer available.".into());
            return;
        };
        if contact.presence == Presence::Offline && app.get_incoming_call_id().is_empty() {
            app.set_call_status("This friend is offline. Choose another friend to call.".into());
            return;
        }
        let incoming =
            app.get_incoming_contact_id() == id && !app.get_incoming_call_id().is_empty();
        let result = if incoming {
            state
                .backend
                .answer_call(&id, &app.get_incoming_call_id(), true)
        } else {
            state.backend.start_call(&id)
        };
        match result {
            Ok(()) => {
                app.set_incoming_call_id("".into());
                state.ringing_started = Some(Instant::now());
                app.set_call_result("".into());
                if let Some(peer) = app.get_chat_contacts().iter().find(|c| c.id == id) {
                    app.set_call_peer(peer);
                }
                app.set_call_volumes_open(false);
                app.set_call_screen_volume(100.0);
                app.set_call_voice_volume(100.0);
                app.set_call_muted(cfg!(target_os = "android"));
                app.set_call_camera(false);
                app.set_call_sharing(false);
                app.set_calling_feedback("".into());
                app.set_page(0);
                app.set_call_connected(false);
                app.set_call_duration("00:00".into());
                app.set_call_remote_sharing(false);
                app.set_call_screen_error("".into());
                app.set_call_active(true);
                app.invoke_call_sound(1);
                if let Err(error) = state
                    .backend
                    .set_audio_settings(&id, AudioSettings::from_app(&app))
                {
                    app.set_calling_feedback(error.into());
                }
                let master = app.get_audio_output_volume().clamp(0.0, 100.0) / 100.0;
                if let Err(error) = state.backend.set_call_volumes(&id, master, master) {
                    app.set_calling_feedback(error.into());
                }
                app.set_call_open(false);
            }
            Err(error) => app.set_call_status(error.into()),
        }
    });
    let weak = app.as_weak();
    app.on_incoming_call_accepted(move || {
        if let Some(app) = weak.upgrade() {
            if app.get_incoming_call_id().is_empty() {
                return;
            }
            let contact = app.get_incoming_contact_id();
            app.set_call_open(true);
            app.set_call_selected_id(contact.clone());
            app.invoke_call_requested(contact);
        }
    });
    let weak = app.as_weak();
    let decline_state = state.clone();
    app.on_incoming_call_declined(move || {
        if let Some(app) = weak.upgrade() {
            if let Err(error) = decline_state.borrow_mut().backend.answer_call(
                &app.get_incoming_contact_id(),
                &app.get_incoming_call_id(),
                false,
            ) {
                app.set_chat_status(error.into());
            }
            app.set_incoming_call_id("".into());
            app.invoke_call_sound(0);
        }
    });
    let weak = app.as_weak();
    app.on_call_fullscreen_toggled(move || {
        let Some(app) = weak.upgrade() else { return };
        if !app.get_call_active() || !app.get_call_remote_sharing() {
            return;
        }
        let fullscreen = !app.get_call_fullscreen();
        app.window().set_fullscreen(fullscreen);
        app.set_call_fullscreen(fullscreen);
    });
    let weak = app.as_weak();
    let sharing_state = state.clone();
    app.on_call_sharing_toggled(move || {
        let Some(app) = weak.upgrade() else { return };
        if !app.get_call_active() {
            return;
        }
        let native = sharing_state.borrow().backend.local_capture_phases();
        let stopping = native
            .as_ref()
            .map(|(_, phase)| capture_pending_or_active(phase))
            .unwrap_or(app.get_call_sharing());
        let settings = CaptureSettings::from_app(&app);
        let result = if stopping {
            sharing_state
                .borrow_mut()
                .backend
                .stop_screen_share(&app.get_call_peer().id)
        } else {
            sharing_state
                .borrow_mut()
                .backend
                .start_screen_share(&app.get_call_peer().id, settings.clone())
        };
        match result {
            Ok(()) => {
                if native.is_none() {
                    app.set_call_sharing(!stopping);
                }
                app.set_call_stream_diagnostics(if stopping {
                    "".into()
                } else {
                    sharing_state
                        .borrow()
                        .backend
                        .stream_diagnostics(&app.get_call_peer().id)
                        .label()
                        .into()
                });
                app.set_call_local_preview(slint::Image::default());
                app.set_call_local_preview_status(if stopping {
                    "".into()
                } else {
                    sharing_state
                        .borrow()
                        .backend
                        .local_screen_preview_status(&app.get_call_peer().id)
                        .into()
                });
                app.set_call_share_summary(if stopping {
                    "".into()
                } else {
                    format!(
                        "{} · {} fps target · {}\n{} · audio {}",
                        settings.resolution,
                        settings.frame_rate,
                        settings.codec.to_uppercase(),
                        if settings.bitrate_bps == 0 {
                            "Automatic bitrate".into()
                        } else {
                            format!("{} Mbps target", settings.bitrate_bps as f64 / 1_000_000.0)
                        },
                        if settings.capture_audio {
                            format!("{} kbps", settings.audio.bitrate_bps / 1000)
                        } else {
                            "off".into()
                        }
                    )
                    .into()
                });
                app.set_calling_feedback(if stopping {
                    "Screen sharing stopped.".into()
                } else {
                    format!(
                        "Share requested · {} · {} fps · {} · audio {}",
                        settings.resolution,
                        settings.frame_rate,
                        settings.codec.to_uppercase(),
                        if settings.capture_audio { "on" } else { "off" }
                    )
                    .into()
                });
            }
            Err(error) => app.set_calling_feedback(error.into()),
        }
    });
    let weak = app.as_weak();
    let audio_state = state.clone();
    let settings_state = state.clone();
    let settings_app = app.as_weak();
    app.on_audio_settings_changed(move || {
        let Some(app) = settings_app.upgrade() else {
            return;
        };
        app.invoke_capture_settings_changed();
        if app.get_call_active() {
            let settings = AudioSettings::from_app(&app);
            if let Err(error) = settings_state
                .borrow_mut()
                .backend
                .set_audio_settings(&app.get_call_peer().id, settings)
            {
                app.set_calling_feedback(error.into());
            }
            app.invoke_call_volumes_changed();
        }
    });
    let camera_state = state.clone();
    let camera_app = app.as_weak();
    app.on_call_camera_toggled(move || {
        let Some(app) = camera_app.upgrade() else {
            return;
        };
        if !app.get_call_active() {
            return;
        }
        let native = camera_state.borrow().backend.local_capture_phases();
        let enabled = !native
            .as_ref()
            .map(|(phase, _)| capture_pending_or_active(phase))
            .unwrap_or(app.get_call_camera());
        let settings = enabled.then(|| CameraSettings::from_app(&app));
        match camera_state
            .borrow_mut()
            .backend
            .set_camera(&app.get_call_peer().id, settings)
        {
            Ok(()) => {
                if native.is_none() {
                    app.set_call_camera(enabled);
                }
                app.set_calling_feedback("".into());
            }
            Err(error) => app.set_calling_feedback(error.into()),
        }
    });
    app.on_call_volumes_changed(move || {
        let Some(app) = weak.upgrade() else { return };
        if !app.get_call_active() {
            return;
        }
        let screen = app.get_call_screen_volume().clamp(0.0, 100.0);
        let voice = app.get_call_voice_volume().clamp(0.0, 100.0);
        app.set_call_screen_volume(screen);
        app.set_call_voice_volume(voice);
        let master = app.get_audio_output_volume().clamp(0.0, 100.0) / 100.0;
        if let Err(error) = audio_state.borrow_mut().backend.set_call_volumes(
            &app.get_call_peer().id,
            screen / 100.0 * master,
            voice / 100.0 * master,
        ) {
            app.set_calling_feedback(error.into());
        }
    });
    #[cfg(not(target_os = "android"))]
    {
        let weak = app.as_weak();
        let toggle_state = state.clone();
        app.on_capture_audio_toggled(move |enabled| {
            let Some(app) = weak.upgrade() else { return };
            if !app.get_call_active() {
                return;
            }
            let bitrate = AudioSettings::from_app(&app).bitrate_bps;
            if let Err(error) = toggle_state.borrow_mut().backend.set_screen_audio(
                &app.get_call_peer().id,
                enabled,
                bitrate,
            ) {
                app.set_calling_feedback(error.into());
            }
        });
    }
    let weak = app.as_weak();
    let call_state = state.clone();
    app.on_call_ended(move || {
        let Some(app) = weak.upgrade() else { return };
        if !app.get_call_active() {
            return;
        }
        let peer = app.get_call_peer();
        let mut state = call_state.borrow_mut();
        match state.backend.end_call(&peer.id) {
            Ok(()) => {
                state.ringing_started = None;
                clear_call(&app);
                app.invoke_call_sound(2);
            }
            Err(error) => app.set_calling_feedback(error.into()),
        }
    });
    let weak = app.as_weak();
    let shared = state.clone();
    app.on_chat_opened(move || {
        if let Some(app) = weak.upgrade() {
            let mut s = shared.borrow_mut();
            s.viewing = true;
            let active = s.active.clone();
            s.backend.mark_read(&active);
            s.publish(&app);
        }
    });
    let weak = app.as_weak();
    let shared = state.clone();
    app.on_chat_select_contact(move |id| {
        if let Some(app) = weak.upgrade() {
            let mut s = shared.borrow_mut();
            if let Err(e) = s.select(&id) {
                s.status = e;
            }
            s.publish(&app);
        }
    });
    let weak = app.as_weak();
    let profile_state = state.clone();
    app.on_chat_view_profile(move |contact| {
        let Some(app) = weak.upgrade() else { return };
        let request = app.get_peer_profile_request().wrapping_add(1);
        app.set_peer_profile_request(request);
        app.set_peer_profile_contact(contact.clone());
        app.set_peer_profile_open(true);
        app.set_peer_profile_loading(true);
        app.set_peer_profile_error("".into());
        app.set_peer_profile_name("".into());
        app.set_peer_profile_username("".into());
        app.set_peer_profile_status("".into());
        app.set_peer_profile_initial("?".into());
        app.set_peer_profile_style(0);
        app.set_peer_profile_bio("".into());
        app.set_peer_profile_picture(slint::Image::default());
        app.set_peer_profile_background(slint::Image::default());
        app.set_peer_profile_has_picture(false);
        if let Err(error) = profile_state.borrow_mut().backend.view_profile(contact.as_str(), request) {
            app.set_peer_profile_loading(false);
            app.set_peer_profile_error(error.into());
        }
    });
    let weak = app.as_weak();
    let older_state = state.clone();
    app.on_chat_load_older(move || {
        let Some(app) = weak.upgrade() else { return };
        let mut state = older_state.borrow_mut();
        let active = state.active.clone();
        if let Err(error) = state.backend.load_older(&active) {
            state.status = error;
            state.publish(&app);
        }
    });
    let weak = app.as_weak();
    let latest_state = state.clone();
    app.on_chat_load_latest(move || {
        let Some(app) = weak.upgrade() else { return };
        let mut state = latest_state.borrow_mut();
        if let Err(error) = state.backend.load_latest() {
            state.status = error;
        }
        state.revision += 1;
        state.publish(&app);
    });
    let weak = app.as_weak();
    let reactions_state = state.clone();
    app.on_chat_toggle_reaction(move |id, emoji| {
        let Some(app) = weak.upgrade() else { return };
        let mut state = reactions_state.borrow_mut();
        let active = state.active.clone();
        if let Err(error) = state.backend.toggle_reaction(&active, id, emoji.as_str()) {
            state.status = error;
        }
        state.publish(&app);
    });
    let weak = app.as_weak();
    let shared = state.clone();
    app.on_chat_add_contact(move |name| {
        if let Some(app) = weak.upgrade() {
            let mut s = shared.borrow_mut();
            match s.backend.add_contact(&name) {
                Ok(id) => {
                    let _ = s.select(&id);
                }
                Err(e) => s.status = e,
            }
            s.publish(&app);
        }
    });
    let weak = app.as_weak();
    let shared = state.clone();
    app.on_chat_add_friend(move |value, by_link| {
        let Some(app) = weak.upgrade() else { return };
        let mut state = shared.borrow_mut();
        let request = if by_link {
            FriendRequest::Link(value.into())
        } else {
            FriendRequest::Username(value.into())
        };
        match state.backend.add_friend(request) {
            Ok(id) if id.is_empty() => {
                app.set_chat_friend_open(false);
                app.set_chat_friend_error("".into());
                state.status = "Sending friend request…".into();
                state.publish(&app);
            }
            Ok(id) => match state.select(&id) {
                Ok(()) => {
                    app.set_chat_friend_open(false);
                    app.set_chat_friend_error("".into());
                    state.publish(&app);
                }
                Err(error) => app.set_chat_friend_error(error.into()),
            },
            Err(error) => app.set_chat_friend_error(error.into()),
        }
    });
    let weak = app.as_weak();
    let shared = state.clone();
    app.on_chat_hide_message(move |id| {
        if let Some(app) = weak.upgrade() {
            let mut state = shared.borrow_mut();
            if let Err(error) = state.hide_message(id) {
                state.status = error;
            }
            state.publish(&app);
        }
    });
    let weak = app.as_weak();
    let shared = state.clone();
    app.on_chat_send_message(move |text| {
        if let Some(app) = weak.upgrade() {
            let mut s = shared.borrow_mut();
            if let Err(e) = s.send(&emoji::expand_shortcodes(
                &text,
                app.global::<crate::EmojiPicker>().get_tone(),
            )) {
                s.status = e;
            }
            s.publish(&app);
        }
    });
    let shared = state.clone();
    app.on_chat_draft_updated(move |text: SharedString| {
        let mut state = shared.borrow_mut();
        state.update_typing(!text.trim().is_empty());
        state.draft().text = text.into();
    });
    let weak = app.as_weak();
    let shared = state.clone();
    app.on_chat_edit_message(move |id| {
        if let Some(app) = weak.upgrade() {
            let mut s = shared.borrow_mut();
            let opened = match s.begin_edit(id) {
                Ok(()) => true,
                Err(e) => {
                    s.status = e;
                    false
                }
            };
            s.publish(&app);
            if opened {
                let weak = app.as_weak();
                let conversation = s.active.clone();
                slint::Timer::single_shot(std::time::Duration::ZERO, move || {
                    if let Some(app) = weak.upgrade() {
                        if app.get_chat_editing() && app.get_chat_active_id() == conversation {
                            app.set_chat_select_edit_text(true);
                            app.set_chat_focus_revision(app.get_chat_focus_revision() + 1);
                        }
                    }
                });
            }
        }
    });
    let weak = app.as_weak();
    let shared = state.clone();
    app.on_chat_delete_message(move |id| {
        if let Some(app) = weak.upgrade() {
            let mut s = shared.borrow_mut();
            if let Err(e) = s.delete(id) {
                s.status = e;
            }
            s.publish(&app);
        }
    });
    let weak = app.as_weak();
    let shared = state.clone();
    app.on_chat_cancel_edit(move || {
        if let Some(app) = weak.upgrade() {
            let mut s = shared.borrow_mut();
            s.cancel_edit();
            s.publish(&app);
        }
    });
    let weak = app.as_weak();
    let shared = state.clone();
    app.on_chat_remove_attachment(move || {
        if let Some(app) = weak.upgrade() {
            let mut s = shared.borrow_mut();
            s.draft().attachment = None;
            s.draft().extra.clear();
            s.publish(&app);
        }
    });
    #[cfg(not(target_os = "android"))]
    {
        app.on_chat_accepts_drop(|data| data.has_file_paths());
        let weak = app.as_weak();
        let shared = state.clone();
        app.on_chat_drop_files(move |data| {
            let Some(app) = weak.upgrade() else { return false };
            let mut s = shared.borrow_mut();
            if app.get_login_visible() || app.get_page() != 1 || app.get_call_open() || app.get_peer_profile_open()
                || app.get_chat_friend_open() || app.get_chat_requests_open() || !app.get_incoming_call_id().is_empty()
                || (app.get_media_open() && (app.get_media_kind() == "image" || app.get_media_fullscreen() || app.get_media_standalone())) || s.active.is_empty()
                || s.picker_busy || s.backend.is_sending(&s.active) || s.draft().editing.is_some() {
                return false;
            }
            let Ok(paths) = data.file_paths() else { return false };
            let paths: Vec<PathBuf> = paths.map(Path::to_path_buf).collect();
            if paths.is_empty() { return false; }
            let conversation = s.active.clone();
            s.picker_busy = true;
            s.status = "Preparing attachments…".into();
            s.publish(&app);
            drop(s);
            let (sender, receiver) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                // Metadata can block on slow disks: never do this on the UI thread.
                let files: Result<Vec<_>, _> = paths.into_iter().map(Attachment::from_path).collect();
                let _ = sender.send(files);
            });
            let weak = app.as_weak();
            let state_weak = Rc::downgrade(&shared);
            shared.borrow().picker_timer.start(
                slint::TimerMode::Repeated,
                std::time::Duration::from_millis(50),
                move || {
                    let Ok(files) = receiver.try_recv() else {
                        return;
                    };
                    let Some(shared) = state_weak.upgrade() else {
                        return;
                    };
                    let mut s = shared.borrow_mut();
                    s.picker_timer.stop();
                    s.picker_busy = false;
                    let Some(app) = weak.upgrade() else { return };
                    if app.get_login_visible() {
                        return;
                    }
                    s.status = match files.and_then(|files| s.stage_dropped(&conversation, files)) {
                        Ok(()) => "Files attached. Press Send when ready.".into(),
                        Err(error) => error,
                    };
                    s.publish(&app);
                    app.set_chat_focus_revision(app.get_chat_focus_revision().wrapping_add(1));
                },
            );
            true
        });
    }
    let media_modes: &[bool] = if cfg!(target_os = "android") {
        &[false, true]
    } else {
        &[false]
    };
    for &media_only in media_modes {
        let weak = app.as_weak();
        let shared = state.clone();
        let handler = move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = shared.borrow_mut();
            if s.picker_busy || s.draft().editing.is_some() {
                return;
            }
            s.picker_busy = true;
            s.status = if media_only {
                "Choose a photo or video…"
            } else {
                "Choose a file…"
            }
            .into();
            let conversation = s.active.clone();
            let picker_epoch = s.picker_generation;
            s.publish(&app);
            drop(s);
            let weak = app.as_weak();
            let shared = shared.clone();
            // Keep Rc on the UI thread; only the picker result and conversation ID cross threads.
            let (sender, receiver) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = sender.send((conversation, choose_attachment(media_only)));
            });
            let state_weak = Rc::downgrade(&shared);
            shared.borrow().picker_timer.start(
                slint::TimerMode::Repeated,
                std::time::Duration::from_millis(50),
                move || {
                    if let Ok((conversation, result)) = receiver.try_recv() {
                        let Some(shared) = state_weak.upgrade() else {
                            return;
                        };
                        let mut s = shared.borrow_mut();
                        s.picker_timer.stop();
                        s.picker_busy = false;
                        if let Some(app) = weak.upgrade() {
                            if app.get_login_visible() || s.picker_generation != picker_epoch {
                                return;
                            }
                            s.status.clear();
                            match result {
                                Ok(Some(a)) => {
                                    let draft = s.drafts.entry(conversation).or_default();
                                    if let Some((_, previous_attachment)) = draft.previous.as_mut()
                                    {
                                        *previous_attachment = Some(a);
                                    } else {
                                        // The supplied composer owns one attachment: choosing
                                        // another replaces it rather than sending hidden extras.
                                        draft.attachment = Some(a);
                                        draft.extra.clear();
                                    }
                                }
                                Ok(None) => {}
                                Err(e) => s.status = e,
                            }
                            s.publish(&app);
                        }
                    }
                },
            );
        };
        if media_only {
            #[cfg(target_os = "android")]
            app.on_chat_pick_media(handler);
        } else {
            app.on_chat_pick_attachment(handler);
        }
    }
    let cancel_state = state.clone();
    let cancel_app = app.as_weak();
    app.on_chat_cancel_send(move || {
        let Some(app) = cancel_app.upgrade() else {
            return;
        };
        let mut state = cancel_state.borrow_mut();
        let active = state.active.clone();
        if let Err(error) = state.backend.cancel_send(&active) {
            state.status = error;
        }
        state.publish(&app);
    });
    let discard_state = state.clone();
    let weak_discard = app.as_weak();
    app.on_chat_discard_send(move || {
        if let Some(app) = weak_discard.upgrade() {
            let mut state = discard_state.borrow_mut();
            let conversation = state.active.clone();
            match state.backend.discard_send(&conversation) {
                Ok(()) => {
                    *state.draft() = Draft::default();
                    state.status = "Failed send discarded.".into();
                }
                Err(error) => state.status = error,
            }
            state.publish(&app);
        }
    });
    let preview_requests = Rc::new(RefCell::new(HashMap::new()));
    let saves = preview_requests.clone();
    let weak = app.as_weak();
    app.on_chat_save_attachment_requested(move |id, index| {
        if let Some(app) = weak.upgrade() {
            saves.borrow_mut().insert(
                (app.get_chat_active_id().to_string(), id, index),
                AttachmentIntent::Save,
            );
        }
    });
    let previews = preview_requests.clone();
    let weak = app.as_weak();
    let playback_state = state.clone();
    app.on_chat_preview_attachment_at(move |id, index| {
        if let Some(app) = weak.upgrade() {
            let streaming = playback_state.try_borrow_mut().ok().map(|mut state| {
                let conversation=state.active.clone();
                state.backend.play_attachment(&conversation,id,index)
            }).unwrap_or(Ok(None));
            match streaming {
                Ok(Some(url)) => {
                    app.invoke_chat_open_media(url.into());
                    #[cfg(not(target_os = "android"))]
                    if app.get_media_kind() == "video" {
                        let inline = app.global::<crate::ChatAudio>();
                        inline.set_stream_message(id);
                        inline.set_stream_index(index);
                        inline.set_stream_conversation(app.get_chat_active_id());
                        app.set_media_standalone(false);
                    }
                    return;
                }
                Err(error) => { app.set_chat_status(error.into()); return; }
                Ok(None) => {}
            }
            let path = app
                .get_chat_messages()
                .iter()
                .find(|m| m.id == id)
                .and_then(|m| {
                    if index == 0 {
                        Some(m.attachment_path)
                    } else {
                        m.extra_attachments
                            .iter()
                            .find(|a| a.index == index)
                            .map(|a| a.path)
                    }
                })
                .unwrap_or_default();
            if !path.is_empty() {
                app.invoke_chat_open_media(path);
                return;
            }
            previews.borrow_mut().insert(
                (app.get_chat_active_id().to_string(), id, index),
                AttachmentIntent::Preview,
            );
            app.invoke_chat_fetch_attachment_at(id, index);
        }
    });
    let weak = app.as_weak();
    app.on_chat_preview_attachment(move |id| {
        if let Some(app) = weak.upgrade() {
            app.invoke_chat_preview_attachment_at(id, 0);
        }
    });
    #[cfg(not(target_os = "android"))]
    let nearby = {
        let nearby = Rc::new(RefCell::new((String::new(), std::collections::HashSet::new(), false)));
        let visible = nearby.clone();
        app.on_chat_attachment_nearby(move |conversation, id, near| {
            let mut visible = visible.borrow_mut();
            if visible.0 != conversation.as_str() {
                visible.0 = conversation.to_string();
                visible.1.clear();
                visible.2 = true;
            }
            visible.2 |= if near { visible.1.insert(id) } else { visible.1.remove(&id) };
        });
        let requests = preview_requests.clone();
        let weak = app.as_weak();
        app.on_chat_save_remote_at(move |id, index| {
            if let Some(app) = weak.upgrade() {
                requests.borrow_mut().remove(&(app.get_chat_active_id().to_string(), id, index));
                app.invoke_chat_fetch_attachment_at(id, index);
            }
        });
        nearby
    };
    let mut auto_previews = std::collections::HashSet::new();
    let mut preview_conversation = String::new();
    let mut preload_revision = (-1, -1, -1, -1);
    let (events, receiver) = std::sync::mpsc::channel();
    let weak = app.as_weak();
    let mut invitation_deadline = None;
    let incoming_timer = slint::Timer::default();
    #[cfg(not(target_os = "android"))]
    let poll_browse = browsing.poll.clone();
    #[cfg(not(target_os = "android"))]
    let audio_runtime = {
        let chat = state.clone();
        audio::setup(app, move || chat.try_borrow().ok()?.backend.microphone_monitor())
    };
    #[cfg(target_os = "android")]
    let audio_runtime = audio::setup(app);
    incoming_timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(if cfg!(target_os = "android") { 120 } else { 50 }),
        move || {
            let Some(app) = weak.upgrade() else { return };
            #[cfg(not(target_os = "android"))]
            poll_browse();
            if invitation_deadline.is_some_and(|deadline| deadline <= chrono::Utc::now()) {
                invitation_deadline = None;
                if !app.get_incoming_call_id().is_empty() {
                    app.set_incoming_call_id("".into());
                    if !app.get_call_active() {
                        app.invoke_call_sound(0);
                    }
                }
            }
            let mut state = state.borrow_mut();
            let playback_path = if app.get_media_open() { app.global::<crate::ChatAudio>().get_path() } else { "".into() };
            let completed = !app.get_media_playing() && app.get_media_duration() > 0.0 && app.get_media_position() >= app.get_media_duration();
            if !state.backend.playback_state(playback_path.as_str(), !app.get_media_playing() && !app.get_media_loading(), completed) {
                app.invoke_media_dismissed();
            }
            state.viewing = app.get_page() == 1;
            state.follow_incoming = app.get_chat_at_bottom();
            if preview_conversation != state.active {
                preview_conversation = state.active.clone();
                auto_previews.clear();
            }
            let avatars_changed = state.avatar_cache.borrow_mut().poll();
            let mut updated = state.expire_typing() || avatars_changed;
            let polled = state.backend.poll_events();
            for event in polled.into_iter().chain(receiver.try_iter()) {
                match &event {
                    ChatEvent::ProfileImageShared(result) => { app.set_profile_feedback(match result {Ok(())=>"Profile image shared.".into(),Err(error)=>error.clone().into()});continue; }
                    ChatEvent::FriendRequests(requests) => {
                        let rows = requests.iter().map(|c| ChatContact { id:c.id.clone().into(),name:c.name.clone().into(),presence:c.presence.label().into(),avatar:Default::default(),unread:c.unread as i32 }).collect::<Vec<_>>();
                        app.set_chat_requests(ModelRc::new(VecModel::from(rows)));
                        continue;
                    }
                    ChatEvent::OwnProfileImages { avatar, banner, clear_missing, .. } if !app.get_login_visible() => {
                        if avatar.is_some() || *clear_missing {
                            app.invoke_profile_image_loaded(avatar.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default().into(), false);
                        }
                        if banner.is_some() || *clear_missing {
                            app.invoke_profile_image_loaded(banner.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default().into(), true);
                        }
                        continue;
                    }
                    ChatEvent::PeerProfileChanged { contact } => {
                        if app.get_peer_profile_open() && app.get_peer_profile_contact().as_str() == contact {
                            // Fence any older image/text response without closing the card.
                            let request = app.get_peer_profile_request().wrapping_add(1);
                            app.set_peer_profile_request(request);
                            app.set_peer_profile_loading(true);
                            app.set_peer_profile_error("".into());
                            if let Err(error) = state.backend.view_profile(contact, request) {
                                app.set_peer_profile_loading(false);
                                app.set_peer_profile_error(error.into());
                            }
                        }
                        continue;
                    }
                    ChatEvent::PublicProfile { contact, request, user, name, bio, status, style, primary, secondary, avatar, banner }
                        if app.get_peer_profile_open() && app.get_peer_profile_contact().as_str() == contact && app.get_peer_profile_request() == *request => {
                        app.set_peer_profile_loading(false);
                        app.set_peer_profile_name(name.clone().into());
                        app.set_peer_profile_username(user.clone().into());
                        app.set_peer_profile_bio(bio.clone().into());
                        app.set_peer_profile_status(status.clone().into());
                        app.set_peer_profile_initial(screenshare::network::models::initials(name).into());
                        app.set_peer_profile_style(*style);
                        app.set_peer_profile_primary(crate::profile::public_color(primary));
                        app.set_peer_profile_secondary(crate::profile::public_color(secondary));
                        let picture = avatar.as_ref().and_then(|p| screenshare::profile_images::load(p).ok());
                        app.set_peer_profile_has_picture(picture.is_some());
                        app.set_peer_profile_picture(picture.unwrap_or_default());
                        app.set_peer_profile_background(banner.as_ref().and_then(|p| screenshare::profile_images::load(p).ok()).unwrap_or_default());
                        continue;
                    }
                    ChatEvent::PublicProfileFailed { contact, request, error }
                        if app.get_peer_profile_open() && app.get_peer_profile_contact().as_str() == contact && app.get_peer_profile_request() == *request => {
                        app.set_peer_profile_loading(false);
                        app.set_peer_profile_error(error.clone().into());
                        continue;
                    }
                    _ => {}
                }
                if matches!(event, ChatEvent::Reset) {
                    app.set_chat_requests(ModelRc::new(VecModel::from(Vec::<ChatContact>::new())));
                    app.set_chat_requests_open(false);
                    app.set_peer_profile_open(false);
                    app.set_peer_profile_picture(slint::Image::default());
                    app.set_peer_profile_background(slint::Image::default());
                    preview_requests.borrow_mut().clear();
                    auto_previews.clear();
                    #[cfg(not(target_os = "android"))]
                    {
                        nearby.borrow_mut().1.clear();
                    }
                }
                if let ChatEvent::AttachmentReady {
                    conversation,
                    id,
                    index,
                } = &event
                {
                    state.publish(&app);
                    let intent =
                        preview_requests
                            .borrow_mut()
                            .remove(&(conversation.clone(), *id, *index));
                    match intent {
                        Some(AttachmentIntent::Preview) => {
                            if conversation == &state.active {
                                app.invoke_chat_preview_attachment_at(*id, *index);
                            }
                        }
                        Some(AttachmentIntent::Preload) => {}
                        Some(AttachmentIntent::Save) | None => {
                            if conversation == &state.active {
                                app.invoke_chat_download_attachment_at(*id, *index);
                            } else {
                                state.status =
                                    "Attachment is ready. Return to its conversation to save it."
                                        .into();
                            }
                        }
                    }
                }
                if let ChatEvent::AttachmentFailed {
                    conversation,
                    id,
                    index,
                    error,
                } = &event
                {
                    let intent = preview_requests
                        .borrow_mut()
                        .remove(&(conversation.clone(), *id, *index));
                    if conversation == &state.active
                        && !matches!(intent, Some(AttachmentIntent::Preload))
                    {
                        state.status = error.clone();
                    }
                }
                if let ChatEvent::CaptureFailed(error) = &event {
                    app.set_call_sharing(false);
                    app.set_call_camera(false);
                    app.set_calling_feedback(error.clone().into());
                }
                if let ChatEvent::IncomingCall {
                    conversation,
                    call_id,
                    caller,
                    expires_at,
                } = &event
                {
                    if !app.get_call_active() && app.get_incoming_call_id().as_str() != call_id {
                        invitation_deadline = Some(*expires_at);
                        app.set_incoming_contact_id(conversation.clone().into());
                        app.set_incoming_caller(caller.clone().into());
                        let contact = app
                            .get_chat_contacts()
                            .iter()
                            .find(|c| c.id.as_str() == conversation)
                            .unwrap_or_else(|| ChatContact {
                                id: conversation.clone().into(),
                                name: caller.clone().into(),
                                ..ChatContact::default()
                            });
                        app.set_incoming_contact(contact);
                        app.set_incoming_preview(false);
                        app.set_incoming_call_id(call_id.clone().into());
                        app.invoke_incoming_call_notification(caller.clone().into());
                        app.invoke_call_sound(1);
                    }
                }
                if let ChatEvent::CallInvitationClosed { call_id } = &event {
                    if app.get_incoming_call_id().as_str() == call_id {
                        app.set_incoming_call_id("".into());
                        if !app.get_call_active() {
                            app.invoke_call_sound(0);
                        }
                    }
                }
                if matches!(event, ChatEvent::Reset) {
                    app.set_incoming_call_id("".into());
                }
                if let ChatEvent::CallFailed {conversation,error}=&event {
                    if app.get_call_active() && app.get_call_peer().id.as_str()==conversation {clear_call(&app);app.set_call_result(error.clone().into());app.set_page(0);app.invoke_call_sound(0);}
                    continue;
                }
                if let ChatEvent::CallEnded { conversation } = &event {
                    if app.get_incoming_contact_id().as_str() == conversation {
                        app.set_incoming_call_id("".into());
                        app.invoke_call_sound(0);
                    }
                    if app.get_call_peer().id.as_str() == conversation {
                        clear_call(&app);
                        app.invoke_call_sound(0);
                    }
                }
                if let ChatEvent::Failure(error) = &event {
                    if app.get_call_active() {
                        app.set_calling_feedback(error.clone().into());
                    }
                    if app.get_page() == 3 {
                        app.set_profile_feedback(error.clone().into());
                    }
                }
                let notify = state.should_notify(&event);
                #[cfg(not(target_os = "android"))]
                let preview = match &event {
                    ChatEvent::MessageUpsert(message) if notify => Some(notification_preview(message)),
                    _ => None,
                };
                if let Err(error) = state.receive(event) {
                    state.status = error;
                } else {
                    #[cfg(not(target_os = "android"))]
                    if let Some((sender, body)) = preview {
                        app.invoke_chat_notification(sender, body);
                    }
                    #[cfg(target_os = "android")]
                    if notify {
                        app.invoke_chat_notification();
                    }
                }
                updated = true;
            }
            if updated
                || app.get_chat_sending() != state.backend.is_sending(&state.active)
                || app.get_chat_transferring() != state.backend.transfers_active(&state.active)
                || app.get_chat_can_discard() != state.backend.can_discard_send(&state.active)
            {
                state.publish(&app);
            }
            let media_revision = (
                app.get_page(),
                app.get_chat_media_revision(),
                app.get_chat_media_viewport_revision(),
                app.get_chat_media_epoch(),
            );
            if app.get_page() == 1 && preload_revision != media_revision {
                preload_revision = media_revision;
                #[cfg(not(target_os = "android"))]
                let model = if app.get_chat_history_virtual() {
                    app.get_chat_history_rows()
                } else {
                    app.get_chat_messages()
                };
                #[cfg(target_os = "android")]
                let model = app.get_chat_messages();
                let mut messages: Vec<_> = model
                    .iter()
                    .filter(|message| app.invoke_chat_media_priority(message.id) < 2)
                    .collect();
                messages.sort_by_key(|message| app.invoke_chat_media_priority(message.id));
                let interested: HashSet<_> = messages.iter().map(|message| message.id).collect();
                auto_previews.retain(|(_, id, _)| interested.contains(id));
                let mut requests = Vec::new();
                for message in messages {
                    for (index, file) in state
                        .backend
                        .attachments(&state.active, message.id)
                        .iter()
                        .enumerate()
                    {
                        let priority =
                            app.invoke_chat_media_attachment_priority(message.id, index as i32);
                        if priority < 2
                            && file.path.as_os_str().is_empty()
                            && file.preview_kind() == "image"
                            && file.bytes
                                <= if file.preview_kind() == "image"
                                    || cfg!(target_os = "android") && file.preview_kind() == "video"
                                {
                                    32 * 1024 * 1024
                                } else {
                                    8 * 1024 * 1024
                                }
                            && !auto_previews.contains(&(state.active.clone(), message.id, index))
                        {
                            requests.push((priority, message.id, index));
                        }
                    }
                }
                dispatch_attachment_preloads(
                    &state.active,
                    requests,
                    &mut auto_previews,
                    &preview_requests,
                    |id, index| app.invoke_chat_fetch_attachment_at(id, index),
                );
            }
            if app.get_call_active() {
                if app.get_call_remote_sharing() && !app.get_call_sharing() {
                    app.set_call_stream_diagnostics(
                        state
                            .backend
                            .stream_diagnostics(&app.get_call_peer().id)
                            .label()
                            .into(),
                    );
                }
                if app.get_call_sharing() {
                    let frame = state
                        .backend
                        .local_screen_preview(&app.get_call_peer().id)
                        .unwrap_or_default();
                    app.set_call_local_preview_status(if frame.size().width > 0 {
                        "".into()
                    } else {
                        state
                            .backend
                            .local_screen_preview_status(&app.get_call_peer().id)
                            .into()
                    });
                    app.set_call_local_preview(frame);
                    let diagnostics = state.backend.stream_diagnostics(&app.get_call_peer().id);
                    if let Some(native) = &diagnostics.native {
                        app.set_call_share_summary(
                            format!(
                                "{} · {}{}",
                                native.status,
                                native
                                    .codec
                                    .as_deref()
                                    .unwrap_or("codec awaiting verification"),
                                native
                                    .fallback
                                    .as_ref()
                                    .map(|reason| format!(" · {reason}"))
                                    .unwrap_or_default()
                            )
                            .into(),
                        );
                    }
                    app.set_call_stream_diagnostics(diagnostics.label().into());
                }
                if let Some((camera, screen)) = state.backend.local_capture_phases() {
                    app.set_call_camera(camera == "active");
                    app.set_call_sharing(screen == "active");
                    app.set_call_capture_status(
                        format!(
                            "Camera: {} · Screen: {} · App sound: {}",
                            capture_phase_label(&camera),
                            capture_phase_label(&screen),
                            if state.backend.local_screen_audio_active() {
                                "active"
                            } else {
                                "off"
                            }
                        )
                        .into(),
                    );
                    if screen != "active" {
                        app.set_call_local_preview(slint::Image::default());
                    }
                }
                if let Some(snapshot) = state.backend.call_snapshot(&app.get_call_peer().id) {
                    if snapshot.accepted && state.ringing_started.is_some() {
                        state.ringing_started = None;
                        app.invoke_call_sound(0);
                    }
                    app.set_call_status(if snapshot.connected { "Connected" } else if snapshot.accepted { "Connecting…" } else { "Ringing…" }.into());
                    app.set_call_connected(snapshot.connected);
                    app.set_call_duration(call_duration(snapshot.elapsed_seconds).into());
                    if app.get_call_fullscreen() && !(snapshot.connected && snapshot.remote_sharing)
                    {
                        app.window().set_fullscreen(false);
                        app.set_call_fullscreen(false);
                    }
                    app.set_call_remote_sharing(snapshot.connected && snapshot.remote_sharing);
                    app.set_call_screen_error(snapshot.screen_error.into());
                }
                if ringing_expired(
                    state.ringing_started,
                    app.get_call_connected(),
                    Instant::now(),
                ) {
                    let peer = app.get_call_peer();
                    if let Err(error) = state.backend.end_call(&peer.id) {
                        eprintln!("Could not cancel unanswered call: {error}");
                    }
                    state.ringing_started = None;
                    clear_call(&app);
                    app.set_call_result(
                        format!("{} didn’t answer. Please try again later.", peer.name).into(),
                    );
                    app.set_page(0);
                    app.invoke_call_sound(3);
                }
            }
        },
    );
    ChatRuntime {
        events,
        _incoming_timer: incoming_timer,
        #[cfg(not(target_os = "android"))]
        _browse: browsing,
        _media: media::setup(app),
        _downloads: downloads::setup(app),
        _audio: audio_runtime,
    }
}

#[cfg(test)]
#[path = "chat_preload_tests.rs"]
mod preload_tests;

#[cfg(test)]
mod tests {
    use super::*;
    fn controller() -> ChatController {
        let mut controller = ChatController::new(Box::new(DemoBackend::new()));
        controller.viewing = true;
        controller
    }
    #[cfg(not(target_os = "android"))]
    #[test]
    fn file_drop_callback_stages_multiple_files_and_rejects_logged_out_or_settings_drops() {
        use slint::platform::{software_renderer::{MinimalSoftwareWindow, RepaintBufferType}, Platform, WindowAdapter};
        struct Headless(Rc<MinimalSoftwareWindow>);
        impl Platform for Headless {
            fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> { Ok(self.0.clone()) }
        }
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window))).unwrap();
        let app = AppWindow::new().unwrap();
        let _runtime = setup(&app);
        let root = tempfile::tempdir().unwrap();
        let a = root.path().join("first.txt");
        let b = root.path().join("second.txt");
        std::fs::write(&a, "one").unwrap();
        std::fs::write(&b, "two").unwrap();
        let mut data = slint::DataTransfer::default();
        data.set_file_paths([&a, &b]);
        assert!(app.invoke_chat_accepts_drop(data.clone()));
        assert!(!app.invoke_chat_accepts_drop(slint::DataTransfer::default()));
        assert!(!app.invoke_chat_drop_files(data.clone()));
        app.set_login_visible(false);
        app.set_page(2);
        assert!(!app.invoke_chat_drop_files(data.clone()));
        app.set_page(1);
        assert!(app.invoke_chat_drop_files(data));
        let deadline = Instant::now() + std::time::Duration::from_secs(3);
        while app.get_chat_picking_attachment() {
            assert!(Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(20));
            slint::platform::update_timers_and_animations();
        }
        assert_eq!(app.get_chat_draft_attachments().row_count(), 2);
        assert!(app.get_chat_status().contains("Press Send"));
        app.invoke_chat_remove_attachment();
        assert_eq!(app.get_chat_draft_attachments().row_count(), 0);
    }
    #[cfg(not(target_os = "android"))]
    #[test]
    fn dropped_files_stay_in_original_draft_and_are_not_sent_automatically() {
        let root = tempfile::tempdir().unwrap();
        let a = root.path().join("first file.txt");
        let b = root.path().join("second.txt");
        std::fs::write(&a, "one").unwrap();
        std::fs::write(&b, "two").unwrap();
        let mut state = ChatController::new(Box::new(DemoBackend::new()));
        let count = state.backend.messages("alex").len();
        state.draft().text = "keep my caption".into();
        state.stage_dropped("alex", vec![Attachment::from_path(a.clone()).unwrap(), Attachment::from_path(b.clone()).unwrap(), Attachment::from_path(a.clone()).unwrap()]).unwrap();
        assert_eq!(state.backend.messages("alex").len(), count);
        assert_eq!(state.draft().text, "keep my caption");
        assert_eq!(state.draft().attachment.as_ref().unwrap().path, a);
        assert_eq!(state.draft().extra.len(), 1);
        state.select("mika").unwrap();
        assert!(state.draft().attachment.is_none());
        assert!(state.stage_dropped("missing-conversation", vec![]).is_err());
        state.select("alex").unwrap();
        state.begin_edit(2).unwrap();
        assert!(state.stage_dropped("alex", vec![Attachment::from_path(b).unwrap()]).is_err());
        state.cancel_edit();
        assert_eq!(state.draft().extra.len(), 1);
        assert!(Attachment::from_path(root.path().into()).is_err());
        assert!(Attachment::from_path(root.path().join("missing")).is_err());
    }
    #[test]
    fn session_reset_drops_undelivered_picker_sources() {
        use slint::platform::{
            software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
            Platform, WindowAdapter,
        };
        struct Headless;
        impl Platform for Headless {
            fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
                Ok(MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer))
            }
        }
        slint::platform::set_platform(Box::new(Headless)).unwrap();
        let mut state = controller();
        let source = std::sync::Arc::new(());
        let (sender, receiver) = std::sync::mpsc::channel();
        sender.send(source.clone()).unwrap();
        state.picker_timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_secs(3600),
            move || {
                let _ = receiver.try_recv();
            },
        );
        assert_eq!(std::sync::Arc::strong_count(&source), 2);
        state.receive(ChatEvent::Reset).unwrap();
        assert_eq!(
            std::sync::Arc::strong_count(&source),
            1,
            "session reset retained a queued picker source"
        );
    }
    #[cfg(not(target_os = "android"))]
    fn headless_chat_window() -> AppWindow {
        use slint::platform::{
            software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
            Platform, WindowAdapter,
        };
        struct Headless;
        impl Platform for Headless {
            fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
                Ok(MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer))
            }
        }

        slint::platform::set_platform(Box::new(Headless)).unwrap();
        AppWindow::new().unwrap()
    }

    #[cfg(not(target_os = "android"))]
    #[test]
    fn notification_delivers_incoming_text_once_after_acceptance() {
        let app = headless_chat_window();
        let runtime = setup(&app);
        let received = Rc::new(RefCell::new(Vec::new()));
        let observed = received.clone();
        app.on_chat_notification(move |sender, body| {
            observed.borrow_mut().push((sender.to_string(), body.to_string()));
        });
        let mut message = controller().backend.messages("alex")[0].clone();
        message.id = 500;
        message.author = "Ola".into();
        message.body = "Cześć 😊".into();
        message.outgoing = false;
        message.edited = false;
        for _ in 0..2 {
            runtime.events.send(ChatEvent::MessageUpsert(message.clone())).unwrap();
        }
        message.conversation = "missing".into();
        runtime.events.send(ChatEvent::MessageUpsert(message)).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(70));
        slint::platform::update_timers_and_animations();
        assert_eq!(&*received.borrow(), &[("Ola".to_string(), "Cześć 😊".to_string())]);
    }

    #[cfg(not(target_os = "android"))]
    #[test]
    fn tail_append_keeps_published_rows_until_their_order_changes() {
        let app = headless_chat_window();
        let mut state = controller();
        state.publish(&app);

        let original = app.get_chat_messages();
        let original_ids = original.iter().map(|message| message.id).collect::<Vec<_>>();
        let mut edited = state.visible_messages().into_iter().next().unwrap();
        edited.body = "Updated message".into();
        edited.edited = true;
        let incoming = Message {
            id: 100,
            body: "Incoming at the tail".into(),
            edited: false,
            ..edited.clone()
        };
        state.receive(ChatEvent::MessageUpsert(edited)).unwrap();
        state
            .receive(ChatEvent::MessageUpsert(incoming.clone()))
            .unwrap();
        state.publish(&app);

        let appended = app.get_chat_messages();
        let appended_ids = appended.iter().map(|message| message.id).collect::<Vec<_>>();
        assert_eq!(appended_ids, [original_ids, vec![incoming.id]].concat());
        assert_eq!(appended.row_data(0).unwrap().body, "Updated message");
        assert!(
            original == appended,
            "appending at the tail should retain the same history model"
        );

        state
            .receive(ChatEvent::MessageDeleted {
                conversation: incoming.conversation,
                id: appended_ids[0],
            })
            .unwrap();
        state.publish(&app);
        let after_delete = app.get_chat_messages();
        assert!(
            after_delete != appended,
            "deleting an earlier row must cancel presses on the old model"
        );
        assert_eq!(
            after_delete.iter().map(|message| message.id).collect::<Vec<_>>(),
            appended_ids[1..]
        );
    }


    #[test]
    fn uncached_private_attachments_keep_their_preview_category() {
        for (name, expected) in [
            ("photo.png", "image"),
            ("sound.flac", "audio"),
            ("clip.webm", "video"),
            ("notes.txt", "file"),
        ] {
            let file = Attachment {
                #[cfg(target_os = "android")]
                import_lease: None,
                path: PathBuf::new(),
                name: name.into(),
                bytes: 42,
                mime: String::new(),
            };
            assert_eq!(file.preview_kind(), expected);
        }
    }
    #[test]
    fn social_legacy_photo_mime_is_used_before_the_cache_file_exists() {
        let file = Attachment {
            #[cfg(target_os = "android")]
            import_lease: None,
            path: PathBuf::new(),
            name: "old-upload.bin".into(),
            bytes: 12 * 1024 * 1024,
            mime: "image/jpeg".into(),
        };
        assert_eq!(file.preview_kind(), "image");
        assert!(!file.path.is_file());
    }
    #[test]
    #[cfg(not(target_os = "android"))]
    fn notification_shows_sender_and_bounded_message_text() {
        let mut message = controller().backend.messages("alex")[0].clone();
        message.author = "Ola".into();
        message.body = "  Cześć!\n<hej> & 😊\0".into();
        let (sender, body) = notification_preview(&message);
        assert_eq!(sender.as_str(), "Ola");
        assert_eq!(body.as_str(), "Cześć! <hej> & 😊");
        message.body = "🦀".repeat(241);
        assert_eq!(notification_preview(&message).1.as_str(), format!("{}…", "🦀".repeat(240)));
        message.body.clear();
        message.attachment = Some(Attachment {
            path: PathBuf::from("private/path"), name: "test".into(), bytes: 42, mime: String::new(),
        });
        assert_eq!(notification_preview(&message).1.as_str(), "Attachment");
    }
    #[test]
    fn notifications_only_play_for_new_incoming_messages() {
        let mut state = controller();
        let mut message = state.backend.messages("alex")[0].clone();
        assert!(!state.should_notify(&ChatEvent::MessageUpsert(message.clone())));
        message.id = 1000;
        assert!(state.should_notify(&ChatEvent::MessageUpsert(message.clone())));
        message.outgoing = true;
        assert!(!state.should_notify(&ChatEvent::MessageUpsert(message.clone())));
        message.outgoing = false;
        message.edited = true;
        assert!(!state.should_notify(&ChatEvent::MessageUpsert(message.clone())));
        message.edited = false;
        state
            .receive(ChatEvent::MessageUpsert(message.clone()))
            .unwrap();
        assert!(!state.should_notify(&ChatEvent::MessageUpsert(message.clone())));
        state.hide_message(message.id).unwrap();
        state
            .receive(ChatEvent::MessageDeleted {
                conversation: "alex".into(),
                id: message.id,
            })
            .unwrap();
        assert!(!state.should_notify(&ChatEvent::MessageUpsert(message.clone())));
        message.conversation = "ren".into();
        assert!(state.should_notify(&ChatEvent::MessageUpsert(message)));
    }
    #[test]
    fn demo_answer_and_share_states_and_duration() {
        use std::time::Duration;
        assert!(!demo_call_snapshot("alex", Duration::from_secs(1)).connected);
        assert!(!demo_call_snapshot("mika", Duration::from_secs(60)).connected);
        let alex = demo_call_snapshot("alex", Duration::from_secs(14));
        assert!(alex.connected);
        assert!(!alex.remote_sharing);
        assert_eq!(alex.elapsed_seconds, 12);
        let ren = demo_call_snapshot("ren", Duration::from_secs(3));
        assert!(ren.connected && ren.remote_sharing);
        assert!(ren.screen_error.contains("contact support"));
        assert!(!demo_call_snapshot("ren", Duration::from_secs(2)).remote_sharing);
        assert_eq!(call_duration(12), "00:12");
        assert_eq!(call_duration(62), "01:02");
        assert_eq!(call_duration(3601), "01:00:01");
        let mut backend = DemoBackend::new();
        backend.start_call("ren").unwrap();
        assert!(backend.call_snapshot("alex").is_none());
        backend.end_call("ren").unwrap();
        assert!(backend.call_snapshot("ren").is_none());
    }
    #[test]
    fn demo_call_can_be_cancelled_and_restarted() {
        let mut backend = DemoBackend::new();
        assert!(backend.start_call("missing").is_err());
        assert!(backend.start_call("kai").is_err());
        backend.start_call("mika").unwrap();
        assert!(backend.start_call("ren").is_err());
        assert!(backend.end_call("ren").is_err());
        assert!(backend.start_call("ren").is_err());
        backend.end_call("mika").unwrap();
        backend.start_call("ren").unwrap();
        backend.end_call("ren").unwrap();
    }
    #[test]
    fn unanswered_deadline_only_applies_to_ringing_calls() {
        use std::time::Duration;
        let start = Instant::now();
        assert!(!ringing_expired(
            Some(start),
            false,
            start + Duration::from_millis(29_999)
        ));
        assert!(ringing_expired(
            Some(start),
            false,
            start + Duration::from_secs(30)
        ));
        assert!(!ringing_expired(
            Some(start),
            true,
            start + Duration::from_secs(60)
        ));
        assert!(!ringing_expired(
            None,
            false,
            start + Duration::from_secs(60)
        ));
    }
    #[test]
    fn demo_sharing_keeps_capture_settings_and_remote_state_separate() {
        let mut backend = DemoBackend::new();
        let settings = CaptureSettings {
            monitor: "DP-2".into(),
            microphone: "usb-mic".into(),
            resolution: "2560x1440".into(),
            frame_rate: 120,
            capture_audio: false,
            bitrate_bps: 12_000_000,
            codec: "av1".into(),
            audio: capture_settings::AudioSettings::default(),
        };
        assert!(backend.start_screen_share("ren", settings.clone()).is_err());
        backend.start_call("ren").unwrap();
        assert!(backend
            .start_screen_share("alex", settings.clone())
            .is_err());
        backend.start_screen_share("ren", settings.clone()).unwrap();
        assert_eq!(backend.sharing_settings, Some(settings.clone()));
        assert!(!backend.call_snapshot("ren").unwrap().remote_sharing);
        backend.stop_screen_share("ren").unwrap();
        assert_eq!(backend.sharing_settings, None);
        backend.start_screen_share("ren", settings).unwrap();
        backend.end_call("ren").unwrap();
        assert_eq!(backend.sharing_settings, None);
    }
    #[test]
    fn audio_and_camera_preferences_reach_call_backend() {
        let mut backend = DemoBackend::new();
        backend.start_call("alex").unwrap();
        let audio = AudioSettings {
            microphone: "fixture-mic".into(),
            bitrate_bps: 192_000,
            input_volume: 35.0,
            output_volume: 60.0,
            processing: Default::default(),
        };
        backend.set_audio_settings("alex", audio.clone()).unwrap();
        assert_eq!(backend.audio_settings, audio);
        let camera = CameraSettings {
            device: "/dev/video2".into(),
            resolution: "1920x1080".into(),
        };
        backend.set_camera("alex", Some(camera.clone())).unwrap();
        assert_eq!(backend.camera_settings, Some(camera));
        backend.set_camera("alex", None).unwrap();
        assert!(backend.camera_settings.is_none());
        backend.end_call("alex").unwrap();
        assert!(backend
            .set_audio_settings("alex", AudioSettings::default())
            .is_err());
    }
    #[test]
    fn stream_diagnostics_report_measured_or_unavailable_values() {
        assert!(StreamDiagnostics::default().label().contains("Ping: —"));
        let stats = StreamDiagnostics {
            native: None,
            ping_ms: Some(25),
            packets_sent: Some(2000),
            packets_lost: Some(2),
            bitrate_bps: Some(6_000_000),
            frames_per_second: Some(59.8),
        };
        assert!(stats
            .label()
            .contains("Ping: 25 ms · Packets: 2000 · Lost: 2"));
        assert!(stats.label().contains("6.00 Mbps · FPS: 59.8"));
    }
    #[test]
    fn conversations_keep_separate_drafts_and_messages() {
        let mut s = controller();
        s.draft().text = "draft for alex".into();
        s.select("mika").unwrap();
        s.send("hello mika").unwrap();
        s.select("alex").unwrap();
        assert_eq!(s.draft().text, "draft for alex");
        assert!(!s
            .backend
            .messages("alex")
            .iter()
            .any(|m| m.body == "hello mika"));
        assert!(s
            .backend
            .messages("mika")
            .iter()
            .any(|m| m.body == "hello mika"));
    }
    #[test]
    fn edit_cancel_and_save_restore_unsent_draft() {
        let mut s = controller();
        s.draft().text = "unfinished draft".into();
        s.begin_edit(2).unwrap();
        s.draft().text = "changed".into();
        s.cancel_edit();
        assert_eq!(s.draft().text, "unfinished draft");
        s.begin_edit(2).unwrap();
        s.send("updated message").unwrap();
        let message = s
            .backend
            .messages("alex")
            .into_iter()
            .find(|m| m.id == 2)
            .unwrap();
        assert_eq!(message.body, "updated message");
        assert!(message.edited);
        assert_eq!(s.draft().text, "unfinished draft");
    }
    #[test]
    fn ownership_and_conversation_are_checked_by_backend() {
        let mut s = controller();
        assert!(s.backend.edit("alex", 1, "no").is_err());
        assert!(s.backend.delete("mika", 1).is_err());
        s.delete(1).unwrap();
        assert!(!s.backend.messages("alex").iter().any(|m| m.id == 1));
        assert!(s.backend.delete("mika", 2).is_err());
        assert!(s.backend.send("missing", "hello", None).is_err());
        assert!(s.send("  \n ").is_err());
        s.begin_edit(4).unwrap();
        s.delete(4).unwrap();
        assert!(s.draft().editing.is_none());
        assert!(!s.backend.messages("alex").iter().any(|m| m.id == 4));
    }
    #[test]
    fn delete_for_me_hides_without_changing_backend_or_other_chats() {
        let mut s = controller();
        let message = s.backend.messages("alex")[0].clone();
        s.hide_message(message.id).unwrap();
        assert_eq!(s.backend.messages("alex").len(), 6);
        assert_eq!(s.visible_messages().len(), 5);
        s.receive(ChatEvent::MessageUpsert(message.clone()))
            .unwrap();
        assert!(!s.visible_messages().iter().any(|m| m.id == message.id));
        assert!(s.hide_message(2).is_err());
        s.select("mika").unwrap();
        assert_eq!(s.visible_messages().len(), 2);
        s.select("alex").unwrap();
        assert_eq!(s.visible_messages().len(), 5);
    }
    #[test]
    fn add_friend_resolves_usernames_and_links_and_rejects_invalid_input() {
        let mut backend = DemoBackend::new();
        assert_eq!(
            backend
                .add_friend(FriendRequest::Username(" Alex ".into()))
                .unwrap(),
            "alex"
        );
        assert_eq!(
            backend
                .add_friend(FriendRequest::Link("flint://friend/mika".into()))
                .unwrap(),
            "mika"
        );
        let id = backend
            .add_friend(FriendRequest::Username("sam_42".into()))
            .unwrap();
        assert!(backend
            .contacts()
            .iter()
            .any(|c| c.id == id && c.name == "sam_42"));
        for value in ["", " ", "bad username", "alex?x=1"] {
            assert!(backend
                .add_friend(FriendRequest::Username(value.into()))
                .is_err());
        }
        for value in [
            "https://invalid",
            "flint://friend/",
            "flint://friend/alex/other",
        ] {
            assert!(backend
                .add_friend(FriendRequest::Link(value.into()))
                .is_err());
        }
    }
    #[test]
    fn contacts_validate_names_and_reuse_existing_conversation() {
        let mut s = controller();
        assert!(s.backend.add_contact("   ").is_err());
        assert_eq!(s.backend.add_contact("Alex").unwrap(), "alex");
        let id = s.backend.add_contact("sam").unwrap();
        s.select(&id).unwrap();
        s.send("hello").unwrap();
        assert_eq!(s.backend.messages(&id).len(), 1);
    }
    #[test]
    fn incoming_events_update_presence_unread_and_deduplicate() {
        let mut s = controller();
        let message = Message {
            id: 50,
            conversation: "mika".into(),
            author: "mika".into(),
            body: "new message".into(),
            time: "12:20".into(),
            sent_at: None,
            outgoing: false,
            edited: false,
            attachment: None,
        };
        s.receive(ChatEvent::MessageUpsert(message.clone()))
            .unwrap();
        s.receive(ChatEvent::MessageUpsert(message)).unwrap();
        assert_eq!(
            s.backend
                .contacts()
                .iter()
                .find(|c| c.id == "mika")
                .unwrap()
                .unread,
            1
        );
        assert_eq!(
            s.backend
                .messages("mika")
                .iter()
                .filter(|m| m.id == 50)
                .count(),
            1
        );
        s.receive(ChatEvent::PresenceChanged {
            contact_id: "mika".into(),
            presence: Presence::Online,
        })
        .unwrap();
        assert_eq!(
            s.backend
                .contacts()
                .iter()
                .find(|c| c.id == "mika")
                .unwrap()
                .presence,
            Presence::Online
        );
        s.select("mika").unwrap();
        assert_eq!(
            s.backend
                .contacts()
                .iter()
                .find(|c| c.id == "mika")
                .unwrap()
                .unread,
            0
        );
        s.receive(ChatEvent::MessageDeleted {
            conversation: "mika".into(),
            id: 50,
        })
        .unwrap();
        assert!(!s.backend.messages("mika").iter().any(|m| m.id == 50));
        s.receive(ChatEvent::ContactUpsert(Contact {
            id: "backend-user".into(),
            name: "Sam".into(),
            presence: Presence::Online,
            avatar: 2,
            avatar_path: None,
            unread: 0,
        }))
        .unwrap();
        assert!(s.select("backend-user").is_ok());
    }
    #[test]
    fn incoming_messages_preserve_history_position_and_hidden_unread() {
        let mut s = controller();
        s.viewing = false;
        let message = Message {
            id: 60,
            conversation: "alex".into(),
            author: "alex".into(),
            body: "hello".into(),
            time: "12:30".into(),
            sent_at: None,
            outgoing: false,
            edited: false,
            attachment: None,
        };
        let revision = s.revision;
        s.receive(ChatEvent::MessageUpsert(message.clone()))
            .unwrap();
        assert_eq!(s.revision, revision);
        assert_eq!(s.backend.contacts()[0].unread, 1);
        s.viewing = true;
        s.follow_incoming = false;
        s.receive(ChatEvent::MessageUpsert(Message { id: 61, ..message }))
            .unwrap();
        assert_eq!(s.revision, revision);
        assert_eq!(s.backend.contacts()[0].unread, 0);
        s.draft().text = "saved draft".into();
        s.begin_edit(2).unwrap();
        s.select("mika").unwrap();
        s.receive(ChatEvent::MessageDeleted {
            conversation: "alex".into(),
            id: 2,
        })
        .unwrap();
        s.select("alex").unwrap();
        assert!(s.draft().editing.is_none());
        assert_eq!(s.draft().text, "saved draft");
    }
    #[test]
    fn attachment_only_message_and_missing_file_validation() {
        let path = std::env::temp_dir().join(format!("flint-chat-test-{}.txt", std::process::id()));
        std::fs::write(&path, "example attachment").unwrap();
        let mut s = controller();
        s.draft().attachment = Some(Attachment::from_path(path.clone()).unwrap());
        s.send("").unwrap();
        let message = s.backend.messages("alex").pop().unwrap();
        assert!(message.body.is_empty());
        assert_eq!(message.attachment.unwrap().bytes, 18);
        s.draft().attachment = Some(Attachment::from_path(path.clone()).unwrap());
        std::fs::remove_file(&path).unwrap();
        assert!(s.send("with missing attachment").is_err());
        assert!(s.draft().attachment.is_some());
    }
}
