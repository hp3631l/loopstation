pub mod audio;
pub mod dsp;
pub mod fx_rack;
pub mod track;

use dsp::{FxSettings, MasterLimiter, Metronome, StereoFxChain};
use fx_rack::{FxRackConfig, FxRackDsp, FxTarget, FX_BANKS, FX_SLOTS_PER_BANK};
use track::{LoopTrack, TrackState, MAX_LOOP_FRAMES};

pub const INITIAL_TRACKS: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayMode {
    Multi,
    Single,
}

#[derive(Clone, Copy, Debug)]
pub enum TrackCmd {
    /// Primary RC-505 button: Empty -> Rec -> Play -> Overdub -> Play; Stopped -> Play
    RecPlayDub,
    TriggerOneShot,
    Stop,
    Undo,
    Redo,
    Clear,
}

pub enum EngineCommand {
    TrackAction(usize, TrackCmd),
    AddTrack(Box<LoopTrack>),
    RemoveTrack(usize),
    SetTrackVolume(usize, f32),
    SetTrackPan(usize, f32),
    SetTrackReverse(usize, bool),
    SetTrackOneShot(usize, bool),
    SetTrackLoopSync(usize, bool),
    SetTrackFxSend(usize, bool),
    #[allow(dead_code)]
    SetTrackFx(usize, FxSettings),
    SetPlayMode(PlayMode),
    SetMasterBpm(f32),
    SetQuantize(bool),
    SetMetronomeEnabled(bool),
    SetMetronomeVolume(f32),
    SetInputGain(f32),
    SetMonitorEnabled(bool),
    #[allow(dead_code)]
    SetInputFx(FxSettings),
    SetInputFxRack(Box<FxRackConfig>),
    SetTrackFxRack(Box<FxRackConfig>),
    SetFxSlotEnabled {
        target: FxTarget,
        bank: usize,
        slot: usize,
        enabled: bool,
    },
    SetFxActiveBank {
        target: FxTarget,
        bank: usize,
    },
    SetMasterVolume(f32),
    TapTempo(f64), // timestamp in seconds
    StopAll,
    StartAll,
    ClearAll,
}

#[derive(Clone, Copy, Debug)]
pub struct TrackTelemetry {
    pub state: TrackState,
    pub playhead_norm: f32,
    pub loop_seconds: f32,
    pub undo_depth: usize,
    pub redo_depth: usize,
    pub peak_l: f32,
    pub peak_r: f32,
    pub reverse: bool,
    pub one_shot: bool,
    pub loop_sync: bool,
    #[allow(dead_code)]
    pub fx_send: bool,
}

impl Default for TrackTelemetry {
    fn default() -> Self {
        Self {
            state: TrackState::Empty,
            playhead_norm: 0.0,
            loop_seconds: 0.0,
            undo_depth: 0,
            redo_depth: 0,
            peak_l: 0.0,
            peak_r: 0.0,
            reverse: false,
            one_shot: false,
            loop_sync: true,
            fx_send: true,
        }
    }
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct EngineTelemetry {
    pub tracks: Vec<TrackTelemetry>,
    pub bpm: f32,
    pub current_beat: usize, // 0..4
    pub beat_progress: f32,  // 0.0..1.0
    pub input_peak_l: f32,
    pub input_peak_r: f32,
    pub master_peak_l: f32,
    pub master_peak_r: f32,
    pub sample_rate: f32,
}

impl Default for EngineTelemetry {
    fn default() -> Self {
        Self {
            tracks: vec![TrackTelemetry::default(); INITIAL_TRACKS],
            bpm: 120.0,
            current_beat: 0,
            beat_progress: 0.0,
            input_peak_l: 0.0,
            input_peak_r: 0.0,
            master_peak_l: 0.0,
            master_peak_r: 0.0,
            sample_rate: 48000.0,
        }
    }
}

pub struct LooperEngine {
    sample_rate: f32,
    pub tracks: Vec<LoopTrack>,
    pub play_mode: PlayMode,
    pub bpm: f32,
    pub beats_per_bar: usize,
    pub quantize: bool,
    pub metronome_enabled: bool,
    pub metronome_volume: f32,
    pub input_gain: f32,
    pub monitor_enabled: bool,
    pub master_volume: f32,
    pub input_fx_settings: FxSettings,
    pub input_fx_rack: FxRackConfig,
    pub track_fx_rack: FxRackConfig,

