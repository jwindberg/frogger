//! Core 1981 Konami Frogger gameplay, stages, entities, and UI screens using verbatim
//! `gfx_rom.bin` tiles/palettes and authentic audio samples.

#![allow(dead_code)]

use crate::assets::SoundId;
use crate::audio::AudioEngine;
use crate::highscores::HighScores;
use crate::input::{Dir, FrameInput};
use crate::settings::{Difficulty, UserSettings};
use crate::video::*;

pub const HOP_FRAMES: u32 = 6;
pub const DEATH_FRAMES: u32 = 44;
pub const STAGE_CLEAR_FRAMES: u32 = 135;
pub const EXTRA_LIFE_SCORE: u32 = 20_000;

const FROG_START_X: f32 = 104.0;
const FROG_START_ROW: i32 = 14;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenState {
    Title,
    Playing,
    StageClear,
    Paused,
    Options,
    GameOver,
    HighScoreEntry,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VehicleKind {
    Car1,   // Yellow race car (left)
    Dozer,  // Bulldozer (right)
    Car2,   // Cyan/Pink car (left)
    Car3,   // White/Red fast racer (right)
    Truck,  // Semi-truck 32x16 (left)
}

impl VehicleKind {
    pub fn width(self) -> f32 {
        match self {
            VehicleKind::Truck => 32.0,
            _ => 16.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Vehicle {
    pub x: f32,
    pub row: i32,
    pub speed: f32,
    pub kind: VehicleKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurtleDiveState {
    Surface,
    Dive1,
    Dive2,
    Submerged,
}

#[derive(Clone, Debug)]
pub enum RiverKind {
    Log { segments: usize }, // total width = segments * 16 (min 3)
    Turtle { count: usize, can_dive: bool, phase_offset: u32 },
    Crocodile { phase_offset: u32 },
}

#[derive(Clone, Debug)]
pub struct RiverObj {
    pub x: f32,
    pub row: i32,
    pub speed: f32,
    pub kind: RiverKind,
}

impl RiverObj {
    pub fn width(&self) -> f32 {
        match self.kind {
            RiverKind::Log { segments } => (segments as f32) * 16.0,
            RiverKind::Turtle { count, .. } => (count as f32) * 16.0,
            RiverKind::Crocodile { .. } => 48.0,
        }
    }

    pub fn turtle_dive_state(&self, tick: u32) -> TurtleDiveState {
        if let RiverKind::Turtle { can_dive, phase_offset, .. } = self.kind {
            if !can_dive {
                return TurtleDiveState::Surface;
            }
            let cycle = (tick + phase_offset) % 360;
            if cycle < 200 {
                TurtleDiveState::Surface
            } else if cycle < 235 {
                TurtleDiveState::Dive1
            } else if cycle < 265 {
                TurtleDiveState::Dive2
            } else if cycle < 325 {
                TurtleDiveState::Submerged
            } else {
                TurtleDiveState::Dive1
            }
        } else {
            TurtleDiveState::Surface
        }
    }

    pub fn croc_mouth_open(&self, tick: u32) -> bool {
        if let RiverKind::Crocodile { phase_offset } = self.kind {
            ((tick + phase_offset) % 210) >= 120
        } else {
            false
        }
    }
}

#[derive(Clone, Debug)]
pub struct Snake {
    pub active: bool,
    pub x: f32,
    pub speed: f32,
}

#[derive(Clone, Debug)]
pub struct LadyFrog {
    pub active: bool,
    pub log_index: usize,
    pub offset_x: f32,
    pub carried: bool,
}

#[derive(Clone, Debug)]
pub struct ScorePopup {
    pub x: i32,
    pub y: i32,
    pub text: String,
    pub color: u32,
    pub timer: u32,
}

#[derive(Clone, Debug)]
pub struct Frog {
    pub x: f32,
    pub y: f32,
    pub row: i32,
    pub dir: Dir,
    pub hop_timer: u32,
    pub hop_from_x: f32,
    pub hop_from_y: f32,
    pub hop_to_x: f32,
    pub hop_to_y: f32,
    pub buffered_hop: Option<Dir>,
    pub best_row: i32,
    pub dead: bool,
    pub death_is_water: bool,
    pub death_timer: u32,
    pub carrying_lady: bool,
}

impl Frog {
    pub fn spawn() -> Self {
        Self {
            x: FROG_START_X,
            y: (FROG_START_ROW * CELL) as f32,
            row: FROG_START_ROW,
            dir: Dir::Up,
            hop_timer: 0,
            hop_from_x: FROG_START_X,
            hop_from_y: (FROG_START_ROW * CELL) as f32,
            hop_to_x: FROG_START_X,
            hop_to_y: (FROG_START_ROW * CELL) as f32,
            buffered_hop: None,
            best_row: FROG_START_ROW,
            dead: false,
            death_is_water: false,
            death_timer: 0,
            carrying_lady: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PlayerProgress {
    pub score: u32,
    pub lives: u32,
    pub stage: u32,
    pub homes: [bool; 5],
    pub extra_life_awarded: bool,
}

impl PlayerProgress {
    fn new(lives: u32, start_stage: u32) -> Self {
        Self {
            score: 0,
            lives,
            stage: start_stage.max(1),
            homes: [false; 5],
            extra_life_awarded: false,
        }
    }
}

pub struct Game {
    pub state: ScreenState,
    pub settings: UserSettings,
    pub highscores: HighScores,
    pub wants_fullscreen: bool,

    pub tick: u32,
    pub rng_state: u32,

    pub num_players: usize,
    pub active_player: usize,
    pub players: [PlayerProgress; 2],
    pub turn_banner_timer: u32,

    pub frog: Frog,
    pub vehicles: Vec<Vehicle>,
    pub river: Vec<RiverObj>,
    pub snake: Snake,
    pub lady_frog: LadyFrog,

    pub fly_bay: Option<usize>,
    pub fly_timer: u32,
    pub gator_bay: Option<usize>,
    pub gator_timer: u32,

    pub time_left: f32,
    pub time_max: f32,
    pub ambient_cd: u32,

    pub stage_clear_timer: u32,
    pub game_over_timer: u32,
    pub popups: Vec<ScorePopup>,

    pub title_cursor: usize,
    pub options_cursor: usize,
    pub options_return_state: ScreenState,
    pub pause_cursor: usize,

    pub hs_chars: [u8; 3],
    pub hs_cursor: usize,
    pub hs_score: u32,
    pub hs_stage: u32,
}

impl Game {
    pub fn new(settings: UserSettings) -> Self {
        let wants_fullscreen = settings.fullscreen;
        let highscores = HighScores::load();
        let lives = settings.starting_lives;
        let time_max = settings.difficulty.round_seconds();

        let mut g = Self {
            state: ScreenState::Title,
            settings,
            highscores,
            wants_fullscreen,
            tick: 0,
            rng_state: 0x1981_F406,
            num_players: 1,
            active_player: 0,
            players: [PlayerProgress::new(lives, 1), PlayerProgress::new(lives, 1)],
            turn_banner_timer: 0,
            frog: Frog::spawn(),
            vehicles: Vec::new(),
            river: Vec::new(),
            snake: Snake { active: false, x: 16.0, speed: 0.55 },
            lady_frog: LadyFrog { active: false, log_index: 0, offset_x: 16.0, carried: false },
            fly_bay: None,
            fly_timer: 180,
            gator_bay: None,
            gator_timer: 300,
            time_left: time_max,
            time_max,
            ambient_cd: 240,
            stage_clear_timer: 0,
            game_over_timer: 0,
            popups: Vec::new(),
            title_cursor: 0,
            options_cursor: 0,
            options_return_state: ScreenState::Title,
            pause_cursor: 0,
            hs_chars: [b'A', b'A', b'A'],
            hs_cursor: 0,
            hs_score: 0,
            hs_stage: 1,
        };
        g.build_stage_entities(1);
        g
    }

    fn next_rand(&mut self) -> u32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        x
    }

    pub fn cur_player(&self) -> &PlayerProgress {
        &self.players[self.active_player]
    }

    pub fn cur_player_mut(&mut self) -> &mut PlayerProgress {
        &mut self.players[self.active_player]
    }

    pub fn start_game(&mut self, num_players: usize, start_stage: u32, audio: &AudioEngine) {
        self.num_players = num_players.clamp(1, 2);
        self.active_player = 0;
        let lives = self.settings.starting_lives;
        let stg = start_stage.max(1);
        self.players = [
            PlayerProgress::new(lives, stg),
            PlayerProgress::new(lives, stg),
        ];
        self.state = ScreenState::Playing;
        self.turn_banner_timer = if self.num_players == 2 { 90 } else { 0 };
        self.popups.clear();
        self.build_stage_entities(stg);
        self.reset_frog_and_timer();
        audio.set_music_playing(true);
        audio.play(SoundId::Jump);
    }

    fn reset_frog_and_timer(&mut self) {
        self.frog = Frog::spawn();
        self.time_max = self.settings.difficulty.round_seconds();
        self.time_left = self.time_max;
    }

    pub fn build_stage_entities(&mut self, stage: u32) {
        let diff_mult = self.settings.difficulty.speed_mult();
        let stage_mult = (1.0 + (stage.saturating_sub(1) as f32) * 0.14).min(2.2);
        let mult = diff_mult * stage_mult;

        // Authentic 5-lane Konami Frogger highway (Rows 9..=13)
        self.vehicles.clear();

        // Row 13 (bottom): Yellow Race Cars (Car 1) moving left
        let s13 = -0.62 * mult;
        for i in 0..3 {
            self.vehicles.push(Vehicle {
                x: (i as f32) * 76.0 + 18.0,
                row: 13,
                speed: s13,
                kind: VehicleKind::Car1,
            });
        }
        // Row 12: Bulldozers moving right
        let s12 = 0.52 * mult;
        for i in 0..3 {
            self.vehicles.push(Vehicle {
                x: (i as f32) * 80.0 + 8.0,
                row: 12,
                speed: s12,
                kind: VehicleKind::Dozer,
            });
        }
        // Row 11: Cyan/Pink Cars (Car 2) moving left
        let s11 = -0.78 * mult;
        for i in 0..3 {
            self.vehicles.push(Vehicle {
                x: (i as f32) * 76.0 + 36.0,
                row: 11,
                speed: s11,
                kind: VehicleKind::Car2,
            });
        }
        // Row 10: Fast White/Red Racers (Car 3) moving right
        let s10 = 1.25 * mult;
        let racer_count = if stage >= 3 || self.settings.difficulty == Difficulty::Hard { 2 } else { 1 };
        for i in 0..racer_count {
            self.vehicles.push(Vehicle {
                x: (i as f32) * 130.0 + 28.0,
                row: 10,
                speed: s10,
                kind: VehicleKind::Car3,
            });
        }
        // Row 9 (top): Semi-Trucks (32×16) moving left
        let s9 = -0.70 * mult;
        for i in 0..2 {
            self.vehicles.push(Vehicle {
                x: (i as f32) * 124.0 + 32.0,
                row: 9,
                speed: s9,
                kind: VehicleKind::Truck,
            });
        }

        // Authentic 5-lane Konami Frogger river (Rows 3..=7)
        self.river.clear();

        // Row 7: 3-turtle groups moving left
        let r7 = -0.74 * mult;
        for i in 0..3 {
            self.river.push(RiverObj {
                x: (i as f32) * 84.0 + 8.0,
                row: 7,
                speed: r7,
                kind: RiverKind::Turtle {
                    count: 3,
                    can_dive: i == 1 || (stage >= 3 && i == 2),
                    phase_offset: (i as u32) * 110,
                },
            });
        }

        // Row 6: 3-segment logs (48px) moving right
        let r6 = 0.56 * mult;
        for i in 0..3 {
            self.river.push(RiverObj {
                x: (i as f32) * 86.0 + 12.0,
                row: 6,
                speed: r6,
                kind: RiverKind::Log { segments: 3 },
            });
        }

        // Row 5: Long 5-segment logs (80px) moving right — Lady Frog rides log 0!
        let r5 = 0.88 * mult;
        let lady_log_idx = self.river.len();
        for i in 0..2 {
            self.river.push(RiverObj {
                x: (i as f32) * 134.0 + 16.0,
                row: 5,
                speed: r5,
                kind: RiverKind::Log { segments: 5 },
            });
        }

        // Row 4: 2-turtle groups moving left
        let r4 = -0.84 * mult;
        for i in 0..4 {
            self.river.push(RiverObj {
                x: (i as f32) * 66.0 + 4.0,
                row: 4,
                speed: r4,
                kind: RiverKind::Turtle {
                    count: 2,
                    can_dive: i == 0 || (stage >= 2 && i == 2),
                    phase_offset: (i as u32) * 90 + 45,
                },
            });
        }

        // Row 3 (top river): 4-segment logs (64px) + Crocodile on Stage 2+ or Hard
        let r3 = 0.72 * mult;
        let has_croc = stage >= 2 || self.settings.difficulty == Difficulty::Hard;
        for i in 0..3 {
            let kind = if has_croc && i == 1 {
                RiverKind::Crocodile { phase_offset: 50 }
            } else {
                RiverKind::Log { segments: 4 }
            };
            self.river.push(RiverObj {
                x: (i as f32) * 92.0 + 14.0,
                row: 3,
                speed: r3,
                kind,
            });
        }

        // Patrolling Snake on purple median (Row 8) from Stage 2+ or Hard
        let has_snake = stage >= 2 || self.settings.difficulty == Difficulty::Hard;
        self.snake = Snake {
            active: has_snake,
            x: 20.0,
            speed: 0.52 * mult,
        };

        self.lady_frog = LadyFrog {
            active: true,
            log_index: lady_log_idx,
            offset_x: 24.0,
            carried: false,
        };

        self.fly_bay = None;
        self.fly_timer = 180;
        self.gator_bay = None;
        self.gator_timer = 320;
    }

    pub fn update(&mut self, inp: &FrameInput, audio: &AudioEngine, fb: &mut Framebuffer) {
        self.tick = self.tick.wrapping_add(1);

        if inp.toggle_scanlines {
            self.settings.scanlines = !self.settings.scanlines;
            fb.scanlines = self.settings.scanlines;
            self.settings.save();
        }
        if inp.toggle_fullscreen {
            self.settings.fullscreen = !self.settings.fullscreen;
            self.wants_fullscreen = self.settings.fullscreen;
            self.settings.save();
        }
        if inp.toggle_mute {
            self.settings.muted = !self.settings.muted;
            audio.set_muted(self.settings.muted);
            self.settings.save();
        }

        match self.state {
            ScreenState::Title => self.update_title(inp, audio),
            ScreenState::Playing => self.update_playing(inp, audio),
            ScreenState::StageClear => self.update_stage_clear(audio),
            ScreenState::Paused => self.update_paused(inp, audio),
            ScreenState::Options => self.update_options(inp, audio, fb),
            ScreenState::GameOver => self.update_game_over(inp, audio),
            ScreenState::HighScoreEntry => self.update_highscore_entry(inp, audio),
        }
    }

    fn update_title(&mut self, inp: &FrameInput, audio: &AudioEngine) {
        audio.set_music_playing(false);
        self.step_traffic_and_river();

        if inp.menu_up {
            self.title_cursor = (self.title_cursor + 2) % 3;
            audio.play_vol(SoundId::Jump, 0.5);
        }
        if inp.menu_down {
            self.title_cursor = (self.title_cursor + 1) % 3;
            audio.play_vol(SoundId::Jump, 0.5);
        }
        if inp.start_1p {
            self.start_game(1, 1, audio);
            return;
        }
        if inp.start_2p {
            self.start_game(2, 1, audio);
            return;
        }
        if inp.open_options {
            self.options_return_state = ScreenState::Title;
            self.state = ScreenState::Options;
            audio.play_vol(SoundId::Jump, 0.6);
            return;
        }
        if inp.menu_confirm {
            match self.title_cursor {
                0 => self.start_game(1, 1, audio),
                1 => self.start_game(2, 1, audio),
                _ => {
                    self.options_return_state = ScreenState::Title;
                    self.state = ScreenState::Options;
                    audio.play_vol(SoundId::Jump, 0.6);
                }
            }
        }
    }

    fn update_paused(&mut self, inp: &FrameInput, audio: &AudioEngine) {
        audio.set_music_playing(false);
        if inp.pause || inp.menu_back {
            self.state = ScreenState::Playing;
            audio.set_music_playing(true);
            audio.play_vol(SoundId::Jump, 0.5);
            return;
        }
        if inp.menu_up {
            self.pause_cursor = (self.pause_cursor + 2) % 3;
            audio.play_vol(SoundId::Jump, 0.5);
        }
        if inp.menu_down {
            self.pause_cursor = (self.pause_cursor + 1) % 3;
            audio.play_vol(SoundId::Jump, 0.5);
        }
        if inp.menu_confirm {
            match self.pause_cursor {
                0 => {
                    self.state = ScreenState::Playing;
                    audio.set_music_playing(true);
                }
                1 => {
                    self.options_return_state = ScreenState::Paused;
                    self.state = ScreenState::Options;
                }
                _ => {
                    self.state = ScreenState::Title;
                    self.build_stage_entities(1);
                }
            }
            audio.play_vol(SoundId::Jump, 0.6);
        }
    }

    fn update_options(&mut self, inp: &FrameInput, audio: &AudioEngine, fb: &mut Framebuffer) {
        const ITEMS: usize = 8;
        if inp.menu_back || inp.open_options {
            self.state = self.options_return_state;
            audio.play_vol(SoundId::Jump, 0.5);
            return;
        }
        if inp.menu_up {
            self.options_cursor = (self.options_cursor + ITEMS - 1) % ITEMS;
            audio.play_vol(SoundId::Jump, 0.5);
        }
        if inp.menu_down {
            self.options_cursor = (self.options_cursor + 1) % ITEMS;
            audio.play_vol(SoundId::Jump, 0.5);
        }

        let dir: i32 = if inp.menu_right || inp.menu_confirm {
            1
        } else if inp.menu_left {
            -1
        } else {
            0
        };

        if dir != 0 {
            match self.options_cursor {
                0 => {
                    self.settings.difficulty = self.settings.difficulty.cycle(dir);
                    self.settings.starting_lives = self.settings.difficulty.default_lives();
                }
                1 => {
                    let v = (self.settings.starting_lives as i32 + dir).clamp(3, 7) as u32;
                    self.settings.starting_lives = v;
                }
                2 => {
                    self.settings.scanlines = !self.settings.scanlines;
                    fb.scanlines = self.settings.scanlines;
                }
                3 => {
                    self.settings.fullscreen = !self.settings.fullscreen;
                    self.wants_fullscreen = self.settings.fullscreen;
                }
                4 => {
                    self.settings.music_enabled = !self.settings.music_enabled;
                    audio.set_music_enabled(self.settings.music_enabled);
                }
                5 => {
                    let v = (self.settings.audio_volume + (dir as f32) * 0.1).clamp(0.0, 1.0);
                    self.settings.audio_volume = (v * 10.0).round() / 10.0;
                    audio.set_volume(self.settings.audio_volume);
                }
                6 => {
                    self.settings.muted = !self.settings.muted;
                    audio.set_muted(self.settings.muted);
                }
                _ => {
                    if inp.menu_confirm {
                        self.state = self.options_return_state;
                    }
                }
            }
            self.settings.save();
            audio.play_vol(SoundId::Jump, 0.5);
        }
    }

    fn update_stage_clear(&mut self, audio: &AudioEngine) {
        self.step_traffic_and_river();
        self.update_popups();
        if self.stage_clear_timer > 0 {
            self.stage_clear_timer -= 1;
        }
        if self.stage_clear_timer == 0 {
            let next_stage = {
                let p = self.cur_player_mut();
                p.stage += 1;
                p.homes = [false; 5];
                p.stage
            };
            self.build_stage_entities(next_stage);
            self.reset_frog_and_timer();
            self.state = ScreenState::Playing;
            audio.set_music_playing(true);
        }
    }

    fn update_game_over(&mut self, inp: &FrameInput, audio: &AudioEngine) {
        self.step_traffic_and_river();
        if self.game_over_timer > 0 {
            self.game_over_timer -= 1;
        }
        if self.game_over_timer == 0 && (inp.menu_confirm || inp.start_1p || inp.menu_back) {
            let (best_score, best_stage) = if self.num_players == 2
                && self.players[1].score > self.players[0].score
            {
                (self.players[1].score, self.players[1].stage)
            } else {
                (self.players[0].score, self.players[0].stage)
            };

            if self.highscores.qualifies(best_score) {
                self.hs_score = best_score;
                self.hs_stage = best_stage;
                self.hs_chars = [b'A', b'A', b'A'];
                self.hs_cursor = 0;
                self.state = ScreenState::HighScoreEntry;
            } else {
                self.state = ScreenState::Title;
                self.build_stage_entities(1);
            }
            audio.play_vol(SoundId::Jump, 0.6);
        }
    }

    fn update_highscore_entry(&mut self, inp: &FrameInput, audio: &AudioEngine) {
        const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 ";
        if inp.menu_up {
            let cur = self.hs_chars[self.hs_cursor];
            let pos = ALPHABET.iter().position(|&c| c == cur).unwrap_or(0);
            self.hs_chars[self.hs_cursor] = ALPHABET[(pos + 1) % ALPHABET.len()];
            audio.play_vol(SoundId::Jump, 0.5);
        }
        if inp.menu_down {
            let cur = self.hs_chars[self.hs_cursor];
            let pos = ALPHABET.iter().position(|&c| c == cur).unwrap_or(0);
            self.hs_chars[self.hs_cursor] = ALPHABET[(pos + ALPHABET.len() - 1) % ALPHABET.len()];
            audio.play_vol(SoundId::Jump, 0.5);
        }
        if inp.menu_left && self.hs_cursor > 0 {
            self.hs_cursor -= 1;
            audio.play_vol(SoundId::Jump, 0.5);
        }
        if inp.menu_right && self.hs_cursor < 2 {
            self.hs_cursor += 1;
            audio.play_vol(SoundId::Jump, 0.5);
        }
        if inp.menu_confirm {
            if self.hs_cursor < 2 {
                self.hs_cursor += 1;
                audio.play_vol(SoundId::Jump, 0.6);
            } else {
                let initials = String::from_utf8_lossy(&self.hs_chars).to_string();
                self.highscores.insert(initials, self.hs_score, self.hs_stage);
                self.state = ScreenState::Title;
                self.build_stage_entities(1);
                audio.play(SoundId::Goal);
            }
        }
    }

    fn update_playing(&mut self, inp: &FrameInput, audio: &AudioEngine) {
        if inp.pause || inp.menu_back {
            self.pause_cursor = 0;
            self.state = ScreenState::Paused;
            audio.set_music_playing(false);
            audio.play_vol(SoundId::Jump, 0.5);
            return;
        }
        if inp.open_options {
            self.options_return_state = ScreenState::Playing;
            self.state = ScreenState::Options;
            audio.set_music_playing(false);
            audio.play_vol(SoundId::Jump, 0.5);
            return;
        }

        if self.turn_banner_timer > 0 {
            self.turn_banner_timer -= 1;
        }

        self.step_traffic_and_river();
        self.update_home_specials();
        self.update_popups();

        if self.frog.dead {
            self.frog.death_timer += 1;
            if self.frog.death_timer >= DEATH_FRAMES {
                self.finish_death(audio);
            }
            return;
        }

        self.time_left -= 1.0 / 60.0;
        if self.time_left <= 0.0 {
            self.time_left = 0.0;
            self.kill_frog(false, audio);
            return;
        }

        // Ambient original road/river audio clips
        if self.ambient_cd > 0 {
            self.ambient_cd -= 1;
        } else {
            self.ambient_cd = 280;
            let r = self.next_rand() % 3;
            if (9..=13).contains(&self.frog.row) {
                let id = match r {
                    0 => SoundId::CarPass,
                    1 => SoundId::Horn,
                    _ => SoundId::Siren,
                };
                audio.play_vol(id, 0.22);
            } else if (3..=7).contains(&self.frog.row) {
                audio.play_vol(if r == 0 { SoundId::Splash } else { SoundId::FrogAmbient }, 0.20);
            }
        }

        if let Some(dir) = inp.hop {
            if self.frog.hop_timer == 0 {
                self.start_hop(dir, audio);
            } else {
                self.frog.buffered_hop = Some(dir);
            }
        }

        if self.frog.hop_timer > 0 {
            self.frog.hop_timer -= 1;
            let t = 1.0 - (self.frog.hop_timer as f32) / (HOP_FRAMES as f32);
            self.frog.x = self.frog.hop_from_x + (self.frog.hop_to_x - self.frog.hop_from_x) * t;
            self.frog.y = self.frog.hop_from_y + (self.frog.hop_to_y - self.frog.hop_from_y) * t;
            if self.frog.hop_timer == 0 {
                self.on_hop_landed(audio);
                if !self.frog.dead && self.state == ScreenState::Playing {
                    if let Some(next_dir) = self.frog.buffered_hop.take() {
                        self.start_hop(next_dir, audio);
                    }
                }
            }
            return;
        }

        self.check_environment(audio);
    }

    pub fn start_hop(&mut self, dir: Dir, audio: &AudioEngine) {
        self.frog.dir = dir;
        let (dx, drow) = match dir {
            Dir::Up => (0.0, -1),
            Dir::Down => (0.0, 1),
            Dir::Left => (-16.0, 0),
            Dir::Right => (16.0, 0),
        };

        let target_row = self.frog.row + drow;
        if target_row > FROG_START_ROW || target_row < 2 {
            return;
        }
        let target_x = (self.frog.x + dx).clamp(0.0, (SCREEN_W as f32) - 16.0);
        if drow == 0 && (target_x - self.frog.x).abs() < 1.0 {
            return;
        }

        self.frog.hop_from_x = self.frog.x;
        self.frog.hop_from_y = self.frog.y;
        self.frog.hop_to_x = target_x;
        self.frog.hop_to_y = (target_row * CELL) as f32;
        self.frog.row = target_row;
        self.frog.hop_timer = HOP_FRAMES;
        audio.play(SoundId::Jump);
    }

    fn on_hop_landed(&mut self, audio: &AudioEngine) {
        if self.frog.row < self.frog.best_row && self.frog.row >= 3 {
            self.frog.best_row = self.frog.row;
            let pts = 10 * self.settings.difficulty.score_mult();
            self.add_score(pts, audio);
        }

        if self.frog.row == 2 {
            self.resolve_home_landing(audio);
            return;
        }

        self.check_environment(audio);
    }

    fn resolve_home_landing(&mut self, audio: &AudioEngine) {
        let center_x = self.frog.x + 8.0;
        let mut landed_bay: Option<usize> = None;
        for (idx, &bx) in HOME_BAY_X.iter().enumerate() {
            if center_x >= (bx as f32) - 4.0 && center_x <= (bx + 16) as f32 + 4.0 {
                landed_bay = Some(idx);
                break;
            }
        }

        let Some(bay) = landed_bay else {
            self.kill_frog(true, audio);
            return;
        };

        if self.cur_player().homes[bay] || self.gator_bay == Some(bay) {
            self.kill_frog(true, audio);
            return;
        }

        let mult = self.settings.difficulty.score_mult();
        let mut bonus = 50 * mult + (self.time_left.ceil() as u32) * 10 * mult;
        let mut got_special = false;
        if self.fly_bay == Some(bay) {
            bonus += 200 * mult;
            self.fly_bay = None;
            self.fly_timer = 200;
            got_special = true;
        }
        if self.frog.carrying_lady {
            bonus += 200 * mult;
            self.frog.carrying_lady = false;
            self.lady_frog.active = false;
            self.lady_frog.carried = false;
            got_special = true;
        }

        self.cur_player_mut().homes[bay] = true;
        self.add_score(bonus, audio);
        self.popups.push(ScorePopup {
            x: HOME_BAY_X[bay] + 8,
            y: 34,
            text: format!("+{bonus}"),
            color: if got_special { RGB_YELLOW } else { RGB_CYAN },
            timer: 75,
        });

        if self.cur_player().homes.iter().all(|&h| h) {
            let clear_bonus = 1_000 * mult;
            self.add_score(clear_bonus, audio);
            self.stage_clear_timer = STAGE_CLEAR_FRAMES;
            self.state = ScreenState::StageClear;
            audio.set_music_playing(false);
            audio.play(SoundId::LevelGoal);
        } else {
            audio.play(if got_special { SoundId::Bonus } else { SoundId::Goal });
            self.reset_frog_and_timer();
        }
    }

    fn check_environment(&mut self, audio: &AudioEngine) {
        let fx0 = self.frog.x + 3.0;
        let fx1 = self.frog.x + 13.0;
        let fcx = self.frog.x + 8.0;

        if (9..=13).contains(&self.frog.row) {
            for v in &self.vehicles {
                if v.row != self.frog.row {
                    continue;
                }
                let vx0 = v.x + 1.0;
                let vx1 = v.x + v.kind.width() - 1.0;
                if fx1 > vx0 && fx0 < vx1 {
                    self.kill_frog(false, audio);
                    return;
                }
            }
            return;
        }

        if self.frog.row == 8 && self.snake.active {
            let sx0 = self.snake.x + 3.0;
            let sx1 = self.snake.x + 29.0;
            if fx1 > sx0 && fx0 < sx1 {
                self.kill_frog(false, audio);
                return;
            }
            return;
        }

        if (3..=7).contains(&self.frog.row) {
            let mut riding_speed: Option<f32> = None;
            let mut eaten_by_croc = false;

            for (idx, obj) in self.river.iter().enumerate() {
                if obj.row != self.frog.row {
                    continue;
                }
                let ox0 = obj.x - 2.0;
                let ox1 = obj.x + obj.width() + 2.0;
                if fcx >= ox0 && fcx <= ox1 {
                    match obj.kind {
                        RiverKind::Log { .. } => {
                            riding_speed = Some(obj.speed);
                            if self.lady_frog.active
                                && !self.lady_frog.carried
                                && self.lady_frog.log_index == idx
                            {
                                let lx = obj.x + self.lady_frog.offset_x + 8.0;
                                if (fcx - lx).abs() < 12.0 {
                                    self.lady_frog.carried = true;
                                    self.frog.carrying_lady = true;
                                    audio.play(SoundId::Bonus);
                                    self.popups.push(ScorePopup {
                                        x: fcx as i32,
                                        y: self.frog.y as i32 - 4,
                                        text: "200".into(),
                                        color: RGB_MAGENTA,
                                        timer: 60,
                                    });
                                }
                            }
                            break;
                        }
                        RiverKind::Turtle { .. } => {
                            if obj.turtle_dive_state(self.tick) != TurtleDiveState::Submerged {
                                riding_speed = Some(obj.speed);
                                break;
                            }
                        }
                        RiverKind::Crocodile { .. } => {
                            if obj.croc_mouth_open(self.tick) {
                                let head_hit = if obj.speed >= 0.0 {
                                    fcx >= obj.x + 32.0
                                } else {
                                    fcx <= obj.x + 16.0
                                };
                                if head_hit {
                                    eaten_by_croc = true;
                                    break;
                                }
                            }
                            riding_speed = Some(obj.speed);
                            break;
                        }
                    }
                }
            }

            if eaten_by_croc {
                self.kill_frog(true, audio);
                return;
            }

            if let Some(spd) = riding_speed {
                self.frog.x += spd;
                if self.frog.x < -10.0 || self.frog.x > (SCREEN_W as f32) - 6.0 {
                    self.kill_frog(true, audio);
                }
            } else {
                self.kill_frog(true, audio);
            }
        }
    }

    fn kill_frog(&mut self, is_water: bool, audio: &AudioEngine) {
        if self.frog.dead {
            return;
        }
        self.frog.dead = true;
        self.frog.death_is_water = is_water;
        self.frog.death_timer = 0;
        self.frog.buffered_hop = None;
        if self.frog.carrying_lady {
            self.frog.carrying_lady = false;
            self.lady_frog.carried = false;
            self.lady_frog.active = false;
        }
        audio.play(if is_water { SoundId::WaterSplash } else { SoundId::FrogDie });
    }

    fn finish_death(&mut self, audio: &AudioEngine) {
        let p = self.cur_player_mut();
        p.lives = p.lives.saturating_sub(1);

        if self.num_players == 2 {
            let other = 1 - self.active_player;
            if self.players[other].lives > 0 {
                self.active_player = other;
                self.turn_banner_timer = 90;
                let stg = self.cur_player().stage;
                self.build_stage_entities(stg);
                self.reset_frog_and_timer();
                return;
            }
        }

        if self.cur_player().lives == 0 {
            self.state = ScreenState::GameOver;
            self.game_over_timer = 90;
            audio.set_music_playing(false);
        } else {
            self.reset_frog_and_timer();
        }
    }

    fn add_score(&mut self, pts: u32, audio: &AudioEngine) {
        let p = self.cur_player_mut();
        p.score = p.score.saturating_add(pts);
        if !p.extra_life_awarded && p.score >= EXTRA_LIFE_SCORE {
            p.extra_life_awarded = true;
            p.lives = (p.lives + 1).min(9);
            audio.play(SoundId::Bonus);
            self.popups.push(ScorePopup {
                x: (SCREEN_W / 2) as i32,
                y: 120,
                text: "1-UP".into(),
                color: RGB_GREEN,
                timer: 90,
            });
        }
    }

    fn step_traffic_and_river(&mut self) {
        let wrap_max = (SCREEN_W as f32) + 64.0;

        for v in &mut self.vehicles {
            v.x += v.speed;
            let w = v.kind.width();
            if v.speed > 0.0 && v.x > wrap_max {
                v.x = -w - 24.0;
            } else if v.speed < 0.0 && v.x + w < -32.0 {
                v.x = (SCREEN_W as f32) + 32.0;
            }
        }

        for r in &mut self.river {
            r.x += r.speed;
            let w = r.width();
            if r.speed > 0.0 && r.x > wrap_max {
                r.x = -w - 18.0;
            } else if r.speed < 0.0 && r.x + w < -48.0 {
                r.x = (SCREEN_W as f32) + 28.0;
            }
        }

        if self.snake.active {
            self.snake.x += self.snake.speed;
            if self.snake.x >= (SCREEN_W as f32) - 36.0 && self.snake.speed > 0.0 {
                self.snake.speed = -self.snake.speed;
            } else if self.snake.x <= 4.0 && self.snake.speed < 0.0 {
                self.snake.speed = -self.snake.speed;
            }
        }
    }

    fn update_home_specials(&mut self) {
        if self.fly_timer > 0 {
            self.fly_timer -= 1;
        } else if self.fly_bay.is_some() {
            self.fly_bay = None;
            self.fly_timer = 200;
        } else {
            let empty: Vec<usize> = (0..5)
                .filter(|&i| !self.cur_player().homes[i] && self.gator_bay != Some(i))
                .collect();
            if !empty.is_empty() {
                let pick = (self.next_rand() as usize) % empty.len();
                self.fly_bay = Some(empty[pick]);
                self.fly_timer = 320;
            } else {
                self.fly_timer = 120;
            }
        }

        let allow_gator = self.cur_player().stage >= 2 || self.settings.difficulty == Difficulty::Hard;
        if allow_gator {
            if self.gator_timer > 0 {
                self.gator_timer -= 1;
            } else if self.gator_bay.is_some() {
                self.gator_bay = None;
                self.gator_timer = 260;
            } else {
                let empty: Vec<usize> = (0..5)
                    .filter(|&i| !self.cur_player().homes[i] && self.fly_bay != Some(i))
                    .collect();
                if !empty.is_empty() {
                    let pick = (self.next_rand() as usize) % empty.len();
                    self.gator_bay = Some(empty[pick]);
                    self.gator_timer = 210;
                } else {
                    self.gator_timer = 120;
                }
            }
        } else {
            self.gator_bay = None;
        }
    }

    fn update_popups(&mut self) {
        for p in &mut self.popups {
            if p.timer > 0 {
                p.timer -= 1;
                if p.timer % 4 == 0 {
                    p.y -= 1;
                }
            }
        }
        self.popups.retain(|p| p.timer > 0);
    }

    // ========================================================================
    // RENDERING (100% VERBATIM 1981 KONAMI ROM TILES & PALETTES)
    // ========================================================================

    pub fn render(&self, fb: &mut Framebuffer) {
        fb.draw_playfield_bg();
        self.render_entities(fb);
        self.render_hud(fb);

        match self.state {
            ScreenState::Title => self.render_title_overlay(fb),
            ScreenState::Playing => {
                self.render_frog_and_popups(fb);
                if self.turn_banner_timer > 0 {
                    fb.fill_rect(28, 108, 168, 22, RGB_BLACK);
                    fb.draw_rect_outline(28, 108, 168, 22, RGB_YELLOW);
                    fb.draw_text_centered(
                        112,
                        115,
                        &format!("PLAYER {} READY", self.active_player + 1),
                        RGB_YELLOW,
                    );
                }
            }
            ScreenState::StageClear => {
                self.render_popups(fb);
                fb.fill_rect(20, 98, 184, 42, RGB_BLACK);
                fb.draw_rect_outline(20, 98, 184, 42, RGB_GREEN);
                fb.draw_text_centered(
                    112,
                    106,
                    &format!("STAGE {} CLEAR", self.cur_player().stage),
                    RGB_YELLOW,
                );
                let bonus = 1_000 * self.settings.difficulty.score_mult();
                fb.draw_text_centered(112, 122, &format!("BONUS +{bonus}"), RGB_CYAN);
            }
            ScreenState::Paused => {
                self.render_frog_and_popups(fb);
                self.render_pause_overlay(fb);
            }
            ScreenState::Options => self.render_options_overlay(fb),
            ScreenState::GameOver => {
                fb.fill_rect(36, 98, 152, 42, RGB_BLACK);
                fb.draw_rect_outline(36, 98, 152, 42, RGB_RED);
                fb.draw_text_centered(112, 106, "GAME OVER", RGB_RED);
                if (self.tick / 24) % 2 == 0 {
                    fb.draw_text_centered(112, 122, "PRESS ENTER", RGB_YELLOW);
                }
            }
            ScreenState::HighScoreEntry => self.render_highscore_entry(fb),
        }
    }

    fn render_entities(&self, fb: &mut Framebuffer) {
        // Home bays: ROM Frog at Home (`6C`/`FC`), ROM Bonus Fly (`2C`), or ROM Alligator head (`D0`)
        for (i, &bx) in HOME_BAY_X.iter().enumerate() {
            if self.cur_player().homes[i] {
                let base = if (self.tick / 24) % 2 == 0 { 0x6C } else { 0xFC };
                fb.draw_sprite_base(base, bx, 32, &PAL_HOME_FROG, false, false);
            } else if self.fly_bay == Some(i) {
                fb.draw_sprite_base(0x2C, bx, 32, &PAL_FLY, false, false);
            } else if self.gator_bay == Some(i) {
                fb.draw_sprite_base(0xD0, bx, 32, &PAL_LOG, false, false);
            }
        }

        // River platforms (ROM Logs, ROM Turtles, ROM Alligator, ROM Lady Frog)
        for (idx, obj) in self.river.iter().enumerate() {
            let x = obj.x.round() as i32;
            let y = obj.row * CELL;
            match obj.kind {
                RiverKind::Log { segments } => {
                    // Left cap (`54`), middle segments (`58`), right cap (`5C`)
                    fb.draw_sprite_base(0x54, x, y, &PAL_LOG, false, false);
                    for s in 1..segments.saturating_sub(1) {
                        fb.draw_sprite_base(0x58, x + (s as i32) * 16, y, &PAL_LOG, false, false);
                    }
                    fb.draw_sprite_base(
                        0x5C,
                        x + ((segments - 1) as i32) * 16,
                        y,
                        &PAL_LOG,
                        false,
                        false,
                    );
                    if self.lady_frog.active
                        && !self.lady_frog.carried
                        && self.lady_frog.log_index == idx
                    {
                        fb.draw_sprite_base(
                            0x84,
                            x + self.lady_frog.offset_x as i32,
                            y,
                            &PAL_LADY_FROG,
                            true,
                            false,
                        );
                    }
                }
                RiverKind::Turtle { count, .. } => {
                    let ds = obj.turtle_dive_state(self.tick);
                    let flip = obj.speed > 0.0;
                    for i in 0..count {
                        let tx = x + (i as i32) * 16;
                        match ds {
                            TurtleDiveState::Surface => {
                                let tiles = match (self.tick / 14) % 3 {
                                    0 => [0x36, 0x38, 0x37, 0x35],
                                    1 => [0x3A, 0x3C, 0x3B, 0x39],
                                    _ => [0x3E, 0x3C, 0x3F, 0x3D],
                                };
                                fb.draw_sprite_2x2(tiles, tx, y, &PAL_TURTLE, flip, false);
                            }
                            TurtleDiveState::Dive1 => {
                                fb.draw_sprite_base(0x94, tx, y, &PAL_SINK, flip, false);
                            }
                            TurtleDiveState::Dive2 => {
                                fb.draw_sprite_base(0x98, tx, y, &PAL_SINK, flip, false);
                            }
                            TurtleDiveState::Submerged => {}
                        }
                    }
                }
                RiverKind::Crocodile { .. } => {
                    let open = obj.croc_mouth_open(self.tick);
                    let head = if open { 0xD0 } else { 0x68 };
                    if obj.speed >= 0.0 {
                        fb.draw_sprite_base(0xC8, x, y, &PAL_LOG, false, false);
                        fb.draw_sprite_base(0xCC, x + 16, y, &PAL_LOG, false, false);
                        fb.draw_sprite_base(head, x + 32, y, &PAL_LOG, false, false);
                    } else {
                        fb.draw_sprite_base(head, x, y, &PAL_LOG, true, false);
                        fb.draw_sprite_base(0xCC, x + 16, y, &PAL_LOG, true, false);
                        fb.draw_sprite_base(0xC8, x + 32, y, &PAL_LOG, true, false);
                    }
                }
            }
        }

        // Patrolling Median Snake (ROM 3-frame 32×16 slither)
        if self.snake.active {
            let sx = self.snake.x.round() as i32;
            let sy = 8 * CELL;
            let (head, tail) = match (self.tick / 10) % 3 {
                0 => (0xB0, 0xB4),
                1 => (0xB8, 0xBC),
                _ => (0xC0, 0xC4),
            };
            if self.snake.speed < 0.0 {
                fb.draw_sprite_base(head, sx, sy, &PAL_SNAKE, false, false);
                fb.draw_sprite_base(tail, sx + 16, sy, &PAL_SNAKE, false, false);
            } else {
                fb.draw_sprite_base(tail, sx, sy, &PAL_SNAKE, true, false);
                fb.draw_sprite_base(head, sx + 16, sy, &PAL_SNAKE, true, false);
            }
        }

        // Highway Vehicles (all 5 authentic ROM vehicles!)
        for v in &self.vehicles {
            let vx = v.x.round() as i32;
            let vy = v.row * CELL;
            let right = v.speed > 0.0;
            match v.kind {
                VehicleKind::Car1 => fb.draw_sprite_base(0x50, vx, vy, &PAL_CAR1, right, false),
                VehicleKind::Dozer => fb.draw_sprite_base(0xA4, vx, vy, &PAL_VEH, !right, false),
                VehicleKind::Car2 => fb.draw_sprite_base(0x30, vx, vy, &PAL_CAR2, right, false),
                VehicleKind::Car3 => fb.draw_sprite_base(0xA0, vx, vy, &PAL_VEH, !right, false),
                VehicleKind::Truck => {
                    if !right {
                        fb.draw_sprite_base(0xA8, vx, vy, &PAL_VEH, false, false);
                        fb.draw_sprite_base(0xAC, vx + 16, vy, &PAL_VEH, false, false);
                    } else {
                        fb.draw_sprite_base(0xAC, vx, vy, &PAL_VEH, true, false);
                        fb.draw_sprite_base(0xA8, vx + 16, vy, &PAL_VEH, true, false);
                    }
                }
            }
        }
    }

    fn render_frog_and_popups(&self, fb: &mut Framebuffer) {
        let fx = self.frog.x.round() as i32;
        let fy = self.frog.y.round() as i32;

        if self.frog.dead {
            if self.frog.death_is_water {
                match self.frog.death_timer {
                    0..=10 => fb.draw_sprite_base(0x88, fx, fy, &PAL_SINK, false, false),
                    11..=21 => fb.draw_sprite_base(0x8C, fx, fy, &PAL_SINK, false, false),
                    22..=32 => fb.draw_sprite_base(0x90, fx, fy, &PAL_SINK, false, false),
                    _ => fb.draw_sprite_base(0xF0, fx, fy, &PAL_DEATH, false, false),
                }
            } else {
                match self.frog.death_timer {
                    0..=10 => fb.draw_sprite_base(0xE4, fx, fy, &PAL_DEATH, false, false),
                    11..=21 => fb.draw_sprite_base(0xE8, fx, fy, &PAL_DEATH, false, false),
                    22..=32 => fb.draw_sprite_base(0xEC, fx, fy, &PAL_DEATH, false, false),
                    _ => fb.draw_sprite_base(0xF0, fx, fy, &PAL_DEATH, false, false),
                }
            }
        } else {
            let pal = if self.frog.carrying_lady { &PAL_LADY_FROG } else { &PAL_FROG };
            let jump_stage = if self.frog.hop_timer == 0 {
                0
            } else if self.frog.hop_timer >= 3 {
                1
            } else {
                2
            };
            match self.frog.dir {
                Dir::Up => {
                    let base = match jump_stage { 0 => 0x78, 1 => 0x74, _ => 0x70 };
                    fb.draw_sprite_base(base, fx, fy, pal, false, false);
                }
                Dir::Down => {
                    let base = match jump_stage { 0 => 0x78, 1 => 0x74, _ => 0x70 };
                    fb.draw_sprite_base(base, fx, fy, pal, false, true);
                }
                Dir::Left => {
                    let base = match jump_stage { 0 => 0x84, 1 => 0x80, _ => 0x7C };
                    fb.draw_sprite_base(base, fx, fy, pal, false, false);
                }
                Dir::Right => {
                    let base = match jump_stage { 0 => 0x84, 1 => 0x80, _ => 0x7C };
                    fb.draw_sprite_base(base, fx, fy, pal, true, false);
                }
            }
        }
        self.render_popups(fb);
    }

    fn render_popups(&self, fb: &mut Framebuffer) {
        for p in &self.popups {
            fb.draw_text_centered(p.x, p.y, &p.text, p.color);
        }
    }

    fn render_hud(&self, fb: &mut Framebuffer) {
        let hi = self
            .highscores
            .top_score()
            .max(self.players[0].score)
            .max(self.players[1].score);

        // Authentic Top HUD (y = 0..24) using 1981 Konami 8×8 ROM font
        fb.draw_text(8, 2, "1-UP", RGB_WHITE);
        fb.draw_text(8, 12, &format!("{:05}", self.players[0].score), RGB_RED);

        fb.draw_text_centered(112, 2, "HI-SCORE", RGB_WHITE);
        fb.draw_text_centered(112, 12, &format!("{:05}", hi), RGB_RED);

        if self.num_players == 2 {
            fb.draw_text(184, 2, "2-UP", RGB_WHITE);
            fb.draw_text(176, 12, &format!("{:05}", self.players[1].score), RGB_RED);
        } else {
            fb.draw_text(176, 2, "STAGE", RGB_WHITE);
            fb.draw_text(192, 12, &format!("{:02}", self.cur_player().stage), RGB_YELLOW);
        }

        // Bottom HUD: ROM mini-frog lives (`0x4C`), ROM stage flags (`0x4D`), and ROM TIME bar (`0x0C..0x0F`)
        let lives = self.cur_player().lives.saturating_sub(1).min(6);
        for i in 0..lives {
            fb.draw_tile(0x4C, 4 + (i as i32) * 8, 240, &PAL_FROG, false, false);
        }

        let flags = self.cur_player().stage.min(6);
        for i in 0..flags {
            fb.draw_tile(0x4D, 4 + (i as i32) * 8, 248, &PAL_FROG, false, false);
        }

        // Shrinking TIME bar using ROM block tiles `0x0C..0x0F`
        let frac = (self.time_left / self.time_max).clamp(0.0, 1.0);
        let bar_px = (96.0 * frac).round() as i32;
        let bar_col = if frac < 0.22 {
            RGB_RED
        } else if frac < 0.45 {
            RGB_YELLOW
        } else {
            RGB_GREEN
        };
        let bar_right = 188;
        if bar_px > 0 {
            let full_tiles = bar_px / 8;
            let rem = bar_px % 8;
            let pal = [0, bar_col, bar_col, bar_col];
            for t in 0..full_tiles {
                fb.draw_tile(0x0C, bar_right - (t + 1) * 8, 248, &pal, false, false);
            }
            if rem > 0 {
                let partial_tid = if rem >= 6 { 0x0D } else if rem >= 4 { 0x0E } else { 0x0F };
                fb.draw_tile(partial_tid, bar_right - (full_tiles + 1) * 8, 248, &pal, false, false);
            }
        }
        fb.draw_text(192, 248, "TIME", RGB_YELLOW);
    }

    fn render_title_overlay(&self, fb: &mut Framebuffer) {
        fb.dim_rect(8, 26, 208, 210);
        fb.draw_rect_outline(8, 26, 208, 210, RGB_GREEN);

        // Authentic 16×16 ROM F-R-O-G-G-E-R splash screen letters!
        fb.draw_frogger_logo(34);
        fb.draw_text_centered(112, 56, "1981 KONAMI", RGB_YELLOW);

        let items = ["1 PLAYER", "2 PLAYERS", "OPTIONS"];
        for (i, label) in items.iter().enumerate() {
            let y = 74 + (i as i32) * 14;
            let sel = i == self.title_cursor;
            if sel {
                fb.draw_text(44, y, ">", RGB_YELLOW);
            }
            fb.draw_text_centered(112, y, label, if sel { RGB_YELLOW } else { RGB_WHITE });
        }

        // Authentic ROM sprite score legend
        fb.draw_text_centered(112, 122, "- POINT TABLE -", RGB_CYAN);
        fb.draw_sprite_base(0x6C, 22, 134, &PAL_HOME_FROG, false, false);
        fb.draw_text(44, 138, "HOME BAY   50", RGB_WHITE);
        fb.draw_sprite_base(0x2C, 22, 152, &PAL_FLY, false, false);
        fb.draw_text(44, 156, "FLY BONUS 200", RGB_YELLOW);
        fb.draw_sprite_base(0x84, 22, 170, &PAL_LADY_FROG, true, false);
        fb.draw_text(44, 174, "LADY FROG 200", RGB_MAGENTA);

        // Top 3 Hall of Fame
        fb.draw_text_centered(112, 192, "HIGH SCORES", RGB_YELLOW);
        for (i, e) in self.highscores.entries.iter().take(3).enumerate() {
            let y = 204 + (i as i32) * 10;
            fb.draw_text_centered(
                112,
                y,
                &format!("{} {} {:05} S{}", i + 1, e.initials, e.score, e.stage),
                if i == 0 { RGB_YELLOW } else { RGB_GREY },
            );
        }
    }

    fn render_pause_overlay(&self, fb: &mut Framebuffer) {
        fb.fill_rect(36, 84, 152, 74, RGB_BLACK);
        fb.draw_rect_outline(36, 84, 152, 74, RGB_YELLOW);
        fb.draw_text_centered(112, 92, "PAUSED", RGB_YELLOW);

        let items = ["RESUME", "OPTIONS", "QUIT TO TITLE"];
        for (i, label) in items.iter().enumerate() {
            let y = 112 + (i as i32) * 14;
            let sel = i == self.pause_cursor;
            if sel {
                fb.draw_text(44, y, ">", RGB_YELLOW);
            }
            fb.draw_text_centered(112, y, label, if sel { RGB_YELLOW } else { RGB_WHITE });
        }
    }

    fn render_options_overlay(&self, fb: &mut Framebuffer) {
        fb.dim_rect(8, 34, 208, 188);
        fb.draw_rect_outline(8, 34, 208, 188, RGB_CYAN);
        fb.draw_text_centered(112, 44, "OPTIONS", RGB_CYAN);

        let vol_pct = (self.settings.audio_volume * 100.0).round() as u32;
        let rows = [
            format!("DIFFICULTY:{}", self.settings.difficulty.label()),
            format!("LIVES:     {}", self.settings.starting_lives),
            format!("SCANLINES: {}", if self.settings.scanlines { "ON" } else { "OFF" }),
            format!("FULLSCREEN:{}", if self.settings.fullscreen { "ON" } else { "OFF" }),
            format!("MUSIC:     {}", if self.settings.music_enabled { "ON" } else { "OFF" }),
            format!("VOLUME:    {}%", vol_pct),
            format!("MUTE AUDIO:{}", if self.settings.muted { "ON" } else { "OFF" }),
            "BACK".to_string(),
        ];

        for (i, text) in rows.iter().enumerate() {
            let y = 66 + (i as i32) * 16;
            let sel = i == self.options_cursor;
            if sel {
                fb.draw_text(16, y, ">", RGB_YELLOW);
            }
            fb.draw_text(28, y, text, if sel { RGB_YELLOW } else { RGB_WHITE });
        }

        fb.draw_text_centered(112, 206, "LEFT/RIGHT CHANGE", RGB_GREY);
    }

    fn render_highscore_entry(&self, fb: &mut Framebuffer) {
        fb.fill_rect(18, 68, 188, 110, RGB_BLACK);
        fb.draw_rect_outline(18, 68, 188, 110, RGB_YELLOW);
        fb.draw_text_centered(112, 78, "NEW HIGH SCORE", RGB_YELLOW);
        fb.draw_text_centered(
            112,
            92,
            &format!("SCORE {:05} S{}", self.hs_score, self.hs_stage),
            RGB_CYAN,
        );
        fb.draw_text_centered(112, 108, "ENTER INITIALS", RGB_WHITE);

        for i in 0..3 {
            let cx = 88 + (i as i32) * 24;
            let ch = [self.hs_chars[i]];
            let s = std::str::from_utf8(&ch).unwrap_or("A");
            let col = if i == self.hs_cursor { RGB_YELLOW } else { RGB_WHITE };
            fb.draw_text_centered(cx, 126, s, col);
            if i == self.hs_cursor {
                fb.fill_rect(cx - 5, 136, 10, 2, RGB_YELLOW);
            }
        }

        fb.draw_text_centered(112, 156, "UP/DOWN ENTER", RGB_GREY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_game() -> (Game, AudioEngine) {
        let mut settings = UserSettings::default();
        settings.difficulty = Difficulty::Normal;
        settings.starting_lives = 3;
        let audio = AudioEngine::new_silent();
        let mut game = Game::new(settings);
        game.start_game(1, 1, &audio);
        (game, audio)
    }

    #[test]
    fn frog_hops_forward_and_scores() {
        let (mut game, audio) = test_game();
        let mut fb = Framebuffer::new();
        let inp = FrameInput { hop: Some(Dir::Up), ..Default::default() };
        game.update(&inp, &audio, &mut fb);
        assert_eq!(game.frog.row, 13);
        let empty = FrameInput::default();
        for _ in 0..HOP_FRAMES {
            game.update(&empty, &audio, &mut fb);
        }
        assert_eq!(game.frog.hop_timer, 0);
        assert_eq!(game.cur_player().score, 10);
    }

    #[test]
    fn frog_drowns_in_open_river() {
        let (mut game, audio) = test_game();
        let mut fb = Framebuffer::new();
        game.river.clear();
        game.frog.row = 6;
        game.frog.y = (6 * CELL) as f32;
        game.update(&FrameInput::default(), &audio, &mut fb);
        assert!(game.frog.dead);
        assert!(game.frog.death_is_water);
    }

    #[test]
    fn frog_rides_log_safely() {
        let (mut game, audio) = test_game();
        let mut fb = Framebuffer::new();
        game.river.clear();
        game.river.push(RiverObj {
            x: 90.0,
            row: 6,
            speed: 1.0,
            kind: RiverKind::Log { segments: 4 },
        });
        game.frog.x = 104.0;
        game.frog.row = 6;
        game.frog.y = (6 * CELL) as f32;
        game.update(&FrameInput::default(), &audio, &mut fb);
        assert!(!game.frog.dead);
        assert!((game.frog.x - 105.0).abs() < 0.01);
    }

    #[test]
    fn frog_hits_vehicle_and_dies() {
        let (mut game, audio) = test_game();
        let mut fb = Framebuffer::new();
        game.vehicles.clear();
        game.vehicles.push(Vehicle {
            x: 104.0,
            row: 13,
            speed: 0.0,
            kind: VehicleKind::Car1,
        });
        game.frog.x = 104.0;
        game.frog.row = 13;
        game.frog.y = (13 * CELL) as f32;
        game.update(&FrameInput::default(), &audio, &mut fb);
        assert!(game.frog.dead);
        assert!(!game.frog.death_is_water);
    }

    #[test]
    fn docking_all_five_homes_clears_stage() {
        let (mut game, audio) = test_game();
        let mut fb = Framebuffer::new();
        game.cur_player_mut().homes = [true, true, true, true, false];
        game.fly_bay = Some(4);
        game.gator_bay = None;
        game.frog.x = HOME_BAY_X[4] as f32;
        game.frog.row = 3;
        game.frog.y = (3 * CELL) as f32;
        game.start_hop(Dir::Up, &audio);
        let empty = FrameInput::default();
        for _ in 0..HOP_FRAMES {
            game.update(&empty, &audio, &mut fb);
        }
        assert_eq!(game.state, ScreenState::StageClear);
        assert!(game.cur_player().score >= 1_250);
    }

    #[test]
    fn original_audio_mixer_plays_jump_sample() {
        let mut mixer = crate::audio::FroggerAudioMixer::new(44_100.0);
        mixer.play(SoundId::Jump, 0.9);
        let mut peak = 0.0f32;
        for _ in 0..4000 {
            peak = peak.max(mixer.next_sample().abs());
        }
        assert!(peak > 0.05);
    }
}
