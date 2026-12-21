use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, Device, Sample, SampleFormat, Stream, StreamConfig, SupportedBufferSize, SupportedStreamConfig};
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::{Arc, Mutex};

use crate::engine::{EngineCommand, EngineTelemetry, LooperEngine};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioDeviceInfo {
    pub name: String,
    pub is_default: bool,
}

pub struct AudioSystem {
    host: cpal::Host,
    engine: Arc<Mutex<LooperEngine>>,
    cmd_tx: Producer<EngineCommand>,
    tel_rx: Consumer<EngineTelemetry>,

    input_stream: Option<Stream>,
    output_stream: Option<Stream>,

    pub current_input_name: Option<String>,
    pub current_output_name: Option<String>,
    pub buffer_size_frames: u32,
    pub last_error: Option<String>,
}

impl AudioSystem {
    pub fn new() -> Self {
        let host = cpal::default_host();
        let (cmd_tx, _) = RingBuffer::new(256);
        let (_, tel_rx) = RingBuffer::new(16);

        let mut sys = Self {
            host,
            engine: Arc::new(Mutex::new(LooperEngine::new(48000.0))),
            cmd_tx,
            tel_rx,
            input_stream: None,
            output_stream: None,
            current_input_name: None,
            current_output_name: None,
            buffer_size_frames: 128,
            last_error: None,
        };

        let outputs = sys.list_output_devices();
        sys.current_output_name = outputs
            .iter()
            .find(|d| d.is_default)
            .or_else(|| outputs.first())
            .map(|d| d.name.clone());

        let inputs = sys.list_input_devices();
        sys.current_input_name = inputs
            .iter()
            .find(|d| d.is_default)
            .or_else(|| inputs.first())
            .map(|d| d.name.clone());

        if let Err(e) = sys.rebuild_streams() {
            sys.last_error = Some(e);
        }

        sys
    }

    pub fn set_buffer_size(&mut self, frames: u32) {
        self.buffer_size_frames = frames.clamp(64, 1024);
        if let Err(e) = self.rebuild_streams() {
            self.last_error = Some(e);
        }
    }

    pub fn list_input_devices(&self) -> Vec<AudioDeviceInfo> {
        let default_name = self
            .host
            .default_input_device()
            .and_then(|d| d.name().ok());
        let Ok(devices) = self.host.input_devices() else {
            return Vec::new();
        };
        devices
            .filter_map(|d| d.name().ok())
            .map(|name| AudioDeviceInfo {
                is_default: default_name.as_deref() == Some(&name),
                name,
            })
            .collect()
    }

    pub fn list_output_devices(&self) -> Vec<AudioDeviceInfo> {
        let default_name = self
            .host
            .default_output_device()
            .and_then(|d| d.name().ok());
        let Ok(devices) = self.host.output_devices() else {
            return Vec::new();
        };
        devices
            .filter_map(|d| d.name().ok())
            .map(|name| AudioDeviceInfo {
                is_default: default_name.as_deref() == Some(&name),
                name,
            })
            .collect()
    }

    pub fn send_command(&mut self, cmd: EngineCommand) {
        let _ = self.cmd_tx.push(cmd);
    }

    pub fn poll_telemetry(&mut self) -> Option<EngineTelemetry> {
        let mut latest = None;
        while let Ok(t) = self.tel_rx.pop() {
            latest = Some(t);
        }
        latest
    }

    /// Exports all non-empty tracks as stereo 16-bit PCM WAV files into ~/Music/loopstation_<ts>/.
    pub fn save_loops_wav(&self) -> Result<String, String> {
        let (sample_rate, snapshots): (u32, Vec<(usize, Vec<f32>)>) = {
            let eng = self
                .engine
                .lock()
                .map_err(|_| "Audio engine lock failed".to_string())?;
            let sr = eng.sample_rate().round().max(8000.0) as u32;
            let snaps = eng
                .tracks
                .iter()
                .enumerate()
                .filter_map(|(i, t)| {
                    let s = t.active_samples();
                    if s.is_empty() {
                        None
                    } else {
                        Some((i + 1, s.to_vec()))
                    }
                })
                .collect();
            (sr, snaps)
        };

        if snapshots.is_empty() {
            return Err("No recorded loops to save".to_string());
        }

        let home = std::env::var("HOME")
            .or_else(|_| std::env::var("USERPROFILE"))
            .unwrap_or_else(|_| ".".to_string());
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let dir = std::path::PathBuf::from(home)
            .join("Music")
            .join(format!("loopstation_{ts}"));
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("Failed to create folder {}: {e}", dir.display()))?;

