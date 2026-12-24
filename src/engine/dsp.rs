use std::f32::consts::PI;

/// Parameters for the input or per-track FX chain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FxSettings {
    pub gate_thresh: f32,    // 0.0 .. 0.15
    pub comp_amount: f32,    // 0.0 .. 1.0
    pub drive: f32,          // 0.0 .. 1.0
    pub guitar_mix: f32,     // 0.0 .. 1.0 (electric guitar amp + cab sim)
    pub sub_mix: f32,        // 0.0 .. 1.0
    pub chorus_mix: f32,     // 0.0 .. 1.0
    pub filter_cutoff: f32,  // -1.0 (LPF) .. 0.0 (bypass) .. +1.0 (HPF)
    pub delay_mix: f32,      // 0.0 .. 1.0
    pub delay_time_ms: f32,  // 40.0 .. 1000.0
    pub delay_feedback: f32, // 0.0 .. 0.85
    pub reverb_mix: f32,     // 0.0 .. 1.0
    pub reverb_size: f32,    // 0.1 .. 0.95
}

impl Default for FxSettings {
    fn default() -> Self {
        Self {
            gate_thresh: 0.0,
            comp_amount: 0.0,
            drive: 0.0,
            guitar_mix: 0.0,
            sub_mix: 0.0,
            chorus_mix: 0.0,
            filter_cutoff: 0.0,
            delay_mix: 0.0,
            delay_time_ms: 375.0,
            delay_feedback: 0.4,
            reverb_mix: 0.0,
            reverb_size: 0.65,
        }
    }
}

const MAX_CHORUS_SAMPLES: usize = 2048;
const SUB_BUF_LEN: usize = 16384; // power of two; handles up to 192 kHz
const SUB_BUF_MASK: usize = SUB_BUF_LEN - 1;
const SUB_MAX_CANDIDATES: usize = 512;

/// Pitch-synchronous (SOLA) -1 octave sub shifter tuned for voice and beatboxing.
/// Zero-allocation on the audio thread; tracks fundamental period via a band-limited
/// guide signal so it stays locked even on laptop mics with a weak fundamental.
pub(crate) struct SubOctaveShifter {
    sample_rate: f32,
    buf: Vec<f32>,
    guide_buf: Vec<f32>,
    write_idx: usize,
    // DC blocker + guide LPF + subtle output warmth LPF
    dc_prev_in: f32,
    dc_prev_out: f32,
    guide_lp: f32,
    out_lp: f32,
    // Silence detection to reset latency cleanly between phrases/hits
    env: f32,
    silence_frames: usize,
    // Active read head delay (in samples behind newest written sample)
    delay: f64,
    // Crossfade splice state
    fade_active: bool,
    fade_new_delay: f64,
    fade_pos: usize,
    fade_len: usize,
    fade_coherent: bool,
}

