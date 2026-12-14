use crate::AppWindow;
use slint::{ComponentHandle, ModelRc, VecModel};
#[cfg(not(target_os = "android"))]
use std::process::Command;
use std::{
    path::{Path, PathBuf},
    sync::{mpsc, Arc, Mutex},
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
pub struct Runtime {
    pub preferences: Preferences,
    _timer: slint::Timer,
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
                    .map(|s| {
                        let name = s.to_string_lossy().into_owned();
                        if name == format!("slot-{i}") {
                            "Custom sound".into()
                        } else {
                            name
                        }
                    })
                    .unwrap_or_else(|| format!("Default · {}", DEFAULT_NAMES[i]))
                    .into()
            })
            .collect::<Vec<_>>(),
    )));
}
#[cfg(target_os = "android")]
fn validate(path: &Path) -> Result<(), String> {
    crate::native::request("validateAudio", &path.to_string_lossy()).map(|_| ())
}
#[cfg(not(target_os = "android"))]
fn validate(path: &Path) -> Result<(), String> {
    if !path.is_file() {
        return Err("That sound file is no longer available.".into());
    }
    let output = Command::new("ffprobe")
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
        .arg(path)
        .output()
        .map_err(|_| "FFmpeg is required to check sound files.")?;
    if output.status.success() && String::from_utf8_lossy(&output.stdout).trim() == "audio" {
        Ok(())
    } else {
        Err("Choose a valid audio file, such as MP3, WAV, OGG or FLAC.".into())
    }
}
#[cfg(target_os = "android")]
fn choose(index: usize) -> Result<Option<PathBuf>, String> {
    crate::native::pick("audio/*").and_then(|path| {
        let Some(path) = path else { return Ok(None) };
        let _import = crate::import_lease::ImportLease::claim(&path)?;
        validate(&path)?;
        // Settings own three durable slots; they must not reference a temporary
        // SAF import that startup cleanup can remove.
        let imports = crate::import_lease::root()?;
        let directory = imports
            .parent()
            .ok_or("Invalid private import storage.")?
            .join("flint/sound-files");
        std::fs::create_dir_all(&directory).map_err(|_| "Could not retain app sound.")?;
        let mut saved = tempfile::NamedTempFile::new_in(&directory)
            .map_err(|_| "Could not retain app sound.")?;
        let mut source = std::fs::File::open(&path).map_err(|_| "Could not open app sound.")?;
        std::io::copy(&mut source, &mut saved)
            .map_err(|_| "Could not retain app sound; check free space.")?;
        let destination = directory.join(format!("slot-{index}"));
        saved
            .persist(&destination)
            .map_err(|_| "Could not commit app sound.")?;
        Ok(Some(destination))
    })
}
#[cfg(not(target_os = "android"))]
fn choose(_index: usize) -> Result<Option<PathBuf>, String> {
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
    validate(&path)?;
    Ok(Some(path))
}
pub fn setup(app: &AppWindow, path: PathBuf) -> Runtime {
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
        std::thread::spawn(move || {
            let _ = sender.send((index as usize, choose(index as usize)));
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
        preferences,
        _timer: timer,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sound_preferences_persist_reset_and_fall_back_for_missing_files() {
        let folder = std::env::temp_dir().join(format!("flint-sound-test-{}", std::process::id()));
        let file = folder.join("sounds.json");
        let ring = folder.join("ring.mp3");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(&ring, include_bytes!("../ring.mp3")).unwrap();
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
