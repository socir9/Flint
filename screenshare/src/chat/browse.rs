//! Desktop search, shared items and message navigation.
use super::*;
use crate::ChatBrowseItem;
use std::{cell::Cell, collections::HashSet, ops::Range, sync::mpsc, time::Duration};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Search,
    Files,
    Links,
    Media,
}

impl Kind {
    pub fn uses_attachments(self) -> bool {
        matches!(self, Self::Files | Self::Media)
    }
}

#[derive(Clone, Debug)]
pub struct Query {
    pub conversation: String,
    pub text: String,
    pub kind: Kind,
    pub cursor: Option<String>,
}

#[derive(Debug)]
pub struct Hit {
    pub conversation: String,
    pub key: String,
    pub title: String,
    pub detail: String,
    pub media: Option<(usize, String)>,
}

pub type SearchPage = Result<(Vec<Hit>, Option<String>), String>;
pub type SearchReceiver = mpsc::Receiver<SearchPage>;
pub type PreviewReceiver = mpsc::Receiver<Option<slint::SharedPixelBuffer<slint::Rgba8Pixel>>>;
pub const MAX_PREVIEW_BYTES: u64 = 64 * 1024 * 1024;

pub(super) fn local_preview(file: Attachment, cancel: CancellationToken) -> Option<PreviewReceiver> {
    if file.bytes > MAX_PREVIEW_BYTES || file.path.as_os_str().is_empty() {
        return None;
    }
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let pixels = (!cancel.is_cancelled())
            .then(|| media::browse_thumbnail(&file.path, file.preview_kind()).ok())
            .flatten();
        let _ = sender.send(pixels);
    });
    Some(receiver)
}

pub(super) fn search_loaded(backend: &(impl ChatBackend + ?Sized), query: Query) -> SearchReceiver {
    let (sender, receiver) = mpsc::channel();
    let text = query.text.to_lowercase();
    let mut messages: Vec<_> = backend
        .messages(&query.conversation)
        .into_iter()
        .filter(|message| match query.kind {
            Kind::Search => message.body.to_lowercase().contains(&text),
            Kind::Files => message.attachment.is_some(),
            Kind::Links => shared_links(&message.body).next().is_some(),
            Kind::Media => true,
        })
        .collect();
    messages.sort_by_key(|m| std::cmp::Reverse((m.sent_at, m.id)));
    let skip = query
        .cursor
        .as_deref()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or_default();
    let mut hits = messages.into_iter().flat_map(|m| {
        let detail = format!("{} · {}", m.author, m.time);
        if query.kind == Kind::Media {
            return backend
                .attachments(&query.conversation, m.id)
                .into_iter()
                .enumerate()
                .filter_map(|(index, file)| {
                    let kind = file.preview_kind();
                    matches!(kind, "image" | "video" | "audio").then(|| Hit {
                        key: m.id.to_string(),
                        conversation: m.conversation.clone(),
                        title: file.name,
                        detail: detail.clone(),
                        media: Some((index, kind.into())),
                    })
                })
                .collect::<Vec<_>>();
        }
        let title = if query.kind == Kind::Links {
            shared_links(&m.body).collect::<Vec<_>>().join(", ")
        } else if query.kind.uses_attachments() || m.body.is_empty() {
            m.attachment.map(|file| file.name).unwrap_or_default()
        } else {
            m.body
        };
        vec![Hit {
            key: m.id.to_string(),
            conversation: m.conversation,
            title,
            detail,
            media: None,
        }]
    }).skip(skip).take(26).collect::<Vec<_>>();
    let more = hits.len() > 25;
    hits.truncate(25);
    let _ = sender.send(Ok((hits, more.then(|| (skip + 25).to_string()))));
    receiver
}

pub(crate) fn shared_links(text: &str) -> impl Iterator<Item = &str> {
    text.split_whitespace()
        .map(|part| {
            part.trim_matches(|c| {
                matches!(
                    c,
                    '<' | '>' | '(' | ')' | '[' | ']' | '"' | '\'' | '.' | ',' | '…'
                )
            })
        })
        .filter(|part| {
            url::Url::parse(part)
                .is_ok_and(|url| matches!(url.scheme(), "https" | "http") && url.has_host())
        })
}

