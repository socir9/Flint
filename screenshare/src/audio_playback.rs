//! Apply gain to decoded stereo PCM before the platform output mixes tracks.
pub const CHANNELS: i32 = 2;
pub fn scale_pcm(samples: &[i16], gain: f32, output: &mut Vec<u8>) {
    let gain = if gain.is_finite() {
        gain.clamp(0.0, 1.0)
    } else {
        0.0
    };
    output.clear();
    output.reserve(samples.len() * 2);
    for sample in samples {
        let scaled = ((*sample as f32) * gain).round() as i16;
        output.extend_from_slice(&scaled.to_le_bytes());
    }
}

pub fn command() -> tokio::process::Command {
    #[cfg(target_os = "linux")]
    use std::process::Stdio;
    #[cfg(target_os = "linux")]
    let mut command = tokio::process::Command::from(crate::process::command("pw-cat"));
    #[cfg(target_os = "linux")]
    command.args([
        "--playback",
        "--raw",
        "--rate",
        "48000",
        "--channels",
        "2",
        "--format",
        "s16",
        "-",
    ]);
    #[cfg(not(target_os = "linux"))]
    return ffplay_command();
    #[cfg(target_os = "linux")]
    {
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command.kill_on_drop(true);
        command
    }
}

#[cfg(any(not(target_os = "linux"), test))]
fn ffplay_command() -> tokio::process::Command {
    use std::process::Stdio;
    let mut command = tokio::process::Command::from(crate::process::command("ffplay"));
    command.args([
        "-v",
        "error",
        "-nostats",
        "-nodisp",
        "-autoexit",
        "-probesize",
        "32",
        "-analyzeduration",
        "0",
        "-f",
        "s16le",
        "-sample_rate",
        "48000",
        "-ch_layout",
        "stereo",
        "-i",
        "pipe:0",
    ]);
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command.kill_on_drop(true);
    command
}

pub fn start() -> Result<tokio::process::Child, String> {
    command().spawn().map_err(|_| {
        "Could not start call playback. Check the audio service and installed media tools.".into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    #[ignore = "Requires FFplay and SDL dummy output; generated stereo PCM only"]
    async fn windows_player_command_accepts_stereo_without_host_audio() {
        use tokio::io::AsyncWriteExt;
        assert_eq!(std::env::var("SDL_AUDIODRIVER").as_deref(), Ok("dummy"));
        let samples: Vec<_> = (0..4800)
            .flat_map(|i| {
                [
                    if i % 48 < 24 { 1000 } else { -1000 },
                    if i % 80 < 40 { 500 } else { -500 },
                ]
            })
            .collect();
        let mut pcm = Vec::new();
        scale_pcm(&samples, 0.25, &mut pcm);
        let mut command = ffplay_command();
        command.stderr(std::process::Stdio::piped());
        let mut child = command.spawn().unwrap();
        child.stdin.take().unwrap().write_all(&pcm).await.unwrap();
        let output =
            tokio::time::timeout(std::time::Duration::from_secs(5), child.wait_with_output())
                .await
                .unwrap()
                .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    #[test]
    fn gain_is_continuous_and_clamped() {
        let mut output = Vec::new();
        scale_pcm(&[1000, -1000], 0.5, &mut output);
        assert_eq!(
            output,
            [500i16.to_le_bytes(), (-500i16).to_le_bytes()].concat()
        );
        scale_pcm(&[1000, -1000], 0.0, &mut output);
        assert_eq!(output, [0u8; 4]);
        scale_pcm(&[1000], 2.0, &mut output);
        assert_eq!(output, 1000i16.to_le_bytes());
    }

    #[test]
    fn stereo_channels_remain_distinct_at_every_volume() {
        let stereo = [12000, -4000, -8000, 2000];
        for gain in [0.0, 0.25, 0.5, 1.0] {
            let mut bytes = Vec::new();
            scale_pcm(&stereo, gain, &mut bytes);
            let actual: Vec<_> = bytes
                .chunks_exact(2)
                .map(|b| i16::from_le_bytes([b[0], b[1]]))
                .collect();
            let expected: Vec<_> = stereo.iter().map(|s| (*s as f32 * gain) as i16).collect();
            assert_eq!(actual, expected);
        }
    }
}
