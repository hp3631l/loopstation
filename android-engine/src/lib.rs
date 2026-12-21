#[path = "../../src/engine/mod.rs"]
pub mod engine;
#[cfg(target_os = "android")]
mod aaudio;

use engine::dsp::FxSettings;
use engine::track::TrackState;
use engine::{EngineCommand, LooperEngine, PlayMode, TrackCmd};
use jni::objects::{JClass, JFloatArray, JShortArray};
use jni::sys::{jboolean, jfloat, jint, jstring};
use jni::JNIEnv;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

struct TelemetrySnapshot {
    bpm: f32,
    beat: usize,
    in_peak: f32,
    out_peak: f32,
    tracks: Vec<(i32, f32, f32, i32, i32, f32, bool, bool, bool)>,
}

impl Default for TelemetrySnapshot {
    fn default() -> Self {
        Self {
            bpm: 120.0,
            beat: 0,
            in_peak: 0.0,
            out_peak: 0.0,
            tracks: vec![(0, 0.0, 0.0, 0, 0, 0.0, false, false, true); 5],
        }
    }
}

pub(crate) struct AudioEngineState {
    pub(crate) engine: LooperEngine,
    pub(crate) stereo_in: Vec<f32>,
    pub(crate) stereo_out: Vec<f32>,
    in_i16_scratch: Vec<i16>,
    out_i16_scratch: Vec<i16>,
    tel_counter: usize,
}

static ENGINE: OnceLock<Mutex<AudioEngineState>> = OnceLock::new();
#[cfg(target_os = "android")]
static AAUDIO_ENGINE: OnceLock<Mutex<Option<aaudio::FullDuplexAAudio>>> = OnceLock::new();
#[cfg(target_os = "android")]
static AAUDIO_HEAP_STATE: OnceLock<usize> = OnceLock::new();
static CMD_QUEUE: OnceLock<Mutex<Vec<EngineCommand>>> = OnceLock::new();
static INPUT_FX: OnceLock<Mutex<FxSettings>> = OnceLock::new();
static TELEMETRY: OnceLock<Mutex<TelemetrySnapshot>> = OnceLock::new();
static LAST_ERROR: OnceLock<Mutex<String>> = OnceLock::new();
static BLOCKS_PROCESSED: AtomicU64 = AtomicU64::new(0);

fn cmd_queue() -> &'static Mutex<Vec<EngineCommand>> {
    CMD_QUEUE.get_or_init(|| Mutex::new(Vec::with_capacity(64)))
}

fn input_fx_state() -> &'static Mutex<FxSettings> {
    INPUT_FX.get_or_init(|| Mutex::new(FxSettings::default()))
}

fn telemetry_state() -> &'static Mutex<TelemetrySnapshot> {
    TELEMETRY.get_or_init(|| Mutex::new(TelemetrySnapshot::default()))
}

fn set_last_error(msg: String) {
    let lock = LAST_ERROR.get_or_init(|| Mutex::new(String::new()));
    if let Ok(mut g) = lock.lock() {
        *g = msg;
    }
}

fn push_cmd(cmd: EngineCommand) {
    if let Ok(mut q) = cmd_queue().lock() {
        q.push(cmd);
    }
}

fn state_code(s: TrackState) -> i32 {
    match s {
        TrackState::Empty => 0,
        TrackState::WaitingToRec => 1,
        TrackState::Recording => 2,
        TrackState::Playing => 3,
        TrackState::Overdubbing => 4,
        TrackState::WaitingToStop => 5,
        TrackState::Stopped => 6,
    }
}

fn ensure_engine_initialized(sample_rate: f32) -> &'static Mutex<AudioEngineState> {
    ENGINE.get_or_init(|| {
        let sr = sample_rate.max(8000.0);
        Mutex::new(AudioEngineState {
            engine: LooperEngine::new(sr),
            stereo_in: vec![0.0; 2048 * 2],
            stereo_out: vec![0.0; 2048 * 2],
            in_i16_scratch: vec![0; 2048],
            out_i16_scratch: vec![0; 2048 * 2],
            tel_counter: 0,
        })
    })
}

