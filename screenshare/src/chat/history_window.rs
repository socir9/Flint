//! Projects just the desktop history viewport into Slint delegates.
use crate::{AppWindow, ChatMessage};
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, VecModel};
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    hash::{DefaultHasher, Hash, Hasher},
    ops::Range,
    rc::Rc,
    time::Duration,
};

#[path = "history_layout.rs"]
mod history_layout;
use history_layout::HistoryLayout;

const SPACING: f32 = 6.0;
const TAIL_PADDING: f32 = 6.0;
const POSITION_TOLERANCE: f32 = 0.5;
// Match the near-viewport attachment margin in chat.slint.
const ATTACHMENT_NEARBY_MARGIN: f32 = 100.0;

#[derive(Default)]
struct History {
    layout: HistoryLayout,
    source: ModelRc<ChatMessage>,
    scope: SharedString,
    width: f32,
    viewport: f32,
    target: f32,
    window: Range<usize>,
    measurements: HashMap<i32, (f32, f32)>,
    ratios: HashMap<(i32, i32), (SharedString, f32)>,
    published: Option<HashSet<usize>>,
    stale_measurements: Vec<i32>,
    content_revision: (i32, i32),
    scroll_revision: i32,
    jump_revision: i32,
    jump_anchor: Option<i32>,
}

impl History {
    fn visible_anchor(&self, y: f32, viewport: f32) -> Option<(i32, f32)> {
        let (id, within) = self.layout.anchor(y)?;
        if within > 0.0 && !self.measurements.is_empty() {
            let index = self.layout.index(id)?;
            let remaining = self.layout.height(index) - within;
            if remaining < viewport && self.source.row_data(index).is_some_and(|row| {
                row.id == id && (row.attachment_kind == "image" || row.extra_attachments.row_count() > 0)
            }) {
                if let Some(next) = self.source.row_data(index + 1) {
                    return Some((next.id, -remaining));
                }
            }
        }
        Some((id, within))
    }
}

pub fn setup(app: &AppWindow) {
    let history = Rc::new(RefCell::new(History::default()));
    let queued = Rc::new(Cell::new(false));
    let refresh = {
        let app = app.as_weak();
        let history = history.clone();
        let queued = queued.clone();
        move || {
            if queued.replace(true) {
                return;
            }
            let app = app.clone();
            let history = history.clone();
            let queued = queued.clone();
            // Reported item geometry can arrive while Slint is doing layout.
            // Applying it on the next turn keeps property changes out of that layout.
            Timer::single_shot(Duration::ZERO, move || {
                queued.set(false);
                if let Some(app) = app.upgrade() {
                    refresh_window(&app, &history);
                }
            });
        }
    };
    let index = history.clone();
    let index_app = app.as_weak();
    app.on_chat_history_index(move |id| {
        let Some(app) = index_app.upgrade() else {
            return -1;
        };
        let state = index.borrow();
        let source = app.get_chat_messages();
        if source != state.source || app.get_chat_active_id() != state.scope {
            return -1;
        }
        state
            .layout
            .index(id)
            .filter(|&position| source.row_data(position).is_some_and(|row| row.id == id))
            .and_then(|position| i32::try_from(position).ok())
            .unwrap_or(-1)
    });
    let actions = history.clone();
    let action_app = app.as_weak();
    app.on_chat_history_action_valid(move |scope, id| {
        let Some(app) = action_app.upgrade() else {
            return false;
        };
        let source = app.get_chat_messages();
        let state = actions.borrow();
        app.get_page() == 1
            && !app.get_login_visible()
            && scope == app.get_chat_active_id()
            && scope == state.scope
            && source == state.source
            && state
                .layout
                .index(id)
                .and_then(|index| source.row_data(index))
                .is_some_and(|row| row.id == id)
    });
    let ratios = history.clone();
    app.on_chat_history_ratio(move |scope, id, index, path| {
        let state = ratios.borrow();
        if state.scope != scope {
            return 0.0;
        }
        state
            .ratios
            .get(&(id, index))
            .filter(|(known, _)| *known == path)
            .map_or(0.0, |(_, ratio)| *ratio)
    });
    let schedule = refresh.clone();
    app.on_chat_history_changed(schedule);
    let published = history.clone();
    let schedule = refresh.clone();
    app.on_chat_history_published(move |indices| {
        published.borrow_mut().published.get_or_insert_with(HashSet::new)
            .extend(indices.iter().filter_map(|index| usize::try_from(index).ok()));
        schedule();
    });
    let schedule = refresh.clone();
    let weak = app.as_weak();
    app.on_chat_history_measured(move |scope, id, width, height| {
        if let Some(app) = weak.upgrade() {
            if scope == app.get_chat_active_id() && height.is_finite() && height > 0.0 {
                history
                    .borrow_mut()
                    .measurements
                    .insert(id, (width, height + SPACING));
                schedule();
            }
        }
    });
    app.set_chat_history_virtual(true);
    refresh();
}

