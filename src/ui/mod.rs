pub mod widgets;

use eframe::egui::{self, Color32, Key, RichText, Rounding, Stroke, Vec2};
use std::time::Instant;

use crate::config::{load_config, save_config, SavedConfig};
use crate::engine::audio::{AudioDeviceInfo, AudioSystem};
use crate::engine::fx_rack::{
    FxRackConfig, FxTarget, FxTriggerMode, FxType, FX_BANKS, FX_SLOTS_PER_BANK,
};
use crate::engine::track::{LoopTrack, TrackState};
use crate::engine::{EngineCommand, EngineTelemetry, PlayMode, TrackCmd, INITIAL_TRACKS};
use widgets::{
    draw_hw_fader, draw_hw_pad, draw_hw_switch, draw_led_dot, draw_loop_wheel, draw_stereo_meter,
    draw_vertical_fader, draw_vertical_stereo_meter, state_color, BOSS_AMBER, BOSS_GREEN,
    BOSS_RED, CHASSIS_BG, PANEL_BG, SEAM, SILKSCREEN, SILKSCREEN_DIM, WELL_BG,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindableAction {
    TrackRecDub(usize),
    TrackStop(usize),
    TrackOneShot(usize),
    // Focused track actions (hands-free without scattering 30 keys)
    PrevTrack,
    NextTrack,
    FocusedUndo,
    FocusedRedo,
    FocusedOneShot,
    FocusedClear,
    ToggleFocusedOneShot,
    ToggleFocusedReverse,
    ToggleFocusedSync,
    ToggleFocusedFxSend,
    // Input FX rack (A-D + banks)
    InputFxSlot(usize),
    InputFxBank(usize),
    InputFxNextBank,
    // Shared Track FX rack (A-D + banks)
    TrackFxSlot(usize),
    TrackFxBank(usize),
    TrackFxNextBank,
    // Global transport & I/O
    StartStopAll,
    StopAll,
    StartAll,
    ClearAll,
    ToggleMetronome,
    TapTempo,
    ToggleMonitor,
}

impl BindableAction {
    fn label(&self) -> String {
        match self {
            BindableAction::TrackRecDub(i) => format!("Track {} Rec / Play / Dub", i + 1),
            BindableAction::TrackStop(i) => format!("Track {} Stop", i + 1),
            BindableAction::TrackOneShot(i) => format!("Track {} One-Shot Trigger", i + 1),
            BindableAction::PrevTrack => "Focus Previous Track".to_string(),
            BindableAction::NextTrack => "Focus Next Track".to_string(),
            BindableAction::FocusedUndo => "Focused Track: Undo".to_string(),
            BindableAction::FocusedRedo => "Focused Track: Redo".to_string(),
            BindableAction::FocusedOneShot => "Focused Track: One-Shot Hit".to_string(),
            BindableAction::FocusedClear => "Focused Track: Clear".to_string(),
            BindableAction::ToggleFocusedOneShot => "Focused Track: Toggle 1-SHOT Mode".to_string(),
            BindableAction::ToggleFocusedReverse => "Focused Track: Toggle REV".to_string(),
            BindableAction::ToggleFocusedSync => "Focused Track: Toggle SYNC".to_string(),
            BindableAction::ToggleFocusedFxSend => "Focused Track: Toggle FX Send".to_string(),
            BindableAction::InputFxSlot(s) => {
                format!("Input FX Slot {} (Tap/Hold)", slot_letter(*s))
            }
            BindableAction::InputFxBank(b) => format!("Input FX Bank {}", b + 1),
            BindableAction::InputFxNextBank => "Input FX Next Bank".to_string(),
            BindableAction::TrackFxSlot(s) => {
                format!("Track FX Slot {} (Tap/Hold)", slot_letter(*s))
            }
            BindableAction::TrackFxBank(b) => format!("Track FX Bank {}", b + 1),
            BindableAction::TrackFxNextBank => "Track FX Next Bank".to_string(),
            BindableAction::StartStopAll => "Start / Stop All Tracks".to_string(),
            BindableAction::StopAll => "Stop All Tracks".to_string(),
            BindableAction::StartAll => "Start All Tracks".to_string(),
            BindableAction::ClearAll => "Clear All Tracks".to_string(),
            BindableAction::ToggleMetronome => "Toggle Metronome".to_string(),
            BindableAction::TapTempo => "Tap Tempo".to_string(),
            BindableAction::ToggleMonitor => "Toggle Mic Monitor".to_string(),
        }
    }

    fn code(&self) -> String {
        match self {
            BindableAction::TrackRecDub(i) => format!("trk_rec_{i}"),
            BindableAction::TrackStop(i) => format!("trk_stop_{i}"),
            BindableAction::TrackOneShot(i) => format!("trk_os_{i}"),
            BindableAction::PrevTrack => "prev_trk".into(),
            BindableAction::NextTrack => "next_trk".into(),
            BindableAction::FocusedUndo => "foc_undo".into(),
            BindableAction::FocusedRedo => "foc_redo".into(),
            BindableAction::FocusedOneShot => "foc_os".into(),
            BindableAction::FocusedClear => "foc_clr".into(),
            BindableAction::ToggleFocusedOneShot => "foc_tgl_os".into(),
            BindableAction::ToggleFocusedReverse => "foc_tgl_rev".into(),
            BindableAction::ToggleFocusedSync => "foc_tgl_sync".into(),
            BindableAction::ToggleFocusedFxSend => "foc_tgl_fx".into(),
            BindableAction::InputFxSlot(s) => format!("ifx_s{s}"),
            BindableAction::InputFxBank(b) => format!("ifx_b{b}"),
            BindableAction::InputFxNextBank => "ifx_next".into(),
            BindableAction::TrackFxSlot(s) => format!("tfx_s{s}"),
            BindableAction::TrackFxBank(b) => format!("tfx_b{b}"),
            BindableAction::TrackFxNextBank => "tfx_next".into(),
            BindableAction::StartStopAll => "start_stop_all".into(),
            BindableAction::StopAll => "stop_all".into(),
            BindableAction::StartAll => "start_all".into(),
            BindableAction::ClearAll => "clear_all".into(),
            BindableAction::ToggleMetronome => "toggle_met".into(),
            BindableAction::TapTempo => "tap_tempo".into(),
            BindableAction::ToggleMonitor => "toggle_mon".into(),
        }
    }
}

#[derive(Clone, Debug)]
struct Keybind {
    action: BindableAction,
    key: Option<Key>,
}

fn slot_letter(idx: usize) -> &'static str {
    match idx {
        0 => "A",
        1 => "B",
        2 => "C",
        _ => "D",
    }
}

fn default_keybinds() -> Vec<Keybind> {
    let mut kb = Vec::new();
    let rec_keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
    let stop_keys = [Key::Q, Key::W, Key::E, Key::R, Key::T];
    for i in 0..INITIAL_TRACKS {
        kb.push(Keybind {
            action: BindableAction::TrackRecDub(i),
            key: Some(rec_keys[i]),
        });
        kb.push(Keybind {
            action: BindableAction::TrackStop(i),
            key: Some(stop_keys[i]),
        });
        kb.push(Keybind {
            action: BindableAction::TrackOneShot(i),
            key: None,
        });
    }

    // Focused track controls
    kb.extend([
        Keybind {
            action: BindableAction::PrevTrack,
            key: Some(Key::ArrowLeft),
        },
        Keybind {
            action: BindableAction::NextTrack,
            key: Some(Key::ArrowRight),
        },
        Keybind {
            action: BindableAction::FocusedUndo,
            key: Some(Key::U),
        },
        Keybind {
            action: BindableAction::FocusedRedo,
            key: Some(Key::I),
        },
        Keybind {
            action: BindableAction::FocusedOneShot,
            key: Some(Key::O),
        },
        Keybind {
            action: BindableAction::FocusedClear,
            key: Some(Key::Backspace),
        },
        Keybind {
            action: BindableAction::ToggleFocusedReverse,
            key: Some(Key::P),
        },
        Keybind {
            action: BindableAction::ToggleFocusedOneShot,
            key: Some(Key::K),
        },
        Keybind {
            action: BindableAction::ToggleFocusedSync,
            key: Some(Key::L),
        },
        Keybind {
            action: BindableAction::ToggleFocusedFxSend,
            key: Some(Key::N),
        },
    ]);

    // Input FX rack: A/S/D/F slots + F1-F4 banks
    let ifx_keys = [Key::A, Key::S, Key::D, Key::F];
    let ifx_banks = [Key::F1, Key::F2, Key::F3, Key::F4];
    for s in 0..FX_SLOTS_PER_BANK {
        kb.push(Keybind {
            action: BindableAction::InputFxSlot(s),
            key: Some(ifx_keys[s]),
        });
    }
    for b in 0..FX_BANKS {
        kb.push(Keybind {
            action: BindableAction::InputFxBank(b),
            key: Some(ifx_banks[b]),
        });
    }
    kb.push(Keybind {
        action: BindableAction::InputFxNextBank,
        key: Some(Key::Tab),
    });

    // Track FX rack: Z/X/C/V slots + F5-F8 banks
    let tfx_keys = [Key::Z, Key::X, Key::C, Key::V];
    let tfx_banks = [Key::F5, Key::F6, Key::F7, Key::F8];
    for s in 0..FX_SLOTS_PER_BANK {
        kb.push(Keybind {
            action: BindableAction::TrackFxSlot(s),
            key: Some(tfx_keys[s]),
        });
    }
    for b in 0..FX_BANKS {
        kb.push(Keybind {
            action: BindableAction::TrackFxBank(b),
            key: Some(tfx_banks[b]),
        });
    }
    kb.push(Keybind {
        action: BindableAction::TrackFxNextBank,
        key: None,
    });

    // Global transport & I/O
    kb.extend([
        Keybind {
            action: BindableAction::StartStopAll,
            key: Some(Key::Space),
        },
        Keybind {
            action: BindableAction::StartAll,
            key: Some(Key::Enter),
        },
        Keybind {
            action: BindableAction::StopAll,
            key: None,
        },
        Keybind {
            action: BindableAction::ClearAll,
            key: Some(Key::Delete),
        },
        Keybind {
            action: BindableAction::ToggleMetronome,
            key: Some(Key::M),
        },
        Keybind {
            action: BindableAction::TapTempo,
            key: Some(Key::B),
        },
        Keybind {
            action: BindableAction::ToggleMonitor,
            key: Some(Key::G),
        },
    ]);

    kb
}

