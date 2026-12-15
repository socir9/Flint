use crate::{config_dir, AppWindow};
use serde_json::{json, Value};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::{
    path::Path,
    process::Command,
    rc::Rc,
    sync::{Arc, Mutex},
};

#[derive(Clone, Debug, PartialEq)]
struct Device {
    id: String,
    label: String,
}

#[derive(Default)]
struct Preferences {
    monitor: String,
    microphone: String,
    output: String,
    camera: String,
}

struct State {
    monitors: Vec<Device>,
    microphones: Vec<Device>,
    outputs: Vec<Device>,
    cameras: Vec<Device>,
    preferences: Preferences,
}

fn command(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

fn command_json(program: &str, args: &[&str]) -> Option<Value> {
    serde_json::from_str(&command(program, args)?).ok()
}

fn niri_monitors(value: &Value) -> Vec<Device> {
    let Some(outputs) = value.as_object() else {
        return vec![];
    };
    outputs
        .iter()
        .filter_map(|(name, output)| {
            let index = output["current_mode"].as_u64()? as usize;
            let mode = &output["modes"][index];
            let model = output["model"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(name);
            Some(Device {
                id: name.clone(),
                label: format!("{model} · {name} ({} × {})", mode["width"], mode["height"]),
            })
        })
        .collect()
}

fn hyprland_monitors(value: &Value) -> Vec<Device> {
    let Some(outputs) = value.as_array() else {
        return vec![];
    };
    outputs
        .iter()
        .filter_map(|output| {
            if output["disabled"].as_bool() == Some(true) {
                return None;
            }
            let name = output["name"].as_str()?;
            Some(Device {
                id: name.into(),
                label: format!("{name} ({} × {})", output["width"], output["height"]),
            })
        })
        .collect()
}

fn xrandr_monitors(source: &str) -> Vec<Device> {
    source
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let name = fields.next()?;
            if fields.next()? != "connected" {
                return None;
            }
            let mode = fields.find(|field| field.contains('x') && field.contains('+'))?;
            let resolution = mode.split('+').next()?.replace('x', " × ");
            Some(Device {
                id: name.into(),
                label: format!("{name} ({resolution})"),
            })
        })
        .collect()
}

#[allow(dead_code)]
fn discover_monitors() -> Vec<Device> {
    if std::env::var_os("NIRI_SOCKET").is_some() {
        if let Some(value) = command_json("niri", &["msg", "--json", "outputs"]) {
            let devices = niri_monitors(&value);
            if !devices.is_empty() {
                return devices;
            }
        }
    }
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
        if let Some(value) = command_json("hyprctl", &["-j", "monitors"]) {
            let devices = hyprland_monitors(&value);
            if !devices.is_empty() {
                return devices;
            }
        }
    }
    // XRandR reports real display outputs on X11, but can expose only an
    // XWayland virtual output under Wayland. Prefer DRM connectors there.
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        if let Some(source) = command("xrandr", &["--query"]) {
            let devices = xrandr_monitors(&source);
            if !devices.is_empty() {
                return devices;
            }
        }
    }
    let mut devices = Vec::new();
    if let Ok(entries) = std::fs::read_dir("/sys/class/drm") {
        for entry in entries.flatten() {
            if std::fs::read_to_string(entry.path().join("status"))
                .ok()
                .as_deref()
                != Some("connected\n")
            {
                continue;
            }
            let connector = entry.file_name().to_string_lossy().into_owned();
            let Some((_, name)) = connector.split_once('-') else {
                continue;
            };
            devices.push(Device {
                id: name.into(),
                label: name.into(),
            });
        }
    }
    devices.sort_by(|a, b| a.id.cmp(&b.id));
    devices.dedup_by(|a, b| a.id == b.id);
    devices
}

fn discover_cameras() -> Vec<Device> {
    let Ok(entries) = std::fs::read_dir("/sys/class/video4linux") else {
        return vec![];
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let device = format!("/dev/{}", entry.file_name().to_string_lossy());
            if command("v4l2-ctl", &["--device", &device, "--all"])
                .is_some_and(|details| !details.contains("Video Capture"))
            {
                return None;
            }
            let label = std::fs::read_to_string(entry.path().join("name"))
                .ok()?
                .trim()
                .to_string();
            Some(Device {
                id: device.clone(),
                label: format!("{label} · {device}"),
            })
        })
        .collect()
}