fn estimate(message: &ChatMessage) -> f32 {
    let header = if message.grouped { 0.0 } else { 26.0 };
    let day = if message.date_label.is_empty() {
        0.0
    } else {
        26.0
    };
    // A single photo starts as a 288 px square until its aspect ratio is known.
    if message.attachment_kind == "image" && message.body.is_empty()
        && message.extra_attachments.row_count() == 0
    {
        let reply = if message.reply_label.is_empty() { 0.0 } else { 34.0 };
        let edited = if message.edited { 16.0 } else { 0.0 };
        let reactions = if message.reactions.row_count() == 0 { 0.0 } else { 32.0 };
        return header + day + reply + 12.0 + 288.0 + edited + reactions + 4.0 + SPACING;
    }
    let lines = message.body.lines().count().clamp(1, 24) as f32;
    let media = match message.attachment_kind.as_str() {
        "image" => 190.0,
        "video" => 100.0,
        "file" | "audio" => 55.0,
        _ => 0.0,
    };
    let extras = message.extra_attachments.row_count() as f32 * 72.0;
    29.0 + header + day + lines * 18.0 + media + extras + SPACING
}

// A content edit can change the height even when the rough estimate is equal.
// Ignore decoded pixel references so thumbnail eviction keeps learned geometry.
fn geometry_key(message: &ChatMessage) -> u64 {
    let mut key = DefaultHasher::new();
    (
        message.body.as_str(),
        message.grouped,
        message.edited,
        message.emoji_only,
        message.emoji_images.row_count(),
        message.date_label.is_empty(),
        message.reply_label.is_empty(),
        message.outgoing,
        message.reactions.row_count() > 0,
    )
        .hash(&mut key);
    (
        message.attachment.is_empty(),
        message.attachment_kind.as_str(),
        message.attachment_path.as_str(),
        message.extra_attachments.row_count(),
    )
        .hash(&mut key);
    for file in message.extra_attachments.iter() {
        (file.kind.as_str(), file.path.as_str()).hash(&mut key);
    }
    key.finish()
}