    input_fx_chain: StereoFxChain,
    input_fx_dsp: FxRackDsp,
    track_fx_dsp: FxRackDsp,
    metronome: Metronome,
    limiter: MasterLimiter,

    master_loop_frames: Option<usize>,
    master_track_idx: Option<usize>,
    beat_sample_counter: usize,
    current_beat: usize,
    last_tap_time: Option<f64>,

    input_peak_l: f32,
    input_peak_r: f32,
    master_peak_l: f32,
    master_peak_r: f32,
}

impl LooperEngine {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(8000.0);
        Self {
            sample_rate: sr,
            tracks: (0..INITIAL_TRACKS).map(|_| LoopTrack::new(sr)).collect(),
            play_mode: PlayMode::Multi,
            bpm: 120.0,
            beats_per_bar: 4,
            quantize: true,
            metronome_enabled: false,
            metronome_volume: 0.6,
            input_gain: 1.0,
            monitor_enabled: false,
            master_volume: 0.9,
            input_fx_settings: FxSettings::default(),
            input_fx_rack: FxRackConfig::default_input(),
            track_fx_rack: FxRackConfig::default_track(),
            input_fx_chain: StereoFxChain::new(sr),
            input_fx_dsp: FxRackDsp::new(sr),
            track_fx_dsp: FxRackDsp::new(sr),
            metronome: Metronome::new(sr),
            limiter: MasterLimiter::new(),
            master_loop_frames: None,
            master_track_idx: None,
            beat_sample_counter: 0,
            current_beat: 0,
            last_tap_time: None,
            input_peak_l: 0.0,
            input_peak_r: 0.0,
            master_peak_l: 0.0,
            master_peak_r: 0.0,
        }
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let sr = sample_rate.max(8000.0);
        self.sample_rate = sr;
        self.input_fx_chain.set_sample_rate(sr);
        self.input_fx_dsp.set_sample_rate(sr);
        self.track_fx_dsp.set_sample_rate(sr);
        self.metronome.set_sample_rate(sr);
        for t in &mut self.tracks {
            t.set_sample_rate(sr);
        }
    }

    #[inline]
    fn samples_per_beat(&self) -> usize {
        ((60.0 / self.bpm.clamp(40.0, 240.0)) * self.sample_rate).round() as usize
    }

    #[inline]
    fn samples_per_bar(&self) -> usize {
        self.samples_per_beat() * self.beats_per_bar
    }

    fn has_any_recorded_loop(&self) -> bool {
        self.tracks.iter().any(|t| t.loop_len() > 0)
    }

