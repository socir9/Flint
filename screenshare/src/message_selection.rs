use crate::{AppWindow, ChatLink, ChatSelection, ChatTextSpan};
use slint::private_unstable_api::re_exports::{
    ItemRc, ItemWeak, LogicalPoint, TextCursorAffinity, TextInput, WindowInner,
};
use slint::{ComponentHandle, Model, SharedString};
use std::{cell::RefCell, collections::HashMap, ops::ControlFlow, rc::Rc};

// Use the active Slint renderer's caret hit testing so wrapped lines, shaping,
// and proportional fonts agree exactly with the selection painted by TextInput.
fn text_item(
    app: &AppWindow,
    cache: &mut Option<(i32, ItemWeak)>,
    id: i32,
    origin: LogicalPoint,
) -> Option<ItemRc> {
    let tree = WindowInner::from_pub(app.window()).try_component()?;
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
    let item = item?;
    *cache = Some((id, item.downgrade()));
    Some(item)
}

fn text_offset(
    app: &AppWindow,
    cache: &mut Option<(i32, ItemWeak)>,
    id: i32,
    point: LogicalPoint,
    origin: LogicalPoint,
) -> i32 {
    let Some(item) = text_item(app, cache, id, origin) else {
        return 0;
    };
    let (Some(input), Some(adapter)) = (item.downcast::<TextInput>(), item.window_adapter()) else {
        return 0;
    };
    let local = LogicalPoint::new(point.x - origin.x, point.y - origin.y);
    input
        .as_pin_ref()
        .byte_offset_for_position(local, &adapter, &item)
        .0 as i32
}

// Keep the original selectable text. Each underline and hit target covers
// just the part of the address on one visual line, in UTF-8 byte coordinates.
fn link_rects(app: &AppWindow, id: i32, body: &str, origin: LogicalPoint) -> Vec<ChatLink> {
    let mut links = Vec::new();
    if !body.contains("://") {
        return links;
    }
    let Some(item) = text_item(app, &mut None, id, origin) else {
        return links;
    };
    let (Some(input), Some(adapter)) = (item.downcast::<TextInput>(), item.window_adapter()) else {
        return links;
    };
    let input = input.as_pin_ref();
    let caret = |offset, affinity| {
        adapter
            .renderer()
            .text_input_cursor_rect_for_byte_offset(input, &item, offset, affinity)
    };
    for address in screenshare::web_links::shared_links(body) {
        let mut start = address.as_ptr() as usize - body.as_ptr() as usize;
        let end = start + address.len();
        let address = SharedString::from(address);
        while start < end {
            let first = caret(start, TextCursorAffinity::NextCharacter);
            let edge = LogicalPoint::new(item.geometry().width(), first.center().y);
            let stop = input
                .byte_offset_for_position(edge, &adapter, &item)
                .0
                .min(end);
            if stop <= start {
                break;
            }
            let last = caret(stop, TextCursorAffinity::PreviousCharacter);
            if (first.origin.y - last.origin.y).abs() < 1.0 && last.origin.x > first.origin.x {
                links.push(ChatLink {
                    address: address.clone(),
                    left: first.origin.x,
                    top: first.origin.y,
                    width: last.origin.x - first.origin.x,
                    height: first.height(),
                });
            }
            start = stop;
        }
    }
    links
}

fn open_link(text: &str) -> bool {
    let Some(url) = screenshare::web_links::web_url(text) else {
        return false;
    };
    #[cfg(windows)]
    {
        use windows::{
            core::{w, HSTRING, PCWSTR},
            Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
        };
        let address = HSTRING::from(url.as_str());
        // SAFETY: the validated HTTP(S) URL lives through the synchronous call.
        let result = unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                &address,
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        result.0 as isize > 32
    }
    #[cfg(not(windows))]
    {
        use std::process::{Command, Stdio};
        let Ok(mut child) = Command::new("gio")
            .arg("open")
            .arg(url.as_str())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            return false;
        };
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        true
    }
}

pub fn setup(app: &AppWindow) {
    let selection = app.global::<ChatSelection>();
    selection.on_may_have_links(|text| text.contains("://"));
    let weak = app.as_weak();
    selection.on_links(move |id, body, x, y| {
        weak.upgrade()
            .map(|app| {
                slint::ModelRc::new(slint::VecModel::from(link_rects(
                    &app,
                    id,
                    &body,
                    LogicalPoint::new(x, y),
                )))
            })
            .unwrap_or_default()
    });
    let weak = app.as_weak();
    selection.on_open_link(move |address| {
        if !open_link(&address) {
            if let Some(app) = weak.upgrade() {
                app.set_chat_status("Could not open this link.".into());
            }
        }
    });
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
