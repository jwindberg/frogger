//! Embedded verbatim 4,096-byte 1981 Konami Frogger Graphics ROM (`gfx_rom.bin`)
//! and original Frogger audio bank (`audio_bank.bin`).

#![allow(dead_code)]

/// Verbatim 4,096-byte 1981 Konami Frogger GFX ROM (`0000-0FFF`, 256 8×8 2bpp tiles).
pub const GFX_ROM: &[u8] = include_bytes!("../assets/gfx_rom.bin");

/// Original Frogger audio samples (22,050 Hz mono S16LE PCM bank).
const AUDIO_BANK: &[u8] = include_bytes!("../assets/audio_bank.bin");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum SoundId {
    Jump = 0,
    FrogDie = 1,
    WaterSplash = 2,
    Goal = 3,
    Bonus = 4,
    LevelGoal = 5,
    Splash = 6,
    CarPass = 7,
    Horn = 8,
    Siren = 9,
    FrogAmbient = 10,
    Theme = 11,
}

#[inline]
pub fn audio_sample_rate() -> u32 {
    u32::from_le_bytes([AUDIO_BANK[0], AUDIO_BANK[1], AUDIO_BANK[2], AUDIO_BANK[3]])
}

#[inline]
pub fn audio_clip_count() -> usize {
    u32::from_le_bytes([AUDIO_BANK[4], AUDIO_BANK[5], AUDIO_BANK[6], AUDIO_BANK[7]]) as usize
}

#[inline]
pub fn audio_clip_range(id: SoundId) -> (usize, usize) {
    let count = audio_clip_count();
    let idx = id as usize;
    let toc_off = 8 + idx * 8;
    let sample_off = u32::from_le_bytes([
        AUDIO_BANK[toc_off],
        AUDIO_BANK[toc_off + 1],
        AUDIO_BANK[toc_off + 2],
        AUDIO_BANK[toc_off + 3],
    ]) as usize;
    let sample_len = u32::from_le_bytes([
        AUDIO_BANK[toc_off + 4],
        AUDIO_BANK[toc_off + 5],
        AUDIO_BANK[toc_off + 6],
        AUDIO_BANK[toc_off + 7],
    ]) as usize;
    let data_base = 8 + count * 8;
    (data_base + sample_off * 2, sample_len)
}

#[inline]
pub fn audio_sample_at(byte_offset: usize, sample_idx: usize) -> f32 {
    let pos = byte_offset + sample_idx * 2;
    let raw = i16::from_le_bytes([AUDIO_BANK[pos], AUDIO_BANK[pos + 1]]);
    (raw as f32) / 32768.0
}
