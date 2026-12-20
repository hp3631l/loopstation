pub mod widgets;

use eframe::egui::{self, Color32, Key, RichText, Rounding, Stroke, Vec2};
use std::time::Instant;

use crate::engine::audio::{AudioDeviceInfo, AudioSystem};
use crate::engine::dsp::FxSettings;
use crate::engine::track::{LoopTrack, TrackState};
use crate::engine::{EngineCommand, EngineTelemetry, PlayMode, TrackCmd, INITIAL_TRACKS};
use widgets::{
    draw_card_accent_bar, draw_chassis_screws, draw_hw_fader, draw_hw_pad, draw_led_dot,
    draw_loop_wheel, draw_stereo_meter, state_color, toggle_chip,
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

    // Export status
    save_status: Option<(String, bool)>,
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

        // Top Bar: Audio Devices + Master Transport (RC-505mkII matte gunmetal console)
        egui::TopBottomPanel::top("top_bar")
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(24, 25, 28))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(52, 54, 60)))
                    .inner_margin(egui::Margin::symmetric(18.0, 10.0)),
            )
            .show(ctx, |ui| {
                let panel_rect = ui.max_rect().expand2(Vec2::new(16.0, 8.0));
                draw_chassis_screws(ui, panel_rect);
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);

                // Row 1: Brand + MIC Group + OUT Group + Utilities
                ui.horizontal_wrapped(|ui| {
                    // Brand badge (authentic Boss white/red silkscreen)
                    ui.horizontal(|ui| {
                        draw_led_dot(ui, true, Color32::from_rgb(235, 36, 42), 12.0);
                        ui.label(
                            RichText::new("LOOPSTATION")
                                .strong()
                                .size(15.5)
                                .color(Color32::from_rgb(242, 244, 247)),
                        );
                    });
                    ui.add_space(4.0);

                    // MIC device group
                    group_frame().show(ui, |ui| { ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("IN")
                                .strong()
                                .size(10.5)
                                .color(Color32::from_rgb(130, 145, 168)),
                        );
                        let current_in = self
                            .audio
                            .current_input_name
                            .clone()
                            .unwrap_or_else(|| "None".to_string());
                        egui::ComboBox::from_id_salt("mic_select")
                            .width(112.0)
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

                        if draw_hw_fader(
                            ui,
                            "",
                            &mut self.input_gain,
                            0.0..=2.5,
                            1.0,
                            56.0,
                            Color32::from_rgb(235, 36, 42),
                            false,
                            |v| format!("{:.0}%", v * 100.0),
                            "Input Gain (double-click to reset)",
                        ) {
                            self.audio
                                .send_command(EngineCommand::SetInputGain(self.input_gain));
                        }
                        draw_stereo_meter(
                            ui,
                            self.telemetry.input_peak_l,
                            self.telemetry.input_peak_r,
                            44.0,
                            15.0,
                        );

                        let mon_fill = if self.monitor_enabled {
                            Color32::from_rgb(245, 158, 11)
                        } else {
                            Color32::from_rgb(33, 39, 52)
                        };
                        let mon_stroke = if self.monitor_enabled {
                            Color32::from_rgb(252, 211, 77)
                        } else {
                            Color32::from_rgb(52, 60, 78)
                        };
                        let mon_btn = egui::Button::new(
                            RichText::new(if self.monitor_enabled { "MON ON" } else { "MON" })
                                .size(11.0)
                                .strong()
                                .color(if self.monitor_enabled {
                                    Color32::from_rgb(17, 20, 26)
                                } else {
                                    Color32::from_rgb(180, 192, 210)
                                }),
                        )
                        .fill(mon_fill)
                        .stroke(Stroke::new(1.0_f32, mon_stroke))
                        .rounding(Rounding::same(5.0))
                        .min_size(Vec2::new(46.0, 22.0));
                        if ui
                            .add(mon_btn)
                            .on_hover_text("Hear live mic through speakers (use headphones to avoid feedback!)")
                            .clicked()
                        {
                            self.trigger_action(BindableAction::ToggleMonitor);
                        }
                    }); });

                    // OUT device group
                    group_frame().show(ui, |ui| { ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("OUT")
                                .strong()
                                .size(10.5)
                                .color(Color32::from_rgb(130, 145, 168)),
                        );
                        let current_out = self
                            .audio
                            .current_output_name
                            .clone()
                            .unwrap_or_else(|| "None".to_string());
                        egui::ComboBox::from_id_salt("spk_select")
                            .width(112.0)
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

                        if draw_hw_fader(
                            ui,
                            "",
                            &mut self.master_volume,
                            0.0..=1.2,
                            0.9,
                            56.0,
                            Color32::from_rgb(220, 224, 232),
                            false,
                            |v| format!("{:.0}%", v * 100.0),
                            "Master Volume (double-click to reset)",
                        ) {
                            self.audio
                                .send_command(EngineCommand::SetMasterVolume(self.master_volume));
                        }
                        draw_stereo_meter(
                            ui,
                            self.telemetry.master_peak_l,
                            self.telemetry.master_peak_r,
                            44.0,
                            15.0,
                        );
                    }); });

                    // Right audio settings group
                    group_frame().show(ui, |ui| { ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new("↻").size(13.0))
                                    .fill(Color32::from_rgb(33, 39, 52))
                                    .rounding(Rounding::same(5.0))
                                    .min_size(Vec2::new(26.0, 22.0)),
                            )
                            .on_hover_text("Refresh audio devices")
                            .clicked()
                        {
                            self.refresh_devices();
                        }

                        let cur_buf = self.audio.buffer_size_frames;
                        egui::ComboBox::from_id_salt("buf_select")
                            .width(70.0)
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

                        if toggle_chip(
                            ui,
                            self.show_keybinds,
                            "Keys",
                            Color32::from_rgb(232, 235, 240),
                            Vec2::new(50.0, 22.0),
                        )
                        .on_hover_text("Configure keyboard shortcuts")
                        .clicked()
                        {
                            self.show_keybinds = !self.show_keybinds;
                        }
                    }); });
                });

                ui.add_space(5.0);

                // Row 2: Tempo / Clock + Transport + Deck Controls
                ui.horizontal_wrapped(|ui| {
                    // Recessed backlit monochrome LCD BPM & beat clock display
                    lcd_frame().show(ui, |ui| { ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("BPM")
                                .monospace()
                                .strong()
                                .size(10.0)
                                .color(Color32::from_rgb(224, 228, 236)),
                        );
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

                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("TAP")
                                        .size(10.5)
                                        .strong()
                                        .color(Color32::from_rgb(226, 232, 240)),
                                )
                                .fill(Color32::from_rgb(34, 38, 48))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(64, 72, 88)))
                                .rounding(Rounding::same(4.0))
                                .min_size(Vec2::new(36.0, 20.0)),
                            )
                            .on_hover_text("Tap tempo (B)")
                            .clicked()
                        {
                            self.trigger_action(BindableAction::TapTempo);
                        }

                        ui.add_space(2.0);
                        for b in 0..4 {
                            let active = self.telemetry.current_beat == b;
                            let col = if b == 0 {
                                Color32::from_rgb(239, 54, 62)
                            } else {
                                Color32::from_rgb(16, 205, 118)
                            };
                            draw_led_dot(ui, active, col, 12.0);
                        }
                    }); });

                    // Sync & mode toggles (monochrome silver/red RC-505mkII panel LEDs)
                    if toggle_chip(
                        ui,
                        self.metronome_enabled,
                        "Metronome",
                        Color32::from_rgb(232, 235, 240),
                        Vec2::new(82.0, 26.0),
                    )
                    .clicked()
                    {
                        self.trigger_action(BindableAction::ToggleMetronome);
                    }
                    if self.metronome_enabled {
                        if draw_hw_fader(
                            ui,
                            "",
                            &mut self.metronome_volume,
                            0.0..=1.0,
                            0.6,
                            56.0,
                            Color32::from_rgb(224, 228, 236),
                            false,
                            |v| format!("{:.0}%", v * 100.0),
                            "Metronome Volume (double-click to reset)",
                        ) {
                            self.audio.send_command(EngineCommand::SetMetronomeVolume(
                                self.metronome_volume,
                            ));
                        }
                    }

                    if toggle_chip(
                        ui,
                        self.quantize,
                        "Quantize",
                        Color32::from_rgb(28, 212, 96),
                        Vec2::new(72.0, 26.0),
                    )
                    .clicked()
                    {
                        self.quantize = !self.quantize;
                        self.audio
                            .send_command(EngineCommand::SetQuantize(self.quantize));
                    }

                    let (mode_label, mode_col) = match self.play_mode {
                        PlayMode::Multi => ("MULTI", Color32::from_rgb(224, 228, 236)),
                        PlayMode::Single => ("SINGLE", Color32::from_rgb(255, 152, 24)),
                    };
                    if toggle_chip(
                        ui,
                        self.play_mode == PlayMode::Single,
                        &format!("Mode: {mode_label}"),
                        mode_col,
                        Vec2::new(92.0, 26.0),
                    )
                    .on_hover_text("MULTI: play tracks together · SINGLE: one loop plays at a time")
                    .clicked()
                    {
                        self.play_mode = match self.play_mode {
                            PlayMode::Multi => PlayMode::Single,
                            PlayMode::Single => PlayMode::Multi,
                        };
                        self.audio
                            .send_command(EngineCommand::SetPlayMode(self.play_mode));
                    }

                    ui.separator();

                    // Master transport buttons
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("▶ START")
                                    .size(11.5)
                                    .strong()
                                    .color(Color32::from_rgb(240, 253, 244)),
                            )
                            .fill(Color32::from_rgb(21, 102, 52))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(34, 197, 94).gamma_multiply(0.55)))
                            .rounding(Rounding::same(5.0))
                            .min_size(Vec2::new(66.0, 26.0)),
                        )
                        .on_hover_text("Start all stopped tracks (Enter)")
                        .clicked()
                    {
                        self.audio.send_command(EngineCommand::StartAll);
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("■ STOP")
                                    .size(11.5)
                                    .strong()
                                    .color(Color32::from_rgb(254, 242, 242)),
                            )
                            .fill(Color32::from_rgb(127, 29, 29))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(239, 68, 68).gamma_multiply(0.55)))
                            .rounding(Rounding::same(5.0))
                            .min_size(Vec2::new(60.0, 26.0)),
                        )
                        .on_hover_text("Stop all tracks (Space)")
                        .clicked()
                    {
                        self.audio.send_command(EngineCommand::StopAll);
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("CLEAR")
                                    .size(11.5)
                                    .strong()
                                    .color(Color32::from_rgb(203, 213, 225)),
                            )
                            .fill(Color32::from_rgb(33, 39, 52))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(56, 65, 84)))
                            .rounding(Rounding::same(5.0))
                            .min_size(Vec2::new(56.0, 26.0)),
                        )
                        .on_hover_text("Clear all tracks (Backspace)")
                        .clicked()
                    {
                        self.audio.send_command(EngineCommand::ClearAll);
                    }

                    ui.separator();

                    let input_fx_label = if is_fx_active(&self.input_fx) {
                        "Input FX •"
                    } else {
                        "Input FX"
                    };
                    if toggle_chip(
                        ui,
                        self.show_input_fx || is_fx_active(&self.input_fx),
                        input_fx_label,
                        Color32::from_rgb(235, 36, 42),
                        Vec2::new(68.0, 26.0),
                    )
                    .clicked()
                    {
                        self.show_input_fx = !self.show_input_fx;
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("+ CH")
                                    .size(11.5)
                                    .strong()
                                    .color(Color32::from_rgb(235, 238, 242)),
                            )
                            .fill(Color32::from_rgb(42, 44, 50))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(86, 90, 100)))
                            .rounding(Rounding::same(5.0))
                            .min_size(Vec2::new(50.0, 26.0)),
                        )
                        .on_hover_text("Add a new loop channel")
                        .clicked()
                    {
                        self.add_channel();
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Save")
                                    .size(11.5)
                                    .strong()
                                    .color(Color32::from_rgb(235, 238, 242)),
                            )
                            .fill(Color32::from_rgb(42, 44, 50))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(86, 90, 100)))
                            .rounding(Rounding::same(5.0))
                            .min_size(Vec2::new(50.0, 26.0)),
                        )
                        .on_hover_text("Save recorded tracks as WAV files in ~/Music/loopstation_<timestamp>/")
                        .clicked()
                    {
                        match self.audio.save_loops_wav() {
                            Ok(msg) => self.save_status = Some((msg, false)),
                            Err(err) => self.save_status = Some((err, true)),
                        }
                    }
                });

                // Status / error banners
                let mut clear_status = false;
                if let Some((msg, is_err)) = &self.save_status {
                    let (fg, bg) = if *is_err {
                        (Color32::from_rgb(252, 165, 165), Color32::from_rgb(56, 20, 24))
                    } else {
                        (Color32::from_rgb(134, 239, 172), Color32::from_rgb(16, 46, 29))
                    };
                    ui.add_space(4.0);
                    egui::Frame::none()
                        .fill(bg)
                        .stroke(Stroke::new(1.0_f32, fg.gamma_multiply(0.35)))
                        .rounding(Rounding::same(5.0))
                        .inner_margin(egui::Margin::symmetric(8.0, 3.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.colored_label(fg, msg);
                                if ui.small_button("×").clicked() {
                                    clear_status = true;
                                }
                            });
                        });
                }
                if clear_status {
                    self.save_status = None;
                }

                if let Some(err) = &self.audio.last_error {
                    ui.add_space(4.0);
                    egui::Frame::none()
                        .fill(Color32::from_rgb(56, 20, 24))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(248, 113, 113).gamma_multiply(0.4)))
                        .rounding(Rounding::same(5.0))
                        .inner_margin(egui::Margin::symmetric(8.0, 3.0))
                        .show(ui, |ui| {
                            ui.colored_label(
                                Color32::from_rgb(252, 165, 165),
                                format!("Audio error: {err}"),
                            );
                        });
                }

                    // Input FX Rack Drawer (3-column aligned hardware faders)
                if self.show_input_fx {
                    ui.add_space(6.0);
                    egui::Frame::none()
                        .fill(Color32::from_rgb(13, 15, 19))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(44, 48, 58)))
                        .rounding(Rounding::same(8.0))
                        .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("INPUT FX RACK")
                                        .monospace()
                                        .strong()
                                        .size(11.0)
                                        .color(Color32::from_rgb(239, 54, 62)),
                                );
                                ui.label(
                                    RichText::new("· Pre-loop live processing · double-click fader to reset")
                                        .size(10.5)
                                        .color(Color32::from_rgb(112, 120, 136)),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui
                                        .add_enabled(
                                            is_fx_active(&self.input_fx),
                                            egui::Button::new(RichText::new("Reset FX").size(10.5))
                                                .fill(Color32::from_rgb(30, 33, 40))
                                                .rounding(Rounding::same(4.0)),
                                        )
                                        .clicked()
                                    {
                                        self.input_fx = FxSettings::default();
                                        self.audio
                                            .send_command(EngineCommand::SetInputFx(self.input_fx));
                                    }
                                });
                            });
                            ui.add_space(4.0);

                            let mut changed = false;
                            let avail_w = ui.available_width();
                            let col_w = ((avail_w - 32.0) / 3.0).max(200.0);
                            egui::Grid::new("input_fx_grid")
                                .num_columns(3)
                                .spacing(Vec2::new(16.0, 5.0))
                                .min_col_width(col_w)
                                .show(ui, |ui| {
                                    changed |= draw_hw_fader(
                                        ui,
                                        "Gate",
                                        &mut self.input_fx.gate_thresh,
                                        0.0..=0.15,
                                        0.0,
                                        col_w,
                                        Color32::from_rgb(245, 158, 11),
                                        false,
                                        |v| format!("{:.0}%", (v / 0.15) * 100.0),
                                        "Noise gate threshold (double-click to reset)",
                                    );
                                    changed |= draw_hw_fader(
                                        ui,
                                        "Sub",
                                        &mut self.input_fx.sub_mix,
                                        0.0..=1.0,
                                        0.0,
                                        col_w,
                                        Color32::from_rgb(168, 85, 247),
                                        false,
                                        |v| format!("{:.0}%", v * 100.0),
                                        "Pitch-synchronous -1 octave voice/beatbox sub",
                                    );
                                    changed |= draw_hw_fader(
                                        ui,
                                        "Comp",
                                        &mut self.input_fx.comp_amount,
                                        0.0..=1.0,
                                        0.0,
                                        col_w,
                                        Color32::from_rgb(16, 205, 118),
                                        false,
                                        |v| format!("{:.0}%", v * 100.0),
                                        "Dynamic compressor",
                                    );
                                    ui.end_row();

                                    changed |= draw_hw_fader(
                                        ui,
                                        "Drive",
                                        &mut self.input_fx.drive,
                                        0.0..=1.0,
                                        0.0,
                                        col_w,
                                        Color32::from_rgb(239, 54, 62),
                                        false,
                                        |v| format!("{:.0}%", v * 100.0),
                                        "Soft-clip saturation",
                                    );
                                    changed |= draw_hw_fader(
                                        ui,
                                        "Chorus",
                                        &mut self.input_fx.chorus_mix,
                                        0.0..=1.0,
                                        0.0,
                                        col_w,
                                        Color32::from_rgb(56, 189, 248),
                                        false,
                                        |v| format!("{:.0}%", v * 100.0),
                                        "Stereo chorus width",
                                    );
                                    changed |= draw_hw_fader(
                                        ui,
                                        "Filter",
                                        &mut self.input_fx.filter_cutoff,
                                        -1.0..=1.0,
                                        0.0,
                                        col_w,
                                        Color32::from_rgb(56, 189, 248),
                                        true,
                                        format_filter,
                                        "DJ filter (-LPF / 0 OFF / +HPF)",
                                    );
                                    ui.end_row();

                                    changed |= draw_hw_fader(
                                        ui,
                                        "Delay",
                                        &mut self.input_fx.delay_mix,
                                        0.0..=1.0,
                                        0.0,
                                        col_w,
                                        Color32::from_rgb(245, 158, 11),
                                        false,
                                        |v| format!("{:.0}%", v * 100.0),
                                        "Stereo feedback delay mix",
                                    );
                                    changed |= draw_hw_fader(
                                        ui,
                                        "Dly ms",
                                        &mut self.input_fx.delay_time_ms,
                                        50.0..=900.0,
                                        375.0,
                                        col_w,
                                        Color32::from_rgb(245, 158, 11),
                                        false,
                                        |v| format!("{v:.0}ms"),
                                        "Delay time in milliseconds",
                                    );
                                    changed |= draw_hw_fader(
                                        ui,
                                        "Reverb",
                                        &mut self.input_fx.reverb_mix,
                                        0.0..=1.0,
                                        0.0,
                                        col_w,
                                        Color32::from_rgb(168, 85, 247),
                                        false,
                                        |v| format!("{:.0}%", v * 100.0),
                                        "Stereo Schroeder reverb mix",
                                    );
                                    ui.end_row();
                                });
                            if changed {
                                self.audio
                                    .send_command(EngineCommand::SetInputFx(self.input_fx));
                            }
                        });
                }
            });

        // Main Track Deck (authentic RC-505mkII matte charcoal chassis)
        let mut remove_idx: Option<usize> = None;
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(14, 15, 17))
                    .inner_margin(egui::Margin::same(12.0)),
            )
            .show(ctx, |ui| {
                let avail = ui.available_size();
                let num_tracks = self.num_tracks();
                let gap = 8.0_f32;
                let col_w = if num_tracks <= 5 {
                    ((avail.x - gap * (num_tracks.saturating_sub(1)) as f32) / num_tracks as f32)
                        .floor()
                        .max(150.0)
                } else {
                    ((avail.x - gap * 4.0) / 5.0).floor().max(180.0)
                };

                let mut render_track_row = |ui: &mut egui::Ui, range: std::ops::Range<usize>| {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for i in range {
                            let tel = self
                                .telemetry
                                .tracks
                                .get(i)
                                .copied()
                                .unwrap_or_default();
                            let is_focused = self.focused_track == i;
                            let is_active = matches!(
                                tel.state,
                                TrackState::Recording
                                    | TrackState::Overdubbing
                                    | TrackState::Playing
                                    | TrackState::WaitingToRec
                                    | TrackState::WaitingToStop
                            );
                            let accent = state_color(tel.state);
                            let border_col = if is_active {
                                accent.gamma_multiply(0.75)
                            } else if is_focused {
                                Color32::from_rgb(235, 36, 42).gamma_multiply(0.85)
                            } else {
                                Color32::from_rgb(44, 46, 52)
                            };
                            let top_bar_col = if is_active {
                                accent
                            } else if is_focused {
                                Color32::from_rgb(235, 36, 42)
                            } else {
                                Color32::from_rgb(56, 58, 66)
                            };

                            egui::Frame::none()
                                .fill(Color32::from_rgb(24, 25, 29))
                                .stroke(Stroke::new(
                                    if is_focused || is_active {
                                        1.5_f32
                                    } else {
                                        1.0_f32
                                    },
                                    border_col,
                                ))
                                .rounding(Rounding::same(10.0))
                                .inner_margin(egui::Margin::symmetric(8.0, 9.0))
                                .show(ui, |ui| {
                                    ui.vertical(|ui| {
                                    let card_inner_w = (col_w - 20.0).max(130.0);
                                    ui.set_width(card_inner_w);
                                    ui.spacing_mut().item_spacing.y = 5.0;

                                    // Top LED accent strip + channel header (crisp Boss white/red silkscreen)
                                    draw_card_accent_bar(ui, top_bar_col, is_active || is_focused);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(format!("CH {}", i + 1))
                                                .strong()
                                                .size(11.0)
                                                .color(if is_focused {
                                                    Color32::from_rgb(248, 250, 252)
                                                } else {
                                                    Color32::from_rgb(162, 166, 174)
                                                }),
                                        );
                                        if tel.loop_sync {
                                            ui.label(
                                                RichText::new("SYNC")
                                                    .size(9.5)
                                                    .color(Color32::from_rgb(210, 214, 222).gamma_multiply(0.75)),
                                            );
                                        }
                                        if num_tracks > 1 {
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui
                                                        .add(
                                                            egui::Button::new(
                                                                RichText::new("x")
                                                                    .strong()
                                                                    .size(11.0)
                                                                    .color(Color32::from_rgb(148, 163, 184)),
                                                            )
                                                            .fill(Color32::TRANSPARENT)
                                                            .rounding(Rounding::same(4.0))
                                                            .min_size(Vec2::splat(18.0)),
                                                        )
                                                        .on_hover_text("Remove channel")
                                                        .clicked()
                                                    {
                                                        remove_idx = Some(i);
                                                    }
                                                },
                                            );
                                        }
                                    });

                                    // Glowing Loop Wheel
                                    let wheel_size = (card_inner_w - 18.0).clamp(112.0, 168.0);
                                    ui.vertical_centered(|ui| {
                                        if draw_loop_wheel(
                                            ui,
                                            i + 1,
                                            tel.state,
                                            tel.playhead_norm,
                                            tel.loop_seconds,
                                            tel.reverse,
                                            tel.one_shot,
                                            wheel_size,
                                        )
                                        .clicked()
                                        {
                                            self.focused_track = i;
                                            self.audio.send_command(EngineCommand::TrackAction(
                                                i,
                                                TrackCmd::RecPlayDub,
                                            ));
                                        }
                                    });

                                    // Primary REC / PLAY / DUB + STOP buttons
                                    let (btn_text, btn_col, btn_border) = match tel.state {
                                        TrackState::Empty => (
                                            "REC",
                                            Color32::from_rgb(175, 28, 34),
                                            Color32::from_rgb(239, 68, 68).gamma_multiply(0.6),
                                        ),
                                        TrackState::WaitingToRec => (
                                            "WAIT",
                                            Color32::from_rgb(161, 98, 7),
                                            Color32::from_rgb(250, 204, 21).gamma_multiply(0.6),
                                        ),
                                        TrackState::Recording => (
                                            "PLAY",
                                            Color32::from_rgb(21, 118, 56),
                                            Color32::from_rgb(34, 197, 94).gamma_multiply(0.65),
                                        ),
                                        TrackState::Playing => {
                                            if tel.one_shot {
                                                (
                                                    "HIT",
                                                    Color32::from_rgb(126, 34, 206),
                                                    Color32::from_rgb(192, 132, 252).gamma_multiply(0.65),
                                                )
                                            } else {
                                                (
                                                    "DUB",
                                                    Color32::from_rgb(180, 83, 9),
                                                    Color32::from_rgb(251, 191, 36).gamma_multiply(0.6),
                                                )
                                            }
                                        }
                                        TrackState::Overdubbing => (
                                            "PLAY",
                                            Color32::from_rgb(21, 118, 56),
                                            Color32::from_rgb(34, 197, 94).gamma_multiply(0.65),
                                        ),
                                        TrackState::WaitingToStop => (
                                            "PLAY",
                                            Color32::from_rgb(21, 118, 56),
                                            Color32::from_rgb(34, 197, 94).gamma_multiply(0.65),
                                        ),
                                        TrackState::Stopped => {
                                            if tel.one_shot {
                                                (
                                                    "HIT",
                                                    Color32::from_rgb(126, 34, 206),
                                                    Color32::from_rgb(192, 132, 252).gamma_multiply(0.65),
                                                )
                                            } else {
                                                (
                                                    "PLAY",
                                                    Color32::from_rgb(21, 118, 56),
                                                    Color32::from_rgb(34, 197, 94).gamma_multiply(0.65),
                                                )
                                            }
                                        }
                                    };

                                    let rec_key = self.key_short(BindableAction::TrackRecDub(i));
                                    let oneshot_key = self.key_short(BindableAction::TrackOneShot(i));
                                    let stop_key = self.key_short(BindableAction::TrackStop(i));
                                    let undo_key = self.key_short(BindableAction::TrackUndo(i));
                                    let clr_key = self.key_short(BindableAction::TrackClear(i));

                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 5.0;
                                        let primary_w = ((card_inner_w - 5.0) * 0.62).floor();
                                        let stop_w = (card_inner_w - 5.0 - primary_w).max(46.0);
                                        let is_lit_primary = matches!(
                                            tel.state,
                                            TrackState::Recording
                                                | TrackState::Playing
                                                | TrackState::Overdubbing
                                                | TrackState::WaitingToRec
                                                | TrackState::WaitingToStop
                                        );
                                        if draw_hw_pad(
                                            ui,
                                            &rec_key,
                                            btn_text,
                                            Vec2::new(primary_w, 36.0),
                                            btn_col,
                                            btn_border,
                                            is_lit_primary,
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
                                        if draw_hw_pad(
                                            ui,
                                            &stop_key,
                                            "■",
                                            Vec2::new(stop_w, 36.0),
                                            Color32::from_rgb(38, 42, 52),
                                            Color32::from_rgb(100, 108, 126),
                                            false,
                                            true,
                                        )
                                        .on_hover_text(format!("Stop Track {} ([{stop_key}])", i + 1))
                                        .clicked()
                                        {
                                            self.focused_track = i;
                                            self.audio.send_command(EngineCommand::TrackAction(
                                                i,
                                                TrackCmd::Stop,
                                            ));
                                        }
                                    });

                                    // Dedicated One-Shot MPC Trigger Pad (Boss crimson backlit pad)
                                    let has_audio = tel.loop_seconds > 0.0;
                                    let os_resp = draw_hw_pad(
                                        ui,
                                        &oneshot_key,
                                        "ONE-SHOT",
                                        Vec2::new(card_inner_w, 31.0),
                                        Color32::from_rgb(44, 46, 52),
                                        Color32::from_rgb(235, 36, 42),
                                        has_audio && tel.state == TrackState::Playing && tel.one_shot,
                                        has_audio,
                                    )
                                    .on_hover_text("Play once from start (restarts if hit again)");
                                    let pressed_now = os_resp.hovered()
                                        && ui.input(|ip| ip.pointer.primary_pressed());
                                    if pressed_now
                                        || os_resp.clicked()
                                            && !ui.input(|ip| ip.pointer.any_released())
                                    {
                                        self.focused_track = i;
                                        self.audio.send_command(EngineCommand::TrackAction(
                                            i,
                                            TrackCmd::TriggerOneShot,
                                        ));
                                    }

                                    // Equal-width Undo / Redo / Clear row
                                    let third_w = ((card_inner_w - 8.0) / 3.0).floor();
                                    let last_w = (card_inner_w - 8.0 - third_w * 2.0).max(third_w);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        if ui
                                            .add_enabled(
                                                tel.undo_depth > 0,
                                                egui::Button::new(
                                                    RichText::new(format!(
                                                        "[{undo_key}] U{}",
                                                        tel.undo_depth
                                                    ))
                                                    .size(10.5),
                                                )
                                                .fill(Color32::from_rgb(31, 37, 49))
                                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(48, 56, 72)))
                                                .rounding(Rounding::same(5.0))
                                                .min_size(Vec2::new(third_w, 24.0)),
                                            )
                                            .on_hover_text("Undo last overdub")
                                            .clicked()
                                        {
                                            self.focused_track = i;
                                            self.audio.send_command(EngineCommand::TrackAction(
                                                i,
                                                TrackCmd::Undo,
                                            ));
                                        }
                                        if ui
                                            .add_enabled(
                                                tel.redo_depth > 0,
                                                egui::Button::new(
                                                    RichText::new(format!("R{}", tel.redo_depth))
                                                        .size(10.5),
                                                )
                                                .fill(Color32::from_rgb(31, 37, 49))
                                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(48, 56, 72)))
                                                .rounding(Rounding::same(5.0))
                                                .min_size(Vec2::new(third_w, 24.0)),
                                            )
                                            .on_hover_text("Redo")
                                            .clicked()
                                        {
                                            self.focused_track = i;
                                            self.audio.send_command(EngineCommand::TrackAction(
                                                i,
                                                TrackCmd::Redo,
                                            ));
                                        }
                                        if ui
                                            .add_sized(
                                                [last_w, 24.0],
                                                egui::Button::new(
                                                    RichText::new(format!("[{clr_key}] CLR"))
                                                        .size(10.5)
                                                        .color(Color32::from_rgb(248, 180, 180)),
                                                )
                                                .fill(Color32::from_rgb(44, 28, 32))
                                                .stroke(Stroke::new(
                                                    1.0_f32,
                                                    Color32::from_rgb(127, 45, 52),
                                                ))
                                                .rounding(Rounding::same(5.0)),
                                            )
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

                                    // Equal-width Mode toggles: REV / 1-SHOT / SYNC
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        if toggle_chip(
                                            ui,
                                            tel.reverse,
                                            "REV",
                                            Color32::from_rgb(255, 152, 24),
                                            Vec2::new(third_w, 23.0),
                                        )
                                        .on_hover_text("Reverse playback")
                                        .clicked()
                                        {
                                            self.audio.send_command(EngineCommand::SetTrackReverse(
                                                i,
                                                !tel.reverse,
                                            ));
                                        }
                                        if toggle_chip(
                                            ui,
                                            tel.one_shot,
                                            "1-SHOT",
                                            Color32::from_rgb(235, 36, 42),
                                            Vec2::new(third_w, 23.0),
                                        )
                                        .on_hover_text("Toggle MPC one-shot mode")
                                        .clicked()
                                        {
                                            self.audio.send_command(EngineCommand::SetTrackOneShot(
                                                i,
                                                !tel.one_shot,
                                            ));
                                        }
                                        if toggle_chip(
                                            ui,
                                            tel.loop_sync,
                                            "SYNC",
                                            Color32::from_rgb(232, 235, 240),
                                            Vec2::new(last_w, 23.0),
                                        )
                                        .on_hover_text("Sync loop length to master track")
                                        .clicked()
                                        {
                                            self.audio.send_command(EngineCommand::SetTrackLoopSync(
                                                i,
                                                !tel.loop_sync,
                                            ));
                                        }
                                    });

                                    ui.add_space(2.0);

                                    // Segmented stereo peak meter
                                    draw_stereo_meter(
                                        ui,
                                        tel.peak_l,
                                        tel.peak_r,
                                        card_inner_w,
                                        14.0,
                                    );

                                    // Aligned hardware Volume & Pan faders
                                    if draw_hw_fader(
                                        ui,
                                        "Vol",
                                        &mut self.track_volumes[i],
                                        0.0..=1.2,
                                        0.85,
                                        card_inner_w,
                                        if is_active {
                                            accent
                                        } else {
                                            Color32::from_rgb(220, 224, 232)
                                        },
                                        false,
                                        |v| format!("{:.0}%", v * 100.0),
                                        "Track output volume (double-click to reset)",
                                    ) {
                                        self.audio.send_command(EngineCommand::SetTrackVolume(
                                            i,
                                            self.track_volumes[i],
                                        ));
                                    }
                                    if draw_hw_fader(
                                        ui,
                                        "Pan",
                                        &mut self.track_pans[i],
                                        -1.0..=1.0,
                                        0.0,
                                        card_inner_w,
                                        Color32::from_rgb(196, 200, 208),
                                        true,
                                        format_pan,
                                        "Stereo panning (double-click to center)",
                                    ) {
                                        self.audio.send_command(EngineCommand::SetTrackPan(
                                            i,
                                            self.track_pans[i],
                                        ));
                                    }

                                    // Track FX drawer toggle
                                    let trk_fx_active = is_fx_active(&self.track_fx[i]);
                                    let trk_fx_label = if trk_fx_active {
                                        "Track FX •"
                                    } else {
                                        "Track FX"
                                    };
                                    if toggle_chip(
                                        ui,
                                        self.track_fx_open[i] || trk_fx_active,
                                        trk_fx_label,
                                        Color32::from_rgb(235, 36, 42),
                                        Vec2::new(card_inner_w, 22.0),
                                    )
                                    .clicked()
                                    {
                                        self.track_fx_open[i] = !self.track_fx_open[i];
                                    }

                                    if self.track_fx_open[i] {
                                        egui::Frame::none()
                                            .fill(Color32::from_rgb(13, 16, 23))
                                            .stroke(Stroke::new(
                                                1.0_f32,
                                                Color32::from_rgb(36, 44, 58),
                                            ))
                                            .rounding(Rounding::same(6.0))
                                            .inner_margin(egui::Margin::same(6.0))
                                            .show(ui, |ui| {
                                                let fx_w = (card_inner_w - 14.0).max(110.0);
                                                let mut changed = false;
                                                let fx = &mut self.track_fx[i];
                                                changed |= draw_hw_fader(
                                                    ui,
                                                    "Flt",
                                                    &mut fx.filter_cutoff,
                                                    -1.0..=1.0,
                                                    0.0,
                                                    fx_w,
                                                    Color32::from_rgb(56, 189, 248),
                                                    true,
                                                    format_filter,
                                                    "DJ filter (-LPF / 0 OFF / +HPF)",
                                                );
                                                changed |= draw_hw_fader(
                                                    ui,
                                                    "Dly",
                                                    &mut fx.delay_mix,
                                                    0.0..=1.0,
                                                    0.0,
                                                    fx_w,
                                                    Color32::from_rgb(245, 158, 11),
                                                    false,
                                                    |v| format!("{:.0}%", v * 100.0),
                                                    "Stereo delay mix",
                                                );
                                                changed |= draw_hw_fader(
                                                    ui,
                                                    "Rev",
                                                    &mut fx.reverb_mix,
                                                    0.0..=1.0,
                                                    0.0,
                                                    fx_w,
                                                    Color32::from_rgb(168, 85, 247),
                                                    false,
                                                    |v| format!("{:.0}%", v * 100.0),
                                                    "Stereo reverb mix",
                                                );
                                                if changed {
                                                    self.audio.send_command(
                                                        EngineCommand::SetTrackFx(i, *fx),
                                                    );
                                                }
                                            });
                                    }
                                    });
                                });
                        }
                    });
                };

                if num_tracks <= 5 {
                    render_track_row(ui, 0..num_tracks);
                } else {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for start in (0..num_tracks).step_by(5) {
                                let end = (start + 5).min(num_tracks);
                                render_track_row(ui, start..end);
                                if end < num_tracks {
                                    ui.add_space(gap);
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
                .frame(
                    egui::Frame::window(&ctx.style())
                        .fill(Color32::from_rgb(16, 20, 28))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(48, 56, 74)))
                        .rounding(Rounding::same(10.0))
                        .inner_margin(egui::Margin::same(12.0)),
                )
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new(
                            "Click any keycap button and press a key to rebind (Esc cancels).",
                        )
                        .size(12.0)
                        .color(Color32::from_rgb(148, 163, 184)),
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
                                        "Press any key...".to_string()
                                    } else {
                                        self.keybinds[idx]
                                            .key
                                            .map(format_key)
                                            .unwrap_or_else(|| "Unbound".to_string())
                                    };
                                    let (fill, stroke, fg) = if is_waiting {
                                        (
                                            Color32::from_rgb(30, 64, 175),
                                            Color32::from_rgb(96, 165, 250),
                                            Color32::WHITE,
                                        )
                                    } else if is_bound {
                                        (
                                            Color32::from_rgb(32, 39, 52),
                                            Color32::from_rgb(66, 77, 98),
                                            Color32::from_rgb(241, 245, 249),
                                        )
                                    } else {
                                        (
                                            Color32::from_rgb(22, 26, 35),
                                            Color32::from_rgb(44, 52, 68),
                                            Color32::from_rgb(100, 116, 139),
                                        )
                                    };
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(btn_lbl)
                                                    .monospace()
                                                    .size(11.5)
                                                    .color(fg),
                                            )
                                            .fill(fill)
                                            .stroke(Stroke::new(1.0_f32, stroke))
                                            .rounding(Rounding::same(5.0))
                                            .min_size(Vec2::new(104.0, 22.0)),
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

