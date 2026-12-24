# Loopstation Complete User Manual

A Boss RC-505mkII-style live performance loopstation for Linux and Windows with hands-free keyboard controls, **51 Input FX** (49 RC-505mkII + Gate & GTR Amp), and **55 Track FX** (53 RC-505mkII including Track-only effects + Gate & GTR Amp).

---

## 1. Getting Started

### Option A: Download a Prebuilt Release
Go to the [Releases page](https://github.com/hp3631l/loopstation/releases) and grab the file for your system:

- **Linux:** Download `loopstation-x86_64.AppImage`, make it executable, and run it:
  ```bash
  chmod +x loopstation-x86_64.AppImage
  ./loopstation-x86_64.AppImage
  ```
- **Windows:** Download `Loopstation.exe` (or extract `loopstation-windows.zip`) and double-click `Loopstation.exe`.

### Option B: Build from Source
```bash
cargo run --release
```
On Linux, ALSA and windowing dev packages (`libasound2-dev`, `pkg-config`, `libxkbcommon-dev`, `libwayland-dev`, `libx11-dev`, `libxcursor-dev`, `libxrandr-dev`, `libxi-dev`, `libgl1-mesa-dev`) are required.

---

## 2. Audio Setup (`OUTPUT / I/O` — Top Right)

- **`IN`:** Select your microphone or audio interface.
- **`OUT`:** Select your headphones or speakers.
- **Buffer (`256` / `512`):** Lower (`256`, default) = lower latency. Higher (`512`) = safer on slower hardware if you hear crackling.
- **`GAIN`:** Adjusts microphone level before Input FX and loops.
- **`MSTR`:** Master output volume (protected by a soft limiter against clipping).
- **`MON` / `MON ON` (`G`):** Live microphone monitoring.
  > **Warning:** Keep **`MON` OFF** when using laptop speakers — turning it on without headphones causes echo and feedback.
- **`RFR`:** Refreshes audio devices if you plug in a mic/headset after launching.
- **`KEYS`:** Opens the keyboard shortcut editor.
- **`+ CH`:** Adds a new channel strip (unlimited channels).
- **`SAVE`:** Exports all recorded loops as stereo WAV files.

*Tip: Double-click any slider in the app to reset it to its default value.*

---

## 3. Recording, Stopping, Clearing & One-Shot

Loopstation starts with **5 channels** (`TRACK 1`–`TRACK 5`). Each holds up to **30 seconds** of stereo audio at 48 kHz.

### Track States (Wheel Color)
| Color | State | Meaning |
| :--- | :--- | :--- |
| **Gray** | `EMPTY` | Ready to record. Press to start. |
| **Yellow** | `WAIT` | Armed to record on the next beat/loop boundary (`QNT` ON). |
| **Red** | `REC` | Actively recording. Press again to close the loop and play. |
| **Green** | `PLAY` | Playing. Press again to layer an overdub. |
| **Amber** | `DUB` | Overdubbing on top of the loop. Press again to return to Play. |
| **White** | `STOP..` | Queued to stop at the next boundary. |
| **Silver** | `STOP` | Paused with loop saved. Press to resume. |

### Essential Track Controls
- **Record / Play / Overdub:** **`1` `2` `3` `4` `5`** (or click the wheel / red `REC` pad).
- **Stop:** **`Q` `W` `E` `R` `T`** (or click `STOP`).
- **Move `FOCUS` (orange bar):** **`←` `→`**.
- **Reset / Clear ONE channel:** Focus it and press **`Backspace`**, or click **`CLR`**.
- **Reset / Clear ALL channels:** Press **`Delete`**, or click **`CLEAR`** under the LCD.
- **Remove an extra channel strip:** Click the small **`x`** in its top-right corner.
- **Undo / Redo:** Focus a channel and press **`U`** (Undo, up to 4 levels) or **`I`** (Redo).
- **One-Shot (MPC Retrigger):**
  - Focus a channel and press **`O`** (or click `1-SHOT`) to cut and restart playback from `0` immediately.
  - Press **`K`** (or click `1-S`) to switch that channel's main pad (`1`–`5`) into permanent 1-Shot choke/retrigger mode.
  - *Tip: Want direct **`6 7 8 9 0`** keys back for Tracks 1–5 One-Shot? Bind them in **`KEYS`** — it auto-saves!*
- **Reverse (`REV`):** **`P`** on the focused channel.
- **Sync (`SYNC`):** **`L`** on the focused channel (locks to the first loop or metronome).
- **FX Send (`FX SEND ON`):** **`N`** on the focused channel (routes the track into the shared `TRACK FX` bus).

---

## 4. Tempo, Sync & Playback Modes (Center LCD)

- **BPM:** Drag the BPM number on the LCD, or tap **`B`** (`TAP`) repeatedly.
- **`MET` (`M`):** Turns the metronome click on/off; adjust its volume with the `MET` slider underneath.
- **`QNT` (Quantize):** Snaps recording start/stop to the active loop or metronome beat boundary.
  - When **`MET` is OFF**, subsequent `SYNC`-enabled tracks automatically align to your **first recorded loop's length**, not the idle metronome.
- **`MULTI` vs `SNGL`:**
  - **`MULTI`:** Multiple loops play together.
  - **`SNGL`:** Starting a track stops the other non-one-shot tracks (great for verse / chorus / bridge switching).
- **Global Transport:** **`Space`** = Start/Stop All · **`Enter`** = Start All · **`Delete`** = Clear All.

---

## 5. How the FX Racks Work (`INPUT FX` & `TRACK FX`)

Both FX sections follow the Boss RC-505mkII layout: **4 banks (`B1`–`B4`) × 4 serial slots (`A → B → C → D`)**.

- **`INPUT FX` (top-left, red):** Processes your **live mic/voice *before* it hits the loop**. Anything ON gets recorded into the loop permanently.
  - Keys: **`A` `S` `D` `F`** for slots A–D · **`F1`–`F4`** (or **`Shift+A/S/D/F`** or **`Tab`**) to switch banks.
- **`TRACK FX` (middle strip, amber):** Shared live effects bus for **loops already playing**. Does **not** overwrite the loop. Only tracks with **`FX SEND ON`** lit amber go through it.
  - Keys: **`Z` `X` `C` `V`** for slots A–D · **`F5`–`F8`** (or **`Shift+Z/X/C/V`**) to switch banks.

### Buttons on Every FX Card
- **`A·A` / `A·Z`:** Turn the slot **ON / OFF** *(the letter after `·` is the keyboard shortcut)*.
- **Dropdown:** Choose any effect type for that slot.
- **`TGL` (Toggle):** Tap the key once to turn **ON**; tap again to turn **OFF**.
- **`MOM` (Momentary):** **Hold** the key down to keep it **ON**; **let go** to turn it **OFF** instantly (ideal for `BRPT`, `VNYL`, `BSCT`, `WARP`, `TWST`).
- **`ED` (Edit):** Opens a popup window with **all 4 sliders** for that effect, plus `TGL`/`MOM` and `Reset Effect Defaults`.
- **Slider:** Main parameter (strength, cutoff, rate, mix, etc.). Double-click to reset.
- **`ALL OFF`:** Quickly bypasses all 4 active slots in the current bank.

*Effects always start safely **OFF** on launch, while your bank layouts, types, `TGL`/`MOM` modes, and parameter tweaks are auto-saved.*

---

## 6. Complete Effects Reference

### Filter & Modulation
| Code | Effect | What It Does |
| :--- | :--- | :--- |
| **`LPF`** | Low-Pass Filter | Cuts highs for a muffled / underwater sound. |
| **`HPF`** | High-Pass Filter | Cuts bass for a thin / radio build-up. |
| **`BPF`** | Band-Pass Filter | Keeps only mids for a megaphone / telephone tone. |
| **`PHSR`** | Phaser | Sweeping liquid notch modulation. |
| **`FLNG`** | Flanger | Jet-plane sweeping comb filter. |
| **`CHR`** | Chorus | Thickens and widens with detuned stereo doubling. |
| **`VIB`** | Vibrato | Smooth pitch wobble. |
| **`SYNT`** | Synth | Wave-folded resonant synthesizer texture. |
| **`LOFI`** | Lo-Fi | Bitcrusher + sample-rate reduction for crunchy retro grit. |
| **`RING`** | Ring Modulator | Metallic sci-fi carrier modulation. |
| **`ISOL`** | Isolator | 3-band DJ kill EQ (`LOW` / `MID` / `HIGH`). |
| **`STEN`** | Stereo Enhance | Mid/Side stereo width expander. |

### Pitch & Vocal
| Code | Effect | What It Does |
| :--- | :--- | :--- |
| **`OCT`** | Octave (-1 Sub) | Clean pitch-synchronous `-1` octave sub bass for voice/beatbox. |
| **`G>BS`** | Guitar To Bass | Deep smoothed `-1` octave bass tone. |
| **`TRNP`** | Transpose | Stepped `-12` to `+12` semitone pitch shifter. |
| **`PBPD`** | Pitch Bend | Smooth continuous `-12` to `+12` pitch bend. |
| **`SLGR`** | Slow Gear | Fades in each note/hit slowly for ambient swells. |
| **`RBT`** | Robot | Metallic robot voice locked to a chosen musical note. |
| **`ELEC`** | Electric | Harder square-wave robot/electric vocal tone. |
| **`HARM`** | Harmony Manual | Adds selectable harmony intervals to your voice. |
| **`HAUT`** | Harmony Auto | Adds dual chord-style harmony voices (Major/Minor/Power/Wide). |
| **`VOC`** | Vocoder | 4-band classic envelope-following robot vocoder. |
| **`OVOC`** | Oscillator Vocoder | Vocoder with blendable saw/square carrier oscillator. |
| **`OBOT`** | Oscillator Bot | Synth-bot vocal carrier tuned to pitch. |
| **`ARIFF`** | Auto Riff | Tempo-synced pitch arpeggiator across chord steps. |

### Dynamics, Tone & Amp
| Code | Effect | What It Does |
| :--- | :--- | :--- |
| **`GATE`** | Noise Gate *(Bonus)* | Cuts background hiss/room noise between hits. |
| **`COMP`** | Dynamics / Comp | Evens out loud and quiet hits for punch. |
| **`DRV`** | Distortion / Drive | Warm overdrive / crunch saturation. |
| **`GTR`** | GTR Amp + Cab *(Bonus)* | Electric guitar amp sim with built-in noise gate, mid-bite, and cab tone. |
| **`EQ`** | 3-Band EQ | Gentle low/mid/high tone shaping. |
| **`PAMP`** | PreAmp | Warm console preamp boost and saturation. |
| **`SUST`** | Sustainer | Heavy smooth sustain compressor for long notes. |
| **`RDIO`** | Radio | Tight vintage radio bandpass with grit and subtle hiss. |

### Spatial & Time-Based
| Code | Effect | What It Does |
| :--- | :--- | :--- |
| **`DLY`** | Delay | Stereo feedback echo. |
| **`PDLY`** | Panning Delay | Ping-pong echo bouncing left ↔ right. |
| **`TAPE`** | Tape Echo | Warm analog-style echo with wow/flutter pitch drift. |
| **`GDLY`** | Granular Delay | Randomized micro-grain shimmering echoes. |
| **`RDLY`** | Reverse Delay | Plays echo chunks backwards for dreamy swells. |
| **`MDLY`** | Modulating Delay | Chorus-modulated stereo echo. |
| **`REV`** | Reverb | Lush stereo room/hall tail. |
| **`GREV`** | Gate Reverb | 80s-style reverb that cuts off sharply on silence. |
| **`RREV`** | Reverse Reverb | Swelling backwards reverb build-up. |

### Rhythmic, Glitch & Track-Only
| Code | Effect | What It Does |
| :--- | :--- | :--- |
| **`APAN`** | Auto Pan | Tempo-synced left/right panning motion. |
| **`MPAN`** | Manual Pan | Fixed stereo position adjustment. |
| **`TREM`** | Tremolo | Tempo-synced volume pulsing. |
| **`SLCR`** | Slicer | Tempo-synced rhythmic on/off stutter gate. |
| **`SSLC`** | Step Slicer | 8-step rhythmic chop patterns synced to BPM. |
| **`ROLL`** | Roll | Rapid tempo-synced drum-roll repeater. |
| **`BRPT`** | Beat Repeat | Stutters the most recent beat slice in tempo. |
| **`BSHF`** | Beat Shift | Offsets beat phase for glitchy groove shifts. |
| **`VNYL`** | Vinyl Flick | Turntable slowdown / brake pitch drop. |
| **`BSCT`** | Beat Scatter **`[Track FX only]`** | Tempo-synced shuffled slice playback. |
| **`WARP`** | Warp **`[Track FX only]`** | Sweeping pitch/time warp modulation. |
| **`TWST`** | Twist **`[Track FX only]`** | Accelerating pitch-twist spiral effect. |
| **`FRZ`** | Freeze **`[Track FX only]`** | Captures and sustains an infinite ambient frozen chord/texture. |

---

## 7. Complete Default Keyboard Map

### Direct Track Keys
| Action | T1 | T2 | T3 | T4 | T5 |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **Rec / Play / Dub** | `1` | `2` | `3` | `4` | `5` |
| **Stop** | `Q` | `W` | `E` | `R` | `T` |

### Focused Track Keys (Orange `FOCUS` Bar)
| Key | Action |
| :---: | :--- |
| **`←` / `→`** | Move focus to previous / next track |
| **`U`** | Undo |
| **`I`** | Redo |
| **`O`** | One-Shot trigger (MPC hit) |
| **`Backspace`** | Clear / reset focused track |
| **`P`** | Toggle Reverse (`REV`) |
| **`K`** | Toggle 1-Shot mode (`1-S`) |
| **`L`** | Toggle Loop Sync (`SYNC`) |
| **`N`** | Toggle Track FX Send (`FX SEND`) |

### FX Rack Keys
| Key | Action |
| :---: | :--- |
| **`A` `S` `D` `F`** | Input FX Slots A–D (tap for `TGL`, hold for `MOM`) |
| **`F1`–`F4`** or **`Shift+A/S/D/F`** | Switch Input FX Bank 1–4 |
| **`Tab`** | Cycle to next Input FX bank |
| **`Z` `X` `C` `V`** | Track FX Slots A–D (tap for `TGL`, hold for `MOM`) |
| **`F5`–`F8`** or **`Shift+Z/X/C/V`** | Switch Track FX Bank 1–4 |

### Global Keys
| Key | Action |
| :---: | :--- |
| **`Space`** | Start / Stop All tracks |
| **`Enter`** | Start All tracks |
| **`Delete`** | Clear All tracks |
| **`M`** | Toggle Metronome |
| **`B`** | Tap Tempo |
| **`G`** | Toggle Mic Monitor (`MON`) |

All shortcuts can be customized in **`KEYS`** and are auto-saved to `~/.config/loopstation/config.cfg`.

---

## 8. Saving & Exporting Loops

Click **`SAVE`** (top-right) to export every non-empty channel as a stereo **16-bit PCM WAV** (`track_1.wav`, `track_2.wav`, etc.):
- **Linux:** `~/Music/loopstation_<timestamp>/`
- **Windows:** `%USERPROFILE%\Music\loopstation_<timestamp>\`

---

## 9. Troubleshooting

- **Echo or loud feedback:** Turn **`MON` OFF** (`G`) when not wearing headphones.
- **Crackling audio:** Switch the buffer dropdown in `OUTPUT / I/O` from **`256`** to **`512`**.
- **Harmless `ALSA lib pcm_dmix` warnings (Linux terminal):** Normal ALSA device discovery messages; safe to ignore if audio works.
- **Reset all shortcuts:** Open **`KEYS`** and click **`Reset Defaults`**.