pub struct LoopstationApp {
    audio: AudioSystem,
    telemetry: EngineTelemetry,
    input_devices: Vec<AudioDeviceInfo>,
    output_devices: Vec<AudioDeviceInfo>,
    start_time: Instant,
    focused_track: usize,

    // UI mirrored controls
    bpm: f32,
    quantize: bool,
    play_mode: PlayMode,
    metronome_enabled: bool,
    metronome_volume: f32,
    input_gain: f32,
    monitor_enabled: bool,
    master_volume: f32,

    // RC-505mkII style A-D x 4 banks racks
    input_fx_rack: FxRackConfig,
    track_fx_rack: FxRackConfig,
    editing_fx: Option<(FxTarget, usize)>, // (target, slot index 0..4)

    track_volumes: Vec<f32>,
    track_pans: Vec<f32>,
    track_fx_send: Vec<bool>,

    // Keybinds
    keybinds: Vec<Keybind>,
    show_keybinds: bool,
    rebinding_idx: Option<usize>,

    // Export status
    save_status: Option<(String, bool)>,
}

impl LoopstationApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_hardware_theme(&cc.egui_ctx);

        let saved = load_config();
        let mut audio = AudioSystem::new();
        if saved.buffer_size_frames == 512 {
            audio.set_buffer_size(512);
        }
        let input_devices = audio.list_input_devices();
        let output_devices = audio.list_output_devices();

        let mut keybinds = default_keybinds();
        for (action_code, key_opt) in &saved.keybinds {
            if let Some(kb) = keybinds.iter_mut().find(|k| k.action.code() == *action_code) {
                kb.key = key_opt.as_deref().and_then(parse_key);
            }
        }

        let input_fx_rack = saved.input_fx;
        let track_fx_rack = saved.track_fx;
        audio.send_command(EngineCommand::SetInputFxRack(Box::new(input_fx_rack)));
        audio.send_command(EngineCommand::SetTrackFxRack(Box::new(track_fx_rack)));

        Self {
            audio,
            telemetry: EngineTelemetry::default(),
            input_devices,
            output_devices,
            start_time: Instant::now(),
            focused_track: 0,
            bpm: 120.0,
            quantize: true,
            play_mode: PlayMode::Multi,
            metronome_enabled: false,
            metronome_volume: 0.6,
            input_gain: 1.0,
            monitor_enabled: false,
            master_volume: 0.9,
            input_fx_rack,
            track_fx_rack,
            editing_fx: None,
            track_volumes: vec![0.85; INITIAL_TRACKS],
            track_pans: vec![0.0; INITIAL_TRACKS],
            track_fx_send: vec![true; INITIAL_TRACKS],
            keybinds,
            show_keybinds: false,
            rebinding_idx: None,
            save_status: None,
        }
    }

    fn persist_config(&self) {
        let cfg = SavedConfig {
            buffer_size_frames: self.audio.buffer_size_frames,
            input_fx: self.input_fx_rack,
            track_fx: self.track_fx_rack,
            keybinds: self
                .keybinds
                .iter()
                .map(|kb| (kb.action.code(), kb.key.map(key_code)))
                .collect(),
        };
        save_config(&cfg);
    }

    fn num_tracks(&self) -> usize {
        self.track_volumes.len()
    }

    fn add_channel(&mut self) {
        let idx = self.num_tracks();
        let track = Box::new(LoopTrack::new(48000.0));
        self.audio.send_command(EngineCommand::AddTrack(track));
        self.track_volumes.push(0.85);
        self.track_pans.push(0.0);
        self.track_fx_send.push(true);
        self.keybinds.extend([
            Keybind {
                action: BindableAction::TrackRecDub(idx),
                key: None,
            },
            Keybind {
                action: BindableAction::TrackStop(idx),
                key: None,
            },
            Keybind {
                action: BindableAction::TrackOneShot(idx),
                key: None,
            },
        ]);
        self.focused_track = idx;
    }

    fn remove_channel(&mut self, idx: usize) {
        if self.num_tracks() <= 1 || idx >= self.num_tracks() {
            return;
        }
        self.audio.send_command(EngineCommand::RemoveTrack(idx));
        self.track_volumes.remove(idx);
        self.track_pans.remove(idx);
        self.track_fx_send.remove(idx);

        self.keybinds.retain(|kb| {
            !matches!(
                kb.action,
                BindableAction::TrackRecDub(i)
                    | BindableAction::TrackOneShot(i)
                    | BindableAction::TrackStop(i)
                    if i == idx
            )
        });
        for kb in &mut self.keybinds {
            match &mut kb.action {
                BindableAction::TrackRecDub(i)
                | BindableAction::TrackOneShot(i)
                | BindableAction::TrackStop(i) => {
                    if *i > idx {
                        *i -= 1;
                    }
                }
                _ => {}
            }
        }
        if self.focused_track >= self.num_tracks() {
            self.focused_track = self.num_tracks() - 1;
        }
        self.rebinding_idx = None;
    }

    fn refresh_devices(&mut self) {
        self.input_devices = self.audio.list_input_devices();
        self.output_devices = self.audio.list_output_devices();
    }

    fn key_short(&self, action: BindableAction) -> String {
        self.keybinds
            .iter()
            .find(|kb| kb.action == action)
            .and_then(|kb| kb.key)
            .map(format_key)
            .unwrap_or_default()
    }

    fn rack_mut(&mut self, target: FxTarget) -> &mut FxRackConfig {
        match target {
            FxTarget::Input => &mut self.input_fx_rack,
            FxTarget::Track => &mut self.track_fx_rack,
        }
    }

    fn rack(&self, target: FxTarget) -> &FxRackConfig {
        match target {
            FxTarget::Input => &self.input_fx_rack,
            FxTarget::Track => &self.track_fx_rack,
        }
    }

    fn sync_rack(&mut self, target: FxTarget) {
        match target {
            FxTarget::Input => {
                self.audio
                    .send_command(EngineCommand::SetInputFxRack(Box::new(self.input_fx_rack)));
            }
            FxTarget::Track => {
                self.audio
                    .send_command(EngineCommand::SetTrackFxRack(Box::new(self.track_fx_rack)));
            }
        }
        self.persist_config();
    }

    fn set_fx_bank(&mut self, target: FxTarget, bank: usize) {
        let bank = bank.min(FX_BANKS - 1);
        self.rack_mut(target).active_bank = bank;
        self.audio
            .send_command(EngineCommand::SetFxActiveBank { target, bank });
        self.persist_config();
    }

    fn set_fx_slot_enabled(&mut self, target: FxTarget, slot: usize, enabled: bool) {
        let bank = self.rack(target).active_bank;
        let slot_cfg = &mut self.rack_mut(target).banks[bank].slots[slot];
        if slot_cfg.fx_type == FxType::Bypass {
            return;
        }
        slot_cfg.enabled = enabled;
        self.audio.send_command(EngineCommand::SetFxSlotEnabled {
            target,
            bank,
            slot,
            enabled,
        });
    }

    fn trigger_action(&mut self, action: BindableAction) {
        match action {
            BindableAction::TrackRecDub(i) => {
                self.focused_track = i;
                self.audio
                    .send_command(EngineCommand::TrackAction(i, TrackCmd::RecPlayDub));
            }
            BindableAction::TrackOneShot(i) => {
                self.focused_track = i;
                self.audio
                    .send_command(EngineCommand::TrackAction(i, TrackCmd::TriggerOneShot));
            }
            BindableAction::TrackStop(i) => {
                self.focused_track = i;
                self.audio
                    .send_command(EngineCommand::TrackAction(i, TrackCmd::Stop));
            }
            BindableAction::PrevTrack => {
                let n = self.num_tracks();
                self.focused_track = (self.focused_track + n - 1) % n;
            }
            BindableAction::NextTrack => {
                let n = self.num_tracks();
                self.focused_track = (self.focused_track + 1) % n;
            }
            BindableAction::FocusedUndo => {
                let i = self.focused_track;
                self.audio
                    .send_command(EngineCommand::TrackAction(i, TrackCmd::Undo));
            }
            BindableAction::FocusedRedo => {
                let i = self.focused_track;
                self.audio
                    .send_command(EngineCommand::TrackAction(i, TrackCmd::Redo));
            }
            BindableAction::FocusedOneShot => {
                let i = self.focused_track;
                self.audio
                    .send_command(EngineCommand::TrackAction(i, TrackCmd::TriggerOneShot));
            }
            BindableAction::FocusedClear => {
                let i = self.focused_track;
                self.audio
                    .send_command(EngineCommand::TrackAction(i, TrackCmd::Clear));
            }
            BindableAction::ToggleFocusedOneShot => {
                let i = self.focused_track;
                if let Some(t) = self.telemetry.tracks.get(i) {
                    self.audio
                        .send_command(EngineCommand::SetTrackOneShot(i, !t.one_shot));
                }
            }
            BindableAction::ToggleFocusedReverse => {
                let i = self.focused_track;
                if let Some(t) = self.telemetry.tracks.get(i) {
                    self.audio
                        .send_command(EngineCommand::SetTrackReverse(i, !t.reverse));
                }
            }
            BindableAction::ToggleFocusedSync => {
                let i = self.focused_track;
                if let Some(t) = self.telemetry.tracks.get(i) {
                    self.audio
                        .send_command(EngineCommand::SetTrackLoopSync(i, !t.loop_sync));
                }
            }
            BindableAction::ToggleFocusedFxSend => {
                let i = self.focused_track;
                if i < self.track_fx_send.len() {
                    let next = !self.track_fx_send[i];
                    self.track_fx_send[i] = next;
                    self.audio
                        .send_command(EngineCommand::SetTrackFxSend(i, next));
                }
            }
            BindableAction::InputFxSlot(s) => {
                let bank = self.input_fx_rack.active_bank;
                let slot = self.input_fx_rack.banks[bank].slots[s];
                match slot.trigger {
                    FxTriggerMode::Toggle => self.set_fx_slot_enabled(FxTarget::Input, s, !slot.enabled),
                    FxTriggerMode::Momentary => self.set_fx_slot_enabled(FxTarget::Input, s, true),
                }
            }
            BindableAction::InputFxBank(b) => self.set_fx_bank(FxTarget::Input, b),
            BindableAction::InputFxNextBank => {
                let next = (self.input_fx_rack.active_bank + 1) % FX_BANKS;
                self.set_fx_bank(FxTarget::Input, next);
            }
            BindableAction::TrackFxSlot(s) => {
                let bank = self.track_fx_rack.active_bank;
                let slot = self.track_fx_rack.banks[bank].slots[s];
                match slot.trigger {
                    FxTriggerMode::Toggle => self.set_fx_slot_enabled(FxTarget::Track, s, !slot.enabled),
                    FxTriggerMode::Momentary => self.set_fx_slot_enabled(FxTarget::Track, s, true),
                }
            }
            BindableAction::TrackFxBank(b) => self.set_fx_bank(FxTarget::Track, b),
            BindableAction::TrackFxNextBank => {
                let next = (self.track_fx_rack.active_bank + 1) % FX_BANKS;
                self.set_fx_bank(FxTarget::Track, next);
            }
            BindableAction::StartStopAll => {
                let any_active = self.telemetry.tracks.iter().any(|t| {
                    matches!(
                        t.state,
                        TrackState::Playing | TrackState::Overdubbing | TrackState::Recording
                    )
                });
                if any_active {
                    self.audio.send_command(EngineCommand::StopAll);
                } else {
                    self.audio.send_command(EngineCommand::StartAll);
                }
            }
            BindableAction::StopAll => {
                self.audio.send_command(EngineCommand::StopAll);
            }
            BindableAction::StartAll => {
                self.audio.send_command(EngineCommand::StartAll);
            }
            BindableAction::ClearAll => {
                self.audio.send_command(EngineCommand::ClearAll);
            }
            BindableAction::ToggleMetronome => {
                self.metronome_enabled = !self.metronome_enabled;
                self.audio
                    .send_command(EngineCommand::SetMetronomeEnabled(self.metronome_enabled));
            }
            BindableAction::TapTempo => {
                let now = self.start_time.elapsed().as_secs_f64();
                self.audio.send_command(EngineCommand::TapTempo(now));
            }
            BindableAction::ToggleMonitor => {
                self.monitor_enabled = !self.monitor_enabled;
                self.audio
                    .send_command(EngineCommand::SetMonitorEnabled(self.monitor_enabled));
            }
        }
    }

    fn handle_keyboard(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }

        if let Some(rebind_i) = self.rebinding_idx {
            let pressed = ctx.input(|i| {
                i.events.iter().find_map(|ev| {
                    if let egui::Event::Key {
                        key,
                        pressed: true,
                        repeat: false,
                        ..
                    } = ev
                    {
                        Some(*key)
                    } else {
                        None
                    }
                })
            });
            if let Some(key) = pressed {
                if key != Key::Escape {
                    self.keybinds[rebind_i].key = Some(key);
                    self.persist_config();
                }
                self.rebinding_idx = None;
            }
            return;
        }

        let mut pressed_actions = Vec::new();
        let mut released_fx = Vec::new();
        let mut shift_bank = None;

        ctx.input(|i| {
            let shift = i.modifiers.shift;
            if shift {
                // Quick bank select: Shift+A/S/D/F -> Input FX B1-B4, Shift+Z/X/C/V -> Track FX B1-B4
                for (b, key) in [Key::A, Key::S, Key::D, Key::F].iter().enumerate() {
                    if i.key_pressed(*key) {
                        shift_bank = Some((FxTarget::Input, b));
                    }
                }
                for (b, key) in [Key::Z, Key::X, Key::C, Key::V].iter().enumerate() {
                    if i.key_pressed(*key) {
                        shift_bank = Some((FxTarget::Track, b));
                    }
                }
            }

            if shift_bank.is_none() {
                for kb in &self.keybinds {
                    if let Some(k) = kb.key {
                        if i.key_pressed(k) {
                            pressed_actions.push(kb.action);
                        }
                        if i.key_released(k) {
                            match kb.action {
                                BindableAction::InputFxSlot(s) => {
                                    released_fx.push((FxTarget::Input, s))
                                }
                                BindableAction::TrackFxSlot(s) => {
                                    released_fx.push((FxTarget::Track, s))
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
        });

        if let Some((target, bank)) = shift_bank {
            self.set_fx_bank(target, bank);
            return;
        }

        for action in pressed_actions {
            self.trigger_action(action);
        }

        // Release momentary FX slots cleanly when key goes up
        for (target, slot) in released_fx {
            let bank = self.rack(target).active_bank;
            if self.rack(target).banks[bank].slots[slot].trigger == FxTriggerMode::Momentary {
                self.set_fx_slot_enabled(target, slot, false);
            }
        }
    }

    fn render_fx_rack_panel(
        &mut self,
        ui: &mut egui::Ui,
        target: FxTarget,
        width: f32,
        height: f32,
        horizontal_compact: bool,
    ) {
        let title = match target {
            FxTarget::Input => "INPUT FX",
            FxTarget::Track => "TRACK FX",
        };
        let accent = match target {
            FxTarget::Input => BOSS_RED,
            FxTarget::Track => BOSS_AMBER,
        };
        let active_bank = self.rack(target).active_bank;
        let any_on = self
            .rack(target)
            .active_slots()
            .iter()
            .any(|s| s.enabled && s.fx_type != FxType::Bypass);

        egui::Frame::none()
            .fill(PANEL_BG)
            .inner_margin(egui::Margin::symmetric(10.0, 8.0))
            .show(ui, |ui| {
                let inner_w = (width - 20.0).max(200.0);
                ui.set_min_size(Vec2::new(inner_w, (height - 16.0).max(52.0)));

                if horizontal_compact {
                    // Clean Track FX bar: always shows all 4 A-D cards with main fader, never clips
                    let use_two_rows = inner_w < 1180.0;
                    if use_two_rows {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                draw_led_dot(ui, any_on, accent, 11.0);
                                ui.add_space(3.0);
                                ui.label(
                                    RichText::new(title).size(10.5).strong().color(SILKSCREEN),
                                );
                                ui.add_space(6.0);
                                for b in 0..FX_BANKS {
                                    let bank_lbl = format!("B{}", b + 1);
                                    if draw_hw_switch(
                                        ui,
                                        active_bank == b,
                                        &bank_lbl,
                                        accent,
                                        Vec2::new(28.0, 18.0),
                                        true,
                                    )
                                    .clicked()
                                    {
                                        self.set_fx_bank(target, b);
                                    }
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if draw_hw_switch(
                                            ui,
                                            false,
                                            "ALL OFF",
                                            BOSS_RED,
                                            Vec2::new(50.0, 18.0),
                                            any_on,
                                        )
                                        .clicked()
                                        {
                                            for s in 0..FX_SLOTS_PER_BANK {
                                                self.set_fx_slot_enabled(target, s, false);
                                            }
                                        }
                                    },
                                );
                            });
                            ui.add_space(4.0);
                            let gap = 6.0;
                            let card_w = ((inner_w - gap) * 0.5).max(120.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                self.render_fx_slot_card_grid(ui, target, 0, card_w);
                                self.render_fx_slot_card_grid(ui, target, 1, card_w);
                            });
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                self.render_fx_slot_card_grid(ui, target, 2, card_w);
                                self.render_fx_slot_card_grid(ui, target, 3, card_w);
                            });
                        });
                    } else {
                        ui.horizontal(|ui| {
                            draw_led_dot(ui, any_on, accent, 11.0);
                            ui.add_space(3.0);
                            ui.label(RichText::new(title).size(10.5).strong().color(SILKSCREEN));
                            ui.add_space(6.0);

                            for b in 0..FX_BANKS {
                                let bank_lbl = format!("B{}", b + 1);
                                if draw_hw_switch(
                                    ui,
                                    active_bank == b,
                                    &bank_lbl,
                                    accent,
                                    Vec2::new(28.0, 20.0),
                                    true,
                                )
                                .clicked()
                                {
                                    self.set_fx_bank(target, b);
                                }
                            }
                            ui.add_space(8.0);

                            let used_w = 220.0;
                            let slot_gap = 6.0;
                            let slot_w =
                                ((inner_w - used_w - slot_gap * 3.0) / 4.0).max(180.0);

                            for s in 0..FX_SLOTS_PER_BANK {
                                if s > 0 {
                                    ui.add_space(slot_gap);
                                }
                                self.render_fx_slot_card_grid(ui, target, s, slot_w);
                            }
                        });
                    }
                } else {
                    // Top-left 2x2 A-D grid (used for Input FX)
                    ui.horizontal(|ui| {
                        draw_led_dot(ui, any_on, accent, 11.0);
                        ui.add_space(4.0);
                        ui.label(RichText::new(title).size(10.5).strong().color(SILKSCREEN));
                        ui.add_space(6.0);

                        for b in 0..FX_BANKS {
                            let bank_lbl = format!("B{}", b + 1);
                            if draw_hw_switch(
                                ui,
                                active_bank == b,
                                &bank_lbl,
                                accent,
                                Vec2::new(26.0, 17.0),
                                true,
                            )
                            .clicked()
                            {
                                self.set_fx_bank(target, b);
                            }
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if draw_hw_switch(
                                ui,
                                false,
                                "ALL OFF",
                                BOSS_RED,
                                Vec2::new(50.0, 17.0),
                                any_on,
                            )
                            .clicked()
                            {
                                for s in 0..FX_SLOTS_PER_BANK {
                                    self.set_fx_slot_enabled(target, s, false);
                                }
                            }
                        });
                    });

                    ui.add_space(6.0);

                    let gap = 6.0;
                    let card_w = ((inner_w - gap) * 0.5).max(120.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        self.render_fx_slot_card_grid(ui, target, 0, card_w);
                        self.render_fx_slot_card_grid(ui, target, 1, card_w);
                    });
                    ui.add_space(5.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        self.render_fx_slot_card_grid(ui, target, 2, card_w);
                        self.render_fx_slot_card_grid(ui, target, 3, card_w);
                    });
                }
            });
    }

    fn render_fx_slot_card_grid(
        &mut self,
        ui: &mut egui::Ui,
        target: FxTarget,
        slot_idx: usize,
        width: f32,
    ) {
        let bank = self.rack(target).active_bank;
        let mut slot = self.rack(target).banks[bank].slots[slot_idx];
        let accent = match target {
            FxTarget::Input => BOSS_RED,
            FxTarget::Track => BOSS_AMBER,
        };
        let key_action = match target {
            FxTarget::Input => BindableAction::InputFxSlot(slot_idx),
            FxTarget::Track => BindableAction::TrackFxSlot(slot_idx),
        };
        let key_lbl = self.key_short(key_action);
        let (main_lbl, _, _, _) = slot.fx_type.param_labels();
        let (def_main, _, _, _) = slot.fx_type.default_params();
        let mut rack_dirty = false;
        let mut toggled = false;

        egui::Frame::none()
            .fill(WELL_BG)
            .stroke(Stroke::new(
                1.0_f32,
                if slot.enabled && slot.fx_type != FxType::Bypass {
                    accent
                } else {
                    SEAM
                },
            ))
            .rounding(Rounding::same(3.0))
            .inner_margin(egui::Margin::symmetric(6.0, 5.0))
            .show(ui, |ui| {
                let iw = (width - 14.0).max(96.0);
                ui.set_width(iw);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        let pad_lbl = if key_lbl.is_empty() {
                            slot_letter(slot_idx).to_string()
                        } else {
                            format!("{}·{key_lbl}", slot_letter(slot_idx))
                        };
                        if draw_hw_switch(
                            ui,
                            slot.enabled && slot.fx_type != FxType::Bypass,
                            &pad_lbl,
                            accent,
                            Vec2::new(40.0, 18.0),
                            slot.fx_type != FxType::Bypass,
                        )
                        .clicked()
                        {
                            toggled = true;
                        }

                        let combo_id = format!("{:?}_b{bank}_s{slot_idx}_grid", target);
                        let combo_w = (iw - 122.0).max(46.0);
                        egui::ComboBox::from_id_salt(combo_id)
                            .width(combo_w)
                            .height(320.0)
                            .selected_text(slot.fx_type.short_name())
                            .show_ui(ui, |ui| {
                                for &ft in FxType::available_for(target) {
                                    if ui
                                        .selectable_label(slot.fx_type == ft, ft.display_name())
                                        .clicked()
                                    {
                                        slot.set_type(ft);
                                        rack_dirty = true;
                                    }
                                }
                            });

                        if draw_hw_switch(
                            ui,
                            slot.trigger == FxTriggerMode::Momentary,
                            slot.trigger.short_label(),
                            BOSS_AMBER,
                            Vec2::new(28.0, 18.0),
                            true,
                        )
                        .on_hover_text("TGL = tap on/off · MOM = hold key to activate")
                        .clicked()
                        {
                            slot.trigger = match slot.trigger {
                                FxTriggerMode::Toggle => FxTriggerMode::Momentary,
                                FxTriggerMode::Momentary => FxTriggerMode::Toggle,
                            };
                            rack_dirty = true;
                        }

                        let is_editing = self.editing_fx == Some((target, slot_idx));
                        if draw_hw_switch(
                            ui,
                            is_editing,
                            "ED",
                            SILKSCREEN,
                            Vec2::new(22.0, 18.0),
                            slot.fx_type != FxType::Bypass,
                        )
                        .on_hover_text("Edit full effect parameters")
                        .clicked()
                        {
                            self.editing_fx = if is_editing {
                                None
                            } else {
                                Some((target, slot_idx))
                            };
                        }
                    });

                    ui.add_space(3.0);

                    if draw_hw_fader(
                        ui,
                        main_lbl,
                        &mut slot.main,
                        0.0..=1.0,
                        def_main,
                        iw,
                        accent,
                        false,
                        |v| format!("{:.0}", v * 100.0),
                        "Main effect control (double-click to reset)",
                    ) {
                        rack_dirty = true;
                    }
                });
            });

        if rack_dirty {
            self.rack_mut(target).banks[bank].slots[slot_idx] = slot;
            self.sync_rack(target);
        }
        if toggled {
            self.set_fx_slot_enabled(target, slot_idx, !slot.enabled);
        }
    }

    fn render_top_deck(&mut self, ui: &mut egui::Ui) {
        let total_w = ui.available_width();
        let top_h = 160.0;
        let left_w = (total_w * 0.42).max(290.0);
        let center_w = (total_w * 0.23).max(206.0);
        let right_w = (total_w - left_w - center_w - 2.0).max(230.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;

            // ── LEFT PANEL: INPUT FX A-D x 4 BANKS ───────────────────────
            ui.allocate_ui_with_layout(
                Vec2::new(left_w, top_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    self.render_fx_rack_panel(ui, FxTarget::Input, left_w, top_h, false);
                },
            );

            draw_vertical_seam(ui, top_h);

            // ── CENTER PANEL: LCD & TRANSPORT ────────────────────────────
            ui.allocate_ui_with_layout(
                Vec2::new(center_w, top_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    egui::Frame::none()
                        .fill(CHASSIS_BG)
                        .inner_margin(egui::Margin::symmetric(10.0, 10.0))
                        .show(ui, |ui| {
                            let inner_w = center_w - 20.0;
                            ui.set_min_size(Vec2::new(inner_w, top_h - 20.0));

                            egui::Frame::none()
                                .fill(WELL_BG)
                                .stroke(Stroke::new(1.5_f32, Color32::from_rgb(56, 58, 64)))
                                .rounding(Rounding::same(2.0))
                                .inner_margin(egui::Margin::symmetric(10.0, 6.0))
                                .show(ui, |ui| {
                                    ui.set_width(inner_w - 20.0);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new("RC-505mkII")
                                                .monospace()
                                                .size(9.5)
                                                .color(SILKSCREEN_DIM),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                for b in (0..4).rev() {
                                                    let active = self.telemetry.current_beat == b
                                                        && (self.metronome_enabled
                                                            || self.telemetry.tracks.iter().any(|t| {
                                                                matches!(
                                                                    t.state,
                                                                    TrackState::Playing
                                                                        | TrackState::Overdubbing
                                                                )
                                                            }));
                                                    let col = if b == 0 {
                                                        BOSS_RED
                                                    } else {
                                                        BOSS_GREEN
                                                    };
                                                    draw_led_dot(ui, active, col, 10.0);
                                                }
                                            },
                                        );
                                    });
                                    ui.horizontal(|ui| {
                                        let bpm_drag = ui.add(
                                            egui::DragValue::new(&mut self.bpm)
                                                .range(40.0..=240.0)
                                                .speed(0.5)
                                                .fixed_decimals(1)
                                                .suffix(" BPM"),
                                        );
                                        if bpm_drag.changed() {
                                            self.audio
                                                .send_command(EngineCommand::SetMasterBpm(self.bpm));
                                        }
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                let mode_txt = match self.play_mode {
                                                    PlayMode::Multi => "MULTI",
                                                    PlayMode::Single => "SINGLE",
                                                };
                                                ui.label(
                                                    RichText::new(mode_txt)
                                                        .monospace()
                                                        .size(10.0)
                                                        .strong()
                                                        .color(if self.play_mode == PlayMode::Single {
                                                            BOSS_AMBER
                                                        } else {
                                                            SILKSCREEN
                                                        }),
                                                );
                                            },
                                        );
                                    });
                                    let status_line = match &self.save_status {
                                        Some((msg, _)) => msg.clone(),
                                        None => {
                                            let active_n = self
                                                .telemetry
                                                .tracks
                                                .iter()
                                                .filter(|t| {
                                                    matches!(
                                                        t.state,
                                                        TrackState::Playing
                                                            | TrackState::Overdubbing
                                                            | TrackState::Recording
                                                    )
                                                })
                                                .count();
                                            format!(
                                                "TRK {:02} · ACT {:02} · QNT {}",
                                                self.focused_track + 1,
                                                active_n,
                                                if self.quantize { "ON" } else { "OFF" }
                                            )
                                        }
                                    };
                                    ui.label(
                                        RichText::new(status_line)
                                            .monospace()
                                            .size(9.5)
                                            .color(Color32::from_rgb(172, 176, 184)),
                                    );
                                });

                            ui.add_space(6.0);

                            let sw_gap = 4.0;
                            let sw_w = ((inner_w - sw_gap * 3.0) / 4.0).max(38.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = sw_gap;
                                let tap_lbl = match self.key_short(BindableAction::TapTempo) {
                                    k if k.is_empty() => "TAP".to_string(),
                                    k => format!("TAP·{k}"),
                                };
                                if draw_hw_switch(
                                    ui,
                                    false,
                                    &tap_lbl,
                                    SILKSCREEN,
                                    Vec2::new(sw_w, 20.0),
                                    true,
                                )
                                .clicked()
                                {
                                    self.trigger_action(BindableAction::TapTempo);
                                }
                                let met_lbl = match self.key_short(BindableAction::ToggleMetronome) {
                                    k if k.is_empty() => "MET".to_string(),
                                    k => format!("MET·{k}"),
                                };
                                if draw_hw_switch(
                                    ui,
                                    self.metronome_enabled,
                                    &met_lbl,
                                    BOSS_GREEN,
                                    Vec2::new(sw_w, 20.0),
                                    true,
                                )
                                .clicked()
                                {
                                    self.trigger_action(BindableAction::ToggleMetronome);
                                }
                                if draw_hw_switch(
                                    ui,
                                    self.quantize,
                                    "QNT",
                                    BOSS_GREEN,
                                    Vec2::new(sw_w, 20.0),
                                    true,
                                )
                                .clicked()
                                {
                                    self.quantize = !self.quantize;
                                    self.audio
                                        .send_command(EngineCommand::SetQuantize(self.quantize));
                                }
                                if draw_hw_switch(
                                    ui,
                                    self.play_mode == PlayMode::Single,
                                    match self.play_mode {
                                        PlayMode::Multi => "MULTI",
                                        PlayMode::Single => "SNGL",
                                    },
                                    BOSS_AMBER,
                                    Vec2::new(sw_w, 20.0),
                                    true,
                                )
                                .clicked()
                                {
                                    self.play_mode = match self.play_mode {
                                        PlayMode::Multi => PlayMode::Single,
                                        PlayMode::Single => PlayMode::Multi,
                                    };
                                    self.audio
                                        .send_command(EngineCommand::SetPlayMode(self.play_mode));
                                }
                            });

                            ui.add_space(5.0);

                            let tr_w = ((inner_w - sw_gap * 2.0) / 3.0).max(50.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = sw_gap;
                                let start_key = self.key_short(BindableAction::StartAll);
                                if draw_hw_pad(
                                    ui,
                                    "START",
                                    &start_key,
                                    Vec2::new(tr_w, 32.0),
                                    Color32::from_rgb(20, 48, 30),
                                    BOSS_GREEN,
                                    false,
                                    true,
                                )
                                .clicked()
                                {
                                    self.trigger_action(BindableAction::StartAll);
                                }
                                let stop_key = self.key_short(BindableAction::StartStopAll);
                                if draw_hw_pad(
                                    ui,
                                    "STOP",
                                    &stop_key,
                                    Vec2::new(tr_w, 32.0),
                                    Color32::from_rgb(56, 20, 22),
                                    BOSS_RED,
                                    false,
                                    true,
                                )
                                .clicked()
                                {
                                    self.trigger_action(BindableAction::StopAll);
                                }
                                let clr_key = self.key_short(BindableAction::ClearAll);
                                if draw_hw_pad(
                                    ui,
                                    "CLEAR",
                                    &clr_key,
                                    Vec2::new(tr_w, 32.0),
                                    Color32::from_rgb(30, 32, 36),
                                    SILKSCREEN,
                                    false,
                                    true,
                                )
                                .clicked()
                                {
                                    self.trigger_action(BindableAction::ClearAll);
                                }
                            });

                            ui.add_space(5.0);

                            if draw_hw_fader(
                                ui,
                                "MET",
                                &mut self.metronome_volume,
                                0.0..=1.0,
                                0.6,
                                inner_w,
                                BOSS_GREEN,
                                false,
                                |v| format!("{:.0}%", v * 100.0),
                                "Metronome click volume (double-click to reset)",
                            ) {
                                self.audio.send_command(EngineCommand::SetMetronomeVolume(
                                    self.metronome_volume,
                                ));
                            }
                        });
                },
            );

            draw_vertical_seam(ui, top_h);

            // ── RIGHT PANEL: AUDIO I/O & OUTPUT ──────────────────────────
            ui.allocate_ui_with_layout(
                Vec2::new(right_w, top_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    egui::Frame::none()
                        .fill(PANEL_BG)
                        .inner_margin(egui::Margin::symmetric(10.0, 10.0))
                        .show(ui, |ui| {
                            let inner_w = right_w - 20.0;
                            ui.set_min_size(Vec2::new(inner_w, top_h - 20.0));

                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("OUTPUT / I/O")
                                        .size(10.5)
                                        .strong()
                                        .color(SILKSCREEN),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let mon_base =
                                            if self.monitor_enabled { "MON ON" } else { "MON" };
                                        let mon_lbl =
                                            match self.key_short(BindableAction::ToggleMonitor) {
                                                k if k.is_empty() => mon_base.to_string(),
                                                k => format!("{mon_base}·{k}"),
                                            };
                                        if draw_hw_switch(
                                            ui,
                                            self.monitor_enabled,
                                            &mon_lbl,
                                            BOSS_AMBER,
                                            Vec2::new(72.0, 17.0),
                                            true,
                                        )
                                        .clicked()
                                        {
                                            self.trigger_action(BindableAction::ToggleMonitor);
                                        }
                                        ui.add_space(4.0);
                                        if draw_hw_switch(
                                            ui,
                                            false,
                                            "RFR",
                                            SILKSCREEN,
                                            Vec2::new(34.0, 17.0),
                                            true,
                                        )
                                        .on_hover_text("Refresh audio devices")
                                        .clicked()
                                        {
                                            self.refresh_devices();
                                        }
                                    },
                                );
                            });
                            ui.add_space(5.0);

                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    [28.0, 18.0],
                                    egui::Label::new(
                                        RichText::new("IN").size(9.5).strong().color(SILKSCREEN_DIM),
                                    ),
                                );
                                let cur_in = self.audio.current_input_name.clone();
                                let cur_in_str = cur_in.as_deref().unwrap_or("default");
                                let in_w = (inner_w - 46.0).max(80.0);
                                egui::ComboBox::from_id_salt("rc_in_dev")
                                    .width(in_w)
                                    .selected_text(short_label(cur_in_str, 24))
                                    .show_ui(ui, |ui| {
                                        for dev in &self.input_devices {
                                            let lbl = if dev.is_default {
                                                format!("{} (default)", dev.name)
                                            } else {
                                                dev.name.clone()
                                            };
                                            if ui
                                                .selectable_label(cur_in_str == dev.name, lbl)
                                                .clicked()
                                            {
                                                let _ = self.audio.select_input_device(&dev.name);
                                            }
                                        }
                                    });
                            });

                            ui.add_space(2.0);

                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    [28.0, 18.0],
                                    egui::Label::new(
                                        RichText::new("OUT")
                                            .size(9.5)
                                            .strong()
                                            .color(SILKSCREEN_DIM),
                                    ),
                                );
                                let cur_out = self.audio.current_output_name.clone();
                                let cur_out_str = cur_out.as_deref().unwrap_or("default");
                                let buf_w = 56.0;
                                let out_w = (inner_w - 46.0 - buf_w - 8.0).max(56.0);
                                egui::ComboBox::from_id_salt("rc_out_dev")
                                    .width(out_w)
                                    .selected_text(short_label(cur_out_str, 16))
                                    .show_ui(ui, |ui| {
                                        for dev in &self.output_devices {
                                            let lbl = if dev.is_default {
                                                format!("{} (default)", dev.name)
                                            } else {
                                                dev.name.clone()
                                            };
                                            if ui
                                                .selectable_label(cur_out_str == dev.name, lbl)
                                                .clicked()
                                            {
                                                let _ = self.audio.select_output_device(&dev.name);
                                            }
                                        }
                                    });
                                let cur_buf = self.audio.buffer_size_frames;
                                egui::ComboBox::from_id_salt("rc_buf_sz")
                                    .width(buf_w)
                                    .selected_text(format!("{cur_buf}"))
                                    .show_ui(ui, |ui| {
                                        for sz in [256_u32, 512] {
                                            if ui
                                                .selectable_label(
                                                    cur_buf == sz,
                                                    format!("{sz} smp"),
                                                )
                                                .clicked()
                                            {
                                                self.audio.set_buffer_size(sz);
                                                self.persist_config();
                                            }
                                        }
                                    });
                            });

                            ui.add_space(4.0);

                            let fader_w = (inner_w * 0.62).max(100.0);
                            let meter_w = (inner_w - fader_w - 10.0).max(36.0);
                            ui.horizontal(|ui| {
                                if draw_hw_fader(
                                    ui,
                                    "GAIN",
                                    &mut self.input_gain,
                                    0.0..=2.5,
                                    1.0,
                                    fader_w,
                                    BOSS_RED,
                                    false,
                                    |v| format!("{:.0}%", v * 100.0),
                                    "Input mic gain (double-click to reset)",
                                ) {
                                    self.audio
                                        .send_command(EngineCommand::SetInputGain(self.input_gain));
                                }
                                draw_stereo_meter(
                                    ui,
                                    self.telemetry.input_peak_l,
                                    self.telemetry.input_peak_r,
                                    meter_w,
                                    12.0,
                                );
                            });
                            ui.horizontal(|ui| {
                                if draw_hw_fader(
                                    ui,
                                    "MSTR",
                                    &mut self.master_volume,
                                    0.0..=1.25,
                                    0.9,
                                    fader_w,
                                    BOSS_GREEN,
                                    false,
                                    |v| format!("{:.0}%", v * 100.0),
                                    "Master output volume (double-click to reset)",
                                ) {
                                    self.audio.send_command(EngineCommand::SetMasterVolume(
                                        self.master_volume,
                                    ));
                                }
                                draw_stereo_meter(
                                    ui,
                                    self.telemetry.master_peak_l,
                                    self.telemetry.master_peak_r,
                                    meter_w,
                                    12.0,
                                );
                            });

                            ui.add_space(5.0);

                            let ug = 5.0;
                            let uw = ((inner_w - ug * 2.0 - 8.0) / 3.0).max(48.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = ug;
                                if draw_hw_switch(
                                    ui,
                                    self.show_keybinds,
                                    "KEYS",
                                    SILKSCREEN,
                                    Vec2::new(uw, 20.0),
                                    true,
                                )
                                .clicked()
                                {
                                    self.show_keybinds = !self.show_keybinds;
                                }
                                if draw_hw_switch(
                                    ui,
                                    false,
                                    "+ CH",
                                    SILKSCREEN,
                                    Vec2::new(uw, 20.0),
                                    true,
                                )
                                .clicked()
                                {
                                    self.add_channel();
                                }
                                if draw_hw_switch(
                                    ui,
                                    false,
                                    "SAVE",
                                    BOSS_GREEN,
                                    Vec2::new(uw, 20.0),
                                    true,
                                )
                                .clicked()
                                {
                                    match self.audio.save_loops_wav() {
                                        Ok(msg) => self.save_status = Some((msg, false)),
                                        Err(err) => self.save_status = Some((err, true)),
                                    }
                                }
                            });
                        });
                },
            );
        });
    }

    fn render_channel_strip(
        &mut self,
        ui: &mut egui::Ui,
        i: usize,
        strip_w: f32,
        strip_h: f32,
    ) {
        let t = self.telemetry.tracks.get(i).copied().unwrap_or_default();
        let is_focused = self.focused_track == i;
        let state_col = state_color(t.state);
        let pad_x = if strip_w >= 260.0 { 16.0 } else { 10.0 };
        let inner_w = (strip_w - pad_x * 2.0).max(110.0);
        let wide = inner_w >= 210.0;
        let ctrl_w = inner_w.min(248.0);
        let ctrl_lead = ((inner_w - ctrl_w) * 0.5).max(0.0);

        let wheel_sz = (inner_w * 0.60).clamp(108.0, 188.0);
        let rec_h = if wide { 58.0 } else { 44.0 };
        let sub_pad_h = if wide { 34.0 } else { 28.0 };
        let sw_h = if wide { 24.0 } else { 20.0 };
        let fader_w = if wide { 92.0 } else { 56.0 };
        let meter_w = if wide { 22.0 } else { 16.0 };
        let fixed_h = 30.0 + wheel_sz + 24.0 + rec_h + sub_pad_h + sw_h * 3.0 + 24.0 + 68.0;
        let fader_h = (strip_h - fixed_h).clamp(96.0, 360.0);

        let strip_bg = if is_focused {
            Color32::from_rgb(27, 29, 34)
        } else {
            CHASSIS_BG
        };

        egui::Frame::none()
            .fill(strip_bg)
            .inner_margin(egui::Margin::symmetric(pad_x, 8.0))
            .show(ui, |ui| {
                let rect = ui.max_rect();
                if is_focused {
                    ui.painter().line_segment(
                        [
                            egui::Pos2::new(rect.min.x, rect.min.y + 1.0),
                            egui::Pos2::new(rect.max.x, rect.min.y + 1.0),
                        ],
                        Stroke::new(2.0_f32, BOSS_AMBER),
                    );
                }
                ui.set_min_size(Vec2::new(inner_w, (strip_h - 16.0).max(200.0)));
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        let led_col = if t.state != TrackState::Empty {
                            state_col
                        } else if is_focused {
                            BOSS_AMBER
                        } else {
                            BOSS_RED
                        };
                        draw_led_dot(
                            ui,
                            is_focused
                                || matches!(
                                    t.state,
                                    TrackState::Recording
                                        | TrackState::Playing
                                        | TrackState::Overdubbing
                                ),
                            led_col,
                            11.0,
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!("TRACK {}", i + 1))
                                .size(11.0)
                                .strong()
                                .color(if is_focused {
                                    SILKSCREEN
                                } else {
                                    SILKSCREEN_DIM
                                }),
                        );
                        if is_focused {
                            ui.label(
                                RichText::new("FOCUS")
                                    .monospace()
                                    .size(8.5)
                                    .color(BOSS_AMBER),
                            );
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if self.num_tracks() > 1 {
                                let x_btn = ui.add(
                                    egui::Button::new(
                                        RichText::new("x").size(10.0).color(SILKSCREEN_DIM),
                                    )
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE)
                                    .min_size(Vec2::new(16.0, 16.0)),
                                );
                                if x_btn.on_hover_text("Remove channel").clicked() {
                                    self.remove_channel(i);
                                    return;
                                }
                            }
                        });
                    });

                    ui.add_space(5.0);

                    ui.vertical_centered(|ui| {
                        if draw_loop_wheel(
                            ui,
                            i + 1,
                            t.state,
                            t.playhead_norm,
                            t.loop_seconds,
                            t.reverse,
                            t.one_shot,
                            wheel_sz,
                        )
                        .clicked()
                        {
                            self.focused_track = i;
                            self.audio
                                .send_command(EngineCommand::TrackAction(i, TrackCmd::RecPlayDub));
                        }
                    });

                    ui.add_space(6.0);

                    ui.vertical_centered(|ui| {
                        ui.horizontal(|ui| {
                            let bay_w = fader_w + 12.0 + meter_w;
                            let lead = ((inner_w - bay_w) * 0.5).max(0.0);
                            if lead > 0.0 {
                                ui.add_space(lead);
                            }
                            if draw_vertical_fader(
                                ui,
                                &mut self.track_volumes[i],
                                0.0..=1.25,
                                0.85,
                                fader_h,
                                fader_w,
                                if t.state == TrackState::Empty {
                                    SILKSCREEN
                                } else {
                                    state_col
                                },
                                "Channel volume (double-click to reset)",
                            ) {
                                self.audio.send_command(EngineCommand::SetTrackVolume(
                                    i,
                                    self.track_volumes[i],
                                ));
                            }
                            ui.add_space(12.0);
                            draw_vertical_stereo_meter(ui, t.peak_l, t.peak_r, meter_w, fader_h);
                        });
                        ui.add_space(3.0);
                        ui.label(
                            RichText::new(format!("LEVEL {:.0}%", self.track_volumes[i] * 100.0))
                                .monospace()
                                .size(9.5)
                                .color(SILKSCREEN_DIM),
                        );
                    });

                    ui.add_space(8.0);

                    ui.horizontal(|ui| {
                        if ctrl_lead > 0.0 {
                            ui.add_space(ctrl_lead);
                        }
                        ui.allocate_ui_with_layout(
                            Vec2::new(ctrl_w, (strip_h - wheel_sz - fader_h - 80.0).max(170.0)),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                let (rec_lbl, rec_fill, rec_accent, rec_lit) = match t.state {
                                    TrackState::Empty => {
                                        ("REC", Color32::from_rgb(84, 24, 26), BOSS_RED, false)
                                    }
                                    TrackState::WaitingToRec => (
                                        "WAIT",
                                        Color32::from_rgb(88, 68, 18),
                                        widgets::BOSS_YELLOW,
                                        true,
                                    ),
                                    TrackState::Recording => {
                                        ("REC", BOSS_RED.gamma_multiply(0.82), BOSS_RED, true)
                                    }
                                    TrackState::Playing => {
                                        ("DUB", Color32::from_rgb(20, 72, 42), BOSS_GREEN, true)
                                    }
                                    TrackState::Overdubbing => {
                                        ("DUB", Color32::from_rgb(92, 56, 16), BOSS_AMBER, true)
                                    }
                                    TrackState::WaitingToStop => {
                                        ("STOP", Color32::from_rgb(62, 65, 72), SILKSCREEN, true)
                                    }
                                    TrackState::Stopped => {
                                        ("PLAY", Color32::from_rgb(42, 46, 52), BOSS_GREEN, false)
                                    }
                                };
                                let rec_key = self.key_short(BindableAction::TrackRecDub(i));
                                if draw_hw_pad(
                                    ui,
                                    if t.one_shot && t.state != TrackState::Empty {
                                        "HIT"
                                    } else {
                                        rec_lbl
                                    },
                                    &rec_key,
                                    Vec2::new(ctrl_w, rec_h),
                                    rec_fill,
                                    rec_accent,
                                    rec_lit,
                                    true,
                                )
                                .clicked()
                                {
                                    self.focused_track = i;
                                    self.audio.send_command(EngineCommand::TrackAction(
                                        i,
                                        TrackCmd::RecPlayDub,
                                    ));
                                }

                                ui.add_space(5.0);

                                let gap = 6.0;
                                let half_w = ((ctrl_w - gap) * 0.5).max(40.0);
                                let has_audio = t.state != TrackState::Empty;
                                let stop_key = self.key_short(BindableAction::TrackStop(i));
                                let os_key = if is_focused {
                                    let direct = self.key_short(BindableAction::TrackOneShot(i));
                                    if direct.is_empty() {
                                        self.key_short(BindableAction::FocusedOneShot)
                                    } else {
                                        direct
                                    }
                                } else {
                                    self.key_short(BindableAction::TrackOneShot(i))
                                };
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = gap;
                                    if draw_hw_pad(
                                        ui,
                                        "STOP",
                                        &stop_key,
                                        Vec2::new(half_w, sub_pad_h),
                                        Color32::from_rgb(38, 40, 46),
                                        SILKSCREEN,
                                        t.state == TrackState::Stopped,
                                        has_audio,
                                    )
                                    .clicked()
                                    {
                                        self.focused_track = i;
                                        self.audio
                                            .send_command(EngineCommand::TrackAction(i, TrackCmd::Stop));
                                    }
                                    if draw_hw_pad(
                                        ui,
                                        "1-SHOT",
                                        &os_key,
                                        Vec2::new(half_w, sub_pad_h),
                                        Color32::from_rgb(46, 30, 32),
                                        BOSS_RED,
                                        false,
                                        has_audio,
                                    )
                                    .clicked()
                                    {
                                        self.focused_track = i;
                                        self.audio.send_command(EngineCommand::TrackAction(
                                            i,
                                            TrackCmd::TriggerOneShot,
                                        ));
                                    }
                                });

                                ui.add_space(6.0);

                                let tw = ((ctrl_w - gap * 2.0) / 3.0).max(30.0);
                                let undo_lbl = if is_focused {
                                    match self.key_short(BindableAction::FocusedUndo) {
                                        k if k.is_empty() => format!("U{}", t.undo_depth),
                                        k => format!("U{}·{k}", t.undo_depth),
                                    }
                                } else {
                                    format!("U{}", t.undo_depth)
                                };
                                let redo_lbl = if is_focused {
                                    match self.key_short(BindableAction::FocusedRedo) {
                                        k if k.is_empty() => format!("R{}", t.redo_depth),
                                        k => format!("R{}·{k}", t.redo_depth),
                                    }
                                } else {
                                    format!("R{}", t.redo_depth)
                                };
                                let clr_lbl = if is_focused {
                                    match self.key_short(BindableAction::FocusedClear) {
                                        k if k.is_empty() => "CLR".to_string(),
                                        k => format!("CLR·{k}"),
                                    }
                                } else {
                                    "CLR".to_string()
                                };
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = gap;
                                    if draw_hw_switch(
                                        ui,
                                        false,
                                        &undo_lbl,
                                        SILKSCREEN,
                                        Vec2::new(tw, sw_h),
                                        t.undo_depth > 0,
                                    )
                                    .on_hover_text("Undo")
                                    .clicked()
                                    {
                                        self.audio
                                            .send_command(EngineCommand::TrackAction(i, TrackCmd::Undo));
                                    }
                                    if draw_hw_switch(
                                        ui,
                                        false,
                                        &redo_lbl,
                                        SILKSCREEN,
                                        Vec2::new(tw, sw_h),
                                        t.redo_depth > 0,
                                    )
                                    .on_hover_text("Redo")
                                    .clicked()
                                    {
                                        self.audio
                                            .send_command(EngineCommand::TrackAction(i, TrackCmd::Redo));
                                    }
                                    if draw_hw_switch(
                                        ui,
                                        false,
                                        &clr_lbl,
                                        BOSS_RED,
                                        Vec2::new(tw, sw_h),
                                        has_audio,
                                    )
                                    .on_hover_text("Clear channel")
                                    .clicked()
                                    {
                                        self.audio
                                            .send_command(EngineCommand::TrackAction(i, TrackCmd::Clear));
                                    }
                                });

                                ui.add_space(5.0);

                                let rev_lbl = if is_focused {
                                    match self.key_short(BindableAction::ToggleFocusedReverse) {
                                        k if k.is_empty() => "REV".to_string(),
                                        k => format!("REV·{k}"),
                                    }
                                } else {
                                    "REV".to_string()
                                };
                                let os_mode_lbl = if is_focused {
                                    match self.key_short(BindableAction::ToggleFocusedOneShot) {
                                        k if k.is_empty() => "1-S".to_string(),
                                        k => format!("1-S·{k}"),
                                    }
                                } else {
                                    "1-S".to_string()
                                };
                                let sync_lbl = if is_focused {
                                    match self.key_short(BindableAction::ToggleFocusedSync) {
                                        k if k.is_empty() => "SYNC".to_string(),
                                        k => format!("SYNC·{k}"),
                                    }
                                } else {
                                    "SYNC".to_string()
                                };
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = gap;
                                    if draw_hw_switch(
                                        ui,
                                        t.reverse,
                                        &rev_lbl,
                                        BOSS_AMBER,
                                        Vec2::new(tw, sw_h),
                                        true,
                                    )
                                    .clicked()
                                    {
                                        self.audio
                                            .send_command(EngineCommand::SetTrackReverse(i, !t.reverse));
                                    }
                                    if draw_hw_switch(
                                        ui,
                                        t.one_shot,
                                        &os_mode_lbl,
                                        BOSS_RED,
                                        Vec2::new(tw, sw_h),
                                        true,
                                    )
                                    .on_hover_text("Toggle one-shot mode")
                                    .clicked()
                                    {
                                        self.audio
                                            .send_command(EngineCommand::SetTrackOneShot(i, !t.one_shot));
                                    }
                                    if draw_hw_switch(
                                        ui,
                                        t.loop_sync,
                                        &sync_lbl,
                                        SILKSCREEN,
                                        Vec2::new(tw, sw_h),
                                        true,
                                    )
                                    .clicked()
                                    {
                                        self.audio.send_command(EngineCommand::SetTrackLoopSync(
                                            i,
                                            !t.loop_sync,
                                        ));
                                    }
                                });

                                ui.add_space(6.0);

                                if draw_hw_fader(
                                    ui,
                                    "PAN",
                                    &mut self.track_pans[i],
                                    -1.0..=1.0,
                                    0.0,
                                    ctrl_w,
                                    SILKSCREEN,
                                    true,
                                    format_pan,
                                    "Stereo pan (double-click to center)",
                                ) {
                                    self.audio
                                        .send_command(EngineCommand::SetTrackPan(i, self.track_pans[i]));
                                }

                                ui.add_space(5.0);

                                // Per-track send switch into the shared RC-505mkII Track FX bus
                                let fx_send = self.track_fx_send[i];
                                let fx_lbl = if is_focused {
                                    match self.key_short(BindableAction::ToggleFocusedFxSend) {
                                        k if k.is_empty() => {
                                            if fx_send { "FX SEND ON" } else { "FX SEND OFF" }.to_string()
                                        }
                                        k => format!(
                                            "{}·{k}",
                                            if fx_send { "FX ON" } else { "FX OFF" }
                                        ),
                                    }
                                } else {
                                    if fx_send { "FX SEND ON" } else { "FX SEND OFF" }.to_string()
                                };
                                if draw_hw_switch(
                                    ui,
                                    fx_send,
                                    &fx_lbl,
                                    BOSS_AMBER,
                                    Vec2::new(ctrl_w, sw_h),
                                    true,
                                )
                                .on_hover_text("Route this track through the shared Track FX bus")
                                .clicked()
                                {
                                    let next = !fx_send;
                                    self.track_fx_send[i] = next;
                                    self.audio
                                        .send_command(EngineCommand::SetTrackFxSend(i, next));
                                }
                            },
                        );
                    });
                });
            });
    }
}