        for (track_num, samples) in &snapshots {
            let path = dir.join(format!("track_{track_num}.wav"));
            write_wav_stereo_i16(&path, sample_rate, samples)
                .map_err(|e| format!("Failed to write {}: {e}", path.display()))?;
        }

        Ok(format!(
            "Saved {} track(s) to {}",
            snapshots.len(),
            dir.display()
        ))
    }

    fn find_input_device(&self, name: &str) -> Option<Device> {
        self.host
            .input_devices()
            .ok()?
            .find(|d| d.name().ok().as_deref() == Some(name))
    }

    fn find_output_device(&self, name: &str) -> Option<Device> {
        self.host
            .output_devices()
            .ok()?
            .find(|d| d.name().ok().as_deref() == Some(name))
    }

    pub fn select_input_device(&mut self, name: &str) -> Result<(), String> {
        self.current_input_name = Some(name.to_string());
        self.rebuild_streams()
    }

    pub fn select_output_device(&mut self, name: &str) -> Result<(), String> {
        self.current_output_name = Some(name.to_string());
        self.rebuild_streams()
    }

    /// Rebuilds both output and input streams sharing fresh lock-free ring buffers.
    fn rebuild_streams(&mut self) -> Result<(), String> {
        self.input_stream = None;
        self.output_stream = None;
        self.last_error = None;

        let (cmd_tx, mut cmd_rx) = RingBuffer::new(256);
        let (mut tel_tx, tel_rx) = RingBuffer::new(16);
        let (mut mic_tx, mut mic_rx) = RingBuffer::new(48000 * 2);
        self.cmd_tx = cmd_tx;
        self.tel_rx = tel_rx;

        // 1. Start output stream first so it consumes as soon as input begins producing
        #[cfg(target_os = "android")]
        let out_device = self.host.default_output_device();
        #[cfg(not(target_os = "android"))]
        let out_device = self
            .current_output_name
            .clone()
            .and_then(|n| self.find_output_device(&n));

        if let Some(device) = out_device {
            #[cfg(target_os = "android")]
            let (sample_format, config) = (
                SampleFormat::F32,
                StreamConfig {
                    channels: 2,
                    sample_rate: cpal::SampleRate(48000),
                    buffer_size: BufferSize::Default,
                },
            );
            #[cfg(not(target_os = "android"))]
            let (sample_format, config) = {
                let supported = device
                    .default_output_config()
                    .map_err(|e| format!("Failed to get output config: {e}"))?;
                (
                    supported.sample_format(),
                    build_low_latency_config(&supported, self.buffer_size_frames),
                )
            };
            let channels = config.channels as usize;
            let sample_rate = config.sample_rate.0 as f32;

            if let Ok(mut eng) = self.engine.lock() {
                eng.set_sample_rate(sample_rate);
            }

            let engine = Arc::clone(&self.engine);
            let mut stereo_in = vec![0.0_f32; 4096 * 2];
            let mut stereo_out = vec![0.0_f32; 4096 * 2];
            let mut tel_counter = 0usize;
            let err_fn = |err| eprintln!("Audio output error: {err}");

            let stream = match sample_format {
                SampleFormat::F32 => device.build_output_stream(
                    &config,
                    move |data: &mut [f32], _| {
                        process_output_callback(
                            data,
                            channels,
                            &engine,
                            &mut cmd_rx,
                            &mut tel_tx,
                            &mut mic_rx,
                            &mut stereo_in,
                            &mut stereo_out,
                            &mut tel_counter,
                        );
                    },
                    err_fn,
                    None,
                ),
                SampleFormat::I16 => device.build_output_stream(
                    &config,
                    move |data: &mut [i16], _| {
                        let frames = data.len() / channels.max(1);
                        let needed = frames * 2;
                        if stereo_out.len() < needed {
                            stereo_out.resize(needed, 0.0);
                        }
                        if stereo_in.len() < needed {
                            stereo_in.resize(needed, 0.0);
                        }
                        run_engine_step(
                            frames,
                            &engine,
                            &mut cmd_rx,
                            &mut tel_tx,
                            &mut mic_rx,
                            &mut stereo_in[..needed],
                            &mut stereo_out[..needed],
                            &mut tel_counter,
                        );
                        write_output_conv(data, channels, &stereo_out[..needed]);
                    },
                    err_fn,
                    None,
                ),
                SampleFormat::U16 => device.build_output_stream(
                    &config,
                    move |data: &mut [u16], _| {
                        let frames = data.len() / channels.max(1);
                        let needed = frames * 2;
                        if stereo_out.len() < needed {
                            stereo_out.resize(needed, 0.0);
                        }
                        if stereo_in.len() < needed {
                            stereo_in.resize(needed, 0.0);
                        }
                        run_engine_step(
                            frames,
                            &engine,
                            &mut cmd_rx,
                            &mut tel_tx,
                            &mut mic_rx,
                            &mut stereo_in[..needed],
                            &mut stereo_out[..needed],
                            &mut tel_counter,
                        );
                        write_output_conv(data, channels, &stereo_out[..needed]);
                    },
                    err_fn,
                    None,
                ),
                _ => return Err(format!("Unsupported output format: {sample_format:?}")),
            }
            .map_err(|e| format!("Failed to build output stream: {e}"))?;

            stream
                .play()
                .map_err(|e| format!("Failed to start output stream: {e}"))?;
            self.output_stream = Some(stream);
        }

        // 2. Start input stream
        #[cfg(target_os = "android")]
        let in_device = self.host.default_input_device();
        #[cfg(not(target_os = "android"))]
        let in_device = self
            .current_input_name
            .clone()
            .and_then(|n| self.find_input_device(&n));

        if let Some(device) = in_device {
            #[cfg(target_os = "android")]
            let (sample_format, config) = (
                SampleFormat::F32,
                StreamConfig {
                    channels: 1,
                    sample_rate: cpal::SampleRate(48000),
                    buffer_size: BufferSize::Default,
                },
            );
            #[cfg(not(target_os = "android"))]
            let (sample_format, config) = {
                let supported = device
                    .default_input_config()
                    .map_err(|e| format!("Failed to get input config: {e}"))?;
                (
                    supported.sample_format(),
                    build_low_latency_config(&supported, self.buffer_size_frames),
                )
            };
            let channels = config.channels as usize;
            let err_fn = |err| eprintln!("Audio input error: {err}");

            let stream = match sample_format {
                SampleFormat::F32 => device.build_input_stream(
                    &config,
                    move |data: &[f32], _| {
                        push_input_samples(data, channels, &mut mic_tx);
                    },
                    err_fn,
                    None,
                ),
                SampleFormat::I16 => device.build_input_stream(
                    &config,
                    move |data: &[i16], _| {
                        push_input_samples_conv(data, channels, &mut mic_tx);
                    },
                    err_fn,
                    None,
                ),
                SampleFormat::U16 => device.build_input_stream(
                    &config,
                    move |data: &[u16], _| {
                        push_input_samples_conv(data, channels, &mut mic_tx);
                    },
                    err_fn,
                    None,
                ),
                _ => return Err(format!("Unsupported input format: {sample_format:?}")),
            }
            .map_err(|e| format!("Failed to build input stream: {e}"))?;

            stream
                .play()
                .map_err(|e| format!("Failed to start input stream: {e}"))?;
            self.input_stream = Some(stream);
        }

        Ok(())
    }
}

