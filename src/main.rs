//! Frogger (1981 Konami Arcade) — faithful native cross-platform Rust recreation.
//!
//! Uses the lightweight native stack (`winit` + `softbuffer` + `cpal`):
//! - Authentic `224 × 256` vertical arcade CRT renderer decoding all 256 8×8 2bpp tiles
//!   directly from the verbatim 4,096-byte 1981 Konami Graphics ROM (`assets/gfx_rom.bin`)
//! - Original Frogger audio samples (`assets/audio_bank.bin`) mixed over `cpal`
//! - 1-Player & 2-Player alternating play, Gamepad support, persistent Options & Hall of Fame

mod assets;
mod audio;
mod game;
mod gamepad;
mod highscores;
mod input;
mod settings;
mod video;

use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::PhysicalKey;
use winit::window::{Fullscreen, Window, WindowId};

use crate::audio::AudioEngine;
use crate::game::{Game, ScreenState};
use crate::input::{FrameInput, InputState};
use crate::settings::{Difficulty, UserSettings};
use crate::video::{Framebuffer, SCREEN_H, SCREEN_W};

/// Crisp 3× vertical arcade CRT window (`672 × 768`).
const DEFAULT_WIN_W: u32 = (SCREEN_W as u32) * 3;
const DEFAULT_WIN_H: u32 = (SCREEN_H as u32) * 3;

/// Authentic 60 Hz arcade cadence (16.6667 ms/frame).
const FRAME_DURATION: Duration = Duration::from_nanos(16_666_667);

struct CliOpts {
    start_stage: Option<u32>,
    difficulty: Option<Difficulty>,
    num_players: Option<usize>,
    no_scanlines: bool,
    screenshot: Option<String>,
    screenshot_title: Option<String>,
    screenshot_options: Option<String>,
}

impl CliOpts {
    fn parse() -> Self {
        let mut opts = Self {
            start_stage: None,
            difficulty: None,
            num_players: None,
            no_scanlines: false,
            screenshot: None,
            screenshot_title: None,
            screenshot_options: None,
        };
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--stage" | "--level" => {
                    if let Some(v) = args.next().and_then(|s| s.parse::<u32>().ok()) {
                        opts.start_stage = Some(v.max(1));
                    }
                }
                "--difficulty" => {
                    if let Some(d) = args.next() {
                        opts.difficulty = Some(Difficulty::from_label(&d));
                    }
                }
                "--2p" => opts.num_players = Some(2),
                "--no-scanlines" => opts.no_scanlines = true,
                "--screenshot" => opts.screenshot = args.next(),
                "--screenshot-title" => opts.screenshot_title = args.next(),
                "--screenshot-options" => opts.screenshot_options = args.next(),
                "--help" | "-h" => {
                    println!("Frogger (1981 Konami Arcade — Native Rust Recreation)");
                    println!("  --stage N               Start directly at Stage N");
                    println!("  --difficulty LEVEL      easy | normal | hard");
                    println!("  --2p                    Start directly in 2-player alternating mode");
                    println!("  --no-scanlines          Disable CRT scanlines");
                    println!("  --screenshot PATH       Render gameplay screenshot to PPM and exit");
                    println!("  --screenshot-title P    Render title screen screenshot to PPM and exit");
                    println!("  --screenshot-options P  Render options menu screenshot to PPM and exit");
                    std::process::exit(0);
                }
                _ => {}
            }
        }
        opts
    }
}

struct App {
    fb: Framebuffer,
    game: Game,
    input: InputState,
    audio: AudioEngine,
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    last_time: Instant,
    accumulator: Duration,
    applied_fullscreen: bool,
    cached_draw_w: usize,
    sx_lut: Vec<usize>,
}

impl App {
    fn new(opts: &CliOpts) -> Self {
        let mut settings = UserSettings::load();
        if opts.no_scanlines {
            settings.scanlines = false;
        }
        if let Some(d) = opts.difficulty {
            settings.difficulty = d;
        }
        let mut fb = Framebuffer::new();
        fb.scanlines = settings.scanlines;

        let audio = AudioEngine::new();
        audio.set_volume(settings.audio_volume);
        audio.set_muted(settings.muted);
        audio.set_music_enabled(settings.music_enabled);

        let mut game = Game::new(settings);
        if opts.start_stage.is_some() || opts.num_players.is_some() {
            game.start_game(
                opts.num_players.unwrap_or(1),
                opts.start_stage.unwrap_or(1),
                &audio,
            );
        }

        Self {
            fb,
            game,
            input: InputState::new(),
            audio,
            window: None,
            surface: None,
            last_time: Instant::now(),
            accumulator: Duration::ZERO,
            applied_fullscreen: false,
            cached_draw_w: 0,
            sx_lut: Vec::new(),
        }
    }

    fn sync_fullscreen(&mut self) {
        if self.applied_fullscreen != self.game.wants_fullscreen {
            if let Some(ref win) = self.window {
                win.set_fullscreen(if self.game.wants_fullscreen {
                    Some(Fullscreen::Borderless(None))
                } else {
                    None
                });
                self.applied_fullscreen = self.game.wants_fullscreen;
            }
        }
    }

