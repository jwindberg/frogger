//! Keyboard and gamepad input handling for Frogger.

#![allow(dead_code)]

use winit::event::ElementState;
use winit::keyboard::KeyCode;

use crate::gamepad::GamepadReader;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, Default)]
pub struct FrameInput {
    pub hop: Option<Dir>,
    pub start_1p: bool,
    pub start_2p: bool,
    pub menu_up: bool,
    pub menu_down: bool,
    pub menu_left: bool,
    pub menu_right: bool,
    pub menu_confirm: bool,
    pub menu_back: bool,
    pub open_options: bool,
    pub pause: bool,
    pub toggle_mute: bool,
    pub toggle_scanlines: bool,
    pub toggle_fullscreen: bool,
    pub gamepad_connected: bool,
}

pub struct InputState {
    alt_held: bool,
    hop: Option<Dir>,
    start_1p: bool,
    start_2p: bool,
    menu_up: bool,
    menu_down: bool,
    menu_left: bool,
    menu_right: bool,
    menu_confirm: bool,
    menu_back: bool,
    open_options: bool,
    pause: bool,
    toggle_mute: bool,
    toggle_scanlines: bool,
    toggle_fullscreen: bool,
    gamepad: GamepadReader,
}

impl InputState {
    pub fn new() -> Self {
        Self {
            alt_held: false,
            hop: None,
            start_1p: false,
            start_2p: false,
            menu_up: false,
            menu_down: false,
            menu_left: false,
            menu_right: false,
            menu_confirm: false,
            menu_back: false,
            open_options: false,
            pause: false,
            toggle_mute: false,
            toggle_scanlines: false,
            toggle_fullscreen: false,
            gamepad: GamepadReader::new(),
        }
    }

    pub fn handle_key(&mut self, code: KeyCode, state: ElementState, repeat: bool) {
        let down = state == ElementState::Pressed;
        let fresh = down && !repeat;

        match code {
            KeyCode::AltLeft | KeyCode::AltRight => self.alt_held = down,
            KeyCode::F11 => {
                if fresh {
                    self.toggle_fullscreen = true;
                }
            }
            KeyCode::Enter if self.alt_held => {
                if fresh {
                    self.toggle_fullscreen = true;
                }
            }

            // Directional hops (fresh press only for authentic grid-step Frogger feel!)
            KeyCode::ArrowUp | KeyCode::KeyW => {
                if fresh {
                    self.hop = Some(Dir::Up);
                    self.menu_up = true;
                }
            }
            KeyCode::ArrowDown | KeyCode::KeyS => {
                if fresh {
                    self.hop = Some(Dir::Down);
                    self.menu_down = true;
                }
            }
            KeyCode::ArrowLeft | KeyCode::KeyA => {
                if fresh {
                    self.hop = Some(Dir::Left);
                    self.menu_left = true;
                }
            }
            KeyCode::ArrowRight | KeyCode::KeyD => {
                if fresh {
                    self.hop = Some(Dir::Right);
                    self.menu_right = true;
                }
            }

            // Start / Menu / System
            KeyCode::Digit1 => {
                if fresh {
                    self.start_1p = true;
                }
            }
            KeyCode::Digit2 => {
                if fresh {
                    self.start_2p = true;
                }
            }
            KeyCode::Enter | KeyCode::Space => {
                if fresh {
                    self.menu_confirm = true;
                }
            }
            KeyCode::Escape => {
                if fresh {
                    self.menu_back = true;
                }
            }
            KeyCode::KeyO | KeyCode::Tab => {
                if fresh {
                    self.open_options = true;
                }
            }
            KeyCode::KeyP => {
                if fresh {
                    self.pause = true;
                }
            }
            KeyCode::KeyM => {
                if fresh {
                    self.toggle_mute = true;
                }
            }
            KeyCode::KeyG | KeyCode::F2 => {
                if fresh {
                    self.toggle_scanlines = true;
                }
            }
            _ => {}
        }
    }

    pub fn poll_frame(&mut self) -> FrameInput {
        let gp = self.gamepad.poll();
        let gp_hop = if gp.hop_up {
            Some(Dir::Up)
        } else if gp.hop_down {
            Some(Dir::Down)
        } else if gp.hop_left {
            Some(Dir::Left)
        } else if gp.hop_right {
            Some(Dir::Right)
        } else {
            None
        };

        let out = FrameInput {
            hop: self.hop.or(gp_hop),
            start_1p: self.start_1p || gp.start_pressed,
            start_2p: self.start_2p,
            menu_up: self.menu_up || gp.menu_up,
            menu_down: self.menu_down || gp.menu_down,
            menu_left: self.menu_left || gp.menu_left,
            menu_right: self.menu_right || gp.menu_right,
            menu_confirm: self.menu_confirm || gp.menu_confirm,
            menu_back: self.menu_back || gp.menu_back,
            open_options: self.open_options || gp.select_pressed,
            pause: self.pause || gp.start_pressed,
            toggle_mute: self.toggle_mute,
            toggle_scanlines: self.toggle_scanlines,
            toggle_fullscreen: self.toggle_fullscreen,
            gamepad_connected: gp.connected,
        };

        self.hop = None;
        self.start_1p = false;
        self.start_2p = false;
        self.menu_up = false;
        self.menu_down = false;
        self.menu_left = false;
        self.menu_right = false;
        self.menu_confirm = false;
        self.menu_back = false;
        self.open_options = false;
        self.pause = false;
        self.toggle_mute = false;
        self.toggle_scanlines = false;
        self.toggle_fullscreen = false;

        out
    }
}
