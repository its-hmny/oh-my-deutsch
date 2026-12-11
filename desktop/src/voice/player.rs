//! Playback of synthesised speech through the default output device, with cpal
//! (the same version GPUI Kit's microphone uses).
//!
//! A [`Clip`] can still be growing while it plays: the synthesiser appends one
//! sentence at a time, and the player waits at the end until the clip is
//! complete.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait as _, HostTrait as _, StreamTrait as _};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};

/// Mono audio that may still be growing.
pub struct Clip {
    samples: Mutex<Vec<f32>>,
    sample_rate: u32,
    complete: AtomicBool,
    cancelled: AtomicBool,
}

impl Clip {
    pub fn new(sample_rate: u32) -> Arc<Self> {
        Arc::new(Self {
            samples: Mutex::new(Vec::new()),
            sample_rate,
            complete: AtomicBool::new(false),
            cancelled: AtomicBool::new(false),
        })
    }

    pub fn push(&self, samples: &[f32]) {
        self.lock().extend_from_slice(samples);
    }

    /// No more samples will be added.
    pub fn finish(&self) {
        self.complete.store(true, Ordering::Release);
    }

    /// Asks the synthesiser filling this clip to stop.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }

    pub fn is_complete(&self) -> bool {
        self.complete.load(Ordering::Acquire)
    }

    pub fn len(&self) -> usize {
        self.lock().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// A copy of the samples so far.
    pub fn samples(&self) -> Vec<f32> {
        self.lock().clone()
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<f32>> {
        self.samples.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Plays through the default output device.
#[derive(Default)]
pub struct Player {
    stream: Option<cpal::Stream>,
    done: Arc<AtomicBool>,
}

impl Player {
    /// Starts playing `clip`, replacing anything playing.
    pub fn play(&mut self, clip: Arc<Clip>) -> Result<(), String> {
        self.stop();
        let device = cpal::default_host().default_output_device().ok_or("no audio output device")?;
        let supported = device.default_output_config().map_err(|err| err.to_string())?;
        let format = supported.sample_format();
        let config: StreamConfig = supported.into();
        let done = Arc::new(AtomicBool::new(false));
        let stream = match format {
            SampleFormat::F32 => build::<f32>(&device, &config, clip, done.clone()),
            SampleFormat::I16 => build::<i16>(&device, &config, clip, done.clone()),
            SampleFormat::U16 => build::<u16>(&device, &config, clip, done.clone()),
            SampleFormat::I32 => build::<i32>(&device, &config, clip, done.clone()),
            other => return Err(format!("unsupported output format {other}")),
        }?;
        stream.play().map_err(|err| err.to_string())?;
        self.stream = Some(stream);
        self.done = done;
        Ok(())
    }

    pub fn stop(&mut self) {
        self.stream = None;
        self.done.store(true, Ordering::Release);
    }

    /// Whether a clip is still playing, or waiting for more samples.
    pub fn is_playing(&self) -> bool {
        self.stream.is_some() && !self.done.load(Ordering::Acquire)
    }
}

fn build<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    clip: Arc<Clip>,
    done: Arc<AtomicBool>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels as usize;
    // `OMD_VOICE_MUTE` plays silence with the same timing, for test runs.
    let volume = if std::env::var_os("OMD_VOICE_MUTE").is_some() { 0.0 } else { 1.0 };
    // How far through the clip one output frame moves, e.g. 22050 / 48000.
    let step = clip.sample_rate() as f64 / config.sample_rate.0 as f64;
    let mut position = 0.0f64;
    let error_done = done.clone();
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _| {
                // Never block the audio thread: on contention, play silence this round.
                let Ok(samples) = clip.samples.try_lock() else {
                    data.fill(T::from_sample(0.0));
                    return;
                };
                for frame in data.chunks_mut(channels) {
                    let index = position as usize;
                    let value = if index + 1 < samples.len() {
                        let fraction = (position - index as f64) as f32;
                        position += step;
                        volume * (samples[index] * (1.0 - fraction) + samples[index + 1] * fraction)
                    } else {
                        if clip.is_complete() {
                            done.store(true, Ordering::Release);
                        }
                        0.0
                    };
                    frame.fill(T::from_sample(value));
                }
            },
            move |_| error_done.store(true, Ordering::Release),
            None,
        )
        .map_err(|err| err.to_string())
}
