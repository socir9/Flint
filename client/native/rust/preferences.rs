use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use chrono::{DateTime, FixedOffset};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    #[default]
    Dark,
    Light,
    Navy,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub theme: ThemeChoice,
    pub clock_24h: bool,
    pub text_scale: f32,
    pub notification_sound: bool,
    pub do_not_disturb: bool,
    pub close_to_tray: bool,
    pub desktop_notifications: bool,
    pub input_device: Option<String>,
    pub output_device: Option<String>,
    pub camera_device: Option<String>,
    pub input_volume: f32,
    pub output_volume: f32,
    pub camera_quality: String,
    pub screen_quality: String,
    /// Zero retains the resolution/fps profile budget; otherwise kbps.
    pub screen_video_bitrate_kbps: u32,
    pub screen_source_preference: String,
    pub video_codec: String,
    pub audio_bitrate: u32,
    pub noise_suppression: bool,
    pub receive_quality: String,
    pub push_to_talk: bool,
    pub ptt_shortcut: crate::ptt::Shortcut,
    pub notification_rules: crate::notification_policy::Policy,
    pub recent_reactions: Vec<String>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::Dark,
            clock_24h: true,
            text_scale: 1.0,
            notification_sound: true,
            do_not_disturb: false,
            close_to_tray: false,
            desktop_notifications: false,
            input_device: None,
            output_device: None,
            camera_device: None,
            input_volume: 1.0,
            output_volume: 1.0,
            camera_quality: "720p".into(),
            screen_quality: "1080p".into(),
            screen_video_bitrate_kbps: 0,
            screen_source_preference: "ask".into(),
            video_codec: "vp8".into(),
            audio_bitrate: 64,
            noise_suppression: true,
            receive_quality: "high".into(),
            push_to_talk: false,
            ptt_shortcut: Default::default(),
            notification_rules: Default::default(),
            recent_reactions: Vec::new(),
        }
    }
}

