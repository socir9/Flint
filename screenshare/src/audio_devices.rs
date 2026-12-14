//! Use the same input identities as the capture backend. Linux captures PCM via
//! FFmpeg/Pulse, whose source names need not match WebRTC device GUIDs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputDevice {
    pub id: String,
    pub name: String,
}
#[cfg(target_os = "linux")]
pub fn inputs() -> Vec<InputDevice> {
    pulse_inputs().unwrap_or_default()
}

#[cfg(target_os = "linux")]
fn pulse_inputs() -> Result<Vec<InputDevice>, String> {
    let output = crate::process::command("pactl")
        .args(["-f", "json", "list", "sources"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .ok_or("Could not list microphones. Check the PulseAudio or PipeWire service.")?;
    let sources =
        serde_json::from_slice(&output.stdout).map_err(|_| "Could not read microphone devices.")?;
    Ok(parse_sources(&sources))
}

#[cfg(any(target_os = "linux", test))]
fn parse_sources(value: &serde_json::Value) -> Vec<InputDevice> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|source| {
            let id = source["name"].as_str()?;
            // pactl versions differ: PipeWire can report monitor_source instead
            // of monitor_of_sink, with an empty string on actual inputs.
            let monitor = |v: &serde_json::Value| {
                v.as_str().is_some_and(|s| !matches!(s, "" | "n/a"))
                    || v.as_u64().is_some_and(|n| n != u32::MAX as u64)
            };
            if id.is_empty()
                || id.ends_with(".monitor")
                || monitor(&source["monitor_source"])
                || monitor(&source["monitor_of_sink"])
                || source["properties"]["device.class"] == "monitor"
                || source["properties"]["media.class"] == "Audio/Sink"
            {
                return None;
            }
            let name = source["description"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(id);
            Some(InputDevice {
                id: id.into(),
                name: name.into(),
            })
        })
        .collect()
}

#[cfg(not(target_os = "linux"))]
pub fn inputs() -> Vec<InputDevice> {
    let Ok(audio) = livekit::PlatformAudio::new() else {
        return vec![];
    };
    audio
        .recording_devices()
        .map(|d| InputDevice {
            id: d.id.as_str().into(),
            name: d.name,
        })
        .filter(|d| !d.id.is_empty())
        .collect()
}
/// Keep a disconnected preference; restoration occurs when its GUID reappears.
pub fn selection<'a>(
    wanted: &str,
    available: &'a [InputDevice],
) -> Option<(&'a InputDevice, bool)> {
    available
        .iter()
        .find(|d| d.id == wanted)
        .map(|d| (d, false))
        .or_else(|| available.first().map(|d| (d, !wanted.is_empty())))
}
/// Resolve the UI's "system default" through the OS, never the first device
/// returned by the SDK (which can be a low-bandwidth headset input).
pub fn requested_input(wanted: &str, available: &[InputDevice]) -> Result<String, String> {
    if !wanted.is_empty() {
        return Ok(wanted.into());
    }
    #[cfg(windows)]
    let id = {
        use windows::Win32::{Media::Audio::*, System::Com::*};
        unsafe {
            let initialized = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            struct Apartment(bool);
            impl Drop for Apartment {
                fn drop(&mut self) {
                    if self.0 {
                        unsafe {
                            CoUninitialize();
                        }
                    }
                }
            }
            let _apartment = Apartment(initialized);
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|_| "Could not inspect the default microphone.")?;
            let device = enumerator
                .GetDefaultAudioEndpoint(eCapture, eMultimedia)
                .map_err(|_| "No default microphone is available.")?;
            let id = device
                .GetId()
                .map_err(|_| "Could not read the default microphone identity.")?;
            let result = id.to_string().map_err(|_| "Invalid microphone identity.");
            CoTaskMemFree(Some(id.as_ptr().cast()));
            result?
        }
    };
    #[cfg(target_os = "linux")]
    let id = default_source()?;
    available
        .iter()
        .find(|input| {
            if cfg!(windows) {
                input.id.eq_ignore_ascii_case(&id)
            } else {
                input.id == id
            }
        })
        .map(|input| input.id.clone())
        .ok_or_else(|| {
            "Default microphone is not available to the call. Select a microphone explicitly."
                .into()
        })
}
#[cfg(target_os = "linux")]
pub fn default_source() -> Result<String, String> {
    let result = crate::process::command("pactl")
        .arg("get-default-source")
        .output()
        .map_err(|_| "Could not inspect the default microphone.")?;
    if !result.status.success() {
        return Err("No default microphone is available.".into());
    }
    let id = String::from_utf8(result.stdout)
        .map_err(|_| "Invalid default microphone identity.")?
        .trim()
        .to_owned();
    if id.is_empty() || id.ends_with(".monitor") {
        return Err("Choose a microphone as the system input in sound settings.".into());
    }
    Ok(id)
}