fn refresh_window(app: &AppWindow, state: &RefCell<History>) {
    if app.get_page() != 1 || app.get_login_visible() {
        let scope = {
            let mut state = state.borrow_mut();
            let old_scope = state.scope.clone();
            if app.get_login_visible() || app.get_chat_active_id() != state.scope {
                *state = History::default();
            } else {
                // Inactive history has no delegates. Keep geometry, without
                // retaining a replaced model or its decoded image references.
                if app.get_chat_messages() != state.source {
                    state.source = ModelRc::default();
                }
                state.window = 0..0;
                state.measurements.clear();
            }
            old_scope
        };
        let empty = Vec::new();
        expire_rows(app, &scope, &app.get_chat_history_rows(), &empty);
        if app.get_chat_history_rows().row_count() != 0 {
            app.set_chat_history_rows(ModelRc::default());
            app.set_chat_history_heights(ModelRc::default());
        }
        return;
    }
    let viewport = app.get_chat_history_viewport_height().max(0.0);
    let width = app.get_chat_history_viewport_width().max(0.0);
    if viewport < 1.0 || width < 1.0 {
        return;
    }
    let source = app.get_chat_messages();
    let scope = app.get_chat_active_id();
    let jump_revision = app.get_chat_jump_revision();
    let scroll_revision = app.get_chat_scroll_revision();
    let content_revision = (
        app.get_chat_media_revision(),
        app.get_chat_content_revision(),
    );
    let input = (-app.get_chat_scroll_position()).max(0.0);
    let visual = (-app.get_chat_history_visual_y()).max(0.0);
    let (old_scope, old_range, range, top, total, target, replace, update_rows, highlight, heights, adjust) = {
        let mut state = state.borrow_mut();
        let old_scope = state.scope.clone();
        let old_range = state.window.clone();
        let scope_changed = scope != state.scope;
        let first = state.layout.len() == 0;
        let replace = scope_changed || source != state.source;
        let count_changed = source.row_count() != state.layout.len();
        let width_changed = (state.width - width).abs() >= POSITION_TOLERANCE;
        let viewport_changed = (state.viewport - viewport).abs() >= POSITION_TOLERANCE;
        let old_total = content_height(&state.layout);
        let old_max = (old_total - state.viewport).max(0.0);
        let moved = (input - state.target).abs() >= POSITION_TOLERANCE;
        if moved || scope_changed {
            state.jump_anchor = None;
        }
        let seek_latest = scroll_revision != state.scroll_revision;
        let follow = scope_changed || first || seek_latest || input >= old_max - 2.0;
        // Preserve the message the reader can see, even mid-wheel animation.
        // When the top edge cuts through a photo, pin the next visible row.
        let anchor_y = if (visual - input).abs() < viewport {
            visual
        } else {
            input
        };
        let anchor = state.visible_anchor(anchor_y, viewport);
        if scope_changed {
            state.ratios.clear();
        }
        let content_changed = content_revision.1 != state.content_revision.1;
        let published = state.published.take();
        let patched = published.is_some();
        let count = source.row_count();
        let layout_count = state.layout.len();
        let mut invalidated = HashSet::new();
        let mut corrected = false;
        for id in std::mem::take(&mut state.stale_measurements) {
            if !scope_changed {
                invalidated.insert(id);
                corrected |= state.layout.invalidate_measurement(id);
            }
        }
        let mut changed_delegates = Vec::new();
        if let Some(indices) = published.filter(|_| !replace && count >= layout_count) {
            // Same-model publishes preserve every existing row index. Touch only
            // the affected rows and the new tail, rather than hashing the history.
            for index in indices.into_iter().filter(|&index| index < layout_count) {
                if let Some(message) = source.row_data(index) {
                    let mounted = !width_changed && old_range.contains(&index);
                    let (inputs_changed, height_changed) = state.layout.update_geometry(
                        index,
                        estimate(&message),
                        geometry_key(&message),
                        mounted,
                    );
                    if inputs_changed {
                        if mounted {
                            changed_delegates.push((index, message.id));
                        } else {
                            invalidated.insert(message.id);
                        }
                    }
                    corrected |= height_changed;
                }
            }
            for index in layout_count..count {
                if let Some(message) = source.row_data(index) {
                    state.layout.append(message.id, estimate(&message), geometry_key(&message));
                }
            }
        } else if replace || count_changed || content_changed {
            let rows = source
                .iter()
                .map(|message| (message.id, estimate(&message), geometry_key(&message)))
                .collect::<Vec<_>>();
            invalidated.extend(state.layout.reconcile(&rows, scope_changed));
            if replace {
                let History { layout, ratios, .. } = &mut *state;
                ratios.retain(|(id, _), _| layout.index(*id).is_some());
            }
        }
        if width_changed {
            state.layout.clear_measurements();
        }
        for (id, (measured_width, height)) in std::mem::take(&mut state.measurements) {
            if !scope_changed
                && (width - measured_width).abs() < POSITION_TOLERANCE
                && !invalidated.contains(&id)
            {
                corrected |= state.layout.update_height(id, height);
            }
        }
        let highlight = if jump_revision != state.jump_revision {
            let id = app.get_chat_jump_id();
            if id != 0 && state.layout.offset(id).is_some() {
                state.jump_anchor = Some(id);
                Some(id)
            } else {
                None
            }
        } else {
            None
        };
        if seek_latest && highlight.is_none() {
            state.jump_anchor = None;
        }
        let total = content_height(&state.layout);
        let max = (total - viewport).max(0.0);
        let geometry_changed = replace
            || count_changed
            || width_changed
            || viewport_changed
            || corrected
            || !invalidated.is_empty();
        let target = if let Some(id) = state.jump_anchor {
            (state.layout.offset(id).unwrap_or(input) - viewport / 3.0).clamp(0.0, max)
        } else if follow && (geometry_changed || seek_latest) {
            max
        } else if geometry_changed && !scope_changed {
            anchor
                .and_then(|(id, within)| state.layout.offset(id).map(|top| top + within + (input - anchor_y)))
                .unwrap_or(input)
                .clamp(0.0, max)
        } else {
            input.clamp(0.0, max)
        };
        let snap = (input - target).abs() >= POSITION_TOLERANCE;
        let adjust = snap && !scope_changed && !first && !seek_latest
            && state.jump_anchor.is_none() && !width_changed && !viewport_changed;
        let y = if adjust {
            (visual + target - input).clamp(0.0, max)
        } else if snap {
            target
        } else {
            visual
        };
        // Keep the existing delegates until the viewport approaches their edge.
        // The inner band covers both thumbnail prefetch and attachment proximity.
        let required =
            state
                .layout
                .range(y, viewport, (viewport / 2.0).max(ATTACHMENT_NEARBY_MARGIN));
        // Prepending older messages replaces the model. Rebase the mounted
        // range by ID so newly measured heights don't shift its overscan origin.
        let retained = if !replace {
            Some(old_range.clone())
        } else if !scope_changed && count > layout_count && !old_range.is_empty() {
            let mounted = app.get_chat_history_rows();
            mounted.row_data(0).and_then(|row| state.layout.index(row.id)).map(|start| {
                start..start + mounted.row_count()
            })
        } else {
            None
        };
        let range = if let Some(retained) = retained.filter(|range| {
            !width_changed && !viewport_changed
                && range.start <= required.start
                && range.end >= required.end
                && range.end <= count
        }) {
            retained
        } else {
            state.layout.range(y, viewport, viewport.max(240.0))
        };
        // A delegate that remains mounted reports any actual height change.
        // Once it leaves the projection, its previous measurement must not be
        // trusted for edited content. Correct it on the next anchored refresh.
        state.stale_measurements.extend(changed_delegates.into_iter()
            .filter_map(|(index, id)| (!range.contains(&index)).then_some(id)));
        let update_rows = replace
            || count_changed
            || patched
            || old_range != range
            || content_revision != state.content_revision;
        let top = source
            .row_data(range.start)
            .and_then(|row| state.layout.offset(row.id))
            .unwrap_or_default();
        // Only project the mounted window. A late thumbnail changes its slot
        // in the same UI turn as the corresponding scroll correction.
        let heights = (geometry_changed || range != old_range).then(|| {
            range.clone()
                .map(|index| state.layout.height(index) - SPACING)
                .collect::<Vec<_>>()
        });
        state.scope = scope.clone();
        state.source = source.clone();
        state.width = width;
        state.viewport = viewport;
        state.target = target;
        state.window = range.clone();
        state.content_revision = content_revision;
        state.scroll_revision = scroll_revision;
        state.jump_revision = jump_revision;
        (
            old_scope,
            old_range,
            range,
            top,
            total,
            target,
            replace,
            update_rows,
            highlight,
            heights,
            adjust,
        )
    };
    let snap = (input - target).abs() >= POSITION_TOLERANCE;
    if let Some(heights) = heights {
        if app.get_chat_history_heights().iter().ne(heights.iter().copied()) {
            app.set_chat_history_heights(ModelRc::new(VecModel::from(heights)));
        }
    }
    if adjust {
        app.set_chat_history_adjustment(app.get_chat_history_adjustment() + (input - target));
    } else if snap {
        app.set_chat_history_snap(true);
        app.set_chat_history_adjustment(0.0);
    }
    if app.get_chat_history_height() != total {
        app.set_chat_history_height(total);
    }
    if app.get_chat_history_top() != top {
        app.set_chat_history_top(top);
    }
    if snap {
        app.set_chat_scroll_position(-target);
    }
    if snap && !adjust {
        let weak = app.as_weak();
        Timer::single_shot(Duration::from_millis(0), move || {
            if let Some(app) = weak.upgrade() {
                app.set_chat_history_snap(false);
            }
        });
    }
    if update_rows {
        let old = app.get_chat_history_rows();
        let rows = range
            .clone()
            .filter_map(|index| source.row_data(index))
            .collect::<Vec<_>>();
        remember_ratios(&mut state.borrow_mut(), &rows);
        expire_rows(app, &old_scope, &old, &rows);
        if replace || !patch_overlap(&old, old_range, range, &rows) {
            app.set_chat_history_rows(ModelRc::new(VecModel::from(rows)));
        }
    }
    if app.get_chat_history_scope() != scope {
        app.set_chat_history_scope(scope.clone());
    }
    if !state.borrow().stale_measurements.is_empty() {
        app.invoke_chat_history_changed();
    }
    if let Some(id) = highlight {
        app.set_chat_history_highlight(id);
        let weak = app.as_weak();
        Timer::single_shot(Duration::from_millis(1200), move || {
            if let Some(app) = weak.upgrade() {
                if app.get_chat_jump_revision() == jump_revision {
                    app.set_chat_history_highlight(0);
                }
            }
        });
    } else if old_scope != scope {
        app.set_chat_history_highlight(0);
    }
}