impl eframe::App for LoopstationApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(tel) = self.audio.poll_telemetry() {
            if (tel.bpm - self.bpm).abs() > 0.25 {
                self.bpm = tel.bpm;
            }
            self.telemetry = tel;
        }

        self.handle_keyboard(ctx);
        ctx.request_repaint_after(std::time::Duration::from_millis(16));

        // Top Deck: Input FX (A-D x 4) | LCD & Transport | Output / I/O
        egui::TopBottomPanel::top("rc505_top_deck")
            .frame(egui::Frame::none().fill(PANEL_BG))
            .show(ctx, |ui| {
                self.render_top_deck(ui);
                let rect = ui.max_rect();
                ui.painter().line_segment(
                    [
                        egui::Pos2::new(rect.min.x, rect.max.y - 0.5),
                        egui::Pos2::new(rect.max.x, rect.max.y - 0.5),
                    ],
                    Stroke::new(1.0_f32, SEAM),
                );
            });

        // Slim Shared Track FX Rack Bar (RC-505mkII A-D x 4 banks)
        egui::TopBottomPanel::top("rc505_track_fx_bar")
            .frame(egui::Frame::none().fill(PANEL_BG))
            .show(ctx, |ui| {
                let w = ui.available_width();
                self.render_fx_rack_panel(ui, FxTarget::Track, w, 44.0, true);
                let rect = ui.max_rect();
                ui.painter().line_segment(
                    [
                        egui::Pos2::new(rect.min.x, rect.max.y - 0.5),
                        egui::Pos2::new(rect.max.x, rect.max.y - 0.5),
                    ],
                    Stroke::new(1.0_f32, SEAM),
                );
            });

        // Main Console Deck: Full-height 5-column channel strips
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(CHASSIS_BG))
            .show(ctx, |ui| {
                let n = self.num_tracks();
                let avail = ui.available_size();
                let cols = 5_usize;
                let seam_total = (cols.saturating_sub(1)) as f32;
                let strip_w = ((avail.x - seam_total) / cols as f32).max(160.0);
                let num_rows = (n + cols - 1) / cols;
                let strip_h = if num_rows == 1 {
                    avail.y.max(430.0)
                } else {
                    (avail.y / 2.0).max(460.0)
                };

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut row_start = 0;
                        while row_start < n {
                            let row_end = (row_start + cols).min(n);
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::ZERO;
                                for idx in row_start..row_end {
                                    if idx > row_start {
                                        draw_vertical_seam(ui, strip_h);
                                    }
                                    if idx < self.num_tracks() {
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(strip_w, strip_h),
                                            egui::Layout::top_down(egui::Align::Min),
                                            |ui| {
                                                self.render_channel_strip(
                                                    ui, idx, strip_w, strip_h,
                                                );
                                            },
                                        );
                                    }
                                }
                            });
                            if row_end < n {
                                let r = ui.max_rect();
                                ui.painter().line_segment(
                                    [
                                        egui::Pos2::new(r.min.x, r.max.y),
                                        egui::Pos2::new(r.max.x, r.max.y),
                                    ],
                                    Stroke::new(1.0_f32, SEAM),
                                );
                            }
                            row_start = row_end;
                        }
                    });
            });

        // Expandable FX Slot EDIT Drawer
        if let Some((target, slot_idx)) = self.editing_fx {
            let bank = self.rack(target).active_bank;
            let mut slot = self.rack(target).banks[bank].slots[slot_idx];
            let mut open = true;
            let title = format!(
                "{} FX · Bank {} · Slot {} — {}",
                match target {
                    FxTarget::Input => "INPUT",
                    FxTarget::Track => "TRACK",
                },
                bank + 1,
                slot_letter(slot_idx),
                slot.fx_type.display_name()
            );
            let accent = match target {
                FxTarget::Input => BOSS_RED,
                FxTarget::Track => BOSS_AMBER,
            };
            let mut dirty = false;
            let mut toggled = false;

            egui::Window::new(title)
                .open(&mut open)
                .resizable(false)
                .default_width(320.0)
                .frame(
                    egui::Frame::window(&ctx.style())
                        .fill(PANEL_BG)
                        .stroke(Stroke::new(1.0_f32, SEAM))
                        .rounding(Rounding::same(4.0))
                        .inner_margin(egui::Margin::same(12.0)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        if draw_hw_switch(
                            ui,
                            slot.enabled && slot.fx_type != FxType::Bypass,
                            if slot.enabled { "ON" } else { "OFF" },
                            accent,
                            Vec2::new(48.0, 22.0),
                            slot.fx_type != FxType::Bypass,
                        )
                        .clicked()
                        {
                            toggled = true;
                        }
                        if draw_hw_switch(
                            ui,
                            slot.trigger == FxTriggerMode::Momentary,
                            if slot.trigger == FxTriggerMode::Momentary {
                                "MOMENTARY (HOLD)"
                            } else {
                                "TOGGLE (LATCH)"
                            },
                            BOSS_AMBER,
                            Vec2::new(140.0, 22.0),
                            true,
                        )
                        .clicked()
                        {
                            slot.trigger = match slot.trigger {
                                FxTriggerMode::Toggle => FxTriggerMode::Momentary,
                                FxTriggerMode::Momentary => FxTriggerMode::Toggle,
                            };
                            dirty = true;
                        }
                    });
                    ui.add_space(10.0);

                    let (l0, l1, l2, l3) = slot.fx_type.param_labels();
                    let (d0, d1, d2, d3) = slot.fx_type.default_params();
                    let fw = 280.0;
                    dirty |= draw_hw_fader(
                        ui,
                        l0,
                        &mut slot.main,
                        0.0..=1.0,
                        d0,
                        fw,
                        accent,
                        false,
                        |v| format!("{:.0}%", v * 100.0),
                        "Primary parameter",
                    );
                    ui.add_space(6.0);
                    dirty |= draw_hw_fader(
                        ui,
                        l1,
                        &mut slot.p1,
                        0.0..=1.0,
                        d1,
                        fw,
                        SILKSCREEN,
                        false,
                        |v| format!("{:.0}%", v * 100.0),
                        "Parameter 1",
                    );
                    ui.add_space(6.0);
                    dirty |= draw_hw_fader(
                        ui,
                        l2,
                        &mut slot.p2,
                        0.0..=1.0,
                        d2,
                        fw,
                        SILKSCREEN,
                        false,
                        |v| format!("{:.0}%", v * 100.0),
                        "Parameter 2",
                    );
                    ui.add_space(6.0);
                    dirty |= draw_hw_fader(
                        ui,
                        l3,
                        &mut slot.p3,
                        0.0..=1.0,
                        d3,
                        fw,
                        SILKSCREEN,
                        false,
                        |v| format!("{:.0}%", v * 100.0),
                        "Parameter 3",
                    );
                    ui.add_space(8.0);
                    if ui.button("Reset Effect Defaults").clicked() {
                        slot.set_type(slot.fx_type);
                        dirty = true;
                    }
                });

            if dirty {
                self.rack_mut(target).banks[bank].slots[slot_idx] = slot;
                self.sync_rack(target);
            }
            if toggled {
                self.set_fx_slot_enabled(target, slot_idx, !slot.enabled);
            }
            if !open {
                self.editing_fx = None;
            }
        }

        // Keybinds modal
        if self.show_keybinds {
            let mut open = self.show_keybinds;
            egui::Window::new("Keyboard Shortcuts")
                .open(&mut open)
                .resizable(false)
                .frame(
                    egui::Frame::window(&ctx.style())
                        .fill(PANEL_BG)
                        .stroke(Stroke::new(1.0_f32, SEAM))
                        .rounding(Rounding::same(4.0))
                        .inner_margin(egui::Margin::same(12.0)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(
                                "Auto-saved. Click any key button to rebind (Esc cancels). Shift+A–F / Shift+Z–V jump banks.",
                            )
                            .size(11.0)
                            .color(SILKSCREEN_DIM),
                        );
                        if ui.small_button("Reset Defaults").clicked() {
                            self.keybinds = default_keybinds();
                            self.persist_config();
                        }
                    });
                    ui.add_space(8.0);
                    egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
                        egui::Grid::new("keybind_grid")
                            .striped(true)
                            .spacing(Vec2::new(12.0, 4.0))
                            .show(ui, |ui| {
                                for idx in 0..self.keybinds.len() {
                                    ui.label(
                                        RichText::new(self.keybinds[idx].action.label()).size(12.0),
                                    );
                                    let is_waiting = self.rebinding_idx == Some(idx);
                                    let is_bound = self.keybinds[idx].key.is_some();
                                    let btn_lbl = if is_waiting {
                                        "Press key...".to_string()
                                    } else {
                                        self.keybinds[idx]
                                            .key
                                            .map(format_key)
                                            .unwrap_or_else(|| "Unbound".to_string())
                                    };
                                    let (fill, stroke, fg) = if is_waiting {
                                        (BOSS_RED.gamma_multiply(0.35), BOSS_RED, Color32::WHITE)
                                    } else if is_bound {
                                        (
                                            Color32::from_rgb(34, 36, 40),
                                            Color32::from_rgb(66, 68, 76),
                                            SILKSCREEN,
                                        )
                                    } else {
                                        (WELL_BG, SEAM, SILKSCREEN_DIM)
                                    };
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(btn_lbl)
                                                    .monospace()
                                                    .size(11.0)
                                                    .color(fg),
                                            )
                                            .fill(fill)
                                            .stroke(Stroke::new(1.0_f32, stroke))
                                            .rounding(Rounding::same(2.0))
                                            .min_size(Vec2::new(96.0, 21.0)),
                                        )
                                        .clicked()
                                    {
                                        self.rebinding_idx = Some(idx);
                                    }
                                    if is_bound
                                        && ui
                                            .small_button("x")
                                            .on_hover_text("Unbind key")
                                            .clicked()
                                    {
                                        self.keybinds[idx].key = None;
                                        self.persist_config();
                                    }
                                    ui.end_row();
                                }
                            });
                    });
                });
            self.show_keybinds = open;
        }
    }
}

