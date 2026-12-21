use crate::engine::dsp::{FxSettings, StereoFxChain};

pub const MAX_LOOP_SECONDS: usize = 30;
pub const MAX_SAMPLE_RATE: usize = 48000;
pub const MAX_LOOP_FRAMES: usize = MAX_LOOP_SECONDS * MAX_SAMPLE_RATE;
const NUM_HISTORY_SLOTS: usize = 5; // 1 base + up to 4 undo/redo steps

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackState {
    Empty,
    WaitingToRec,
    Recording,
    Playing,
    Overdubbing,
    WaitingToStop,
    Stopped,
}

pub struct LoopTrack {
    pub state: TrackState,
    pub volume: f32,
    pub pan: f32, // -1.0 .. 1.0
    pub reverse: bool,
    pub one_shot: bool,
    pub oneshot_pass: bool,
    pub loop_sync: bool,
    pub fx_settings: FxSettings,
    pub fx_chain: StereoFxChain,

    // Pre-allocated stereo audio history slots (interleaved L, R)
    slots: Vec<Vec<f32>>,
    slot_lengths: [usize; NUM_HISTORY_SLOTS],
    history_start: usize,
    history_curr: usize,
    history_end: usize,

    pub playhead: usize,
    pub overdub_latency_frames: usize,
    pub peak_l: f32,
    pub peak_r: f32,
}

