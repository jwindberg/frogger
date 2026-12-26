//! Authentic 1981 Konami Frogger 224×256 vertical arcade CRT renderer.
//!
//! Decodes all 256 8×8 2bpp tiles directly from the verbatim 4,096-byte `gfx_rom.bin`
//! using the hardware bitplane + 90° CCW monitor rotation and authentic Konami palettes.

#![allow(dead_code)]

use std::fs::File;
use std::io::Write;

use crate::assets::GFX_ROM;

pub const SCREEN_W: usize = 224;
pub const SCREEN_H: usize = 256;
pub const CELL: i32 = 16;

// Authentic 1981 Konami Frogger background & HUD colors
pub const RGB_BLACK: u32 = 0x0000_0000;
pub const RGB_RIVER: u32 = 0x0000_0047;
pub const RGB_WHITE: u32 = 0x00DF_DDF7;
pub const RGB_YELLOW: u32 = 0x00FF_FE00;
pub const RGB_RED: u32 = 0x00FF_0000;
pub const RGB_GREEN: u32 = 0x0021_DE00;
pub const RGB_CYAN: u32 = 0x0005_DBF9;
pub const RGB_MAGENTA: u32 = 0x00EA_0FE2;
pub const RGB_ORANGE: u32 = 0x00FE_4403;
pub const RGB_GREY: u32 = 0x0096_96A8;

// Authentic Konami hardware 4-color palettes from `Frogger Graphics ROM.html`
// Index 0 is transparent when blitting sprites/tiles.
pub const PAL_FROG: [u32; 4] = [0, 0x0021_DE00, 0x00EA_0FE2, 0x00FF_FE00];
pub const PAL_LADY_FROG: [u32; 4] = [0, 0x00EA_0FE2, 0x00FF_FE00, 0x00DF_DDF7];
pub const PAL_FLY: [u32; 4] = [0, 0x001D_C300, 0x00E0_3E00, 0x0000_C3D9];
pub const PAL_CAR1: [u32; 4] = [0, 0x00FF_FE00, 0x00FF_0000, 0x0092_00FA];
pub const PAL_CAR2: [u32; 4] = [0, 0x0005_DBF9, 0x00B9_DB4E, 0x00FF_42F6];
pub const PAL_VEH: [u32; 4] = [0, 0x00DF_DDF7, 0x00FF_0000, 0x0022_DC05];
pub const PAL_BASE: [u32; 4] = [0, 0x0024_DE02, 0x00FE_4403, 0x0020_2020];
pub const PAL_GRASS: [u32; 4] = [0, 0x002C_00E4, 0x0095_00F6, 0x00E4_0440];
pub const PAL_LOG: [u32; 4] = [0, 0x00E7_DCE9, 0x00E0_694D, 0x0096_6B4C];
pub const PAL_HOME_FROG: [u32; 4] = [0, 0x0024_DE02, 0x00FE_4403, 0x0000_C3DE];
pub const PAL_TURTLE: [u32; 4] = [0, 0x00C3_C3D9, 0x00E0_0000, 0x001D_C300];
pub const PAL_SINK: [u32; 4] = [0, 0x00C6_C6DB, 0x0020_2020, 0x001D_C300];
pub const PAL_SNAKE: [u32; 4] = [0, 0x0028_E6B3, 0x0097_FF00, 0x00F3_46F0];
pub const PAL_SPLASH: [u32; 4] = [0, 0x001D_C300, 0x00D5_0BCD, 0x00E0_E000];
pub const PAL_DEATH: [u32; 4] = [0, 0x00E0_E000, 0x00E0_0000, 0x0085_00D9];

/// Home bay X centers across the 224px (28-tile) screen:
/// 1 left col + 5 bays (2 tiles each) + 4 pillars (4 tiles each) + 1 right col = 28 tiles.
pub const HOME_BAY_X: [i32; 5] = [8, 56, 104, 152, 200];