fn load_preferences(path: &Path) -> Preferences {
    let value = std::fs::read(path)
        .ok()
        .and_then(|source| serde_json::from_slice::<Value>(&source).ok())
        .unwrap_or(Value::Null);
    Preferences {
        monitor: value["monitor"].as_str().unwrap_or_default().into(),
        microphone: value["microphone"].as_str().unwrap_or_default().into(),
        output: value["output"].as_str().unwrap_or_default().into(),
        camera: value["camera"].as_str().unwrap_or_default().into(),
    }
}

fn save_preferences(path: &Path, preferences: &Preferences) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("json.tmp");
    std::fs::write(
        &temporary,
        serde_json::to_vec_pretty(&json!({
            "monitor": preferences.monitor,
            "microphone": preferences.microphone,
            "output": preferences.output,
            "camera": preferences.camera,
        }))?,
    )?;
    std::fs::rename(temporary, path)
}

fn with_defaults(mut devices: Vec<Device>, saved: &str, label: &str) -> (Vec<Device>, i32) {
    devices.sort_by(|a, b| a.label.cmp(&b.label));
    devices.insert(
        0,
        Device {
            id: String::new(),
            label: label.into(),
        },
    );
    select_device(devices, saved)
}

fn monitor_choices(mut devices: Vec<Device>, saved: &str, default: &str) -> (Vec<Device>, i32) {
    use screenshare::capture_sources::ALL_MONITORS;
    if !cfg!(target_os = "linux") {
        return with_defaults(devices, saved, "Both (all monitors)");
    }
    devices.sort_by(|a, b| a.label.cmp(&b.label));
    if devices.iter().any(|d| d.id.starts_with("monitor:")) {
        devices.push(Device { id: ALL_MONITORS.into(), label: "All monitors".into() });
    } else {
        devices.insert(0, Device { id: String::new(), label: "No active monitor".into() });
    }
    select_device(devices, if saved.is_empty() { default } else { saved })
}

fn select_device(mut devices: Vec<Device>, saved: &str) -> (Vec<Device>, i32) {
    let index = if let Some(index) = devices.iter().position(|device| device.id == saved) {
        index
    } else {
        // Keep a disconnected choice so reconnecting does not erase the preference.
        devices.push(Device {
            id: saved.into(),
            label: format!("{saved} (unavailable)"),
        });
        devices.len() - 1
    };
    (devices, index as i32)
}

fn model(devices: &[Device]) -> ModelRc<SharedString> {
    Rc::new(VecModel::from(
        devices
            .iter()
            .map(|d| SharedString::from(&d.label))
            .collect::<Vec<_>>(),
    ))
    .into()
}

#[cfg(target_os = "linux")]
fn outputs(value: &Value) -> Vec<Device> {
    value.as_array().into_iter().flatten().filter_map(|sink| {
        let id = sink["name"].as_str().filter(|s| !s.is_empty())?;
        let label = sink["description"].as_str().filter(|s| !s.is_empty()).unwrap_or(id);
        Some(Device { id: id.into(), label: label.into() })
    }).collect()
}

