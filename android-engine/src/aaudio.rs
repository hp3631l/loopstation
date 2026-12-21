//! Pure C `libaaudio.so` full-duplex low-latency engine (Android API 28+).
//! Zero C++, zero `libc++_shared.so`, zero `oboe`, zero `cpal`, zero `ndk_context`.

#![cfg(target_os = "android")]

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};

use crate::{drain_commands_and_process, AudioEngineState};

#[repr(C)]
struct AAudioStreamBuilder {
    _private: [u8; 0],
}

#[repr(C)]
struct AAudioStream {
    _private: [u8; 0],
}

type AAudioResult = i32;
type AAudioDataCallback = Option<
    extern "C" fn(
        stream: *mut AAudioStream,
        user_data: *mut c_void,
        audio_data: *mut c_void,
        num_frames: i32,
    ) -> i32,
>;
type AAudioErrorCallback =
    Option<extern "C" fn(stream: *mut AAudioStream, user_data: *mut c_void, error: AAudioResult)>;

const AAUDIO_OK: i32 = 0;
const AAUDIO_DIRECTION_OUTPUT: i32 = 0;
const AAUDIO_DIRECTION_INPUT: i32 = 1;
const AAUDIO_FORMAT_PCM_FLOAT: i32 = 2;
const AAUDIO_SHARING_MODE_EXCLUSIVE: i32 = 0;
const AAUDIO_SHARING_MODE_SHARED: i32 = 1;
const AAUDIO_PERFORMANCE_MODE_LOW_LATENCY: i32 = 12;
const AAUDIO_USAGE_MEDIA: i32 = 1;
const AAUDIO_CONTENT_TYPE_MUSIC: i32 = 2;
const AAUDIO_INPUT_PRESET_GENERIC: i32 = 1;
const AAUDIO_INPUT_PRESET_VOICE_RECOGNITION: i32 = 6;
const AAUDIO_INPUT_PRESET_UNPROCESSED: i32 = 9;
const AAUDIO_CALLBACK_RESULT_CONTINUE: i32 = 0;
const AAUDIO_CALLBACK_RESULT_STOP: i32 = 1;

#[link(name = "aaudio")]
extern "C" {
    fn AAudio_createStreamBuilder(builder: *mut *mut AAudioStreamBuilder) -> AAudioResult;
    fn AAudioStreamBuilder_delete(builder: *mut AAudioStreamBuilder) -> AAudioResult;
    fn AAudioStreamBuilder_setDirection(builder: *mut AAudioStreamBuilder, direction: i32);
    fn AAudioStreamBuilder_setSampleRate(builder: *mut AAudioStreamBuilder, sample_rate: i32);
    fn AAudioStreamBuilder_setChannelCount(builder: *mut AAudioStreamBuilder, channel_count: i32);
    fn AAudioStreamBuilder_setFormat(builder: *mut AAudioStreamBuilder, format: i32);
    fn AAudioStreamBuilder_setSharingMode(builder: *mut AAudioStreamBuilder, sharing_mode: i32);
    fn AAudioStreamBuilder_setPerformanceMode(builder: *mut AAudioStreamBuilder, mode: i32);
    fn AAudioStreamBuilder_setUsage(builder: *mut AAudioStreamBuilder, usage: i32);
    fn AAudioStreamBuilder_setContentType(builder: *mut AAudioStreamBuilder, content_type: i32);
    fn AAudioStreamBuilder_setInputPreset(builder: *mut AAudioStreamBuilder, input_preset: i32);
    fn AAudioStreamBuilder_setDataCallback(
        builder: *mut AAudioStreamBuilder,
        callback: AAudioDataCallback,
        user_data: *mut c_void,
    );
    fn AAudioStreamBuilder_setErrorCallback(
        builder: *mut AAudioStreamBuilder,
        callback: AAudioErrorCallback,
        user_data: *mut c_void,
    );
    fn AAudioStreamBuilder_openStream(
        builder: *mut AAudioStreamBuilder,
        stream: *mut *mut AAudioStream,
    ) -> AAudioResult;

    fn AAudioStream_requestStart(stream: *mut AAudioStream) -> AAudioResult;
    fn AAudioStream_requestStop(stream: *mut AAudioStream) -> AAudioResult;
    fn AAudioStream_close(stream: *mut AAudioStream) -> AAudioResult;
    fn AAudioStream_read(
        stream: *mut AAudioStream,
        buffer: *mut c_void,
        num_frames: i32,
        timeout_nanoseconds: i64,
    ) -> i32;
    fn AAudioStream_getSampleRate(stream: *mut AAudioStream) -> i32;
    fn AAudioStream_getFramesPerBurst(stream: *mut AAudioStream) -> i32;
    fn AAudioStream_getSharingMode(stream: *mut AAudioStream) -> i32;
    fn AAudioStream_getBufferSizeInFrames(stream: *mut AAudioStream) -> i32;
    fn AAudioStream_setBufferSizeInFrames(stream: *mut AAudioStream, num_frames: i32) -> i32;
    fn AAudioStream_getXRunCount(stream: *mut AAudioStream) -> i32;
    fn AAudioStream_getChannelCount(stream: *mut AAudioStream) -> i32;
    fn AAudioStream_getFramesRead(stream: *mut AAudioStream) -> i64;
    fn AAudioStream_getFramesWritten(stream: *mut AAudioStream) -> i64;
}

