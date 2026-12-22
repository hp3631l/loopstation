pub mod widgets;

use eframe::egui::{self, Color32, Key, RichText, Rounding, Stroke, Vec2};
use std::time::Instant;

use crate::engine::audio::{AudioDeviceInfo, AudioSystem};
use crate::engine::dsp::FxSettings;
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
    TrackOneShot(usize),
    TrackStop(usize),
    TrackUndo(usize),
    TrackClear(usize),
    PrevTrack,
    NextTrack,
    ToggleFocusedOneShot,
    ToggleFocusedReverse,
    ToggleFocusedSync,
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
            BindableAction::TrackRecDub(i) => format!("Track {} Rec / Play / Dub / MPC Hit", i + 1),
            BindableAction::TrackOneShot(i) => format!("Track {} One-Shot Trigger", i + 1),
            BindableAction::TrackStop(i) => format!("Track {} Stop", i + 1),
            BindableAction::TrackUndo(i) => format!("Track {} Undo", i + 1),
            BindableAction::TrackClear(i) => format!("Track {} Clear", i + 1),
            BindableAction::PrevTrack => "Focus Previous Track".to_string(),
            BindableAction::NextTrack => "Focus Next Track".to_string(),
            BindableAction::ToggleFocusedOneShot => {
                "Toggle 1-SHOT (MPC) on Focused Track".to_string()
            }
            BindableAction::ToggleFocusedReverse => "Toggle REV on Focused Track".to_string(),
            BindableAction::ToggleFocusedSync => "Toggle SYNC on Focused Track".to_string(),
            BindableAction::StopAll => "Stop All Tracks".to_string(),
            BindableAction::StartAll => "Start All Tracks".to_string(),
            BindableAction::ClearAll => "Clear All Tracks".to_string(),
            BindableAction::ToggleMetronome => "Toggle Metronome".to_string(),
            BindableAction::TapTempo => "Tap Tempo".to_string(),
            BindableAction::ToggleMonitor => "Toggle Mic Monitor".to_string(),
        }
    }
}

#[derive(Clone, Debug)]
struct Keybind {
    action: BindableAction,
    key: Option<Key>,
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
    input_fx: FxSettings,

    track_volumes: Vec<f32>,
    track_pans: Vec<f32>,
    track_fx: Vec<FxSettings>,
    track_fx_open: Vec<bool>,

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

        let audio = AudioSystem::new();
        let input_devices = audio.list_input_devices();
        let output_devices = audio.list_output_devices();