fn draw_vertical_seam(ui: &mut egui::Ui, height: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(1.0, height), egui::Sense::hover());
    ui.painter().rect_filled(rect, Rounding::ZERO, SEAM);
}

fn short_label(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let truncated: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{truncated}…")
    }
}

fn format_pan(pan: f32) -> String {
    if pan.abs() < 0.04 {
        "C".to_string()
    } else if pan < 0.0 {
        format!("L{:.0}", -pan * 100.0)
    } else {
        format!("R{:.0}", pan * 100.0)
    }
}

fn key_code(key: Key) -> String {
    format!("{key:?}")
}

fn parse_key(s: &str) -> Option<Key> {
    Key::from_name(s).or_else(|| match s {
        "Num1" => Some(Key::Num1),
        "Num2" => Some(Key::Num2),
        "Num3" => Some(Key::Num3),
        "Num4" => Some(Key::Num4),
        "Num5" => Some(Key::Num5),
        "Num6" => Some(Key::Num6),
        "Num7" => Some(Key::Num7),
        "Num8" => Some(Key::Num8),
        "Num9" => Some(Key::Num9),
        "Num0" => Some(Key::Num0),
        "ArrowLeft" => Some(Key::ArrowLeft),
        "ArrowRight" => Some(Key::ArrowRight),
        "ArrowUp" => Some(Key::ArrowUp),
        "ArrowDown" => Some(Key::ArrowDown),
        "Backspace" => Some(Key::Backspace),
        "Delete" => Some(Key::Delete),
        "Enter" => Some(Key::Enter),
        "Space" => Some(Key::Space),
        "Tab" => Some(Key::Tab),
        "Escape" => Some(Key::Escape),
        _ => None,
    })
}

