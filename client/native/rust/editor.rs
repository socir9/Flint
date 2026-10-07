//! Local editor actions use Slint input events, preserving the native caret/undo.
use crate::{EmojiChoice, OrbitChat};
use slint::{ComponentHandle, ModelRc, VecModel};

pub const EMOJI: [(&str, &str); 6] = [
    ("✨", "sparkles"),
    ("🌿", "herb"),
    ("💫", "dizzy"),
    ("👍", "thumbs up"),
    ("❤️", "heart"),
    ("🎉", "party popper"),
];

pub fn bind(app: &OrbitChat) {
    app.set_emoji_choices(ModelRc::new(VecModel::from(
        EMOJI
            .iter()
            .map(|(glyph, label)| EmojiChoice {
                glyph: (*glyph).into(),
                label: (*label).into(),
            })
            .collect::<Vec<_>>(),
    )));
    let weak = app.as_weak();
    app.on_pick_emoji(move |glyph| {
        let Some(app) = weak.upgrade() else { return };
        if !app.get_emoji_open()
            || !app.get_can_send()
            || !EMOJI.iter().any(|(allowed, _)| *allowed == glyph.as_str())
        {
            return;
        }
        if app.get_draft().chars().count() + glyph.chars().count() > 4000 {
            app.invoke_close_emoji();
            app.set_error(
                "The message limit is 4000 characters. Your draft has been preserved.".into(),
            );
            return;
        }
        let context = (app.get_session_key(), app.get_scope_id());
        app.invoke_close_emoji();
        let weak = app.as_weak();
        // Deliver after the pointer/key callback and focus restoration finish;
        // never re-enter the input dispatcher from inside its own callback.
        slint::Timer::single_shot(std::time::Duration::ZERO, move || {
            let Some(app) = weak.upgrade() else { return };
            if !app.get_authenticated()
                || !app.get_can_send()
                || context != (app.get_session_key(), app.get_scope_id())
                || !app.get_dialog_title().is_empty()
                || app.get_media_open()
                || app.get_settings_open()
                || app.get_emoji_open()
            {
                return;
            }
            app.window()
                .dispatch_event(slint::platform::WindowEvent::KeyPressed {
                    text: glyph.clone(),
                });
            app.window()
                .dispatch_event(slint::platform::WindowEvent::KeyReleased { text: glyph });
        });
    });
}
