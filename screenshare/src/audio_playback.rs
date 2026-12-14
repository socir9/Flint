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

/// The desktop has one selected output for all incoming voice and share tracks.
/// Existing players subscribe so a settings change also interrupts a blocked write.
/// The resolved sink is kept separately: "System default" must follow a new
/// default sink (for example headphones plugged in during a call).
#[derive(Clone, PartialEq)]
struct Route {
    requested: String,
    resolved: String,
}

static OUTPUT: std::sync::LazyLock<tokio::sync::watch::Sender<Route>> =
    std::sync::LazyLock::new(|| {
        tokio::sync::watch::channel(Route {
            requested: String::new(),
            resolved: String::new(),
        })
        .0
    });

fn resolved(requested: &str, default: &str) -> String {
    if requested.is_empty() {
        default.to_owned()
    } else {
        requested.to_owned()
    }
}

#[cfg(target_os = "linux")]
fn default_sink() -> String {
    crate::process::command("pactl")
        .arg("get-default-sink")
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|name| name.trim().to_owned())
        .unwrap_or_default()
}

#[cfg(not(target_os = "linux"))]
fn default_sink() -> String {
    String::new()
}

pub fn set_output(id: String) {
    let resolved = resolved(&id, &default_sink());
    OUTPUT.send_if_modified(|old| {
        if old.requested == id && old.resolved == resolved {
            return false;
        }
        old.requested = id;
        old.resolved = resolved;
        true
    });
}

/// Re-resolve "System default" after a hotplug. An explicitly selected device
/// keeps its identity until the user chooses another one.
pub fn refresh_output() {
    if !OUTPUT.borrow().requested.is_empty() {
        return;
    }
    let resolved = default_sink();
    OUTPUT.send_if_modified(|old| {
        if old.resolved == resolved {
            return false;
        }
        old.resolved = resolved;
        true
    });
}

pub fn output() -> String {
    OUTPUT.borrow().requested.clone()
}

#[cfg(target_os = "linux")]
fn player_command(device: &str) -> tokio::process::Command {
    use std::process::Stdio;
    let mut command = tokio::process::Command::from(crate::process::command("pacat"));
    let sink = if device.is_empty() {
        "@DEFAULT_SINK@"
    } else {
        device
    };
    command
        .args([
            "--playback",
            "--raw",
            "--rate=48000",
            "--channels=2",
            "--format=s16le",
            "--latency-msec=60",
            "--process-time-msec=10",
            "--client-name=Flint",
            "--stream-name=Flint call",
            "--device",
            sink,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    command
}

#[cfg(not(target_os = "linux"))]
fn player_command(_: &str) -> tokio::process::Command {
    ffplay_command()
}

pub fn command() -> tokio::process::Command {
    player_command(&OUTPUT.borrow().resolved)
}

pub struct Player {
    route: tokio::sync::watch::Receiver<Route>,
    child: Option<tokio::process::Child>,
    retry: Option<std::time::Instant>,
    /// The requested sink failed. Fall back to the system default instead of
    /// retrying a disconnected headset forever.
    fallback: bool,
}

impl Player {
    pub fn new() -> Self {
        Self {
            route: OUTPUT.subscribe(),
            child: None,
            retry: None,
            fallback: false,
        }
    }

    pub async fn write(&mut self, pcm: &[u8]) -> std::io::Result<()> {
        use tokio::io::AsyncWriteExt;
        if self.route.has_changed().unwrap_or(false) {
            self.child.take();
            self.retry = None;
            self.fallback = false;
        }
        if self.retry.is_some_and(|at| std::time::Instant::now() < at) {
            return Err(std::io::ErrorKind::NotConnected.into());
        }
        if self.child.is_none() {
            let resolved = self.route.borrow_and_update().resolved.clone();
            let device = if self.fallback { String::new() } else { resolved };
            self.retry = Some(std::time::Instant::now() + std::time::Duration::from_secs(2));
            self.child = Some(player_command(&device).spawn()?);
            self.retry = None;
        }
        let input = self.child.as_mut().unwrap().stdin.as_mut().unwrap();
        let result = tokio::select! {
            biased;
            _ = self.route.changed() => {
                self.child.take();
                self.fallback = false;
                return Ok(());
            }
            result = tokio::time::timeout(std::time::Duration::from_secs(2), input.write_all(pcm)) =>
                result.unwrap_or_else(|_| Err(std::io::ErrorKind::TimedOut.into())),
        };
        if result.is_err() {
            self.child.take();
            self.retry = Some(std::time::Instant::now() + std::time::Duration::from_secs(2));
            self.fallback = true;
        }
        result
    }
}

#[cfg(target_os = "linux")]
pub async fn test_output(device: &str, gain: f32) -> bool {
    use tokio::io::AsyncWriteExt;
    let play = async {
        let mut player = player_command(device).spawn()?;
        let mut input = player.stdin.take().unwrap();
        let mut pcm = Vec::with_capacity(48000 * 2);
        for i in 0..24000 {
            let seconds = i as f32 / 48000.0;
            let envelope = (seconds * 80.0).min(1.0) * (1.0 - seconds * 2.0).powi(2);
            let tone = (std::f32::consts::TAU * 523.25 * seconds).sin();
            let sample = (tone * envelope * gain.clamp(0.0, 1.0) * 5000.0) as i16;
            pcm.extend_from_slice(&sample.to_le_bytes());
            pcm.extend_from_slice(&sample.to_le_bytes());
        }
        input.write_all(&pcm).await?;
        drop(input);
        player.wait().await
    };
    matches!(tokio::time::timeout(std::time::Duration::from_secs(4), play).await, Ok(Ok(status)) if status.success())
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
    #[cfg(target_os = "linux")]
    #[tokio::test]
    #[ignore = "Requires two private PulseAudio null sinks"]
    async fn switch_live_call_between_owned_outputs() {
        let server = std::env::var("PULSE_SERVER").unwrap();
        assert!(server.starts_with("unix:/tmp/flint-owned-audio-") && !server.contains(".."));
        let pactl = |args: &[&str]| {
            let out = crate::process::command("pactl")
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success());
            String::from_utf8(out.stdout).unwrap()
        };
        let sinks = pactl(&["list", "short", "sinks"]);
        assert_eq!(sinks.lines().count(), 2);
        let mut player = Player::new();
        for (requested, name) in [("", "flint_a"), ("flint_b", "flint_b"), ("", "flint_a")] {
            let expected = sinks
                .lines()
                .find(|line| line.split_whitespace().nth(1) == Some(name))
                .unwrap()
                .split_whitespace()
                .next()
                .unwrap();
            set_output(requested.into());
            for _ in 0..24 {
                player.write(&[12; 1920]).await.unwrap();
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            let streams = pactl(&["list", "short", "sink-inputs"]);
            assert_eq!(streams.lines().count(), 1);
            assert_eq!(streams.split_whitespace().nth(1), Some(expected));
        }
        drop(player);
        assert!(test_output("flint_b", 0.5).await);
        assert!(!test_output("missing", 0.5).await);
    }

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
    fn system_default_follows_a_new_sink_while_an_explicit_device_wins() {
        assert_eq!(resolved("", "speakers"), "speakers");
        // A hotplug changes the default sink; the empty preference follows it.
        assert_eq!(resolved("", "headphones"), "headphones");
        assert_eq!(resolved("usb-dac", "headphones"), "usb-dac");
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