#[inline]
fn push_input_samples(data: &[f32], channels: usize, producer: &mut Producer<f32>) {
    if channels == 0 {
        return;
    }
    let frames = data.len() / channels;
    for f in 0..frames {
        let l = data[f * channels];
        let r = if channels > 1 { data[f * channels + 1] } else { l };
        let _ = producer.push(l);
        let _ = producer.push(r);
    }
}

#[inline]
fn push_input_samples_conv<T: Sample + cpal::SizedSample>(
    data: &[T],
    channels: usize,
    producer: &mut Producer<f32>,
) where
    f32: cpal::FromSample<T>,
{
    if channels == 0 {
        return;
    }
    let frames = data.len() / channels;
    for f in 0..frames {
        let l: f32 = Sample::from_sample(data[f * channels]);
        let r: f32 = if channels > 1 {
            Sample::from_sample(data[f * channels + 1])
        } else {
            l
        };
        let _ = producer.push(l);
        let _ = producer.push(r);
    }
}

#[inline]
fn run_engine_step(
    frames: usize,
    engine: &Arc<Mutex<LooperEngine>>,
    cmd_rx: &mut Consumer<EngineCommand>,
    tel_tx: &mut Producer<EngineTelemetry>,
    mic_rx: &mut Consumer<f32>,
    stereo_in: &mut [f32],
    stereo_out: &mut [f32],
    tel_counter: &mut usize,
) {
    // Keep mic latency tight: trim excess buffered audio beyond 1 extra callback
    let max_queued_samples = (frames * 2 * 2).max(256);
    while mic_rx.slots() > max_queued_samples {
        let _ = mic_rx.pop();
        let _ = mic_rx.pop();
    }
    // Pull available mic frames; if buffer underruns, pad with silence
    for s in stereo_in.iter_mut() {
        *s = mic_rx.pop().unwrap_or(0.0);
    }

    if let Ok(mut eng) = engine.try_lock() {
        while let Ok(cmd) = cmd_rx.pop() {
            eng.handle_command(cmd);
        }
        eng.process_block(stereo_in, stereo_out);
        *tel_counter += frames;
        if *tel_counter >= 1024 {
            *tel_counter = 0;
            let _ = tel_tx.push(eng.telemetry());
        }
    } else {
        stereo_out.fill(0.0);
    }
}

