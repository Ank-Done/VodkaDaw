//! Small building blocks that every instrument and effect shares. Plain maths on `f32`, nothing here allocates
//! after it was made.
pub mod biquad;
pub mod delay;
pub mod env;
pub mod half;
pub mod osc;
pub mod pitch;
pub mod psola;
pub mod stretch;
pub mod svf;

/// The engine works in blocks of this many frames: short enough that a knob feels direct (1.5 ms at 44.1 kHz), long
/// enough that the work per block is small beside the sound itself.
pub const BLOCK: usize = 64;
pub const TAU: f32 = std::f32::consts::TAU;

pub fn db_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}
pub fn gain_db(gain: f32) -> f32 {
    20.0 * gain.max(1e-9).log10()
}
/// The fader's law: its lowest place, -60 dB, is silence and not a whisper.
pub fn fader(db: f32) -> f32 {
    if db <= -59.9 { 0.0 } else { db_gain(db) }
}
pub fn midi_hz(note: f32) -> f32 {
    440.0 * 2f32.powf((note - 69.0) / 12.0)
}
pub fn semis(st: f32) -> f32 {
    2f32.powf(st / 12.0)
}
/// Balance for a stereo signal: the centre leaves both sides alone, a turn to one side lowers only the other.
/// The falling side follows a quarter circle, so a turned sound keeps its weight.
pub fn balance(pan: f32) -> (f32, f32) {
    let a = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    ((a.cos() * std::f32::consts::SQRT_2).min(1.0), (a.sin() * std::f32::consts::SQRT_2).min(1.0))
}
/// Cheap soft clipper that stays inside -1..1 and is close to tanh for small input.
#[inline(always)]
pub fn soft(x: f32) -> f32 {
    x / (1.0 + x.abs())
}
/// tanh by a rational fit: within 2 % of the real one, monotonic, and exactly ±1 beyond ±3.
#[inline(always)]
pub fn tanh(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    let x2 = x * x;
    x * (27.0 + x2) / (27.0 + 9.0 * x2)
}
/// The part of a number after the point, always 0 to 1 (also for negative numbers): where a wave stands in its
/// turn. The standard library's `floor` and `fract` are calls into a library on processors without SSE 4.1, which
/// is what a plain build is made for; a wave that asks on every sample pays for that. This is three instructions.
#[inline(always)]
pub fn frac(x: f32) -> f32 {
    let whole = x as i32 as f32;
    let part = x - whole;
    if part < 0.0 { part + 1.0 } else { part }
}

/// One pole low pass coefficient for a cutoff in Hz: `y += c * (x - y)`.
pub fn pole(hz: f32, rate: f32) -> f32 {
    1.0 - (-TAU * hz / rate).exp()
}
/// The factor per sample that lets a level fall to 37 % in `seconds`.
pub fn fall(seconds: f32, rate: f32) -> f32 {
    (-1.0 / (seconds.max(1e-5) * rate)).exp()
}
#[inline(always)]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// Numbers so small that the processor would slow down on them are turned into zero.
#[inline(always)]
pub fn tiny(x: f32) -> f32 {
    if x.abs() < 1e-20 { 0.0 } else { x }
}

/// A small seeded generator (mulberry32, as the games' songs use): the same project must give the same samples on
/// every machine and on every run.
#[derive(Clone, Copy, Debug)]
pub struct Rng(pub u32);
impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng(seed)
    }
    #[inline(always)]
    pub fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        t ^ (t >> 14)
    }
    /// 0 to 1.
    #[inline(always)]
    pub fn uni(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 * (1.0 / 16_777_216.0)
    }
    /// -1 to 1: white noise.
    #[inline(always)]
    pub fn bi(&mut self) -> f32 {
        self.uni() * 2.0 - 1.0
    }
}

/// What a unit needs to know about the moment it plays in.
#[derive(Clone, Copy, Debug)]
pub struct Ctx {
    pub rate: f32,
    pub bpm: f32,
    pub beats_per_bar: u32,
    /// Where the song stands at the start of this block, in quarter notes.
    pub beat: f64,
    pub playing: bool,
    /// The notes of the song's key, one bit for each of the twelve (bit 0 is C). All twelve when it has none.
    pub key: u16,
}
impl Ctx {
    pub fn new(rate: f32) -> Self {
        Ctx { rate, bpm: 120.0, beats_per_bar: 4, beat: 0.0, playing: false, key: 0xFFF }
    }
}