pub struct FullDuplexAAudio {
    out_stream: *mut AAudioStream,
    in_stream: *mut AAudioStream,
    ctx: *mut CallbackCtx,
    pub sample_rate: i32,
    pub out_burst: i32,
    pub in_burst: i32,
    pub out_buf_frames: i32,
    pub out_exclusive: bool,
    pub in_exclusive: bool,
    pub in_preset_tag: &'static str,
    pub error_flag: bool,
}

// Safety: Ownership of raw stream pointers is exclusively held inside the global Mutex.
unsafe impl Send for FullDuplexAAudio {}

struct CallbackCtx {
    in_stream: *mut AAudioStream,
    in_channels: usize,
    in_burst: i32,
    in_scratch: Vec<f32>,
    drain_scratch: Vec<f32>,
    last_mic_sample: f32,
    primed: bool,
    out_cb_count: AtomicU64,
    in_read_frames: AtomicU64,
    in_drift_drains: AtomicU64,
    out_peak_bits: AtomicU64,
    last_error: AtomicI32,
    stopping: AtomicBool,
    engine_state: *mut AudioEngineState,
}

extern "C" fn error_callback(
    _stream: *mut AAudioStream,
    user_data: *mut c_void,
    error: AAudioResult,
) {
    if !user_data.is_null() {
        let ctx = unsafe { &*(user_data as *const CallbackCtx) };
        ctx.last_error.store(error, Ordering::Relaxed);
    }
}