impl Preferences {
    pub fn record_reaction(&mut self, emoji: &str) -> bool {
        if !crate::application::SUPPORTED_REACTIONS.contains(&emoji) {
            return false;
        }
        self.recent_reactions.retain(|value| value != emoji);
        self.recent_reactions.insert(0, emoji.into());
        self.recent_reactions.truncate(12);
        true
    }
    pub fn load(path: &Path) -> io::Result<Self> {
        let file = match fs::File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error),
        };
        let mut bytes = Vec::new();
        file.take(65_537).read_to_end(&mut bytes)?;
        if bytes.len() > 65_536 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Preferences exceed the size limit",
            ));
        }
        let preferences: Self = serde_json::from_slice(&bytes)?;
        preferences.validate()?;
        Ok(preferences)
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        self.validate()?;
        let parent = path
            .parent()
            .ok_or_else(|| io::Error::other("Preferences need a parent directory"))?;
        fs::create_dir_all(parent)?;
        let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer(&mut temporary, self)?;
        temporary.flush()?;
        temporary.as_file().sync_all()?;
        temporary.persist(path).map_err(|error| error.error)?;
        Ok(())
    }
    fn validate(&self) -> io::Result<()> {
        if self.recent_reactions.len() > 12
            || self
                .recent_reactions
                .iter()
                .enumerate()
                .any(|(index, emoji)| {
                    !crate::application::SUPPORTED_REACTIONS.contains(&emoji.as_str())
                        || self.recent_reactions[..index].contains(emoji)
                })
        {
            return Err(io::Error::other("Invalid recent reaction storage"));
        }
        if ![self.input_volume, self.output_volume]
            .iter()
            .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
            || !matches!(self.camera_quality.as_str(), "360p" | "720p" | "1080p")
            || !matches!(self.screen_quality.as_str(), "720p" | "1080p" | "1080p60")
            || !matches!(
                self.screen_source_preference.as_str(),
                "ask" | "screen" | "window"
            )
            || !matches!(
                self.video_codec.as_str(),
                "vp8" | "h264" | "vp9" | "av1" | "h265"
            )
            || (self.screen_video_bitrate_kbps != 0
                && !(250..=50_000).contains(&self.screen_video_bitrate_kbps))
            || !matches!(self.audio_bitrate, 16 | 32 | 64 | 96 | 128 | 192)
            || !matches!(self.receive_quality.as_str(), "low" | "medium" | "high")
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid media preferences",
            ));
        }
        if !self.notification_rules.valid() {
            return Err(io::Error::other("Invalid notification rule storage"));
        }
        if !self.ptt_shortcut.valid() {
            return Err(io::Error::other("Invalid push-to-talk shortcut"));
        }
        if !self.text_scale.is_finite() || !(0.9..=1.35).contains(&self.text_scale) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Text scale must be between 0.9 and 1.35",
            ));
        }
        Ok(())
    }
    pub fn format_time(&self, value: DateTime<FixedOffset>) -> String {
        value
            .format(if self.clock_24h { "%H:%M" } else { "%I:%M %p" })
            .to_string()
    }
    pub fn path() -> io::Result<PathBuf> {
        Ok(crate::profile::current()?.join("preferences-rust.json"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn media_preferences_round_trip_and_old_files_get_safe_defaults() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("prefs.json");
        let preferences = Preferences {
            input_volume: 0.25,
            output_volume: 0.75,
            camera_quality: "1080p".into(),
            screen_quality: "1080p60".into(),
            screen_source_preference: "window".into(),
            video_codec: "av1".into(),
            screen_video_bitrate_kbps: 8000,
            audio_bitrate: 96,
            noise_suppression: false,
            receive_quality: "low".into(),
            ..Default::default()
        };
        preferences.save(&path).unwrap();
        assert_eq!(Preferences::load(&path).unwrap(), preferences);
        std::fs::write(&path, r#"{"theme":"light","input_device":"legacy-adm-id"}"#).unwrap();
        let migrated = Preferences::load(&path).unwrap();
        assert_eq!(migrated.input_device.as_deref(), Some("legacy-adm-id"));
        assert_eq!(
            (
                migrated.input_volume,
                migrated.output_volume,
                migrated.audio_bitrate
            ),
            (1.0, 1.0, 64)
        );
        assert_eq!(migrated.camera_quality, "720p");
        assert!(
            migrated.noise_suppression,
            "Old profiles retain the call's existing noise reduction"
        );
    }
    #[test]
    fn unsupported_media_settings_do_not_overwrite_preferences() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("prefs.json");
        for value in [
            r#"{"input_volume":-1}"#,
            r#"{"output_volume":1.1}"#,
            r#"{"camera_quality":"4k"}"#,
            r#"{"screen_quality":"360p"}"#,
            r#"{"screen_source_preference":"all"}"#,
            r#"{"video_codec":"unknown"}"#,
            r#"{"audio_bitrate":511}"#,
            r#"{"noise_suppression":"strong"}"#,
            r#"{"receive_quality":"unknown"}"#,
            r#"{"screen_video_bitrate_kbps":249}"#,
            r#"{"screen_video_bitrate_kbps":50001}"#,
        ] {
            std::fs::write(&path, value).unwrap();
            assert!(Preferences::load(&path).is_err(), "{value}");
            assert_eq!(std::fs::read_to_string(&path).unwrap(), value);
        }
    }

    #[test]
    fn explicit_theme_clock_and_scale_survive_restart() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("prefs.json");
        for theme in [ThemeChoice::Dark, ThemeChoice::Light, ThemeChoice::Navy] {
            let preferences = Preferences {
                theme,
                clock_24h: false,
                text_scale: 1.25,
                ..Preferences::default()
            };
            preferences.save(&path).unwrap();
            assert_eq!(Preferences::load(&path).unwrap(), preferences);
        }
    }

    #[test]
    fn default_clock_is_24_hour_and_has_correct_midnight_and_noon() {
        let preferences = Preferences::default();
        assert_eq!(
            preferences.format_time("2026-10-03T00:05:00+02:00".parse().unwrap()),
            "00:05"
        );
        assert_eq!(
            preferences.format_time("2026-10-03T12:05:00+02:00".parse().unwrap()),
            "12:05"
        );
    }

    #[test]
    fn twelve_hour_format_does_not_change_timestamp_offset() {
        let preferences = Preferences {
            clock_24h: false,
            ..Preferences::default()
        };
        let timestamp: DateTime<FixedOffset> = "2026-10-03T20:36:00+02:00".parse().unwrap();
        assert_eq!(preferences.format_time(timestamp), "08:36 PM");
        assert_eq!(timestamp.to_rfc3339(), "2026-10-03T20:36:00+02:00");
    }

    #[test]
    fn malformed_oversized_and_out_of_range_preferences_are_rejected_without_overwrite() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("prefs.json");
        for value in ["invalid", "{\"text_scale\":200}", "{\"theme\":\"unknown\"}"] {
            std::fs::write(&path, value).unwrap();
            assert!(Preferences::load(&path).is_err());
            assert_eq!(std::fs::read_to_string(&path).unwrap(), value);
        }
        std::fs::write(&path, " ".repeat(65_537)).unwrap();
        assert!(Preferences::load(&path).is_err());
    }

    #[test]
    fn missing_file_returns_neutral_dark_and_parent_directory_is_created() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("nested/prefs.json");
        assert_eq!(Preferences::load(&path).unwrap(), Preferences::default());
        Preferences::default().save(&path).unwrap();
        assert!(path.is_file());
    }
}

#[cfg(test)]
mod recent_reaction_tests {
    use super::*;
    #[test]
    fn recent_reactions_move_to_front_round_trip_and_old_files_default_to_empty() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("preferences.json");
        std::fs::write(&path, "{}").unwrap();
        let mut prefs = Preferences::load(&path).unwrap();
        assert!(prefs.recent_reactions.is_empty());
        for emoji in ["❤️", "🔥", "👍", "❤️"] {
            assert!(prefs.record_reaction(emoji));
        }
        assert_eq!(prefs.recent_reactions, ["❤️", "👍", "🔥"]);
        assert!(!prefs.record_reaction("unsupported"));
        prefs.save(&path).unwrap();
        assert_eq!(
            Preferences::load(&path).unwrap().recent_reactions,
            ["❤️", "👍", "🔥"]
        );
        for emoji in crate::application::SUPPORTED_REACTIONS {
            prefs.record_reaction(emoji);
        }
        assert_eq!(prefs.recent_reactions.len(), 12);
        prefs.save(&path).unwrap();
    }
    #[test]
    fn invalid_duplicate_and_oversized_recent_storage_is_rejected() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("preferences.json");
        for glyphs in [vec!["❤️", "❤️"], vec!["unsupported"], vec!["👍"; 13]] {
            let prefs = Preferences {
                recent_reactions: glyphs.into_iter().map(String::from).collect(),
                ..Default::default()
            };
            assert!(prefs.save(&path).is_err());
        }
    }
}