struct Jump {
    scope: String,
    key: String,
    until: Instant,
    next_page: Instant,
}

type PasteResult = mpsc::Receiver<Result<Option<Attachment>, String>>;

#[derive(Default)]
struct BrowseState {
    query: Option<Query>,
    results: Option<SearchReceiver>,
    search_due: Option<Instant>,
    cursor: Option<String>,
    items: Rc<VecModel<ChatBrowseItem>>,
    preview: Option<ThumbnailJob>,
    preview_window: Range<usize>,
    unavailable: HashSet<usize>,
    jump: Option<Jump>,
    paste: Option<(String, PasteResult)>,
}

// One cancellable preview at a time, independent of the user's playback stream.
type Card = (i32, i32);
#[derive(Default)]
struct Posters {
    scope: SharedString,
    epoch: i32,
    revision: Option<(i32, i32)>,
    wanted: Vec<Card>,
    frames: HashMap<Card, slint::Image>,
    pending: Option<(Card, ThumbnailJob)>,
}

impl Posters {
    fn poll(&mut self, app: &AppWindow, backend: &dyn ChatBackend) -> bool {
        let scope = app.get_chat_active_id();
        let epoch = app.get_chat_media_epoch();
        let mut changed = false;
        if scope != self.scope || epoch != self.epoch || app.get_login_visible() || app.get_page() != 1 {
            changed = !self.frames.is_empty();
            *self = Self { scope, epoch, ..Default::default() };
        }
        if app.get_login_visible() || app.get_page() != 1 || self.scope.is_empty() {
            return changed;
        }
        let revision = (app.get_chat_media_revision(), app.get_chat_media_viewport_revision());
        if self.revision != Some(revision) {
            self.revision = Some(revision);
            self.wanted.clear();
            for row in app.get_chat_history_rows().iter() {
                let mut add = |index, kind: &str, path: &str| {
                    if kind == "video" && path.is_empty()
                        && app.invoke_chat_media_attachment_priority(row.id, index) == 0
                    {
                        self.wanted.push((row.id, index));
                    }
                };
                add(0, &row.attachment_kind, &row.attachment_path);
                for file in row.extra_attachments.iter() {
                    add(file.index, &file.kind, &file.path);
                }
            }
            self.wanted.truncate(12);
            let before = self.frames.len();
            self.frames.retain(|key, _| self.wanted.contains(key));
            changed |= self.frames.len() != before;
            if self.pending.as_ref().is_some_and(|(key, _)| !self.wanted.contains(key)) {
                self.pending = None;
            }
        }
        if let Some((key, job)) = &self.pending {
            let frame = match job.result.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return changed,
                Ok(Some(pixels)) => slint::Image::from_rgba8(pixels),
                _ => slint::Image::default(),
            };
            self.frames.insert(*key, frame);
            self.pending = None;
            changed = true;
        }
        if app.get_media_loading() || app.get_media_playing() { return changed; }
        for &(id, index) in &self.wanted {
            if self.frames.contains_key(&(id, index)) { continue; }
            let Some(key) = backend.message_key(&self.scope, id) else { continue };
            let cancel = CancellationToken::new();
            if let Some(result) = backend.browse_preview(&self.scope, &key, index as usize, "video", cancel.clone()) {
                self.pending = Some(((id, index), ThumbnailJob { row: 0, cancel, result }));
                break;
            }
        }
        changed
    }
}

struct ThumbnailJob {
    row: usize,
    cancel: CancellationToken,
    result: PreviewReceiver,
}

impl Drop for ThumbnailJob {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

impl BrowseState {
    fn clear_items(&mut self, app: &AppWindow) {
        if let Some(job) = &self.preview {
            job.cancel.cancel();
        }
        self.items = Rc::default();
        self.preview_window = 0..0;
        self.unavailable.clear();
        app.set_chat_browse_items(ModelRc::default());
    }

