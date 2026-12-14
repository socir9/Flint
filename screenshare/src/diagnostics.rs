//! Bounded, profile-local technical events. This API cannot accept dynamic text.
//! Never pass account data, payloads, endpoints, tokens or SDK error strings here.
use serde_json::{Map, Value as JsonValue, json};
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Mutex, Once},
};

const MAX_FILE_BYTES: u64 = 256 * 1024;
const MAX_LINE_BYTES: usize = 2048;
const MAX_FIELDS: usize = 8;
static STORE: Mutex<Option<Store>> = Mutex::new(None);
static PANIC_HOOK: Once = Once::new();

/// Only booleans, numeric technical metadata and compile-time category codes.
#[derive(Clone, Copy, Debug)]
pub enum Value {
    Bool(bool),
    Count(u64),
    Code(&'static str),
    /// A parsed request correlation UUID, never an arbitrary header/string.
    Correlation(uuid::Uuid),
}

struct Store {
    current: PathBuf,
    previous: PathBuf,
}

impl Store {
    fn open(profile: &Path) -> io::Result<Self> {
        let directory = profile.join("diagnostics");
        fs::create_dir_all(&directory)?;
        if fs::symlink_metadata(&directory)?.file_type().is_symlink() {
            return Err(io::Error::other(
                "Diagnostic directory cannot be a symbolic link",
            ));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&directory, fs::Permissions::from_mode(0o700))?;
        }
        let store = Self {
            current: directory.join("events.jsonl"),
            previous: directory.join("events.previous.jsonl"),
        };
        for path in [&store.current, &store.previous] {
            match fs::symlink_metadata(path) {
                Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
                    return Err(io::Error::other("Diagnostic file must be a regular file"));
                }
                Ok(metadata) if metadata.len() > MAX_FILE_BYTES => {
                    OpenOptions::new().write(true).open(path)?.set_len(0)?;
                }
                Ok(_) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        Ok(store)
    }

    fn append(&mut self, line: &[u8], durable: bool) -> io::Result<()> {
        if line.is_empty() || line.len() > MAX_LINE_BYTES {
            return Err(io::Error::other("Diagnostic event exceeds its size limit"));
        }
        let size = match fs::metadata(&self.current) {
            Ok(metadata) => metadata.len(),
            Err(error) if error.kind() == io::ErrorKind::NotFound => 0,
            Err(error) => return Err(error),
        };
        if size.saturating_add(line.len() as u64) > MAX_FILE_BYTES {
            match fs::remove_file(&self.previous) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
            fs::rename(&self.current, &self.previous)?;
        }
        let mut options = OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&self.current)?;
        file.write_all(line)?;
        if durable {
            file.sync_data()?;
        }
        Ok(())
    }
}

/// Initialize after acquiring the application's profile lock. Logging failure
/// never disables the application and does not enable another persistence path.
pub fn initialize(profile: &Path) -> io::Result<()> {
    let store = Store::open(profile)?;
    let mut destination = STORE
        .lock()
        .map_err(|_| io::Error::other("Diagnostics unavailable"))?;
    if destination
        .as_ref()
        .is_some_and(|old| old.current != store.current)
    {
        return Err(io::Error::other(
            "Diagnostics already belongs to another profile",
        ));
    }
    *destination = Some(store);
    Ok(())
}

fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

fn encode(event: &str, fields: Map<String, JsonValue>) -> Option<Vec<u8>> {
    if !identifier(event) || fields.len() > MAX_FIELDS {
        return None;
    }
    let mut line = serde_json::to_vec(&json!({
        "schema": 1,
        "app_version": env!("CARGO_PKG_VERSION"),
        "time_utc": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        "event": event,
        "fields": fields,
    }))
    .ok()?;
    line.push(b'\n');
    (line.len() <= MAX_LINE_BYTES).then_some(line)
}

fn event_line(event: &'static str, values: &[(&'static str, Value)]) -> Option<Vec<u8>> {
    if values.len() > MAX_FIELDS {
        return None;
    }
    let mut fields = Map::new();
    for (key, value) in values {
        if !identifier(key) {
            return None;
        }
        let value = match value {
            Value::Bool(value) => json!(value),
            Value::Correlation(value) => json!(value.to_string()),
            Value::Count(value) => json!(value),
            Value::Code(value) if identifier(value) => json!(value),
            Value::Code(_) => return None,
        };
        if fields.insert((*key).into(), value).is_some() {
            return None;
        }
    }
    encode(event, fields)
}