pub struct Framebuffer {
    pub pixels: Vec<u32>,
    pub scanlines: bool,
    /// Pre-decoded 256 8×8 ROM tiles (each pixel 0..3), rotated for vertical monitor.
    tiles: [[u8; 64]; 256],
}

impl Framebuffer {
    pub fn new() -> Self {
        let mut tiles = [[0u8; 64]; 256];
        for tid in 0..256 {
            let mut raw = [0u8; 64];
            for x in 0..8 {
                let a = GFX_ROM[tid * 8 + x];
                let b = GFX_ROM[tid * 8 + 2048 + x];
                for bit in 0..8 {
                    let shift = 7 - bit;
                    let va = (a >> shift) & 1;
                    let vb = (b >> shift) & 1;
                    raw[x * 8 + bit] = (va << 1) | vb;
                }
            }
            // Hardware 90° CCW monitor rotation (matches Frogger.js rotateCCW)
            let mut dst = 0;
            for x in 0..8 {
                for y in (0..8).rev() {
                    tiles[tid][dst] = raw[x + y * 8];
                    dst += 1;
                }
            }
        }
        Self {
            pixels: vec![0; SCREEN_W * SCREEN_H],
            scanlines: true,
            tiles,
        }
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, rgb: u32) {
        let x0 = x.max(0) as usize;
        let y0 = y.max(0) as usize;
        let x1 = (x + w).min(SCREEN_W as i32).max(0) as usize;
        let y1 = (y + h).min(SCREEN_H as i32).max(0) as usize;
        for py in y0..y1 {
            let row = py * SCREEN_W;
            for px in x0..x1 {
                self.pixels[row + px] = rgb;
            }
        }
    }