extern "C" fn data_callback(
    _stream: *mut AAudioStream,
    user_data: *mut c_void,
    audio_data: *mut c_void,
    num_frames: i32,
) -> i32 {
    if user_data.is_null() || audio_data.is_null() || num_frames <= 0 {
        return AAUDIO_CALLBACK_RESULT_CONTINUE;
    }
    let ctx = unsafe { &mut *(user_data as *mut CallbackCtx) };
    if ctx.stopping.load(Ordering::Relaxed) {
        return AAUDIO_CALLBACK_RESULT_STOP;
    }

    let frames = num_frames as usize;
    let out_slice = unsafe { std::slice::from_raw_parts_mut(audio_data as *mut f32, frames * 2) };
    let st = unsafe { &mut *ctx.engine_state };

    let in_ch = ctx.in_channels.max(1);
    let needed_in = frames * in_ch;
    if ctx.in_scratch.len() < needed_in {
        // Should never happen (preallocated to 4096 * 2), defensive guard only.
        out_slice.fill(0.0);
        return AAUDIO_CALLBACK_RESULT_CONTINUE;
    }

    // Drain any stale pre-filled mic audio once on the very first callback so latency starts minimal.
    let mut got_frames: usize = 0;
    if !ctx.in_stream.is_null() {
        if !ctx.primed {
            ctx.primed = true;
            let cap_frames = ctx.drain_scratch.len() / in_ch;
            for _ in 0..8 {
                let d = unsafe {
                    AAudioStream_read(
                        ctx.in_stream,
                        ctx.drain_scratch.as_mut_ptr() as *mut c_void,
                        cap_frames.min(256) as i32,
                        0,
                    )
                };
                if d <= 0 {
                    break;
                }
            }
        }

        // Keep input latency locked forever: if clock drift or OS jitter queues extra bursts,
        // discard the oldest excess frames so latency never creeps upward over time.
        let in_avail = unsafe {
            AAudioStream_getFramesWritten(ctx.in_stream) - AAudioStream_getFramesRead(ctx.in_stream)
        };
        let max_queued = (ctx.in_burst as i64).max(num_frames as i64) + (num_frames as i64) * 2;
        if in_avail > max_queued {
            let cap_frames = (ctx.drain_scratch.len() / in_ch).min(256);
            let mut left = ((in_avail - (num_frames as i64) * 2).max(0) as usize).min(2048);
            while left > 0 {
                let chunk = left.min(cap_frames) as i32;
                let d = unsafe {
                    AAudioStream_read(
                        ctx.in_stream,
                        ctx.drain_scratch.as_mut_ptr() as *mut c_void,
                        chunk,
                        0,
                    )
                };
                if d <= 0 {
                    break;
                }
                left -= d as usize;
            }
            ctx.in_drift_drains.fetch_add(1, Ordering::Relaxed);
        }

        let r = unsafe {
            AAudioStream_read(
                ctx.in_stream,
                ctx.in_scratch.as_mut_ptr() as *mut c_void,
                num_frames,
                0,
            )
        };
        if r > 0 {
            got_frames = (r as usize).min(frames);
            ctx.in_read_frames
                .fetch_add(got_frames as u64, Ordering::Relaxed);
        }
    }

    // Fill stereo_in directly without any intermediate ring buffer!
    let needed_st = frames * 2;
    if st.stereo_in.len() < needed_st {
        st.stereo_in.resize(needed_st, 0.0);
    }
    if st.stereo_out.len() < needed_st {
        st.stereo_out.resize(needed_st, 0.0);
    }
    for f in 0..got_frames {
        let l = ctx.in_scratch[f * in_ch];
        let r = if in_ch > 1 {
            ctx.in_scratch[f * in_ch + 1]
        } else {
            l
        };
        st.stereo_in[f * 2] = l;
        st.stereo_in[f * 2 + 1] = r;
        ctx.last_mic_sample = l;
    }
    if got_frames < frames {
        let mut hold = ctx.last_mic_sample;
        for f in got_frames..frames {
            hold *= 0.94;
            st.stereo_in[f * 2] = hold;
            st.stereo_in[f * 2 + 1] = hold;
        }
        ctx.last_mic_sample = hold;
    }

    let peak = drain_commands_and_process(st, frames);
    out_slice.copy_from_slice(&st.stereo_out[..needed_st]);

    ctx.out_cb_count.fetch_add(1, Ordering::Relaxed);
    let prev = f32::from_bits(ctx.out_peak_bits.load(Ordering::Relaxed) as u32);
    let smooth = if peak > prev * 0.85 {
        peak
    } else {
        prev * 0.85
    };
    ctx.out_peak_bits
        .store(smooth.to_bits() as u64, Ordering::Relaxed);

    AAUDIO_CALLBACK_RESULT_CONTINUE
}

fn open_output_stream(
    sharing: i32,
    rate: i32,
    user_data: *mut c_void,
) -> Result<*mut AAudioStream, i32> {
    let mut builder: *mut AAudioStreamBuilder = ptr::null_mut();
    let r = unsafe { AAudio_createStreamBuilder(&mut builder) };
    if r != AAUDIO_OK || builder.is_null() {
        return Err(r);
    }
    unsafe {
        AAudioStreamBuilder_setDirection(builder, AAUDIO_DIRECTION_OUTPUT);
        AAudioStreamBuilder_setSampleRate(builder, rate);
        AAudioStreamBuilder_setChannelCount(builder, 2);
        AAudioStreamBuilder_setFormat(builder, AAUDIO_FORMAT_PCM_FLOAT);
        AAudioStreamBuilder_setSharingMode(builder, sharing);
        AAudioStreamBuilder_setPerformanceMode(builder, AAUDIO_PERFORMANCE_MODE_LOW_LATENCY);
        AAudioStreamBuilder_setUsage(builder, AAUDIO_USAGE_MEDIA);
        AAudioStreamBuilder_setContentType(builder, AAUDIO_CONTENT_TYPE_MUSIC);
        AAudioStreamBuilder_setDataCallback(builder, Some(data_callback), user_data);
        AAudioStreamBuilder_setErrorCallback(builder, Some(error_callback), user_data);
    }
    let mut stream: *mut AAudioStream = ptr::null_mut();
    let res = unsafe { AAudioStreamBuilder_openStream(builder, &mut stream) };
    unsafe { AAudioStreamBuilder_delete(builder) };
    if res != AAUDIO_OK || stream.is_null() {
        return Err(res);
    }
    Ok(stream)
}

