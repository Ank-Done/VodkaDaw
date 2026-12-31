//! The sound card, through cpal: WASAPI on Windows, CoreAudio on a Mac, ALSA or PipeWire on Linux.
use super::{Meter, NewRate, Tell, Told, Wish};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, ErrorKind, FromSample, SampleFormat, SizedSample, SupportedBufferSize};
use vodkadaw_engine::Engine;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Tries for a device this often while there is none.
const RETRY: Duration = Duration::from_millis(1000);
/// A stream that has asked for nothing for this long is dead, whatever it says.
const SILENT: Duration = Duration::from_millis(1500);
/// How often we look whether the system plays on another device now (headphones were plugged in).
const LOOK: Duration = Duration::from_millis(2000);
/// Frames made at a time. The engine works in blocks of 64 anyway; this only bounds our own scratch space.
const SCRATCH: usize = 2048;

pub use super::upsample::divider;
use super::upsample::Upsample;

pub(super) struct Keep {
    pub engine: Arc<Mutex<Engine>>,
    pub meter: Arc<Meter>,
    pub wish: Arc<Mutex<Wish>>,
    pub turn: Arc<AtomicU64>,
    pub tries: Arc<AtomicU64>,
    pub name: Arc<Mutex<String>>,
    pub quit: Arc<AtomicBool>,
    pub silent: bool,
    pub new_rate: NewRate,
    pub tell: Tell,
}

struct Open {
    _stream: cpal::Stream,
    name: String,
}

fn name_of(device: &cpal::Device) -> String {
    device.description().map(|d| d.name().to_string()).unwrap_or_else(|_| "?".into())
}

pub(super) fn names() -> Vec<String> {
    let mut all: Vec<String> = cpal::default_host().output_devices().map(|list| list.map(|d| name_of(&d)).collect()).unwrap_or_default();
    all.dedup();
    all
}

fn default_name() -> Option<String> {
    cpal::default_host().default_output_device().map(|d| name_of(&d))
}

fn open(k: &Keep, wish: &Wish, broken: &Arc<AtomicBool>) -> Result<Open, cpal::Error> {
    let host = cpal::default_host();
    // A device that was chosen and is not there (its cable is out) gives way to the system's own.
    let named = wish.device.as_ref().and_then(|want| host.output_devices().ok()?.find(|d| name_of(d) == *want));
    let device = named.or_else(|| host.default_output_device()).ok_or(cpal::Error::new(ErrorKind::DeviceNotAvailable))?;
    let supported = device.default_output_config()?;
    let format = supported.sample_format();
    let mut config = supported.config();
    let fixed = wish.buffer.filter(|frames| *frames > 0).map(|frames| match supported.buffer_size() {
        SupportedBufferSize::Range { min, max } => frames.clamp(*min, *max),
        SupportedBufferSize::Unknown => frames,
    });
    let device_rate = config.sample_rate;
    let rate = device_rate / divider(device_rate);
    k.meter.device_rate.store(device_rate, Relaxed);
    // The rate of the device (divided, if it is very high) is the rate of the plan: another rate means another engine. No stream runs now
    // (the old one was closed before this function was called), so the engine is free.
    if k.meter.rate.load(Relaxed) != rate {
        let fresh = (k.new_rate)(rate);
        if let Ok(mut engine) = k.engine.lock() {
            *engine = fresh;
        }
        k.meter.rate.store(rate, Relaxed);
    }
    let name = name_of(&device);
    let build = |config: cpal::StreamConfig| match format {
        SampleFormat::F32 => stream::<f32>(&device, config, k, broken),
        SampleFormat::I16 => stream::<i16>(&device, config, k, broken),
        SampleFormat::U16 => stream::<u16>(&device, config, k, broken),
        SampleFormat::I32 => stream::<i32>(&device, config, k, broken),
        SampleFormat::U8 => stream::<u8>(&device, config, k, broken),
        _ => Err(cpal::Error::new(ErrorKind::UnsupportedConfig)),
    };
    let stream = match fixed {
        Some(frames) => {
            config.buffer_size = BufferSize::Fixed(frames);
            // A size the device refuses must not leave the person without sound: then its own size it is.
            build(config.clone()).or_else(|_| {
                config.buffer_size = BufferSize::Default;
                build(config.clone())
            })?
        }
        None => build(config)?,
    };
    k.meter.dropouts.store(0, Relaxed);
    k.meter.worst_gap_us.store(0, Relaxed);
    stream.play()?;
    Ok(Open { _stream: stream, name })
}