fn group_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(Color32::from_rgb(16, 17, 20))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(44, 46, 52)))
        .rounding(Rounding::same(6.0))
        .inner_margin(egui::Margin::symmetric(8.0, 4.0))
}

fn lcd_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(Color32::from_rgb(9, 10, 12))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(68, 72, 80)))
        .rounding(Rounding::same(5.0))
        .inner_margin(egui::Margin::symmetric(8.0, 4.0))
}

fn is_fx_active(fx: &FxSettings) -> bool {
    let d = FxSettings::default();
    (fx.gate_thresh - d.gate_thresh).abs() > 0.001
        || (fx.sub_mix - d.sub_mix).abs() > 0.005
        || (fx.comp_amount - d.comp_amount).abs() > 0.01
        || (fx.drive - d.drive).abs() > 0.01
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
        format!("LP{:.0}", -cutoff * 100.0)
    } else if cutoff > 0.02 {
        format!("HP{:.0}", cutoff * 100.0)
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

fn configure_dark_studio_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.spacing.button_padding = Vec2::new(7.0, 4.0);
    style.spacing.slider_rail_height = 5.5;
    style.spacing.interact_size.y = 22.0;

    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = Color32::from_rgb(22, 23, 26);
    visuals.panel_fill = Color32::from_rgb(14, 15, 17);
    visuals.extreme_bg_color = Color32::from_rgb(9, 10, 12);
    visuals.faint_bg_color = Color32::from_rgb(26, 27, 31);
    visuals.override_text_color = Some(Color32::from_rgb(236, 238, 242));

    visuals.window_rounding = Rounding::same(9.0);
    visuals.window_stroke = Stroke::new(1.0_f32, Color32::from_rgb(56, 58, 64));
    visuals.menu_rounding = Rounding::same(6.0);

    visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(24, 25, 29);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(44, 46, 52));
    visuals.widgets.noninteractive.rounding = Rounding::same(5.0);

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(33, 35, 40);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(33, 35, 40);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(56, 58, 66));
    visuals.widgets.inactive.rounding = Rounding::same(5.0);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(44, 46, 52);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(44, 46, 52);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(112, 116, 126));
    visuals.widgets.hovered.rounding = Rounding::same(5.0);

    visuals.widgets.active.bg_fill = Color32::from_rgb(56, 58, 66);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(56, 58, 66);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(235, 36, 42));
    visuals.widgets.active.rounding = Rounding::same(5.0);

    visuals.selection.bg_fill = Color32::from_rgb(235, 36, 42);
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(252, 165, 165));

    style.visuals = visuals;
    ctx.set_style(style);
}
