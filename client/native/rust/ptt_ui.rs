use crate::OrbitChat;
use orbitchat::ptt::{Gate, Shortcut};
use slint::{
    ComponentHandle,
    winit_030::{EventResult, WinitWindowAccessor, winit},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
#[cfg(target_os = "linux")]
#[path = "wayland_drop.rs"]
mod wayland_drop;
fn physical_name(code: winit::keyboard::KeyCode) -> Option<String> {
    let name = format!("{code:?}").to_ascii_lowercase();
    let key = name
        .strip_prefix("key")
        .or_else(|| name.strip_prefix("digit"))
        .unwrap_or(&name);
    Shortcut {
        key: key.into(),
        ..Default::default()
    }
    .valid()
    .then(|| key.to_owned())
}
fn logical_name(text: &str) -> String {
    if text == " " {
        return "space".into();
    }
    use slint::platform::Key;
    for (index, key) in [
        Key::F1,
        Key::F2,
        Key::F3,
        Key::F4,
        Key::F5,
        Key::F6,
        Key::F7,
        Key::F8,
        Key::F9,
        Key::F10,
        Key::F11,
        Key::F12,
    ]
    .into_iter()
    .enumerate()
    {
        if text == slint::SharedString::from(key).as_str() {
            return format!("f{}", index + 1);
        }
    }
    text.to_ascii_lowercase()
}
fn apply_key(
    app: &OrbitChat,
    gate: &RefCell<Gate>,
    key: String,
    pressed: bool,
    repeat: bool,
    modifiers: [bool; 4],
) -> bool {
    let shortcut = Shortcut {
        key: app.get_ptt_key_name().to_ascii_lowercase(),
        control: app.get_ptt_control(),
        shift: app.get_ptt_shift(),
        alt: app.get_ptt_alt(),
        meta: app.get_ptt_meta(),
    };
    let [control, shift, alt, meta] = modifiers;
    let event = Shortcut {
        key,
        control,
        shift,
        alt,
        meta,
    };
    let safe = app.get_ptt_enabled()
        && app.get_ptt_window_focused()
        && app.get_authenticated()
        && app.get_call_status() == "connected"
        && !app.get_composer_editing()
        && app.get_dialog_title().is_empty()
        && !(app.get_media_open() && !app.get_media_inline())
        && !app.get_settings_open()
        && !app.get_emoji_open();
    let handled = gate
        .borrow_mut()
        .key_event(&shortcut, &event, pressed, repeat, safe);
    app.set_ptt_held(gate.borrow().held());
    app.invoke_ptt_state_changed();
    handled
}
pub(crate) fn physical_key(
    app: &OrbitChat,
    code: winit::keyboard::KeyCode,
    pressed: bool,
    repeat: bool,
    modifiers: winit::keyboard::ModifiersState,
) -> bool {
    let Some(key) = physical_name(code) else {
        return false;
    };
    app.invoke_physical_ptt_key(
        key.into(),
        pressed,
        repeat,
        modifiers.control_key(),
        modifiers.shift_key(),
        modifiers.alt_key(),
        modifiers.super_key(),
    )
}
pub(crate) fn physical_key_event(
    app: &OrbitChat,
    code: winit::keyboard::KeyCode,
    pressed: bool,
    repeat: bool,
    synthetic: bool,
    modifiers: winit::keyboard::ModifiersState,
) -> bool {
    if pressed && synthetic {
        return false;
    }
    physical_key(app, code, pressed, repeat, modifiers)
}
pub fn bind(app: &OrbitChat) {
    let gate = Rc::new(RefCell::new(Gate::default()));
    let weak = app.as_weak();
    let state = gate.clone();
    app.on_ptt_key(move |text, pressed, control, shift, alt, meta| {
        let Some(app) = weak.upgrade() else {
            return false;
        };
        // Native windows use physical codes and repeat metadata below. Logical
        // fallback is solely for the minimal headless platform.
        if app.window().with_winit_window(|_| ()).is_some() {
            return false;
        }
        apply_key(
            &app,
            &state,
            logical_name(text.as_str()),
            pressed,
            false,
            [control, shift, alt, meta],
        )
    });
    let weak = app.as_weak();
    let state = gate.clone();
    app.on_physical_ptt_key(move |key, pressed, repeat, control, shift, alt, meta| {
        let Some(app) = weak.upgrade() else {
            return false;
        };
        apply_key(
            &app,
            &state,
            key.to_string(),
            pressed,
            repeat,
            [control, shift, alt, meta],
        )
    });
    let weak = app.as_weak();
    app.on_ptt_reset(move || {
        gate.borrow_mut().release();
        if let Some(app) = weak.upgrade() {
            app.set_ptt_held(false);
            app.invoke_ptt_state_changed();
        }
    });
    let weak = app.as_weak();
    let modifiers = Cell::new(winit::keyboard::ModifiersState::empty());
    #[cfg(target_os = "linux")]
    let wayland_drop = wayland_drop::Binding::new(app);
    app.window().on_winit_window_event(move |_, event| {
        if let Some(app) = weak.upgrade() {
            #[cfg(target_os = "linux")]
            wayland_drop.window_event(&app, event);
            if let winit::event::WindowEvent::ModifiersChanged(value) = event {
                modifiers.set(value.state());
            }
            if matches!(event, winit::event::WindowEvent::Focused(false)) {
                modifiers.set(winit::keyboard::ModifiersState::empty());
            }
            window_event(&app, event);
            if let winit::event::WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } = event
            {
                if let winit::keyboard::PhysicalKey::Code(code) = event.physical_key {
                    if physical_key_event(
                        &app,
                        code,
                        event.state == winit::event::ElementState::Pressed,
                        event.repeat,
                        *is_synthetic,
                        modifiers.get(),
                    ) {
                        return EventResult::PreventDefault;
                    }
                } else if event.state == winit::event::ElementState::Released {
                    app.invoke_ptt_reset();
                }
            }
        }
        EventResult::Propagate
    });
}
pub(super) fn drop_allowed(app: &OrbitChat) -> bool {
    app.get_authenticated()
        && !app.get_scope_id().is_empty()
        && app.get_can_send()
        && app.get_dialog_title().is_empty()
        && !app.get_settings_open()
}
pub(crate) fn window_event(app: &OrbitChat, event: &winit::event::WindowEvent) {
    match event {
        winit::event::WindowEvent::HoveredFile(_) => {
            app.set_drop_hover(drop_allowed(app));
        }
        winit::event::WindowEvent::HoveredFileCancelled => app.set_drop_hover(false),
        winit::event::WindowEvent::DroppedFile(path) => {
            app.set_drop_hover(false);
            if drop_allowed(app) {
                if let Some(value) = path.to_str() {
                    app.invoke_dropped_file(value.into());
                } else {
                    app.set_error("This file path cannot be read by the client.".into());
                }
            }
        }
        _ => {}
    }
    if let winit::event::WindowEvent::Focused(focused) = event {
        app.set_ptt_window_focused(*focused);
        app.invoke_view_state_changed();
    }
    if matches!(
        event,
        winit::event::WindowEvent::Focused(false)
            | winit::event::WindowEvent::Destroyed
            | winit::event::WindowEvent::CloseRequested
            | winit::event::WindowEvent::ModifiersChanged(_)
    ) {
        app.invoke_ptt_reset();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn physical_codes_preserve_modified_digits_space_function_keys_and_layout() {
        use winit::keyboard::KeyCode;
        for (code, name) in [
            (KeyCode::KeyV, "v"),
            (KeyCode::Digit4, "4"),
            (KeyCode::Space, "space"),
            (KeyCode::F1, "f1"),
            (KeyCode::F12, "f12"),
        ] {
            assert_eq!(physical_name(code).as_deref(), Some(name));
        }
        assert_eq!(physical_name(KeyCode::Escape), None);
        assert_eq!(physical_name(KeyCode::Numpad4), None);
    }
}