    pub fn dim_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let x0 = x.max(0) as usize;
        let y0 = y.max(0) as usize;
        let x1 = (x + w).min(SCREEN_W as i32).max(0) as usize;
        let y1 = (y + h).min(SCREEN_H as i32).max(0) as usize;
        for py in y0..y1 {
            let row = py * SCREEN_W;
            for px in x0..x1 {
                let c = self.pixels[row + px];
                self.pixels[row + px] = (c >> 2) & 0x003F_3F3F;
            }
        }
    }

    pub fn draw_rect_outline(&mut self, x: i32, y: i32, w: i32, h: i32, rgb: u32) {
        self.fill_rect(x, y, w, 1, rgb);
        self.fill_rect(x, y + h - 1, w, 1, rgb);
        self.fill_rect(x, y, 1, h, rgb);
        self.fill_rect(x + w - 1, y, 1, h, rgb);
    }

    /// Draw a single 8×8 ROM tile at pixel `(x, y)` with a 4-color Konami palette.
    pub fn draw_tile(
        &mut self,
        tid: u8,
        x: i32,
        y: i32,
        pal: &[u32; 4],
        flip_x: bool,
        flip_y: bool,
    ) {
        let tile = &self.tiles[tid as usize];
        for py in 0..8 {
            let dy = y + py as i32;
            if dy < 0 || dy >= SCREEN_H as i32 {
                continue;
            }
            let sy = if flip_y { 7 - py } else { py };
            let dst_row = (dy as usize) * SCREEN_W;
            for px in 0..8 {
                let sx = if flip_x { 7 - px } else { px };
                let c = tile[sy * 8 + sx];
                if c == 0 {
                    continue;
                }
                let dx = x + px as i32;
                if dx >= 0 && (dx as usize) < SCREEN_W {
                    self.pixels[dst_row + dx as usize] = pal[c as usize];
                }
            }
        }
    }

    /// Draw a 16×16 (2×2 tile) ROM sprite given its `[tl, tr, bl, br]` tile IDs.
    pub fn draw_sprite_2x2(
        &mut self,
        tiles: [u8; 4],
        x: i32,
        y: i32,
        pal: &[u32; 4],
        flip_x: bool,
        flip_y: bool,
    ) {
        let [tl, tr, bl, br] = tiles;
        let ordered = match (flip_x, flip_y) {
            (false, false) => [tl, tr, bl, br],
            (true, false) => [tr, tl, br, bl],
            (false, true) => [bl, br, tl, tr],
            (true, true) => [br, bl, tr, tl],
        };
        self.draw_tile(ordered[0], x, y, pal, flip_x, flip_y);
        self.draw_tile(ordered[1], x + 8, y, pal, flip_x, flip_y);
        self.draw_tile(ordered[2], x, y + 8, pal, flip_x, flip_y);
        self.draw_tile(ordered[3], x + 8, y + 8, pal, flip_x, flip_y);
    }

    /// Shorthand for standard Konami 2×2 sprite base `b` (`[b+2, b, b+3, b+1]`).
    #[inline]
    pub fn draw_sprite_base(
        &mut self,
        base: u8,
        x: i32,
        y: i32,
        pal: &[u32; 4],
        flip_x: bool,
        flip_y: bool,
    ) {
        self.draw_sprite_2x2(
            [base + 2, base, base + 3, base + 1],
            x,
            y,
            pal,
            flip_x,
            flip_y,
        );
    }

    /// Draw authentic 1981 Konami Frogger playfield (River, Top Base, Purple Safe Banks, Highway).
    pub fn draw_playfield_bg(&mut self) {
        // Top HUD + River (y = 0..128)
        self.fill_rect(0, 0, SCREEN_W as i32, 128, RGB_RIVER);
        // Highway + bottom HUD (y = 128..256)
        self.fill_rect(0, 128, SCREEN_W as i32, 128, RGB_BLACK);

        // Top Base / Home Bays (y = 24..48, 28×3 ROM tiles)
        // Layout: [1 left col] + 5×[2 bay cols] + 4×[4 pillar cols] + [1 right col] = 28 cols
        let draw_base_tile = |fb: &mut Self, col: i32, row: i32, tid: u8| {
            fb.draw_tile(tid, col * 8, 24 + row * 8, &PAL_BASE, false, false);
        };
        // Left edge (col 0)
        draw_base_tile(self, 0, 0, 0x44);
        draw_base_tile(self, 0, 1, 0x45);
        draw_base_tile(self, 0, 2, 0x46);
        // Right edge (col 27)
        draw_base_tile(self, 27, 0, 0x40);
        draw_base_tile(self, 27, 1, 0x41);
        draw_base_tile(self, 27, 2, 0x42);

        // 5 Home Bays (top canopy row = 0x43, 0x43; rows 1..2 open water)
        for &bx in &HOME_BAY_X {
            let col = bx / 8;
            draw_base_tile(self, col, 0, 0x43);
            draw_base_tile(self, col + 1, 0, 0x43);
        }

        // 4 Interior Pillars (each 4 tiles wide: cols 3..6, 9..12, 15..18, 21..24)
        for p in 0..4 {
            let c = 3 + p * 6;
            draw_base_tile(self, c, 0, 0x40);
            draw_base_tile(self, c + 1, 0, 0x47);
            draw_base_tile(self, c + 2, 0, 0x47);
            draw_base_tile(self, c + 3, 0, 0x44);

            draw_base_tile(self, c, 1, 0x41);
            draw_base_tile(self, c + 1, 1, 0x47);
            draw_base_tile(self, c + 2, 1, 0x47);
            draw_base_tile(self, c + 3, 1, 0x45);

            draw_base_tile(self, c, 2, 0x42);
            draw_base_tile(self, c + 1, 2, 0x43);
            draw_base_tile(self, c + 2, 2, 0x43);
            draw_base_tile(self, c + 3, 2, 0x46);
        }

        // Purple Safe Median Bank (Row 8, y = 128..144) & Start Bank (Row 14, y = 224..240)
        for col in 0..14 {
            let x = col * 16;
            self.draw_sprite_base(0x48, x, 128, &PAL_GRASS, false, false);
            self.draw_sprite_base(0x48, x, 224, &PAL_GRASS, false, false);
        }
    }

    /// Draw text using the authentic 1981 Konami Frogger 8×8 ROM font (`0x00..0x2B`).
    pub fn draw_text(&mut self, x: i32, y: i32, text: &str, rgb: u32) {
        let pal = [0, rgb, rgb, rgb];
        let mut cx = x;
        for ch in text.bytes() {
            let up = ch.to_ascii_uppercase();
            if let Some(tid) = rom_font_tile(up) {
                self.draw_tile(tid, cx, y, &pal, false, false);
            } else {
                // Minimal fallback for punctuation not in Frogger's 44-char ROM (':', '>', '.', '%')
                self.draw_punct(cx, y, up, rgb);
            }
            cx += 8;
        }
    }

    pub fn draw_text_centered(&mut self, center_x: i32, y: i32, text: &str, rgb: u32) {
        let w = (text.len() as i32) * 8;
        self.draw_text(center_x - w / 2, y, text, rgb);
    }

    /// Draw the authentic 16×16 ROM `F R O G G E R` splash-screen banner centered at `y`.
    pub fn draw_frogger_logo(&mut self, y: i32) {
        // Letters: F (D4), R (D8), O (DC), G (F4), G (F4), E (F8), R (D8)
        let bases: [u8; 7] = [0xD4, 0xD8, 0xDC, 0xF4, 0xF4, 0xF8, 0xD8];
        let start_x = (SCREEN_W as i32 - 7 * 18) / 2;
        for (i, &b) in bases.iter().enumerate() {
            self.draw_sprite_base(b, start_x + (i as i32) * 18, y, &PAL_SPLASH, false, false);
        }
    }

    fn draw_punct(&mut self, x: i32, y: i32, ch: u8, rgb: u32) {
        let bits: [u8; 7] = match ch {
            b':' => [0x00, 0x18, 0x18, 0x00, 0x18, 0x18, 0x00],
            b'>' => [0x40, 0x60, 0x30, 0x18, 0x30, 0x60, 0x40],
            b'.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x18, 0x18],
            b'+' => [0x00, 0x18, 0x18, 0x7E, 0x18, 0x18, 0x00],
            b'!' => [0x18, 0x18, 0x18, 0x18, 0x18, 0x00, 0x18],
            b'/' => [0x04, 0x08, 0x10, 0x10, 0x20, 0x40, 0x40],
            b'%' => [0x62, 0x64, 0x08, 0x10, 0x26, 0x46, 0x00],
            _ => return,
        };
        for (ry, &row) in bits.iter().enumerate() {
            let py = y + ry as i32;
            if py < 0 || py >= SCREEN_H as i32 {
                continue;
            }
            for rx in 0..7 {
                if (row & (1 << (6 - rx))) != 0 {
                    let px = x + rx as i32;
                    if px >= 0 && (px as usize) < SCREEN_W {
                        self.pixels[(py as usize) * SCREEN_W + (px as usize)] = rgb;
                    }
                }
            }
        }
    }

    pub fn save_ppm(&self, path: &str) -> std::io::Result<()> {
        let mut f = File::create(path)?;
        write!(f, "P6\n{} {}\n255\n", SCREEN_W, SCREEN_H)?;
        let mut buf = Vec::with_capacity(SCREEN_W * SCREEN_H * 3);
        for &px in &self.pixels {
            buf.push(((px >> 16) & 0xFF) as u8);
            buf.push(((px >> 8) & 0xFF) as u8);
            buf.push((px & 0xFF) as u8);
        }
        f.write_all(&buf)
    }
}

/// Map ASCII char to verbatim 1981 Konami Frogger ROM font tile ID (`0x00..0x2B`).
fn rom_font_tile(ch: u8) -> Option<u8> {
    match ch {
        b'0'..=b'9' => Some(ch - b'0'),
        b' ' => Some(0x10),
        b'A'..=b'Z' => Some(0x11 + (ch - b'A')),
        b'-' => Some(0x2B),
        _ => None,
    }
}
