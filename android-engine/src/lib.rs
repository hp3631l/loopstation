#[path = "../../src/engine/mod.rs"]
pub mod engine;

use engine::audio::AudioSystem;
use engine::dsp::FxSettings;
use engine::track::TrackState;
use engine::{EngineCommand, PlayMode, TrackCmd};
use jni::objects::{GlobalRef, JClass, JFloatArray, JObject};
use jni::sys::{jboolean, jfloat, jint, jstring};
use jni::JNIEnv;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Mutex, OnceLock};

struct AppState {
    audio: AudioSystem,
    input_fx: FxSettings,
    last_bpm: f32,
    last_beat: usize,
    last_in_peak: f32,
    last_out_peak: f32,
    last_track_count: usize,
    last_tracks: Vec<(i32, f32, f32, i32, i32, f32, bool, bool, bool)>,
}

struct StateCell(AppState);
// Safety: All access is serialized through the Mutex in STATE.
unsafe impl Send for StateCell {}

static STATE: OnceLock<Mutex<StateCell>> = OnceLock::new();
static LAST_INIT_ERROR: OnceLock<Mutex<String>> = OnceLock::new();
static ANDROID_CTX_REF: OnceLock<GlobalRef> = OnceLock::new();

fn with_state<F, R>(f: F) -> Option<R>
where
    F: FnOnce(&mut AppState) -> R,
{
    let lock = STATE.get()?;
    let mut guard = lock.lock().ok()?;
    Some(f(&mut guard.0))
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

fn set_init_error(msg: String) {
    let lock = LAST_INIT_ERROR.get_or_init(|| Mutex::new(String::new()));
    if let Ok(mut g) = lock.lock() {
        *g = msg;
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hp3631l_loopstation_NativeEngine_init(
    env: JNIEnv,
    _class: JClass,
    context: JObject,
) -> jboolean {
    if STATE.get().is_some() {
        return 1;
    }

    // Initialize ndk_context so cpal/Oboe can query Android AudioManager without panicking!
    #[cfg(target_os = "android")]
    if ANDROID_CTX_REF.get().is_none() {
        match (env.get_java_vm(), env.new_global_ref(context)) {
            (Ok(vm), Ok(global_ctx)) => {
                let ctx_ptr = global_ctx.as_obj().as_raw().cast();
                let vm_ptr = vm.get_java_vm_pointer().cast();
                let _ = ANDROID_CTX_REF.set(global_ctx);
                unsafe {
                    ndk_context::initialize_android_context(vm_ptr, ctx_ptr);
                }
            }
            (Err(e), _) => {
                set_init_error(format!("get_java_vm failed: {e}"));
                return 0;
            }
            (_, Err(e)) => {
                set_init_error(format!("new_global_ref failed: {e}"));
                return 0;
            }
        }
    }
    #[cfg(not(target_os = "android"))]
    let _ = (&env, &context);

    let res = catch_unwind(AssertUnwindSafe(|| {
        let audio = AudioSystem::new();
        let _ = STATE.set(Mutex::new(StateCell(AppState {
            audio,
            input_fx: FxSettings::default(),
            last_bpm: 120.0,
            last_beat: 0,
            last_in_peak: 0.0,
            last_out_peak: 0.0,
            last_track_count: 5,
            last_tracks: vec![(0, 0.0, 0.0, 0, 0, 0.0, false, false, true); 5],
        })));
    }));

    match res {
        Ok(()) => 1,
        Err(payload) => {
            let msg = if let Some(s) = payload.downcast_ref::<&str>() {
                (*s).to_string()
            } else if let Some(s) = payload.downcast_ref::<String>() {
                s.clone()
            } else {
                "Unknown native panic during AudioSystem::new()".to_string()
            };
            set_init_error(msg);
            0
        }
    }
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
    with_state(|st| {
        st.audio
            .send_command(EngineCommand::TrackAction(idx.max(0) as usize, cmd));
    });
}

#[no_mangle]
pub extern "system" fn Java_com_hp3631l_loopstation_NativeEngine_setTrackVolume(
    _env: JNIEnv,
    _class: JClass,
    idx: jint,
    vol: jfloat,
) {
    with_state(|st| {
        st.audio
            .send_command(EngineCommand::SetTrackVolume(idx.max(0) as usize, vol.clamp(0.0, 1.5)));
    });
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
    with_state(|st| match flag {
        0 => st.audio.send_command(EngineCommand::SetTrackReverse(i, on)),
        1 => st.audio.send_command(EngineCommand::SetTrackOneShot(i, on)),
        2 => st.audio.send_command(EngineCommand::SetTrackLoopSync(i, on)),
        _ => {}
    });
}

#[no_mangle]
pub extern "system" fn Java_com_hp3631l_loopstation_NativeEngine_globalAction(
    _env: JNIEnv,
    _class: JClass,
    action: jint,
) {
    with_state(|st| match action {
        0 => st.audio.send_command(EngineCommand::StartAll),
        1 => st.audio.send_command(EngineCommand::StopAll),
        2 => st.audio.send_command(EngineCommand::ClearAll),
        3 => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0);
            st.audio.send_command(EngineCommand::TapTempo(now));
        }
        _ => {}
    });
}

#[no_mangle]
pub extern "system" fn Java_com_hp3631l_loopstation_NativeEngine_setGlobalFlag(
    _env: JNIEnv,
    _class: JClass,
    flag: jint,
    enabled: jboolean,
) {
    let on = enabled != 0;
    with_state(|st| match flag {
        0 => st.audio.send_command(EngineCommand::SetMetronomeEnabled(on)),
        1 => st.audio.send_command(EngineCommand::SetQuantize(on)),
        2 => st.audio.send_command(EngineCommand::SetMonitorEnabled(on)),
        3 => st.audio.send_command(EngineCommand::SetPlayMode(if on {
            PlayMode::Single
        } else {
            PlayMode::Multi
        })),
        _ => {}
    });
}

#[no_mangle]
pub extern "system" fn Java_com_hp3631l_loopstation_NativeEngine_setGlobalFloat(
    _env: JNIEnv,
    _class: JClass,
    param: jint,
    val: jfloat,
) {
    with_state(|st| match param {
        0 => st.audio.send_command(EngineCommand::SetMasterBpm(val.clamp(40.0, 240.0))),
        1 => st.audio.send_command(EngineCommand::SetInputGain(val.clamp(0.0, 2.5))),
        2 => st.audio.send_command(EngineCommand::SetMasterVolume(val.clamp(0.0, 1.5))),
        3 => st.audio.send_command(EngineCommand::SetMetronomeVolume(val.clamp(0.0, 1.5))),
        _ => {}
    });
}

#[no_mangle]
pub extern "system" fn Java_com_hp3631l_loopstation_NativeEngine_setInputFx(
    _env: JNIEnv,
    _class: JClass,
    param: jint,
    val: jfloat,
) {
    with_state(|st| {
        match param {
            0 => st.input_fx.gate_thresh = val.clamp(0.0, 0.15),
            1 => st.input_fx.sub_mix = val.clamp(0.0, 1.0),
            2 => st.input_fx.comp_amount = val.clamp(0.0, 1.0),
            3 => st.input_fx.drive = val.clamp(0.0, 1.0),
            4 => st.input_fx.chorus_mix = val.clamp(0.0, 1.0),
            5 => st.input_fx.filter_cutoff = val.clamp(-1.0, 1.0),
            6 => st.input_fx.delay_mix = val.clamp(0.0, 1.0),
            7 => st.input_fx.delay_time_ms = val.clamp(40.0, 900.0),
            8 => st.input_fx.reverb_mix = val.clamp(0.0, 1.0),
            9 => st.input_fx = FxSettings::default(),
            _ => return,
        }
        st.audio.send_command(EngineCommand::SetInputFx(st.input_fx));
    });
}

/// Fills a float array with:
/// [0]=bpm, [1]=beat, [2]=in_peak, [3]=out_peak, [4]=track_count,
/// then for each track (stride 9):
///   state, playhead_norm, loop_seconds, undo_depth, redo_depth, peak, reverse, one_shot, loop_sync
#[no_mangle]
pub extern "system" fn Java_com_hp3631l_loopstation_NativeEngine_pollTelemetry(
    env: JNIEnv,
    _class: JClass,
    out: JFloatArray,
) -> jint {
    let Some(data) = with_state(|st| {
        if let Some(tel) = st.audio.poll_telemetry() {
            st.last_bpm = tel.bpm;
            st.last_beat = tel.current_beat;
            st.last_in_peak = tel.input_peak_l.max(tel.input_peak_r);
            st.last_out_peak = tel.master_peak_l.max(tel.master_peak_r);
            st.last_track_count = tel.tracks.len();
            st.last_tracks.clear();
            for t in &tel.tracks {
                st.last_tracks.push((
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
        let mut v = Vec::with_capacity(5 + st.last_tracks.len() * 9);
        v.push(st.last_bpm);
        v.push(st.last_beat as f32);
        v.push(st.last_in_peak);
        v.push(st.last_out_peak);
        v.push(st.last_track_count as f32);
        for t in &st.last_tracks {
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
    }) else {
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
    let init_err = LAST_INIT_ERROR
        .get()
        .and_then(|m| m.lock().ok().map(|g| g.clone()))
        .unwrap_or_default();
    let msg = if !init_err.is_empty() {
        init_err
    } else {
        with_state(|st| st.audio.last_error.clone().unwrap_or_default()).unwrap_or_default()
    };
    env.new_string(msg)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_hp3631l_loopstation_NativeEngine_getStatusLine(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    let msg = with_state(|st| st.audio.status_line()).unwrap_or_else(|| "UNINIT".to_string());
    env.new_string(msg)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_hp3631l_loopstation_NativeEngine_rebuildStreams(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    let res = catch_unwind(AssertUnwindSafe(|| {
        with_state(|st| st.audio.rebuild_audio_streams().is_ok()).unwrap_or(false)
    }));
    match res {
        Ok(true) => 1,
        _ => 0,
    }
}