        let mut keybinds = Vec::new();
        let rec_keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
        let oneshot_keys = [Key::Num6, Key::Num7, Key::Num8, Key::Num9, Key::Num0];
        let stop_keys = [Key::Q, Key::W, Key::E, Key::R, Key::T];
        let undo_keys = [Key::A, Key::S, Key::D, Key::F, Key::G];
        let clear_keys = [Key::Z, Key::X, Key::C, Key::V, Key::N];
        for i in 0..INITIAL_TRACKS {
            keybinds.push(Keybind {
                action: BindableAction::TrackRecDub(i),
                key: Some(rec_keys[i]),
            });
            keybinds.push(Keybind {
                action: BindableAction::TrackOneShot(i),
                key: Some(oneshot_keys[i]),
            });
            keybinds.push(Keybind {
                action: BindableAction::TrackStop(i),
                key: Some(stop_keys[i]),
            });
            keybinds.push(Keybind {
                action: BindableAction::TrackUndo(i),
                key: Some(undo_keys[i]),
            });
            keybinds.push(Keybind {
                action: BindableAction::TrackClear(i),
                key: Some(clear_keys[i]),
            });
        }
        keybinds.push(Keybind {
            action: BindableAction::PrevTrack,
            key: Some(Key::ArrowLeft),
        });
        keybinds.push(Keybind {
            action: BindableAction::NextTrack,
            key: Some(Key::ArrowRight),
        });
        keybinds.push(Keybind {
            action: BindableAction::ToggleFocusedOneShot,
            key: Some(Key::O),
        });
        keybinds.push(Keybind {
            action: BindableAction::ToggleFocusedReverse,
            key: Some(Key::P),
        });
        keybinds.push(Keybind {
            action: BindableAction::ToggleFocusedSync,
            key: Some(Key::L),
        });
        keybinds.push(Keybind {
            action: BindableAction::StopAll,
            key: Some(Key::Space),
        });
        keybinds.push(Keybind {
            action: BindableAction::StartAll,
            key: Some(Key::Enter),
        });
        keybinds.push(Keybind {
            action: BindableAction::ClearAll,
            key: Some(Key::Backspace),
        });
        keybinds.push(Keybind {
            action: BindableAction::ToggleMetronome,
            key: Some(Key::M),
        });
        keybinds.push(Keybind {
            action: BindableAction::TapTempo,
            key: Some(Key::B),
        });
        keybinds.push(Keybind {
            action: BindableAction::ToggleMonitor,
            key: Some(Key::I),
        });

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
            input_fx: FxSettings::default(),
            track_volumes: vec![0.85; INITIAL_TRACKS],
            track_pans: vec![0.0; INITIAL_TRACKS],
            track_fx: vec![FxSettings::default(); INITIAL_TRACKS],
            track_fx_open: vec![false; INITIAL_TRACKS],
            keybinds,
            show_keybinds: false,
            rebinding_idx: None,
            save_status: None,
        }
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
        self.track_fx.push(FxSettings::default());
        self.track_fx_open.push(false);
        self.keybinds.extend([
            Keybind {
                action: BindableAction::TrackRecDub(idx),
                key: None,
            },
            Keybind {
                action: BindableAction::TrackOneShot(idx),
                key: None,
            },
            Keybind {
                action: BindableAction::TrackStop(idx),
                key: None,
            },
            Keybind {
                action: BindableAction::TrackUndo(idx),
                key: None,
            },
            Keybind {
                action: BindableAction::TrackClear(idx),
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
        self.track_fx.remove(idx);
        self.track_fx_open.remove(idx);

        self.keybinds.retain(|kb| {
            !matches!(
                kb.action,
                BindableAction::TrackRecDub(i)
                    | BindableAction::TrackOneShot(i)
                    | BindableAction::TrackStop(i)
                    | BindableAction::TrackUndo(i)
                    | BindableAction::TrackClear(i)
                    if i == idx
            )
        });
        for kb in &mut self.keybinds {
            match &mut kb.action {
                BindableAction::TrackRecDub(i)
                | BindableAction::TrackOneShot(i)
                | BindableAction::TrackStop(i)
                | BindableAction::TrackUndo(i)
                | BindableAction::TrackClear(i) => {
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
            BindableAction::TrackUndo(i) => {
                self.focused_track = i;
                self.audio
                    .send_command(EngineCommand::TrackAction(i, TrackCmd::Undo));
            }
            BindableAction::TrackClear(i) => {
                self.focused_track = i;
                self.audio
                    .send_command(EngineCommand::TrackAction(i, TrackCmd::Clear));
            }
            BindableAction::PrevTrack => {
                let n = self.num_tracks();
                self.focused_track = (self.focused_track + n - 1) % n;
            }
            BindableAction::NextTrack => {
                let n = self.num_tracks();
                self.focused_track = (self.focused_track + 1) % n;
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
                        key, pressed: true, ..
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
                }
                self.rebinding_idx = None;
            }
            return;
        }

        let mut triggered = Vec::new();
        ctx.input(|i| {
            for kb in &self.keybinds {
                if let Some(k) = kb.key {
                    if i.key_pressed(k) {
                        triggered.push(kb.action);
                    }
                }
            }
        });
        for action in triggered {
            self.trigger_action(action);
        }
    }

    fn render_top_deck(&mut self, ui: &mut egui::Ui) {
        let total_w = ui.available_width();
        let top_h = 158.0;
        let left_w = (total_w * 0.37).max(280.0);
        let center_w = (total_w * 0.26).max(220.0);
        let right_w = (total_w - left_w - center_w - 2.0).max(240.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;

            // ── LEFT PANEL: INPUT FX ─────────────────────────────────────
            ui.allocate_ui_with_layout(
                Vec2::new(left_w, top_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    egui::Frame::none()
                        .fill(PANEL_BG)
                        .inner_margin(egui::Margin::symmetric(12.0, 10.0))
                        .show(ui, |ui| {
                            ui.set_min_size(Vec2::new(left_w - 24.0, top_h - 20.0));
                            let mut changed = false;
                            ui.horizontal(|ui| {
                                let active = is_fx_active(&self.input_fx);
                                draw_led_dot(ui, active, BOSS_RED, 12.0);
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new("INPUT FX")
                                        .size(10.5)
                                        .strong()
                                        .color(SILKSCREEN),
                                );
                                ui.add_space(10.0);
                                changed |= draw_hw_fader(
                                    ui,
                                    "GTR",
                                    &mut self.input_fx.guitar_mix,
                                    0.0..=1.0,
                                    0.0,
                                    118.0,
                                    BOSS_AMBER,
                                    false,
                                    |v| format!("{:.0}", v * 100.0),
                                    "Electric guitar amp + 12\" cab sim (double-click to reset)",
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if draw_hw_switch(
                                            ui,
                                            false,
                                            "RESET",
                                            BOSS_RED,
                                            Vec2::new(48.0, 17.0),
                                            active,
                                        )
                                        .clicked()
                                        {
                                            self.input_fx = FxSettings::default();
                                            self.audio.send_command(EngineCommand::SetInputFx(
                                                self.input_fx,
                                            ));
                                        }
                                    },
                                );
                            });
                            ui.add_space(14.0);

                            let inner_w = left_w - 24.0;
                            let col_w = ((inner_w - 16.0) / 3.0).max(88.0);
                            egui::Grid::new("top_input_fx_grid")
                                .num_columns(3)
                                .spacing(Vec2::new(8.0, 14.0))
                                .min_col_width(col_w)
                                .show(ui, |ui| {
                                    changed |= draw_hw_fader(
                                        ui,
                                        "GATE",
                                        &mut self.input_fx.gate_thresh,
                                        0.0..=0.15,
                                        0.0,
                                        col_w,
                                        BOSS_AMBER,
                                        false,
                                        |v| format!("{:.0}", (v / 0.15) * 100.0),
                                        "Noise gate threshold (double-click to reset)",
                                    );
                                    changed |= draw_hw_fader(
                                        ui,
                                        "SUB",
                                        &mut self.input_fx.sub_mix,
                                        0.0..=1.0,
                                        0.0,
                                        col_w,
                                        BOSS_RED,
                                        false,
                                        |v| format!("{:.0}", v * 100.0),
                                        "-1 octave voice/beatbox sub",
                                    );
                                    changed |= draw_hw_fader(
                                        ui,
                                        "COMP",
                                        &mut self.input_fx.comp_amount,
                                        0.0..=1.0,
                                        0.0,
                                        col_w,
                                        BOSS_GREEN,
                                        false,
                                        |v| format!("{:.0}", v * 100.0),
                                        "Dynamic compressor",
                                    );
                                    ui.end_row();

                                    changed |= draw_hw_fader(
                                        ui,
                                        "DRV",
                                        &mut self.input_fx.drive,
                                        0.0..=1.0,
                                        0.0,
                                        col_w,
                                        BOSS_RED,
                                        false,
                                        |v| format!("{:.0}", v * 100.0),
                                        "Soft-clip drive",
                                    );
                                    changed |= draw_hw_fader(
                                        ui,
                                        "CHR",
                                        &mut self.input_fx.chorus_mix,
                                        0.0..=1.0,
                                        0.0,
                                        col_w,
                                        SILKSCREEN,
                                        false,
                                        |v| format!("{:.0}", v * 100.0),
                                        "Stereo chorus",
                                    );
                                    changed |= draw_hw_fader(
                                        ui,
                                        "FLT",
                                        &mut self.input_fx.filter_cutoff,
                                        -1.0..=1.0,
                                        0.0,
                                        col_w,
                                        SILKSCREEN,
                                        true,
                                        format_filter,
                                        "DJ filter (-LPF / OFF / +HPF)",
                                    );
                                    ui.end_row();

                                    changed |= draw_hw_fader(
                                        ui,
                                        "DLY",
                                        &mut self.input_fx.delay_mix,
                                        0.0..=1.0,
                                        0.0,
                                        col_w,
                                        BOSS_AMBER,
                                        false,
                                        |v| format!("{:.0}", v * 100.0),
                                        "Stereo delay mix",
                                    );
                                    changed |= draw_hw_fader(
                                        ui,
                                        "TIME",
                                        &mut self.input_fx.delay_time_ms,
                                        50.0..=900.0,
                                        375.0,
                                        col_w,
                                        BOSS_AMBER,
                                        false,
                                        |v| format!("{v:.0}"),
                                        "Delay time in ms",
                                    );
                                    changed |= draw_hw_fader(
                                        ui,
                                        "REV",
                                        &mut self.input_fx.reverb_mix,
                                        0.0..=1.0,
                                        0.0,
                                        col_w,
                                        SILKSCREEN,
                                        false,
                                        |v| format!("{:.0}", v * 100.0),
                                        "Stereo reverb mix",
                                    );
                                    ui.end_row();
                                });
                            if changed {
                                self.audio
                                    .send_command(EngineCommand::SetInputFx(self.input_fx));
                            }
                        });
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
                        .inner_margin(egui::Margin::symmetric(12.0, 10.0))
                        .show(ui, |ui| {
                            let inner_w = center_w - 24.0;
                            ui.set_min_size(Vec2::new(inner_w, top_h - 20.0));

                            // Recessed monochrome backlit LCD display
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

                            // Switch row under LCD
                            let sw_gap = 4.0;
                            let sw_w = ((inner_w - sw_gap * 3.0) / 4.0).max(40.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = sw_gap;
                                let tap_lbl = match self.key_short(BindableAction::TapTempo) {
                                    k if k.is_empty() => "TAP".to_string(),
                                    k => format!("TAP · {k}"),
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
                                    k => format!("MET · {k}"),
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

                            // Global transport pads
                            let tr_w = ((inner_w - sw_gap * 2.0) / 3.0).max(52.0);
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
                                let stop_all_key = self.key_short(BindableAction::StopAll);
                                if draw_hw_pad(
                                    ui,
                                    "STOP",
                                    &stop_all_key,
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
                                let clr_all_key = self.key_short(BindableAction::ClearAll);
                                if draw_hw_pad(
                                    ui,
                                    "CLEAR",
                                    &clr_all_key,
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

                            // Metronome volume fader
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
                        .inner_margin(egui::Margin::symmetric(12.0, 10.0))
                        .show(ui, |ui| {
                            let inner_w = right_w - 24.0;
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
                                        let mon_base = if self.monitor_enabled { "MON ON" } else { "MON" };
                                        let mon_lbl = match self.key_short(BindableAction::ToggleMonitor) {
                                            k if k.is_empty() => mon_base.to_string(),
                                            k => format!("{mon_base} · {k}"),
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

                            // IN selector
                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    [30.0, 18.0],
                                    egui::Label::new(
                                        RichText::new("IN").size(9.5).strong().color(SILKSCREEN_DIM),
                                    ),
                                );
                                let cur_in = self.audio.current_input_name.clone();
                                let cur_in_str = cur_in.as_deref().unwrap_or("default");
                                let in_w = (inner_w - 36.0).max(80.0);
                                egui::ComboBox::from_id_salt("rc_in_dev")
                                    .width(in_w)
                                    .selected_text(short_label(cur_in_str, 26))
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

                            // OUT + buffer
                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    [30.0, 18.0],
                                    egui::Label::new(
                                        RichText::new("OUT")
                                            .size(9.5)
                                            .strong()
                                            .color(SILKSCREEN_DIM),
                                    ),
                                );
                                let cur_out = self.audio.current_output_name.clone();
                                let cur_out_str = cur_out.as_deref().unwrap_or("default");
                                let buf_w = 64.0;
                                let out_w = (inner_w - 36.0 - buf_w - 6.0).max(60.0);
                                egui::ComboBox::from_id_salt("rc_out_dev")
                                    .width(out_w)
                                    .selected_text(short_label(cur_out_str, 18))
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
                                            }
                                        }
                                    });
                            });

                            ui.add_space(4.0);

                            // GAIN + MASTER faders with stereo meter
                            let fader_w = (inner_w * 0.62).max(110.0);
                            let meter_w = (inner_w - fader_w - 10.0).max(40.0);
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

                            ui.add_space(4.0);

                            // Bottom utility switch row
                            let ug = 5.0;
                            let uw = ((inner_w - ug * 2.0) / 3.0).max(52.0);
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

        // Compute responsive wheel & tall vertical fader height so strips fill the console
        let wheel_sz = (inner_w * 0.62).clamp(112.0, 200.0);
        let rec_h = if wide { 64.0 } else { 48.0 };
        let sub_pad_h = if wide { 36.0 } else { 30.0 };
        let sw_h = if wide { 25.0 } else { 21.0 };
        let fader_w = if wide { 96.0 } else { 58.0 };
        let meter_w = if wide { 22.0 } else { 16.0 };
        let fx_open = self.track_fx_open[i];
        let fx_bay_h = if fx_open { 74.0 } else { 0.0 };
        let fixed_h = 30.0 /* header */
            + wheel_sz
            + 24.0 /* vol label */
            + rec_h
            + sub_pad_h
            + sw_h * 2.0
            + 24.0 /* pan */
            + sw_h /* fx toggle */
            + fx_bay_h
            + 66.0 /* spacing */;
        let fader_h = (strip_h - fixed_h).clamp(120.0, 390.0);

        let strip_bg = if is_focused {
            Color32::from_rgb(26, 27, 31)
        } else {
            CHASSIS_BG
        };

        egui::Frame::none()
            .fill(strip_bg)
            .inner_margin(egui::Margin::symmetric(pad_x, 8.0))
            .show(ui, |ui| {
                ui.set_min_size(Vec2::new(inner_w, (strip_h - 16.0).max(200.0)));
                ui.vertical(|ui| {
                    // Header: focus LED + TRACK N + subtle x
                    ui.horizontal(|ui| {
                        let led_col = if t.state != TrackState::Empty {
                            state_col
                        } else {
                            BOSS_RED
                        };
                        draw_led_dot(ui, is_focused || matches!(t.state, TrackState::Recording | TrackState::Playing | TrackState::Overdubbing), led_col, 11.0);
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!("TRACK {}", i + 1))
                                .size(11.0)
                                .strong()
                                .color(if is_focused { SILKSCREEN } else { SILKSCREEN_DIM }),
                        );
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

                    ui.add_space(6.0);

                    // Illuminated RC-505mkII loop wheel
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

                    ui.add_space(8.0);

                    // Tall vertical volume fader + paired stereo LED meter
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
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!("LEVEL {:.0}%", self.track_volumes[i] * 100.0))
                                .monospace()
                                .size(9.5)
                                .color(SILKSCREEN_DIM),
                        );
                    });

                    ui.add_space(10.0);

                    // Centered proportioned control deck (never stretches into 360px pancakes)
                    ui.horizontal(|ui| {
                        if ctrl_lead > 0.0 {
                            ui.add_space(ctrl_lead);
                        }
                        ui.allocate_ui_with_layout(
                            Vec2::new(ctrl_w, (strip_h - wheel_sz - fader_h - 80.0).max(180.0)),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                let (rec_lbl, rec_fill, rec_accent, rec_lit) = match t.state {
                                    TrackState::Empty => ("REC", Color32::from_rgb(84, 24, 26), BOSS_RED, false),
                                    TrackState::WaitingToRec => {
                                        ("WAIT", Color32::from_rgb(88, 68, 18), widgets::BOSS_YELLOW, true)
                                    }
                                    TrackState::Recording => ("REC", BOSS_RED.gamma_multiply(0.82), BOSS_RED, true),
                                    TrackState::Playing => ("DUB", Color32::from_rgb(20, 72, 42), BOSS_GREEN, true),
                                    TrackState::Overdubbing => {
                                        ("DUB", Color32::from_rgb(92, 56, 16), BOSS_AMBER, true)
                                    }
                                    TrackState::WaitingToStop => {
                                        ("STOP", Color32::from_rgb(62, 65, 72), SILKSCREEN, true)
                                    }
                                    TrackState::Stopped => ("PLAY", Color32::from_rgb(42, 46, 52), BOSS_GREEN, false),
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
                                    self.audio
                                        .send_command(EngineCommand::TrackAction(i, TrackCmd::RecPlayDub));
                                }

                                ui.add_space(6.0);

                                let gap = 6.0;
                                let half_w = ((ctrl_w - gap) * 0.5).max(40.0);
                                let has_audio = t.state != TrackState::Empty;
                                let stop_key = self.key_short(BindableAction::TrackStop(i));
                                let os_key = self.key_short(BindableAction::TrackOneShot(i));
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

                                ui.add_space(8.0);

                                let tw = ((ctrl_w - gap * 2.0) / 3.0).max(30.0);
                                let undo_lbl = match self.key_short(BindableAction::TrackUndo(i)) {
                                    k if k.is_empty() => format!("U{}", t.undo_depth),
                                    k => format!("U{}·{k}", t.undo_depth),
                                };
                                let clr_lbl = match self.key_short(BindableAction::TrackClear(i)) {
                                    k if k.is_empty() => "CLR".to_string(),
                                    k => format!("CLR·{k}"),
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
                                        &format!("R{}", t.redo_depth),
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
                                        self.audio
                                            .send_command(EngineCommand::SetTrackLoopSync(i, !t.loop_sync));
                                    }
                                });

                                ui.add_space(8.0);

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

                                let fx_active = is_fx_active(&self.track_fx[i]);
                                if draw_hw_switch(
                                    ui,
                                    fx_open || fx_active,
                                    if fx_active { "TRACK FX •" } else { "TRACK FX" },
                                    BOSS_RED,
                                    Vec2::new(ctrl_w, sw_h),
                                    true,
                                )
                                .clicked()
                                {
                                    self.track_fx_open[i] = !self.track_fx_open[i];
                                }

                                if fx_open {
                                    ui.add_space(5.0);
                                    egui::Frame::none()
                                        .fill(WELL_BG)
                                        .stroke(Stroke::new(1.0_f32, SEAM))
                                        .rounding(Rounding::same(2.0))
                                        .inner_margin(egui::Margin::same(6.0))
                                        .show(ui, |ui| {
                                            let fx_w = (ctrl_w - 14.0).max(80.0);
                                            let mut changed = false;
                                            let fx = &mut self.track_fx[i];
                                            changed |= draw_hw_fader(
                                                ui,
                                                "FLT",
                                                &mut fx.filter_cutoff,
                                                -1.0..=1.0,
                                                0.0,
                                                fx_w,
                                                SILKSCREEN,
                                                true,
                                                format_filter,
                                                "DJ filter (-LPF / OFF / +HPF)",
                                            );
                                            changed |= draw_hw_fader(
                                                ui,
                                                "DLY",
                                                &mut fx.delay_mix,
                                                0.0..=1.0,
                                                0.0,
                                                fx_w,
                                                BOSS_AMBER,
                                                false,
                                                |v| format!("{:.0}%", v * 100.0),
                                                "Stereo delay mix",
                                            );
                                            changed |= draw_hw_fader(
                                                ui,
                                                "REV",
                                                &mut fx.reverb_mix,
                                                0.0..=1.0,
                                                0.0,
                                                fx_w,
                                                SILKSCREEN,
                                                false,
                                                |v| format!("{:.0}%", v * 100.0),
                                                "Stereo reverb mix",
                                            );
                                            if changed {
                                                self.audio
                                                    .send_command(EngineCommand::SetTrackFx(i, *fx));
                                            }
                                        });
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

        // Top Deck: Input FX | LCD & Transport | Output / I/O
        egui::TopBottomPanel::top("rc505_top_deck")
            .frame(egui::Frame::none().fill(PANEL_BG))
            .show(ctx, |ui| {
                self.render_top_deck(ui);
                let rect = ui.max_rect();
                ui.painter().line_segment(
                    [egui::Pos2::new(rect.min.x, rect.max.y - 0.5), egui::Pos2::new(rect.max.x, rect.max.y - 0.5)],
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
                    avail.y.max(460.0)
                } else {
                    (avail.y / 2.0).max(480.0)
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
                                                self.render_channel_strip(ui, idx, strip_w, strip_h);
                                            },
                                        );
                                    }
                                }
                            });
                            if row_end < n {
                                let r = ui.max_rect();
                                ui.painter().line_segment(
                                    [egui::Pos2::new(r.min.x, r.max.y), egui::Pos2::new(r.max.x, r.max.y)],
                                    Stroke::new(1.0_f32, SEAM),
                                );
                            }
                            row_start = row_end;
                        }
                    });
            });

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
                    ui.label(
                        RichText::new(
                            "Click any key button and press a key to rebind (Esc cancels).",
                        )
                        .size(11.5)
                        .color(SILKSCREEN_DIM),
                    );
                    ui.add_space(8.0);
                    egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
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

