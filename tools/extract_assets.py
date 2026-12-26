#!/usr/bin/env python3
"""
Extract authentic 1981 Konami Frogger Graphics ROM (`0000-0FFF`, 4,096 bytes)
from `reference/Frogger Graphics ROM.html` into `assets/gfx_rom.bin`, and
extract original Frogger audio samples from `reference/Frogger_Arcade/dist/Resources/Audio/`
into `assets/audio_bank.bin`.
"""

import os
import re
import struct
import subprocess
import tempfile
import wave

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
REF_GFX_HTML = os.path.join(ROOT, "reference", "Frogger Graphics ROM.html")
REF_AUD = os.path.join(ROOT, "reference", "Frogger_Arcade", "dist", "Resources", "Audio")
ASSETS_DIR = os.path.join(ROOT, "assets")

# Ordered audio table — keep indices in sync with `SoundId` in src/assets.rs!
AUDIO_SPECS = [
    "jump.wav",          # 0: Jump
    "frog_die.wav",      # 1: FrogDie
    "water-splash.wav",  # 2: WaterSplash
    "goal.wav",          # 3: Goal
    "bonus.wav",         # 4: Bonus
    "level_goal.wav",    # 5: LevelGoal
    "splash.wav",        # 6: Splash
    "car-pass.wav",      # 7: CarPass
    "long-horn.wav",     # 8: Horn
    "siren.wav",         # 9: Siren
    "frog.wav",          # 10: FrogAmbient
    "FroggerTheme.mp3",  # 11: Theme
]

TARGET_SR = 22050


def extract_gfx_rom():
    with open(REF_GFX_HTML, "r", encoding="utf-8") as f:
        html = f.read()
    idx = html.find('id="rom-data"')
    assert idx != -1, "Could not find rom-data section in Frogger Graphics ROM.html"
    pre_start = html.find("<pre", idx)
    pre_start = html.find(">", pre_start) + 1
    pre_end = html.find("</pre>", pre_start)
    rom_text = html[pre_start:pre_end]

    rom = bytearray()
    for line in rom_text.splitlines():
        line = line.strip()
        m = re.match(r"^([0-9A-Fa-f]{4}):\s*(.+)$", line)
        if not m:
            continue
        addr = int(m.group(1), 16)
        assert addr == len(rom), f"Expected addr {len(rom):04X}, got {addr:04X}"
        for tok in m.group(2).split():
            rom.append(int(tok, 16))

    assert len(rom) == 4096, f"Expected 4096-byte Frogger GFX ROM, got {len(rom)}"
    out_path = os.path.join(ASSETS_DIR, "gfx_rom.bin")
    with open(out_path, "wb") as f:
        f.write(rom)
    print(f"Wrote gfx_rom.bin ({len(rom)} bytes, verbatim 1981 Konami Frogger GFX ROM)")


def decode_audio_to_mono_s16(path: str) -> bytes:
    """Decode WAV or MP3 to 22050 Hz mono signed 16-bit LE PCM."""
    if path.endswith(".wav"):
        with wave.open(path, "rb") as w:
            ch = w.getnchannels()
            sw = w.getsampwidth()
            sr = w.getframerate()
            frames = w.readframes(w.getnframes())
        assert sw == 2, f"Expected 16-bit WAV for {path}, got {sw * 8}-bit"
        count = len(frames) // 2
        samples = struct.unpack(f"<{count}h", frames)
        if ch == 2:
            mono = [((samples[i] + samples[i + 1]) >> 1) for i in range(0, count - 1, 2)]
        else:
            mono = list(samples)
        if sr == TARGET_SR * 2:
            mono = mono[::2]
        elif sr != TARGET_SR:
            ratio = sr / TARGET_SR
            out_len = int(len(mono) / ratio)
            mono = [mono[min(int(i * ratio), len(mono) - 1)] for i in range(out_len)]
        return struct.pack(f"<{len(mono)}h", *mono)
    else:
        with tempfile.NamedTemporaryFile(suffix=".pcm", delete=False) as tmp:
            tmp_path = tmp.name
        try:
            cmd = [
                "gst-launch-1.0",
                "filesrc", f"location={path}",
                "!", "decodebin",
                "!", "audioconvert",
                "!", "audioresample",
                "!", f"audio/x-raw,format=S16LE,channels=1,rate={TARGET_SR}",
                "!", "filesink", f"location={tmp_path}",
            ]
            subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            with open(tmp_path, "rb") as f:
                return f.read()
        finally:
            if os.path.exists(tmp_path):
                os.unlink(tmp_path)


def extract_audio():
    pcm_chunks = []
    toc = []
    sample_offset = 0
    for fname in AUDIO_SPECS:
        path = os.path.join(REF_AUD, fname)
        pcm = decode_audio_to_mono_s16(path)
        num_samples = len(pcm) // 2
        toc.append((sample_offset, num_samples))
        pcm_chunks.append(pcm)
        sample_offset += num_samples
    out_path = os.path.join(ASSETS_DIR, "audio_bank.bin")
    with open(out_path, "wb") as f:
        f.write(struct.pack("<II", TARGET_SR, len(toc)))
        for off, length in toc:
            f.write(struct.pack("<II", off, length))
        for chunk in pcm_chunks:
            f.write(chunk)
    print(f"Wrote audio_bank.bin ({os.path.getsize(out_path)} bytes)")


def main():
    os.makedirs(ASSETS_DIR, exist_ok=True)
    # Remove legacy JavaFX extracted files if present
    for old in ("background.rgb", "sprites_atlas.rgba", "sprites_rects.bin"):
        p = os.path.join(ASSETS_DIR, old)
        if os.path.exists(p):
            os.remove(p)
    extract_gfx_rom()
    extract_audio()


if __name__ == "__main__":
    main()