    pub fn handle_command(&mut self, cmd: EngineCommand) {
        match cmd {
            EngineCommand::AddTrack(mut track) => {
                track.set_sample_rate(self.sample_rate);
                self.tracks.push(*track);
            }
            EngineCommand::RemoveTrack(idx) => {
                if self.tracks.len() > 1 && idx < self.tracks.len() {
                    self.tracks.remove(idx);
                    if let Some(m) = self.master_track_idx {
                        if m == idx {
                            let next_master = self
                                .tracks
                                .iter()
                                .position(|t| !t.one_shot && t.loop_len() > 0);
                            self.master_track_idx = next_master;
                            self.master_loop_frames =
                                next_master.map(|i| self.tracks[i].loop_len());
                        } else if m > idx {
                            self.master_track_idx = Some(m - 1);
                        }
                    }
                    if !self.has_any_recorded_loop() {
                        self.master_loop_frames = None;
                        self.master_track_idx = None;
                    }
                }
            }
            EngineCommand::TrackAction(idx, action) if idx < self.tracks.len() => {
                self.handle_track_action(idx, action);
            }
            EngineCommand::SetTrackVolume(idx, v) if idx < self.tracks.len() => {
                self.tracks[idx].volume = v.clamp(0.0, 1.5);
            }
            EngineCommand::SetTrackPan(idx, p) if idx < self.tracks.len() => {
                self.tracks[idx].pan = p.clamp(-1.0, 1.0);
            }
            EngineCommand::SetTrackReverse(idx, rev) if idx < self.tracks.len() => {
                self.tracks[idx].reverse = rev;
            }
            EngineCommand::SetTrackOneShot(idx, os) if idx < self.tracks.len() => {
                self.tracks[idx].one_shot = os;
            }
            EngineCommand::SetTrackLoopSync(idx, sync) if idx < self.tracks.len() => {
                self.tracks[idx].loop_sync = sync;
            }
            EngineCommand::SetTrackFxSend(idx, send) if idx < self.tracks.len() => {
                self.tracks[idx].fx_send = send;
            }
            EngineCommand::SetTrackFx(idx, fx) if idx < self.tracks.len() => {
                self.tracks[idx].fx_settings = fx;
            }
            EngineCommand::SetPlayMode(mode) => {
                self.play_mode = mode;
            }
            EngineCommand::SetMasterBpm(bpm) => {
                self.bpm = bpm.clamp(40.0, 240.0);
            }
            EngineCommand::SetQuantize(q) => {
                self.quantize = q;
            }
            EngineCommand::SetMetronomeEnabled(en) => {
                self.metronome_enabled = en;
                if en {
                    self.beat_sample_counter = 0;
                    self.current_beat = 0;
                }
            }
            EngineCommand::SetMetronomeVolume(v) => {
                self.metronome_volume = v.clamp(0.0, 1.2);
            }
            EngineCommand::SetInputGain(g) => {
                self.input_gain = g.clamp(0.0, 3.0);
            }
            EngineCommand::SetMonitorEnabled(en) => {
                self.monitor_enabled = en;
            }
            EngineCommand::SetInputFx(fx) => {
                self.input_fx_settings = fx;
            }
            EngineCommand::SetInputFxRack(rack) => {
                self.input_fx_rack = *rack;
            }
            EngineCommand::SetTrackFxRack(rack) => {
                self.track_fx_rack = *rack;
            }
            EngineCommand::SetFxSlotEnabled {
                target,
                bank,
                slot,
                enabled,
            } => {
                if bank < FX_BANKS && slot < FX_SLOTS_PER_BANK {
                    match target {
                        FxTarget::Input => {
                            self.input_fx_rack.banks[bank].slots[slot].enabled = enabled;
                        }
                        FxTarget::Track => {
                            self.track_fx_rack.banks[bank].slots[slot].enabled = enabled;
                        }
                    }
                }
            }
            EngineCommand::SetFxActiveBank { target, bank } => {
                if bank < FX_BANKS {
                    match target {
                        FxTarget::Input => self.input_fx_rack.active_bank = bank,
                        FxTarget::Track => self.track_fx_rack.active_bank = bank,
                    }
                }
            }
            EngineCommand::SetMasterVolume(v) => {
                self.master_volume = v.clamp(0.0, 1.5);
            }
            EngineCommand::TapTempo(now_secs) => {
                if let Some(prev) = self.last_tap_time {
                    let dt = now_secs - prev;
                    if dt > 0.25 && dt < 1.5 {
                        self.bpm = (60.0 / dt as f32).clamp(40.0, 240.0);
                    }
                }
                self.last_tap_time = Some(now_secs);
            }
            EngineCommand::StopAll => {
                for i in 0..self.tracks.len() {
                    match self.tracks[i].state {
                        TrackState::Recording => {
                            self.finish_recording_for_track(i);
                            self.tracks[i].stop_playback();
                        }
                        TrackState::Playing | TrackState::Overdubbing | TrackState::WaitingToStop => {
                            self.tracks[i].stop_playback();
                        }
                        TrackState::WaitingToRec => {
                            self.tracks[i].state = TrackState::Empty;
                        }
                        _ => {}
                    }
                }
            }
            EngineCommand::StartAll => {
                for t in &mut self.tracks {
                    if t.state == TrackState::Stopped && t.loop_len() > 0 {
                        t.playhead = 0;
                        t.state = TrackState::Playing;
                    }
                }
            }
            EngineCommand::ClearAll => {
                for t in &mut self.tracks {
                    t.clear();
                }
                self.master_loop_frames = None;
                self.master_track_idx = None;
            }
            _ => {}
        }
    }