fn refresh(app: &AppWindow, state: Arc<Mutex<State>>) {
    if app.get_devices_loading() {
        return;
    }
    app.set_devices_loading(true);
    let weak = app.as_weak();
    std::thread::spawn(move || {
        let cameras = discover_cameras();
        let sources = screenshare::capture_sources::monitors();
        let default_monitor = screenshare::capture_sources::default_monitor(&sources)
            .map(|s| s.id.clone()).unwrap_or_default();
        let mut monitors = sources
            .into_iter()
            .map(|s| Device {
                id: s.id,
                label: s.name,
            })
            .collect::<Vec<_>>();
        monitors.extend(
            screenshare::capture_sources::windows()
                .into_iter()
                .map(|(id, label)| Device { id, label }),
        );
        let microphones = screenshare::audio_devices::inputs()
            .into_iter()
            .map(|device| Device {
                id: device.id,
                label: device.name,
            })
            .collect::<Vec<_>>();
        let mut default_label = String::from("System default microphone");
        #[cfg(target_os = "linux")]
        if let Ok(id) = screenshare::audio_devices::default_source() {
            if let Some(device) = microphones.iter().find(|d| d.id == id) {
                default_label.push_str(" · ");
                default_label.push_str(&device.label);
            }
        }
        #[cfg(target_os = "linux")]
        let (sinks, output_label) = {
            let sinks = command_json("pactl", &["-f", "json", "list", "sinks"])
                .map(|v| outputs(&v)).unwrap_or_default();
            let default = command("pactl", &["get-default-sink"]).unwrap_or_default();
            let label = sinks.iter().find(|d| d.id == default.trim())
                .map(|d| format!("System default · {}", d.label))
                .unwrap_or_else(|| "System default".into());
            (sinks, label)
        };
        let monitor_count = monitors.len();
        let microphone_count = microphones.len();
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut state = state.lock().unwrap();
            #[cfg(target_os = "linux")]
            {
                let (outputs, index) = with_defaults(sinks, &state.preferences.output, &output_label);
                app.set_audio_outputs(model(&outputs));
                app.set_output_index(index);
                state.outputs = outputs;
            }
            let (cameras, camera_index) =
                with_defaults(cameras, &state.preferences.camera, "System default camera");
            app.set_cameras(model(&cameras));
            app.set_camera_ids(ModelRc::new(VecModel::from(
                cameras
                    .iter()
                    .map(|d| SharedString::from(d.id.as_str()))
                    .collect::<Vec<_>>(),
            )));
            app.set_camera_index(camera_index);
            state.cameras = cameras;
            // Older preferences stored the connector name without the monitor: prefix.
            // Match it against currently connected outputs before marking it unavailable.
            if !state.preferences.monitor.is_empty()
                && !state.preferences.monitor.starts_with("monitor:")
            {
                let prefixed = format!("monitor:{}", state.preferences.monitor);
                if monitors.iter().any(|device| device.id == prefixed) {
                    state.preferences.monitor = prefixed;
                }
            }
            let (monitors, monitor_index) =
                monitor_choices(monitors, &state.preferences.monitor, &default_monitor);
            let (microphones, microphone_index) = with_defaults(
                microphones,
                &state.preferences.microphone,
                &default_label,
            );
            app.set_monitors(model(&monitors));
            app.set_microphones(model(&microphones));
            app.set_monitor_ids(ModelRc::new(VecModel::from(
                monitors
                    .iter()
                    .map(|device| SharedString::from(device.id.as_str()))
                    .collect::<Vec<_>>(),
            )));
            app.set_microphone_ids(ModelRc::new(VecModel::from(
                microphones
                    .iter()
                    .map(|device| SharedString::from(device.id.as_str()))
                    .collect::<Vec<_>>(),
            )));
            app.set_monitor_index(monitor_index);
            app.set_microphone_index(microphone_index);
            app.set_microphone_preferred_id(state.preferences.microphone.clone().into());
            state.monitors = monitors;
            state.microphones = microphones;
            app.set_devices_loading(false);
            let message = if cfg!(target_os = "linux") && std::env::var_os("WAYLAND_DISPLAY").is_some() {
                if monitor_count == 0 { "No active monitors found. Refresh sources after connecting a display." } else { "Choose a monitor or All monitors; sharing starts directly." }
            } else { match (monitor_count, microphone_count) {
                (0, 0) => "No devices found. Check your desktop and audio services, then refresh.",
                (0, _) => "No monitors found. Refresh after connecting a display.",
                (_, 0) => "No microphones found. Connect one and check system audio permissions.",
                _ => "",
            }};
            app.set_device_status(message.into());
        });
    });
}

