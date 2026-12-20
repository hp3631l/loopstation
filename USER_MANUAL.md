# Loopstation User Manual

A Boss RC-505mkII-style live performance loopstation for Linux and Windows.

---

## 1. Getting Started

### Option A: Download a Prebuilt Release (Recommended)
Go to the [Releases page](https://github.com/hp3631l/loopstation/releases) and grab the file for your system:

- **Linux:** Download `loopstation-x86_64.AppImage`, make it executable, and run it:
  ```bash
  chmod +x loopstation-x86_64.AppImage
  ./loopstation-x86_64.AppImage
  ```
- **Windows:** Download `Loopstation.exe` (or extract `loopstation-windows.zip`) and double-click `Loopstation.exe`.

### Option B: Build from Source
Requires Rust installed on your machine. On Linux you also need ALSA/windowing dev libraries (`libasound2-dev`, `pkg-config`, `libxkbcommon-dev`, `libwayland-dev`, `libx11-dev`, `libxcursor-dev`, `libxrandr-dev`, `libxi-dev`, `libgl1-mesa-dev`).

```bash
cargo run --release
```

---

## 2. Audio Setup (Top Bar)

Set up your mic and headphones before recording:

- **`IN` (Microphone / Input):** Pick your microphone or audio interface.
- **`Gain`:** Adjusts incoming mic level before it enters Input FX and loops.
- **`MON` / `MON ON` (Live Monitor):** Turns live microphone passthrough to your speakers/headphones on or off. Shortcut: **`I`**.
  > **Tip:** Keep **`MON` OFF** when using laptop speakers — turning it on without headphones causes echo and loud feedback.
- **`OUT` (Speakers / Headphones):** Pick your output device.
- **Buffer Size (`64`, `128`, `256`, `512`):** Lower values give lower latency; higher values prevent crackling on slower hardware. Start with **`128`** (default).
- **`Master`:** Overall output volume. A built-in master limiter protects against clipping.

*Tip: Double-click any fader in the app to reset it to its default value.*

---

## 3. Recording Your First Loop

Loopstation starts with **5 channels** (`CH 1`–`CH 5`). Each channel holds up to **30 seconds** of stereo audio (at 48 kHz).

Press a channel's main pad (or keys **`1`–`5`**) to cycle through its states:

| LED Ring Color | State | What It Means |
| :--- | :--- | :--- |
| **Gray** | Empty | Nothing recorded yet. Press to start recording. |
| **Yellow** | Waiting | Armed to start recording on the next beat/loop boundary (when `Quantize` is on). |
| **Boss Red** | Recording | Actively capturing your input. Press again to close the loop and play. |
| **Green** | Playing | Loop is playing back. Press again to layer an overdub on top. |
| **Amber / Orange** | Overdubbing | Adding a new layer over the playing loop. Press again to return to Playing. |
| **White** | Waiting to Stop | Queued to stop at the next boundary. |
| **Silver-Gray** | Stopped | Loop is saved in the channel but paused. Press to resume playback. |

To **stop** a channel, press its Stop pad (keys **`Q` `W` `E` `R` `T`**).

---

## 4. Channel Card Controls

Each channel card gives you:

- **Loop Wheel & LCD:** Shows channel number, current state, playhead position, and loop length in seconds.
- **Main Pad (`1`–`5`):** Records, plays, or overdubs. (If **`1-SHOT`** is enabled, restarts playback from the beginning on every press.)
- **One-Shot Pad (`6`–`0`):** Instantly retriggers the recorded loop from the start like an MPC pad.
- **Stop Pad (`Q`–`T`):** Stops the channel.
- **`U#` (Undo):** Reverts the last overdub or recording (up to **4 undo levels**). Shortcuts: **`A` `S` `D` `F` `G`**.
- **`R#` (Redo):** Re-applies an undone layer.
- **`CLR` (Clear):** Erases the channel's audio. Shortcuts: **`Z` `X` `C` `V` `N`**.
- **`REV` (Reverse):** Plays the loop backwards. Shortcut on focused track: **`P`**.
- **`1-SHOT` (MPC Mode):** Makes the channel play once and stop, restarting immediately every time you hit it. Shortcut on focused track: **`O`**.
- **`SYNC`:** Locks the channel to the master loop/tempo clock. Shortcut on focused track: **`L`**.
- **`Vol` / `Pan`:** Per-channel volume and stereo left/right panning.
- **`Track FX`:** Expands per-channel effects (**`Flt`**, **`Dly`**, **`Rev`**).

### Adding & Removing Channels
- Click **`+ Add Channel`** to add more channels (you can add as many as you want; rows wrap automatically into columns of 5).
- Click the **`x`** in the top-right corner of a channel header to remove it (at least 1 channel must remain).
- Newly added channels (`CH 6+`) start with **unbound** keyboard shortcuts — assign them in **`Keys`**.

---

## 5. MPC One-Shot Mode

You can trigger recorded loops like an MPC drum machine in two ways:

1. **Dedicated One-Shot Trigger (`6`–`0` or the pad button):** Works on any channel without changing its mode. Every press instantly cuts and restarts the loop from the beginning so you can fire multiple channels simultaneously.
2. **`1-SHOT` Toggle (`O` on the focused channel):** Switches the channel's **main** pad (`1`–`5`) into one-shot choke/retrigger mode and stops playback after a single pass.

---

## 6. Tempo, Sync & Playback Modes

- **Master-Loop Sync:** When the metronome is **OFF** and you record your first loop, subsequent `SYNC`-enabled tracks automatically align to your first loop's boundary — not the idle metronome BPM.
- **Metronome (`MET`):** Toggle on/off with **`M`** and adjust its volume fader.
- **`BPM` & `TAP`:** Click **`TAP`** (or press **`B`**) repeatedly to tap a tempo.
- **`Quantize`:** Snaps recording start/stop to the active beat/loop boundary.
- **`MULTI` vs `SINGLE`:**
  - **`MULTI` (default):** Multiple channels play together at the same time.
  - **`SINGLE`:** Playing a channel stops the other channels (useful for switching song sections: verse / chorus / bridge).
- **Global Transport:** **`Start All`** (`Enter`), **`Stop All`** (`Space`), **`Clear All`** (`Backspace`).

---

## 7. Effects (Input FX & Track FX)

### Input FX Rack (Pre-Loop)
Click **`Input FX`** in the top bar to open the 9-fader rack. Input FX are applied to your microphone **before** audio is recorded into a loop (and on live monitoring when `MON` is on).

| Control | Range | What It Does |
| :--- | :--- | :--- |
| **Gate** | `0%` – `100%` | Noise gate that cuts background hiss/room noise when you're quiet. |
| **Sub** | `0%` – `100%` | Pitch-synchronous **-1 octave** sub-bass shifter tuned for voice & beatboxing. |
| **Comp** | `0%` – `100%` | Dynamic compressor to even out loud and quiet hits. |
| **Drive** | `0%` – `100%` | Warm soft-clip saturation/distortion. |
| **Chorus** | `0%` – `100%` | Stereo chorus width. |
| **Filter** | `-LPF` / `OFF` / `+HPF` | Bipolar DJ filter (left = low-pass, center = off, right = high-pass). |
| **Delay** | `0%` – `100%` | Stereo feedback delay mix. |
| **Dly ms** | `50ms` – `900ms` | Delay time in milliseconds (default `375ms`). |
| **Reverb** | `0%` – `100%` | Stereo Schroeder reverb mix. |

Click **`Reset FX`** inside the rack to turn all Input FX back to their defaults, or **double-click** any single fader to reset it.

### Per-Track FX
Click **`Track FX`** on any channel card to adjust effects only on that loop's playback:
- **`Flt`:** Bipolar DJ filter (`-LPF` / `0 OFF` / `+HPF`)
- **`Dly`:** Stereo delay mix
- **`Rev`:** Stereo reverb mix

---

## 8. Saving Your Loops

Click **`Save`** in the top bar to export all non-empty channels as stereo **16-bit PCM WAV** files (`track_1.wav`, `track_2.wav`, etc.).

- **Linux:** `~/Music/loopstation_<timestamp>/`
- **Windows:** `%USERPROFILE%\Music\loopstation_<timestamp>\`

The status message in the top bar shows the exact folder path after saving.

---

## 9. Default Keyboard Shortcuts

### Per-Channel Controls (CH 1 – CH 5)

| Action | CH 1 | CH 2 | CH 3 | CH 4 | CH 5 |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **Rec / Play / Dub (or MPC Hit)** | `1` | `2` | `3` | `4` | `5` |
| **One-Shot Trigger** | `6` | `7` | `8` | `9` | `0` |
| **Stop** | `Q` | `W` | `E` | `R` | `T` |
| **Undo** | `A` | `S` | `D` | `F` | `G` |
| **Clear** | `Z` | `X` | `C` | `V` | `N` |

### Global & Focused-Track Controls

| Key | Action |
| :---: | :--- |
| **`←` / `→`** | Focus previous / next channel |
| **`O`** | Toggle `1-SHOT` (MPC mode) on focused channel |
| **`P`** | Toggle `REV` (reverse) on focused channel |
| **`L`** | Toggle `SYNC` on focused channel |
| **`Enter`** | Start All tracks |
| **`Space`** | Stop All tracks |
| **`Backspace`** | Clear All tracks |
| **`M`** | Toggle Metronome |
| **`B`** | Tap Tempo |
| **`I`** | Toggle Mic Monitor (`MON`) |

---

## 10. Customizing Keybinds

1. Click **`Keys`** in the top bar to open the keybind panel.
2. Click the key button next to any action.
3. Press the new key you want to assign (press **`Esc`** to cancel).

*Note: Channels 6 and above are added without default keys — use **`Keys`** to bind them.*

---

## 11. Troubleshooting

- **Echo or loud squealing:** Turn **`MON` OFF** when using speakers, or plug in headphones.
- **Crackling or audio glitches:** Increase the buffer size in the top bar from `128` to **`256`** or **`512`**.
- **Harmless `ALSA lib pcm_dmix` warnings in terminal (Linux):** These come from audio device discovery on Linux and can be safely ignored if audio works normally.
- **AppImage won't run on Linux:** Make sure you ran `chmod +x loopstation-x86_64.AppImage`. On some minimal distros without FUSE, run it with `./loopstation-x86_64.AppImage --appimage-extract-and-run`.
- **Windows SmartScreen warning:** Because the release binary isn't code-signed, click **More info → Run anyway** on first launch.
