use crate::AppWindow;
use slint::Model;

pub const RESOLUTIONS: [&str; 5] = ["source", "1280x720", "1920x1080", "2560x1440", "3840x2160"];
pub const FRAMERATES: [u64; 4] = [24, 30, 60, 120];
pub const BITRATES: [u64; 8] = [
    0, 2_000_000, 4_000_000, 6_000_000, 8_000_000, 12_000_000, 20_000_000, 40_000_000,
];
pub const CODECS: [&str; 4] = ["h264", "hevc", "vp9", "av1"];
pub const AUDIO_BITRATES: [u64; 6] = [64_000, 96_000, 128_000, 192_000, 256_000, 320_000];
pub const CAMERA_QUALITIES: [&str; 5] =
    ["640x360", "854x480", "1280x720", "1920x1080", "3840x2160"];

#[derive(Clone, Debug, PartialEq)]
pub struct AudioSettings {
    pub microphone: String,
    pub bitrate_bps: u64,
    pub input_volume: f32,
    pub output_volume: f32,
    pub processing: screenshare::audio_processing::Settings,
}
impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            microphone: String::new(),
            bitrate_bps: 128_000,
            input_volume: 100.0,
            output_volume: 100.0,
            processing: Default::default(),
        }
    }
}
impl AudioSettings {
    pub fn from_app(app: &AppWindow) -> Self {
        Self {
            microphone: app.get_microphone_preferred_id().to_string(),
            bitrate_bps: AUDIO_BITRATES[app.get_audio_bitrate_index().clamp(0, 5) as usize],
            input_volume: app.get_audio_input_volume().clamp(0.0, 100.0),
            output_volume: app.get_audio_output_volume().clamp(0.0, 100.0),
            processing: screenshare::audio_processing::Settings {
                echo_cancellation: app.get_audio_echo_cancellation(),
                noise_suppression: app.get_audio_noise_suppression(),
                auto_gain_control: app.get_audio_auto_gain(),
                auto_gain_strength: app.get_audio_auto_gain_strength(),
                high_pass_filter: app.get_audio_high_pass(),
                gate_enabled: app.get_audio_gate_enabled(),
                gate_threshold_db: -80.0 + app.get_audio_gate_threshold() * 0.6,
                gate_strength: app.get_audio_gate_strength(),
            }
            .normalized(),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CameraSettings {
    pub device: String,
    pub resolution: String,
}
impl CameraSettings {
    pub fn from_app(app: &AppWindow) -> Self {
        Self {
            device: app
                .get_camera_ids()
                .row_data(app.get_camera_index().max(0) as usize)
                .unwrap_or_default()
                .to_string(),
            resolution: CAMERA_QUALITIES[app.get_camera_quality_index().clamp(0, 4) as usize]
                .into(),
        }
    }
}

/// Snapshot at the moment sharing starts. Empty device IDs mean system default;
/// source resolution and zero bitrate mean original size and automatic bitrate.
#[derive(Clone, Debug, PartialEq)]
pub struct CaptureSettings {
    pub monitor: String,
    pub microphone: String,
    pub resolution: String,
    pub frame_rate: u64,
    pub capture_audio: bool,
    pub bitrate_bps: u64,
    pub codec: String,
    pub audio: AudioSettings,
}
impl CaptureSettings {
    pub fn from_app(app: &AppWindow) -> Self {
        Self {
            monitor: app
                .get_monitor_ids()
                .row_data(app.get_monitor_index().max(0) as usize)
                .unwrap_or_default()
                .to_string(),
            microphone: app.get_microphone_preferred_id().to_string(),
            resolution: RESOLUTIONS[app.get_resolution_index().clamp(0, 4) as usize].into(),
            frame_rate: FRAMERATES[app.get_framerate_index().clamp(0, 3) as usize],
            capture_audio: app.get_capture_audio(),
            bitrate_bps: BITRATES[app.get_bitrate_index().clamp(0, 7) as usize],
            codec: CODECS[app.get_codec_index().clamp(0, 3) as usize].into(),
            audio: AudioSettings::from_app(app),
        }
    }
}
