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