fn open_input_stream(sharing: i32, rate: i32, preset: i32) -> Result<*mut AAudioStream, i32> {
    let mut builder: *mut AAudioStreamBuilder = ptr::null_mut();
    let r = unsafe { AAudio_createStreamBuilder(&mut builder) };
    if r != AAUDIO_OK || builder.is_null() {
        return Err(r);
    }
    unsafe {
        AAudioStreamBuilder_setDirection(builder, AAUDIO_DIRECTION_INPUT);
        AAudioStreamBuilder_setSampleRate(builder, rate);
        AAudioStreamBuilder_setChannelCount(builder, 1);
        AAudioStreamBuilder_setFormat(builder, AAUDIO_FORMAT_PCM_FLOAT);
        AAudioStreamBuilder_setSharingMode(builder, sharing);
        AAudioStreamBuilder_setPerformanceMode(builder, AAUDIO_PERFORMANCE_MODE_LOW_LATENCY);
        AAudioStreamBuilder_setInputPreset(builder, preset);
    }
    let mut stream: *mut AAudioStream = ptr::null_mut();
    let res = unsafe { AAudioStreamBuilder_openStream(builder, &mut stream) };
    unsafe { AAudioStreamBuilder_delete(builder) };
    if res != AAUDIO_OK || stream.is_null() {
        return Err(res);
    }
    Ok(stream)
}

impl FullDuplexAAudio {
    /// Opens low-latency full-duplex AAudio streams (`EXCLUSIVE` MMAP first, falling back to `SHARED`).
    /// `engine_state` must remain validly allocated for the lifetime of `FullDuplexAAudio`.
    pub unsafe fn start(engine_state: *mut AudioEngineState, want_mic: bool) -> Result<Self, String> {
        let ctx = Box::into_raw(Box::new(CallbackCtx {
            in_stream: ptr::null_mut(),
            in_channels: 1,
            in_burst: 0,
            in_scratch: vec![0.0_f32; 4096 * 2],
            drain_scratch: vec![0.0_f32; 1024 * 2],
            last_mic_sample: 0.0,
            primed: false,
            out_cb_count: AtomicU64::new(0),
            in_read_frames: AtomicU64::new(0),
            in_drift_drains: AtomicU64::new(0),
            out_peak_bits: AtomicU64::new(0),
            last_error: AtomicI32::new(0),
            stopping: AtomicBool::new(false),
            engine_state,
        }));

        // 1. Open output stream (try EXCLUSIVE then SHARED, 48k then 44.1k)
        let mut out_stream: *mut AAudioStream = ptr::null_mut();
        let mut last_err = 0;
        'out_search: for rate in [48000, 44100] {
            for sharing in [AAUDIO_SHARING_MODE_EXCLUSIVE, AAUDIO_SHARING_MODE_SHARED] {
                if let Ok(s) = open_output_stream(sharing, rate, ctx as *mut c_void) {
                    out_stream = s;
                    break 'out_search;
                } else {
                    last_err = -1;
                }
            }
        }
        if out_stream.is_null() {
            drop(Box::from_raw(ctx));
            return Err(format!("AAudio output open failed ({last_err})"));
        }

        let sample_rate = AAudioStream_getSampleRate(out_stream).max(8000);
        let out_burst = AAudioStream_getFramesPerBurst(out_stream).max(48);
        let out_exclusive = AAudioStream_getSharingMode(out_stream) == AAUDIO_SHARING_MODE_EXCLUSIVE;
        // Double-buffered hardware bursts (~4-8 ms!) for ultra-low monitoring & overdubbing latency
        let target_buf = out_burst * 2;
        let _ = AAudioStream_setBufferSizeInFrames(out_stream, target_buf);
        let out_buf_frames = AAudioStream_getBufferSizeInFrames(out_stream);

        // Update LooperEngine sample rate BEFORE starting callback
        (*engine_state).engine.set_sample_rate(sample_rate as f32);

