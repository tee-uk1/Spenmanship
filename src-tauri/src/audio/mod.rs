//! Microphone capture. Audio is collected in memory only and never written to disk.

pub mod autostop;
pub mod process;
pub mod resample;

use anyhow::{anyhow, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use parking_lot::Mutex;
use serde::Serialize;
use std::sync::mpsc;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const TARGET_RATE: u32 = 16_000;

#[derive(Debug, Clone, Serialize)]
pub struct InputDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

pub fn list_input_devices() -> Vec<InputDevice> {
    let host = cpal::default_host();
    let default_id = host
        .default_input_device()
        .and_then(|d| d.id().ok())
        .map(|id| id.to_string());
    let mut out = Vec::new();
    if let Ok(devices) = host.input_devices() {
        for d in devices {
            let Ok(id) = d.id() else { continue };
            let id = id.to_string();
            let name = d
                .description()
                .map(|desc| desc.name().to_string())
                .unwrap_or_else(|_| "Unknown microphone".into());
            out.push(InputDevice {
                is_default: Some(&id) == default_id.as_ref(),
                id,
                name,
            });
        }
    }
    out
}

fn open_device(id: Option<&str>) -> Result<cpal::Device> {
    let host = cpal::default_host();
    if let Some(id) = id {
        if let Ok(parsed) = id.parse::<cpal::DeviceId>() {
            if let Some(dev) = host.device_by_id(&parsed) {
                return Ok(dev);
            }
        }
        log::warn!("chosen microphone not found, falling back to the default");
    }
    host.default_input_device()
        .ok_or_else(|| anyhow!("No microphone found. Plug one in or check Windows sound settings."))
}

/// Mono audio at the device's own sample rate.
pub struct Captured {
    pub samples: Vec<f32>,
    pub rate: u32,
}

impl Captured {
    /// Resample to 16 kHz mono, which is what the speech models expect.
    pub fn to_16k(&self) -> Vec<f32> {
        resample::resample(&self.samples, self.rate, TARGET_RATE)
    }
}

struct Active {
    stop_tx: mpsc::Sender<()>,
    thread: JoinHandle<Result<Captured>>,
}

/// Records from one microphone at a time. The cpal stream lives on its own
/// thread because it is not `Send` on every platform.
#[derive(Default)]
pub struct Recorder {
    active: Mutex<Option<Active>>,
}

impl Recorder {
    pub fn is_recording(&self) -> bool {
        self.active.lock().is_some()
    }

    /// Start recording. `on_level` receives a 0..1 loudness value about 20 times a second.
    pub fn start<F>(&self, device_id: Option<String>, on_level: F) -> Result<()>
    where
        F: Fn(f32) + Send + Sync + 'static,
    {
        let mut guard = self.active.lock();
        if guard.is_some() {
            return Ok(());
        }
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<()>>();

        let thread = std::thread::Builder::new()
            .name("mic-capture".into())
            .spawn(move || -> Result<Captured> {
                let setup = (|| -> Result<(cpal::Stream, Arc<Mutex<Vec<f32>>>, u32)> {
                    let device = open_device(device_id.as_deref())?;
                    let config = device
                        .default_input_config()
                        .context("Could not read the microphone's settings")?;
                    let rate = config.sample_rate();
                    let channels = config.channels() as usize;
                    let buffer = Arc::new(Mutex::new(Vec::<f32>::with_capacity(rate as usize * 30)));
                    let level = Arc::new(on_level);
                    let stream_config: cpal::StreamConfig = config.clone().into();
                    let stream = match config.sample_format() {
                        cpal::SampleFormat::F32 => build::<f32, _>(&device, &stream_config, channels, buffer.clone(), level),
                        cpal::SampleFormat::I16 => build::<i16, _>(&device, &stream_config, channels, buffer.clone(), level),
                        cpal::SampleFormat::U16 => build::<u16, _>(&device, &stream_config, channels, buffer.clone(), level),
                        cpal::SampleFormat::I32 => build::<i32, _>(&device, &stream_config, channels, buffer.clone(), level),
                        other => Err(anyhow!("Unsupported microphone sample format: {other:?}")),
                    }?;
                    stream.play().context("Could not start the microphone")?;
                    Ok((stream, buffer, rate))
                })();

                match setup {
                    Ok((stream, buffer, rate)) => {
                        let _ = ready_tx.send(Ok(()));
                        // Wait for stop (or for the Recorder to be dropped).
                        let _ = stop_rx.recv();
                        drop(stream);
                        let samples = std::mem::take(&mut *buffer.lock());
                        Ok(Captured { samples, rate })
                    }
                    Err(e) => {
                        let msg = format!("{e:#}");
                        let _ = ready_tx.send(Err(e));
                        Err(anyhow!(msg))
                    }
                }
            })?;

        match ready_rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(())) => {
                *guard = Some(Active { stop_tx, thread });
                Ok(())
            }
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(_) => Err(anyhow!("The microphone did not respond")),
        }
    }

    /// Stop recording and return everything captured.
    pub fn stop(&self) -> Result<Captured> {
        let active = self.active.lock().take().ok_or_else(|| anyhow!("Not recording"))?;
        let _ = active.stop_tx.send(());
        active
            .thread
            .join()
            .map_err(|_| anyhow!("Microphone thread crashed"))?
    }
}

fn build<T, F>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    channels: usize,
    buffer: Arc<Mutex<Vec<f32>>>,
    on_level: Arc<F>,
) -> Result<cpal::Stream>
where
    T: SizedSample,
    f32: FromSample<T>,
    F: Fn(f32) + Send + Sync + 'static,
{
    let mut last_emit = Instant::now();
    let mut peak_sq = 0f32;
    let mut acc = 0f32;
    let mut acc_n = 0usize;
    let channels = channels.max(1);
    let stream = device.build_input_stream::<T, _, _>(
        config.clone(),
        move |data: &[T], _| {
            let mut buf = buffer.lock();
            for frame in data.chunks(channels) {
                let mut sum = 0f32;
                for s in frame {
                    sum += s.to_sample::<f32>();
                }
                let v = sum / frame.len() as f32;
                buf.push(v);
                acc += v * v;
                acc_n += 1;
            }
            drop(buf);
            if acc_n > 0 {
                peak_sq = peak_sq.max(acc / acc_n as f32);
            }
            if last_emit.elapsed() >= Duration::from_millis(50) {
                let rms = peak_sq.sqrt();
                // Map roughly -60 dB..0 dB onto 0..1 for the level meter.
                let db = 20.0 * rms.max(1e-6).log10();
                on_level(((db + 60.0) / 60.0).clamp(0.0, 1.0));
                peak_sq = 0.0;
                acc = 0.0;
                acc_n = 0;
                last_emit = Instant::now();
            }
        },
        |err| log::error!("microphone stream error: {err}"),
        None,
    )?;
    Ok(stream)
}