#[inline]
fn process_output_callback(
    data: &mut [f32],
    channels: usize,
    engine: &Arc<Mutex<LooperEngine>>,
    cmd_rx: &mut Consumer<EngineCommand>,
    tel_tx: &mut Producer<EngineTelemetry>,
    mic_rx: &mut Consumer<f32>,
    stereo_in: &mut Vec<f32>,
    stereo_out: &mut Vec<f32>,
    tel_counter: &mut usize,
) {
    if channels == 0 {
        return;
    }
    let frames = data.len() / channels;
    let needed = frames * 2;
    if stereo_in.len() < needed {
        stereo_in.resize(needed, 0.0);
    }
    if stereo_out.len() < needed {
        stereo_out.resize(needed, 0.0);
    }

    run_engine_step(
        frames,
        engine,
        cmd_rx,
        tel_tx,
        mic_rx,
        &mut stereo_in[..needed],
        &mut stereo_out[..needed],
        tel_counter,
    );

    for f in 0..frames {
        let l = stereo_out[f * 2];
        let r = stereo_out[f * 2 + 1];
        if channels == 1 {
            data[f] = (l + r) * 0.5;
        } else {
            data[f * channels] = l;
            data[f * channels + 1] = r;
            for c in 2..channels {
                data[f * channels + c] = 0.0;
            }
        }
    }
}

#[inline]
fn write_output_conv<T: Sample + cpal::FromSample<f32>>(
    data: &mut [T],
    channels: usize,
    stereo_out: &[f32],
) {
    if channels == 0 {
        return;
    }
    let frames = data.len() / channels;
    for f in 0..frames {
        let l = stereo_out[f * 2];
        let r = stereo_out[f * 2 + 1];
        if channels == 1 {
            data[f] = T::from_sample_((l + r) * 0.5);
        } else {
            data[f * channels] = T::from_sample_(l);
            data[f * channels + 1] = T::from_sample_(r);
            for c in 2..channels {
                data[f * channels + c] = T::from_sample_(0.0);
            }
        }
    }
}

fn build_low_latency_config(supported: &SupportedStreamConfig, target_frames: u32) -> StreamConfig {
    let buffer_size = match supported.buffer_size() {
        SupportedBufferSize::Range { min, max } => {
            BufferSize::Fixed(target_frames.clamp(*min, *max))
        }
        SupportedBufferSize::Unknown => BufferSize::Default,
    };
    StreamConfig {
        channels: supported.channels(),
        sample_rate: supported.sample_rate(),
        buffer_size,
    }
}

fn write_wav_stereo_i16(
    path: &std::path::Path,
    sample_rate: u32,
    samples: &[f32],
) -> std::io::Result<()> {
    use std::io::Write;
    let num_channels: u16 = 2;
    let bits_per_sample: u16 = 16;
    let byte_rate = sample_rate * num_channels as u32 * (bits_per_sample / 8) as u32;
    let block_align = num_channels * (bits_per_sample / 8);
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;

    let mut file = std::fs::File::create(path)?;
    file.write_all(b"RIFF")?;
    file.write_all(&riff_size.to_le_bytes())?;
    file.write_all(b"WAVE")?;
    file.write_all(b"fmt ")?;
    file.write_all(&16u32.to_le_bytes())?;
    file.write_all(&1u16.to_le_bytes())?; // PCM
    file.write_all(&num_channels.to_le_bytes())?;
    file.write_all(&sample_rate.to_le_bytes())?;
    file.write_all(&byte_rate.to_le_bytes())?;
    file.write_all(&block_align.to_le_bytes())?;
    file.write_all(&bits_per_sample.to_le_bytes())?;
    file.write_all(b"data")?;
    file.write_all(&data_bytes.to_le_bytes())?;

    let mut buf = Vec::with_capacity(samples.len() * 2);
    for &s in samples {
        let clamped = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        buf.extend_from_slice(&clamped.to_le_bytes());
    }
    file.write_all(&buf)?;
    Ok(())
}