/// Pure DSP step shared by JNI and unit tests.
/// Converts mono `i16` mic samples to stereo `f32`, drains pending commands,
/// runs `LooperEngine::process_block`, writes interleaved stereo `i16` output,
/// and returns the block peak amplitude (`0.0..=1.0`).
pub(crate) fn drain_commands_and_process(state: &mut AudioEngineState, frames: usize) -> f32 {
    let needed = frames * 2;
    if let Ok(mut q) = cmd_queue().try_lock() {
        for cmd in q.drain(..) {
            state.engine.handle_command(cmd);
        }
    }
    state
        .engine
        .process_block(&state.stereo_in[..needed], &mut state.stereo_out[..needed]);

    let mut peak = 0.0_f32;
    for i in 0..needed {
        peak = peak.max(state.stereo_out[i].abs());
    }

    state.tel_counter += frames;
    if state.tel_counter >= 512 {
        state.tel_counter = 0;
        let tel = state.engine.telemetry();
        if let Ok(mut snap) = telemetry_state().try_lock() {
            snap.bpm = tel.bpm;
            snap.beat = tel.current_beat;
            snap.in_peak = tel.input_peak_l.max(tel.input_peak_r);
            snap.out_peak = tel.master_peak_l.max(tel.master_peak_r);
            snap.tracks.clear();
            for t in &tel.tracks {
                snap.tracks.push((
                    state_code(t.state),
                    t.playhead_norm,
                    t.loop_seconds,
                    t.undo_depth as i32,
                    t.redo_depth as i32,
                    t.peak_l.max(t.peak_r),
                    t.reverse,
                    t.one_shot,
                    t.loop_sync,
                ));
            }
        }
    }

    BLOCKS_PROCESSED.fetch_add(1, Ordering::Relaxed);
    peak
}

#[cfg(target_os = "android")]
fn aaudio_holder() -> &'static Mutex<Option<aaudio::FullDuplexAAudio>> {
    AAUDIO_ENGINE.get_or_init(|| Mutex::new(None))
}

#[cfg(target_os = "android")]
fn aaudio_state_ptr() -> *mut AudioEngineState {
    let addr = *AAUDIO_HEAP_STATE.get_or_init(|| {
        let boxed = Box::new(AudioEngineState {
            engine: LooperEngine::new(48000.0),
            stereo_in: vec![0.0; 4096 * 2],
            stereo_out: vec![0.0; 4096 * 2],
            in_i16_scratch: vec![0; 4096],
            out_i16_scratch: vec![0; 4096 * 2],
            tel_counter: 0,
        });
        Box::into_raw(boxed) as usize
    });
    addr as *mut AudioEngineState
}