    fn poll_previews(&mut self, backend: &dyn ChatBackend, range: Range<usize>) {
        let visible = range.start.min(self.items.row_count())..range.end.min(self.items.row_count());
        // Retain a few nearby rows so slight scroll reversals reuse their pixels.
        let keep = visible.start.saturating_sub(3)..(visible.end + 3).min(self.items.row_count());
        if self.preview_window != keep {
            for index in self.preview_window.clone().filter(|index| !keep.contains(index)) {
                if let Some(mut item) = self.items.row_data(index) {
                    if item.preview.size().width > 0 {
                        item.preview = Default::default();
                        self.items.set_row_data(index, item);
                    }
                }
            }
            self.preview_window = keep;
        }
        if let Some(job) = &self.preview {
            if !self.preview_window.contains(&job.row) {
                job.cancel.cancel();
            }
            let pixels = match job.result.try_recv() {
                Ok(pixels) => pixels,
                Err(mpsc::TryRecvError::Disconnected) => None,
                Err(mpsc::TryRecvError::Empty) => return,
            };
            let job = self.preview.take().unwrap();
            if !job.cancel.is_cancelled() {
                if let Some((mut item, pixels)) = self.items.row_data(job.row).zip(pixels) {
                    item.preview = slint::Image::from_rgba8(pixels);
                    self.items.set_row_data(job.row, item);
                } else {
                    self.unavailable.insert(job.row);
                }
            }
        }
        for row in visible {
            let item = self.items.row_data(row).unwrap();
            if !matches!(item.media_kind.as_str(), "image" | "video")
                || item.preview.size().width > 0
                || self.unavailable.contains(&row)
            {
                continue;
            }
            let cancel = CancellationToken::new();
            if let Some(result) = backend.browse_preview(
                &item.conversation, &item.key, item.attachment_index as usize,
                &item.media_kind, cancel.clone(),
            ) {
                self.preview = Some(ThumbnailJob { row, cancel, result });
                break;
            }
            self.unavailable.insert(row);
        }
    }
}

pub(super) struct Runtime {
    pub(super) poll: Rc<dyn Fn()>,
    _clipboard_files: Option<tempfile::TempDir>,
}

fn start_search(
    app: &AppWindow,
    controller: &ChatController,
    state: &mut BrowseState,
    query: Query,
) {
    app.set_chat_browse_feedback(
        if query.kind == Kind::Search {
            "Searching…"
        } else {
            "Loading…"
        }
        .into(),
    );
    app.set_chat_browse_more(false);
    state.results = match controller.backend.search_chat(query) {
        Ok(result) => Some(result),
        Err(error) => {
            app.set_chat_browse_feedback(error.into());
            None
        }
    };
}

pub(super) fn setup(app: &AppWindow, controller: Rc<RefCell<ChatController>>) -> Runtime {
    let state = Rc::new(RefCell::new(BrowseState::default()));
    let viewport = Rc::new(Cell::new((0usize, 0usize)));
    let reported_viewport = viewport.clone();
    app.on_chat_browse_viewport(move |first, end| {
        reported_viewport.set((first.max(0) as usize, end.max(first).max(0) as usize));
    });
    let clipboard_files = tempfile::tempdir().ok();
    let clipboard_path = clipboard_files
        .as_ref()
        .map(|directory| directory.path().to_owned());
    let weak = app.as_weak();
    let chat = controller.clone();
    let browse = state.clone();
    app.on_chat_browse_search(move |text| {
        let Some(app) = weak.upgrade() else { return };
        let mut state = browse.borrow_mut();
        state.query = None;
        state.search_due = None;
        state.results = None;
        state.cursor = None;
        state.clear_items(&app);
        app.set_chat_browse_more(false);
        app.set_chat_browse_feedback("".into());
        let kind = match app.get_chat_browse_mode() {
            1 if !text.trim().is_empty() => Kind::Search,
            2 => Kind::Files,
            3 => Kind::Links,
            4 => Kind::Media,
            _ => return,
        };
        let controller = chat.borrow();
        if controller.active.is_empty() || app.get_login_visible() {
            return;
        }
        let query = Query {
            conversation: controller.active.clone(),
            text: if kind == Kind::Links {
                "http".into()
            } else {
                text.trim().into()
            },
            kind,
            cursor: None,
        };
        state.query = Some(query.clone());
        if kind == Kind::Search {
            state.search_due = Some(Instant::now() + Duration::from_millis(200));
        } else {
            start_search(&app, &controller, &mut state, query);
        }
    });
    let weak = app.as_weak();
    let chat = controller.clone();
    let browse = state.clone();
    app.on_chat_browse_next(move || {
        let Some(app) = weak.upgrade() else { return };
        let mut state = browse.borrow_mut();
        if let (Some(mut query), Some(cursor)) = (state.query.clone(), state.cursor.clone()) {
            query.cursor = Some(cursor);
            start_search(&app, &chat.borrow(), &mut state, query);
        }
    });
    let weak = app.as_weak();
    let chat = controller.clone();
    let browse = state.clone();
    app.on_chat_jump_to(move |scope, key| {
        let Some(app) = weak.upgrade() else { return };
        let mut chat = chat.borrow_mut();
        if key.is_empty() {
            return;
        }
        if chat.active != scope.as_str() && chat.select(scope.as_str()).is_err() {
            app.set_chat_browse_feedback("That conversation is unavailable.".into());
            return;
        }
        app.set_chat_browse_mode(0);
        chat.status = "Finding message…".into();
        chat.publish(&app);
        browse.borrow_mut().jump = Some(Jump {
            scope: scope.into(),
            key: key.into(),
            until: Instant::now() + Duration::from_secs(30),
            next_page: Instant::now(),
        });
    });
    let weak = app.as_weak();
    let chat = controller.clone();
    let browse = state.clone();
    app.on_chat_paste_image(move |text| {
        let Some(app) = weak.upgrade() else { return false };
        let defer_path = cfg!(target_os = "linux") && image_path_text(text.as_str());
        if !text.is_empty() && !defer_path {
            return false;
        }
        let Some(directory) = clipboard_path.clone() else {
            return false;
        };
        let mut chat = chat.borrow_mut();
        if app.get_login_visible()
            || app.get_page() != 1
            || chat.active.is_empty()
            || chat.picker_busy
            || chat.backend.is_sending(&chat.active)
            || chat.draft().editing.is_some()
        {
            return false;
        }
        let mut state = browse.borrow_mut();
        if state.paste.is_some() {
            return defer_path;
        }
        let (sender, receiver) = mpsc::channel();
        state.paste = Some((chat.active.clone(), receiver));
        std::thread::spawn(move || {
            let _ = sender.send(clipboard_image(&directory));
        });
        defer_path
    });
    let weak = app.as_weak();
    let posters = Rc::new(RefCell::new(Posters::default()));
    let images = posters.clone();
    app.global::<crate::ChatAudio>().on_poster(move |scope, id, index, _| {
        let posters = images.borrow();
        if posters.scope != scope { return Default::default(); }
        posters.frames.get(&(id, index)).cloned().unwrap_or_default()
    });
    let was_logged_in = Cell::new(!app.get_login_visible());
    let poll = Rc::new(move || {
        let Some(app) = weak.upgrade() else { return };
        let mut state = state.borrow_mut();
        let logged_in = !app.get_login_visible();
        if posters.borrow_mut().poll(&app, controller.borrow().backend.as_ref()) {
            let audio = app.global::<crate::ChatAudio>();
            audio.set_poster_revision(audio.get_poster_revision().wrapping_add(1));
        }
        if was_logged_in.replace(logged_in) && !logged_in {
            state.clear_items(&app);
            let preview = state.preview.take();
            *state = BrowseState { preview, ..Default::default() };
            app.set_chat_browse_mode(0);
            app.set_chat_browse_items(ModelRc::default());
        }
        if app.get_chat_browse_mode() == 0 || app.get_page() != 1 || !logged_in {
            if state.items.row_count() > 0 {
                state.clear_items(&app);
            }
            state.query = None;
            state.search_due = None;
            state.results = None;
            state.cursor = None;
        } else if state.search_due.is_some_and(|due| Instant::now() >= due) {
            state.search_due = None;
            if let Some(query) = state.query.clone() {
                let chat = controller.borrow();
                if query.conversation == chat.active {
                    start_search(&app, &chat, &mut state, query);
                }
            }
        }
        if let Some(result) = state
            .results
            .as_ref()
            .and_then(|pending| pending.try_recv().ok())
        {
            state.results = None;
            match result {
                Ok((hits, cursor)) => {
                    let initial = state.items.row_count() == 0;
                    for hit in hits {
                        let (attachment_index, media_kind) = hit.media.unwrap_or_default();
                        state.items.push(ChatBrowseItem {
                            conversation: hit.conversation.into(),
                            key: hit.key.into(),
                            title: hit.title.into(),
                            detail: hit.detail.into(),
                            attachment_index: attachment_index as i32,
                            media_kind: media_kind.into(),
                            preview: Default::default(),
                        });
                    }
                    if initial {
                        app.set_chat_browse_items(ModelRc::from(state.items.clone()));
                    }
                    state.cursor = cursor;
                    app.set_chat_browse_more(state.cursor.is_some());
                    let feedback = if state.items.row_count() == 0 {
                        match state.query.as_ref().map(|query| query.kind) {
                            Some(Kind::Files) => "No shared files found.",
                            Some(Kind::Media) => "No shared media found.",
                            Some(Kind::Links) => "No shared links found.",
                            _ => "No matching messages.",
                        }
                    } else {
                        ""
                    };
                    app.set_chat_browse_feedback(feedback.into());
                }
                Err(error) => {
                    app.set_chat_browse_feedback(error.into());
                    app.set_chat_browse_more(state.cursor.is_some());
                }
            }
        }
        if logged_in && app.get_page() == 1 && app.get_chat_browse_mode() == 4 {
            let (first, end) = viewport.get();
            let chat = controller.borrow();
            state.poll_previews(chat.backend.as_ref(), first..end);
        }
        if let Some((scope, result)) = state.paste.as_ref().and_then(|(scope, pending)| {
            pending
                .try_recv()
                .ok()
                .map(|result| (scope.clone(), result))
        }) {
            state.paste = None;
            let mut chat = controller.borrow_mut();
            match result {
                Ok(Some(file)) if logged_in => {
                    chat.status = match chat.stage_dropped(&scope, vec![file]) {
                        Ok(()) => "Image attached. Press Send when ready.".into(),
                        Err(error) => error,
                    };
                    chat.publish(&app);
                }
                Ok(None) if logged_in && chat.active == scope => {
                    app.set_chat_paste_fallback(app.get_chat_paste_fallback().wrapping_add(1));
                }
                Err(error) if logged_in => {
                    chat.status = error;
                    chat.publish(&app);
                }
                _ => {}
            }
        }
        if let Some(jump) = state.jump.as_mut() {
            let mut chat = controller.borrow_mut();
            let now = Instant::now();
            if !logged_in || app.get_page() != 1 || chat.active != jump.scope {
                state.jump = None;
            } else if let Some(id) = chat
                .backend
                .resolve_message_key(&jump.scope, &jump.key)
                .filter(|id| {
                    app.get_chat_messages()
                        .iter()
                        .any(|message| message.id == *id)
                })
            {
                app.set_chat_jump_id(id);
                app.set_chat_jump_revision(app.get_chat_jump_revision().wrapping_add(1));
                chat.status.clear();
                app.set_chat_status("".into());
                state.jump = None;
            } else if now >= jump.until
                || (now >= jump.next_page && !chat.backend.has_older(&jump.scope))
            {
                chat.status = "That message is unavailable in this conversation.".into();
                app.set_chat_status(chat.status.clone().into());
                state.jump = None;
            } else if now >= jump.next_page {
                if let Err(error) = chat.backend.load_older(&jump.scope) {
                    chat.status = error;
                    app.set_chat_status(chat.status.clone().into());
                    state.jump = None;
                } else {
                    jump.next_page = now + Duration::from_millis(200);
                }
            }
        }
    });
    Runtime {
        poll,
        _clipboard_files: clipboard_files,
    }
}

fn image_path_text(text: &str) -> bool {
    let path = text.trim();
    (path.starts_with('/') || path.starts_with("file://") || path.starts_with("~/"))
        && !path.contains(['\n', '\r'])
        && Path::new(path).extension().and_then(|ext| ext.to_str()).is_some_and(|ext| {
            matches!(ext.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "avif" | "heic" | "tiff")
        })
}

fn clipboard_image(directory: &Path) -> Result<Option<Attachment>, String> {
    #[cfg(target_os = "linux")]
    use std::{io::Read, process::Stdio};
    #[cfg(target_os = "linux")]
    const LIMIT: u64 = 32 * 1024 * 1024;
    #[cfg(target_os = "linux")]
    let mut command = {
        let mut cmd = crate::process::command("timeout");
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            cmd.args(["5", "wl-paste", "--no-newline", "--type", "image/png"]);
        } else {
            cmd.args([
                "5",
                "xclip",
                "-selection",
                "clipboard",
                "-t",
                "image/png",
                "-o",
            ]);
        }
        cmd
    };
    #[cfg(not(target_os = "linux"))]
    {
        let _ = directory;
        return Ok(None);
    }
    #[cfg(target_os = "linux")]
    {
        let mut file = tempfile::Builder::new()
            .prefix("Screenshot-")
            .suffix(".png")
            .tempfile_in(directory)
            .map_err(|e| e.to_string())?;
        let Ok(mut child) = command.stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else {
            return Ok(None);
        };
        let Some(stdout) = child.stdout.take() else {
            let _ = child.wait();
            return Ok(None);
        };
        let copied = std::io::copy(&mut stdout.take(LIMIT + 1), &mut file);
        if copied.as_ref().map_or(true, |length| *length > LIMIT) {
            let _ = child.kill();
        }
        let status = child.wait().map_err(|e| e.to_string())?;
        if copied.map_err(|e| e.to_string())? > LIMIT {
            return Err("The clipboard image exceeds 32 MiB.".into());
        }
        if !status.success() || !valid_clipboard_image(file.path()) {
            return Ok(None);
        }
        let (_, path) = file.keep().map_err(|e| e.to_string())?;
        Attachment::from_path(path).map(Some)
    }
}