    fn handle_track_action(&mut self, idx: usize, action: TrackCmd) {
        match action {
            TrackCmd::RecPlayDub => {
                let state = self.tracks[idx].state;
                let is_oneshot = self.tracks[idx].one_shot;
                match state {
                    TrackState::Empty => {
                        let master_playing = self.master_track_idx.map_or(false, |m| {
                            matches!(
                                self.tracks[m].state,
                                TrackState::Playing | TrackState::Overdubbing
                            )
                        });
                        let should_wait = !is_oneshot
                            && self.quantize
                            && ((self.tracks[idx].loop_sync && master_playing)
                                || self.metronome_enabled);
                        if should_wait {
                            self.tracks[idx].state = TrackState::WaitingToRec;
                        } else {
                            self.tracks[idx].start_recording();
                            if !is_oneshot && !self.has_any_recorded_loop() {
                                self.beat_sample_counter = 0;
                                self.current_beat = 0;
                            }
                        }
                    }
                    TrackState::WaitingToRec => {
                        self.tracks[idx].state = TrackState::Empty;
                    }
                    TrackState::Recording => {
                        self.finish_recording_for_track(idx);
                    }
                    TrackState::Playing => {
                        if is_oneshot {
                            self.tracks[idx].trigger_oneshot();
                        } else {
                            self.tracks[idx].oneshot_pass = false;
                            self.tracks[idx].begin_overdub();
                        }
                    }
                    TrackState::Overdubbing => {
                        self.tracks[idx].state = TrackState::Playing;
                    }
                    TrackState::Stopped => {
                        if is_oneshot {
                            self.tracks[idx].trigger_oneshot();
                        } else {
                            if self.play_mode == PlayMode::Single {
                                for (i, t) in self.tracks.iter_mut().enumerate() {
                                    if i != idx
                                        && !t.one_shot
                                        && matches!(t.state, TrackState::Playing | TrackState::Overdubbing)
                                    {
                                        t.stop_playback();
                                    }
                                }
                            }
                            self.tracks[idx].oneshot_pass = false;
                            self.tracks[idx].playhead = 0;
                            self.tracks[idx].state = TrackState::Playing;
                        }
                    }
                    TrackState::WaitingToStop => {
                        self.tracks[idx].oneshot_pass = false;
                        self.tracks[idx].state = TrackState::Playing;
                    }
                }
            }
            TrackCmd::TriggerOneShot => {
                match self.tracks[idx].state {
                    TrackState::Empty => {
                        self.tracks[idx].start_recording();
                    }
                    TrackState::Recording => {
                        self.finish_recording_for_track(idx);
                        self.tracks[idx].trigger_oneshot();
                    }
                    _ => {
                        self.tracks[idx].trigger_oneshot();
                    }
                }
            }
            TrackCmd::Stop => {
                let is_oneshot = self.tracks[idx].one_shot;
                match self.tracks[idx].state {
                    TrackState::Recording => {
                        self.finish_recording_for_track(idx);
                        self.tracks[idx].stop_playback();
                    }
                    TrackState::Playing | TrackState::Overdubbing => {
                        if !is_oneshot && self.quantize && self.tracks[idx].loop_sync {
                            self.tracks[idx].state = TrackState::WaitingToStop;
                        } else {
                            self.tracks[idx].stop_playback();
                        }
                    }
                    TrackState::WaitingToStop => {
                        self.tracks[idx].stop_playback();
                    }
                    TrackState::WaitingToRec => {
                        self.tracks[idx].state = TrackState::Empty;
                    }
                    _ => {}
                }
            }
            TrackCmd::Undo => {
                self.tracks[idx].undo();
            }
            TrackCmd::Redo => {
                self.tracks[idx].redo();
            }
            TrackCmd::Clear => {
                self.tracks[idx].clear();
                if self.master_track_idx == Some(idx) {
                    let next_master = self
                        .tracks
                        .iter()
                        .position(|t| !t.one_shot && t.loop_len() > 0);
                    self.master_track_idx = next_master;
                    self.master_loop_frames =
                        next_master.map(|m| self.tracks[m].loop_len());
                }
                if !self.has_any_recorded_loop() {
                    self.master_loop_frames = None;
                    self.master_track_idx = None;
                }
            }
        }
    }

