use std::f32::consts::{PI, TAU};

use crate::engine::dsp::SubOctaveShifter;

pub const FX_SLOTS_PER_BANK: usize = 4;
pub const FX_BANKS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FxTarget {
    Input,
    Track,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FxTriggerMode {
    Toggle,
    Momentary,
}

impl FxTriggerMode {
    pub fn short_label(self) -> &'static str {
        match self {
            FxTriggerMode::Toggle => "TGL",
            FxTriggerMode::Momentary => "MOM",
        }
    }

    pub fn from_code(s: &str) -> Self {
        if s.eq_ignore_ascii_case("MOM") || s.eq_ignore_ascii_case("momentary") {
            FxTriggerMode::Momentary
        } else {
            FxTriggerMode::Toggle
        }
    }
}

/// Complete Boss RC-505mkII effect catalog (53 Track FX / 49 Input FX)
/// plus custom bonus `Gate` and `GuitarAmp` (amp + 12" cab sim).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FxType {
    Bypass,
    // Filter & Modulation (12)
    Lpf,
    Hpf,
    Bpf,
    Phaser,
    Flanger,
    Chorus,
    Vibrato,
    Synth,
    LoFi,
    RingMod,
    Isolator,
    StereoEnhance,
    // Pitch & Vocal (13)
    Octave,
    GuitarToBass,
    Transpose,
    PitchBend,
    SlowGear,
    Robot,
    Electric,
    HarmonyManual,
    HarmonyAuto,
    Vocoder,
    OscillatorVocoder,
    OscillatorBot,
    AutoRiff,
    // Dynamics, Tone & Amp (8)
    Gate,
    Comp,
    Distortion,
    GuitarAmp,
    Eq,
    PreAmp,
    Sustainer,
    Radio,
    // Spatial & Time-Based (9)
    Delay,
    PanningDelay,
    TapeEcho,
    GranularDelay,
    ReverseDelay,
    ModulatingDelay,
    Reverb,
    GateReverb,
    ReverseReverb,
    // Rhythmic, Glitch & Track-Only (13)
    AutoPan,
    ManualPan,
    Tremolo,
    Slicer,
    StepSlicer,
    Roll,
    BeatRepeat,
    BeatShift,
    VinylFlick,
    // Track FX only (4)
    BeatScatter,
    Warp,
    Twist,
    Freeze,
}

