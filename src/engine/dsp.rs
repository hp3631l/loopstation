use std::f32::consts::PI;

/// Parameters for the input or per-track FX chain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FxSettings {
    pub comp_amount: f32,    // 0.0 .. 1.0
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
            comp_amount: 0.0,
            filter_cutoff: 0.0,
            delay_mix: 0.0,
            delay_time_ms: 375.0,
            delay_feedback: 0.4,
            reverb_mix: 0.0,
            reverb_size: 0.65,
        }
    }
}

const MAX_DELAY_SAMPLES: usize = 48000; // 1.0s at 48kHz

// Comb and allpass tuning (in samples at 44.1/48kHz)
const COMB_LENS_L: [usize; 4] = [1116, 1277, 1422, 1617];
const COMB_LENS_R: [usize; 4] = [1139, 1300, 1445, 1640];
const ALLPASS_LENS: [usize; 2] = [556, 441];

/// Lightweight, zero-allocation stereo FX chain: Compressor -> Filter -> Delay -> Reverb.
pub struct StereoFxChain {
    sample_rate: f32,
    // Compressor state
    comp_env: f32,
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
            comp_env: 0.0,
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
        self.sample_rate = sample_rate.max(8000.0);
    }

    pub fn clear(&mut self) {
        self.comp_env = 0.0;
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