#[no_mangle]
pub extern "system" fn Java_com_hp3631l_loopstation_NativeEngine_startAAudio(
    _env: JNIEnv,
    _class: JClass,
    want_mic: jboolean,
) -> jboolean {
    #[cfg(target_os = "android")]
    {
        let res = catch_unwind(AssertUnwindSafe(|| {
            let Ok(mut slot) = aaudio_holder().lock() else {
                return false;
            };
            if let Some(old) = slot.take() {
                old.stop();
            }
            let ptr = aaudio_state_ptr();
            match unsafe { aaudio::FullDuplexAAudio::start(ptr, want_mic != 0) } {
                Ok(eng) => {
                    // Low-latency MMAP path: default 20 ms round-trip compensation
                    unsafe {
                        let frames = (0.020 * (*ptr).engine.sample_rate()).round() as usize;
                        for t in &mut (*ptr).engine.tracks {
                            t.overdub_latency_frames = frames;
                        }
                    }
                    *slot = Some(eng);
                    true
                }
                Err(e) => {
                    set_last_error(e);
                    false
                }
            }
        }));
        match res {
            Ok(true) => 1,
            _ => 0,
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = want_mic;
        0
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hp3631l_loopstation_NativeEngine_stopAAudio(
    _env: JNIEnv,
    _class: JClass,
) {
    #[cfg(target_os = "android")]
    if let Ok(mut slot) = aaudio_holder().lock() {
        if let Some(old) = slot.take() {
            old.stop();
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hp3631l_loopstation_NativeEngine_getAAudioStatus(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    #[cfg(target_os = "android")]
    let msg = aaudio_holder()
        .try_lock()
        .ok()
        .and_then(|g| g.as_ref().map(|a| a.status_line()))
        .unwrap_or_default();
    #[cfg(not(target_os = "android"))]
    let msg = String::new();
    env.new_string(msg)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[cfg(test)]
pub(crate) fn process_i16_block(
    state: &mut AudioEngineState,
    in_mono: &[i16],
    out_stereo: &mut [i16],
    frames: usize,
) -> f32 {
    if frames == 0 {
        return 0.0;
    }
    let needed = frames * 2;
    if state.stereo_in.len() < needed {
        state.stereo_in.resize(needed, 0.0);
    }
    if state.stereo_out.len() < needed {
        state.stereo_out.resize(needed, 0.0);
    }

    let in_len = in_mono.len();
    for f in 0..frames {
        let s = if f < in_len {
            in_mono[f] as f32 / 32768.0
        } else {
            0.0
        };
        state.stereo_in[f * 2] = s;
        state.stereo_in[f * 2 + 1] = s;
    }

    if let Ok(mut q) = cmd_queue().try_lock() {
        for cmd in q.drain(..) {
            state.engine.handle_command(cmd);
        }
    }

    state
        .engine
        .process_block(&state.stereo_in[..needed], &mut state.stereo_out[..needed]);

    let mut peak = 0.0_f32;
    let out_samples = needed.min(out_stereo.len());
    for i in 0..out_samples {
        let v = state.stereo_out[i].clamp(-1.0, 1.0);
        peak = peak.max(v.abs());
        out_stereo[i] = (v * 32767.0).round() as i16;
    }

    state.tel_counter += frames;
    if state.tel_counter >= 1024 {
        state.tel_counter = 0;
        let tel = state.engine.telemetry();
        if let Ok(mut snap) = telemetry_state().try_lock() {
            snap.bpm = tel.bpm;
            snap.beat = tel.current_beat;
            snap.in_peak = tel.input_peak_l.max(tel.input_peak_r);
            snap.out_peak = tel.master_peak_l.max(tel.master_peak_r);
            snap.tracks.clear();
            for t in &tel.tracks {
                snap.tracks.push((
                    state_code(t.state),
                    t.playhead_norm,
                    t.loop_seconds,
                    t.undo_depth as i32,
                    t.redo_depth as i32,
                    t.peak_l.max(t.peak_r),
                    t.reverse,
                    t.one_shot,
                    t.loop_sync,
                ));
            }
        }
    }

    BLOCKS_PROCESSED.fetch_add(1, Ordering::Relaxed);
    peak
}

#[no_mangle]
pub extern "system" fn Java_com_hp3631l_loopstation_NativeEngine_init(
    _env: JNIEnv,
    _class: JClass,
    sample_rate: jfloat,
) -> jboolean {
    let res = catch_unwind(AssertUnwindSafe(|| {
        let eng = ensure_engine_initialized(sample_rate);
        if let Ok(mut st) = eng.lock() {
            st.engine.set_sample_rate(sample_rate.max(8000.0));
        }
    }));
    match res {
        Ok(()) => 1,
        Err(payload) => {
            let msg = payload
                .downcast_ref::<&str>()
                .map(|s| (*s).to_string())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "Unknown panic during engine init".to_string());
            set_last_error(msg);
            0
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hp3631l_loopstation_NativeEngine_setSampleRate(
    _env: JNIEnv,
    _class: JClass,
    sample_rate: jfloat,
) {
    let sr = sample_rate.max(8000.0);
    if let Some(eng) = ENGINE.get() {
        if let Ok(mut st) = eng.lock() {
            st.engine.set_sample_rate(sr);
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hp3631l_loopstation_NativeEngine_processBlock(
    env: JNIEnv,
    _class: JClass,
    in_mono: JShortArray,
    in_frames: jint,
    out_stereo: JShortArray,
    frames: jint,
) -> jfloat {
    if frames <= 0 {
        return 0.0;
    }
    let Some(eng) = ENGINE.get() else {
        return 0.0;
    };
    let n_frames = frames as usize;
    let n_in = in_frames.max(0) as usize;
    let n_out = n_frames * 2;

    let res = catch_unwind(AssertUnwindSafe(|| {
        let Ok(mut st) = eng.lock() else {
            return 0.0;
        };
        if st.in_i16_scratch.len() < n_in {
            st.in_i16_scratch.resize(n_in, 0);
        }
        if st.out_i16_scratch.len() < n_out {
            st.out_i16_scratch.resize(n_out, 0);
        }

        if n_in > 0 {
            let arr_len = env.get_array_length(&in_mono).unwrap_or(0) as usize;
            let copy_in = n_in.min(arr_len);
            if copy_in > 0 {
                let _ = env.get_short_array_region(&in_mono, 0, &mut st.in_i16_scratch[..copy_in]);
            }
            if copy_in < n_in {
                st.in_i16_scratch[copy_in..n_in].fill(0);
            }
        }

        let AudioEngineState {
            ref mut engine,
            ref mut stereo_in,
            ref mut stereo_out,
            ref in_i16_scratch,
            ref mut out_i16_scratch,
            ref mut tel_counter,
        } = *st;

        let needed = n_frames * 2;
        if stereo_in.len() < needed {
            stereo_in.resize(needed, 0.0);
        }
        if stereo_out.len() < needed {
            stereo_out.resize(needed, 0.0);
        }
        for f in 0..n_frames {
            let s = if f < n_in {
                in_i16_scratch[f] as f32 / 32768.0
            } else {
                0.0
            };
            stereo_in[f * 2] = s;
            stereo_in[f * 2 + 1] = s;
        }
        if let Ok(mut q) = cmd_queue().try_lock() {
            for cmd in q.drain(..) {
                engine.handle_command(cmd);
            }
        }
        engine.process_block(&stereo_in[..needed], &mut stereo_out[..needed]);
        let mut peak = 0.0_f32;
        for i in 0..needed {
            let v = stereo_out[i].clamp(-1.0, 1.0);
            peak = peak.max(v.abs());
            out_i16_scratch[i] = (v * 32767.0).round() as i16;
        }

        *tel_counter += n_frames;
        if *tel_counter >= 1024 {
            *tel_counter = 0;
            let tel = engine.telemetry();
            if let Ok(mut snap) = telemetry_state().try_lock() {
                snap.bpm = tel.bpm;
                snap.beat = tel.current_beat;
                snap.in_peak = tel.input_peak_l.max(tel.input_peak_r);
                snap.out_peak = tel.master_peak_l.max(tel.master_peak_r);
                snap.tracks.clear();
                for t in &tel.tracks {
                    snap.tracks.push((
                        state_code(t.state),
                        t.playhead_norm,
                        t.loop_seconds,
                        t.undo_depth as i32,
                        t.redo_depth as i32,
                        t.peak_l.max(t.peak_r),
                        t.reverse,
                        t.one_shot,
                        t.loop_sync,
                    ));
                }
            }
        }

        let out_arr_len = env.get_array_length(&out_stereo).unwrap_or(0) as usize;
        let copy_out = n_out.min(out_arr_len);
        if copy_out > 0 {
            let _ = env.set_short_array_region(&out_stereo, 0, &out_i16_scratch[..copy_out]);
        }
        BLOCKS_PROCESSED.fetch_add(1, Ordering::Relaxed);
        peak
    }));

    res.unwrap_or(0.0)
}

#[no_mangle]
pub extern "system" fn Java_com_hp3631l_loopstation_NativeEngine_trackAction(
    _env: JNIEnv,
    _class: JClass,
    idx: jint,
    action: jint,
) {
    let cmd = match action {
        0 => TrackCmd::RecPlayDub,
        1 => TrackCmd::TriggerOneShot,
        2 => TrackCmd::Stop,
        3 => TrackCmd::Undo,
        4 => TrackCmd::Redo,
        5 => TrackCmd::Clear,
        _ => return,
    };
    push_cmd(EngineCommand::TrackAction(idx.max(0) as usize, cmd));
}

#[no_mangle]
pub extern "system" fn Java_com_hp3631l_loopstation_NativeEngine_setTrackVolume(
    _env: JNIEnv,
    _class: JClass,
    idx: jint,
    vol: jfloat,
) {
    push_cmd(EngineCommand::SetTrackVolume(
        idx.max(0) as usize,
        vol.clamp(0.0, 1.5),
    ));
}

#[no_mangle]
pub extern "system" fn Java_com_hp3631l_loopstation_NativeEngine_setTrackFlag(
    _env: JNIEnv,
    _class: JClass,
    idx: jint,
    flag: jint,
    enabled: jboolean,
) {
    let on = enabled != 0;
    let i = idx.max(0) as usize;
    match flag {
        0 => push_cmd(EngineCommand::SetTrackReverse(i, on)),
        1 => push_cmd(EngineCommand::SetTrackOneShot(i, on)),
        2 => push_cmd(EngineCommand::SetTrackLoopSync(i, on)),
        _ => {}
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hp3631l_loopstation_NativeEngine_globalAction(
    _env: JNIEnv,
    _class: JClass,
    action: jint,
) {
    match action {
        0 => push_cmd(EngineCommand::StartAll),
        1 => push_cmd(EngineCommand::StopAll),
        2 => push_cmd(EngineCommand::ClearAll),
        3 => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0);
            push_cmd(EngineCommand::TapTempo(now));
        }
        _ => {}
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hp3631l_loopstation_NativeEngine_setGlobalFlag(
    _env: JNIEnv,
    _class: JClass,
    flag: jint,
    enabled: jboolean,
) {
    let on = enabled != 0;
    match flag {
        0 => push_cmd(EngineCommand::SetMetronomeEnabled(on)),
        1 => push_cmd(EngineCommand::SetQuantize(on)),
        2 => push_cmd(EngineCommand::SetMonitorEnabled(on)),
        3 => push_cmd(EngineCommand::SetPlayMode(if on {
            PlayMode::Single
        } else {
            PlayMode::Multi
        })),
        _ => {}
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hp3631l_loopstation_NativeEngine_setGlobalFloat(
    _env: JNIEnv,
    _class: JClass,
    param: jint,
    val: jfloat,
) {
    match param {
        0 => push_cmd(EngineCommand::SetMasterBpm(val.clamp(40.0, 240.0))),
        1 => push_cmd(EngineCommand::SetInputGain(val.clamp(0.0, 2.5))),
        2 => push_cmd(EngineCommand::SetMasterVolume(val.clamp(0.0, 1.5))),
        3 => push_cmd(EngineCommand::SetMetronomeVolume(val.clamp(0.0, 1.5))),
        4 => push_cmd(EngineCommand::SetOverdubLatencyMs(val.clamp(0.0, 200.0))),
        _ => {}
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hp3631l_loopstation_NativeEngine_setInputFx(
    _env: JNIEnv,
    _class: JClass,
    param: jint,
    val: jfloat,
) {
    let fx_copy = if let Ok(mut fx) = input_fx_state().lock() {
        match param {
            0 => fx.gate_thresh = val.clamp(0.0, 0.15),
            1 => fx.sub_mix = val.clamp(0.0, 1.0),
            2 => fx.comp_amount = val.clamp(0.0, 1.0),
            3 => fx.drive = val.clamp(0.0, 1.0),
            4 => fx.chorus_mix = val.clamp(0.0, 1.0),
            5 => fx.filter_cutoff = val.clamp(-1.0, 1.0),
            6 => fx.delay_mix = val.clamp(0.0, 1.0),
            7 => fx.delay_time_ms = val.clamp(40.0, 900.0),
            8 => fx.reverb_mix = val.clamp(0.0, 1.0),
            9 => *fx = FxSettings::default(),
            _ => return,
        }
        *fx
    } else {
        return;
    };
    push_cmd(EngineCommand::SetInputFx(fx_copy));
}

#[no_mangle]
pub extern "system" fn Java_com_hp3631l_loopstation_NativeEngine_pollTelemetry(
    env: JNIEnv,
    _class: JClass,
    out: JFloatArray,
) -> jint {
    let data = if let Ok(snap) = telemetry_state().try_lock() {
        let mut v = Vec::with_capacity(5 + snap.tracks.len() * 9);
        v.push(snap.bpm);
        v.push(snap.beat as f32);
        v.push(snap.in_peak);
        v.push(snap.out_peak);
        v.push(snap.tracks.len() as f32);
        for t in &snap.tracks {
            v.push(t.0 as f32);
            v.push(t.1);
            v.push(t.2);
            v.push(t.3 as f32);
            v.push(t.4 as f32);
            v.push(t.5);
            v.push(if t.6 { 1.0 } else { 0.0 });
            v.push(if t.7 { 1.0 } else { 0.0 });
            v.push(if t.8 { 1.0 } else { 0.0 });
        }
        v
    } else {
        return 0;
    };

    let len = env.get_array_length(&out).unwrap_or(0) as usize;
    let copy_len = data.len().min(len);
    if env.set_float_array_region(&out, 0, &data[..copy_len]).is_ok() {
        copy_len as jint
    } else {
        0
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hp3631l_loopstation_NativeEngine_getLastError(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    let msg = LAST_ERROR
        .get()
        .and_then(|m| m.lock().ok().map(|g| g.clone()))
        .unwrap_or_default();
    env.new_string(msg)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_hp3631l_loopstation_NativeEngine_getBlocksProcessed(
    _env: JNIEnv,
    _class: JClass,
) -> jint {
    BLOCKS_PROCESSED.load(Ordering::Relaxed) as jint
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metronome_produces_real_audible_pcm_samples() {
        let mut st = AudioEngineState {
            engine: LooperEngine::new(48000.0),
            stereo_in: vec![0.0; 512 * 2],
            stereo_out: vec![0.0; 512 * 2],
            in_i16_scratch: vec![0; 512],
            out_i16_scratch: vec![0; 512 * 2],
            tel_counter: 0,
        };
        let in_buf = vec![0i16; 512];
        let mut out_buf = vec![0i16; 512 * 2];

        // 1. Silence when metronome is off and no tracks playing
        let silent_peak = process_i16_block(&mut st, &in_buf, &mut out_buf, 512);
        assert_eq!(silent_peak, 0.0, "Expected silence with MET off");

        // 2. Enable metronome -> immediate audible click on beat 0!
        push_cmd(EngineCommand::SetMetronomeEnabled(true));
        let mut max_peak = 0.0_f32;
        let mut max_i16 = 0i16;
        for _ in 0..50 {
            let pk = process_i16_block(&mut st, &in_buf, &mut out_buf, 512);
            max_peak = max_peak.max(pk);
            for &s in &out_buf {
                max_i16 = max_i16.max(s.saturating_abs());
            }
        }
        assert!(
            max_peak > 0.25 && max_i16 > 8000,
            "Metronome click too quiet or missing: peak={max_peak}, max_i16={max_i16}"
        );
    }

    #[test]
    fn loop_record_and_playback_produces_nonzero_pcm() {
        let mut st = AudioEngineState {
            engine: LooperEngine::new(48000.0),
            stereo_in: vec![0.0; 512 * 2],
            stereo_out: vec![0.0; 512 * 2],
            in_i16_scratch: vec![0; 512],
            out_i16_scratch: vec![0; 512 * 2],
            tel_counter: 0,
        };
        let mut out_buf = vec![0i16; 512 * 2];

        // Record a 440 Hz tone into track 0
        st.engine
            .handle_command(EngineCommand::TrackAction(0, TrackCmd::RecPlayDub));
        for b in 0..30 {
            let in_buf: Vec<i16> = (0..512)
                .map(|i| {
                    let t = (b * 512 + i) as f32 / 48000.0;
                    ((2.0 * std::f32::consts::PI * 440.0 * t).sin() * 14000.0) as i16
                })
                .collect();
            process_i16_block(&mut st, &in_buf, &mut out_buf, 512);
        }

        // Switch to playback with silent mic
        st.engine
            .handle_command(EngineCommand::TrackAction(0, TrackCmd::RecPlayDub));
        let silent = vec![0i16; 512];
        let mut play_peak = 0.0_f32;
        for _ in 0..10 {
            play_peak = play_peak.max(process_i16_block(&mut st, &silent, &mut out_buf, 512));
        }
        assert!(play_peak > 0.2, "Loop playback was silent: peak={play_peak}");
    }

    #[test]
    fn overdub_latency_compensation_shifts_write_earlier() {
        let mut t = engine::track::LoopTrack::new(48000.0);
        t.start_recording();
        for _ in 0..10000 {
            t.process_frame(0.0, 0.0);
        }
        t.finish_recording(Some(10000));
        t.overdub_latency_frames = 2400; // 50 ms at 48 kHz
        t.begin_overdub();

        // Advance playhead to 3000 and inject an impulse on frame 3000
        for i in 0..3005 {
            let s = if i == 3000 { 0.8 } else { 0.0 };
            t.process_frame(s, s);
        }
        let samples = t.active_samples();
        // Should be written at 3000 - 2400 = 600, NOT 3000
        assert!(
            samples[600 * 2] > 0.75 && samples[3000 * 2].abs() < 0.01,
            "Latency compensation misplaced impulse: at_600={}, at_3000={}",
            samples[600 * 2],
            samples[3000 * 2]
        );
    }
}
