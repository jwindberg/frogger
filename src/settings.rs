//! Persistent user settings & arcade DIP-switch options for Frogger.

#![allow(dead_code)]

use std::fs;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    Easy,
    Normal,
    Hard,
}

impl Difficulty {
    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Easy => "EASY",
            Difficulty::Normal => "NORMAL",
            Difficulty::Hard => "HARD",
        }
    }

    pub fn from_label(s: &str) -> Self {
        match s.trim().to_ascii_uppercase().as_str() {
            "EASY" => Difficulty::Easy,
            "HARD" => Difficulty::Hard,
            _ => Difficulty::Normal,
        }
    }

    pub fn cycle(self, dir: i32) -> Self {
        const ALL: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard];
        let idx = ALL.iter().position(|&d| d == self).unwrap_or(1) as i32;
        ALL[(idx + dir).rem_euclid(ALL.len() as i32) as usize]
    }

    pub fn speed_mult(self) -> f32 {
        match self {
            Difficulty::Easy => 0.80,
            Difficulty::Normal => 1.00,
            Difficulty::Hard => 1.25,
        }
    }

    pub fn default_lives(self) -> u32 {
        match self {
            Difficulty::Easy => 5,
            Difficulty::Normal => 4,
            Difficulty::Hard => 3,
        }
    }

    pub fn round_seconds(self) -> f32 {
        match self {
            Difficulty::Easy => 45.0,
            Difficulty::Normal => 35.0,
            Difficulty::Hard => 28.0,
        }
    }

    pub fn score_mult(self) -> u32 {
        match self {
            Difficulty::Easy => 1,
            Difficulty::Normal => 1,
            Difficulty::Hard => 2,
        }
    }
}

#[derive(Clone, Debug)]
pub struct UserSettings {
    pub difficulty: Difficulty,
    pub starting_lives: u32,
    pub scanlines: bool,
    pub fullscreen: bool,
    pub audio_volume: f32,
    pub muted: bool,
    pub music_enabled: bool,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            difficulty: Difficulty::Normal,
            starting_lives: 3,
            scanlines: true,
            fullscreen: false,
            audio_volume: 0.75,
            muted: false,
            music_enabled: true,
        }
    }
}

impl UserSettings {
    fn config_path() -> Option<PathBuf> {
        let home = std::env::var_os("HOME")?;
        let mut p = PathBuf::from(home);
        p.push(".config");
        p.push("frogger");
        p.push("settings.ini");
        Some(p)
    }

    pub fn load() -> Self {
        let mut s = Self::default();
        let Some(path) = Self::config_path() else {
            return s;
        };
        let Ok(text) = fs::read_to_string(path) else {
            return s;
        };
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            match k.trim() {
                "difficulty" => s.difficulty = Difficulty::from_label(v),
                "starting_lives" => {
                    if let Ok(n) = v.trim().parse::<u32>() {
                        s.starting_lives = n.clamp(3, 7);
                    }
                }
                "scanlines" => s.scanlines = v.trim() == "true",
                "fullscreen" => s.fullscreen = v.trim() == "true",
                "audio_volume" => {
                    if let Ok(f) = v.trim().parse::<f32>() {
                        s.audio_volume = f.clamp(0.0, 1.0);
                    }
                }
                "muted" => s.muted = v.trim() == "true",
                "music_enabled" => s.music_enabled = v.trim() == "true",
                _ => {}
            }
        }
        s
    }

    pub fn save(&self) {
        let Some(path) = Self::config_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let body = format!(
            "difficulty={}\nstarting_lives={}\nscanlines={}\nfullscreen={}\naudio_volume={:.2}\nmuted={}\nmusic_enabled={}\n",
            self.difficulty.label(),
            self.starting_lives,
            self.scanlines,
            self.fullscreen,
            self.audio_volume,
            self.muted,
            self.music_enabled,
        );
        let _ = fs::write(path, body);
    }
}