fn append_best_effort(line: &[u8], durable: bool) {
    // A panic while logging must not deadlock on the logger's own mutex.
    if let Ok(mut destination) = STORE.try_lock() {
        if let Some(store) = destination.as_mut() {
            let _ = store.append(line, durable);
        }
    }
}

/// Best effort. Busy/unavailable storage drops the event rather than blocking a
/// UI/media action. Event, field and code strings must be fixed source literals.
pub fn record(event: &'static str, fields: &[(&'static str, Value)]) {
    if let Some(line) = event_line(event, fields) {
        append_best_effort(&line, false);
    }
}

fn panic_line(thread: u64, location: Option<(&str, u32, u32)>) -> Option<Vec<u8>> {
    let mut fields = Map::new();
    fields.insert("thread_id".into(), json!(thread));
    if let Some((file, line, column)) = location {
        // Strip build paths (including user names); keep a bounded source basename.
        let file: String = file
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default()
            .chars()
            .filter(|character| {
                character.is_ascii_alphanumeric() || matches!(*character, '.' | '_' | '-')
            })
            .take(96)
            .collect();
        fields.insert("source_file".into(), json!(file));
        fields.insert("source_line".into(), json!(line));
        fields.insert("source_column".into(), json!(column));
    }
    encode("rust_panic", fields)
}

/// Records source location and a numeric thread ID only. No panic payload,
/// backtrace, thread name, SDK text, OS dump or account content is collected.
pub fn install_panic_hook() {
    PANIC_HOOK.call_once(|| {
        std::panic::set_hook(Box::new(|info| {
            let thread = format!("{:?}", std::thread::current().id());
            let thread = thread
                .strip_prefix("ThreadId(")
                .and_then(|value| value.strip_suffix(')'))
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or(0);
            let location = info
                .location()
                .map(|location| (location.file(), location.line(), location.column()));
            if let Some(line) = panic_line(thread, location) {
                append_best_effort(&line, true);
            }
            eprintln!(
                "OrbitChat stopped after an internal error. Check the local diagnostic events."
            );
        }))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostic_schema_rejects_payload_like_text_and_strips_build_paths() {
        assert!(
            event_line(
                "call_failed",
                &[
                    ("category", Value::Code("signaling")),
                    ("status", Value::Count(401))
                ]
            )
            .is_some()
        );
        assert!(
            event_line(
                "call_failed",
                &[("category", Value::Code("wss://host/?token=secret"))]
            )
            .is_none()
        );
        assert!(event_line("payload\ncontent", &[]).is_none());
        assert!(
            event_line(
                "event",
                &[
                    ("duplicate", Value::Bool(true)),
                    ("duplicate", Value::Bool(false))
                ]
            )
            .is_none()
        );
        assert!(event_line("event", &[("value", Value::Count(1)); MAX_FIELDS + 1]).is_none());
        let line = panic_line(
            7,
            Some(("C:\\Users\\private-user\\project\\main.rs", 42, 9)),
        )
        .unwrap();
        let text = std::str::from_utf8(&line).unwrap();
        assert!(!text.contains("private-user") && !text.contains("project"));
        let event: JsonValue = serde_json::from_slice(&line).unwrap();
        assert_eq!(event["fields"]["source_file"], "main.rs");
        assert_eq!(event["fields"]["thread_id"], 7);
        assert!(event.get("payload").is_none());
    }

    #[test]
    fn diagnostic_rotation_keeps_only_two_bounded_parseable_files() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = Store::open(directory.path()).unwrap();
        for count in 0..5000 {
            let line = event_line(
                "synthetic_technical_event",
                &[("count", Value::Count(count))],
            )
            .unwrap();
            store.append(&line, false).unwrap();
        }
        for path in [&store.current, &store.previous] {
            let data = fs::read(path).unwrap();
            assert!(data.len() as u64 <= MAX_FILE_BYTES);
            for line in data
                .split(|byte| *byte == b'\n')
                .filter(|line| !line.is_empty())
            {
                assert!(line.len() < MAX_LINE_BYTES);
                assert_eq!(
                    serde_json::from_slice::<JsonValue>(line).unwrap()["event"],
                    "synthetic_technical_event"
                );
            }
        }
        assert_eq!(
            fs::read_dir(store.current.parent().unwrap())
                .unwrap()
                .count(),
            2
        );
    }
}