impl SubOctaveShifter {
    pub(crate) fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sample_rate.max(8000.0),
            buf: vec![0.0; SUB_BUF_LEN],
            guide_buf: vec![0.0; SUB_BUF_LEN],
            write_idx: 0,
            dc_prev_in: 0.0,
            dc_prev_out: 0.0,
            guide_lp: 0.0,
            out_lp: 0.0,
            env: 0.0,
            silence_frames: 0,
            delay: 4.0,
            fade_active: false,
            fade_new_delay: 4.0,
            fade_pos: 0,
            fade_len: 1,
            fade_coherent: true,
        }
    }

    pub(crate) fn set_sample_rate(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate.max(8000.0);
    }

    pub(crate) fn clear(&mut self) {
        self.buf.fill(0.0);
        self.guide_buf.fill(0.0);
        self.write_idx = 0;
        self.dc_prev_in = 0.0;
        self.dc_prev_out = 0.0;
        self.guide_lp = 0.0;
        self.out_lp = 0.0;
        self.env = 0.0;
        self.silence_frames = 0;
        self.delay = 4.0;
        self.fade_active = false;
        self.fade_new_delay = 4.0;
        self.fade_pos = 0;
        self.fade_len = 1;
        self.fade_coherent = true;
    }

    #[inline]
    fn read_cubic(&self, delay: f64) -> f32 {
        let pos = (self.write_idx as f64 - 1.0) - delay;
        let base = pos.floor();
        let t = (pos - base) as f32;
        let i0 = (base as isize) as usize & SUB_BUF_MASK;
        let im1 = i0.wrapping_sub(1) & SUB_BUF_MASK;
        let i1 = (i0 + 1) & SUB_BUF_MASK;
        let i2 = (i0 + 2) & SUB_BUF_MASK;

        let y0 = self.buf[im1];
        let y1 = self.buf[i0];
        let y2 = self.buf[i1];
        let y3 = self.buf[i2];

        // 4-point Catmull-Rom cubic Hermite interpolation
        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        ((c3 * t + c2) * t + c1) * t + c0
    }

    #[inline]
    fn norm_diff(&self, old_base: isize, lag: usize, corr_len: usize, step: usize) -> f32 {
        let mut err = 0.0_f32;
        let mut energy = 0.0_f32;
        let mut k = 0_usize;
        while k < corr_len {
            let idx_a = (old_base - k as isize) as usize & SUB_BUF_MASK;
            let idx_b = (old_base + lag as isize - k as isize) as usize & SUB_BUF_MASK;
            let a = self.guide_buf[idx_a];
            let b = self.guide_buf[idx_b];
            let d = a - b;
            err += d * d;
            energy += a * a + b * b;
            k += step;
        }
        if energy < 1e-8 {
            0.0
        } else {
            err / energy
        }
    }

    /// Returns `(refined_lag, min_diff)`.
    fn find_best_lag(
        &self,
        old_delay: f64,
        min_lag: usize,
        max_lag: usize,
        fade_read: usize,
        corr_len: usize,
    ) -> (f64, f32) {
        let old_base = (self.write_idx as isize - 1) - old_delay.round() as isize + fade_read as isize;
        let sr_scale = (self.sample_rate / 48000.0).max(0.5);
        let inner_coarse = (4.0 * sr_scale).round().clamp(2.0, 12.0) as usize;
        let inner_fine = (2.0 * sr_scale).round().clamp(1.0, 6.0) as usize;
        let base_step = ((max_lag - min_lag) / 360).max(2);
        let high_step = (base_step * 2).max(4);
        let low_split = (0.0042 * self.sample_rate).round() as usize; // ~240 Hz

        let mut cand_lags = [0_usize; SUB_MAX_CANDIDATES];
        let mut cand_diffs = [0.0_f32; SUB_MAX_CANDIDATES];
        let mut count = 0_usize;
        let mut global_min = f32::MAX;
        let mut global_min_idx = 0_usize;

        let mut lag = min_lag;
        while lag <= max_lag && count < SUB_MAX_CANDIDATES {
            let d = self.norm_diff(old_base, lag, corr_len, inner_coarse);
            cand_lags[count] = lag;
            cand_diffs[count] = d;
            if d < global_min {
                global_min = d;
                global_min_idx = count;
            }
            count += 1;
            let step = if lag < low_split { base_step } else { high_step };
            lag += step;
        }

        if count == 0 {
            return (min_lag as f64, 1.0);
        }

        // Prefer the shortest local minimum close to global_min (YIN-style) so we jump
        // by 1*T0 instead of 2*T0 when possible, keeping latency low and timbre tight.
        let thresh = global_min * 1.45 + 0.025;
        let mut chosen_idx = global_min_idx;
        for i in 0..count {
            if cand_diffs[i] <= thresh {
                let left_ok = i == 0 || cand_diffs[i] <= cand_diffs[i - 1];
                let right_ok = i + 1 == count || cand_diffs[i] <= cand_diffs[i + 1];
                if left_ok && right_ok {
                    chosen_idx = i;
                    break;
                }
            }
        }

        let center = cand_lags[chosen_idx];
        let search_rad = if center < low_split { base_step } else { high_step };
        let lo = center.saturating_sub(search_rad).max(min_lag);
        let hi = (center + search_rad).min(max_lag);

        let mut best_lag = center;
        let mut best_diff = f32::MAX;
        for l in lo..=hi {
            let d = self.norm_diff(old_base, l, corr_len, inner_fine);
            if d < best_diff {
                best_diff = d;
                best_lag = l;
            }
        }

        // Parabolic interpolation for sub-sample phase alignment
        let mut refined = best_lag as f64;
        if best_lag > min_lag && best_lag < max_lag {
            let y_m1 = self.norm_diff(old_base, best_lag - 1, corr_len, inner_fine);
            let y_p1 = self.norm_diff(old_base, best_lag + 1, corr_len, inner_fine);
            let denom = y_m1 - 2.0 * best_diff + y_p1;
            if denom > 1e-6 {
                let frac = (0.5 * (y_m1 - y_p1) / denom).clamp(-0.5, 0.5);
                refined += frac as f64;
            }
        }

        (refined.clamp(min_lag as f64, max_lag as f64), best_diff)
    }

    #[inline]
    pub(crate) fn process(&mut self, input: f32) -> f32 {
        let sr = self.sample_rate;
        let min_lag = (sr / 700.0).round().max(12.0) as usize;
        let max_lag = (sr / 65.0).round().min((SUB_BUF_LEN / 4) as f32) as usize;
        let max_fade = (0.006 * sr).round().clamp(32.0, (max_lag / 2).max(32) as f32) as usize;
        let min_fade = (0.0025 * sr).round().clamp(16.0, max_fade as f32) as usize;
        let max_fade_read = max_fade / 2 + 2;
        let corr_len = (0.014 * sr).round().clamp(64.0, (SUB_BUF_LEN / 4) as f32) as usize;
        let trigger_delay = (max_lag + max_fade_read + 6) as f64;

        // 1. DC blocker (~30 Hz HPF) removes mic offset & sub-audible rumble
        let dc_r = (1.0 - (2.0 * PI * 30.0 / sr)).clamp(0.9, 0.999);
        let x = input - self.dc_prev_in + dc_r * self.dc_prev_out;
        self.dc_prev_in = input;
        self.dc_prev_out = x;

        // 2. Band-limited guide signal (~1200 Hz LPF) for robust vocal period matching
        let guide_alpha = (2.0 * PI * 1200.0 / sr).clamp(0.01, 0.7);
        self.guide_lp += guide_alpha * (x - self.guide_lp);

        self.buf[self.write_idx] = x;
        self.guide_buf[self.write_idx] = self.guide_lp;
        self.write_idx = (self.write_idx + 1) & SUB_BUF_MASK;

        // 3. Track phrase silence so new attacks start near zero latency
        let abs_x = x.abs();
        let env_coeff = if abs_x > self.env { 0.05 } else { 0.001 };
        self.env += env_coeff * (abs_x - self.env);
        if self.env < 0.0003 {
            self.silence_frames = self.silence_frames.saturating_add(1);
            let reset_frames = (0.04 * sr) as usize;
            if self.silence_frames > reset_frames && !self.fade_active {
                self.delay = 4.0;
            }
        } else {
            self.silence_frames = 0;
        }

        // 4. Advance read head(s) at 0.5x speed (-1 octave)
        self.delay += 0.5;
        if self.fade_active {
            self.fade_new_delay += 0.5;
        } else if self.delay >= trigger_delay {
            let (best_lag, best_diff) =
                self.find_best_lag(self.delay, min_lag, max_lag, max_fade_read, corr_len);
            let fade_len = (best_lag.round() as usize).clamp(min_fade, max_fade);
            self.fade_active = true;
            self.fade_new_delay = (self.delay - best_lag).max(4.0);
            self.fade_pos = 0;
            self.fade_len = fade_len;
            self.fade_coherent = best_diff < 0.45;
        }

        // Defensive clamp against unexpected extreme rate changes
        let max_safe_delay = (SUB_BUF_LEN - 16) as f64;
        if self.delay > max_safe_delay {
            self.delay = max_safe_delay;
        }
        if self.fade_active && self.fade_new_delay > max_safe_delay {
            self.fade_new_delay = max_safe_delay;
        }

        // 5. Read with cubic interpolation and smooth phase-aligned crossfade
        let raw_out = if self.fade_active {
            let a = self.read_cubic(self.delay);
            let b = self.read_cubic(self.fade_new_delay);
            let t = ((self.fade_pos + 1) as f32 / (self.fade_len + 1) as f32).clamp(0.0, 1.0);
            let (w_out, w_in) = if self.fade_coherent {
                // Unity-sum raised-cosine avoids +3 dB pulsing on phase-aligned splices
                let wi = 0.5 - 0.5 * (PI * t).cos();
                (1.0 - wi, wi)
            } else {
                // Equal-power fade preserves loudness across unvoiced breath/transients
                let ang = t * PI * 0.5;
                (ang.cos(), ang.sin())
            };
            self.fade_pos += 1;
            if self.fade_pos >= self.fade_len {
                self.delay = self.fade_new_delay;
                self.fade_active = false;
            }
            a * w_out + b * w_in
        } else {
            self.read_cubic(self.delay)
        };

        // 6. Gentle 2.2 kHz warmth LPF removes slowed-down sibilance fizz without muddying voice
        let out_alpha = (2.0 * PI * 2200.0 / sr).clamp(0.02, 0.85);
        self.out_lp += out_alpha * (raw_out - self.out_lp);
        self.out_lp
    }
}

