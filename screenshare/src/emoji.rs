//! Searchable Unicode emoji catalog, aliases, skin tones and persisted recents.
use crate::{AppWindow, EmojiEntry, EmojiPicker};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    path::PathBuf,
    rc::Rc,
    sync::OnceLock,
};

struct Entry {
    name: String,
    glyph: String,
    aliases: Vec<String>,
    category: i32,
    tone: bool,
    search_terms: String,
    search_aliases: Vec<String>,
}
fn catalog() -> &'static [Entry] {
    static DATA: OnceLock<Vec<Entry>> = OnceLock::new();
    DATA.get_or_init(|| {
        let value: serde_json::Value =
            serde_json::from_str(include_str!("../ui/emoji-catalog.json"))
                .expect("bundled emoji catalog");
        value
            .as_array()
            .unwrap()
            .iter()
            .map(|e| Entry {
                name: e["name"].as_str().unwrap().into(),
                glyph: e["glyph"].as_str().unwrap().into(),
                aliases: e["aliases"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|a| a.as_str().unwrap().into())
                    .collect(),
                category: e["category"].as_i64().unwrap() as i32,
                tone: e["tone"].as_bool().unwrap(),
                search_terms: e["aliases"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|a| a.as_str().unwrap().replace('_', " "))
                    .collect::<Vec<_>>()
                    .join(" "),
                search_aliases: e["aliases"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|a| a.as_str().unwrap().replace('_', " "))
                    .collect(),
            })
            .collect()
    })
}
fn shortcode_index() -> &'static HashMap<&'static str, usize> {
    static INDEX: OnceLock<HashMap<&'static str, usize>> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut index = HashMap::new();
        for (position, entry) in catalog().iter().enumerate() {
            for alias in &entry.aliases {
                // Preserve the previous first-match behavior for duplicate aliases.
                index.entry(alias.as_str()).or_insert(position);
            }
        }
        index
    })
}
fn glyph(entry: &Entry, tone: i32) -> String {
    if !entry.tone || !(1..=5).contains(&tone) {
        return entry.glyph.clone();
    }
    let mut chars = entry.glyph.chars();
    let first = chars.next().unwrap();
    format!(
        "{first}{}{}",
        char::from_u32(0x1f3fa + tone as u32).unwrap(),
        chars.filter(|c| *c != '\u{fe0f}').collect::<String>()
    )
}
fn base(value: &str) -> String {
    value
        .chars()
        .filter(|c| !('\u{1f3fb}'..='\u{1f3ff}').contains(c) && *c != '\u{fe0f}')
        .collect()
}
fn recognized(value: &str) -> bool {
    catalog()
        .iter()
        .any(|e| e.glyph == value || (e.tone && (1..=5).any(|t| glyph(e, t) == value)))
}
/// Keep the emoji fallback font for messages that actually need its glyphs.
/// Ordinary text uses the app font, matching the rest of the interface.
pub fn contains_emoji(value: &str) -> bool {
    static STARTERS: OnceLock<HashSet<char>> = OnceLock::new();
    let starters = STARTERS.get_or_init(|| {
        catalog()
            .iter()
            .filter_map(|entry| entry.glyph.chars().next())
            .filter(|character| !character.is_ascii())
            .collect()
    });
    value.chars().any(|character| starters.contains(&character) || character == '\u{20e3}')
}
// Slint images belong to the UI thread. Cache each parsed SVG there rather than
// decoding it for every search, conversation refresh or skin-tone change.
thread_local! {
    static IMAGES: RefCell<HashMap<String, slint::Image>> = RefCell::new(HashMap::new());
}
fn image_key(value: &str) -> String {
    value.chars().filter(|c| *c != '\u{fe0f}').collect()
}
fn artwork() -> &'static HashMap<String, String> {
    static DATA: OnceLock<HashMap<String, String>> = OnceLock::new();
    DATA.get_or_init(|| {
        let supplied: HashMap<String, String> =
            serde_json::from_str(include_str!("../ui/emoji-svg.json"))
                .expect("bundled emoji artwork");
        supplied
            .into_iter()
            .map(|(key, svg)| (image_key(&key), svg))
            .collect()
    })
}
fn entry(value: &str, name: &str) -> EmojiEntry {
    let key = image_key(value);
    let icon = IMAGES.with(|cache| {
        cache
            .borrow_mut()
            .entry(key.clone())
            .or_insert_with(|| {
                artwork()
                    .get(&key)
                    .and_then(|svg| slint::Image::load_from_svg_data(svg.as_bytes()).ok())
                    .unwrap_or_default()
            })
            .clone()
    });
    EmojiEntry {
        glyph: value.into(),
        name: name.into(),
        colored: icon.size().width > 0,
        icon,
    }
}
/// Return complete image sequences for borderless emoji messages. Keep tones
/// and ZWJ combinations intact; stripping FE0F only normalizes presentation.
pub fn message_images(value: &str) -> ModelRc<EmojiEntry> {
    static MAXIMUM: OnceLock<usize> = OnceLock::new();
    let normalized = image_key(value);
    let mut remaining = normalized.trim();
    let maximum = *MAXIMUM.get_or_init(|| artwork().keys().map(String::len).max().unwrap_or(0));
    let mut images = Vec::new();
    while !remaining.is_empty() {
        let end = (1..=remaining.len().min(maximum)).rev().find(|&end| {
            remaining.is_char_boundary(end) && artwork().contains_key(&remaining[..end])
        });
        let Some(end) = end else {
            // A newer catalog entry may have no artwork in the supplied font.
            // Fall back to visible outline text instead of dropping its glyph.
            images.push(entry(remaining, remaining));
            break;
        };
        images.push(entry(&remaining[..end], &remaining[..end]));
        remaining = remaining[end..].trim_start();
    }
    ModelRc::new(VecModel::from(images))
}
/// Match complete bundled emoji sequences, including tones, flags and ZWJ
/// combinations. Ordinary text/digits must never receive emoji-only styling.
pub fn is_emoji_only(value: &str) -> bool {
    static INDEX: OnceLock<(HashSet<String>, usize)> = OnceLock::new();
    let (sequences, maximum) = INDEX.get_or_init(|| {
        let sequences: HashSet<_> = catalog().iter().map(|entry| base(&entry.glyph)).collect();
        let maximum = sequences.iter().map(String::len).max().unwrap_or(0);
        (sequences, maximum)
    });
    let normalized = base(value);
    let mut remaining = normalized.trim();
    let mut found = false;
    while !remaining.is_empty() {
        let end = (1..=remaining.len().min(*maximum))
            .rev()
            .find(|&end| remaining.is_char_boundary(end) && sequences.contains(&remaining[..end]));
        let Some(end) = end else { return false };
        found = true;
        remaining = remaining[end..].trim_start();
    }
    found
}
fn results(query: &str, category: i32, tone: i32, recent: &[String]) -> Vec<EmojiEntry> {
    let query = query
        .trim()
        .trim_matches(':')
        .to_lowercase()
        .replace('_', " ");
    if query.is_empty() && category == 0 {
        return recent
            .iter()
            .filter_map(|g| {
                catalog()
                    .iter()
                    .find(|e| base(&e.glyph) == base(g))
                    .map(|e| entry(g, &e.name))
            })
            .collect();
    }
    let mut entries: Vec<_> = catalog()
        .iter()
        .filter(|e| {
            if query.is_empty() {
                return e.category == category;
            }
            query
                .split_whitespace()
                .all(|word| e.search_terms.contains(word))
                || e.glyph == query
        })
        .collect();
    if !query.is_empty() {
        entries.sort_by_key(|e| !e.search_aliases.iter().any(|a| a == &query));
    }
    entries
        .into_iter()
        .map(|e| entry(&glyph(e, tone), &e.name))
        .collect()
}
pub fn expand_shortcodes(text: &str, tone: i32) -> String {
    let mut output = String::new();
    let mut remaining = text;
    while let Some(start) = remaining.find(':') {
        output.push_str(&remaining[..start]);
        remaining = &remaining[start..];
        if let Some(end) = remaining[1..].find(':').map(|p| p + 1) {
            let name = &remaining[1..end];
            if name.len() <= 64
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_+-".contains(&b))
            {
                if let Some(&position) = shortcode_index().get(name) {
                    let entry = &catalog()[position];
                    output.push_str(&glyph(entry, tone));
                    remaining = &remaining[end + 1..];
                    continue;
                }
            }
        }
        output.push(':');
        remaining = &remaining[1..];
    }
    output.push_str(remaining);
    output
}
fn publish(app: &AppWindow, recent: &[String]) {
    let picker = app.global::<EmojiPicker>();
    picker.set_symbols(ModelRc::new(VecModel::from(
        ["◷", "😀", "👋", "🐻", "🍔", "⚽", "🚗", "💡", "♥", "⚑"]
            .into_iter()
            .map(|value| entry(value, value))
            .collect::<Vec<_>>(),
    )));
    picker.set_tones(ModelRc::new(VecModel::from(
        ["👋", "👋🏻", "👋🏼", "👋🏽", "👋🏾", "👋🏿"]
            .into_iter()
            .map(|value| entry(value, value))
            .collect::<Vec<_>>(),
    )));
    picker.set_results(ModelRc::new(VecModel::from(results(
        &picker.get_query(),
        picker.get_category(),
        picker.get_tone(),
        recent,
    ))));
}
pub fn setup(app: &AppWindow) {
    #[cfg(target_os = "android")]
    let folder = crate::config_dir();
    #[cfg(not(target_os = "android"))]
    let folder = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            directories::BaseDirs::new()
                .map(|dirs| dirs.config_dir().to_path_buf())
                .unwrap_or_else(std::env::temp_dir)
        });
    setup_at(app, folder.join("screenshare/emoji.json"));
}
pub fn setup_at(app: &AppWindow, path: PathBuf) {
    app.global::<EmojiPicker>().set_image_rendering(true);
    let saved = std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .unwrap_or_default();
    let recent = saved["recent"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str())
                .filter(|v| recognized(v))
                .take(32)
                .map(String::from)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    app.global::<EmojiPicker>()
        .set_tone(saved["tone"].as_i64().unwrap_or(0).clamp(0, 5) as i32);
    let recent = Rc::new(RefCell::new(recent));
    publish(app, &recent.borrow());
    let weak = app.as_weak();
    let values = recent.clone();
    app.global::<EmojiPicker>().on_refresh(move || {
        if let Some(app) = weak.upgrade() {
            publish(&app, &values.borrow());
        }
    });
    let weak = app.as_weak();
    app.global::<EmojiPicker>().on_used(move |value| {
        if !recognized(&value) {
            return;
        }
        let Some(app) = weak.upgrade() else {
            return;
        };
        let mut recent = recent.borrow_mut();
        recent.retain(|g| g.as_str() != value.as_str());
        recent.insert(0, value.to_string());
        recent.truncate(32);
        let data =
            serde_json::json!({"recent": &*recent, "tone": app.global::<EmojiPicker>().get_tone()});
        let saved = (|| -> std::io::Result<()> {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let tmp = path.with_extension("json.tmp");
            std::fs::write(&tmp, serde_json::to_vec_pretty(&data)?)?;
            std::fs::rename(tmp, &path)
        })();
        if saved.is_err() {
            app.set_chat_status("Could not save recent emojis.".into());
        }
        publish(&app, &recent);
    });
    let weak = app.as_weak();
    app.on_chat_insert_emoji(move |value, anchor, cursor| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        if !recognized(&value) {
            return;
        }
        let mut text = app.get_chat_draft().to_string();
        let start = anchor.min(cursor).max(0) as usize;
        let end = anchor.max(cursor).max(0) as usize;
        let (start, end) = if text.is_char_boundary(start) && text.is_char_boundary(end) {
            (start, end)
        } else {
            (text.len(), text.len())
        };
        text.replace_range(start..end, &value);
        let offset = start + value.len();
        app.set_chat_draft(text.clone().into());
        app.invoke_chat_draft_updated(text.into());
        let weak = app.as_weak();
        let conversation = app.get_chat_active_id();
        slint::Timer::single_shot(std::time::Duration::ZERO, move || {
            if let Some(app) = weak.upgrade() {
                if app.get_page() == 1 && app.get_chat_active_id() == conversation {
                    app.set_chat_select_edit_text(false);
                    app.set_chat_cursor_offset(offset as i32);
                    app.set_chat_focus_revision(app.get_chat_focus_revision() + 1);
                }
            }
        });
    });
}
#[cfg(test)]
mod tests {
    #[test]
    fn emoji_only_rejects_text_and_handles_sequences() {
        for value in ["😀", " 👍🏽 ", "❤️", "😀 🚀", "🇺🇸", "👨‍👩‍👧‍👦", "1️⃣"]
        {
            assert!(super::is_emoji_only(value), "{value:?}");
        }
        for value in [
            "",
            "   ",
            "hello 😀",
            "😀!",
            "123",
            ":smile:",
            "\u{fe0f}",
            "\u{1f3fb}",
        ] {
            assert!(!super::is_emoji_only(value), "{value:?}");
        }
    }
    use super::*;
    #[test]
    fn search_categories_tones_and_shortcodes() {
        assert!(catalog().len() > 1000);
        for category in 1..=9 {
            assert!(!results("", category, 0, &[]).is_empty());
        }
        assert_eq!(results(":thumbsup:", 1, 3, &[])[0].glyph, "👍🏽");
        assert!(results("totally nonexistent search", 1, 0, &[]).is_empty());
        assert_eq!(
            expand_shortcodes("hi :smile: :+1: :unknown:", 0),
            "hi 😄 👍 :unknown:"
        );
        assert_eq!(
            expand_shortcodes("https://example.org:8080/ :", 0),
            "https://example.org:8080/ :"
        );
        assert_eq!(results("", 0, 0, &["👍🏽".into()])[0].glyph, "👍🏽");
    }
}