fn is_fx_active(fx: &FxSettings) -> bool {
    let d = FxSettings::default();
    (fx.gate_thresh - d.gate_thresh).abs() > 0.001
        || (fx.sub_mix - d.sub_mix).abs() > 0.005
        || (fx.comp_amount - d.comp_amount).abs() > 0.01
        || (fx.drive - d.drive).abs() > 0.01
        || (fx.guitar_mix - d.guitar_mix).abs() > 0.005
        || (fx.chorus_mix - d.chorus_mix).abs() > 0.005
        || (fx.filter_cutoff - d.filter_cutoff).abs() > 0.02
        || (fx.delay_mix - d.delay_mix).abs() > 0.005
        || (fx.reverb_mix - d.reverb_mix).abs() > 0.005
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

fn format_filter(cutoff: f32) -> String {
    if cutoff < -0.02 {
        format!("L{:.0}", -cutoff * 100.0)
    } else if cutoff > 0.02 {
        format!("H{:.0}", cutoff * 100.0)
    } else {
        "OFF".to_string()
    }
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
        Key::Space => "Space".into(),
        Key::Enter => "Enter".into(),
        Key::ArrowLeft => "←".into(),
        Key::ArrowRight => "→".into(),
        Key::Backspace => "Bksp".into(),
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
