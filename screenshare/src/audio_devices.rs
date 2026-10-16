//! Enumerate through the same ADM as the call; never infer SDK GUIDs from FFmpeg.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputDevice {
    pub id: String,
    pub name: String,
}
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
    let id = {
        let result = crate::process::command("pactl")
            .arg("get-default-source")
            .output()
            .map_err(|_| "Could not inspect the default microphone.")?;
        if !result.status.success() {
            return Err("No default microphone is available.".into());
        }
        String::from_utf8(result.stdout)
            .map_err(|_| "Invalid default microphone identity.")?
            .trim()
            .to_owned()
    };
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
#[cfg(test)]
mod tests {
    use super::*;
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