fn format_key(key: Key) -> String {
    match key {
        Key::Num1 => "1".into(),
        Key::Num2 => "2".into(),
        Key::Num3 => "3".into(),
        Key::Num4 => "4".into(),
        Key::Num5 => "5".into(),
        Key::Num6 => "6".into(),
        Key::Num7 => "7".into(),
        Key::Num8 => "8".into(),
        Key::Num9 => "9".into(),
        Key::Num0 => "0".into(),
        Key::Space => "SPC".into(),
        Key::Enter => "ENT".into(),
        Key::ArrowLeft => "←".into(),
        Key::ArrowRight => "→".into(),
        Key::Backspace => "BS".into(),
        Key::Delete => "DEL".into(),
        Key::Tab => "TAB".into(),
        other => format!("{other:?}"),
    }
}

fn configure_hardware_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.spacing.button_padding = Vec2::new(6.0, 3.0);
    style.spacing.slider_rail_height = 5.0;
    style.spacing.interact_size.y = 20.0;

    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = PANEL_BG;
    visuals.panel_fill = CHASSIS_BG;
    visuals.extreme_bg_color = WELL_BG;
    visuals.faint_bg_color = Color32::from_rgb(26, 28, 32);
    visuals.override_text_color = Some(SILKSCREEN);

    visuals.window_rounding = Rounding::same(4.0);
    visuals.window_stroke = Stroke::new(1.0_f32, SEAM);
    visuals.menu_rounding = Rounding::same(2.0);

    visuals.widgets.noninteractive.bg_fill = PANEL_BG;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, SEAM);
    visuals.widgets.noninteractive.rounding = Rounding::same(2.0);

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(32, 34, 38);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(32, 34, 38);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(56, 58, 66));
    visuals.widgets.inactive.rounding = Rounding::same(2.0);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(44, 46, 52);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(44, 46, 52);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(108, 112, 120));
    visuals.widgets.hovered.rounding = Rounding::same(2.0);

    visuals.widgets.active.bg_fill = Color32::from_rgb(56, 58, 66);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(56, 58, 66);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, BOSS_RED);
    visuals.widgets.active.rounding = Rounding::same(2.0);

    visuals.selection.bg_fill = BOSS_RED;
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);

    style.visuals = visuals;
    ctx.set_style(style);
}
