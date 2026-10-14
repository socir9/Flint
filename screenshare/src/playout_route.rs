//! Route client playback to the system's normal output, not an unrelated VoIP cable.
#[cfg(windows)]
pub fn default_output() -> Result<String, String> {
    use windows::Win32::{Media::Audio::*, System::Com::*};
    unsafe {
        let initialized = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        struct Apartment(bool);
        impl Drop for Apartment { fn drop(&mut self) { if self.0 { unsafe { CoUninitialize(); } } } }
        let _apartment = Apartment(initialized);
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            .map_err(|_| "Could not inspect the default playback device.")?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)
            .map_err(|_| "No default playback device is available.")?;
        let id = device.GetId().map_err(|_| "Could not read the playback device identity.")?;
        let output = id.to_string().map_err(|_| "Invalid playback device identity.");
        CoTaskMemFree(Some(id.as_ptr().cast()));
        output.map_err(str::to_owned)
    }
}

pub fn select(audio: &livekit::PlatformAudio) -> Result<(), String> {
    apply(audio, false)
}

pub fn refresh(audio: &livekit::PlatformAudio) -> Result<(), String> {
    apply(audio, true)
}

fn apply(audio: &livekit::PlatformAudio, active: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        let id = default_output()?;
        let device = audio.playout_devices().find(|device| device.id.as_str() == id)
            .ok_or("Default system playback device is not available to the call.")?;
        let result = if active { audio.switch_playout_device(&device.id) } else { audio.set_playout_device(&device.id) };
        result.map_err(|_| "Could not select the system playback device.")?;
    }
    #[cfg(not(windows))]
    let _ = (audio,active);
    Ok(())
}