fn content_height(layout: &HistoryLayout) -> f32 {
    if layout.len() == 0 {
        0.0
    } else {
        layout.total_height() + TAIL_PADDING
    }
}

fn remember_ratios(state: &mut History, rows: &[ChatMessage]) {
    let mut remember = |id, index, path: &SharedString, image: &slint::Image| {
        let size = image.size();
        if size.width > 0 && size.height > 0 {
            state.ratios.insert(
                (id, index),
                (path.clone(), size.width as f32 / size.height as f32),
            );
        }
    };
    for row in rows {
        remember(row.id, 0, &row.attachment_path, &row.attachment_preview);
        for file in row.extra_attachments.iter() {
            remember(row.id, file.index, &file.path, &file.preview);
        }
    }
}

fn expire_rows(
    app: &AppWindow,
    scope: &SharedString,
    old: &ModelRc<ChatMessage>,
    new: &[ChatMessage],
) {
    let retained = new.iter().map(|row| row.id).collect::<HashSet<_>>();
    for row in old
        .iter()
        .filter(|row| !retained.contains(&row.id) || app.get_chat_active_id() != *scope)
    {
        app.invoke_chat_media_interest(scope.clone(), row.id, 2);
        app.invoke_chat_media_attachment_interest(scope.clone(), row.id, 0, 2);
        for extra in row.extra_attachments.iter() {
            app.invoke_chat_media_attachment_interest(scope.clone(), row.id, extra.index, 2);
        }
        if !row.attachment.is_empty() {
            app.invoke_chat_attachment_nearby(scope.clone(), row.id, false);
        }
    }
}

fn patch_overlap(
    old: &ModelRc<ChatMessage>,
    old_range: Range<usize>,
    range: Range<usize>,
    rows: &[ChatMessage],
) -> bool {
    let Some(model) = old.as_any().downcast_ref::<VecModel<ChatMessage>>() else {
        return false;
    };
    if old_range.len() != model.row_count() || range.len() != rows.len() {
        return false;
    }
    let first = old_range.start.max(range.start);
    let end = old_range.end.min(range.end);
    if first >= end
        || (first..end).any(|index| {
            model.row_data(index - old_range.start).map(|row| row.id)
                != Some(rows[index - range.start].id)
        })
    {
        return false;
    }
    for _ in end..old_range.end {
        model.remove(model.row_count() - 1);
    }
    for _ in old_range.start..first {
        model.remove(0);
    }
    for row in rows[..first - range.start].iter().rev() {
        model.insert(0, row.clone());
    }
    for (index, row) in rows[..end - range.start].iter().enumerate() {
        if model.row_data(index).as_ref() != Some(row) {
            model.set_row_data(index, row.clone());
        }
    }
    if end < range.end {
        model.extend(rows[end - range.start..].iter().cloned());
    }
    true
}
