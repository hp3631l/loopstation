pub mod widgets;

use eframe::egui::{self, Color32, Key, RichText, Stroke, Vec2};
use std::time::Instant;

use crate::engine::audio::{AudioDeviceInfo, AudioSystem};
use crate::engine::dsp::FxSettings;
use crate::engine::track::{LoopTrack, TrackState};
use crate::engine::{EngineCommand, EngineTelemetry, PlayMode, TrackCmd, INITIAL_TRACKS};
use widgets::{draw_loop_wheel, draw_stereo_meter, state_color};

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
            BindableAction::ToggleFocusedOneShot => "Toggle 1-SHOT (MPC) on Focused Track".to_string(),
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
    show_input_fx: bool,

    track_volumes: Vec<f32>,
    track_pans: Vec<f32>,
    track_fx: Vec<FxSettings>,
    track_fx_open: Vec<bool>,

    // Keybinds
    keybinds: Vec<Keybind>,
    show_keybinds: bool,
    rebinding_idx: Option<usize>,
}

impl LoopstationApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_dark_studio_theme(&cc.egui_ctx);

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
            show_input_fx: false,
            track_volumes: vec![0.85; INITIAL_TRACKS],
            track_pans: vec![0.0; INITIAL_TRACKS],
            track_fx: vec![FxSettings::default(); INITIAL_TRACKS],
            track_fx_open: vec![false; INITIAL_TRACKS],
            keybinds,
            show_keybinds: false,
            rebinding_idx: None,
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

        self.keybinds.retain(|kb| !matches!(
            kb.action,
            BindableAction::TrackRecDub(i)
                | BindableAction::TrackOneShot(i)
                | BindableAction::TrackStop(i)
                | BindableAction::TrackUndo(i)
                | BindableAction::TrackClear(i) if i == idx
        ));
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
            .unwrap_or_else(|| "--".to_string())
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

        // Capture any pressed key for rebinding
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
}

