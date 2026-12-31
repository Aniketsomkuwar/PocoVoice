//! Microphone capture (cpal), resampling to 16 kHz mono, and WAV reading.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamConfig};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// TinyASR expects mono float audio at 16 kHz in [-1, 1].
pub const TARGET_RATE: u32 = 16_000;

pub struct RecordedAudio {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
}

impl RecordedAudio {
    pub fn duration_secs(&self) -> f32 {
        if self.sample_rate == 0 {
            0.0
        } else {
            self.samples.len() as f32 / self.sample_rate as f32
        }
    }
}

/// Resample mono audio with a windowed-average (box) filter.
/// Decimating averages every output sample's source window (anti-aliasing);
/// interpolating behaves like linear interpolation.
pub fn resample(input: &[f32], from_rate: u32, to_rate: u32) -> Vec<f32> {
    if input.is_empty() || from_rate == 0 || to_rate == 0 {
        return Vec::new();
    }
    if from_rate == to_rate {
        return input.to_vec();
    }
    let ratio = from_rate as f64 / to_rate as f64;
    let out_len = ((input.len() as f64) / ratio).floor() as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let s0 = i as f64 * ratio;
        let s1 = (i + 1) as f64 * ratio;
        let mut acc = 0.0f64;
        let mut k = s0.floor() as usize;
        while k < input.len() && (k as f64) < s1 {
            let lo = (k as f64).max(s0);
            let hi = ((k + 1) as f64).min(s1);
            if hi > lo {
                acc += input[k] as f64 * (hi - lo);
            }
            k += 1;
        }
        out.push((acc / ratio) as f32);
    }
    out
}

pub fn to_16k_mono(samples: &[f32], sample_rate: u32) -> Vec<f32> {
    resample(samples, sample_rate, TARGET_RATE)
}

fn downmix(interleaved: &[f32], channels: usize) -> Vec<f32> {
    if channels <= 1 {
        return interleaved.to_vec();
    }
    interleaved
        .chunks_exact(channels)
        .map(|frame| frame.iter().sum::<f32>() / channels as f32)
        .collect()
}

/// Read a WAV file, convert to mono and resample to 16 kHz.
pub fn read_wav_16k(path: &Path) -> Result<Vec<f32>, String> {
    let mut reader = hound::WavReader::open(path)
        .map_err(|e| format!("cannot open WAV '{}': {e}", path.display()))?;
    let spec = reader.spec();
    let channels = spec.channels.max(1) as usize;
    let rate = spec.sample_rate.max(1);
    let mono: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => {
            let samples: Vec<f32> = reader
                .samples::<f32>()
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("cannot read WAV samples: {e}"))?;
            downmix(&samples, channels)
        }
        hound::SampleFormat::Int => {
            let bits = spec.bits_per_sample.clamp(1, 32);
            let scale = (1i64 << (bits - 1)) as f32;
            let samples: Vec<f32> = reader
                .samples::<i32>()
                .map(|r| r.map(|v| v as f32 / scale))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("cannot read WAV samples: {e}"))?;
            downmix(&samples, channels)
        }
    };
    Ok(resample(&mono, rate, TARGET_RATE))
}

/// Names of the available input devices, marking the default.
pub fn list_input_devices() -> Result<Vec<String>, String> {
    let host = cpal::default_host();
    let default_name = host.default_input_device().and_then(|d| d.name().ok());
    let devices = host
        .input_devices()
        .map_err(|e| format!("cannot enumerate input devices: {e}"))?;
    let mut out = Vec::new();
    for (idx, device) in devices.enumerate() {
        let name = device.name().unwrap_or_else(|_| format!("<device {idx}>"));
        let is_default = default_name.as_deref() == Some(name.as_str());
        out.push(if is_default {
            format!("{name}  (default)")
        } else {
            name
        });
    }
    Ok(out)
}

pub struct AudioRecorder {
    stream: Option<cpal::Stream>,
    buffer: Arc<Mutex<Vec<f32>>>,
    capturing: Arc<AtomicBool>,
    sample_rate: u32,
    device_name: String,
}

impl AudioRecorder {
    pub fn new() -> Self {
        Self {
            stream: None,
            buffer: Arc::new(Mutex::new(Vec::new())),
            capturing: Arc::new(AtomicBool::new(false)),
            sample_rate: TARGET_RATE,
            device_name: String::new(),
        }
    }