const MAX_DELAY_SAMPLES: usize = 48000; // 1.0s at 48kHz

// Comb and allpass tuning (in samples at 44.1/48kHz)
const COMB_LENS_L: [usize; 4] = [1116, 1277, 1422, 1617];
const COMB_LENS_R: [usize; 4] = [1139, 1300, 1445, 1640];
const ALLPASS_LENS: [usize; 2] = [556, 441];

/// Lightweight, zero-allocation stereo FX chain:
/// Gate -> Sub Octave (-12st) -> Compressor -> Drive -> Chorus -> Filter -> Delay -> Reverb.
pub struct StereoFxChain {
    sample_rate: f32,
    // Noise gate state
    gate_gain: f32,
    // Pitch-synchronous sub-octave shifter state
    sub: SubOctaveShifter,
    sub_active: bool,
    // Chorus state
    chorus_l: Vec<f32>,
    chorus_r: Vec<f32>,
    chorus_write: usize,
    chorus_phase: f32,
    // Compressor state
    comp_env: f32,
    // Electric guitar amp + cabinet simulator state
    gtr_hp_l: f32,
    gtr_hp_r: f32,
    gtr_hp_prev_l: f32,
    gtr_hp_prev_r: f32,
    gtr_cab1_l: f32,
    gtr_cab1_r: f32,
    gtr_cab2_l: f32,
    gtr_cab2_r: f32,
    // One-pole filter state
    lp_l: f32,
    lp_r: f32,
    hp_l: f32,
    hp_r: f32,
    hp_prev_in_l: f32,
    hp_prev_in_r: f32,
    // Stereo delay line
    delay_l: Vec<f32>,
    delay_r: Vec<f32>,
    delay_write: usize,
    // Schroeder reverb
    combs_l: [Vec<f32>; 4],
    combs_r: [Vec<f32>; 4],
    comb_idx_l: [usize; 4],
    comb_idx_r: [usize; 4],
    comb_damp_l: [f32; 4],
    comb_damp_r: [f32; 4],
    allpass_l: [Vec<f32>; 2],
    allpass_r: [Vec<f32>; 2],
    allpass_idx: [usize; 2],
}

