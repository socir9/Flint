use crate::{AppWindow, ChatSelection, ChatTextSpan};
use slint::private_unstable_api::re_exports::{
    ItemRc, ItemWeak, LogicalPoint, TextInput, WindowInner,
};
use slint::{ComponentHandle, Model, SharedString};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    ops::ControlFlow,
    rc::Rc,
};

pub fn setup(app: &AppWindow) {
    let ids = Rc::new(RefCell::new(HashSet::new()));
    let selection = app.global::<ChatSelection>();

    let selected = ids.clone();
    selection.on_contains(move |id, _count| selected.borrow().contains(&id));

    let selected = ids.clone();
    let weak = app.as_weak();
    selection.on_toggle(move |id| {
        let Some(app) = weak.upgrade() else { return };
        let count = {
            let mut selected = selected.borrow_mut();
            if !selected.remove(&id) {
                selected.insert(id);
            }
            selected.len() as i32
        };
        let selection = app.global::<ChatSelection>();
        selection.set_count(count);
        selection.set_revision(selection.get_revision().wrapping_add(1));
    });

    setup_text_range(app);

    let selected = ids.clone();
    let weak = app.as_weak();
    selection.on_clear(move || {
        selected.borrow_mut().clear();
        if let Some(app) = weak.upgrade() {
            let selection = app.global::<ChatSelection>();
            selection.set_count(0);
            selection.invoke_clear_range();
        }
    });

    let weak = app.as_weak();
    selection.on_text(move || {
        let Some(app) = weak.upgrade() else {
            return SharedString::default();
        };
        let selected = ids.borrow();
        let mut text = String::new();
        for message in app.get_chat_messages().iter() {
            if selected.contains(&message.id) && !message.body.is_empty() {
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(&message.body);
            }
        }
        text.into()
    });
}

// Use the active Slint renderer's caret hit testing so wrapped lines, shaping,
// and proportional fonts agree exactly with the selection painted by TextInput.
fn text_offset(
    app: &AppWindow,
    cache: &mut Option<(i32, ItemWeak)>,
    id: i32,
    point: LogicalPoint,
    origin: LogicalPoint,
) -> i32 {
    let Some(tree) = WindowInner::from_pub(app.window()).try_component() else {
        return 0;
    };
    let matches_origin = |item: &ItemRc| {
        let position = item.map_to_window(item.geometry().origin);
        (position.x - origin.x).abs() < 0.1 && (position.y - origin.y).abs() < 0.1
    };
    let cached = cache
        .as_ref()
        .filter(|(cached_id, _)| *cached_id == id)
        .and_then(|(_, item)| item.upgrade())
        .filter(&matches_origin);
    let item = cached.or_else(|| {
        ItemRc::new_root(tree).visit_descendants(|item| {
            if item.downcast::<TextInput>().is_some() && matches_origin(item) {
                ControlFlow::Break(item.clone())
            } else {
                ControlFlow::Continue(())
            }
        })
    });
    let Some(item) = item else { return 0 };
    *cache = Some((id, item.downgrade()));
    let (Some(input), Some(adapter)) = (item.downcast::<TextInput>(), item.window_adapter()) else {
        return 0;
    };
    let local = LogicalPoint::new(point.x - origin.x, point.y - origin.y);
    input
        .as_pin_ref()
        .byte_offset_for_position(local, &adapter, &item)
        .0 as i32
}

fn setup_text_range(app: &AppWindow) {
    let selection = app.global::<ChatSelection>();
    let spans = Rc::new(RefCell::new(HashMap::<i32, (i32, i32)>::new()));

    let selected = spans.clone();
    selection.on_span(move |id, _revision| {
        selected
            .borrow()
            .get(&id)
            .map_or_else(ChatTextSpan::default, |&(anchor, focus)| ChatTextSpan {
                anchor,
                focus,
                active: true,
            })
    });

    let weak = app.as_weak();
    let target = RefCell::new(None);
    selection.on_text_offset(move |id, x, y, left, top| {
        weak.upgrade().map_or(0, |app| {
            text_offset(
                &app,
                &mut target.borrow_mut(),
                id,
                LogicalPoint::new(x, y),
                LogicalPoint::new(left, top),
            )
        })
    });

    let selected = spans.clone();
    let weak = app.as_weak();
    selection.on_range(move |anchor_id, anchor_offset, end_id, end_offset| {
        let Some(app) = weak.upgrade() else { return };
        let model = app.get_chat_messages();
        let Some(anchor) = model.iter().position(|row| row.id == anchor_id) else {
            return;
        };
        let Some(end) = model.iter().position(|row| row.id == end_id) else {
            return;
        };
        let (first, last) = (anchor.min(end), anchor.max(end));
        let next: HashMap<_, _> = (first..=last)
            .filter_map(|index| {
                let row = model.row_data(index)?;
                let len = row.body.len() as i32;
                if len == 0 {
                    return None;
                }
                let span = if anchor == end {
                    (anchor_offset.clamp(0, len), end_offset.clamp(0, len))
                } else if index == anchor {
                    (
                        anchor_offset.clamp(0, len),
                        if anchor < end { len } else { 0 },
                    )
                } else if index == end {
                    (if anchor < end { 0 } else { len }, end_offset.clamp(0, len))
                } else {
                    (0, len)
                };
                Some((row.id, span))
            })
            .collect();

        if *selected.borrow() != next {
            *selected.borrow_mut() = next;
            let selection = app.global::<ChatSelection>();
            selection.set_text_revision(selection.get_text_revision().wrapping_add(1));
        }
    });

    let selected = spans.clone();
    let weak = app.as_weak();
    selection.on_clear_range(move || {
        if selected.borrow().is_empty() {
            return;
        }
        selected.borrow_mut().clear();
        if let Some(app) = weak.upgrade() {
            let selection = app.global::<ChatSelection>();
            selection.set_text_revision(selection.get_text_revision().wrapping_add(1));
        }
    });

    let weak = app.as_weak();
    selection.on_range_text(move || {
        let Some(app) = weak.upgrade() else {
            return SharedString::default();
        };
        let selected = spans.borrow();
        let mut text = String::new();
        for row in app.get_chat_messages().iter() {
            let Some(&(anchor, focus)) = selected.get(&row.id) else {
                continue;
            };
            let Some(slice) = row
                .body
                .get(anchor.min(focus) as usize..anchor.max(focus) as usize)
            else {
                continue;
            };
            if !slice.is_empty() {
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(slice);
            }
        }
        text.into()
    });
}
