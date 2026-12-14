use crate::chat::capture_settings::{
    AUDIO_BITRATES, BITRATES, CAMERA_QUALITIES, CODECS, FRAMERATES, RESOLUTIONS,
};
use crate::{config_dir, AppWindow};
use serde_json::{json, Value};
use slint::ComponentHandle;
use std::path::Path;

fn load(app: &AppWindow, path: &Path) {
    let value = std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .unwrap_or(Value::Null);
    if let Some(value) = value["developer_options"].as_bool() {
        app.set_developer_options(value);
    }
    if let Some(index) = AUDIO_BITRATES
        .iter()
        .position(|v| Some(*v) == value["audio_bitrate_bps"].as_u64())
    {
        app.set_audio_bitrate_index(index as i32);
    }
    if let Some(value) = value["input_volume"].as_f64() {
        app.set_audio_input_volume(value.clamp(0.0, 100.0) as f32);
    }
    if let Some(value) = value["output_volume"].as_f64() {
        app.set_audio_output_volume(value.clamp(0.0, 100.0) as f32);
    }
    let processing = serde_json::from_value::<screenshare::audio_processing::Settings>(value["audio_processing"].clone()).unwrap_or_default().normalized();
    app.set_audio_echo_cancellation(processing.echo_cancellation);
    app.set_audio_noise_suppression(processing.noise_suppression);
    app.set_audio_auto_gain(processing.auto_gain_control);
    app.set_audio_auto_gain_strength(processing.auto_gain_strength);
    app.set_audio_high_pass(processing.high_pass_filter);
    app.set_audio_gate_enabled(processing.gate_enabled);
    app.set_audio_gate_threshold((processing.gate_threshold_db + 80.0) / 0.6);
    app.set_audio_gate_strength(processing.gate_strength);
    if let Some(value) = value["app_volume"].as_f64() {
        app.set_app_volume(value.clamp(0.0, 100.0) as f32);
    }
    if let Some(index) = CAMERA_QUALITIES
        .iter()
        .position(|v| Some(*v) == value["camera_resolution"].as_str())
    {
        app.set_camera_quality_index(index as i32);
    }
    if let Some(index) = RESOLUTIONS
        .iter()
        .position(|v| Some(*v) == value["resolution"].as_str())
    {
        app.set_resolution_index(index as i32);
    }
    if let Some(index) = FRAMERATES
        .iter()
        .position(|v| Some(*v) == value["frame_rate"].as_u64())
    {
        app.set_framerate_index(index as i32);
    }
    if let Some(value) = value["capture_audio"].as_bool() {
        app.set_capture_audio(value);
    }
    if let Some(index) = BITRATES
        .iter()
        .position(|v| Some(*v) == value["bitrate_bps"].as_u64())
    {
        app.set_bitrate_index(index as i32);
    }
    if let Some(index) = CODECS
        .iter()
        .position(|v| Some(*v) == value["codec"].as_str())
    {
        app.set_codec_index(index as i32);
    }
}

fn save(app: &AppWindow, path: &Path) -> std::io::Result<()> {
    // Clamp UI indices before indexing; zero bitrate means automatic.
    let value = json!({
        "resolution": RESOLUTIONS[app.get_resolution_index().clamp(0, 4) as usize],
        "frame_rate": FRAMERATES[app.get_framerate_index().clamp(0, 3) as usize],
        "capture_audio": app.get_capture_audio(),
        "bitrate_bps": BITRATES[app.get_bitrate_index().clamp(0, 7) as usize],
        "codec": CODECS[app.get_codec_index().clamp(0, 3) as usize],
        "developer_options": app.get_developer_options(),
        "audio_bitrate_bps": AUDIO_BITRATES[app.get_audio_bitrate_index().clamp(0, 5) as usize],
        "input_volume": app.get_audio_input_volume().clamp(0.0, 100.0),
        "audio_processing": crate::chat::AudioSettings::from_app(app).processing,
        "app_volume": app.get_app_volume().clamp(0.0, 100.0),
        "output_volume": app.get_audio_output_volume().clamp(0.0, 100.0),
        "camera_resolution": CAMERA_QUALITIES[app.get_camera_quality_index().clamp(0, 4) as usize],
    });
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, serde_json::to_vec_pretty(&value)?)?;
    std::fs::rename(temporary, path)
}

pub fn setup(app: &AppWindow) {
    let path = config_dir().join("screenshare/capture.json");
    load(app, &path);
    let weak = app.as_weak();
    let volume_path = path.clone();
    app.on_app_volume_changed(move || {
        let Some(app) = weak.upgrade() else { return };
        app.set_app_volume(app.get_app_volume().clamp(0.0, 100.0));
        app.invoke_app_sound_volume_changed();
        app.set_capture_status(
            match save(&app, &volume_path) {
                Ok(()) => "App volume saved.",
                Err(_) => "Could not save app volume.",
            }
            .into(),
        );
    });
    let weak = app.as_weak();
    app.on_capture_settings_changed(move || {
        let Some(app) = weak.upgrade() else { return };
        app.set_capture_status(
            match save(&app, &path) {
                Ok(()) => "Capture preferences saved.",
                Err(_) => "Could not save capture preferences.",
            }
            .into(),
        );
    });
}