    fn finish_recording_for_track(&mut self, idx: usize) {
        let recorded_len = self.tracks[idx].loop_len();
        if recorded_len == 0 {
            self.tracks[idx].clear();
            return;
        }

        if self.tracks[idx].one_shot {
            // One-shot MPC samples keep their exact chop length and don't choke loops
            self.tracks[idx].finish_recording(None);
            return;
        }

        let target_len = if let Some(base) = self.master_loop_frames {
            if self.tracks[idx].loop_sync && self.quantize && base > 0 {
                // Snap to nearest whole multiple (1x, 2x, 3x, 4x...) of base loop
                let mult = ((recorded_len as f32 / base as f32).round() as usize).max(1);
                let snapped = (base * mult).min(MAX_LOOP_FRAMES);
                Some(snapped)
            } else {
                None
            }
        } else {
            // First recorded loop! Establish master loop length and infer BPM if free-running
            let final_len = if self.metronome_enabled && self.quantize {
                let bar = self.samples_per_bar();
                let bars = ((recorded_len as f32 / bar as f32).round() as usize).max(1);
                (bar * bars).min(MAX_LOOP_FRAMES)
            } else {
                // Infer a musical BPM (60..180) from the first loop duration
                let secs = recorded_len as f32 / self.sample_rate;
                let mut inferred_bpm = (self.beats_per_bar as f32 * 60.0) / secs.max(0.2);
                while inferred_bpm < 65.0 {
                    inferred_bpm *= 2.0;
                }
                while inferred_bpm > 175.0 {
                    inferred_bpm *= 0.5;
                }
                self.bpm = inferred_bpm.clamp(40.0, 240.0);
                recorded_len
            };
            self.master_loop_frames = Some(final_len);
            self.master_track_idx = Some(idx);
            self.beat_sample_counter = 0;
            self.current_beat = 0;
            Some(final_len)
        };

        if self.play_mode == PlayMode::Single {
            for (i, t) in self.tracks.iter_mut().enumerate() {
                if i != idx && matches!(t.state, TrackState::Playing | TrackState::Overdubbing) {
                    t.state = TrackState::Stopped;
                    t.playhead = 0;
                }
            }
        }

        self.tracks[idx].finish_recording(target_len);
    }

    /// Processes a block of stereo audio. `in_buf` and `out_buf` are interleaved stereo `(L, R)`.
    pub fn process_block(&mut self, in_buf: &[f32], out_buf: &mut [f32]) {
        let frames = out_buf.len() / 2;
        let spb = self.samples_per_beat().max(1);

        for f in 0..frames {
            let raw_l = in_buf.get(f * 2).copied().unwrap_or(0.0) * self.input_gain;
            let raw_r = in_buf.get(f * 2 + 1).copied().unwrap_or(raw_l) * self.input_gain;

            self.input_peak_l = (self.input_peak_l * 0.9992).max(raw_l.abs());
            self.input_peak_r = (self.input_peak_r * 0.9992).max(raw_r.abs());

            // Apply Input FX (new RC-505mkII A-D x 4 rack)
            let (fx_l, fx_r) =
                self.input_fx_dsp
                    .process(raw_l, raw_r, self.bpm, &self.input_fx_rack);

            // Determine sync boundary: follow the master track's loop start if playing;
            // otherwise fall back to the metronome downbeat when metronome is enabled.
            let master_playing = self.master_track_idx.map_or(false, |m| {
                matches!(
                    self.tracks[m].state,
                    TrackState::Playing | TrackState::Overdubbing
                )
            });
            let master_at_start = self
                .master_track_idx
                .map_or(false, |m| master_playing && self.tracks[m].playhead == 0);

            if master_at_start {
                self.beat_sample_counter = 0;
                self.current_beat = 0;
            }

            if self.beat_sample_counter == 0 {
                let is_downbeat = self.current_beat == 0;
                if self.metronome_enabled {
                    self.metronome.trigger(is_downbeat);
                }
            }

            let sync_trigger = if master_playing {
                master_at_start
            } else {
                self.metronome_enabled
                    && self.beat_sample_counter == 0
                    && self.current_beat == 0
            };
            if sync_trigger {
                for t in &mut self.tracks {
                    if t.state == TrackState::WaitingToRec {
                        t.start_recording();
                    }
                }
            }

            self.beat_sample_counter += 1;
            if self.beat_sample_counter >= spb {
                self.beat_sample_counter = 0;
                self.current_beat = (self.current_beat + 1) % self.beats_per_bar;
            }

            // Sum tracks into Track-FX bus vs dry bus (RC-505mkII shared Track FX routing)
            let mut fx_sum_l = 0.0_f32;
            let mut fx_sum_r = 0.0_f32;
            let mut dry_sum_l = 0.0_f32;
            let mut dry_sum_r = 0.0_f32;
            for t in &mut self.tracks {
                let (tl, tr) = t.process_frame(fx_l, fx_r);
                if t.fx_send {
                    fx_sum_l += tl;
                    fx_sum_r += tr;
                } else {
                    dry_sum_l += tl;
                    dry_sum_r += tr;
                }
            }
            let (tfx_l, tfx_r) =
                self.track_fx_dsp
                    .process(fx_sum_l, fx_sum_r, self.bpm, &self.track_fx_rack);
            let mut sum_l = dry_sum_l + tfx_l;
            let mut sum_r = dry_sum_r + tfx_r;

            // Optional input monitoring
            if self.monitor_enabled {
                sum_l += fx_l;
                sum_r += fx_r;
            }

            // Metronome click
            if self.metronome_enabled {
                let click = self.metronome.next_sample() * self.metronome_volume;
                sum_l += click;
                sum_r += click;
            }

            // Master volume & protective limiter
            sum_l *= self.master_volume;
            sum_r *= self.master_volume;
            let (lim_l, lim_r) = self.limiter.process(sum_l, sum_r);

            self.master_peak_l = (self.master_peak_l * 0.9992).max(lim_l.abs());
            self.master_peak_r = (self.master_peak_r * 0.9992).max(lim_r.abs());

            out_buf[f * 2] = lim_l;
            out_buf[f * 2 + 1] = lim_r;
        }
    }