        // 2. Open input stream matching output sample rate (non-fatal if mic unavailable)
        let mut in_stream: *mut AAudioStream = ptr::null_mut();
        let mut in_exclusive = false;
        let mut in_burst = 0;
        let mut in_preset_tag: &'static str = "OFF";
        if want_mic {
            let presets = [
                (AAUDIO_INPUT_PRESET_UNPROCESSED, "RAW"),
                (AAUDIO_INPUT_PRESET_VOICE_RECOGNITION, "VR"),
                (AAUDIO_INPUT_PRESET_GENERIC, "GEN"),
            ];
            'in_search: for (preset, tag) in presets {
                for sharing in [AAUDIO_SHARING_MODE_EXCLUSIVE, AAUDIO_SHARING_MODE_SHARED] {
                    if let Ok(s) = open_input_stream(sharing, sample_rate, preset) {
                        in_stream = s;
                        in_preset_tag = tag;
                        break 'in_search;
                    }
                }
            }
            if !in_stream.is_null() {
                in_burst = AAudioStream_getFramesPerBurst(in_stream).max(48);
                (*ctx).in_burst = in_burst;
                let _ = AAudioStream_setBufferSizeInFrames(in_stream, in_burst * 2);
                in_exclusive = AAudioStream_getSharingMode(in_stream) == AAUDIO_SHARING_MODE_EXCLUSIVE;
                (*ctx).in_channels = AAudioStream_getChannelCount(in_stream).max(1) as usize;
                let sr = AAudioStream_requestStart(in_stream);
                if sr != AAUDIO_OK {
                    let _ = AAudioStream_close(in_stream);
                    in_stream = ptr::null_mut();
                    in_preset_tag = "ERR";
                }
            } else {
                in_preset_tag = "FAIL";
            }
        }
        (*ctx).in_stream = in_stream;

        let start_res = AAudioStream_requestStart(out_stream);
        if start_res != AAUDIO_OK {
            if !in_stream.is_null() {
                let _ = AAudioStream_requestStop(in_stream);
                let _ = AAudioStream_close(in_stream);
            }
            let _ = AAudioStream_close(out_stream);
            drop(Box::from_raw(ctx));
            return Err(format!("AAudio output start failed ({start_res})"));
        }

        Ok(Self {
            out_stream,
            in_stream,
            ctx,
            sample_rate,
            out_burst,
            in_burst,
            out_buf_frames,
            out_exclusive,
            in_exclusive,
            in_preset_tag,
            error_flag: false,
        })
    }

    pub fn status_line(&self) -> String {
        let ctx = unsafe { &*self.ctx };
        let cb = ctx.out_cb_count.load(Ordering::Relaxed);
        let in_f = ctx.in_read_frames.load(Ordering::Relaxed);
        let pk = f32::from_bits(ctx.out_peak_bits.load(Ordering::Relaxed) as u32);
        let err = ctx.last_error.load(Ordering::Relaxed);
        let drains = ctx.in_drift_drains.load(Ordering::Relaxed);
        let xrun = unsafe { AAudioStream_getXRunCount(self.out_stream) }.max(0);
        let om = if self.out_exclusive { "E" } else { "S" };
        let im = if self.in_stream.is_null() {
            "-"
        } else if self.in_exclusive {
            "E"
        } else {
            "S"
        };
        let err_tag = if err != 0 {
            format!(" !{err}")
        } else {
            String::new()
        };
        format!(
            "OUT:AA-{om} {}k/{}/{} #{cb} pk={pk:.2} x{xrun}{err_tag} | IN:AA-{im} {} {}k/{} d{drains} f{in_f}",
            self.sample_rate / 1000,
            self.out_burst,
            self.out_buf_frames,
            self.in_preset_tag,
            self.sample_rate / 1000,
            self.in_burst,
        )
    }

    pub fn has_error(&self) -> bool {
        let ctx = unsafe { &*self.ctx };
        self.error_flag || ctx.last_error.load(Ordering::Relaxed) != 0
    }

    pub fn stop(mut self) {
        self.shutdown_inner();
    }

    fn shutdown_inner(&mut self) {
        if !self.ctx.is_null() {
            unsafe {
                (*self.ctx).stopping.store(true, Ordering::Relaxed);
            }
        }
        if !self.out_stream.is_null() {
            unsafe {
                let _ = AAudioStream_requestStop(self.out_stream);
                let _ = AAudioStream_close(self.out_stream);
            }
            self.out_stream = ptr::null_mut();
        }
        if !self.in_stream.is_null() {
            unsafe {
                let _ = AAudioStream_requestStop(self.in_stream);
                let _ = AAudioStream_close(self.in_stream);
            }
            self.in_stream = ptr::null_mut();
        }
        if !self.ctx.is_null() {
            unsafe {
                drop(Box::from_raw(self.ctx));
            }
            self.ctx = ptr::null_mut();
        }
    }
}

impl Drop for FullDuplexAAudio {
    fn drop(&mut self) {
        self.shutdown_inner();
    }
}