    /// Open the default microphone and start buffering mono samples.
    /// Returns the device name.
    pub fn start(&mut self) -> Result<String, String> {
        if self.stream.is_some() {
            return Ok(self.device_name.clone());
        }
        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or_else(|| "no default input device (microphone) found".to_string())?;
        let device_name = device.name().unwrap_or_else(|_| "unknown microphone".into());
        let supported = device
            .default_input_config()
            .map_err(|e| format!("cannot get microphone config for '{device_name}': {e}"))?;
        let sample_format = supported.sample_format();
        let config: StreamConfig = supported.into();
        let channels = config.channels as usize;
        let sample_rate = config.sample_rate.0;
        if channels == 0 {
            return Err("microphone reported 0 channels".into());
        }

        self.buffer.lock().unwrap().clear();
        self.capturing.store(true, Ordering::SeqCst);

        let err_fn = |e: cpal::StreamError| eprintln!("audio stream error: {e}");

        let stream = match sample_format {
            SampleFormat::F32 => {
                let buffer = Arc::clone(&self.buffer);
                let capturing = Arc::clone(&self.capturing);
                device.build_input_stream(
                    &config,
                    move |data: &[f32], _: &cpal::InputCallbackInfo| {
                        if capturing.load(Ordering::Relaxed) {
                            let mut b = buffer.lock().unwrap();
                            for frame in data.chunks_exact(channels) {
                                let sum: f32 = frame.iter().sum();
                                b.push(sum / channels as f32);
                            }
                        }
                    },
                    err_fn,
                    None,
                )
            }
            SampleFormat::I16 => {
                let buffer = Arc::clone(&self.buffer);
                let capturing = Arc::clone(&self.capturing);
                device.build_input_stream(
                    &config,
                    move |data: &[i16], _: &cpal::InputCallbackInfo| {
                        if capturing.load(Ordering::Relaxed) {
                            let mut b = buffer.lock().unwrap();
                            for frame in data.chunks_exact(channels) {
                                let sum: f32 = frame.iter().map(|&s| s as f32 / 32768.0).sum();
                                b.push(sum / channels as f32);
                            }
                        }
                    },
                    err_fn,
                    None,
                )
            }
            SampleFormat::U16 => {
                let buffer = Arc::clone(&self.buffer);
                let capturing = Arc::clone(&self.capturing);
                device.build_input_stream(
                    &config,
                    move |data: &[u16], _: &cpal::InputCallbackInfo| {
                        if capturing.load(Ordering::Relaxed) {
                            let mut b = buffer.lock().unwrap();
                            for frame in data.chunks_exact(channels) {
                                let sum: f32 = frame
                                    .iter()
                                    .map(|&s| (s as f32 - 32768.0) / 32768.0)
                                    .sum();
                                b.push(sum / channels as f32);
                            }
                        }
                    },
                    err_fn,
                    None,
                )
            }
            other => {
                self.capturing.store(false, Ordering::SeqCst);
                return Err(format!(
                    "unsupported microphone sample format: {other:?} (supported: F32, I16, U16)"
                ));
            }
        }
        .map_err(|e| {
            self.capturing.store(false, Ordering::SeqCst);
            format!("cannot open microphone '{device_name}': {e}")
        })?;

        stream
            .play()
            .map_err(|e| format!("cannot start microphone stream: {e}"))?;

        self.stream = Some(stream);
        self.sample_rate = sample_rate;
        self.device_name = device_name.clone();
        Ok(device_name)
    }

    /// Stop capturing and return the mono samples at the microphone's native rate.
    pub fn stop(&mut self) -> RecordedAudio {
        self.capturing.store(false, Ordering::SeqCst);
        self.stream = None;
        let samples = std::mem::take(&mut *self.buffer.lock().unwrap());
        RecordedAudio {
            samples,
            sample_rate: self.sample_rate,
        }
    }

    pub fn cancel(&mut self) {
        let _ = self.stop();
    }

    /// Shared sample buffer, for the level meter thread.
    pub fn shared_buffer(&self) -> Arc<Mutex<Vec<f32>>> {
        Arc::clone(&self.buffer)
    }

    /// Sample rate of the open microphone (16 kHz before the first `start`).
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }
}
