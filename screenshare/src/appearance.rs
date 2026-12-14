//! Local message and call appearance; no transport or palette state is replaced.
use crate::{AppWindow, CustomTheme};
use serde_json::{json, Value};
use slint::{ComponentHandle, Timer, TimerMode};
use std::{path::PathBuf, sync::mpsc, time::Duration};

fn decode_style(value: &Value) -> (bool, i32) {
    let alignment = match value["alignment"].as_str() {
        Some("left") => 0,
        Some("right") => 2,
        _ => value["alignment"]
            .as_i64()
            .filter(|v| (0..=2).contains(v))
            .unwrap_or(1) as i32,
    };
    (
        value["borderless_messages"].as_bool().unwrap_or(false),
        alignment,
    )
}

fn save(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let parent = path.parent().ok_or("Preference directory is missing.")?;
    std::fs::create_dir_all(parent).map_err(|_| "Could not create preference directory.")?;
    let mut file =
        tempfile::NamedTempFile::new_in(parent).map_err(|_| "Could not create preference file.")?;
    file.write_all(bytes)
        .and_then(|_| file.as_file().sync_all())
        .map_err(|_| "Could not save appearance preferences.")?;
    file.persist(path)
        .map_err(|_| "Could not save appearance preferences.")?;
    Ok(())
}

pub fn setup(app: &AppWindow, directory: PathBuf) -> Timer {
    enum Work {
        Save(bool, i32, f32),
    }
    enum Result {
        Loaded(bool, i32, f32),
        Saved(std::result::Result<(), String>),
    }
    let (work, receiver) = mpsc::channel();
    let (results, events) = mpsc::channel();
    std::thread::spawn(move || {
        let style = directory.join("message-style.json");
        let size = directory.join("incoming-call-size.txt");
        let value = std::fs::read(&style)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or(Value::Null);
        let (borderless, alignment) = decode_style(&value);
        let percent = std::fs::read_to_string(&size)
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or(100.)
            .clamp(75., 150.);
        let _ = results.send(Result::Loaded(borderless, alignment, percent));
        while let Ok(Work::Save(borderless, alignment, percent)) = receiver.recv() {
            let result = save(
                &style,
                json!({"borderless_messages": borderless, "alignment": alignment})
                    .to_string()
                    .as_bytes(),
            )
            .and_then(|_| save(&size, percent.to_string().as_bytes()));
            let _ = results.send(Result::Saved(result));
        }
    });
    let dirty = std::rc::Rc::new(std::cell::Cell::new(None::<std::time::Instant>));
    let edited = std::rc::Rc::new(std::cell::Cell::new(false));
    let changed = dirty.clone();
    let touched = edited.clone();
    app.global::<CustomTheme>()
        .on_message_style_changed(move || {
            touched.set(true);
            changed.set(Some(std::time::Instant::now()));
        });
    let changed = dirty.clone();
    let touched = edited.clone();
    app.on_incoming_size_changed(move || {
        touched.set(true);
        changed.set(Some(std::time::Instant::now()));
    });
    let timer = Timer::default();
    let weak = app.as_weak();
    timer.start(TimerMode::Repeated, Duration::from_millis(50), move || {
        let Some(app) = weak.upgrade() else { return };
        let theme = app.global::<CustomTheme>();
        for event in events.try_iter() {
            match event {
                Result::Loaded(borderless, alignment, size) if !edited.get() => {
                    theme.set_borderless_messages(borderless);
                    theme.set_message_alignment(alignment);
                    app.set_incoming_size_percent(size);
                }
                Result::Saved(Err(error)) => app.set_theme_status(error.into()),
                _ => {}
            }
        }
        if dirty
            .get()
            .is_some_and(|t| t.elapsed() >= Duration::from_millis(250))
        {
            dirty.set(None);
            let percent = app.get_incoming_size_percent();
            if percent.is_finite() {
                let _ = work.send(Work::Save(
                    theme.get_borderless_messages(),
                    theme.get_message_alignment().clamp(0, 2),
                    percent.clamp(75., 150.),
                ));
            }
        }
    });
    timer
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_styles_and_invalid_preferences_keep_defaults() {
        assert_eq!(
            decode_style(&json!({"borderless_messages":true})),
            (true, 1)
        );
        assert_eq!(decode_style(&json!({"alignment":"left"})), (false, 0));
        assert_eq!(decode_style(&json!({"alignment":"right"})), (false, 2));
        assert_eq!(decode_style(&json!({"alignment":99})), (false, 1));
    }
    #[test]
    fn preference_replacement_is_atomic_and_repeatable() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("message-style.json");
        save(&path, b"first").unwrap();
        save(&path, b"second").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"second");
    }
}
