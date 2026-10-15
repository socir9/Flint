//! Separate playback streams let the voice and screen-audio sliders control
//! decoded PCM independently, before PipeWire mixes them at the system output.
pub fn scale_pcm(samples: &[i16], gain: f32, output: &mut Vec<u8>) {
    let gain = if gain.is_finite() { gain.clamp(0.0, 1.0) } else { 0.0 };
    output.clear();
    output.reserve(samples.len() * 2);
    for sample in samples {
        let scaled = ((*sample as f32) * gain).round() as i16;
        output.extend_from_slice(&scaled.to_le_bytes());
    }
}

#[cfg(target_os = "linux")]
pub fn start() -> Result<tokio::process::Child, String> {
    use std::process::Stdio;
    let mut command = tokio::process::Command::from(crate::process::command("pw-cat"));
    command.args(["--playback", "--raw", "--rate", "48000", "--channels", "1", "--format", "s16", "-"])
        .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
    command.kill_on_drop(true);
    command.spawn().map_err(|_| "Could not start PipeWire call playback (pw-cat).".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gain_is_continuous_and_clamped() {
        let mut output = Vec::new();
        scale_pcm(&[1000, -1000], 0.5, &mut output);
        assert_eq!(output, [500i16.to_le_bytes(), (-500i16).to_le_bytes()].concat());
        scale_pcm(&[1000, -1000], 0.0, &mut output);
        assert_eq!(output, [0u8; 4]);
        scale_pcm(&[1000], 2.0, &mut output);
        assert_eq!(output, 1000i16.to_le_bytes());
    }
}