impl StereoFxChain {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sample_rate.max(8000.0),
            gate_gain: 1.0,
            sub: SubOctaveShifter::new(sample_rate),
            sub_active: false,
            chorus_l: vec![0.0; MAX_CHORUS_SAMPLES],
            chorus_r: vec![0.0; MAX_CHORUS_SAMPLES],
            chorus_write: 0,
            chorus_phase: 0.0,
            comp_env: 0.0,
            gtr_hp_l: 0.0,
            gtr_hp_r: 0.0,
            gtr_hp_prev_l: 0.0,
            gtr_hp_prev_r: 0.0,
            gtr_cab1_l: 0.0,
            gtr_cab1_r: 0.0,
            gtr_cab2_l: 0.0,
            gtr_cab2_r: 0.0,
            lp_l: 0.0,
            lp_r: 0.0,
            hp_l: 0.0,
            hp_r: 0.0,
            hp_prev_in_l: 0.0,
            hp_prev_in_r: 0.0,
            delay_l: vec![0.0; MAX_DELAY_SAMPLES],
            delay_r: vec![0.0; MAX_DELAY_SAMPLES],
            delay_write: 0,
            combs_l: COMB_LENS_L.map(|len| vec![0.0; len]),
            combs_r: COMB_LENS_R.map(|len| vec![0.0; len]),
            comb_idx_l: [0; 4],
            comb_idx_r: [0; 4],
            comb_damp_l: [0.0; 4],
            comb_damp_r: [0.0; 4],
            allpass_l: ALLPASS_LENS.map(|len| vec![0.0; len]),
            allpass_r: ALLPASS_LENS.map(|len| vec![0.0; len]),
            allpass_idx: [0; 2],
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let sr = sample_rate.max(8000.0);
        self.sample_rate = sr;
        self.sub.set_sample_rate(sr);
    }

    pub fn clear(&mut self) {
        self.gate_gain = 1.0;
        self.sub.clear();
        self.sub_active = false;
        self.chorus_l.fill(0.0);
        self.chorus_r.fill(0.0);
        self.comp_env = 0.0;
        self.gtr_hp_l = 0.0;
        self.gtr_hp_r = 0.0;
        self.gtr_hp_prev_l = 0.0;
        self.gtr_hp_prev_r = 0.0;
        self.gtr_cab1_l = 0.0;
        self.gtr_cab1_r = 0.0;
        self.gtr_cab2_l = 0.0;
        self.gtr_cab2_r = 0.0;
        self.lp_l = 0.0;
        self.lp_r = 0.0;
        self.hp_l = 0.0;
        self.hp_r = 0.0;
        self.hp_prev_in_l = 0.0;
        self.hp_prev_in_r = 0.0;
        self.delay_l.fill(0.0);
        self.delay_r.fill(0.0);
        for c in &mut self.combs_l {
            c.fill(0.0);
        }
        for c in &mut self.combs_r {
            c.fill(0.0);
        }
        for a in &mut self.allpass_l {
            a.fill(0.0);
        }
        for a in &mut self.allpass_r {
            a.fill(0.0);
        }
        self.comb_damp_l = [0.0; 4];
        self.comb_damp_r = [0.0; 4];
    }

    #[inline]
    pub fn process(&mut self, in_l: f32, in_r: f32, fx: &FxSettings) -> (f32, f32) {
        let mut l = in_l;
        let mut r = in_r;

        // 0. Noise Gate
        if fx.gate_thresh > 0.001 {
            let peak = l.abs().max(r.abs());
            let target = if peak >= fx.gate_thresh { 1.0 } else { 0.0 };
            let coeff = if target > self.gate_gain { 0.08 } else { 0.004 };
            self.gate_gain += coeff * (target - self.gate_gain);
            l *= self.gate_gain;
            r *= self.gate_gain;
        } else {
            self.gate_gain = 1.0;
        }

        // 0.5. Sub Octave (-12 semitones, pitch-synchronous SOLA shifter)
        if fx.sub_mix > 0.005 {
            self.sub_active = true;
            let mono = (l + r) * 0.5;
            let sub = self.sub.process(mono);
            let mix = fx.sub_mix.clamp(0.0, 1.0);
            l = l * (1.0 - mix) + sub * mix * 1.15;
            r = r * (1.0 - mix) + sub * mix * 1.15;
        } else if self.sub_active {
            self.sub.clear();
            self.sub_active = false;
        }

        // 1. Compressor
        if fx.comp_amount > 0.01 {
            let peak = l.abs().max(r.abs());
            let coeff = if peak > self.comp_env { 0.05 } else { 0.001 };
            self.comp_env += coeff * (peak - self.comp_env);
            let thresh = 0.5 - fx.comp_amount * 0.38; // 0.5 down to 0.12
            let gain = if self.comp_env > thresh {
                let over = self.comp_env / thresh.max(0.01);
                let ratio = 1.0 + fx.comp_amount * 5.0;
                (over.powf(1.0 / ratio - 1.0)).clamp(0.15, 1.0)
            } else {
                1.0
            };
            let makeup = 1.0 + fx.comp_amount * 0.65;
            l *= gain * makeup;
            r *= gain * makeup;
        }

        // 1.5. Distortion / Drive
        if fx.drive > 0.01 {
            let amount = 1.0 + fx.drive * 8.0;
            let norm = 1.0 / amount.tanh();
            let wet_l = (l * amount).tanh() * norm;
            let wet_r = (r * amount).tanh() * norm;
            l = l * (1.0 - fx.drive) + wet_l * fx.drive;
            r = r * (1.0 - fx.drive) + wet_r * fx.drive;
        }

        // 1.6. Electric Guitar Amp + 12" Cab Sim (HPF -> asymmetric overdrive -> 2-pole cab LPF)
        if fx.guitar_mix > 0.005 {
            let mix = fx.guitar_mix.clamp(0.0, 1.0);
            let sr = self.sample_rate;

            // Tight input HPF (~130 Hz) to remove vocal rumble before clipping
            let hp_rc = 1.0 / (2.0 * PI * 130.0);
            let dt = 1.0 / sr;
            let hp_alpha = (hp_rc / (hp_rc + dt)).clamp(0.01, 0.998);
            let tight_l = hp_alpha * (self.gtr_hp_l + l - self.gtr_hp_prev_l);
            let tight_r = hp_alpha * (self.gtr_hp_r + r - self.gtr_hp_prev_r);
            self.gtr_hp_l = tight_l;
            self.gtr_hp_r = tight_r;
            self.gtr_hp_prev_l = l;
            self.gtr_hp_prev_r = r;

            // Asymmetric tube-like overdrive
            let gain = 4.0 + mix * 18.0;
            let bias = 0.12;
            let norm = 1.0 / (gain * 0.5).tanh().max(0.2);
            let drv_l = ((tight_l * gain + bias).tanh() - bias.tanh()) * norm * 0.85;
            let drv_r = ((tight_r * gain + bias).tanh() - bias.tanh()) * norm * 0.85;

            // 2-stage low-pass (~3.2 kHz) mimicking a 12" guitar speaker cabinet
            let cab_alpha = (2.0 * PI * 3200.0 / sr).clamp(0.02, 0.85);
            self.gtr_cab1_l += cab_alpha * (drv_l - self.gtr_cab1_l);
            self.gtr_cab1_r += cab_alpha * (drv_r - self.gtr_cab1_r);
            self.gtr_cab2_l += cab_alpha * (self.gtr_cab1_l - self.gtr_cab2_l);
            self.gtr_cab2_r += cab_alpha * (self.gtr_cab1_r - self.gtr_cab2_r);

            l = l * (1.0 - mix) + self.gtr_cab2_l * mix;
            r = r * (1.0 - mix) + self.gtr_cab2_r * mix;
        } else {
            self.gtr_hp_prev_l = l;
            self.gtr_hp_prev_r = r;
            self.gtr_cab1_l = 0.0;
            self.gtr_cab1_r = 0.0;
            self.gtr_cab2_l = 0.0;
            self.gtr_cab2_r = 0.0;
        }

        // 1.75. Stereo Chorus
        if fx.chorus_mix > 0.005 {
            self.chorus_l[self.chorus_write] = l;
            self.chorus_r[self.chorus_write] = r;
            let lfo_l = (self.chorus_phase * 2.0 * PI).sin() * 0.5 + 0.5;
            let lfo_r = ((self.chorus_phase + 0.25) * 2.0 * PI).sin() * 0.5 + 0.5;
            let d_l = ((0.006 + lfo_l * 0.010) * self.sample_rate)
                .clamp(1.0, (MAX_CHORUS_SAMPLES - 1) as f32) as usize;
            let d_r = ((0.006 + lfo_r * 0.010) * self.sample_rate)
                .clamp(1.0, (MAX_CHORUS_SAMPLES - 1) as f32) as usize;
            let r_l = (self.chorus_write + MAX_CHORUS_SAMPLES - d_l) % MAX_CHORUS_SAMPLES;
            let r_r = (self.chorus_write + MAX_CHORUS_SAMPLES - d_r) % MAX_CHORUS_SAMPLES;
            let mix = fx.chorus_mix.max(0.0) * 0.6;
            l = l * (1.0 - (mix * 0.3).min(0.6)) + self.chorus_l[r_l] * mix;
            r = r * (1.0 - (mix * 0.3).min(0.6)) + self.chorus_r[r_r] * mix;
            self.chorus_write = (self.chorus_write + 1) % MAX_CHORUS_SAMPLES;
            self.chorus_phase = (self.chorus_phase + 0.8 / self.sample_rate).fract();
        } else {
            self.chorus_l[self.chorus_write] = 0.0;
            self.chorus_r[self.chorus_write] = 0.0;
            self.chorus_write = (self.chorus_write + 1) % MAX_CHORUS_SAMPLES;
        }

        // 2. DJ-style Filter (-1.0 = LPF, 0.0 = Bypass, +1.0 = HPF)
        if fx.filter_cutoff < -0.02 {
            let norm = (1.0 + fx.filter_cutoff).clamp(0.02, 1.0);
            let freq = 180.0 * (18000.0 / 180.0_f32).powf(norm);
            let alpha = (2.0 * PI * freq / self.sample_rate).clamp(0.005, 0.99);
            self.lp_l += alpha * (l - self.lp_l);
            self.lp_r += alpha * (r - self.lp_r);
            l = self.lp_l;
            r = self.lp_r;
        } else if fx.filter_cutoff > 0.02 {
            let norm = fx.filter_cutoff.clamp(0.02, 1.0);
            let freq = 40.0 * (8000.0 / 40.0_f32).powf(norm);
            let rc = 1.0 / (2.0 * PI * freq);
            let dt = 1.0 / self.sample_rate;
            let alpha = (rc / (rc + dt)).clamp(0.01, 0.998);
            self.hp_l = alpha * (self.hp_l + l - self.hp_prev_in_l);
            self.hp_r = alpha * (self.hp_r + r - self.hp_prev_in_r);
            self.hp_prev_in_l = l;
            self.hp_prev_in_r = r;
            l = self.hp_l;
            r = self.hp_r;
        } else {
            self.lp_l = l;
            self.lp_r = r;
            self.hp_prev_in_l = l;
            self.hp_prev_in_r = r;
        }

        // 3. Stereo Ping-Pong-ish Feedback Delay
        if fx.delay_mix > 0.005 {
            let delay_samples = ((fx.delay_time_ms * 0.001) * self.sample_rate)
                .round()
                .clamp(1.0, (MAX_DELAY_SAMPLES - 1) as f32) as usize;
            let read_idx = (self.delay_write + MAX_DELAY_SAMPLES - delay_samples) % MAX_DELAY_SAMPLES;
            let dl = self.delay_l[read_idx];
            let dr = self.delay_r[read_idx];
            let fb = fx.delay_feedback.clamp(0.0, 0.85);
            self.delay_l[self.delay_write] = (l + dr * fb).clamp(-2.0, 2.0);
            self.delay_r[self.delay_write] = (r + dl * fb).clamp(-2.0, 2.0);
            self.delay_write = (self.delay_write + 1) % MAX_DELAY_SAMPLES;
            let mix = fx.delay_mix.clamp(0.0, 1.0);
            l = l * (1.0 - mix * 0.5) + dl * mix;
            r = r * (1.0 - mix * 0.5) + dr * mix;
        } else {
            self.delay_l[self.delay_write] = 0.0;
            self.delay_r[self.delay_write] = 0.0;
            self.delay_write = (self.delay_write + 1) % MAX_DELAY_SAMPLES;
        }

        // 4. Schroeder Stereo Reverb
        if fx.reverb_mix > 0.005 {
            let room = 0.7 + fx.reverb_size.clamp(0.0, 1.0) * 0.28;
            let damp = 0.35;
            let mut out_l = 0.0_f32;
            let mut out_r = 0.0_f32;
            let mono_in = (l + r) * 0.015;

            for i in 0..4 {
                let idx_l = self.comb_idx_l[i];
                let buf_l = &mut self.combs_l[i];
                let y_l = buf_l[idx_l];
                self.comb_damp_l[i] = y_l * (1.0 - damp) + self.comb_damp_l[i] * damp;
                buf_l[idx_l] = mono_in + self.comb_damp_l[i] * room;
                self.comb_idx_l[i] = (idx_l + 1) % buf_l.len();
                out_l += y_l;

                let idx_r = self.comb_idx_r[i];
                let buf_r = &mut self.combs_r[i];
                let y_r = buf_r[idx_r];
                self.comb_damp_r[i] = y_r * (1.0 - damp) + self.comb_damp_r[i] * damp;
                buf_r[idx_r] = mono_in + self.comb_damp_r[i] * room;
                self.comb_idx_r[i] = (idx_r + 1) % buf_r.len();
                out_r += y_r;
            }

            for i in 0..2 {
                let idx = self.allpass_idx[i];
                let buf_l = &mut self.allpass_l[i];
                let buf_out_l = buf_l[idx];
                buf_l[idx] = out_l + buf_out_l * 0.5;
                out_l = buf_out_l - out_l;

                let buf_r = &mut self.allpass_r[i];
                let buf_out_r = buf_r[idx];
                buf_r[idx] = out_r + buf_out_r * 0.5;
                out_r = buf_out_r - out_r;

                self.allpass_idx[i] = (idx + 1) % buf_l.len();
            }

            let mix = fx.reverb_mix.clamp(0.0, 1.0);
            l = l * (1.0 - mix * 0.45) + out_l * mix * 1.4;
            r = r * (1.0 - mix * 0.45) + out_r * mix * 1.4;
        }

        (l, r)
    }
}