    fn present(&mut self) {
        let (Some(win), Some(surface)) = (&self.window, &mut self.surface) else {
            return;
        };
        let size = win.inner_size();
        let win_w = size.width as usize;
        let win_h = size.height as usize;
        if win_w == 0 || win_h == 0 {
            return;
        }
        let (Some(nz_w), Some(nz_h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
        else {
            return;
        };
        if surface.resize(nz_w, nz_h).is_err() {
            return;
        }

        let scale_w = win_w as f64 / SCREEN_W as f64;
        let scale_h = win_h as f64 / SCREEN_H as f64;
        let scale = scale_w.min(scale_h);
        let draw_w = ((SCREEN_W as f64 * scale).round() as usize).clamp(1, win_w);
        let draw_h = ((SCREEN_H as f64 * scale).round() as usize).clamp(1, win_h);
        let off_x = (win_w - draw_w) / 2;
        let off_y = (win_h - draw_h) / 2;

        if self.cached_draw_w != draw_w {
            self.cached_draw_w = draw_w;
            self.sx_lut = (0..draw_w).map(|dx| (dx * SCREEN_W) / draw_w).collect();
        }

        let Ok(mut buf) = surface.buffer_mut() else {
            return;
        };

        if off_y > 0 {
            buf[..off_y * win_w].fill(0);
            buf[(off_y + draw_h) * win_w..].fill(0);
        }

        let scanlines = self.fb.scanlines && draw_h >= SCREEN_H * 2;
        for dy in 0..draw_h {
            let sy = (dy * SCREEN_H) / draw_h;
            let src_row = sy * SCREEN_W;
            let dst_row = (off_y + dy) * win_w;
            if off_x > 0 {
                buf[dst_row..dst_row + off_x].fill(0);
                buf[dst_row + off_x + draw_w..dst_row + win_w].fill(0);
            }
            let dim = scanlines && (dy % 3 == 2);
            if dim {
                for (dx, &sx) in self.sx_lut.iter().enumerate() {
                    let c = self.fb.pixels[src_row + sx];
                    let r = (((c >> 16) & 0xFF) * 3) >> 2;
                    let g = (((c >> 8) & 0xFF) * 3) >> 2;
                    let b = ((c & 0xFF) * 3) >> 2;
                    buf[dst_row + off_x + dx] = (r << 16) | (g << 8) | b;
                }
            } else {
                for (dx, &sx) in self.sx_lut.iter().enumerate() {
                    buf[dst_row + off_x + dx] = self.fb.pixels[src_row + sx];
                }
            }
        }
        let _ = buf.present();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("FROGGER (1981 Konami Arcade)")
            .with_inner_size(LogicalSize::new(DEFAULT_WIN_W, DEFAULT_WIN_H));
        let win = Rc::new(event_loop.create_window(attrs).expect("create window"));
        let ctx = softbuffer::Context::new(Rc::clone(&win)).expect("softbuffer context");
        let surface = softbuffer::Surface::new(&ctx, Rc::clone(&win)).expect("softbuffer surface");
        self.window = Some(win);
        self.surface = Some(surface);
        self.sync_fullscreen();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        state,
                        repeat,
                        ..
                    },
                ..
            } => {
                self.input.handle_key(code, state, repeat);
                if state == ElementState::Pressed
                    && code == winit::keyboard::KeyCode::Escape
                    && self.game.state == ScreenState::Title
                {
                    event_loop.exit();
                }
            }
            WindowEvent::RedrawRequested => {
                self.present();
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        let elapsed = now.saturating_duration_since(self.last_time);
        self.last_time = now;
        self.accumulator += elapsed.min(Duration::from_millis(100));

        let mut stepped = false;
        while self.accumulator >= FRAME_DURATION {
            self.accumulator -= FRAME_DURATION;
            let frame_inp = self.input.poll_frame();
            self.game.update(&frame_inp, &self.audio, &mut self.fb);
            stepped = true;
        }

        if stepped {
            self.sync_fullscreen();
            self.game.render(&mut self.fb);
            if let Some(ref win) = self.window {
                win.request_redraw();
            }
        }

        event_loop.set_control_flow(ControlFlow::WaitUntil(now + Duration::from_millis(2)));
    }
}

fn run_headless_screenshots(opts: &CliOpts) -> bool {
    let any = opts.screenshot.is_some()
        || opts.screenshot_title.is_some()
        || opts.screenshot_options.is_some();
    if !any {
        return false;
    }

    let mut settings = UserSettings::default();
    if let Some(d) = opts.difficulty {
        settings.difficulty = d;
    }
    let audio = AudioEngine::new_silent();
    let mut fb = Framebuffer::new();
    let mut game = Game::new(settings);
    let empty_inp = FrameInput::default();

    if let Some(ref path) = opts.screenshot_title {
        for _ in 0..30 {
            game.update(&empty_inp, &audio, &mut fb);
        }
        game.render(&mut fb);
        fb.save_ppm(path).expect("save title screenshot");
        println!("Saved title screenshot to {path}");
    }

    if let Some(ref path) = opts.screenshot_options {
        game.state = ScreenState::Options;
        game.render(&mut fb);
        fb.save_ppm(path).expect("save options screenshot");
        println!("Saved options screenshot to {path}");
    }

    if let Some(ref path) = opts.screenshot {
        let stg = opts.start_stage.unwrap_or(2);
        game.start_game(opts.num_players.unwrap_or(1), stg, &audio);
        game.cur_player_mut().homes[0] = true;
        game.fly_bay = Some(2);
        for _ in 0..45 {
            game.update(&empty_inp, &audio, &mut fb);
        }
        game.render(&mut fb);
        fb.save_ppm(path).expect("save gameplay screenshot");
        println!("Saved gameplay screenshot to {path}");
    }

    true
}

fn main() {
    let opts = CliOpts::parse();
    if run_headless_screenshots(&opts) {
        return;
    }

    let event_loop = EventLoop::new().expect("event loop");
    let mut app = App::new(&opts);
    event_loop.run_app(&mut app).expect("run app");
}