    pub fn telemetry(&self) -> EngineTelemetry {
        let tracks = self
            .tracks
            .iter()
            .map(|t| TrackTelemetry {
                state: t.state,
                playhead_norm: t.normalized_playhead(),
                loop_seconds: t.loop_len() as f32 / self.sample_rate,
                undo_depth: t.undo_depth(),
                redo_depth: t.redo_depth(),
                peak_l: t.peak_l,
                peak_r: t.peak_r,
                reverse: t.reverse,
                one_shot: t.one_shot,
                loop_sync: t.loop_sync,
                fx_send: t.fx_send,
            })
            .collect();
        let spb = self.samples_per_beat().max(1) as f32;
        EngineTelemetry {
            tracks,
            bpm: self.bpm,
            current_beat: self.current_beat,
            beat_progress: (self.beat_sample_counter as f32 / spb).clamp(0.0, 1.0),
            input_peak_l: self.input_peak_l,
            input_peak_r: self.input_peak_r,
            master_peak_l: self.master_peak_l,
            master_peak_r: self.master_peak_r,
            sample_rate: self.sample_rate,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_play_overdub_undo_redo() {
        let mut eng = LooperEngine::new(48000.0);
        eng.quantize = false;

        // Start recording track 0
        eng.handle_command(EngineCommand::TrackAction(0, TrackCmd::RecPlayDub));
        assert_eq!(eng.tracks[0].state, TrackState::Recording);

        // Feed 1000 frames of 0.5
        let in_buf = vec![0.5_f32; 2000];
        let mut out_buf = vec![0.0_f32; 2000];
        eng.process_block(&in_buf, &mut out_buf);

        // Finish recording -> Playing
        eng.handle_command(EngineCommand::TrackAction(0, TrackCmd::RecPlayDub));
        assert_eq!(eng.tracks[0].state, TrackState::Playing);
        assert_eq!(eng.tracks[0].loop_len(), 1000);

        // Start overdubbing
        eng.handle_command(EngineCommand::TrackAction(0, TrackCmd::RecPlayDub));
        assert_eq!(eng.tracks[0].state, TrackState::Overdubbing);
        assert_eq!(eng.tracks[0].undo_depth(), 1);

        let overdub_in = vec![0.25_f32; 2000];
        eng.process_block(&overdub_in, &mut out_buf);

        // Stop overdub -> Playing
        eng.handle_command(EngineCommand::TrackAction(0, TrackCmd::RecPlayDub));
        assert_eq!(eng.tracks[0].state, TrackState::Playing);

        // Undo & Redo
        eng.handle_command(EngineCommand::TrackAction(0, TrackCmd::Undo));
        assert_eq!(eng.tracks[0].undo_depth(), 0);
        assert_eq!(eng.tracks[0].redo_depth(), 1);

        eng.handle_command(EngineCommand::TrackAction(0, TrackCmd::Redo));
        assert_eq!(eng.tracks[0].undo_depth(), 1);
        assert_eq!(eng.tracks[0].redo_depth(), 0);
    }

    #[test]
    fn single_mode_stops_other_tracks() {
        let mut eng = LooperEngine::new(48000.0);
        eng.quantize = false;
        eng.play_mode = PlayMode::Single;

        let in_buf = vec![0.2_f32; 400];
        let mut out_buf = vec![0.0_f32; 400];

        // Record track 0
        eng.handle_command(EngineCommand::TrackAction(0, TrackCmd::RecPlayDub));
        eng.process_block(&in_buf, &mut out_buf);
        eng.handle_command(EngineCommand::TrackAction(0, TrackCmd::RecPlayDub));
        assert_eq!(eng.tracks[0].state, TrackState::Playing);

        // Record track 1 -> should stop track 0 in Single mode
        eng.handle_command(EngineCommand::TrackAction(1, TrackCmd::RecPlayDub));
        eng.process_block(&in_buf, &mut out_buf);
        eng.handle_command(EngineCommand::TrackAction(1, TrackCmd::RecPlayDub));
        assert_eq!(eng.tracks[1].state, TrackState::Playing);
        assert_eq!(eng.tracks[0].state, TrackState::Stopped);
    }

    #[test]
    fn one_shot_stops_after_one_pass() {
        let mut eng = LooperEngine::new(48000.0);
        eng.quantize = false;
        eng.handle_command(EngineCommand::SetTrackOneShot(0, true));

        let in_buf = vec![0.3_f32; 200];
        let mut out_buf = vec![0.0_f32; 200];

        eng.handle_command(EngineCommand::TrackAction(0, TrackCmd::RecPlayDub));
        eng.process_block(&in_buf, &mut out_buf);
        eng.handle_command(EngineCommand::TrackAction(0, TrackCmd::RecPlayDub));
        assert_eq!(eng.tracks[0].state, TrackState::Playing);

        // Process one full loop length (100 frames) -> should auto-stop
        eng.process_block(&in_buf, &mut out_buf);
        assert_eq!(eng.tracks[0].state, TrackState::Stopped);
    }

    #[test]
    fn oneshot_mpc_polyphonic_and_simultaneous() {
        let mut eng = LooperEngine::new(48000.0);
        eng.quantize = true; // Even with quantize on, 1-SHOT should fire immediately
        eng.play_mode = PlayMode::Single; // Even in Single mode, 1-SHOT pads play together
        eng.handle_command(EngineCommand::SetTrackOneShot(0, true));
        eng.handle_command(EngineCommand::SetTrackOneShot(1, true));

        let in_buf = vec![0.3_f32; 400]; // 200 frames
        let silence = vec![0.0_f32; 200]; // 100 frames
        let mut out_buf = vec![0.0_f32; 400];

        // Record track 0 & track 1
        eng.handle_command(EngineCommand::TrackAction(0, TrackCmd::RecPlayDub));
        assert_eq!(eng.tracks[0].state, TrackState::Recording);
        eng.process_block(&in_buf, &mut out_buf);
        eng.handle_command(EngineCommand::TrackAction(0, TrackCmd::RecPlayDub));

        eng.handle_command(EngineCommand::TrackAction(1, TrackCmd::RecPlayDub));
        eng.process_block(&in_buf, &mut out_buf);
        eng.handle_command(EngineCommand::TrackAction(1, TrackCmd::RecPlayDub));

        // Let them finish playing to Stopped
        eng.process_block(&in_buf, &mut out_buf);
        assert_eq!(eng.tracks[0].state, TrackState::Stopped);
        assert_eq!(eng.tracks[1].state, TrackState::Stopped);

        // Trigger both simultaneously -> both stay Playing, and hitting 0 again retriggers instead of Overdub
        eng.handle_command(EngineCommand::TrackAction(0, TrackCmd::RecPlayDub));
        eng.handle_command(EngineCommand::TrackAction(1, TrackCmd::RecPlayDub));
        assert_eq!(eng.tracks[0].state, TrackState::Playing);
        assert_eq!(eng.tracks[1].state, TrackState::Playing);

        let mut mix_out = vec![0.0_f32; 200];
        eng.process_block(&silence, &mut mix_out);
        assert_eq!(eng.tracks[0].playhead, 100);
        // Hit track 0 again mid-sample -> cuts old audio and restarts at 0 (does NOT enter Overdubbing)
        eng.handle_command(EngineCommand::TrackAction(0, TrackCmd::RecPlayDub));
        assert_eq!(eng.tracks[0].state, TrackState::Playing);
        assert_eq!(eng.tracks[0].playhead, 0);
    }

    #[test]
    fn dedicated_oneshot_button_triggers_and_restarts_without_changing_mode() {
        let mut eng = LooperEngine::new(48000.0);
        eng.quantize = false;

        let in_buf = vec![0.3_f32; 400]; // 200 frames
        let silence = vec![0.0_f32; 200]; // 100 frames
        let mut out_buf = vec![0.0_f32; 400];

        // Record normal loop track 0 (one_shot is false)
        eng.handle_command(EngineCommand::TrackAction(0, TrackCmd::RecPlayDub));
        eng.process_block(&in_buf, &mut out_buf);
        eng.handle_command(EngineCommand::TrackAction(0, TrackCmd::RecPlayDub));
        eng.handle_command(EngineCommand::TrackAction(0, TrackCmd::Stop));
        assert_eq!(eng.tracks[0].state, TrackState::Stopped);
        assert!(!eng.tracks[0].one_shot);

        // Trigger dedicated one-shot
        eng.handle_command(EngineCommand::TrackAction(0, TrackCmd::TriggerOneShot));
        assert_eq!(eng.tracks[0].state, TrackState::Playing);
        assert_eq!(eng.tracks[0].playhead, 0);

        let mut mix = vec![0.0_f32; 200];
        eng.process_block(&silence, &mut mix);
        assert_eq!(eng.tracks[0].playhead, 100);

        // Hit again mid-play -> restarts at 0
        eng.handle_command(EngineCommand::TrackAction(0, TrackCmd::TriggerOneShot));
        assert_eq!(eng.tracks[0].playhead, 0);

        // Finish full 200 frames -> stops automatically, and one_shot toggle stays false
        eng.process_block(&in_buf, &mut out_buf);
        assert_eq!(eng.tracks[0].state, TrackState::Stopped);
        assert!(!eng.tracks[0].one_shot);
    }

    #[test]
    fn second_track_syncs_to_first_track_not_metronome_when_metro_off() {
        // Use 8000 Hz so a 5-second loop = 40000 frames (fits easily in buffer),
        // whose BPM gets doubled (48 -> 96 BPM = 20000 frames/bar != 40000).
        let mut eng = LooperEngine::new(8000.0);
        eng.quantize = true;
        eng.metronome_enabled = false;

        let in_buf = vec![0.25_f32; 40000 * 2]; // 5.0s stereo
        let mut out_buf = vec![0.0_f32; 40000 * 2];

        // Record Track 0 (5.0s = 40000 frames)
        eng.handle_command(EngineCommand::TrackAction(0, TrackCmd::RecPlayDub));
        eng.process_block(&in_buf, &mut out_buf);
        eng.handle_command(EngineCommand::TrackAction(0, TrackCmd::RecPlayDub));
        assert_eq!(eng.tracks[0].loop_len(), 40000);
        assert_eq!(eng.tracks[0].state, TrackState::Playing);

        // Advance 10000 frames (1.25s)
        let quarter_in = vec![0.1_f32; 10000 * 2];
        let mut quarter_out = vec![0.0_f32; 10000 * 2];
        eng.process_block(&quarter_in, &mut quarter_out);
        assert_eq!(eng.tracks[0].playhead, 10000);

        // Arm Track 1 -> should wait for Track 0's loop boundary (40000), NOT 96 BPM bar (20000)!
        eng.handle_command(EngineCommand::TrackAction(1, TrackCmd::RecPlayDub));
        assert_eq!(eng.tracks[1].state, TrackState::WaitingToRec);

        // Advance past frame 20000 (the doubled metronome downbeat) -> Track 1 MUST still be waiting!
        eng.process_block(&quarter_in, &mut quarter_out);
        assert_eq!(eng.tracks[0].playhead, 20000);
        assert_eq!(eng.tracks[1].state, TrackState::WaitingToRec);

        // Advance remaining 20000 frames to reach Track 0's loop wrap, plus 100 frames
        let half_in = vec![0.1_f32; 20000 * 2];
        let mut half_out = vec![0.0_f32; 20000 * 2];
        eng.process_block(&half_in, &mut half_out);
        assert_eq!(eng.tracks[0].playhead, 0);
        assert_eq!(eng.tracks[1].state, TrackState::WaitingToRec);

        let step_in = vec![0.2_f32; 100 * 2];
        let mut step_out = vec![0.0_f32; 100 * 2];
        eng.process_block(&step_in, &mut step_out);
        // Track 1 started recording on exact frame 0 of Track 0's new loop!
        assert_eq!(eng.tracks[1].state, TrackState::Recording);
        assert_eq!(eng.tracks[1].loop_len(), 100);
        assert_eq!(eng.tracks[0].playhead, 100);
    }
}
