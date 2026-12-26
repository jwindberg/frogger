//! Authentic Frogger PCM sample mixer over `cpal`, playing the original WAV/MP3 audio
//! extracted from `reference/Frogger_Arcade/dist/Resources/Audio/`.

#![allow(dead_code)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::assets::{SoundId, audio_clip_range, audio_sample_at, audio_sample_rate};

#[derive(Clone, Copy)]
struct SampleVoice {
    active: bool,
    byte_off: usize,
    sample_len: usize,
    pos: f64,
    gain: f32,
}

impl Default for SampleVoice {
    fn default() -> Self {
        Self {
            active: false,
            byte_off: 0,
            sample_len: 0,
            pos: 0.0,
            gain: 0.0,
        }
    }
}

pub struct FroggerAudioMixer {
    step_rate: f64,
    volume: f32,
    music_enabled: bool,
    music_playing: bool,
    bgm_byte_off: usize,
    bgm_len: usize,
    bgm_pos: f64,
    voices: [SampleVoice; 12],
}

impl FroggerAudioMixer {
    pub fn new(output_sample_rate: f64) -> Self {
        let src_sr = audio_sample_rate() as f64;
        let (bgm_byte_off, bgm_len) = audio_clip_range(SoundId::Theme);
        Self {
            step_rate: src_sr / output_sample_rate.max(8_000.0),
            volume: 0.75,
            music_enabled: true,
            music_playing: false,
            bgm_byte_off,
            bgm_len,
            bgm_pos: 0.0,
            voices: [SampleVoice::default(); 12],
        }
    }

    pub fn play(&mut self, id: SoundId, gain: f32) {
        let (byte_off, sample_len) = audio_clip_range(id);
        if sample_len == 0 {
            return;
        }
        let slot = self.voices.iter().position(|v| !v.active).unwrap_or(0);
        self.voices[slot] = SampleVoice {
            active: true,
            byte_off,
            sample_len,
            pos: 0.0,
            gain,
        };
    }

    #[inline]
    fn sample_linear(byte_off: usize, sample_len: usize, pos: f64) -> f32 {
        let idx = pos as usize;
        if idx >= sample_len {
            return 0.0;
        }
        let frac = (pos - idx as f64) as f32;
        let s0 = audio_sample_at(byte_off, idx);
        let s1 = if idx + 1 < sample_len {
            audio_sample_at(byte_off, idx + 1)
        } else {
            s0
        };
        s0 + (s1 - s0) * frac
    }

    pub fn next_sample(&mut self) -> f32 {
        let mut mix = 0.0f32;

        // 1. Original FroggerTheme.mp3 background loop
        if self.music_enabled && self.music_playing && self.bgm_len > 0 {
            mix += Self::sample_linear(self.bgm_byte_off, self.bgm_len, self.bgm_pos) * 0.40;
            self.bgm_pos += self.step_rate;
            if self.bgm_pos >= self.bgm_len as f64 {
                self.bgm_pos -= self.bgm_len as f64;
            }
        }

        // 2. Polyphonic original SFX clips
        for v in &mut self.voices {
            if !v.active {
                continue;
            }
            mix += Self::sample_linear(v.byte_off, v.sample_len, v.pos) * v.gain;
            v.pos += self.step_rate;
            if v.pos >= v.sample_len as f64 {
                v.active = false;
            }
        }

        (mix * self.volume).clamp(-0.98, 0.98)
    }
}

pub struct AudioEngine {
    mixer: Arc<Mutex<FroggerAudioMixer>>,
    muted: Arc<AtomicBool>,
    _stream: Option<cpal::Stream>,
}

impl AudioEngine {
    pub fn new() -> Self {
        let muted = Arc::new(AtomicBool::new(false));
        let host = cpal::default_host();
        let Some(device) = host.default_output_device() else {
            return Self::new_silent();
        };
        let Ok(config) = device.default_output_config() else {
            return Self::new_silent();
        };
        let sample_rate = config.sample_rate().0 as f64;
        let channels = config.channels() as usize;
        let mixer = Arc::new(Mutex::new(FroggerAudioMixer::new(sample_rate)));

        let m_cb = Arc::clone(&mixer);
        let mute_cb = Arc::clone(&muted);

        let stream = match config.sample_format() {
            cpal::SampleFormat::F32 => device
                .build_output_stream(
                    &config.into(),
                    move |data: &mut [f32], _| {
                        let is_muted = mute_cb.load(Ordering::Relaxed);
                        if let Ok(mut mx) = m_cb.lock() {
                            for frame in data.chunks_mut(channels) {
                                let v = if is_muted { 0.0 } else { mx.next_sample() };
                                for ch in frame.iter_mut() {
                                    *ch = v;
                                }
                            }
                        } else {
                            data.fill(0.0);
                        }
                    },
                    |_| {},
                    None,
                )
                .ok(),
            cpal::SampleFormat::I16 => device
                .build_output_stream(
                    &config.into(),
                    move |data: &mut [i16], _| {
                        let is_muted = mute_cb.load(Ordering::Relaxed);
                        if let Ok(mut mx) = m_cb.lock() {
                            for frame in data.chunks_mut(channels) {
                                let v = if is_muted { 0.0 } else { mx.next_sample() };
                                let iv = (v * i16::MAX as f32) as i16;
                                for ch in frame.iter_mut() {
                                    *ch = iv;
                                }
                            }
                        } else {
                            data.fill(0);
                        }
                    },
                    |_| {},
                    None,
                )
                .ok(),
            _ => None,
        };

        if let Some(ref s) = stream {
            let _ = s.play();
        }

        Self { mixer, muted, _stream: stream }
    }

    pub fn new_silent() -> Self {
        Self {
            mixer: Arc::new(Mutex::new(FroggerAudioMixer::new(44_100.0))),
            muted: Arc::new(AtomicBool::new(true)),
            _stream: None,
        }
    }

    pub fn play(&self, id: SoundId) {
        self.play_vol(id, 0.85);
    }

    pub fn play_vol(&self, id: SoundId, gain: f32) {
        if let Ok(mut mx) = self.mixer.lock() {
            mx.play(id, gain);
        }
    }

    pub fn set_volume(&self, vol: f32) {
        if let Ok(mut mx) = self.mixer.lock() {
            mx.volume = vol.clamp(0.0, 1.0);
        }
    }

    pub fn set_muted(&self, m: bool) {
        self.muted.store(m, Ordering::Relaxed);
    }

    pub fn set_music_enabled(&self, enabled: bool) {
        if let Ok(mut mx) = self.mixer.lock() {
            mx.music_enabled = enabled;
        }
    }

    pub fn set_music_playing(&self, playing: bool) {
        if let Ok(mut mx) = self.mixer.lock() {
            if playing && !mx.music_playing {
                mx.bgm_pos = 0.0;
            }
            mx.music_playing = playing;
        }
    }
}
