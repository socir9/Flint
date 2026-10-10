//! Local editor actions use Slint input events, preserving the native caret/undo.
use crate::{EmojiChoice, OrbitChat};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::rc::Rc;

pub const EMOJI: [(&str, &str); 6] = [
    ("✨", "sparkles"),
    ("🌿", "herb"),
    ("💫", "dizzy"),
    ("👍", "thumbs up"),
    ("❤️", "heart"),
    ("🎉", "party popper"),
];

pub fn bind(app: &OrbitChat) {
    let choices = Rc::new(
        crate::emoji_catalog::RECORDS
            .iter()
            .map(|entry| EmojiChoice {
                glyph: entry.glyph.into(),
                label: entry.label.into(),
                category: entry.category.into(),
                picture: slint::Image::load_from_svg_data(entry.svg)
                    .expect("vendored emoji artwork is validated"),
            })
            .collect::<Vec<_>>(),
    );
    app.set_emoji_choices(ModelRc::new(VecModel::from(choices.as_ref().clone())));
    app.set_reaction_choices(ModelRc::new(VecModel::from(
        choices
            .iter()
            .filter(|choice| {
                orbitchat::application::SUPPORTED_REACTIONS.contains(&choice.glyph.as_str())
            })
            .cloned()
            .collect::<Vec<_>>(),
    )));
    refresh_recent_reactions(app, &choices);
    let recent_choices = choices.clone();
    let weak = app.as_weak();
    app.on_recent_reactions_changed(move || {
        if let Some(app) = weak.upgrade() {
            refresh_recent_reactions(&app, &recent_choices);
        }
    });
    let weak = app.as_weak();
    app.on_emoji_filter_changed(move || {
        let Some(app) = weak.upgrade() else { return };
        let query = app.get_emoji_query().trim().to_lowercase();
        let category = [
            "All",
            "Smileys",
            "People",
            "Nature",
            "Food",
            "Travel",
            "Activities",
            "Objects",
            "Symbols",
        ]
        .get(app.get_emoji_category() as usize)
        .copied()
        .unwrap_or("All");
        let rows = choices
            .iter()
            .filter(|row| {
                (category == "All" || row.category == category)
                    && (query.is_empty()
                        || row.label.to_lowercase().contains(query.as_str())
                        || row.glyph.contains(query.as_str()))
            })
            .cloned()
            .collect::<Vec<_>>();
        app.set_emoji_choices(ModelRc::new(VecModel::from(rows)));
    });
    let weak = app.as_weak();
    app.on_pick_emoji(move |glyph| {
        let Some(app) = weak.upgrade() else { return };
        if !app.get_emoji_open()
            || !app.get_can_send()
            || !crate::emoji_catalog::RECORDS
                .iter()
                .any(|entry| entry.glyph == glyph.as_str())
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
                || (!app.get_dialog_title().is_empty() && app.get_dialog_kind() != "search")
                || (app.get_media_open() && !app.get_media_inline())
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

fn refresh_recent_reactions(app: &OrbitChat, choices: &[EmojiChoice]) {
    let mut ordered = Vec::new();
    for glyph in app.get_recent_reaction_glyphs().iter().chain(
        [
            "👍", "👎", "🔥", "❤️", "👋", "😂", "🎉", "🚀", "😺", "✨", "🌿", "💫",
        ]
        .into_iter()
        .map(slint::SharedString::from),
    ) {
        if !ordered
            .iter()
            .any(|choice: &EmojiChoice| choice.glyph == glyph)
            && orbitchat::application::SUPPORTED_REACTIONS.contains(&glyph.as_str())
            && let Some(choice) = choices.iter().find(|choice| choice.glyph == glyph)
        {
            ordered.push(choice.clone());
        }
    }
    app.set_recent_reaction_choices(ModelRc::new(VecModel::from(ordered)));
}
