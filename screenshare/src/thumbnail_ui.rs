//! Shared UI ownership rules; platform decoders remain separate.
use crate::{AppWindow, ChatAttachment, ChatMessage};
use screenshare::thumbnail::{Cache, Decode, Scheduler, ANDROID_BYTES, DESKTOP_BYTES, FRAME_BYTES};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};

#[derive(Clone, Default, Debug)]
pub struct Metrics {
    pub scans: usize,
    pub retained_bytes: usize,
    pub queue_depth: usize,
    pub active_decoders: usize,
}
pub struct Runtime {
    metrics: Rc<RefCell<Metrics>>,
    _timer: slint::Timer,
    _scheduler: Rc<Scheduler>,
    app: slint::Weak<AppWindow>,
}
impl Runtime {
    pub fn metrics(&self) -> Metrics {
        let mut metrics = self.metrics.borrow().clone();
        (metrics.queue_depth, metrics.active_decoders) = self._scheduler.depth();
        metrics
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        self._timer.stop();
        self._scheduler.replace(u64::MAX, &[]);
        if let Some(app) = self.app.upgrade() {
            clear_models(&app);
        }
    }
}
fn clear_models(app: &AppWindow) {
    let model = app.get_chat_messages();
    let mut messages: Vec<_> = model.iter().collect();
    for message in &mut messages {
        message.attachment_preview = slint::Image::default();
        let mut files: Vec<_> = message.extra_attachments.iter().collect();
        for file in &mut files {
            file.preview = slint::Image::default();
        }
        update_attachments(&message.extra_attachments, &files);
        if message
            .extra_attachments
            .as_any()
            .downcast_ref::<VecModel<ChatAttachment>>()
            .is_none()
        {
            message.extra_attachments = ModelRc::new(VecModel::from(files));
        }
    }
    if let Some(rows) = model.as_any().downcast_ref::<VecModel<ChatMessage>>() {
        for (index, message) in messages.into_iter().enumerate() {
            if rows.row_data(index).as_ref() != Some(&message) {
                rows.set_row_data(index, message);
            }
        }
    } else {
        app.set_chat_messages(ModelRc::new(VecModel::from(messages)));
    }
    let drafts = app.get_chat_draft_attachments();
    let files: Vec<_> = drafts
        .iter()
        .map(|mut file| {
            file.preview = slint::Image::default();
            file
        })
        .collect();
    update_attachments(&drafts, &files);
    if drafts
        .as_any()
        .downcast_ref::<VecModel<ChatAttachment>>()
        .is_none()
    {
        app.set_chat_draft_attachments(ModelRc::new(VecModel::from(files)));
    }
}
// Used by authenticated preload too. No model traversal is needed to ask whether
// a particular message actually intersects the viewport/prefetch band.
pub fn setup(app: &AppWindow, decode: Decode) -> Runtime {
    setup_with_budget(
        app,
        decode,
        if cfg!(target_os = "android") {
            ANDROID_BYTES
        } else {
            DESKTOP_BYTES
        },
    )
}
pub(super) fn setup_with_budget(app: &AppWindow, decode: Decode, budget: usize) -> Runtime {
    let interests = Rc::new(RefCell::new(HashMap::<i32, (String, i32)>::new()));
    let dirty = Rc::new(Cell::new(true));
    let rows = interests.clone();
    let changed = dirty.clone();
    let weak = app.as_weak();
    app.on_chat_media_interest(move |conversation, id, priority| {
        let different = {
            let mut rows = rows.borrow_mut();
            if priority >= 2 {
                if rows
                    .get(&id)
                    .is_some_and(|(old, _)| old == conversation.as_str())
                {
                    rows.remove(&id);
                    true
                } else {
                    false
                }
            } else {
                let value = (conversation.to_string(), priority);
                if rows.get(&id) == Some(&value) {
                    false
                } else {
                    rows.insert(id, value);
                    true
                }
            }
        };
        if different {
            changed.set(true);
            if let Some(app) = weak.upgrade() {
                app.set_chat_media_viewport_revision(
                    app.get_chat_media_viewport_revision().wrapping_add(1),
                );
            }
        }
    });
    let rows = interests.clone();
    let weak = app.as_weak();
    app.on_chat_media_priority(move |id| {
        let Some(app) = weak.upgrade() else { return 2 };
        rows.borrow()
            .get(&id)
            .filter(|(conversation, _)| conversation == app.get_chat_active_id().as_str())
            .map_or(2, |(_, priority)| *priority)
    });
    let attachments = Rc::new(RefCell::new(HashMap::<(i32, i32), (String, i32)>::new()));
    let cards = attachments.clone();
    let changed = dirty.clone();
    let weak = app.as_weak();
    app.on_chat_media_attachment_interest(move |conversation, id, index, priority| {
        let different = {
            let mut cards = cards.borrow_mut();
            let key = (id, index);
            if priority >= 2 {
                if cards
                    .get(&key)
                    .is_some_and(|(old, _)| old == conversation.as_str())
                {
                    cards.remove(&key);
                    true
                } else {
                    false
                }
            } else {
                let value = (conversation.to_string(), priority);
                if cards.get(&key) == Some(&value) {
                    false
                } else {
                    cards.insert(key, value);
                    true
                }
            }
        };
        if different {
            changed.set(true);
            if let Some(app) = weak.upgrade() {
                app.set_chat_media_viewport_revision(
                    app.get_chat_media_viewport_revision().wrapping_add(1),
                );
            }
        }
    });
    let cards = attachments.clone();
    let weak = app.as_weak();
    app.on_chat_media_attachment_priority(move |id, index| {
        let Some(app) = weak.upgrade() else { return 2 };
        cards
            .borrow()
            .get(&(id, index))
            .filter(|(conversation, _)| conversation == app.get_chat_active_id().as_str())
            .map_or(2, |(_, priority)| *priority)
    });
    let metrics = Rc::new(RefCell::new(Metrics::default()));
    let measured = metrics.clone();
    // Admission uses worst-case RGBA size; cache charges actual width*height*4.
    // Leaves room for warm entries and prevents eviction/redecode oscillation.
    let admission = (budget / FRAME_BYTES).saturating_sub(2).min(16);
    let scheduler = Rc::new(Scheduler::new(decode));
    let lane = scheduler.clone();
    let mut cache = Cache::new(budget);
    let mut failed = HashMap::<PathBuf, Instant>::new();
    let mut revision = -1;
    let mut scope_key = (String::new(), -1, -1);
    let mut scope = 0u64;
    let weak = app.as_weak();
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(80),
        move || {
            let Some(app) = weak.upgrade() else { return };
            let key = (
                app.get_chat_active_id().to_string(),
                app.get_page(),
                app.get_chat_media_epoch(),
            );
            let reset = key != scope_key;
            if reset {
                scope_key = key;
                scope = scope.wrapping_add(1);
                cache.clear();
                failed.clear();
                dirty.set(true);
                lane.replace(scope, &[]);
            }
            for (generation, path, result) in lane.results() {
                if generation != scope {
                    continue;
                }
                match result {
                    Ok(frame) => {
                        let bytes = frame.bytes.len();
                        let image =
                            slint::Image::from_rgba8(slint::SharedPixelBuffer::clone_from_slice(
                                &frame.bytes,
                                frame.width,
                                frame.height,
                            ));
                        cache.insert(path, image, bytes);
                    }
                    Err(_) => {
                        failed.insert(path, Instant::now() + Duration::from_secs(30));
                    }
                }
                dirty.set(true);
            }
            if revision != app.get_chat_media_revision() {
                revision = app.get_chat_media_revision();
                dirty.set(true);
            }
            if !dirty.replace(false) {
                return;
            }
            measured.borrow_mut().scans += 1;
            let model = app.get_chat_messages();
            let drafts = app.get_chat_draft_attachments();
            let mut candidates = Vec::<(i32, usize, PathBuf)>::new();
            if app.get_page() == 1 {
                for (index, message) in model.iter().enumerate() {
                    let priority = app.invoke_chat_media_priority(message.id);
                    if priority >= 2 {
                        continue;
                    }
                    let mut add = |path: &str, kind: &str, attachment_index: i32| {
                        let priority =
                            app.invoke_chat_media_attachment_priority(message.id, attachment_index);
                        if priority >= 2 {
                            return;
                        }
                        if !path.is_empty() && matches!(kind, "image" | "video") {
                            candidates.push((priority * 2, index, PathBuf::from(path)));
                        }
                    };
                    add(
                        message.attachment_path.as_str(),
                        message.attachment_kind.as_str(),
                        0,
                    );
                    for file in message.extra_attachments.iter() {
                        add(file.path.as_str(), file.kind.as_str(), file.index);
                    }
                }
                // Drafts have their own lane between visible messages and prefetch.
                for (index, file) in drafts.iter().enumerate() {
                    if !file.path.is_empty() && matches!(file.kind.as_str(), "image" | "video") {
                        candidates.push((1, index, PathBuf::from(file.path.as_str())));
                    }
                }
            }
            candidates.sort_by_key(|(priority, index, _)| (*priority, *index));
            let mut wanted = Vec::new();
            for (_, _, path) in candidates {
                if !wanted.contains(&path) && wanted.len() < admission {
                    wanted.push(path);
                }
            }
            failed.retain(|path, _| wanted.contains(path));
            // Touch current entries before admission of the next decoded frame.
            for path in &wanted {
                let _ = cache.get(path);
            }
            let pending: Vec<_> = wanted
                .iter()
                .filter(|path| {
                    !cache.contains(path)
                        && failed
                            .get(*path)
                            .is_none_or(|deadline| Instant::now() >= *deadline)
                })
                .cloned()
                .collect();
            lane.replace(scope, &pending);
            let mut lookup = |path: &str| {
                let path = PathBuf::from(path);
                if wanted.contains(&path) {
                    cache.get(&path).unwrap_or_default()
                } else {
                    slint::Image::default()
                }
            };
            // Explicitly replace every UI reference on eviction/out-of-view/reset.
            // Original/fullscreen media uses a different owner and is never touched.
            let mut fallback = Vec::new();
            for (index, mut message) in model.iter().enumerate() {
                let preview = lookup(message.attachment_path.as_str());
                let mut changed = message.attachment_preview != preview;
                message.attachment_preview = preview;
                let extras = message.extra_attachments.clone();
                let mut files = Vec::new();
                for mut file in extras.iter() {
                    let preview = lookup(file.path.as_str());
                    changed |= file.preview != preview;
                    file.preview = preview;
                    files.push(file);
                }
                if changed {
                    update_attachments(&extras, &files);
                    if extras
                        .as_any()
                        .downcast_ref::<VecModel<ChatAttachment>>()
                        .is_none()
                    {
                        message.extra_attachments = ModelRc::new(VecModel::from(files));
                    }
                    if let Some(rows) = model.as_any().downcast_ref::<VecModel<ChatMessage>>() {
                        rows.set_row_data(index, message.clone());
                    }
                }
                fallback.push(message);
            }
            if model
                .as_any()
                .downcast_ref::<VecModel<ChatMessage>>()
                .is_none()
            {
                app.set_chat_messages(ModelRc::new(VecModel::from(fallback)));
            }
            let files: Vec<_> = drafts
                .iter()
                .map(|mut file| {
                    file.preview = lookup(file.path.as_str());
                    file
                })
                .collect();
            update_attachments(&drafts, &files);
            if drafts
                .as_any()
                .downcast_ref::<VecModel<ChatAttachment>>()
                .is_none()
            {
                app.set_chat_draft_attachments(ModelRc::new(VecModel::from(files)));
            }
            let (queue_depth, active_decoders) = lane.depth();
            {
                let mut stats = measured.borrow_mut();
                stats.retained_bytes = cache.bytes();
                stats.queue_depth = queue_depth;
                stats.active_decoders = active_decoders;
            }
            attachments
                .borrow_mut()
                .retain(|(id, _), _| model.iter().any(|message| message.id == *id));
            interests
                .borrow_mut()
                .retain(|id, _| model.iter().any(|message| message.id == *id));
        },
    );
    Runtime {
        metrics,
        _timer: timer,
        _scheduler: scheduler,
        app: app.as_weak(),
    }
}
fn update_attachments(model: &ModelRc<ChatAttachment>, files: &[ChatAttachment]) {
    if let Some(rows) = model.as_any().downcast_ref::<VecModel<ChatAttachment>>() {
        for (index, file) in files.iter().enumerate() {
            if rows.row_data(index).as_ref() != Some(file) {
                rows.set_row_data(index, file.clone());
            }
        }
    }
}