impl eframe::App for LoopstationApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(tel) = self.audio.poll_telemetry() {
            // Sync BPM if inferred from first loop
            if (tel.bpm - self.bpm).abs() > 0.25 {
                self.bpm = tel.bpm;
            }
            self.telemetry = tel;
        }

        self.handle_keyboard(ctx);
        ctx.request_repaint_after(std::time::Duration::from_millis(16));

        // Top Bar: Audio Devices + Master Transport
        egui::TopBottomPanel::top("top_bar")
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(18, 20, 26))
                    .inner_margin(egui::Margin::symmetric(12.0, 8.0)),
            )
            .show(ctx, |ui| {
                // Row 1: Title + Mic Selector + Speaker Selector + Keybinds button
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("LOOPSTATION")
                            .strong()
                            .size(18.0)
                            .color(Color32::from_rgb(239, 68, 68)),
                    );
                    ui.separator();

                    // Mic selector
                    ui.label(RichText::new("MIC:").color(Color32::from_rgb(148, 163, 184)));
                    let current_in = self
                        .audio
                        .current_input_name
                        .clone()
                        .unwrap_or_else(|| "None".to_string());
                    egui::ComboBox::from_id_salt("mic_select")
                        .width(190.0)
                        .selected_text(&current_in)
                        .show_ui(ui, |ui| {
                            for dev in self.input_devices.clone() {
                                let label = if dev.is_default {
                                    format!("★ {}", dev.name)
                                } else {
                                    dev.name.clone()
                                };
                                if ui
                                    .selectable_label(current_in == dev.name, label)
                                    .clicked()
                                {
                                    if let Err(e) = self.audio.select_input_device(&dev.name) {
                                        self.audio.last_error = Some(e);
                                    }
                                }
                            }
                        });

                    if ui
                        .add(
                            egui::Slider::new(&mut self.input_gain, 0.0..=2.5)
                                .text("Gain")
                                .show_value(false),
                        )
                        .changed()
                    {
                        self.audio
                            .send_command(EngineCommand::SetInputGain(self.input_gain));
                    }
                    draw_stereo_meter(
                        ui,
                        self.telemetry.input_peak_l,
                        self.telemetry.input_peak_r,
                        56.0,
                        16.0,
                    );

                    let mon_btn = egui::Button::new(
                        RichText::new(if self.monitor_enabled {
                            "MON ON"
                        } else {
                            "MON OFF"
                        })
                        .color(if self.monitor_enabled {
                            Color32::BLACK
                        } else {
                            Color32::from_rgb(203, 213, 225)
                        }),
                    )
                    .fill(if self.monitor_enabled {
                        Color32::from_rgb(245, 158, 11)
                    } else {
                        Color32::from_rgb(38, 43, 54)
                    });
                    if ui
                        .add(mon_btn)
                        .on_hover_text("Hear live mic through speakers (use headphones to avoid feedback!)")
                        .clicked()
                    {
                        self.trigger_action(BindableAction::ToggleMonitor);
                    }

                    ui.separator();

                    // Speaker selector
                    ui.label(RichText::new("OUT:").color(Color32::from_rgb(148, 163, 184)));
                    let current_out = self
                        .audio
                        .current_output_name
                        .clone()
                        .unwrap_or_else(|| "None".to_string());
                    egui::ComboBox::from_id_salt("spk_select")
                        .width(190.0)
                        .selected_text(&current_out)
                        .show_ui(ui, |ui| {
                            for dev in self.output_devices.clone() {
                                let label = if dev.is_default {
                                    format!("★ {}", dev.name)
                                } else {
                                    dev.name.clone()
                                };
                                if ui
                                    .selectable_label(current_out == dev.name, label)
                                    .clicked()
                                {
                                    if let Err(e) = self.audio.select_output_device(&dev.name) {
                                        self.audio.last_error = Some(e);
                                    }
                                }
                            }
                        });

                    if ui
                        .add(
                            egui::Slider::new(&mut self.master_volume, 0.0..=1.2)
                                .text("Master")
                                .show_value(false),
                        )
                        .changed()
                    {
                        self.audio
                            .send_command(EngineCommand::SetMasterVolume(self.master_volume));
                    }
                    draw_stereo_meter(
                        ui,
                        self.telemetry.master_peak_l,
                        self.telemetry.master_peak_r,
                        56.0,
                        16.0,
                    );

                    if ui.button("↻").on_hover_text("Refresh audio devices").clicked() {
                        self.refresh_devices();
                    }

                    // Buffer size / latency selector
                    let cur_buf = self.audio.buffer_size_frames;
                    egui::ComboBox::from_id_salt("buf_select")
                        .width(86.0)
                        .selected_text(format!("{cur_buf} smp"))
                        .show_ui(ui, |ui| {
                            for sz in [64_u32, 128, 256, 512] {
                                let ms = (sz as f32 / 48.0).round() as u32;
                                if ui
                                    .selectable_label(cur_buf == sz, format!("{sz} smp (~{ms}ms)"))
                                    .clicked()
                                {
                                    self.audio.set_buffer_size(sz);
                                }
                            }
                        });

                    if ui.button("⌨ Keybinds").clicked() {
                        self.show_keybinds = !self.show_keybinds;
                    }
                });

                ui.add_space(6.0);

                // Row 2: Transport, BPM, Metronome, Quantize, Play Mode, Input FX
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("BPM").color(Color32::from_rgb(148, 163, 184)));
                    if ui
                        .add(
                            egui::DragValue::new(&mut self.bpm)
                                .range(40.0..=240.0)
                                .speed(0.3)
                                .fixed_decimals(1),
                        )
                        .changed()
                    {
                        self.audio
                            .send_command(EngineCommand::SetMasterBpm(self.bpm));
                    }

                    if ui.button("TAP").clicked() {
                        self.trigger_action(BindableAction::TapTempo);
                    }

                    // 4-beat LED indicators
                    for b in 0..4 {
                        let active = self.telemetry.current_beat == b;
                        let col = if active {
                            if b == 0 {
                                Color32::from_rgb(239, 68, 68)
                            } else {
                                Color32::from_rgb(34, 197, 94)
                            }
                        } else {
                            Color32::from_rgb(45, 52, 66)
                        };
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                        ui.painter().circle_filled(r.center(), 4.5, col);
                    }

                    ui.separator();

                    if ui
                        .selectable_label(self.metronome_enabled, "Metronome")
                        .clicked()
                    {
                        self.trigger_action(BindableAction::ToggleMetronome);
                    }
                    if self.metronome_enabled {
                        if ui
                            .add(
                                egui::Slider::new(&mut self.metronome_volume, 0.0..=1.0)
                                    .show_value(false),
                            )
                            .changed()
                        {
                            self.audio.send_command(EngineCommand::SetMetronomeVolume(
                                self.metronome_volume,
                            ));
                        }
                    }

                    if ui.selectable_label(self.quantize, "Quantize").clicked() {
                        self.quantize = !self.quantize;
                        self.audio
                            .send_command(EngineCommand::SetQuantize(self.quantize));
                    }

                    let mode_label = match self.play_mode {
                        PlayMode::Multi => "Mode: MULTI",
                        PlayMode::Single => "Mode: SINGLE",
                    };
                    if ui.button(mode_label).clicked() {
                        self.play_mode = match self.play_mode {
                            PlayMode::Multi => PlayMode::Single,
                            PlayMode::Single => PlayMode::Multi,
                        };
                        self.audio
                            .send_command(EngineCommand::SetPlayMode(self.play_mode));
                    }

                    ui.separator();

                    if ui
                        .add(
                            egui::Button::new("▶ START ALL")
                                .fill(Color32::from_rgb(22, 101, 52)),
                        )
                        .clicked()
                    {
                        self.audio.send_command(EngineCommand::StartAll);
                    }
                    if ui
                        .add(
                            egui::Button::new("■ STOP ALL")
                                .fill(Color32::from_rgb(127, 29, 29)),
                        )
                        .clicked()
                    {
                        self.audio.send_command(EngineCommand::StopAll);
                    }
                    if ui.button("CLEAR ALL").clicked() {
                        self.audio.send_command(EngineCommand::ClearAll);
                    }

                    ui.separator();
                    if ui.selectable_label(self.show_input_fx, "Input FX").clicked() {
                        self.show_input_fx = !self.show_input_fx;
                    }
                    if ui
                        .add(
                            egui::Button::new("+ Add Channel")
                                .fill(Color32::from_rgb(30, 58, 138)),
                        )
                        .clicked()
                    {
                        self.add_channel();
                    }
                });

                if let Some(err) = &self.audio.last_error {
                    ui.colored_label(Color32::from_rgb(248, 113, 113), format!("Audio error: {err}"));
                }

                if self.show_input_fx {
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("INPUT FX:").strong());
                        let mut changed = false;
                        changed |= ui
                            .add(egui::Slider::new(&mut self.input_fx.comp_amount, 0.0..=1.0).text("Comp"))
                            .changed();
                        changed |= ui
                            .add(egui::Slider::new(&mut self.input_fx.filter_cutoff, -1.0..=1.0).text("Filter"))
                            .changed();
                        changed |= ui
                            .add(egui::Slider::new(&mut self.input_fx.delay_mix, 0.0..=1.0).text("Delay"))
                            .changed();
                        changed |= ui
                            .add(egui::Slider::new(&mut self.input_fx.delay_time_ms, 50.0..=900.0).text("Dly ms"))
                            .changed();
                        changed |= ui
                            .add(egui::Slider::new(&mut self.input_fx.reverb_mix, 0.0..=1.0).text("Reverb"))
                            .changed();
                        if changed {
                            self.audio
                                .send_command(EngineCommand::SetInputFx(self.input_fx));
                        }
                    });
                }
            });

        // Main Track Deck
        let mut remove_idx: Option<usize> = None;
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(12, 14, 18))
                    .inner_margin(egui::Margin::same(12.0)),
            )
            .show(ctx, |ui| {
                let avail = ui.available_size();
                let num_tracks = self.num_tracks();
                let col_w = if num_tracks <= 5 {
                    ((avail.x - 16.0 * (num_tracks.saturating_sub(1)) as f32)
                        / num_tracks as f32)
                        .max(160.0)
                } else {
                    ((avail.x - 16.0 * 4.0) / 5.0).max(185.0)
                };

                let mut render_track_row = |ui: &mut egui::Ui, range: std::ops::Range<usize>| {
                    ui.horizontal_top(|ui| {
                        for i in range {
                            let tel = self
                                .telemetry
                                .tracks
                                .get(i)
                                .copied()
                                .unwrap_or_default();
                            let is_focused = self.focused_track == i;
                            let border_col = if matches!(
                                tel.state,
                                TrackState::Recording
                                    | TrackState::Overdubbing
                                    | TrackState::Playing
                            ) {
                                state_color(tel.state).gamma_multiply(0.7)
                            } else if is_focused {
                                Color32::from_rgb(96, 165, 250)
                            } else {
                                Color32::from_rgb(38, 43, 54)
                            };

                            egui::Frame::none()
                                .fill(Color32::from_rgb(22, 25, 33))
                                .stroke(Stroke::new(
                                    if is_focused { 2.0_f32 } else { 1.5_f32 },
                                    border_col,
                                ))
                                .rounding(10.0)
                                .inner_margin(egui::Margin::same(10.0))
                                .show(ui, |ui| {
                                    ui.set_width(col_w - 20.0);
                                    ui.vertical_centered(|ui| {
                                    // Glowing Loop Wheel
                                    let wheel_size = (col_w - 42.0).clamp(110.0, 165.0);
                                    if draw_loop_wheel(
                                        ui,
                                        i + 1,
                                        tel.state,
                                        tel.playhead_norm,
                                        tel.loop_seconds,
                                        wheel_size,
                                    )
                                    .clicked()
                                    {
                                        self.audio.send_command(EngineCommand::TrackAction(
                                            i,
                                            TrackCmd::RecPlayDub,
                                        ));
                                    }

                                    ui.add_space(8.0);

                                    // Primary REC / PLAY / DUB + STOP buttons
                                    let (btn_text, btn_col) = match tel.state {
                                        TrackState::Empty => ("● REC", Color32::from_rgb(185, 28, 28)),
                                        TrackState::WaitingToRec => ("⏳ WAIT", Color32::from_rgb(161, 98, 7)),
                                        TrackState::Recording => ("▶ PLAY", Color32::from_rgb(21, 128, 61)),
                                        TrackState::Playing => {
                                            if tel.one_shot {
                                                ("⚡ HIT", Color32::from_rgb(126, 34, 206))
                                            } else {
                                                ("● DUB", Color32::from_rgb(180, 83, 9))
                                            }
                                        }
                                        TrackState::Overdubbing => ("▶ PLAY", Color32::from_rgb(21, 128, 61)),
                                        TrackState::WaitingToStop => ("▶ PLAY", Color32::from_rgb(21, 128, 61)),
                                        TrackState::Stopped => {
                                            if tel.one_shot {
                                                ("⚡ HIT", Color32::from_rgb(126, 34, 206))
                                            } else {
                                                ("▶ PLAY", Color32::from_rgb(21, 128, 61))
                                            }
                                        }
                                    };

                                    let rec_key = self.key_short(BindableAction::TrackRecDub(i));
                                    let oneshot_key = self.key_short(BindableAction::TrackOneShot(i));
                                    let stop_key = self.key_short(BindableAction::TrackStop(i));
                                    let undo_key = self.key_short(BindableAction::TrackUndo(i));
                                    let clr_key = self.key_short(BindableAction::TrackClear(i));

                                    ui.horizontal(|ui| {
                                        let half_w = (ui.available_width() - 6.0) * 0.62;
                                        if ui
                                            .add_sized(
                                                [half_w, 34.0],
                                                egui::Button::new(
                                                    RichText::new(format!("[{rec_key}] {btn_text}"))
                                                        .strong(),
                                                )
                                                .fill(btn_col),
                                            )
                                            .clicked()
                                        {
                                            self.audio.send_command(EngineCommand::TrackAction(
                                                i,
                                                TrackCmd::RecPlayDub,
                                            ));
                                        }
                                        let stop_w = ui.available_width();
                                        if ui
                                            .add_sized(
                                                [stop_w, 34.0],
                                                egui::Button::new(format!("[{stop_key}] ■ STOP"))
                                                    .fill(Color32::from_rgb(51, 65, 85)),
                                            )
                                            .clicked()
                                        {
                                            self.audio.send_command(EngineCommand::TrackAction(
                                                i,
                                                TrackCmd::Stop,
                                            ));
                                        }
                                    });

                                    ui.add_space(4.0);

                                    // Dedicated One-Shot MPC Trigger Button (fires on press)
                                    let has_audio = tel.loop_seconds > 0.0;
                                    let os_fill = if has_audio {
                                        Color32::from_rgb(107, 33, 168)
                                    } else {
                                        Color32::from_rgb(38, 43, 54)
                                    };
                                    let os_resp = ui
                                        .add_enabled(
                                            has_audio,
                                            egui::Button::new(
                                                RichText::new(format!("[{oneshot_key}] ⚡ ONE-SHOT"))
                                                    .strong(),
                                            )
                                            .min_size(Vec2::new(ui.available_width(), 28.0))
                                            .fill(os_fill),
                                        )
                                        .on_hover_text("Play once from start (restarts if hit again)");
                                    let pressed_now = os_resp.hovered()
                                        && ui.input(|ip| ip.pointer.primary_pressed());
                                    if pressed_now || os_resp.clicked() && !ui.input(|ip| ip.pointer.any_released()) {
                                        self.focused_track = i;
                                        self.audio.send_command(EngineCommand::TrackAction(
                                            i,
                                            TrackCmd::TriggerOneShot,
                                        ));
                                    }

                                    ui.add_space(4.0);

                                    // Undo / Redo / Clear
                                    ui.horizontal(|ui| {
                                        if ui
                                            .add_enabled(
                                                tel.undo_depth > 0,
                                                egui::Button::new(format!(
                                                    "[{undo_key}] ↶ {}",
                                                    tel.undo_depth
                                                )),
                                            )
                                            .on_hover_text("Undo last overdub")
                                            .clicked()
                                        {
                                            self.audio.send_command(EngineCommand::TrackAction(
                                                i,
                                                TrackCmd::Undo,
                                            ));
                                        }
                                        if ui
                                            .add_enabled(
                                                tel.redo_depth > 0,
                                                egui::Button::new(format!("↷ {}", tel.redo_depth)),
                                            )
                                            .on_hover_text("Redo")
                                            .clicked()
                                        {
                                            self.audio.send_command(EngineCommand::TrackAction(
                                                i,
                                                TrackCmd::Redo,
                                            ));
                                        }
                                        if ui
                                            .button(format!("[{clr_key}] CLR"))
                                            .on_hover_text("Clear track")
                                            .clicked()
                                        {
                                            self.focused_track = i;
                                            self.audio.send_command(EngineCommand::TrackAction(
                                                i,
                                                TrackCmd::Clear,
                                            ));
                                        }
                                    });

                                    ui.add_space(4.0);

                                    // Mode toggles: REV / 1-SHOT / SYNC
                                    ui.horizontal(|ui| {
                                        if ui.selectable_label(tel.reverse, "REV").clicked() {
                                            self.audio.send_command(EngineCommand::SetTrackReverse(
                                                i,
                                                !tel.reverse,
                                            ));
                                        }
                                        if ui.selectable_label(tel.one_shot, "1-SHOT").clicked() {
                                            self.audio.send_command(EngineCommand::SetTrackOneShot(
                                                i,
                                                !tel.one_shot,
                                            ));
                                        }
                                        if ui.selectable_label(tel.loop_sync, "SYNC").clicked() {
                                            self.audio.send_command(EngineCommand::SetTrackLoopSync(
                                                i,
                                                !tel.loop_sync,
                                            ));
                                        }
                                    });

                                    ui.add_space(6.0);

                                    // Peak meter
                                    draw_stereo_meter(
                                        ui,
                                        tel.peak_l,
                                        tel.peak_r,
                                        ui.available_width(),
                                        12.0,
                                    );

                                    ui.add_space(4.0);

                                    // Volume & Pan sliders
                                    if ui
                                        .add(
                                            egui::Slider::new(&mut self.track_volumes[i], 0.0..=1.2)
                                                .text("Vol")
                                                .show_value(false),
                                        )
                                        .changed()
                                    {
                                        self.audio.send_command(EngineCommand::SetTrackVolume(
                                            i,
                                            self.track_volumes[i],
                                        ));
                                    }
                                    if ui
                                        .add(
                                            egui::Slider::new(&mut self.track_pans[i], -1.0..=1.0)
                                                .text("Pan")
                                                .show_value(false),
                                        )
                                        .changed()
                                    {
                                        self.audio.send_command(EngineCommand::SetTrackPan(
                                            i,
                                            self.track_pans[i],
                                        ));
                                    }

                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        if ui
                                            .selectable_label(self.track_fx_open[i], "Track FX")
                                            .clicked()
                                        {
                                            self.track_fx_open[i] = !self.track_fx_open[i];
                                        }
                                        if num_tracks > 1
                                            && ui
                                                .small_button("✕")
                                                .on_hover_text("Remove channel")
                                                .clicked()
                                        {
                                            remove_idx = Some(i);
                                        }
                                    });
                                    if self.track_fx_open[i] {
                                        let mut changed = false;
                                        let fx = &mut self.track_fx[i];
                                        changed |= ui
                                            .add(egui::Slider::new(&mut fx.filter_cutoff, -1.0..=1.0).text("Flt"))
                                            .changed();
                                        changed |= ui
                                            .add(egui::Slider::new(&mut fx.delay_mix, 0.0..=1.0).text("Dly"))
                                            .changed();
                                        changed |= ui
                                            .add(egui::Slider::new(&mut fx.reverb_mix, 0.0..=1.0).text("Rev"))
                                            .changed();
                                        if changed {
                                            self.audio
                                                .send_command(EngineCommand::SetTrackFx(i, *fx));
                                        }
                                    }
                                });
                            });
                    }
                    });
                };

                if num_tracks <= 5 {
                    render_track_row(ui, 0..num_tracks);
                } else {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for start in (0..num_tracks).step_by(5) {
                            let end = (start + 5).min(num_tracks);
                            render_track_row(ui, start..end);
                            if end < num_tracks {
                                ui.add_space(10.0);
                            }
                        }
                    });
                }
            });
        if let Some(idx) = remove_idx {
            self.remove_channel(idx);
        }

        // Keybinds modal
        if self.show_keybinds {
            let mut open = self.show_keybinds;
            egui::Window::new("Keyboard Shortcuts")
                .open(&mut open)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label("Click any key button and press any key on your keyboard to rebind it.");
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                        egui::Grid::new("keybind_grid").striped(true).show(ui, |ui| {
                            for idx in 0..self.keybinds.len() {
                                ui.label(self.keybinds[idx].action.label());
                                let is_waiting = self.rebinding_idx == Some(idx);
                                let btn_lbl = if is_waiting {
                                    "Press any key...".to_string()
                                } else {
                                    self.keybinds[idx]
                                        .key
                                        .map(format_key)
                                        .unwrap_or_else(|| "Unbound".to_string())
                                };
                                if ui.button(btn_lbl).clicked() {
                                    self.rebinding_idx = Some(idx);
                                }
                                if self.keybinds[idx].key.is_some()
                                    && ui.small_button("✕").on_hover_text("Unbind key").clicked()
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

fn configure_dark_studio_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = Color32::from_rgb(18, 20, 26);
    visuals.panel_fill = Color32::from_rgb(12, 14, 18);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(35, 40, 50);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(51, 58, 72);
    visuals.widgets.active.bg_fill = Color32::from_rgb(71, 85, 105);
    visuals.selection.bg_fill = Color32::from_rgb(239, 68, 68);
    ctx.set_visuals(visuals);
}
