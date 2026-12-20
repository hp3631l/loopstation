# Loopstation

A Boss RC-505 style live performance loopstation for Linux, built in Rust with `cpal`, `rtrb`, and `eframe`/`egui`.

## Features

- **Unlimited Channels:** Start with 5 stereo tracks and add/remove channels dynamically (`+ Add Channel`).
- **RC-505 Workflow:** Record, Play, Overdub, Stop, Clear, and up to 4 levels of instant Undo/Redo per track.
- **MPC One-Shot Mode:** Dedicated `⚡ ONE-SHOT` triggers (`6`–`0`) and `1-SHOT` toggle for instant retriggering from sample 0.
- **Sync & Timing:** Hybrid master-loop sync (subsequent tracks lock to the first recorded track's loop boundary) or metronome BPM clock, plus `Quantize`, `Tap Tempo`, `Single/Multi` deck mode, `REV`, and `SYNC`.
- **Built-in DSP & Protection:** Input FX & per-track FX (Compressor, DJ Filter, Stereo Delay, Reverb), live Mic Monitor (`MON ON/OFF`), and a Master Limiter.
- **In-App Device & Keybind Setup:** Hot-switchable Microphone/Speaker dropdowns, adjustable buffer size (`64`–`512` samples), and fully rebindable keyboard shortcuts (`⌨ Keybinds`).

## Running

```bash
cargo run --release
```

## Documentation

See the [User Manual](USER_MANUAL.md) for setup instructions, controls, FX guide, saving loops, keyboard shortcuts, and troubleshooting.