pub fn setup(app: &AppWindow) {
    let path = config_dir().join("screenshare/devices.json");
    let state = Arc::new(Mutex::new(State {
        monitors: vec![],
        microphones: vec![],
        outputs: vec![],
        cameras: vec![],
        preferences: load_preferences(&path),
    }));
    #[cfg(target_os = "linux")]
    {
        use screenshare::audio_playback;
        app.set_output_supported(true);
        audio_playback::set_output(state.lock().unwrap().preferences.output.clone());
        let state = state.clone();
        let path = path.clone();
        let weak = app.as_weak();
        app.on_output_selected(move |index| {
            let Some(app) = weak.upgrade() else { return };
            let mut state = state.lock().unwrap();
            let Some(device) = state.outputs.get(index as usize) else { return };
            let id = device.id.clone();
            if app.get_microphone_check_active() {
                app.invoke_microphone_check_toggled();
            }
            state.preferences.output = id.clone();
            audio_playback::set_output(id);
            app.set_device_status(if save_preferences(&path, &state.preferences).is_ok() {
                "Call output saved."
            } else {
                "Output changed for this session only."
            }.into());
        });
        let weak = app.as_weak();
        app.on_output_test(move || {
            let Some(app) = weak.upgrade() else { return };
            if app.get_output_testing() { return; }
            let gain = app.get_audio_output_volume() / 100.0;
            if gain <= 0.0 {
                app.set_device_status("Raise Output volume in Audio to hear the test.".into());
                return;
            }
            let device = audio_playback::output();
            app.set_output_testing(true);
            let weak = app.as_weak();
            std::thread::spawn(move || {
                let ok = tokio::runtime::Builder::new_current_thread().enable_all().build()
                    .is_ok_and(|rt| rt.block_on(audio_playback::test_output(&device, gain)));
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    app.set_output_testing(false);
                    if device == audio_playback::output() {
                        app.set_device_status(if ok { "Test sound played." } else {
                            "Output unavailable. Refresh devices or choose another output."
                        }.into());
                    }
                });
            });
        });
    }
    for microphone in [false, true] {
        let state = state.clone();
        let path = path.clone();
        let weak = app.as_weak();
        let callback = move |index: i32| {
            let Some(app) = weak.upgrade() else { return };
            let mut state = state.lock().unwrap();
            let devices = if microphone {
                &state.microphones
            } else {
                &state.monitors
            };
            let Some(device) = usize::try_from(index).ok().and_then(|i| devices.get(i)) else {
                return;
            };
            let id = device.id.clone();
            if microphone {
                if app.get_microphone_check_active() {
                    app.invoke_microphone_check_toggled();
                }
                state.preferences.microphone = id.clone();
                app.set_microphone_preferred_id(id.into());
            } else {
                state.preferences.monitor = id;
            }
            match save_preferences(&path, &state.preferences) {
                Ok(()) => app.set_device_status("Default device saved.".into()),
                Err(_) => app.set_device_status("Could not save the device preference.".into()),
            }
            if microphone && app.get_call_active(){app.invoke_audio_settings_changed();}
        };
        if microphone {
            app.on_microphone_selected(callback);
        } else {
            app.on_monitor_selected(callback);
        }
    }
    let weak = app.as_weak();
    let refresh_state = state.clone();
    let camera_state = state.clone();
    let camera_path = path.clone();
    let camera_app = app.as_weak();
    app.on_camera_selected(move |index| {
        let Some(app) = camera_app.upgrade() else {
            return;
        };
        let mut state = camera_state.lock().unwrap();
        let Some(device) = usize::try_from(index)
            .ok()
            .and_then(|i| state.cameras.get(i))
        else {
            return;
        };
        state.preferences.camera = device.id.clone();
        app.set_device_status(
            match save_preferences(&camera_path, &state.preferences) {
                Ok(()) => "Default camera saved.",
                Err(_) => "Could not save the camera preference.",
            }
            .into(),
        );
    });
    app.on_refresh_devices(move || {
        if let Some(app) = weak.upgrade() {
            refresh(&app, refresh_state.clone());
        }
    });
    refresh(app, state);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn empty_preference_selects_one_monitor_and_explicit_choices_survive_refresh() {
        for (saved, expected) in [
            ("", "monitor:DP-2"),
            ("monitor:DP-1", "monitor:DP-1"),
            ("all-monitors", "all-monitors"),
            ("monitor:missing", "monitor:missing"),
            ("window:1", "window:1"),
        ] {
            let devices = ["window:1", "monitor:DP-1", "monitor:DP-2"]
                .into_iter().map(|id| Device { id: id.into(), label: id.into() }).collect();
            let (choices, index) = monitor_choices(devices, saved, "monitor:DP-2");
            assert_eq!(choices[index as usize].id, expected);
        }
    }

    #[test]
    fn monitor_parsers_only_list_active_outputs() {
        let value = json!({"DP-1": {"model": "Display", "current_mode": 0, "modes": [{"width": 1920, "height": 1080}]}, "HDMI-A-1": {"current_mode": null}});
        let parsed = niri_monitors(&value);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].id, "DP-1");
        assert!(parsed[0].label.contains("1920 × 1080"));
        let parsed = xrandr_monitors(
            "DP-1 connected primary 1920x1080+0+0\nHDMI-1 disconnected\nDP-2 connected\n",
        );
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].id, "DP-1");
    }

    #[test]
    fn preferences_round_trip_and_preserve_disconnected_devices() {
        let path = std::env::temp_dir().join(format!("flint-devices-{}.json", std::process::id()));
        let saved = Preferences {
            monitor: "DP-1".into(),
            microphone: "usb-mic".into(),
            output: "bluez_output.headphones".into(),
            camera: "/dev/video2".into(),
        };
        save_preferences(&path, &saved).unwrap();
        let loaded = load_preferences(&path);
        assert_eq!(loaded.monitor, "DP-1");
        assert_eq!(loaded.microphone, "usb-mic");
        assert_eq!(loaded.output, saved.output);
        assert_eq!(loaded.camera, "/dev/video2");
        let (devices, index) = with_defaults(vec![], &loaded.monitor, "System default monitor");
        assert_eq!(devices[index as usize].id, loaded.monitor);
        assert!(devices[index as usize].label.contains("unavailable"));
        std::fs::remove_file(path).unwrap();
    }
}