impl LoopTrack {
    pub fn new(sample_rate: f32) -> Self {
        let mut slots = Vec::with_capacity(NUM_HISTORY_SLOTS);
        for _ in 0..NUM_HISTORY_SLOTS {
            slots.push(vec![0.0_f32; MAX_LOOP_FRAMES * 2]);
        }
        Self {
            state: TrackState::Empty,
            volume: 0.85,
            pan: 0.0,
            reverse: false,
            one_shot: false,
            oneshot_pass: false,
            loop_sync: true,
            fx_settings: FxSettings::default(),
            fx_chain: StereoFxChain::new(sample_rate),
            slots,
            slot_lengths: [0; NUM_HISTORY_SLOTS],
            history_start: 0,
            history_curr: 0,
            history_end: 0,
            playhead: 0,
            overdub_latency_frames: 0,
            peak_l: 0.0,
            peak_r: 0.0,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.fx_chain.set_sample_rate(sample_rate);
    }

    #[inline]
    pub fn loop_len(&self) -> usize {
        self.slot_lengths[self.history_curr % NUM_HISTORY_SLOTS]
    }

    /// Returns the currently active interleaved stereo (L, R) samples for this track.
    pub fn active_samples(&self) -> &[f32] {
        let idx = self.history_curr % NUM_HISTORY_SLOTS;
        let len = self.slot_lengths[idx];
        &self.slots[idx][..len * 2]
    }

    pub fn undo_depth(&self) -> usize {
        self.history_curr.saturating_sub(self.history_start)
    }

    pub fn redo_depth(&self) -> usize {
        self.history_end.saturating_sub(self.history_curr)
    }

    pub fn normalized_playhead(&self) -> f32 {
        let len = self.loop_len();
        if len == 0 {
            0.0
        } else {
            (self.playhead as f32 / len as f32).clamp(0.0, 1.0)
        }
    }

    pub fn clear(&mut self) {
        self.state = TrackState::Empty;
        self.slot_lengths = [0; NUM_HISTORY_SLOTS];
        self.history_start = 0;
        self.history_curr = 0;
        self.history_end = 0;
        self.playhead = 0;
        self.oneshot_pass = false;
        self.peak_l = 0.0;
        self.peak_r = 0.0;
        self.fx_chain.clear();
    }

    pub fn stop_playback(&mut self) {
        self.state = TrackState::Stopped;
        self.playhead = 0;
        self.oneshot_pass = false;
    }

    /// Cuts off any current playback and restarts the sample as a one-shot from the beginning.
    pub fn trigger_oneshot(&mut self) {
        if self.loop_len() == 0 {
            return;
        }
        self.playhead = 0;
        self.oneshot_pass = true;
        self.state = TrackState::Playing;
    }

    pub fn start_recording(&mut self) {
        self.history_start = 0;
        self.history_curr = 0;
        self.history_end = 0;
        self.slot_lengths[0] = 0;
        self.playhead = 0;
        self.oneshot_pass = false;
        self.state = TrackState::Recording;
    }

    /// Finalizes initial recording, applying a tiny edge fade to prevent loop-seam clicks.
    pub fn finish_recording(&mut self, target_len: Option<usize>) {
        let recorded = self.slot_lengths[0];
        if recorded == 0 {
            self.clear();
            return;
        }
        let final_len = match target_len {
            Some(t) if t > 0 && t <= MAX_LOOP_FRAMES => {
                if t > recorded {
                    // Zero-pad remainder if quantized to a slightly longer boundary
                    let buf = &mut self.slots[0];
                    buf[recorded * 2..t * 2].fill(0.0);
                }
                t
            }
            _ => recorded,
        };
        self.slot_lengths[0] = final_len;

        // 64-sample fade-in/out at loop boundaries for click-free looping
        let fade = 64.min(final_len / 4);
        if fade > 1 {
            let buf = &mut self.slots[0];
            for i in 0..fade {
                let g = i as f32 / fade as f32;
                buf[i * 2] *= g;
                buf[i * 2 + 1] *= g;
                let end_i = final_len - 1 - i;
                buf[end_i * 2] *= g;
                buf[end_i * 2 + 1] *= g;
            }
        }

        self.playhead = 0;
        self.state = TrackState::Playing;
    }

    pub fn begin_overdub(&mut self) {
        let len = self.loop_len();
        if len == 0 {
            self.start_recording();
            return;
        }
        let next = self.history_curr + 1;
        if next - self.history_start >= NUM_HISTORY_SLOTS {
            self.history_start = next - NUM_HISTORY_SLOTS + 1;
        }
        let src_idx = self.history_curr % NUM_HISTORY_SLOTS;
        let dst_idx = next % NUM_HISTORY_SLOTS;
        let (src, dst) = if src_idx < dst_idx {
            let (left, right) = self.slots.split_at_mut(dst_idx);
            (&left[src_idx], &mut right[0])
        } else {
            let (left, right) = self.slots.split_at_mut(src_idx);
            (&right[0], &mut left[dst_idx])
        };
        dst[..len * 2].copy_from_slice(&src[..len * 2]);
        self.slot_lengths[dst_idx] = len;
        self.history_curr = next;
        self.history_end = next;
        self.state = TrackState::Overdubbing;
    }

    pub fn undo(&mut self) {
        if self.history_curr > self.history_start {
            self.history_curr -= 1;
            let len = self.loop_len();
            if len > 0 {
                self.playhead %= len;
            } else {
                self.playhead = 0;
            }
        }
    }

    pub fn redo(&mut self) {
        if self.history_curr < self.history_end {
            self.history_curr += 1;
            let len = self.loop_len();
            if len > 0 {
                self.playhead %= len;
            }
        }
    }

    /// Processes a single stereo frame for this track, returning (out_l, out_r).
    #[inline]
    pub fn process_frame(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        // Decay UI peak meters smoothly
        self.peak_l *= 0.9992;
        self.peak_r *= 0.9992;

        match self.state {
            TrackState::Empty | TrackState::WaitingToRec | TrackState::Stopped => (0.0, 0.0),
            TrackState::Recording => {
                let pos = self.slot_lengths[0];
                if pos < MAX_LOOP_FRAMES {
                    self.slots[0][pos * 2] = in_l;
                    self.slots[0][pos * 2 + 1] = in_r;
                    self.slot_lengths[0] = pos + 1;
                    self.playhead = pos + 1;
                    self.peak_l = self.peak_l.max(in_l.abs());
                    self.peak_r = self.peak_r.max(in_r.abs());
                } else {
                    // Auto-finish if max loop length reached
                    self.finish_recording(None);
                }
                (0.0, 0.0)
            }
            TrackState::Playing | TrackState::Overdubbing | TrackState::WaitingToStop => {
                let slot_idx = self.history_curr % NUM_HISTORY_SLOTS;
                let len = self.slot_lengths[slot_idx];
                if len == 0 {
                    self.state = TrackState::Empty;
                    return (0.0, 0.0);
                }

                let read_pos = if self.reverse {
                    len - 1 - (self.playhead % len)
                } else {
                    self.playhead % len
                };

                let mut l = self.slots[slot_idx][read_pos * 2];
                let mut r = self.slots[slot_idx][read_pos * 2 + 1];

                if self.state == TrackState::Overdubbing {
                    let offset = self.overdub_latency_frames % len;
                    let write_pos = if offset == 0 {
                        read_pos
                    } else {
                        let p = (self.playhead + len - offset) % len;
                        if self.reverse {
                            len - 1 - p
                        } else {
                            p
                        }
                    };
                    self.slots[slot_idx][write_pos * 2] =
                        (self.slots[slot_idx][write_pos * 2] + in_l).clamp(-1.5, 1.5);
                    self.slots[slot_idx][write_pos * 2 + 1] =
                        (self.slots[slot_idx][write_pos * 2 + 1] + in_r).clamp(-1.5, 1.5);
                    if offset == 0 {
                        l = self.slots[slot_idx][read_pos * 2];
                        r = self.slots[slot_idx][read_pos * 2 + 1];
                    }
                }

                self.playhead += 1;
                if self.playhead >= len {
                    self.playhead = 0;
                    if self.one_shot || self.oneshot_pass || self.state == TrackState::WaitingToStop {
                        self.state = TrackState::Stopped;
                        self.oneshot_pass = false;
                    }
                }

                // Per-track FX
                (l, r) = self.fx_chain.process(l, r, &self.fx_settings);

                // Volume & Pan (constant-power-ish linear balance)
                let pan = self.pan.clamp(-1.0, 1.0);
                let gain_l = self.volume * (1.0 - pan.max(0.0));
                let gain_r = self.volume * (1.0 + pan.min(0.0));
                l *= gain_l;
                r *= gain_r;

                self.peak_l = self.peak_l.max(l.abs());
                self.peak_r = self.peak_r.max(r.abs());

                (l, r)
            }
        }
    }
}