/// Brickwall soft-knee master limiter to protect speakers/ears from feedback or stacked loops.
pub struct MasterLimiter {
    env: f32,
}

impl MasterLimiter {
    pub fn new() -> Self {
        Self { env: 1.0 }
    }

    #[inline]
    pub fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        let peak = l.abs().max(r.abs());
        let target_gain = if peak > 0.92 { 0.92 / peak } else { 1.0 };
        let coeff = if target_gain < self.env { 0.4 } else { 0.002 };
        self.env += coeff * (target_gain - self.env);
        (
            (l * self.env).tanh(),
            (r * self.env).tanh(),
        )
    }
}

/// Clean synthesized metronome click generator.
pub struct Metronome {
    sample_rate: f32,
    env: f32,
    phase: f32,
    freq: f32,
}

impl Metronome {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sample_rate.max(8000.0),
            env: 0.0,
            phase: 0.0,
            freq: 880.0,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate.max(8000.0);
    }

    pub fn trigger(&mut self, is_downbeat: bool) {
        self.env = if is_downbeat { 0.65 } else { 0.4 };
        self.freq = if is_downbeat { 1320.0 } else { 880.0 };
        self.phase = 0.0;
    }

    #[inline]
    pub fn next_sample(&mut self) -> f32 {
        if self.env < 0.0005 {
            self.env = 0.0;
            return 0.0;
        }
        let s = (self.phase * 2.0 * PI).sin() * self.env;
        self.phase = (self.phase + self.freq / self.sample_rate).fract();
        self.env *= 0.992;
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthesizes a realistic vocal-like harmonic tone (optionally simulating a
    /// laptop mic with a weak/missing fundamental).
    fn synth_voice(sr: f32, f0: f32, len: usize, weak_fundamental: bool) -> Vec<f32> {
        let mut out = Vec::with_capacity(len);
        let amps = if weak_fundamental {
            [0.06_f32, 0.55, 0.45, 0.30, 0.18]
        } else {
            [0.60_f32, 0.40, 0.25, 0.15, 0.08]
        };
        for n in 0..len {
            let t = n as f32 / sr;
            let mut s = 0.0_f32;
            for (h, &a) in amps.iter().enumerate() {
                let freq = f0 * (h + 1) as f32;
                if freq < sr * 0.45 {
                    s += a * (2.0 * PI * freq * t).sin();
                }
            }
            out.push(s * 0.35);
        }
        out
    }

    /// Computes DFT magnitude at a single frequency `freq`.
    fn dft_mag(sig: &[f32], sr: f32, freq: f32) -> f32 {
        let mut re = 0.0_f32;
        let mut im = 0.0_f32;
        let w = 2.0 * PI * freq / sr;
        for (n, &x) in sig.iter().enumerate() {
            let ang = w * n as f32;
            // Hann window to minimize spectral leakage
            let win = 0.5 * (1.0 - (2.0 * PI * n as f32 / sig.len() as f32).cos());
            re += x * win * ang.cos();
            im -= x * win * ang.sin();
        }
        (re * re + im * im).sqrt() * 4.0 / sig.len() as f32
    }

    /// Computes max/min RMS ratio across consecutive analysis windows (measures wobble).
    fn rms_ripple(sig: &[f32], window: usize) -> f32 {
        let mut min_rms = f32::MAX;
        let mut max_rms = 0.0_f32;
        for chunk in sig.chunks_exact(window) {
            let sum_sq: f32 = chunk.iter().map(|s| s * s).sum();
            let rms = (sum_sq / window as f32).sqrt();
            min_rms = min_rms.min(rms);
            max_rms = max_rms.max(rms);
        }
        max_rms / min_rms.max(1e-6)
    }

    #[test]
    fn sub_octave_tracks_voice_and_laptop_mic_missing_fundamental() {
        for &(sr, f0, weak_f0) in &[
            (48000.0, 80.0, false),
            (48000.0, 80.0, true),
            (48000.0, 130.0, false),
            (48000.0, 130.0, true),
            (48000.0, 240.0, false),
            (48000.0, 240.0, true),
            (48000.0, 440.0, false),
            (44100.0, 120.0, true),
            (44100.0, 220.0, false),
        ] {
            let mut sub = SubOctaveShifter::new(sr);
            let input = synth_voice(sr, f0, (sr * 0.75) as usize, weak_f0);
            let out: Vec<f32> = input.iter().map(|&x| sub.process(x)).collect();
            let steady = &out[(sr * 0.15) as usize..];

            assert!(steady.iter().all(|s| s.is_finite()), "NaN/Inf for f0={f0}");

            // Check true -1 octave target dominates nearby off-pitch frequencies & dry f0
            let target = f0 * 0.5;
            let mag_target = dft_mag(steady, sr, target);
            let mag_h2 = dft_mag(steady, sr, f0);
            let mag_off_low = dft_mag(steady, sr, target * 0.85);
            let mag_off_high = dft_mag(steady, sr, target * 1.15);
            // Measure 15..35 Hz AM modulation / splice discontinuity
            let max_step = steady
                .windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0_f32, f32::max);
            let win_len = ((sr / target) * 2.0).round() as usize;
            let ripple = rms_ripple(steady, win_len);

            eprintln!(
                "sr={sr:.0} f0={f0:.0} weak={weak_f0}: target({target:.0}Hz)={mag_target:.4} \
                 h2({f0:.0}Hz)={mag_h2:.4} off={:.4} ripple={ripple:.3} max_step={max_step:.4}",
                mag_off_low.max(mag_off_high)
            );

            // For weak fundamental, f0/2 is small relative to 2*f0->f0, so compare against off-pitch noise
            assert!(
                mag_target > mag_off_low * 10.0 && mag_target > mag_off_high * 10.0,
                "Expected clean -1 oct peak at {target}Hz for f0={f0} weak={weak_f0} sr={sr} \
                 (target={mag_target}, off_lo={mag_off_low}, off_hi={mag_off_high})"
            );
            if !weak_f0 {
                assert!(
                    mag_target > mag_h2 * 1.2,
                    "Expected f0/2 ({mag_target}) stronger than f0 ({mag_h2}) for normal voice f0={f0}"
                );
            } else {
                // Laptop mic missing fundamental: 2*f0 shifted down should produce a massive f0 peak
                assert!(
                    mag_h2 > mag_off_low * 20.0,
                    "Expected strong shifted 2nd harmonic at {f0}Hz for weak fundamental"
                );
            }
            assert!(
                ripple < 1.25,
                "Excessive wobble/ripple={ripple} for f0={f0} weak={weak_f0} sr={sr}"
            );
            assert!(
                max_step < 0.15,
                "Splice click detected: max_step={max_step} for f0={f0} weak={weak_f0}"
            );
        }
    }

    #[test]
    fn sub_octave_handles_pitch_glide_kick_and_silence() {
        let sr = 48000.0;
        let mut sub = SubOctaveShifter::new(sr);

        // 1. Pitch glide with vibrato (110 -> 200 Hz)
        let mut phase = 0.0_f32;
        for n in 0..24000 {
            let t = n as f32 / sr;
            let f = 110.0 + 90.0 * (n as f32 / 24000.0) + 4.0 * (2.0 * PI * 5.0 * t).sin();
            phase = (phase + f / sr).fract();
            let x = 0.25 * ((2.0 * PI * phase).sin() + 0.5 * (4.0 * PI * phase).sin());
            let y = sub.process(x);
            assert!(y.is_finite() && y.abs() < 1.5);
        }

        // 2. Silence drains cleanly and resets delay back near zero
        let mut last = 0.0_f32;
        for _ in 0..12000 {
            last = sub.process(0.0);
        }
        assert!(last.abs() < 1e-3, "Expected silence decay, got {last}");
        assert!(sub.delay <= 5.0, "Expected delay reset in silence, got {}", sub.delay);

        // 3. Beatbox kick transient hits immediately with no click/explosion
        let mut kick_energy = 0.0_f32;
        let mut kp = 0.0_f32;
        for n in 0..4800 {
            let t = n as f32 / sr;
            let f = 55.0 + 130.0 * (-t * 35.0).exp();
            let env = (-t * 12.0).exp();
            kp = (kp + f / sr).fract();
            let x = (2.0 * PI * kp).sin() * env * 0.6;
            let y = sub.process(x);
            assert!(y.is_finite() && y.abs() < 1.5);
            if n < 1200 {
                kick_energy += y * y;
            }
        }
        assert!(kick_energy > 5.0, "Kick sub output too weak: {kick_energy}");
    }

    #[test]
    fn sub_octave_handles_breathy_and_quiet_voice() {
        let sr = 48000.0;
        let f0 = 135.0;
        let mut sub = SubOctaveShifter::new(sr);
        let base = synth_voice(sr, f0, (sr * 0.75) as usize, false);

        // Add deterministic pseudo-noise breath (~-18 dB relative to voice) + quiet gain
        let mut rng = 0x1234_5678_u32;
        let noisy_quiet: Vec<f32> = base
            .iter()
            .map(|&s| {
                rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
                let noise = ((rng >> 8) as f32 / (1_u32 << 24) as f32) * 2.0 - 1.0;
                (s + noise * 0.03) * 0.1
            })
            .collect();

        let out: Vec<f32> = noisy_quiet.iter().map(|&x| sub.process(x)).collect();
        let steady = &out[(sr * 0.15) as usize..];
        let target = f0 * 0.5;
        let mag_target = dft_mag(steady, sr, target);
        let mag_off = dft_mag(steady, sr, target * 0.82).max(dft_mag(steady, sr, target * 1.18));
        assert!(
            mag_target > mag_off * 10.0,
            "Breathy/quiet sub lost lock: target={mag_target}, off={mag_off}"
        );
        let win_len = ((sr / target) * 2.0).round() as usize;
        let ripple = rms_ripple(steady, win_len);
        assert!(ripple < 1.3, "Breathy/quiet sub wobbled: ripple={ripple}");
    }

    #[test]
    fn fx_chain_sub_bypass_is_bit_exact() {
        let mut chain = StereoFxChain::new(48000.0);
        let fx = FxSettings::default();
        let (l, r) = chain.process(0.321, -0.654, &fx);
        assert_eq!(l, 0.321);
        assert_eq!(r, -0.654);
    }
}
