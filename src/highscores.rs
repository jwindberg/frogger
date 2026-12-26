//! Persistent Hall of Fame high score table for Frogger.

#![allow(dead_code)]

use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct HighScoreEntry {
    pub initials: String,
    pub score: u32,
    pub stage: u32,
}

pub struct HighScores {
    pub entries: Vec<HighScoreEntry>,
}

impl HighScores {
    fn default_entries() -> Vec<HighScoreEntry> {
        vec![
            HighScoreEntry { initials: "KON".into(), score: 15_000, stage: 6 },
            HighScoreEntry { initials: "AMI".into(), score: 12_000, stage: 5 },
            HighScoreEntry { initials: "SEG".into(), score: 9_500, stage: 4 },
            HighScoreEntry { initials: "HOP".into(), score: 7_000, stage: 3 },
            HighScoreEntry { initials: "PAD".into(), score: 5_000, stage: 2 },
            HighScoreEntry { initials: "FLY".into(), score: 3_500, stage: 2 },
            HighScoreEntry { initials: "LOG".into(), score: 2_000, stage: 1 },
            HighScoreEntry { initials: "RIB".into(), score: 1_000, stage: 1 },
        ]
    }

    fn path() -> Option<PathBuf> {
        let home = std::env::var_os("HOME")?;
        let mut p = PathBuf::from(home);
        p.push(".config");
        p.push("frogger");
        p.push("highscores.txt");
        Some(p)
    }

    pub fn load() -> Self {
        let Some(path) = Self::path() else {
            return Self { entries: Self::default_entries() };
        };
        let Ok(text) = fs::read_to_string(path) else {
            return Self { entries: Self::default_entries() };
        };
        let mut entries = Vec::new();
        for line in text.lines() {
            let parts: Vec<&str> = line.split(',').collect();
            if parts.len() >= 3 {
                if let (Ok(score), Ok(stage)) = (parts[1].parse::<u32>(), parts[2].parse::<u32>()) {
                    let initials: String = parts[0]
                        .chars()
                        .filter(|c| c.is_ascii_alphanumeric() || *c == ' ' || *c == '.')
                        .take(3)
                        .collect();
                    entries.push(HighScoreEntry {
                        initials: if initials.is_empty() { "AAA".into() } else { initials },
                        score,
                        stage,
                    });
                }
            }
        }
        if entries.is_empty() {
            entries = Self::default_entries();
        }
        entries.sort_by(|a, b| b.score.cmp(&a.score));
        entries.truncate(8);
        Self { entries }
    }

    pub fn save(&self) {
        let Some(path) = Self::path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let mut out = String::new();
        for e in &self.entries {
            out.push_str(&format!("{},{},{}\n", e.initials, e.score, e.stage));
        }
        let _ = fs::write(path, out);
    }

    pub fn qualifies(&self, score: u32) -> bool {
        if score == 0 {
            return false;
        }
        self.entries.len() < 8 || self.entries.last().is_some_and(|e| score > e.score)
    }

    pub fn insert(&mut self, initials: String, score: u32, stage: u32) {
        self.entries.push(HighScoreEntry { initials, score, stage });
        self.entries.sort_by(|a, b| b.score.cmp(&a.score));
        self.entries.truncate(8);
        self.save();
    }

    pub fn top_score(&self) -> u32 {
        self.entries.first().map_or(15_000, |e| e.score)
    }
}
