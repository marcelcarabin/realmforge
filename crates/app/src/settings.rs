//! The player's preferences, kept as `settings.json` in the save directory.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// How quickly battles and heroes' walks play out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnimationSpeed {
    #[default]
    Normal,
    Fast,
    Instant,
}

impl AnimationSpeed {
    pub const ALL: [AnimationSpeed; 3] = [AnimationSpeed::Normal, AnimationSpeed::Fast, AnimationSpeed::Instant];

    pub fn name(self) -> &'static str {
        match self {
            AnimationSpeed::Normal => "Normal",
            AnimationSpeed::Fast => "Fast",
            AnimationSpeed::Instant => "Instant",
        }
    }

    /// How many seconds of battle playback pass in one real second; `None` for no playback.
    pub fn battle_rate(self) -> Option<f32> {
        match self {
            AnimationSpeed::Normal => Some(1.0),
            AnimationSpeed::Fast => Some(2.5),
            AnimationSpeed::Instant => None,
        }
    }

    /// Seconds a hero takes over one tile of a walk; `None` for no walking shown.
    pub fn step_seconds(self) -> Option<f32> {
        match self {
            AnimationSpeed::Normal => Some(0.15),
            AnimationSpeed::Fast => Some(0.06),
            AnimationSpeed::Instant => None,
        }
    }
}

/// How fast the adventure map scrolls under the keys and the window's edges.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScrollSpeed {
    Slow,
    #[default]
    Normal,
    Fast,
    Swift,
}

impl ScrollSpeed {
    pub const ALL: [ScrollSpeed; 4] = [ScrollSpeed::Slow, ScrollSpeed::Normal, ScrollSpeed::Fast, ScrollSpeed::Swift];

    pub fn name(self) -> &'static str {
        match self {
            ScrollSpeed::Slow => "Slow",
            ScrollSpeed::Normal => "Normal",
            ScrollSpeed::Fast => "Fast",
            ScrollSpeed::Swift => "Swift",
        }
    }

    /// A multiple of the normal speed.
    pub fn factor(self) -> f32 {
        match self {
            ScrollSpeed::Slow => 0.55,
            ScrollSpeed::Normal => 1.0,
            ScrollSpeed::Fast => 1.6,
            ScrollSpeed::Swift => 2.4,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Volumes from 0 to 1.
    pub master_volume: f32,
    pub music_volume: f32,
    pub effects_volume: f32,
    pub muted: bool,
    pub scroll_speed: ScrollSpeed,
    pub animation_speed: AnimationSpeed,
    /// Computer turns move the camera to the rivals' heroes and show them walking.
    pub watch_rivals: bool,
    pub fullscreen: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            master_volume: 1.0,
            music_volume: crate::audio::DEFAULT_MUSIC,
            effects_volume: crate::audio::DEFAULT_SFX,
            muted: false,
            scroll_speed: ScrollSpeed::Normal,
            animation_speed: AnimationSpeed::Normal,
            watch_rivals: true,
            fullscreen: true,
        }
    }
}

/// The settings file in `dir`.
pub fn file_in(dir: &Path) -> PathBuf {
    dir.join("settings.json")
}

/// The file that, before there were settings, meant sound was muted.
fn old_mute_file(dir: &Path) -> PathBuf {
    dir.join("muted")
}

impl Settings {
    /// The settings kept in `dir`: defaults where the file is missing, unreadable or lacks a
    /// field. An older install's mute file is honoured.
    pub fn load(dir: &Path) -> Settings {
        let mut settings = match std::fs::read_to_string(file_in(dir)) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(_) => Settings { muted: old_mute_file(dir).exists(), ..Settings::default() },
        };
        settings.clamp();
        settings
    }

    /// Writes the settings into `dir`, creating it, and drops the old mute file.
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(file_in(dir), text)?;
        let _ = std::fs::remove_file(old_mute_file(dir));
        Ok(())
    }

    /// Keeps every volume between 0 and 1.
    fn clamp(&mut self) {
        for v in [&mut self.master_volume, &mut self.music_volume, &mut self.effects_volume] {
            *v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 1.0 };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("realmforge-settings-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn missing_file_gives_defaults() {
        let dir = temp_dir("missing");
        assert_eq!(Settings::load(&dir), Settings::default());
    }

    #[test]
    fn settings_survive_a_round_trip() {
        let dir = temp_dir("round");
        let chosen = Settings {
            master_volume: 0.25,
            music_volume: 0.0,
            effects_volume: 0.75,
            muted: true,
            scroll_speed: ScrollSpeed::Swift,
            animation_speed: AnimationSpeed::Instant,
            watch_rivals: false,
            fullscreen: false,
        };
        chosen.save(&dir).unwrap();
        assert_eq!(Settings::load(&dir), chosen);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn missing_fields_take_defaults_and_volumes_are_clamped() {
        let dir = temp_dir("partial");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(file_in(&dir), r#"{"music_volume": 4.0, "watch_rivals": false}"#).unwrap();
        let loaded = Settings::load(&dir);
        assert_eq!(loaded.music_volume, 1.0);
        assert!(!loaded.watch_rivals);
        assert_eq!(loaded.animation_speed, AnimationSpeed::Normal);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_old_mute_file_is_folded_in() {
        let dir = temp_dir("mute");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(old_mute_file(&dir), b"").unwrap();
        let loaded = Settings::load(&dir);
        assert!(loaded.muted);
        loaded.save(&dir).unwrap();
        assert!(!old_mute_file(&dir).exists());
        assert!(Settings::load(&dir).muted);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_broken_file_gives_defaults() {
        let dir = temp_dir("broken");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(file_in(&dir), "not json").unwrap();
        assert_eq!(Settings::load(&dir), Settings::default());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
