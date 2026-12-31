//! The sound card. One thread of our own keeps a stream open and opens a new one when the device goes away or
//! the person chooses another; the thread of the sound card itself only ever calls `Engine::fill`.
mod device;
pub mod upsample;
pub mod rank;

use vodkadaw_engine::Engine;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// What the sound's thread tells the rest, in numbers that need no lock.
#[derive(Default)]
pub struct Meter {
    /// Samples per second the engine works at.
    pub rate: AtomicU32,
    /// Samples per second of the device that is open: the same, or a whole multiple (see `upsample::divider`).
    pub device_rate: AtomicU32,
    /// Frames the device asked for the last time.
    pub buffer: AtomicU32,
    /// How long after the device asks its first frame is heard, in microseconds.
    pub ahead_us: AtomicU32,
    /// What our own filter between the engine's rate and a faster device adds, in microseconds (see `upsample`).
    pub filter_us: AtomicU32,
    /// Buffers that came too late to be heard in time.
    pub dropouts: AtomicU32,
    /// The longest wait between two buffers, in microseconds.
    pub worst_gap_us: AtomicU32,
    pub callbacks: AtomicU64,
    pub frames: AtomicU64,
}

/// What the person chose. `None` is "the system's own": its default device, its own buffer.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Wish {
    pub device: Option<String>,
    pub buffer: Option<u32>,
}

/// What is running now, as the screens show it.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Now {
    pub device: String,
    pub rate: u32,
    pub buffer: u32,
    pub latency_ms: f32,
}

pub enum Told {
    /// The device is gone and no other could be opened yet.
    Lost,
    /// Sound plays on this device (again).
    Playing(String),
}

/// A new engine for a device with another rate. Whoever answers also keeps the other half, the remote.
pub type NewRate = Box<dyn Fn(u32) -> Engine + Send>;
pub type Tell = Box<dyn Fn(Told) + Send>;

pub struct Sound {
    pub meter: Arc<Meter>,
    wish: Arc<Mutex<Wish>>,
    /// Raised by whoever wants the stream opened anew.
    turn: Arc<AtomicU64>,
    /// Raised by the keeper after every try.
    tries: Arc<AtomicU64>,
    name: Arc<Mutex<String>>,
    quit: Arc<AtomicBool>,
    keeper: Mutex<Option<JoinHandle<()>>>,
}

impl Sound {
    /// `engine` plays at `rate` until a device asks for another one. With `silent` the device runs and gets zeros.
    pub fn start(engine: Arc<Mutex<Engine>>, rate: u32, wish: Wish, silent: bool, new_rate: NewRate, tell: Tell) -> Sound {
        let meter = Arc::new(Meter::default());
        meter.rate.store(rate, Relaxed);
        meter.device_rate.store(rate, Relaxed);
        let sound = Sound {
            meter: meter.clone(),
            wish: Arc::new(Mutex::new(wish)),
            turn: Arc::new(AtomicU64::new(0)),
            tries: Arc::new(AtomicU64::new(0)),
            name: Arc::new(Mutex::new(String::new())),
            quit: Arc::new(AtomicBool::new(false)),
            keeper: Mutex::new(None),
        };
        let keep = device::Keep { engine, meter, wish: sound.wish.clone(), turn: sound.turn.clone(), tries: sound.tries.clone(), name: sound.name.clone(), quit: sound.quit.clone(), silent, new_rate, tell };
        let thread = std::thread::Builder::new().name("vodkadaw-sound".into()).spawn(move || device::keep(keep)).ok();
        if let Ok(mut keeper) = sound.keeper.lock() {
            *keeper = thread;
        }
        sound
    }

    /// The names of the devices that can play.
    pub fn devices() -> Vec<String> {
        device::names()
    }

    pub fn now(&self) -> Now {
        let rate = self.meter.device_rate.load(Relaxed).max(1);
        let buffer = self.meter.buffer.load(Relaxed);
        // A key that is pressed waits for the next buffer (half of one on average, a whole one at worst) and then
        // for the way through the device. An estimate, and a low one: `ahead` is what the sound library reckons
        // from the frames that still wait in the buffer we share with the system. What comes after us (the
        // mixer of the system with its own period, a rate converter, the converter and the amplifier of the
        // card, the radio of wireless headphones) is not in it, and nothing here can measure it.
        let latency_ms = (self.meter.ahead_us.load(Relaxed) + self.meter.filter_us.load(Relaxed)) as f32 / 1000.0 + buffer as f32 * 1000.0 / rate as f32;
        Now { device: self.name.lock().map(|n| n.clone()).unwrap_or_default(), rate, buffer, latency_ms: (latency_ms * 10.0).round() / 10.0 }
    }

    /// Changes what the person chose and waits until the device runs that way (or could not be opened).
    pub fn set(&self, wish: Wish) -> Now {
        // The same wish again (the screens send it at every start): the stream stays as it is, without a gap.
        if self.wish() == wish && !self.now().device.is_empty() {
            return self.now();
        }
        let before = self.tries.load(Relaxed);
        if let Ok(mut mine) = self.wish.lock() {
            *mine = wish;
        }
        self.turn.fetch_add(1, Relaxed);
        let until = Instant::now() + Duration::from_secs(5);
        while self.tries.load(Relaxed) == before && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        // The first buffers say how large they are and how late they are heard.
        let seen = self.meter.callbacks.load(Relaxed);
        let until = Instant::now() + Duration::from_millis(400);
        while self.meter.callbacks.load(Relaxed) < seen + 8 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        self.now()
    }

    pub fn wish(&self) -> Wish {
        self.wish.lock().map(|w| w.clone()).unwrap_or_default()
    }

    /// Closes the device. Called once, when the program ends.
    pub fn stop(&self) {
        self.quit.store(true, Relaxed);
        if let Some(thread) = self.keeper.lock().ok().and_then(|mut k| k.take()) {
            let _ = thread.join();
        }
    }
}
