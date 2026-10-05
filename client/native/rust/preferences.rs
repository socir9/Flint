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
    pub push_to_talk: bool,
    pub ptt_shortcut: crate::ptt::Shortcut,
    pub notification_rules: crate::notification_policy::Policy,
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
            push_to_talk: false,
            ptt_shortcut: Default::default(),
            notification_rules: Default::default(),
        }
    }
}

impl Preferences {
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