fn stream<T: SizedSample + FromSample<f32>>(device: &cpal::Device, config: cpal::StreamConfig, k: &Keep, broken: &Arc<AtomicBool>) -> Result<cpal::Stream, cpal::Error> {
    let channels = usize::from(config.channels).max(1);
    let rate = f64::from(config.sample_rate);
    // Made here, before the stream runs: the callback itself never asks for memory.
    let mut up = Upsample::new(divider(config.sample_rate) as usize);
    k.meter.filter_us.store((up.delay(rate) * 1e6) as u32, Relaxed);
    let (engine, meter, silent) = (k.engine.clone(), k.meter.clone(), k.silent);
    let rate_of_engine = config.sample_rate / divider(config.sample_rate);
    let mut scratch = vec![0f32; SCRATCH * 2];
    let mut ranked = false;
    let mut before: Option<cpal::StreamInstant> = None;
    let data = move |out: &mut [T], info: &cpal::OutputCallbackInfo| {
        if !ranked {
            // The first buffer: only now we are on the thread that the sound library made.
            ranked = true;
            super::rank::raise_this_thread();
        }
        let frames = out.len() / channels;
        let stamp = info.timestamp();
        // How long after this call the first frame is heard. A device that claims more than two seconds is wrong.
        let ahead = stamp.playback.saturating_duration_since(stamp.callback).as_secs_f64().min(2.0);
        meter.ahead_us.store((ahead * 1e6) as u32, Relaxed);
        meter.buffer.store(frames as u32, Relaxed);
        if let Some(before) = before {
            let gap = stamp.callback.saturating_duration_since(before).as_secs_f64();
            meter.worst_gap_us.fetch_max((gap * 1e6) as u32, Relaxed);
            // The device asks once for each buffer. Twice the time of a buffer without a call: one was missed.
            if gap > 2.0 * frames as f64 / rate + 0.001 {
                meter.dropouts.fetch_add(1, Relaxed);
            }
        }
        before = Some(stamp.callback);
        meter.callbacks.fetch_add(1, Relaxed);
        meter.frames.fetch_add(frames as u64, Relaxed);
        // Nobody else holds the engine while a stream runs. If somebody does, a buffer of silence harms less than waiting.
        let Ok(mut engine) = engine.try_lock() else {
            out.fill(T::EQUILIBRIUM);
            return;
        };
        let put = |to: &mut [T], left: f32, right: f32| {
            if channels == 1 {
                to[0] = T::from_sample_((left + right) * 0.5);
            } else {
                to[0] = T::from_sample_(left);
                to[1] = T::from_sample_(right);
                to[2..].fill(T::EQUILIBRIUM);
            }
        };
        for part in out.chunks_mut(SCRATCH * channels) {
            let wanted = part.len() / channels;
            let made = &mut scratch[..up.fresh(wanted) * 2];
            engine.fill(made);
            if silent {
                made.fill(0.0);
            } else {
                // The person's own voice, when they asked to hear it. Off, this is one look at a flag.
                crate::mic::monitor().mix(made, rate_of_engine);
            }
            up.run(made, wanted, |i, left, right| put(&mut part[i * channels..(i + 1) * channels], left, right));
        }
    };
    let (broken, meter) = (broken.clone(), k.meter.clone());
    let failed = move |error: cpal::Error| match error.kind() {
        ErrorKind::Xrun => {
            meter.dropouts.fetch_add(1, Relaxed);
        }
        // A Mac that moved the stream to new headphones by itself goes on.
        ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged => {}
        _ => broken.store(true, Relaxed),
    };
    device.build_output_stream(config, data, failed, Some(Duration::from_secs(3)))
}

/// Runs the engine into nothing at the pace of a clock while no device can be opened: the song goes on, the
/// screens move, and the sound is back at the right place when headphones are plugged in again.
struct NullPump {
    since: Option<Instant>,
    made: u64,
    scratch: Vec<f32>,
}

impl NullPump {
    fn pump(&mut self, k: &Keep) {
        let rate = k.meter.rate.load(Relaxed).max(8000) as f64;
        let since = *self.since.get_or_insert_with(Instant::now);
        let mut due = (since.elapsed().as_secs_f64() * rate) as u64;
        // A program that stood still (a sleeping laptop) does not get the lost time made up.
        if due > self.made + (rate as u64) * 2 {
            self.since = Some(Instant::now());
            (self.made, due) = (0, 0);
        }
        let Ok(mut engine) = k.engine.lock() else { return };
        while self.made < due {
            engine.fill(&mut self.scratch);
            self.made += (self.scratch.len() / 2) as u64;
        }
    }
}

/// Runs until `quit`.
pub(super) fn keep(k: Keep) {
    let broken = Arc::new(AtomicBool::new(false));
    let mut stream: Option<Open> = None;
    let mut null = NullPump { since: None, made: 0, scratch: vec![0.0; 480 * 2] };
    let mut seen_turn = k.turn.load(Relaxed);
    let mut tried_at: Option<Instant> = None;
    let (mut moved_at, mut frames, mut looked_at) = (Instant::now(), 0u64, Instant::now());
    let mut lost_told = false;
    while !k.quit.load(Relaxed) {
        let now = Instant::now();
        let wish = k.wish.lock().map(|w| w.clone()).unwrap_or_default();
        let turn = k.turn.load(Relaxed);
        if turn != seen_turn {
            // The person chose another device or buffer. Closing comes first: two streams must never hold the engine.
            seen_turn = turn;
            stream = None;
            tried_at = None;
        }
        if let Some(open) = &stream {
            let newest = k.meter.frames.load(Relaxed);
            if newest != frames {
                (moved_at, frames) = (now, newest);
            }
            let mut gone = broken.swap(false, Relaxed) || now - moved_at > SILENT;
            if !gone && wish.device.is_none() && now - looked_at > LOOK {
                looked_at = now;
                gone = default_name().is_some_and(|name| name != open.name);
            }
            if gone {
                stream = None;
                tried_at = None;
            }
        }
        if stream.is_none() && tried_at.is_none_or(|at| now - at >= RETRY) {
            tried_at = Some(now);
            match open(&k, &wish, &broken) {
                Ok(opened) => {
                    if let Ok(mut name) = k.name.lock() {
                        name.clone_from(&opened.name);
                    }
                    (k.tell)(Told::Playing(opened.name.clone()));
                    lost_told = false;
                    (moved_at, frames, looked_at) = (now, k.meter.frames.load(Relaxed), now);
                    null.since = None;
                    stream = Some(opened);
                }
                Err(_) => {
                    if !lost_told {
                        lost_told = true;
                        if let Ok(mut name) = k.name.lock() {
                            name.clear();
                        }
                        (k.tell)(Told::Lost);
                    }
                }
            }
            k.tries.fetch_add(1, Relaxed);
        }
        if stream.is_none() {
            null.pump(&k);
        }
        std::thread::sleep(Duration::from_millis(if stream.is_some() { 50 } else { 5 }));
    }
}
