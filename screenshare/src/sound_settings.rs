use crate::AppWindow;
use slint::{ComponentHandle, ModelRc, VecModel};
#[cfg(not(windows))]
use std::process::Command;
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    time::Duration,
};

pub type Preferences = Arc<Mutex<[Option<PathBuf>; 3]>>;
pub fn defaults() -> Preferences {
    Arc::new(Mutex::new([None, None, None]))
}
pub fn selected(preferences: &Preferences, index: usize) -> Option<PathBuf> {
    preferences.lock().unwrap()[index]
        .clone()
        .filter(|path| path.is_file())
}
#[derive(Default)]
struct Validation {
    cancelled: AtomicBool,
    active: AtomicBool,
}
pub struct Runtime {
    validation: Arc<Validation>,
    pub preferences: Preferences,
    _timer: slint::Timer,
}
impl Drop for Runtime {
    fn drop(&mut self) {
        self.validation.cancelled.store(true, Ordering::Release);
        // A system file picker may remain open; no probe can start after cancel.
        // An already running probe must be reaped before application teardown.
        while self.validation.active.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}
const KEYS: [&str; 3] = ["notification", "ringtone", "busy"];
const DEFAULT_NAMES: [&str; 3] = ["notification-sound.mp3", "ring.mp3", "busy.mp3"];
fn load(path: &Path) -> [Option<PathBuf>; 3] {
    let data = std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .unwrap_or_default();
    std::array::from_fn(|i| {
        data[KEYS[i]]
            .as_str()
            .map(PathBuf::from)
            .filter(|p| p.is_file())
    })
}
fn save(path: &Path, values: &[Option<PathBuf>; 3]) -> Result<(), String> {
    let data: serde_json::Map<String, serde_json::Value> = KEYS
        .iter()
        .enumerate()
        .map(|(i, key)| {
            (
                (*key).into(),
                values[i]
                    .as_ref()
                    .map(|p| serde_json::Value::String(p.to_string_lossy().into()))
                    .unwrap_or_default(),
            )
        })
        .collect();
    let parent = path.parent().ok_or("Invalid sound preferences path.")?;
    std::fs::create_dir_all(parent).map_err(|_| "Could not save sound preferences.")?;
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, serde_json::to_vec_pretty(&data).unwrap())
        .and_then(|_| std::fs::rename(temporary, path))
        .map_err(|_| "Could not save sound preferences.".into())
}
fn publish(app: &AppWindow, preferences: &Preferences) {
    let values = preferences.lock().unwrap();
    app.set_sound_filenames(ModelRc::new(VecModel::from(
        (0..3)
            .map(|i| {
                values[i]
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| format!("Default · {}", DEFAULT_NAMES[i]))
                    .into()
            })
            .collect::<Vec<_>>(),
    )));
}
#[cfg(test)]
fn validate(path: &Path) -> Result<(), String> {
    validate_with_cancel(path, &Validation::default())
}
fn validate_with_cancel(path: &Path, validation: &Validation) -> Result<(), String> {
    validation.active.store(true, Ordering::Release);
    struct Finish<'a>(&'a AtomicBool);
    impl Drop for Finish<'_> {
        fn drop(&mut self) {
            self.0.store(false, Ordering::Release);
        }
    }
    let _finish = Finish(&validation.active);
    if !path.is_file() {
        return Err("That sound file is no longer available.".into());
    }
    let mut command = crate::process::local_media_command("ffprobe");
    command
        .args([
            "-v",
            "error",
            "-select_streams",
            "a:0",
            "-show_entries",
            "stream=codec_type",
            "-of",
            "csv=p=0",
        ])
        .arg(path);
    let bytes = crate::process::run_preview(
        &mut command,
        Duration::from_secs(5),
        &validation.cancelled,
        64 * 1024,
    )?;
    if String::from_utf8_lossy(&bytes).trim() == "audio" {
        Ok(())
    } else {
        Err("Choose a valid audio file, such as MP3, WAV, OGG or FLAC.".into())
    }
}
fn choose(validation: &Validation) -> Result<Option<PathBuf>, String> {
    #[cfg(windows)]
    {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Choose an app sound")
            .add_filter(
                "Audio",
                &["mp3", "wav", "ogg", "flac", "m4a", "aac", "opus"],
            )
            .pick_file()
        {
            validate_with_cancel(&path, validation)?;
            return Ok(Some(path));
        }
        return Ok(None);
    }
    #[cfg(not(windows))]
    {
        let output = Command::new("zenity")
            .args([
                "--file-selection",
                "--title=Choose an app sound",
                "--file-filter=Audio | *.mp3 *.wav *.ogg *.flac *.m4a *.aac *.opus",
                "--file-filter=All files | *",
            ])
            .output()
            .or_else(|_| {
                Command::new("kdialog")
                    .args([
                        "--getopenfilename",
                        ".",
                        "*.mp3 *.wav *.ogg *.flac *.m4a *.aac *.opus",
                        "--title",
                        "Choose an app sound",
                    ])
                    .output()
            })
            .map_err(|_| "Install zenity or kdialog to choose a sound file.")?;
        if output.status.code() == Some(1) {
            return Ok(None);
        }
        if !output.status.success() {
            return Err("The sound file chooser could not open.".into());
        }
        let path = PathBuf::from(
            String::from_utf8(output.stdout)
                .map_err(|_| "Could not read the file path.")?
                .trim_end_matches(['\r', '\n']),
        );
        let path =
            std::fs::canonicalize(path).map_err(|_| "That sound file is no longer available.")?;
        validate_with_cancel(&path, validation)?;
        Ok(Some(path))
    }
}
pub fn setup(app: &AppWindow, path: PathBuf) -> Runtime {
    let validation = Arc::new(Validation::default());
    let probe = validation.clone();
    let preferences = Arc::new(Mutex::new(load(&path)));
    publish(app, &preferences);
    let (sender, receiver) = mpsc::channel();
    let weak = app.as_weak();
    app.on_sound_choose(move |index| {
        let Some(app) = weak.upgrade() else { return };
        if app.get_sound_picking() || !(0..3).contains(&index) {
            return;
        }
        app.set_sound_picking(true);
        app.set_sound_status("".into());
        let sender = sender.clone();
        let validation = probe.clone();
        std::thread::spawn(move || {
            let _ = sender.send((index as usize, choose(&validation)));
        });
    });
    let values = preferences.clone();
    let file = path.clone();
    let weak = app.as_weak();
    app.on_sounds_reset(move || {
        let Some(app) = weak.upgrade() else { return };
        if app.get_sound_picking() {
            return;
        }
        match save(&file, &[None, None, None]) {
            Ok(()) => {
                *values.lock().unwrap() = [None, None, None];
                publish(&app, &values);
                app.set_sound_status("Default sounds restored.".into());
            }
            Err(error) => app.set_sound_status(error.into()),
        }
    });
    let weak = app.as_weak();
    let values = preferences.clone();
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(50),
        move || {
            let Some(app) = weak.upgrade() else { return };
            for (index, result) in receiver.try_iter() {
                app.set_sound_picking(false);
                match result {
                    Ok(Some(selected)) => {
                        let mut next = values.lock().unwrap().clone();
                        next[index] = Some(selected);
                        match save(&path, &next) {
                            Ok(()) => {
                                *values.lock().unwrap() = next;
                                publish(&app, &values);
                                app.set_sound_status(
                                    "Sound saved. Changes apply to the next playback.".into(),
                                );
                            }
                            Err(error) => app.set_sound_status(error.into()),
                        }
                    }
                    Ok(None) => {}
                    Err(error) => app.set_sound_status(error.into()),
                }
            }
        },
    );
    Runtime {
        validation,
        preferences,
        _timer: timer,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_a_local_ac3_sound() {
        let directory = tempfile::tempdir().unwrap();
        let sound = directory.path().join("sound.ac3");
        let generated = crate::process::command("ffmpeg")
            .args([
                "-v", "error", "-f", "lavfi", "-i", "sine=d=0.1", "-c:a", "ac3",
            ])
            .arg(&sound)
            .status()
            .expect("ffmpeg must be installed for the sound fixture");
        assert!(generated.success(), "failed to generate a synthetic AC-3 tone");
        validate(&sound).expect("a local AC-3 sound must pass validation");
    }

    #[test]
    fn sound_preferences_persist_reset_and_fall_back_for_missing_files() {
        let folder = std::env::temp_dir().join(format!("flint-sound-test-{}", std::process::id()));
        let file = folder.join("sounds.json");
        let ring = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ring.mp3");
        let settings = [None, Some(ring.clone()), Some(folder.join("missing.mp3"))];
        save(&file, &settings).unwrap();
        assert_eq!(load(&file), [None, Some(ring.clone()), None]);
        validate(&ring).unwrap();
        assert!(validate(&file).is_err());
        save(&file, &[None, None, None]).unwrap();
        assert_eq!(load(&file), [None, None, None]);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