impl FxType {
    pub const ALL: &'static [FxType] = &[
        FxType::Bypass,
        // Filter & Modulation
        FxType::Lpf,
        FxType::Hpf,
        FxType::Bpf,
        FxType::Phaser,
        FxType::Flanger,
        FxType::Chorus,
        FxType::Vibrato,
        FxType::Synth,
        FxType::LoFi,
        FxType::RingMod,
        FxType::Isolator,
        FxType::StereoEnhance,
        // Pitch & Vocal
        FxType::Octave,
        FxType::GuitarToBass,
        FxType::Transpose,
        FxType::PitchBend,
        FxType::SlowGear,
        FxType::Robot,
        FxType::Electric,
        FxType::HarmonyManual,
        FxType::HarmonyAuto,
        FxType::Vocoder,
        FxType::OscillatorVocoder,
        FxType::OscillatorBot,
        FxType::AutoRiff,
        // Dynamics, Tone & Amp
        FxType::Gate,
        FxType::Comp,
        FxType::Distortion,
        FxType::GuitarAmp,
        FxType::Eq,
        FxType::PreAmp,
        FxType::Sustainer,
        FxType::Radio,
        // Spatial & Time-Based
        FxType::Delay,
        FxType::PanningDelay,
        FxType::TapeEcho,
        FxType::GranularDelay,
        FxType::ReverseDelay,
        FxType::ModulatingDelay,
        FxType::Reverb,
        FxType::GateReverb,
        FxType::ReverseReverb,
        // Rhythmic & Glitch
        FxType::AutoPan,
        FxType::ManualPan,
        FxType::Tremolo,
        FxType::Slicer,
        FxType::StepSlicer,
        FxType::Roll,
        FxType::BeatRepeat,
        FxType::BeatShift,
        FxType::VinylFlick,
        // Track FX only
        FxType::BeatScatter,
        FxType::Warp,
        FxType::Twist,
        FxType::Freeze,
    ];

    /// Effects exclusive to the Track FX bus (require pre-recorded loop playback).
    pub fn is_track_only(self) -> bool {
        matches!(
            self,
            FxType::BeatScatter | FxType::Warp | FxType::Twist | FxType::Freeze
        )
    }

    pub fn available_for(target: FxTarget) -> impl Iterator<Item = &'static FxType> {
        Self::ALL
            .iter()
            .filter(move |&&ft| target == FxTarget::Track || !ft.is_track_only())
    }

    pub fn short_name(self) -> &'static str {
        match self {
            FxType::Bypass => "OFF",
            FxType::Lpf => "LPF",
            FxType::Hpf => "HPF",
            FxType::Bpf => "BPF",
            FxType::Phaser => "PHSR",
            FxType::Flanger => "FLNG",
            FxType::Chorus => "CHR",
            FxType::Vibrato => "VIB",
            FxType::Synth => "SYNT",
            FxType::LoFi => "LOFI",
            FxType::RingMod => "RING",
            FxType::Isolator => "ISOL",
            FxType::StereoEnhance => "STEN",
            FxType::Octave => "OCT",
            FxType::GuitarToBass => "G>BS",
            FxType::Transpose => "TRNP",
            FxType::PitchBend => "PBPD",
            FxType::SlowGear => "SLGR",
            FxType::Robot => "RBT",
            FxType::Electric => "ELEC",
            FxType::HarmonyManual => "HARM",
            FxType::HarmonyAuto => "HAUT",
            FxType::Vocoder => "VOC",
            FxType::OscillatorVocoder => "OVOC",
            FxType::OscillatorBot => "OBOT",
            FxType::AutoRiff => "ARIFF",
            FxType::Gate => "GATE",
            FxType::Comp => "COMP",
            FxType::Distortion => "DRV",
            FxType::GuitarAmp => "GTR",
            FxType::Eq => "EQ",
            FxType::PreAmp => "PAMP",
            FxType::Sustainer => "SUST",
            FxType::Radio => "RDIO",
            FxType::Delay => "DLY",
            FxType::PanningDelay => "PDLY",
            FxType::TapeEcho => "TAPE",
            FxType::GranularDelay => "GDLY",
            FxType::ReverseDelay => "RDLY",
            FxType::ModulatingDelay => "MDLY",
            FxType::Reverb => "REV",
            FxType::GateReverb => "GREV",
            FxType::ReverseReverb => "RREV",
            FxType::AutoPan => "APAN",
            FxType::ManualPan => "MPAN",
            FxType::Tremolo => "TREM",
            FxType::Slicer => "SLCR",
            FxType::StepSlicer => "SSLC",
            FxType::Roll => "ROLL",
            FxType::BeatRepeat => "BRPT",
            FxType::BeatShift => "BSHF",
            FxType::VinylFlick => "VNYL",
            FxType::BeatScatter => "BSCT",
            FxType::Warp => "WARP",
            FxType::Twist => "TWST",
            FxType::Freeze => "FRZ",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            FxType::Bypass => "Bypass (Empty)",
            FxType::Lpf => "LPF (Low-Pass Filter)",
            FxType::Hpf => "HPF (High-Pass Filter)",
            FxType::Bpf => "BPF (Band-Pass Filter)",
            FxType::Phaser => "Phaser",
            FxType::Flanger => "Flanger",
            FxType::Chorus => "Chorus",
            FxType::Vibrato => "Vibrato",
            FxType::Synth => "Synth",
            FxType::LoFi => "Lo-Fi (Bitcrush / Rate)",
            FxType::RingMod => "Ring Modulator",
            FxType::Isolator => "Isolator (3-Band Cut)",
            FxType::StereoEnhance => "Stereo Enhance",
            FxType::Octave => "Octave (-1 Sub)",
            FxType::GuitarToBass => "Guitar To Bass",
            FxType::Transpose => "Transpose (±12 st)",
            FxType::PitchBend => "Pitch Bend",
            FxType::SlowGear => "Slow Gear (Swell)",
            FxType::Robot => "Robot",
            FxType::Electric => "Electric",
            FxType::HarmonyManual => "Harmony Manual",
            FxType::HarmonyAuto => "Harmony Auto",
            FxType::Vocoder => "Vocoder",
            FxType::OscillatorVocoder => "Oscillator Vocoder",
            FxType::OscillatorBot => "Oscillator Bot",
            FxType::AutoRiff => "Auto Riff (Arp)",
            FxType::Gate => "Noise Gate (Bonus)",
            FxType::Comp => "Dynamics / Comp",
            FxType::Distortion => "Distortion / Drive",
            FxType::GuitarAmp => "GTR Amp + Cab (Bonus)",
            FxType::Eq => "EQ (3-Band)",
            FxType::PreAmp => "PreAmp",
            FxType::Sustainer => "Sustainer",
            FxType::Radio => "Radio",
            FxType::Delay => "Delay",
            FxType::PanningDelay => "Panning Delay",
            FxType::TapeEcho => "Tape Echo",
            FxType::GranularDelay => "Granular Delay",
            FxType::ReverseDelay => "Reverse Delay",
            FxType::ModulatingDelay => "Modulating Delay",
            FxType::Reverb => "Reverb",
            FxType::GateReverb => "Gate Reverb",
            FxType::ReverseReverb => "Reverse Reverb",
            FxType::AutoPan => "Auto Pan",
            FxType::ManualPan => "Manual Pan",
            FxType::Tremolo => "Tremolo",
            FxType::Slicer => "Slicer",
            FxType::StepSlicer => "Step Slicer",
            FxType::Roll => "Roll",
            FxType::BeatRepeat => "Beat Repeat",
            FxType::BeatShift => "Beat Shift",
            FxType::VinylFlick => "Vinyl Flick",
            FxType::BeatScatter => "Beat Scatter [Track]",
            FxType::Warp => "Warp [Track]",
            FxType::Twist => "Twist [Track]",
            FxType::Freeze => "Freeze [Track]",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            FxType::Bypass => "bypass",
            FxType::Lpf => "lpf",
            FxType::Hpf => "hpf",
            FxType::Bpf => "bpf",
            FxType::Phaser => "phaser",
            FxType::Flanger => "flanger",
            FxType::Chorus => "chorus",
            FxType::Vibrato => "vibrato",
            FxType::Synth => "synth",
            FxType::LoFi => "lofi",
            FxType::RingMod => "ring_mod",
            FxType::Isolator => "isolator",
            FxType::StereoEnhance => "stereo_enhance",
            FxType::Octave => "octave",
            FxType::GuitarToBass => "guitar_to_bass",
            FxType::Transpose => "transpose",
            FxType::PitchBend => "pitch_bend",
            FxType::SlowGear => "slow_gear",
            FxType::Robot => "robot",
            FxType::Electric => "electric",
            FxType::HarmonyManual => "harmony_manual",
            FxType::HarmonyAuto => "harmony_auto",
            FxType::Vocoder => "vocoder",
            FxType::OscillatorVocoder => "osc_vocoder",
            FxType::OscillatorBot => "osc_bot",
            FxType::AutoRiff => "auto_riff",
            FxType::Gate => "gate",
            FxType::Comp => "comp",
            FxType::Distortion => "distortion",
            FxType::GuitarAmp => "guitar_amp",
            FxType::Eq => "eq",
            FxType::PreAmp => "preamp",
            FxType::Sustainer => "sustainer",
            FxType::Radio => "radio",
            FxType::Delay => "delay",
            FxType::PanningDelay => "panning_delay",
            FxType::TapeEcho => "tape_echo",
            FxType::GranularDelay => "granular_delay",
            FxType::ReverseDelay => "reverse_delay",
            FxType::ModulatingDelay => "mod_delay",
            FxType::Reverb => "reverb",
            FxType::GateReverb => "gate_reverb",
            FxType::ReverseReverb => "reverse_reverb",
            FxType::AutoPan => "auto_pan",
            FxType::ManualPan => "manual_pan",
            FxType::Tremolo => "tremolo",
            FxType::Slicer => "slicer",
            FxType::StepSlicer => "step_slicer",
            FxType::Roll => "roll",
            FxType::BeatRepeat => "beat_repeat",
            FxType::BeatShift => "beat_shift",
            FxType::VinylFlick => "vinyl_flick",
            FxType::BeatScatter => "beat_scatter",
            FxType::Warp => "warp",
            FxType::Twist => "twist",
            FxType::Freeze => "freeze",
        }
    }

    pub fn from_code(s: &str) -> Self {
        Self::ALL
            .iter()
            .copied()
            .find(|ft| ft.code() == s)
            .unwrap_or(FxType::Bypass)
    }

    /// Labels for `(main, p1, p2, p3)` sliders.
    pub fn param_labels(self) -> (&'static str, &'static str, &'static str, &'static str) {
        match self {
            FxType::Bypass => ("MIX", "P1", "P2", "P3"),
            FxType::Lpf | FxType::Hpf | FxType::Bpf => ("CUT", "RES", "DEPTH", "LVL"),
            FxType::Phaser => ("RATE", "DEPTH", "FDBK", "MIX"),
            FxType::Flanger => ("RATE", "DEPTH", "FDBK", "MIX"),
            FxType::Chorus => ("MIX", "RATE", "DEPTH", "LVL"),
            FxType::Vibrato => ("RATE", "DEPTH", "MIX", "LVL"),
            FxType::Synth => ("CUT", "FOLD", "MIX", "LVL"),
            FxType::LoFi => ("CRSH", "RATE", "MIX", "TONE"),
            FxType::RingMod => ("FREQ", "MIX", "TONE", "LVL"),
            FxType::Isolator => ("LOW", "MID", "HIGH", "LVL"),
            FxType::StereoEnhance => ("WDTH", "MID", "SIDE", "LVL"),
            FxType::Octave => ("SUB", "DRY", "TONE", "LVL"),
            FxType::GuitarToBass => ("BASS", "DRY", "LOW", "LVL"),
            FxType::Transpose => ("SEMI", "MIX", "WIN", "LVL"),
            FxType::PitchBend => ("BEND", "MIX", "WIN", "LVL"),
            FxType::SlowGear => ("SENS", "RISE", "MIX", "LVL"),
            FxType::Robot => ("NOTE", "MIX", "TONE", "LVL"),
            FxType::Electric => ("STEP", "MIX", "TONE", "LVL"),
            FxType::HarmonyManual => ("INTV", "MIX", "BAL", "LVL"),
            FxType::HarmonyAuto => ("CHRD", "MIX", "BAL", "LVL"),
            FxType::Vocoder => ("NOTE", "FORM", "MIX", "LVL"),
            FxType::OscillatorVocoder => ("NOTE", "WAVE", "MIX", "LVL"),
            FxType::OscillatorBot => ("NOTE", "SHP", "MIX", "LVL"),
            FxType::AutoRiff => ("RATE", "PAT", "MIX", "LVL"),
            FxType::Gate => ("THR", "REL", "ATT", "LVL"),
            FxType::Comp => ("CMP", "ATK", "MAKE", "MIX"),
            FxType::Distortion => ("DRV", "TONE", "MIX", "LVL"),
            FxType::GuitarAmp => ("GAIN", "TONE", "GATE", "MIX"),
            FxType::Eq => ("LOW", "MID", "HIGH", "LVL"),
            FxType::PreAmp => ("GAIN", "LOW", "HIGH", "LVL"),
            FxType::Sustainer => ("SUST", "REL", "TONE", "LVL"),
            FxType::Radio => ("TONE", "GRIT", "HISS", "MIX"),
            FxType::Delay | FxType::PanningDelay => ("MIX", "TIME", "FDBK", "TONE"),
            FxType::TapeEcho => ("MIX", "TIME", "FDBK", "WOW"),
            FxType::GranularDelay => ("MIX", "SIZE", "FDBK", "SPRD"),
            FxType::ReverseDelay => ("MIX", "TIME", "FDBK", "TONE"),
            FxType::ModulatingDelay => ("MIX", "TIME", "FDBK", "MOD"),
            FxType::Reverb => ("MIX", "SIZE", "DAMP", "LVL"),
            FxType::GateReverb => ("MIX", "SIZE", "THR", "LVL"),
            FxType::ReverseReverb => ("MIX", "SIZE", "DAMP", "LVL"),
            FxType::AutoPan => ("RATE", "DPTH", "SHP", "LVL"),
            FxType::ManualPan => ("PAN", "WDTH", "MIX", "LVL"),
            FxType::Tremolo => ("RATE", "DPTH", "WAVE", "LVL"),
            FxType::Slicer => ("RATE", "DPTH", "PAT", "DUTY"),
            FxType::StepSlicer => ("RATE", "DPTH", "PAT", "SMTH"),
            FxType::Roll => ("RATE", "LEN", "MIX", "FDBK"),
            FxType::BeatRepeat => ("RATE", "LEN", "MIX", "FDBK"),
            FxType::BeatShift => ("SHFT", "RATE", "MIX", "LVL"),
            FxType::VinylFlick => ("FLK", "BRKE", "MIX", "WOB"),
            FxType::BeatScatter => ("RATE", "PTRN", "MIX", "LEN"),
            FxType::Warp => ("WARP", "RATE", "MIX", "FDBK"),
            FxType::Twist => ("TWST", "RATE", "MIX", "FDBK"),
            FxType::Freeze => ("MIX", "SIZE", "SHMR", "LVL"),
        }
    }

    /// Default `(main, p1, p2, p3)` values in `0.0..=1.0`.
    pub fn default_params(self) -> (f32, f32, f32, f32) {
        match self {
            FxType::Bypass => (0.0, 0.5, 0.5, 0.5),
            FxType::Lpf => (0.42, 0.25, 1.0, 0.85),
            FxType::Hpf => (0.45, 0.20, 1.0, 0.85),
            FxType::Bpf => (0.50, 0.45, 1.0, 0.85),
            FxType::Phaser => (0.35, 0.70, 0.45, 0.65),
            FxType::Flanger => (0.30, 0.75, 0.55, 0.60),
            FxType::Chorus => (0.55, 0.30, 0.50, 0.85),
            FxType::Vibrato => (0.45, 0.45, 1.0, 0.85),
            FxType::Synth => (0.55, 0.65, 0.80, 0.75),
            FxType::LoFi => (0.55, 0.50, 0.90, 0.65),
            FxType::RingMod => (0.40, 0.75, 0.70, 0.85),
            FxType::Isolator => (0.50, 0.50, 0.50, 0.85),
            FxType::StereoEnhance => (0.75, 0.50, 0.65, 0.85),
            FxType::Octave => (0.65, 0.65, 0.55, 0.85),
            FxType::GuitarToBass => (0.85, 0.20, 0.70, 0.90),
            FxType::Transpose => (0.75, 1.0, 0.45, 0.85),
            FxType::PitchBend => (0.70, 1.0, 0.40, 0.85),
            FxType::SlowGear => (0.35, 0.55, 1.0, 0.90),
            FxType::Robot => (0.42, 0.90, 0.55, 0.80),
            FxType::Electric => (0.65, 0.85, 0.65, 0.85),
            FxType::HarmonyManual => (0.65, 0.60, 0.50, 0.85),
            FxType::HarmonyAuto => (0.50, 0.60, 0.50, 0.85),
            FxType::Vocoder => (0.42, 0.60, 0.90, 0.85),
            FxType::OscillatorVocoder => (0.45, 0.50, 0.90, 0.85),
            FxType::OscillatorBot => (0.38, 0.60, 0.90, 0.85),
            FxType::AutoRiff => (0.50, 0.35, 0.85, 0.85),
            FxType::Gate => (0.25, 0.30, 0.20, 1.0),
            FxType::Comp => (0.50, 0.25, 0.50, 1.0),
            FxType::Distortion => (0.55, 0.60, 0.80, 0.75),
            FxType::GuitarAmp => (0.60, 0.55, 0.32, 0.85),
            FxType::Eq => (0.50, 0.50, 0.50, 0.85),
            FxType::PreAmp => (0.55, 0.55, 0.55, 0.80),
            FxType::Sustainer => (0.65, 0.55, 0.65, 0.85),
            FxType::Radio => (0.55, 0.50, 0.15, 0.90),
            FxType::Delay | FxType::PanningDelay => (0.45, 0.38, 0.45, 0.70),
            FxType::TapeEcho => (0.48, 0.42, 0.50, 0.40),
            FxType::GranularDelay => (0.50, 0.35, 0.45, 0.65),
            FxType::ReverseDelay => (0.50, 0.45, 0.40, 0.75),
            FxType::ModulatingDelay => (0.45, 0.40, 0.48, 0.50),
            FxType::Reverb => (0.45, 0.65, 0.35, 0.85),
            FxType::GateReverb => (0.50, 0.55, 0.30, 0.85),
            FxType::ReverseReverb => (0.50, 0.65, 0.40, 0.85),
            FxType::AutoPan => (0.45, 0.80, 0.50, 0.90),
            FxType::ManualPan => (0.50, 0.50, 1.0, 0.90),
            FxType::Tremolo => (0.50, 0.75, 0.50, 0.90),
            FxType::Slicer => (0.50, 0.90, 0.25, 0.50),
            FxType::StepSlicer => (0.50, 0.90, 0.30, 0.20),
            FxType::Roll => (0.65, 0.85, 1.0, 0.30),
            FxType::BeatRepeat => (0.50, 0.85, 1.0, 0.25),
            FxType::BeatShift => (0.40, 0.50, 0.95, 0.90),
            FxType::VinylFlick => (0.65, 0.50, 1.0, 0.30),
            FxType::BeatScatter => (0.55, 0.40, 1.0, 0.75),
            FxType::Warp => (0.60, 0.45, 0.90, 0.35),
            FxType::Twist => (0.65, 0.50, 0.90, 0.45),
            FxType::Freeze => (0.75, 0.50, 0.35, 0.90),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FxSlotConfig {
    pub fx_type: FxType,
    pub enabled: bool,
    pub trigger: FxTriggerMode,
    pub main: f32,
    pub p1: f32,
    pub p2: f32,
    pub p3: f32,
}

impl FxSlotConfig {
    pub fn new(fx_type: FxType, trigger: FxTriggerMode) -> Self {
        let (main, p1, p2, p3) = fx_type.default_params();
        Self {
            fx_type,
            enabled: false,
            trigger,
            main,
            p1,
            p2,
            p3,
        }
    }

    pub fn set_type(&mut self, fx_type: FxType) {
        self.fx_type = fx_type;
        let (main, p1, p2, p3) = fx_type.default_params();
        self.main = main;
        self.p1 = p1;
        self.p2 = p2;
        self.p3 = p3;
        if fx_type == FxType::Bypass {
            self.enabled = false;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FxBankConfig {
    pub slots: [FxSlotConfig; FX_SLOTS_PER_BANK],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FxRackConfig {
    pub active_bank: usize,
    pub banks: [FxBankConfig; FX_BANKS],
}

impl FxRackConfig {
    pub fn default_input() -> Self {
        let t = FxTriggerMode::Toggle;
        let m = FxTriggerMode::Momentary;
        Self {
            active_bank: 0,
            banks: [
                FxBankConfig {
                    slots: [
                        FxSlotConfig::new(FxType::Gate, t),
                        FxSlotConfig::new(FxType::Comp, t),
                        FxSlotConfig::new(FxType::Lpf, t),
                        FxSlotConfig::new(FxType::Reverb, t),
                    ],
                },
                FxBankConfig {
                    slots: [
                        FxSlotConfig::new(FxType::Octave, t),
                        FxSlotConfig::new(FxType::GuitarAmp, t),
                        FxSlotConfig::new(FxType::HarmonyAuto, t),
                        FxSlotConfig::new(FxType::Vocoder, t),
                    ],
                },
                FxBankConfig {
                    slots: [
                        FxSlotConfig::new(FxType::TapeEcho, t),
                        FxSlotConfig::new(FxType::Chorus, t),
                        FxSlotConfig::new(FxType::Phaser, t),
                        FxSlotConfig::new(FxType::Radio, t),
                    ],
                },
                FxBankConfig {
                    slots: [
                        FxSlotConfig::new(FxType::GuitarToBass, t),
                        FxSlotConfig::new(FxType::LoFi, t),
                        FxSlotConfig::new(FxType::Isolator, t),
                        FxSlotConfig::new(FxType::Slicer, m),
                    ],
                },
            ],
        }
    }

    pub fn default_track() -> Self {
        let t = FxTriggerMode::Toggle;
        let m = FxTriggerMode::Momentary;
        Self {
            active_bank: 0,
            banks: [
                FxBankConfig {
                    slots: [
                        FxSlotConfig::new(FxType::Lpf, t),
                        FxSlotConfig::new(FxType::BeatRepeat, m),
                        FxSlotConfig::new(FxType::Slicer, t),
                        FxSlotConfig::new(FxType::VinylFlick, m),
                    ],
                },
                FxBankConfig {
                    slots: [
                        FxSlotConfig::new(FxType::BeatScatter, m),
                        FxSlotConfig::new(FxType::Warp, m),
                        FxSlotConfig::new(FxType::Twist, m),
                        FxSlotConfig::new(FxType::Freeze, t),
                    ],
                },
                FxBankConfig {
                    slots: [
                        FxSlotConfig::new(FxType::PanningDelay, t),
                        FxSlotConfig::new(FxType::ReverseReverb, t),
                        FxSlotConfig::new(FxType::Flanger, t),
                        FxSlotConfig::new(FxType::LoFi, t),
                    ],
                },
                FxBankConfig {
                    slots: [
                        FxSlotConfig::new(FxType::Isolator, t),
                        FxSlotConfig::new(FxType::AutoPan, t),
                        FxSlotConfig::new(FxType::StepSlicer, t),
                        FxSlotConfig::new(FxType::Transpose, t),
                    ],
                },
            ],
        }
    }

    pub fn active_slots(&self) -> &[FxSlotConfig; FX_SLOTS_PER_BANK] {
        &self.banks[self.active_bank.min(FX_BANKS - 1)].slots
    }

    #[allow(dead_code)]
    pub fn active_slots_mut(&mut self) -> &mut [FxSlotConfig; FX_SLOTS_PER_BANK] {
        &mut self.banks[self.active_bank.min(FX_BANKS - 1)].slots
    }
}

const MAX_DELAY_SAMPLES: usize = 48000;
const MAX_CHORUS_SAMPLES: usize = 4096;
const PITCH_BUF_LEN: usize = 8192;
const PITCH_BUF_MASK: usize = PITCH_BUF_LEN - 1;
const REPEAT_BUF_LEN: usize = 96000; // 2s @ 48kHz
const VINYL_BUF_LEN: usize = 48000; // 1s @ 48kHz

const COMB_TUNINGS: [usize; 4] = [1116, 1188, 1277, 1356];
const ALLPASS_TUNINGS: [usize; 2] = [556, 441];

/// Pre-allocated state for a single A–D FX slot (zero allocation on audio thread).
pub struct FxSlotDsp {
    sample_rate: f32,
    last_type: FxType,
    rng: u32,

    // SVF filter (LPF / HPF / BPF / Radio)
    svf_ic1_l: f32,
    svf_ic2_l: f32,
    svf_ic1_r: f32,
    svf_ic2_r: f32,

    // Isolator / EQ 3-band states
    iso_lo_l: f32,
    iso_lo_r: f32,
    iso_hi_l: f32,
    iso_hi_r: f32,

    // Phaser 4-stage allpass states
    phaser_ap_l: [f32; 4],
    phaser_ap_r: [f32; 4],
    phaser_last_l: f32,
    phaser_last_r: f32,
    phaser_phase: f32,

    // Generic LFO & sample-hold states
    lfo_phase: f32,
    hold_l: f32,
    hold_r: f32,
    hold_counter: f32,

    // Gate / Comp / SlowGear / Sustainer envelopes
    env: f32,
    gate_gain: f32,
    comp_env: f32,
    swell_gain: f32,

    // Tone LPFs
    lp_l: f32,
    lp_r: f32,

    // Guitar amp + gate + resonant cab
    gtr_env: f32,
    gtr_gate: f32,
    gtr_hp_l: f32,
    gtr_hp_r: f32,
    gtr_hp_prev_l: f32,
    gtr_hp_prev_r: f32,
    gtr_mid_ic1_l: f32,
    gtr_mid_ic2_l: f32,
    gtr_mid_ic1_r: f32,
    gtr_mid_ic2_r: f32,
    gtr_cab1_l: f32,
    gtr_cab1_r: f32,
    gtr_cab2_l: f32,
    gtr_cab2_r: f32,

    // SOLA Sub Octave shifter
    sub: SubOctaveShifter,

    // Dual-head pitch shifter (Transpose / PitchBend / Harmony / AutoRiff)
    pitch_l: Vec<f32>,
    pitch_r: Vec<f32>,
    pitch_write: usize,
    pitch_phase: f32,
    pitch_phase2: f32,

    // Robot / Vocoder / RingMod carrier
    carrier_phase: f32,
    voc_ic1: [f32; 4],
    voc_ic2: [f32; 4],
    voc_env: [f32; 4],
    voc_car_ic1: [f32; 4],
    voc_car_ic2: [f32; 4],

    // Stereo Chorus / Flanger / Vibrato
    mod_l: Vec<f32>,
    mod_r: Vec<f32>,
    mod_write: usize,

    // Delay family (Delay / Panning / Tape / Granular / Reverse / Modulating)
    delay_l: Vec<f32>,
    delay_r: Vec<f32>,
    delay_write: usize,
    delay_rev_pos: usize,
    grain_phase: f32,
    grain_offset: f32,

    // Schroeder Reverb family (Reverb / GateReverb / ReverseReverb)
    combs_l: [Vec<f32>; 4],
    combs_r: [Vec<f32>; 4],
    comb_idx_l: [usize; 4],
    comb_idx_r: [usize; 4],
    comb_damp_l: [f32; 4],
    comb_damp_r: [f32; 4],
    allpass_l: [Vec<f32>; 2],
    allpass_r: [Vec<f32>; 2],
    allpass_idx: [usize; 2],

    // Beat Repeat / Roll / Beat Shift / Beat Scatter / Freeze
    repeat_l: Vec<f32>,
    repeat_r: Vec<f32>,
    repeat_write: usize,
    repeat_start: usize,
    repeat_pos: usize,
    repeat_active: bool,
    repeat_len: usize,
    scatter_step: usize,

    // Slicer / Step Slicer
    slicer_phase: f32,
    slicer_gain: f32,

    // Vinyl Flick / Warp / Twist
    vinyl_l: Vec<f32>,
    vinyl_r: Vec<f32>,
    vinyl_write: usize,
    vinyl_delay: f32,
    vinyl_speed: f32,
    vinyl_active: bool,
}

impl FxSlotDsp {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(8000.0);
        let scale = sr / 44100.0;
        let combs_l = COMB_TUNINGS.map(|n| vec![0.0; ((n as f32 * scale) as usize).max(64)]);
        let combs_r = COMB_TUNINGS.map(|n| vec![0.0; (((n + 23) as f32 * scale) as usize).max(64)]);
        let allpass_l = ALLPASS_TUNINGS.map(|n| vec![0.0; ((n as f32 * scale) as usize).max(32)]);
        let allpass_r =
            ALLPASS_TUNINGS.map(|n| vec![0.0; (((n + 23) as f32 * scale) as usize).max(32)]);

        Self {
            sample_rate: sr,
            last_type: FxType::Bypass,
            rng: 0x9E37_79B9,
            svf_ic1_l: 0.0,
            svf_ic2_l: 0.0,
            svf_ic1_r: 0.0,
            svf_ic2_r: 0.0,
            iso_lo_l: 0.0,
            iso_lo_r: 0.0,
            iso_hi_l: 0.0,
            iso_hi_r: 0.0,
            phaser_ap_l: [0.0; 4],
            phaser_ap_r: [0.0; 4],
            phaser_last_l: 0.0,
            phaser_last_r: 0.0,
            phaser_phase: 0.0,
            lfo_phase: 0.0,
            hold_l: 0.0,
            hold_r: 0.0,
            hold_counter: 0.0,
            env: 0.0,
            gate_gain: 1.0,
            comp_env: 0.0,
            swell_gain: 0.0,
            lp_l: 0.0,
            lp_r: 0.0,
            gtr_env: 0.0,
            gtr_gate: 0.0,
            gtr_hp_l: 0.0,
            gtr_hp_r: 0.0,
            gtr_hp_prev_l: 0.0,
            gtr_hp_prev_r: 0.0,
            gtr_mid_ic1_l: 0.0,
            gtr_mid_ic2_l: 0.0,
            gtr_mid_ic1_r: 0.0,
            gtr_mid_ic2_r: 0.0,
            gtr_cab1_l: 0.0,
            gtr_cab1_r: 0.0,
            gtr_cab2_l: 0.0,
            gtr_cab2_r: 0.0,
            sub: SubOctaveShifter::new(sr),
            pitch_l: vec![0.0; PITCH_BUF_LEN],
            pitch_r: vec![0.0; PITCH_BUF_LEN],
            pitch_write: 0,
            pitch_phase: 0.0,
            pitch_phase2: 0.0,
            carrier_phase: 0.0,
            voc_ic1: [0.0; 4],
            voc_ic2: [0.0; 4],
            voc_env: [0.0; 4],
            voc_car_ic1: [0.0; 4],
            voc_car_ic2: [0.0; 4],
            mod_l: vec![0.0; MAX_CHORUS_SAMPLES],
            mod_r: vec![0.0; MAX_CHORUS_SAMPLES],
            mod_write: 0,
            delay_l: vec![0.0; MAX_DELAY_SAMPLES],
            delay_r: vec![0.0; MAX_DELAY_SAMPLES],
            delay_write: 0,
            delay_rev_pos: 0,
            grain_phase: 0.0,
            grain_offset: 0.0,
            combs_l,
            combs_r,
            comb_idx_l: [0; 4],
            comb_idx_r: [0; 4],
            comb_damp_l: [0.0; 4],
            comb_damp_r: [0.0; 4],
            allpass_l,
            allpass_r,
            allpass_idx: [0; 2],
            repeat_l: vec![0.0; REPEAT_BUF_LEN],
            repeat_r: vec![0.0; REPEAT_BUF_LEN],
            repeat_write: 0,
            repeat_start: 0,
            repeat_pos: 0,
            repeat_active: false,
            repeat_len: 12000,
            scatter_step: 0,
            slicer_phase: 0.0,
            slicer_gain: 1.0,
            vinyl_l: vec![0.0; VINYL_BUF_LEN],
            vinyl_r: vec![0.0; VINYL_BUF_LEN],
            vinyl_write: 0,
            vinyl_delay: 0.0,
            vinyl_speed: 1.0,
            vinyl_active: false,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate.max(8000.0);
        self.sub.set_sample_rate(self.sample_rate);
    }

    #[allow(dead_code)]
    pub fn clear(&mut self) {
        self.svf_ic1_l = 0.0;
        self.svf_ic2_l = 0.0;
        self.svf_ic1_r = 0.0;
        self.svf_ic2_r = 0.0;
        self.iso_lo_l = 0.0;
        self.iso_lo_r = 0.0;
        self.iso_hi_l = 0.0;
        self.iso_hi_r = 0.0;
        self.phaser_ap_l = [0.0; 4];
        self.phaser_ap_r = [0.0; 4];
        self.phaser_last_l = 0.0;
        self.phaser_last_r = 0.0;
        self.env = 0.0;
        self.gate_gain = 1.0;
        self.comp_env = 0.0;
        self.swell_gain = 0.0;
        self.lp_l = 0.0;
        self.lp_r = 0.0;
        self.gtr_env = 0.0;
        self.gtr_gate = 0.0;
        self.sub.clear();
        self.pitch_l.fill(0.0);
        self.pitch_r.fill(0.0);
        self.mod_l.fill(0.0);
        self.mod_r.fill(0.0);
        self.delay_l.fill(0.0);
        self.delay_r.fill(0.0);
        for b in &mut self.combs_l {
            b.fill(0.0);
        }
        for b in &mut self.combs_r {
            b.fill(0.0);
        }
        self.comb_damp_l = [0.0; 4];
        self.comb_damp_r = [0.0; 4];
        for b in &mut self.allpass_l {
            b.fill(0.0);
        }
        for b in &mut self.allpass_r {
            b.fill(0.0);
        }
        self.repeat_l.fill(0.0);
        self.repeat_r.fill(0.0);
        self.repeat_active = false;
        self.vinyl_l.fill(0.0);
        self.vinyl_r.fill(0.0);
        self.vinyl_active = false;
    }

    #[inline]
    fn next_noise(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.rng >> 8) as f32 / (1_u32 << 24) as f32) * 2.0 - 1.0
    }

    #[inline]
    fn svf_step(x: f32, g: f32, k: f32, ic1: &mut f32, ic2: &mut f32) -> (f32, f32, f32) {
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = x - *ic2;
        let v1 = a1 * *ic1 + a2 * v3;
        let v2 = *ic2 + a2 * *ic1 + a3 * v3;
        *ic1 = 2.0 * v1 - *ic1;
        *ic2 = 2.0 * v2 - *ic2;
        (v2, v1, x - k * v1 - v2)
    }

    #[inline]
    fn read_ring_linear(buf: &[f32], write_idx: usize, delay: f32) -> f32 {
        let len = buf.len();
        let d = delay.clamp(0.0, (len - 2) as f32);
        let d0 = d.floor() as usize;
        let frac = d - d0 as f32;
        let i0 = (write_idx + len - d0) % len;
        let i1 = (write_idx + len - d0 - 1) % len;
        buf[i0] * (1.0 - frac) + buf[i1] * frac
    }

    #[inline]
    fn read_pitch_dual(buf: &[f32], widx: usize, phase: f32, win_samples: f32) -> f32 {
        let p0 = phase;
        let p1 = (phase + 0.5).fract();
        let w0 = 0.5 * (1.0 - (TAU * p0).cos());
        let w1 = 0.5 * (1.0 - (TAU * p1).cos());
        let read_at = |d: f32| {
            let pos = widx as f32 - d;
            let base = pos.floor();
            let t = pos - base;
            let i0 = (base as isize) as usize & PITCH_BUF_MASK;
            let i1 = (i0 + 1) & PITCH_BUF_MASK;
            buf[i0] * (1.0 - t) + buf[i1] * t
        };
        read_at(4.0 + p0 * win_samples) * w0 + read_at(4.0 + p1 * win_samples) * w1
    }

    #[inline]
    fn run_reverb(&mut self, l: f32, r: f32, room: f32, damp: f32) -> (f32, f32) {
        let mut out_l = 0.0_f32;
        let mut out_r = 0.0_f32;
        let mono_in = (l + r) * 0.015;
        for i in 0..4 {
            let il = self.comb_idx_l[i];
            let bl = &mut self.combs_l[i];
            let yl = bl[il];
            self.comb_damp_l[i] = yl * (1.0 - damp) + self.comb_damp_l[i] * damp;
            bl[il] = mono_in + self.comb_damp_l[i] * room;
            self.comb_idx_l[i] = (il + 1) % bl.len();
            out_l += yl;

            let ir = self.comb_idx_r[i];
            let br = &mut self.combs_r[i];
            let yr = br[ir];
            self.comb_damp_r[i] = yr * (1.0 - damp) + self.comb_damp_r[i] * damp;
            br[ir] = mono_in + self.comb_damp_r[i] * room;
            self.comb_idx_r[i] = (ir + 1) % br.len();
            out_r += yr;
        }
        for i in 0..2 {
            let idx = self.allpass_idx[i];
            let bl = &mut self.allpass_l[i];
            let bol = bl[idx];
            bl[idx] = out_l + bol * 0.5;
            out_l = bol - out_l;

            let br = &mut self.allpass_r[i];
            let bor = br[idx];
            br[idx] = out_r + bor * 0.5;
            out_r = bor - out_r;

            self.allpass_idx[i] = (idx + 1) % bl.len();
        }
        (out_l * 1.4, out_r * 1.4)
    }

    #[inline]
    pub fn process(&mut self, l: f32, r: f32, bpm: f32, cfg: &FxSlotConfig) -> (f32, f32) {
        // Always feed ring buffers while NOT frozen so engaging catches fresh audio cleanly
        let is_frozen_repeat = cfg.enabled
            && matches!(
                cfg.fx_type,
                FxType::BeatRepeat
                    | FxType::Roll
                    | FxType::BeatShift
                    | FxType::BeatScatter
                    | FxType::Freeze
            );
        if !is_frozen_repeat {
            self.repeat_l[self.repeat_write] = l;
            self.repeat_r[self.repeat_write] = r;
        }
        self.vinyl_l[self.vinyl_write] = l;
        self.vinyl_r[self.vinyl_write] = r;

        if !cfg.enabled || cfg.fx_type == FxType::Bypass {
            self.repeat_active = false;
            self.vinyl_active = false;
            self.vinyl_delay = 0.0;
            self.vinyl_speed = 1.0;
            self.repeat_write = (self.repeat_write + 1) % REPEAT_BUF_LEN;
            self.vinyl_write = (self.vinyl_write + 1) % VINYL_BUF_LEN;
            if matches!(self.last_type, FxType::Octave | FxType::GuitarToBass) {
                self.sub.clear();
            }
            self.last_type = FxType::Bypass;
            return (l, r);
        }

        if self.last_type != cfg.fx_type {
            self.last_type = cfg.fx_type;
            self.repeat_active = false;
            self.vinyl_active = false;
        }

        let sr = self.sample_rate;
        let out = match cfg.fx_type {
            FxType::Bypass => (l, r),

            // ── FILTERS ─────────────────────────────────────────────────
            FxType::Lpf | FxType::Hpf | FxType::Bpf => {
                let norm = cfg.main.clamp(0.0, 1.0);
                let freq = match cfg.fx_type {
                    FxType::Lpf => 120.0 * (16000.0 / 120.0_f32).powf(norm),
                    FxType::Hpf => 40.0 * (6000.0 / 40.0_f32).powf(norm),
                    _ => 150.0 * (6000.0 / 150.0_f32).powf(norm),
                }
                .min(sr * 0.42);
                let g = (PI * freq / sr).tan();
                let k = (2.0 - 1.85 * cfg.p1.clamp(0.0, 0.95)).max(0.15);
                let (lp_l, bp_l, hp_l) =
                    Self::svf_step(l, g, k, &mut self.svf_ic1_l, &mut self.svf_ic2_l);
                let (lp_r, bp_r, hp_r) =
                    Self::svf_step(r, g, k, &mut self.svf_ic1_r, &mut self.svf_ic2_r);
                let (wl, wr) = match cfg.fx_type {
                    FxType::Lpf => (lp_l, lp_r),
                    FxType::Hpf => (hp_l, hp_r),
                    _ => (bp_l * 1.4, bp_r * 1.4),
                };
                let depth = cfg.p2.clamp(0.0, 1.0);
                let lvl = cfg.p3.clamp(0.0, 1.5) * 1.15;
                (
                    (l * (1.0 - depth) + wl * depth) * lvl,
                    (r * (1.0 - depth) + wr * depth) * lvl,
                )
            }

            FxType::Phaser => {
                let rate = 0.1 + cfg.main.clamp(0.0, 1.0) * 5.0;
                self.phaser_phase = (self.phaser_phase + rate / sr).fract();
                let lfo_l = (self.phaser_phase * TAU).sin() * 0.5 + 0.5;
                let lfo_r = ((self.phaser_phase + 0.25) * TAU).sin() * 0.5 + 0.5;
                let depth = cfg.p1.clamp(0.0, 1.0);
                let min_f = 220.0_f32;
                let max_f = 2600.0_f32;
                let fc_l = min_f * (max_f / min_f).powf(lfo_l * depth);
                let fc_r = min_f * (max_f / min_f).powf(lfo_r * depth);
                let t_l = (PI * fc_l / sr).min(1.2).tan();
                let t_r = (PI * fc_r / sr).min(1.2).tan();
                // For y = a*x + s; s = x - a*y, negative `a` places the -90° notch at fc
                let a_l = (t_l - 1.0) / (t_l + 1.0);
                let a_r = (t_r - 1.0) / (t_r + 1.0);
                let fb = cfg.p2.clamp(0.0, 0.85);
                let mut xl = (l + self.phaser_last_l * fb).clamp(-2.0, 2.0);
                let mut xr = (r + self.phaser_last_r * fb).clamp(-2.0, 2.0);
                for s in 0..4 {
                    let yl = a_l * xl + self.phaser_ap_l[s];
                    self.phaser_ap_l[s] = xl - a_l * yl;
                    xl = yl;
                    let yr = a_r * xr + self.phaser_ap_r[s];
                    self.phaser_ap_r[s] = xr - a_r * yr;
                    xr = yr;
                }
                self.phaser_last_l = xl;
                self.phaser_last_r = xr;
                let mix = cfg.p3.clamp(0.0, 1.0);
                (l * (1.0 - mix * 0.5) + xl * mix * 0.65, r * (1.0 - mix * 0.5) + xr * mix * 0.65)
            }

            FxType::Flanger => {
                let rate = 0.08 + cfg.main.clamp(0.0, 1.0) * 3.5;
                self.lfo_phase = (self.lfo_phase + rate / sr).fract();
                let lfo_l = (self.lfo_phase * TAU).sin() * 0.5 + 0.5;
                let lfo_r = ((self.lfo_phase + 0.15) * TAU).sin() * 0.5 + 0.5;
                let depth_ms = 0.4 + cfg.p1.clamp(0.0, 1.0) * 5.0;
                let wl = Self::read_ring_linear(&self.mod_l, self.mod_write, (0.3 + lfo_l * depth_ms) * 0.001 * sr);
                let wr = Self::read_ring_linear(&self.mod_r, self.mod_write, (0.3 + lfo_r * depth_ms) * 0.001 * sr);
                let fb = cfg.p2.clamp(0.0, 0.85);
                self.mod_l[self.mod_write] = (l + wl * fb).clamp(-2.0, 2.0);
                self.mod_r[self.mod_write] = (r + wr * fb).clamp(-2.0, 2.0);
                self.mod_write = (self.mod_write + 1) % MAX_CHORUS_SAMPLES;
                let mix = cfg.p3.clamp(0.0, 1.0);
                (l * (1.0 - mix * 0.45) + wl * mix * 0.7, r * (1.0 - mix * 0.45) + wr * mix * 0.7)
            }

            FxType::Chorus => {
                self.mod_l[self.mod_write] = l;
                self.mod_r[self.mod_write] = r;
                let rate = 0.15 + cfg.p1.clamp(0.0, 1.0) * 4.5;
                let depth_ms = 2.0 + cfg.p2.clamp(0.0, 1.0) * 14.0;
                let lfo_l = (self.lfo_phase * TAU).sin() * 0.5 + 0.5;
                let lfo_r = ((self.lfo_phase + 0.25) * TAU).sin() * 0.5 + 0.5;
                let wl = Self::read_ring_linear(&self.mod_l, self.mod_write, (0.005 + lfo_l * depth_ms * 0.001) * sr);
                let wr = Self::read_ring_linear(&self.mod_r, self.mod_write, (0.005 + lfo_r * depth_ms * 0.001) * sr);
                self.mod_write = (self.mod_write + 1) % MAX_CHORUS_SAMPLES;
                self.lfo_phase = (self.lfo_phase + rate / sr).fract();
                let mix = cfg.main.clamp(0.0, 1.0);
                let lvl = cfg.p3.clamp(0.0, 1.5) * 1.15;
                (
                    (l * (1.0 - mix * 0.45) + wl * mix * 0.75) * lvl,
                    (r * (1.0 - mix * 0.45) + wr * mix * 0.75) * lvl,
                )
            }

            FxType::Vibrato => {
                self.mod_l[self.mod_write] = l;
                self.mod_r[self.mod_write] = r;
                let rate = 1.5 + cfg.main.clamp(0.0, 1.0) * 9.0;
                self.lfo_phase = (self.lfo_phase + rate / sr).fract();
                let lfo = (self.lfo_phase * TAU).sin() * 0.5 + 0.5;
                let d = (1.0 + lfo * cfg.p1.clamp(0.0, 1.0) * 8.0) * 0.001 * sr;
                let wl = Self::read_ring_linear(&self.mod_l, self.mod_write, d);
                let wr = Self::read_ring_linear(&self.mod_r, self.mod_write, d);
                self.mod_write = (self.mod_write + 1) % MAX_CHORUS_SAMPLES;
                let mix = cfg.p2.clamp(0.0, 1.0);
                let lvl = cfg.p3.clamp(0.0, 1.5) * 1.15;
                ((l * (1.0 - mix) + wl * mix) * lvl, (r * (1.0 - mix) + wr * mix) * lvl)
            }

            FxType::Synth => {
                let fold = 1.0 + cfg.p1.clamp(0.0, 1.0) * 6.0;
                let sl = (l * fold * PI).sin();
                let sr_v = (r * fold * PI).sin();
                let fc = (200.0 * (6000.0 / 200.0_f32).powf(cfg.main.clamp(0.0, 1.0))).min(sr * 0.42);
                let g = (PI * fc / sr).tan();
                let (wl, _, _) = Self::svf_step(sl, g, 0.55, &mut self.svf_ic1_l, &mut self.svf_ic2_l);
                let (wr, _, _) = Self::svf_step(sr_v, g, 0.55, &mut self.svf_ic1_r, &mut self.svf_ic2_r);
                let mix = cfg.p2.clamp(0.0, 1.0);
                let lvl = cfg.p3.clamp(0.0, 1.5) * 0.85;
                ((l * (1.0 - mix) + wl * mix) * lvl, (r * (1.0 - mix) + wr * mix) * lvl)
            }

            FxType::LoFi => {
                let hold_n = 1.0 + cfg.p1.clamp(0.0, 1.0) * 24.0;
                self.hold_counter += 1.0;
                if self.hold_counter >= hold_n {
                    self.hold_counter = 0.0;
                    let bits = 16.0 - cfg.main.clamp(0.0, 1.0) * 13.0;
                    let levels = (2.0_f32.powf(bits)).max(4.0);
                    self.hold_l = (l * levels).round() / levels;
                    self.hold_r = (r * levels).round() / levels;
                }
                let tone_hz = 1000.0 + cfg.p3.clamp(0.0, 1.0) * 11000.0;
                let a = (2.0 * PI * tone_hz / sr).clamp(0.02, 0.9);
                self.lp_l += a * (self.hold_l - self.lp_l);
                self.lp_r += a * (self.hold_r - self.lp_r);
                let mix = cfg.p2.clamp(0.0, 1.0);
                (l * (1.0 - mix) + self.lp_l * mix, r * (1.0 - mix) + self.lp_r * mix)
            }

            FxType::RingMod => {
                let freq = 40.0 + cfg.main.clamp(0.0, 1.0) * 1200.0;
                self.carrier_phase = (self.carrier_phase + freq / sr).fract();
                let c = (self.carrier_phase * TAU).sin();
                let rl = l * c * 1.25;
                let rr = r * c * 1.25;
                let a = (2.0 * PI * (600.0 + cfg.p2.clamp(0.0, 1.0) * 9000.0) / sr).clamp(0.02, 0.9);
                self.lp_l += a * (rl - self.lp_l);
                self.lp_r += a * (rr - self.lp_r);
                let mix = cfg.p1.clamp(0.0, 1.0);
                let lvl = cfg.p3.clamp(0.0, 1.5) * 1.15;
                ((l * (1.0 - mix) + self.lp_l * mix) * lvl, (r * (1.0 - mix) + self.lp_r * mix) * lvl)
            }

            FxType::Isolator | FxType::Eq => {
                let lo_alpha = (2.0 * PI * 280.0 / sr).clamp(0.005, 0.5);
                let hi_alpha = (2.0 * PI * 2400.0 / sr).clamp(0.01, 0.75);
                self.iso_lo_l += lo_alpha * (l - self.iso_lo_l);
                self.iso_lo_r += lo_alpha * (r - self.iso_lo_r);
                self.iso_hi_l += hi_alpha * (l - self.iso_hi_l);
                self.iso_hi_r += hi_alpha * (r - self.iso_hi_r);
                let (mid_l, mid_r) = (self.iso_hi_l - self.iso_lo_l, self.iso_hi_r - self.iso_lo_r);
                let (high_l, high_r) = (l - self.iso_hi_l, r - self.iso_hi_r);
                let curve = |v: f32| {
                    if cfg.fx_type == FxType::Isolator {
                        (v.clamp(0.0, 1.0) * 2.0).powi(2)
                    } else {
                        0.25 + v.clamp(0.0, 1.0) * 1.75
                    }
                };
                let (gl, gm, gh) = (curve(cfg.main), curve(cfg.p1), curve(cfg.p2));
                let lvl = cfg.p3.clamp(0.0, 1.5) * 1.15;
                (
                    (self.iso_lo_l * gl + mid_l * gm + high_l * gh) * lvl,
                    (self.iso_lo_r * gl + mid_r * gm + high_r * gh) * lvl,
                )
            }

            FxType::StereoEnhance => {
                let mid = (l + r) * 0.5 * (0.5 + cfg.p1.clamp(0.0, 1.0));
                let side = (l - r) * 0.5 * (cfg.main.clamp(0.0, 1.0) * 2.0) * (0.5 + cfg.p2.clamp(0.0, 1.0));
                let lvl = cfg.p3.clamp(0.0, 1.5) * 1.15;
                ((mid + side) * lvl, (mid - side) * lvl)
            }

            // ── PITCH & VOCAL ───────────────────────────────────────────
            FxType::Octave | FxType::GuitarToBass => {
                let mono = (l + r) * 0.5;
                let sub = self.sub.process(mono);
                let sub_out = if cfg.fx_type == FxType::GuitarToBass {
                    let a = (2.0 * PI * (320.0 + cfg.p2.clamp(0.0, 1.0) * 900.0) / sr).clamp(0.01, 0.5);
                    self.lp_l += a * (sub - self.lp_l);
                    self.lp_l * 1.35
                } else {
                    sub * 1.15
                };
                let wet = cfg.main.clamp(0.0, 1.0);
                let dry = cfg.p1.clamp(0.0, 1.0);
                let lvl = cfg.p3.clamp(0.0, 1.5) * 1.15;
                ((l * dry + sub_out * wet) * lvl, (r * dry + sub_out * wet) * lvl)
            }

            FxType::Transpose | FxType::PitchBend => {
                self.pitch_l[self.pitch_write] = l;
                self.pitch_r[self.pitch_write] = r;
                let semi = if cfg.fx_type == FxType::Transpose {
                    ((cfg.main.clamp(0.0, 1.0) * 24.0) - 12.0).round()
                } else {
                    (cfg.main.clamp(0.0, 1.0) * 24.0) - 12.0
                };
                let ratio = 2.0_f32.powf(semi / 12.0);
                let win = (0.025 + cfg.p2.clamp(0.0, 1.0) * 0.055) * sr;
                self.pitch_phase = (self.pitch_phase + (1.0 - ratio) / win.max(64.0)).rem_euclid(1.0);
                let wl = Self::read_pitch_dual(&self.pitch_l, self.pitch_write, self.pitch_phase, win);
                let wr = Self::read_pitch_dual(&self.pitch_r, self.pitch_write, self.pitch_phase, win);
                self.pitch_write = (self.pitch_write + 1) & PITCH_BUF_MASK;
                let mix = cfg.p1.clamp(0.0, 1.0);
                let lvl = cfg.p3.clamp(0.0, 1.5) * 1.15;
                ((l * (1.0 - mix) + wl * mix) * lvl, (r * (1.0 - mix) + wr * mix) * lvl)
            }

            FxType::HarmonyManual | FxType::HarmonyAuto => {
                self.pitch_l[self.pitch_write] = l;
                self.pitch_r[self.pitch_write] = r;
                let (s1, s2) = if cfg.fx_type == FxType::HarmonyManual {
                    let choices = [-12.0, -7.0, -5.0, -3.0, 3.0, 4.0, 5.0, 7.0, 12.0];
                    let idx = ((cfg.main * (choices.len() as f32 - 0.01)) as usize).min(choices.len() - 1);
                    (choices[idx], choices[idx] + 5.0)
                } else {
                    match (cfg.main * 3.99) as usize {
                        0 => (4.0, 7.0),   // Major triad
                        1 => (3.0, 7.0),   // Minor triad
                        2 => (7.0, 12.0),  // Power / Octave
                        _ => (-5.0, 4.0),  // Wide vocal stack
                    }
                };
                let win = 0.040 * sr;
                let r1 = 2.0_f32.powf(s1 / 12.0);
                let r2 = 2.0_f32.powf(s2 / 12.0);
                self.pitch_phase = (self.pitch_phase + (1.0 - r1) / win).rem_euclid(1.0);
                self.pitch_phase2 = (self.pitch_phase2 + (1.0 - r2) / win).rem_euclid(1.0);
                let h1l = Self::read_pitch_dual(&self.pitch_l, self.pitch_write, self.pitch_phase, win);
                let h1r = Self::read_pitch_dual(&self.pitch_r, self.pitch_write, self.pitch_phase, win);
                let h2l = Self::read_pitch_dual(&self.pitch_l, self.pitch_write, self.pitch_phase2, win);
                let h2r = Self::read_pitch_dual(&self.pitch_r, self.pitch_write, self.pitch_phase2, win);
                self.pitch_write = (self.pitch_write + 1) & PITCH_BUF_MASK;
                let bal = cfg.p2.clamp(0.0, 1.0);
                let hl = h1l * (1.0 - bal * 0.6) + h2l * bal * 0.7;
                let hr = h1r * (1.0 - bal * 0.6) + h2r * bal * 0.7;
                let mix = cfg.p1.clamp(0.0, 1.0);
                let lvl = cfg.p3.clamp(0.0, 1.5) * 1.15;
                ((l + hl * mix * 0.75) * lvl, (r + hr * mix * 0.75) * lvl)
            }

            FxType::SlowGear => {
                let peak = l.abs().max(r.abs());
                let thresh = 0.005 + cfg.main.clamp(0.0, 1.0) * 0.12;
                let rise = 0.0002 + (1.0 - cfg.p1.clamp(0.0, 1.0)) * 0.006;
                let target = if peak > thresh { 1.0 } else { 0.0 };
                let coeff = if target > self.swell_gain { rise } else { 0.003 };
                self.swell_gain += coeff * (target - self.swell_gain);
                let mix = cfg.p2.clamp(0.0, 1.0);
                let lvl = cfg.p3.clamp(0.0, 1.5) * 1.15;
                let g = 1.0 - mix + self.swell_gain * mix;
                (l * g * lvl, r * g * lvl)
            }

            FxType::Robot | FxType::Electric => {
                let midi = 36.0 + cfg.main.clamp(0.0, 1.0) * 36.0;
                let freq = 440.0 * 2.0_f32.powf((midi.round() - 69.0) / 12.0);
                self.carrier_phase = (self.carrier_phase + freq / sr).fract();
                let carrier = if cfg.fx_type == FxType::Robot {
                    (self.carrier_phase * TAU).sin()
                } else {
                    if self.carrier_phase < 0.5 { 0.85 } else { -0.85 }
                };
                let (rl, rr) = (l * carrier * 1.35, r * carrier * 1.35);
                let tone_hz = 600.0 + cfg.p2.clamp(0.0, 1.0) * 6000.0;
                let a = (2.0 * PI * tone_hz / sr).clamp(0.02, 0.85);
                self.lp_l += a * (rl - self.lp_l);
                self.lp_r += a * (rr - self.lp_r);
                let mix = cfg.p1.clamp(0.0, 1.0);
                let lvl = cfg.p3.clamp(0.0, 1.5) * 1.15;
                ((l * (1.0 - mix) + self.lp_l * mix) * lvl, (r * (1.0 - mix) + self.lp_r * mix) * lvl)
            }

            FxType::Vocoder | FxType::OscillatorVocoder | FxType::OscillatorBot => {
                let midi = 36.0 + cfg.main.clamp(0.0, 1.0) * 32.0;
                let f0 = 440.0 * 2.0_f32.powf((midi.round() - 69.0) / 12.0);
                self.carrier_phase = (self.carrier_phase + f0 / sr).fract();
                let raw_car = match cfg.fx_type {
                    FxType::OscillatorVocoder => {
                        let saw = self.carrier_phase * 2.0 - 1.0;
                        let sq = if self.carrier_phase < 0.5 { 1.0 } else { -1.0 };
                        saw * (1.0 - cfg.p1) + sq * cfg.p1
                    }
                    FxType::OscillatorBot => (self.carrier_phase * TAU).sin() * 0.6 + (self.carrier_phase * 2.0 - 1.0) * 0.4,
                    _ => self.carrier_phase * 2.0 - 1.0,
                };
                let mono = (l + r) * 0.5;
                let freqs = [280.0_f32, 680.0, 1450.0, 2900.0];
                let mut voc_sum = 0.0_f32;
                for b in 0..4 {
                    let g = (PI * freqs[b] / sr).tan();
                    let (_, m_bp, _) = Self::svf_step(mono, g, 0.45, &mut self.voc_ic1[b], &mut self.voc_ic2[b]);
                    let e_in = m_bp.abs();
                    self.voc_env[b] += (if e_in > self.voc_env[b] { 0.04 } else { 0.002 }) * (e_in - self.voc_env[b]);
                    let (_, c_bp, _) = Self::svf_step(raw_car, g, 0.45, &mut self.voc_car_ic1[b], &mut self.voc_car_ic2[b]);
                    voc_sum += c_bp * self.voc_env[b] * 4.0;
                }
                let mix = cfg.p2.clamp(0.0, 1.0);
                let lvl = cfg.p3.clamp(0.0, 1.5) * 1.15;
                ((l * (1.0 - mix) + voc_sum * mix) * lvl, (r * (1.0 - mix) + voc_sum * mix) * lvl)
            }

            FxType::AutoRiff => {
                self.pitch_l[self.pitch_write] = l;
                self.pitch_r[self.pitch_write] = r;
                let bps = bpm.clamp(40.0, 240.0) / 60.0;
                let mult = match (cfg.main * 3.99) as usize { 0 => 1.0, 1 => 2.0, 2 => 4.0, _ => 8.0 };
                self.lfo_phase = (self.lfo_phase + bps * mult / sr).fract();
                let step = (self.lfo_phase * 4.0) as usize;
                let pats: [[f32; 4]; 3] = [
                    [0.0, 4.0, 7.0, 12.0],
                    [0.0, 3.0, 7.0, 10.0],
                    [0.0, 7.0, -5.0, 12.0],
                ];
                let semi = pats[((cfg.p1 * 2.99) as usize).min(2)][step.min(3)];
                let ratio = 2.0_f32.powf(semi / 12.0);
                let win = 0.035 * sr;
                self.pitch_phase = (self.pitch_phase + (1.0 - ratio) / win).rem_euclid(1.0);
                let wl = Self::read_pitch_dual(&self.pitch_l, self.pitch_write, self.pitch_phase, win);
                let wr = Self::read_pitch_dual(&self.pitch_r, self.pitch_write, self.pitch_phase, win);
                self.pitch_write = (self.pitch_write + 1) & PITCH_BUF_MASK;
                let mix = cfg.p2.clamp(0.0, 1.0);
                let lvl = cfg.p3.clamp(0.0, 1.5) * 1.15;
                ((l * (1.0 - mix) + wl * mix) * lvl, (r * (1.0 - mix) + wr * mix) * lvl)
            }

            // ── DYNAMICS, TONE & AMP ────────────────────────────────────
            FxType::Gate => {
                let peak = l.abs().max(r.abs());
                let att = 0.05 + cfg.p2.clamp(0.0, 1.0) * 0.35;
                let rel = 0.0005 + (1.0 - cfg.p1.clamp(0.0, 1.0)) * 0.015;
                self.env += (if peak > self.env { att } else { rel }) * (peak - self.env);
                let thresh = 0.002 + cfg.main.clamp(0.0, 1.0) * 0.14;
                let target = if self.env >= thresh { 1.0 } else { (self.env / thresh.max(0.001)).powi(2) };
                self.gate_gain += (if target > self.gate_gain { 0.12 } else { 0.004 }) * (target - self.gate_gain);
                let lvl = cfg.p3.clamp(0.0, 1.5);
                (l * self.gate_gain * lvl, r * self.gate_gain * lvl)
            }

            FxType::Comp | FxType::Sustainer => {
                let peak = l.abs().max(r.abs());
                let att = if cfg.fx_type == FxType::Sustainer { 0.04 } else { 0.02 + (1.0 - cfg.p1) * 0.18 };
                let rel = if cfg.fx_type == FxType::Sustainer { 0.0004 + (1.0 - cfg.p1) * 0.004 } else { 0.0012 };
                self.comp_env += (if peak > self.comp_env { att } else { rel }) * (peak - self.comp_env);
                let amt = cfg.main.clamp(0.0, 1.0);
                let thresh = 0.55 - amt * 0.44;
                let gain = if self.comp_env > thresh {
                    let over = self.comp_env / thresh.max(0.01);
                    let ratio = 1.0 + amt * (if cfg.fx_type == FxType::Sustainer { 10.0 } else { 6.0 });
                    over.powf(1.0 / ratio - 1.0).clamp(0.10, 1.0)
                } else {
                    1.0
                };
                let makeup = 1.0 + cfg.p2.clamp(0.0, 1.0) * 1.1;
                let mix = cfg.p3.clamp(0.0, 1.0);
                (l * (1.0 - mix) + l * gain * makeup * mix, r * (1.0 - mix) + r * gain * makeup * mix)
            }

            FxType::Distortion | FxType::PreAmp => {
                let drv = cfg.main.clamp(0.0, 1.0);
                let amount = 1.0 + drv * (if cfg.fx_type == FxType::PreAmp { 5.0 } else { 10.0 });
                let norm = 1.0 / amount.tanh();
                let (dl, dr) = ((l * amount).tanh() * norm, (r * amount).tanh() * norm);
                let tone_hz = 800.0 + cfg.p1.clamp(0.0, 1.0) * 10000.0;
                let a = (2.0 * PI * tone_hz / sr).clamp(0.02, 0.9);
                self.lp_l += a * (dl - self.lp_l);
                self.lp_r += a * (dr - self.lp_r);
                let mix = cfg.p2.clamp(0.0, 1.0);
                let lvl = cfg.p3.clamp(0.0, 1.5) * 1.15;
                ((l * (1.0 - mix) + self.lp_l * mix) * lvl, (r * (1.0 - mix) + self.lp_r * mix) * lvl)
            }

            FxType::GuitarAmp => {
                let peak = l.abs().max(r.abs());
                self.gtr_env += (if peak > self.gtr_env { 0.08 } else { 0.0008 }) * (peak - self.gtr_env);
                let open_thr = 0.006 + cfg.p2.clamp(0.0, 1.0) * 0.06;
                let close_thr = open_thr * 0.55;
                let gt = if self.gtr_env >= open_thr { 1.0 } else if self.gtr_env <= close_thr { 0.0 } else { self.gtr_gate };
                self.gtr_gate += (if gt > self.gtr_gate { 0.09 } else { 0.0025 }) * (gt - self.gtr_gate);
                let hp_alpha = ((1.0 / (2.0 * PI * 140.0)) / (1.0 / (2.0 * PI * 140.0) + 1.0 / sr)).clamp(0.01, 0.998);
                let tight_l = hp_alpha * (self.gtr_hp_l + l - self.gtr_hp_prev_l);
                let tight_r = hp_alpha * (self.gtr_hp_r + r - self.gtr_hp_prev_r);
                self.gtr_hp_l = tight_l;
                self.gtr_hp_r = tight_r;
                self.gtr_hp_prev_l = l;
                self.gtr_hp_prev_r = r;
                let drive = 2.2 + cfg.main.clamp(0.0, 1.0) * 14.0;
                let bias = 0.14_f32;
                let norm = (self.gtr_env * 2.2).clamp(0.0, 1.0) * self.gtr_gate * 0.95;
                let amp_l = ((tight_l * drive + bias).tanh() - bias.tanh()) * norm;
                let amp_r = ((tight_r * drive + bias).tanh() - bias.tanh()) * norm;
                let mid_g = (PI * 1350.0 / sr).tan();
                let (_, bp_l, _) = Self::svf_step(amp_l, mid_g, 0.85, &mut self.gtr_mid_ic1_l, &mut self.gtr_mid_ic2_l);
                let (_, bp_r, _) = Self::svf_step(amp_r, mid_g, 0.85, &mut self.gtr_mid_ic1_r, &mut self.gtr_mid_ic2_r);
                let cab_a = (2.0 * PI * (1600.0 + cfg.p1 * 2600.0) / sr).clamp(0.02, 0.8);
                self.gtr_cab1_l += cab_a * ((amp_l * 0.65 + bp_l * 0.85) - self.gtr_cab1_l);
                self.gtr_cab1_r += cab_a * ((amp_r * 0.65 + bp_r * 0.85) - self.gtr_cab1_r);
                self.gtr_cab2_l += cab_a * (self.gtr_cab1_l - self.gtr_cab2_l);
                self.gtr_cab2_r += cab_a * (self.gtr_cab1_r - self.gtr_cab2_r);
                let mix = cfg.p3.clamp(0.0, 1.0);
                (l * (1.0 - mix) + self.gtr_cab2_l * mix, r * (1.0 - mix) + self.gtr_cab2_r * mix)
            }

            FxType::Radio => {
                let fc = 650.0 + cfg.main.clamp(0.0, 1.0) * 1800.0;
                let g = (PI * fc / sr).tan();
                let (_, bp_l, _) = Self::svf_step(l, g, 0.55, &mut self.svf_ic1_l, &mut self.svf_ic2_l);
                let (_, bp_r, _) = Self::svf_step(r, g, 0.55, &mut self.svf_ic1_r, &mut self.svf_ic2_r);
                let grit = 1.0 + cfg.p1.clamp(0.0, 1.0) * 5.0;
                let hiss = self.next_noise() * cfg.p2.clamp(0.0, 1.0) * 0.04;
                let wl = (bp_l * grit).tanh() * 1.15 + hiss;
                let wr = (bp_r * grit).tanh() * 1.15 + hiss;
                let mix = cfg.p3.clamp(0.0, 1.0);
                (l * (1.0 - mix) + wl * mix, r * (1.0 - mix) + wr * mix)
            }

            // ── SPATIAL & TIME-BASED ────────────────────────────────────
            FxType::Delay | FxType::PanningDelay | FxType::TapeEcho | FxType::ModulatingDelay => {
                let base_ms = 40.0 + cfg.p1.clamp(0.0, 1.0) * 920.0;
                let mut d_ms = base_ms;
                if matches!(cfg.fx_type, FxType::TapeEcho | FxType::ModulatingDelay) {
                    let rate = if cfg.fx_type == FxType::TapeEcho { 0.7 } else { 1.4 };
                    self.lfo_phase = (self.lfo_phase + rate / sr).fract();
                    d_ms += (self.lfo_phase * TAU).sin() * cfg.p3 * (if cfg.fx_type == FxType::TapeEcho { 6.0 } else { 12.0 });
                }
                let d_smp = (d_ms * 0.001 * sr).clamp(1.0, (MAX_DELAY_SAMPLES - 2) as f32);
                let dl = Self::read_ring_linear(&self.delay_l, self.delay_write, d_smp);
                let dr = Self::read_ring_linear(&self.delay_r, self.delay_write, d_smp);
                let tone_hz = match cfg.fx_type {
                    FxType::TapeEcho => 2800.0,
                    FxType::ModulatingDelay => 7500.0,
                    _ => 600.0 + cfg.p3 * 11000.0,
                };
                let a = (2.0 * PI * tone_hz / sr).clamp(0.02, 0.9);
                self.lp_l += a * (dl - self.lp_l);
                self.lp_r += a * (dr - self.lp_r);
                let fb = cfg.p2.clamp(0.0, 0.88);
                let (in_dl, in_dr) = if cfg.fx_type == FxType::PanningDelay {
                    (l + self.lp_r * fb, self.lp_l * fb)
                } else {
                    (l + self.lp_r * fb, r + self.lp_l * fb)
                };
                self.delay_l[self.delay_write] = in_dl.tanh();
                self.delay_r[self.delay_write] = in_dr.tanh();
                self.delay_write = (self.delay_write + 1) % MAX_DELAY_SAMPLES;
                let mix = cfg.main.clamp(0.0, 1.0);
                (l * (1.0 - mix * 0.45) + self.lp_l * mix, r * (1.0 - mix * 0.45) + self.lp_r * mix)
            }

            FxType::GranularDelay => {
                // Two overlapping Hann-windowed grains (50% offset) for smooth shimmer with no silence dips
                let grain_len = ((0.02 + cfg.p1.clamp(0.0, 1.0) * 0.14) * sr).max(64.0);
                let inc = 1.0 / grain_len;
                let prev_p = self.grain_phase;
                self.grain_phase = (self.grain_phase + inc).fract();
                if self.grain_phase < prev_p {
                    let r0 = self.next_noise() * 0.5 + 0.5;
                    self.grain_offset = (0.03 + r0 * cfg.p3.clamp(0.05, 1.0) * 0.65) * sr;
                }
                let p0 = self.grain_phase;
                let p1 = (p0 + 0.5).fract();
                let w0 = 0.5 * (1.0 - (TAU * p0).cos());
                let w1 = 0.5 * (1.0 - (TAU * p1).cos());
                let d1 = (self.grain_offset * 0.7 + 0.02 * sr).clamp(32.0, (MAX_DELAY_SAMPLES - 4) as f32);
                let gl = Self::read_ring_linear(&self.delay_l, self.delay_write, self.grain_offset) * w0
                    + Self::read_ring_linear(&self.delay_l, self.delay_write, d1) * w1;
                let gr = Self::read_ring_linear(&self.delay_r, self.delay_write, self.grain_offset) * w0
                    + Self::read_ring_linear(&self.delay_r, self.delay_write, d1) * w1;
                let fb = cfg.p2.clamp(0.0, 0.80);
                self.delay_l[self.delay_write] = (l + gl * fb).tanh();
                self.delay_r[self.delay_write] = (r + gr * fb).tanh();
                self.delay_write = (self.delay_write + 1) % MAX_DELAY_SAMPLES;
                let mix = cfg.main.clamp(0.0, 1.0);
                (l * (1.0 - mix * 0.45) + gl * mix, r * (1.0 - mix * 0.45) + gr * mix)
            }

            FxType::ReverseDelay => {
                let chunk = ((0.12 + cfg.p1.clamp(0.0, 1.0) * 0.65) * sr).round() as usize;
                let chunk = chunk.clamp(256, MAX_DELAY_SAMPLES - 64);
                self.delay_rev_pos = (self.delay_rev_pos + 1) % chunk;
                let d = (chunk - self.delay_rev_pos) as f32;
                let win = (PI * self.delay_rev_pos as f32 / chunk as f32).sin();
                let rl = Self::read_ring_linear(&self.delay_l, self.delay_write, d) * win;
                let rr = Self::read_ring_linear(&self.delay_r, self.delay_write, d) * win;
                let fb = cfg.p2.clamp(0.0, 0.78);
                self.delay_l[self.delay_write] = (l + rl * fb).clamp(-2.0, 2.0);
                self.delay_r[self.delay_write] = (r + rr * fb).clamp(-2.0, 2.0);
                self.delay_write = (self.delay_write + 1) % MAX_DELAY_SAMPLES;
                let mix = cfg.main.clamp(0.0, 1.0);
                (l * (1.0 - mix * 0.45) + rl * mix, r * (1.0 - mix * 0.45) + rr * mix)
            }

            FxType::Reverb | FxType::GateReverb | FxType::ReverseReverb => {
                let room = 0.70 + cfg.p1.clamp(0.0, 1.0) * 0.27;
                let damp = if cfg.fx_type == FxType::GateReverb {
                    0.35
                } else {
                    0.15 + cfg.p2.clamp(0.0, 1.0) * 0.60
                };
                let (mut rl, mut rr) = self.run_reverb(l, r, room, damp);
                if cfg.fx_type == FxType::GateReverb {
                    let peak = l.abs().max(r.abs());
                    self.env += (if peak > self.env { 0.1 } else { 0.002 }) * (peak - self.env);
                    let thr = 0.01 + cfg.p2.clamp(0.0, 1.0) * 0.12;
                    let target = if self.env >= thr { 1.0 } else { 0.0 };
                    let coeff = if target > self.gate_gain { 0.04 } else { 0.003 };
                    self.gate_gain += coeff * (target - self.gate_gain);
                    rl *= self.gate_gain;
                    rr *= self.gate_gain;
                } else if cfg.fx_type == FxType::ReverseReverb {
                    self.lfo_phase = (self.lfo_phase + 1.8 / sr).fract();
                    let swell = self.lfo_phase.powi(2);
                    rl *= swell * 1.4;
                    rr *= swell * 1.4;
                }
                let mix = cfg.main.clamp(0.0, 1.0);
                let lvl = cfg.p3.clamp(0.0, 1.5) * 1.15;
                ((l * (1.0 - mix * 0.45) + rl * mix) * lvl, (r * (1.0 - mix * 0.45) + rr * mix) * lvl)
            }

            // ── RHYTHMIC, GLITCH & TRACK-ONLY ───────────────────────────
            FxType::AutoPan => {
                let bps = bpm.clamp(40.0, 240.0) / 60.0;
                let rate = bps * (0.25 + cfg.main.clamp(0.0, 1.0) * 4.0);
                self.lfo_phase = (self.lfo_phase + rate / sr).fract();
                let raw = (self.lfo_phase * TAU).sin();
                let shape = 1.0 + cfg.p2.clamp(0.0, 1.0) * 6.0;
                let shaped = (raw * shape).tanh() / shape.tanh();
                let s = shaped * cfg.p1.clamp(0.0, 1.0);
                let lvl = cfg.p3.clamp(0.0, 1.5) * 1.15;
                (l * (0.5 - s * 0.5) * 1.4 * lvl, r * (0.5 + s * 0.5) * 1.4 * lvl)
            }

            FxType::ManualPan => {
                let pan = cfg.main.clamp(0.0, 1.0) * 2.0 - 1.0;
                let width = cfg.p1.clamp(0.0, 1.0);
                let mid = (l + r) * 0.5;
                let wl = (mid + (l - mid) * width) * (1.0 - pan.max(0.0));
                let wr = (mid + (r - mid) * width) * (1.0 + pan.min(0.0));
                let mix = cfg.p2.clamp(0.0, 1.0);
                let lvl = cfg.p3.clamp(0.0, 1.5) * 1.15;
                ((l * (1.0 - mix) + wl * mix) * lvl, (r * (1.0 - mix) + wr * mix) * lvl)
            }

            FxType::Tremolo => {
                let bps = bpm.clamp(40.0, 240.0) / 60.0;
                let rate = bps * (0.5 + cfg.main.clamp(0.0, 1.0) * 6.0);
                self.lfo_phase = (self.lfo_phase + rate / sr).fract();
                let raw = (self.lfo_phase * TAU).sin();
                let shape = 1.0 + cfg.p2.clamp(0.0, 1.0) * 6.0;
                let lfo = ((raw * shape).tanh() / shape.tanh()) * 0.5 + 0.5;
                let g = 1.0 - cfg.p1.clamp(0.0, 1.0) * (1.0 - lfo);
                let lvl = cfg.p3.clamp(0.0, 1.5) * 1.15;
                (l * g * lvl, r * g * lvl)
            }

            FxType::Slicer | FxType::StepSlicer => {
                let bps = bpm.clamp(40.0, 240.0) / 60.0;
                let mult = match (cfg.main * 3.99) as usize { 0 => 1.0, 1 => 2.0, 2 => 4.0, _ => 8.0 };
                self.slicer_phase = (self.slicer_phase + bps * mult / sr).fract();
                let active = if cfg.fx_type == FxType::StepSlicer {
                    let step = (self.slicer_phase * 8.0) as usize;
                    let mask: u8 = match (cfg.p2 * 3.99) as usize {
                        0 => 0b1010_1101,
                        1 => 0b1101_0110,
                        2 => 0b1001_1011,
                        _ => 0b1110_1001,
                    };
                    (mask >> (step.min(7))) & 1 == 1
                } else {
                    match (cfg.p2 * 3.99) as usize {
                        0 => self.slicer_phase < cfg.p3.clamp(0.15, 0.9),
                        1 => self.slicer_phase < 0.35 || (self.slicer_phase > 0.5 && self.slicer_phase < 0.8),
                        2 => self.slicer_phase < 0.25 || (self.slicer_phase > 0.625 && self.slicer_phase < 0.9),
                        _ => (self.slicer_phase * 3.0).fract() < cfg.p3.clamp(0.2, 0.85),
                    }
                };
                let target = if active { 1.0 } else { 1.0 - cfg.p1.clamp(0.0, 1.0) };
                let smooth = if cfg.fx_type == FxType::StepSlicer {
                    0.08 - cfg.p3.clamp(0.0, 1.0) * 0.075
                } else {
                    0.03
                };
                self.slicer_gain += smooth * (target - self.slicer_gain);
                (l * self.slicer_gain, r * self.slicer_gain)
            }

            FxType::BeatRepeat | FxType::Roll | FxType::BeatShift | FxType::BeatScatter => {
                let spb = (60.0 / bpm.clamp(40.0, 240.0)) * sr;
                let div = match (cfg.main * 4.99) as usize { 0 => 2.0, 1 => 1.0, 2 => 0.5, 3 => 0.25, _ => 0.125 };
                if !self.repeat_active {
                    let len = (spb * div).round().clamp(128.0, (REPEAT_BUF_LEN - 2) as f32) as usize;
                    self.repeat_len = len;
                    self.repeat_start = (self.repeat_write + REPEAT_BUF_LEN - len) % REPEAT_BUF_LEN;
                    self.repeat_pos = 0;
                    self.scatter_step = 0;
                    self.repeat_active = true;
                }
                let len = self.repeat_len.max(1);
                let idx = match cfg.fx_type {
                    FxType::BeatShift => {
                        let shift = ((len as f32) * cfg.p1.clamp(0.0, 0.95)) as usize;
                        (self.repeat_start + ((self.repeat_pos + shift) % len)) % REPEAT_BUF_LEN
                    }
                    FxType::BeatScatter => {
                        let slice_len = (len / 4).max(1);
                        let step = (self.repeat_pos / slice_len).min(3);
                        let order: [usize; 4] = match (cfg.p1 * 3.99) as usize {
                            0 => [0, 2, 1, 3],
                            1 => [3, 2, 1, 0],
                            2 => [1, 3, 0, 2],
                            _ => [0, 0, 2, 1],
                        };
                        let mapped = order[step] * slice_len + (self.repeat_pos % slice_len);
                        (self.repeat_start + (mapped % len)) % REPEAT_BUF_LEN
                    }
                    _ => (self.repeat_start + self.repeat_pos) % REPEAT_BUF_LEN,
                };
                let rl = self.repeat_l[idx];
                let rr = self.repeat_r[idx];
                let gate = match cfg.fx_type {
                    FxType::BeatRepeat | FxType::Roll => {
                        let active_len = ((len as f32) * cfg.p1.clamp(0.15, 1.0)).round() as usize;
                        if self.repeat_pos < active_len { 1.0 } else { 0.0 }
                    }
                    FxType::BeatScatter => {
                        let slice_len = (len / 4).max(1);
                        let active_slice = ((slice_len as f32) * cfg.p3.clamp(0.2, 1.0)).round() as usize;
                        if (self.repeat_pos % slice_len) < active_slice { 1.0 } else { 0.0 }
                    }
                    _ => 1.0,
                };
                // Gently regenerate live input if FDBK > 0 on BeatRepeat/Roll
                if matches!(cfg.fx_type, FxType::BeatRepeat | FxType::Roll) {
                    let fb = cfg.p3.clamp(0.0, 0.8);
                    if fb > 0.01 {
                        self.repeat_l[idx] = (rl * (1.0 - fb * 0.12) + l * fb * 0.12).clamp(-1.5, 1.5);
                        self.repeat_r[idx] = (rr * (1.0 - fb * 0.12) + r * fb * 0.12).clamp(-1.5, 1.5);
                    }
                }
                self.repeat_pos = (self.repeat_pos + 1) % len;
                let mix = cfg.p2.clamp(0.0, 1.0);
                let lvl = if cfg.fx_type == FxType::BeatShift { cfg.p3.clamp(0.0, 1.5) * 1.15 } else { 1.0 };
                (
                    (l * (1.0 - mix) + rl * gate * mix) * lvl,
                    (r * (1.0 - mix) + rr * gate * mix) * lvl,
                )
            }

            FxType::VinylFlick | FxType::Warp | FxType::Twist => {
                if !self.vinyl_active {
                    self.vinyl_active = true;
                    self.vinyl_delay = 2.0;
                    self.vinyl_speed = 1.0;
                }
                let mut wob = 0.0_f32;
                let (target_speed, rate) = match cfg.fx_type {
                    FxType::VinylFlick => {
                        self.lfo_phase = (self.lfo_phase + 5.5 / sr).fract();
                        wob = (self.lfo_phase * TAU).sin() * cfg.p3.clamp(0.0, 1.0) * 35.0;
                        (-0.35 * cfg.main, 0.00015 + cfg.p1 * 0.0012)
                    }
                    FxType::Warp => {
                        self.lfo_phase = (self.lfo_phase + (0.4 + cfg.p1 * 3.0) / sr).fract();
                        (1.0 + (self.lfo_phase * TAU).sin() * cfg.main * 0.65, 0.002)
                    }
                    _ => {
                        self.lfo_phase = (self.lfo_phase + (0.25 + cfg.p1 * 2.5) / sr).fract();
                        (0.25 + self.lfo_phase * cfg.main * 1.4, 0.0015)
                    }
                };
                self.vinyl_speed += rate * (target_speed - self.vinyl_speed);
                self.vinyl_delay = (self.vinyl_delay + (1.0 - self.vinyl_speed)).clamp(0.0, (VINYL_BUF_LEN - 64) as f32);
                let d = (self.vinyl_delay + wob).clamp(0.0, (VINYL_BUF_LEN - 4) as f32);
                let wl = Self::read_ring_linear(&self.vinyl_l, self.vinyl_write, d);
                let wr = Self::read_ring_linear(&self.vinyl_r, self.vinyl_write, d);
                let mix = cfg.p2.clamp(0.0, 1.0);
                (l * (1.0 - mix) + wl * mix, r * (1.0 - mix) + wr * mix)
            }

            FxType::Freeze => {
                if !self.repeat_active {
                    let len = ((0.06 + cfg.p1.clamp(0.0, 1.0) * 0.35) * sr).round() as usize;
                    self.repeat_len = len.clamp(256, REPEAT_BUF_LEN - 64);
                    self.repeat_start = (self.repeat_write + REPEAT_BUF_LEN - self.repeat_len) % REPEAT_BUF_LEN;
                    self.repeat_pos = 0;
                    self.repeat_active = true;
                }
                let len = self.repeat_len.max(1);
                let idx = (self.repeat_start + self.repeat_pos) % REPEAT_BUF_LEN;
                let win = (PI * self.repeat_pos as f32 / len as f32).sin().sqrt();
                let fl = self.repeat_l[idx] * win;
                let fr = self.repeat_r[idx] * win;
                self.repeat_pos = (self.repeat_pos + 1) % len;
                let (rl, rr) = self.run_reverb(fl, fr, 0.90, 0.30);
                let sh = cfg.p2.clamp(0.0, 1.0);
                let wl = fl * (1.0 - sh * 0.5) + rl * sh;
                let wr = fr * (1.0 - sh * 0.5) + rr * sh;
                let mix = cfg.main.clamp(0.0, 1.0);
                let lvl = cfg.p3.clamp(0.0, 1.5) * 1.15;
                ((l * (1.0 - mix * 0.65) + wl * mix) * lvl, (r * (1.0 - mix * 0.65) + wr * mix) * lvl)
            }
        };

        if !is_frozen_repeat {
            self.repeat_write = (self.repeat_write + 1) % REPEAT_BUF_LEN;
        }
        self.vinyl_write = (self.vinyl_write + 1) % VINYL_BUF_LEN;
        out
    }
}

/// 4-slot serial FX rack (`A -> B -> C -> D`).
pub struct FxRackDsp {
    pub slots: [FxSlotDsp; FX_SLOTS_PER_BANK],
}

impl FxRackDsp {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            slots: [
                FxSlotDsp::new(sample_rate),
                FxSlotDsp::new(sample_rate),
                FxSlotDsp::new(sample_rate),
                FxSlotDsp::new(sample_rate),
            ],
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        for s in &mut self.slots {
            s.set_sample_rate(sample_rate);
        }
    }

    #[allow(dead_code)]
    pub fn clear(&mut self) {
        for s in &mut self.slots {
            s.clear();
        }
    }

    #[inline]
    pub fn process(&mut self, mut l: f32, mut r: f32, bpm: f32, cfg: &FxRackConfig) -> (f32, f32) {
        let active = cfg.active_slots();
        for i in 0..FX_SLOTS_PER_BANK {
            (l, r) = self.slots[i].process(l, r, bpm, &active[i]);
        }
        (l, r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bypass_rack_is_bit_exact() {
        let mut rack = FxRackDsp::new(48000.0);
        let cfg = FxRackConfig::default_input();
        let (l, r) = rack.process(0.1234, -0.5678, 120.0, &cfg);
        assert_eq!(l, 0.1234);
        assert_eq!(r, -0.5678);
    }

    #[test]
    fn fx_catalog_counts_match_rc505_mkii_plus_bonuses() {
        let input_count = FxType::available_for(FxTarget::Input)
            .filter(|&&ft| ft != FxType::Bypass)
            .count();
        let track_count = FxType::available_for(FxTarget::Track)
            .filter(|&&ft| ft != FxType::Bypass)
            .count();
        assert_eq!(input_count, 51, "49 RC-505mkII + Gate + GTR = 51 Input FX");
        assert_eq!(track_count, 55, "53 RC-505mkII + Gate + GTR = 55 Track FX");
    }

    #[test]
    fn guitar_amp_stays_silent_on_room_noise_and_finite_on_voice() {
        let mut slot = FxSlotDsp::new(48000.0);
        let mut cfg = FxSlotConfig::new(FxType::GuitarAmp, FxTriggerMode::Toggle);
        cfg.enabled = true;
        cfg.main = 0.9;
        cfg.p3 = 1.0;

        let mut noise_peak = 0.0_f32;
        for n in 0..4800 {
            let x = if n % 2 == 0 { 0.0008 } else { -0.0008 };
            let (yl, yr) = slot.process(x, x, 120.0, &cfg);
            noise_peak = noise_peak.max(yl.abs()).max(yr.abs());
        }
        assert!(noise_peak < 0.01, "GuitarAmp should gate quiet hiss, got {noise_peak}");

        let mut sig_peak = 0.0_f32;
        for n in 0..9600 {
            let x = (n as f32 * TAU * 180.0 / 48000.0).sin() * 0.35;
            let (yl, yr) = slot.process(x, x, 120.0, &cfg);
            assert!(yl.is_finite() && yr.is_finite());
            sig_peak = sig_peak.max(yl.abs()).max(yr.abs());
        }
        assert!(sig_peak > 0.15 && sig_peak < 1.8, "GuitarAmp peak out of range: {sig_peak}");
    }

    #[test]
    fn phaser_sweeps_audible_notches() {
        let sr = 48000.0;
        let mut slot = FxSlotDsp::new(sr);
        let mut cfg = FxSlotConfig::new(FxType::Phaser, FxTriggerMode::Toggle);
        cfg.enabled = true;
        cfg.main = 0.25; // ~1.35 Hz sweep
        cfg.p1 = 1.0;  // full depth (220 Hz .. 2600 Hz)
        cfg.p2 = 0.5;  // audible feedback
        cfg.p3 = 1.0;  // full wet/dry comb

        // Feed a 1 kHz sine across a full sweep (~1s) and check windowed RMS swings sharply
        let win = 480; // 10 ms
        let mut min_rms = f32::MAX;
        let mut max_rms = 0.0_f32;
        let mut stereo_diff = 0.0_f32;
        let mut acc_l = 0.0_f32;
        let mut n_in_win = 0usize;

        for n in 0..48000 {
            let x = (n as f32 * TAU * 1000.0 / sr).sin() * 0.4;
            let (yl, yr) = slot.process(x, x, 120.0, &cfg);
            assert!(yl.is_finite() && yr.is_finite());
            if n >= 2400 {
                stereo_diff = stereo_diff.max((yl - yr).abs());
                acc_l += yl * yl;
                n_in_win += 1;
                if n_in_win == win {
                    let rms = (acc_l / win as f32).sqrt();
                    min_rms = min_rms.min(rms);
                    max_rms = max_rms.max(rms);
                    acc_l = 0.0;
                    n_in_win = 0;
                }
            }
        }
        let ratio = max_rms / min_rms.max(1e-6);
        assert!(
            ratio > 3.0,
            "Expected audible sweeping notch at 1 kHz (ratio > 3.0), got {ratio:.2} (min={min_rms:.4}, max={max_rms:.4})"
        );
        assert!(
            stereo_diff > 0.05,
            "Expected stereo LFO offset between L and R, got max diff={stereo_diff:.4}"
        );
    }

    #[test]
    fn beat_repeat_scatter_and_freeze_actually_hold_audio_during_silence() {
        for &fx_type in &[FxType::BeatRepeat, FxType::Roll, FxType::BeatScatter, FxType::Freeze] {
            let sr = 48000.0;
            let mut slot = FxSlotDsp::new(sr);
            let mut cfg = FxSlotConfig::new(fx_type, FxTriggerMode::Momentary);
            cfg.enabled = false;
            cfg.main = 0.75; // quick 1/16 repeat / strong freeze mix
            if fx_type != FxType::Freeze {
                cfg.p2 = 1.0; // full wet
                cfg.p3 = 0.0; // pure frozen repeat (no regen fade)
            }

            // Fill 0.5s of audible tone while bypassed
            for n in 0..24000 {
                let x = (n as f32 * TAU * 440.0 / sr).sin() * 0.4;
                slot.process(x, x, 120.0, &cfg);
            }

            // Engage effect and feed 1.0s of pure silence — output MUST keep repeating/sustaining!
            cfg.enabled = true;
            let mut late_energy = 0.0_f32;
            for n in 0..48000 {
                let (yl, yr) = slot.process(0.0, 0.0, 120.0, &cfg);
                assert!(yl.is_finite() && yr.is_finite());
                if n >= 36000 {
                    late_energy += yl * yl + yr * yr;
                }
            }
            assert!(
                late_energy > 50.0,
                "Expected {:?} to keep repeating/freezing audio during silence, got late_energy={late_energy:.2}",
                fx_type
            );
        }
    }

    #[test]
    fn vinyl_flick_wobble_knob_changes_output() {
        let sr = 48000.0;
        let run_with_wob = |wob: f32| -> Vec<f32> {
            let mut slot = FxSlotDsp::new(sr);
            let mut cfg = FxSlotConfig::new(FxType::VinylFlick, FxTriggerMode::Momentary);
            cfg.enabled = false;
            cfg.main = 0.65;
            cfg.p2 = 1.0;
            cfg.p3 = wob;
            for n in 0..12000 {
                let x = (n as f32 * TAU * 330.0 / sr).sin() * 0.4;
                slot.process(x, x, 120.0, &cfg);
            }
            cfg.enabled = true;
            (0..9600)
                .map(|n| {
                    let x = ((n + 12000) as f32 * TAU * 330.0 / sr).sin() * 0.4;
                    slot.process(x, x, 120.0, &cfg).0
                })
                .collect()
        };
        let dry_wob = run_with_wob(0.0);
        let full_wob = run_with_wob(1.0);
        let max_diff = dry_wob
            .iter()
            .zip(&full_wob)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        assert!(
            max_diff > 0.05,
            "Expected VinylFlick WOB knob to alter output, got max_diff={max_diff:.4}"
        );
    }

    #[test]
    fn gate_reverb_and_delay_feedback_are_smooth_and_bounded() {
        let sr = 48000.0;
        let mut g_slot = FxSlotDsp::new(sr);
        let mut g_cfg = FxSlotConfig::new(FxType::GateReverb, FxTriggerMode::Toggle);
        g_cfg.enabled = true;
        g_cfg.main = 0.9;
        let mut prev = 0.0_f32;
        let mut max_step = 0.0_f32;
        for n in 0..16000 {
            let x = if n < 4000 {
                (n as f32 * TAU * 220.0 / sr).sin() * 0.35
            } else {
                0.0
            };
            let (yl, _) = g_slot.process(x, x, 120.0, &g_cfg);
            if n > 0 {
                max_step = max_step.max((yl - prev).abs());
            }
            prev = yl;
        }
        assert!(max_step < 0.25, "GateReverb click detected: max_step={max_step:.4}");

        let mut d_slot = FxSlotDsp::new(sr);
        let mut d_cfg = FxSlotConfig::new(FxType::Delay, FxTriggerMode::Toggle);
        d_cfg.enabled = true;
        d_cfg.main = 1.0;
        d_cfg.p1 = 0.1;
        d_cfg.p2 = 0.88; // max feedback
        for n in 0..24000 {
            let x = if n < 500 { 0.9 } else { 0.0 };
            let (yl, yr) = d_slot.process(x, x, 120.0, &d_cfg);
            assert!(yl.is_finite() && yr.is_finite() && yl.abs() < 2.5 && yr.abs() < 2.5);
        }
    }

    #[test]
    fn all_rc505_fx_types_run_finite_and_stable() {
        for &fx_type in FxType::ALL {
            let mut slot = FxSlotDsp::new(48000.0);
            let mut cfg = FxSlotConfig::new(fx_type, FxTriggerMode::Toggle);
            cfg.enabled = true;
            for n in 0..2400 {
                let x = (n as f32 * TAU * 220.0 / 48000.0).sin() * 0.3;
                let (yl, yr) = slot.process(x, x * 0.8, 120.0, &cfg);
                assert!(
                    yl.is_finite() && yr.is_finite() && yl.abs() < 12.0 && yr.abs() < 12.0,
                    "FX {:?} unstable at sample {}: ({yl}, {yr})",
                    fx_type,
                    n
                );
            }
        }
    }
}