#[cfg(target_os = "linux")]
fn valid_clipboard_image(path: &Path) -> bool {
    let Ok(reader) = image::ImageReader::open(path).and_then(|reader| reader.with_guessed_format())
    else {
        return false;
    };
    reader.format() == Some(image::ImageFormat::Png)
        && reader.into_dimensions().is_ok_and(|(w, h)| {
            w > 0
                && h > 0
                && w <= 16_384
                && h <= 16_384
                && u64::from(w) * u64::from(h) <= 64 * 1024 * 1024
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use slint::platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, WindowAdapter,
    };

    struct Headless(Rc<MinimalSoftwareWindow>);
    impl Platform for Headless {
        fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
            Ok(self.0.clone())
        }
    }

    #[test]
    fn search_shared_items_dates_and_reactions_use_chat_state() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window))).unwrap();
        let app = AppWindow::new().unwrap();
        app.set_page(1);
        app.set_login_visible(false);
        let mut backend = DemoBackend::new();
        let scope = backend.contacts()[0].id.clone();
        let other = backend.contacts()[1].id.clone();
        let now = chrono::Utc::now();
        let make_message =
            |id, conversation, body: &str, when: chrono::DateTime<chrono::Utc>| Message {
                id,
                conversation,
                author: "Alex".into(),
                body: body.into(),
                time: "12:00".into(),
                sent_at: Some(when.timestamp()),
                outgoing: false,
                edited: false,
                attachment: None,
            };
        let mut screenshot = make_message(
            51,
            scope.clone(),
            "Design screenshot",
            now - chrono::Duration::days(1),
        );
        let directory = tempfile::tempdir().unwrap();
        let image_path = directory.path().join("design.png");
        image::RgbaImage::from_pixel(800, 400, image::Rgba([50, 100, 160, 255]))
            .save(&image_path)
            .unwrap();
        screenshot.attachment = Some(Attachment::from_path(image_path).unwrap());
        backend.messages = vec![
            screenshot,
            make_message(52, scope.clone(), "See (https://example.org/design).", now),
            make_message(53, other, "Private screenshot", now),
        ];
        backend.replies.insert((scope.clone(), 52), 51);
        let controller = Rc::new(RefCell::new(ChatController::new(Box::new(backend))));
        controller.borrow().publish(&app);
        assert_eq!(
            app.get_chat_messages().row_data(0).unwrap().date_label,
            "Yesterday"
        );
        assert_eq!(
            app.get_chat_messages().row_data(1).unwrap().date_label,
            "Today"
        );
        assert_eq!(app.get_chat_messages().row_data(1).unwrap().reply_key, "51");
        let runtime = setup(&app, controller.clone());

        app.set_chat_browse_mode(1);
        app.invoke_chat_browse_search("screenshot".into());
        (runtime.poll)();
        assert_eq!(app.get_chat_browse_items().row_count(), 0);
        std::thread::sleep(Duration::from_millis(215));
        (runtime.poll)();
        let results = app.get_chat_browse_items();
        assert_eq!(results.row_count(), 1);
        let first = results.row_data(0).unwrap();
        assert_eq!(first.title, "Design screenshot");
        app.invoke_chat_jump_to(first.conversation, first.key);
        (runtime.poll)();
        assert_eq!(app.get_chat_jump_id(), 51);

        app.set_chat_browse_mode(2);
        app.invoke_chat_browse_search("".into());
        (runtime.poll)();
        assert_eq!(
            app.get_chat_browse_items().row_data(0).unwrap().title,
            "design.png"
        );
        app.set_chat_browse_mode(4);
        app.invoke_chat_browse_search("".into());
        app.invoke_chat_browse_viewport(0, 5);
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            (runtime.poll)();
            let item = app.get_chat_browse_items().row_data(0).unwrap();
            assert_eq!(item.media_kind, "image");
            assert_eq!(item.title, "design.png");
            if item.preview.size().width > 0 {
                let size = item.preview.size();
                assert_eq!((size.width, size.height), (200, 100));
                break;
            }
            assert!(Instant::now() < deadline, "gallery thumbnail timed out");
            std::thread::sleep(Duration::from_millis(10));
        }
        app.set_chat_browse_mode(3);
        app.invoke_chat_browse_search("".into());
        (runtime.poll)();
        assert_eq!(
            app.get_chat_browse_items().row_data(0).unwrap().title,
            "https://example.org/design"
        );

        let mut ctrl = controller.borrow_mut();
        ctrl.backend.toggle_reaction(&scope, 51, "👍").unwrap();
        ctrl.publish(&app);
        let selected = app.get_chat_messages().row_data(0).unwrap().reactions;
        assert_eq!(selected.row_count(), 1);
        assert!(selected.row_data(0).unwrap().own);
        ctrl.backend.toggle_reaction(&scope, 51, "👍").unwrap();
        ctrl.publish(&app);
        assert_eq!(
            app.get_chat_messages()
                .row_data(0)
                .unwrap()
                .reactions
                .row_count(),
            0
        );
    }

    #[test]
    fn clipboard_image_path_requires_a_single_local_image() {
        assert!(image_path_text("/home/user/My Pictures/screenshot.PNG"));
        assert!(image_path_text("file:///tmp/image.jpg\n"));
        assert!(!image_path_text("https://example.org/image.png"));
        assert!(!image_path_text("/tmp/image.png\n/tmp/other.png"));
        assert!(!image_path_text("caption for image.png"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn clipboard_photo_validation_accepts_png_only() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("screenshot.png");
        std::fs::write(&path, "ordinary clipboard text").unwrap();
        assert!(!valid_clipboard_image(&path));
        image::RgbaImage::new(20, 10).save(&path).unwrap();
        assert!(valid_clipboard_image(&path));
    }
}