/// Prefer the exact requested source, then the current system default. A
/// disconnected headset must not leave the call with a dead microphone.
#[cfg(any(target_os = "linux", test))]
fn preferred<'a>(
    wanted: &str,
    default: &str,
    available: &'a [InputDevice],
) -> Option<(&'a InputDevice, bool)> {
    let wanted = if wanted.is_empty() { default } else { wanted };
    available
        .iter()
        .find(|device| device.id == wanted)
        .map(|device| (device, false))
        .or_else(|| {
            available
                .iter()
                .find(|device| device.id == default)
                .map(|device| (device, true))
        })
}

#[cfg(target_os = "linux")]
pub fn pulse_input(wanted: &str) -> Result<InputDevice, String> {
    let devices = pulse_inputs()?;
    let id = requested_input(wanted, &devices)?;
    devices
        .into_iter()
        .find(|d| d.id == id)
        .ok_or_else(|| "Selected microphone unavailable. Refresh devices.".into())
}

/// Resolve a microphone for a live call. The second value reports that the
/// requested source disappeared and the system default is being used instead.
#[cfg(target_os = "linux")]
pub fn pulse_input_or_default(wanted: &str) -> Result<(InputDevice, bool), String> {
    let devices = pulse_inputs()?;
    let default = default_source().unwrap_or_default();
    let wanted = if wanted.is_empty() {
        if default.is_empty() {
            return Err("No default microphone is available.".into());
        }
        default.clone()
    } else {
        wanted.to_owned()
    };
    preferred(&wanted, &default, &devices)
        .map(|(device, fallback)| (device.clone(), fallback))
        .ok_or_else(|| "Selected microphone unavailable. Refresh devices.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pulse_sources_exclude_sink_monitors_even_when_labels_match() {
        let sources = serde_json::json!([
            {"name":"output.monitor", "description":"Built-in Audio"},
            {"name":"other", "monitor_source":"speaker"},
            {"name":"another", "properties":{"device.class":"monitor"}},
            {"name":"custom", "monitor_of_sink":0},
            {"name":"usb", "monitor_of_sink":"n/a"},
            {"name":"pci", "description":"Built-in Audio", "monitor_source":"", "properties":{"media.class":"Audio/Source"}},
            {"name":"usb2", "description":"Built-in Audio", "monitor_of_sink":4294967295u64}
        ]);
        let devices = parse_sources(&sources);
        assert_eq!(
            devices.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(),
            ["usb", "pci", "usb2"]
        );
        assert_eq!(devices[1].name, "Built-in Audio");
        assert_eq!(requested_input("usb2", &devices).unwrap(), "usb2");
    }

    #[test]
    fn missing_requested_microphone_falls_back_to_the_system_default() {
        let devices = [
            InputDevice { id: "usb".into(), name: "USB".into() },
            InputDevice { id: "internal".into(), name: "Built-in".into() },
        ];
        assert_eq!(preferred("usb", "internal", &devices).unwrap().0.id, "usb");
        assert_eq!(preferred("usb", "internal", &devices).unwrap().1, false);
        // Unplugged headset: keep the saved preference out of the call, but
        // capture from the current default instead of going silent.
        let (device, fallback) = preferred("headset", "internal", &devices).unwrap();
        assert_eq!(device.id, "internal");
        assert!(fallback);
        // Empty preference already means the default, so it is not a fallback.
        let (device, fallback) = preferred("", "internal", &devices).unwrap();
        assert_eq!(device.id, "internal");
        assert!(!fallback);
        assert!(preferred("headset", "missing", &devices).is_none());
    }

    #[test]
    fn hotplug_preserves_requested_identity() {
        let a = InputDevice {
            id: "a".into(),
            name: "same name".into(),
        };
        let b = InputDevice {
            id: "b".into(),
            name: "same name".into(),
        };
        assert_eq!(
            selection("b", &[a.clone(), b.clone()]).unwrap(),
            (&b, false)
        );
        assert_eq!(selection("b", &[a.clone()]).unwrap(), (&a, true));
        assert!(selection("b", &[]).is_none());
        assert_eq!(selection("b", &[b.clone()]).unwrap(), (&b, false));
    }
}
