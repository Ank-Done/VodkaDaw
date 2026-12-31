//! One voice of `synth`, and the small parts it is made of.
use crate::dsp::env::Adsr;
use crate::dsp::osc::{read, Tables};
use crate::dsp::Rng;

/// The most voices one oscillator can have.
pub const UNI: usize = 7;
/// Pitch, wave tables and the filter's aim are worked out once for this many frames; the sound itself for each.
pub const CTRL: usize = 16;

#[derive(Clone, Copy)]
pub struct Voice {
    pub key: u8,
    /// The pitch right now, as a note number; it walks to `target` by `step` for each frame.
    pub note: f32,
    pub target: f32,
    pub step: f32,
    /// Semitones above the note that are still to fall (the "pitch drop").
    pub bend: f32,
    pub vel: f32,
    pub age: u32,
    pub time: f32,
    /// True while it fades out fast because its place is needed.
    pub dying: bool,
    pub phase: [[f32; UNI]; 2],
    pub sub: f32,
    pub lfo: f32,
    pub lfo_hold: f32,
    pub noise: Rng,
    pub amp: Adsr,
    pub fenv: Adsr,
    /// The filter's frequency in its own measure; below 0 means "not set yet".
    pub g: f32,
    pub fl: [Flt2; 2],
    pub fr: [Flt2; 2],
    pub pan_l: f32,
    pub pan_r: f32,
}

impl Default for Voice {
    fn default() -> Self {
        Voice {
            key: 0, note: 60.0, target: 60.0, step: 0.0, bend: 0.0, vel: 0.0, age: 0, time: 0.0, dying: false, phase: [[0.0; UNI]; 2], sub: 0.0, lfo: 0.0, lfo_hold: 0.0,
            noise: Rng::new(1), amp: Adsr::default(), fenv: Adsr::default(), g: -1.0, fl: [Flt2::default(); 2], fr: [Flt2::default(); 2], pan_l: 1.0, pan_r: 1.0,
        }
    }
}

impl Voice {
    /// Fades the voice out in 4 ms, whatever its release.
    pub fn kill(&mut self, rate: f32) {
        self.dying = true;
        self.amp.set(0.001, 0.1, 0.0, 0.004, rate);
        self.amp.gate_off();
    }
}

/// The numbers of the state variable filter for one frame, shared by the left and the right side.
pub struct Flt {
    k: f32,
    a1: f32,
    a2: f32,
    a3: f32,
}
impl Flt {
    #[inline(always)]
    pub fn new(g: f32, q: f32) -> Flt {
        let k = 1.0 / q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        Flt { k, a1, a2: g * a1, a3: g * g * a1 }
    }
}

/// The filter's memory.
#[derive(Clone, Copy, Default)]
pub struct Flt2 {
    s1: f32,
    s2: f32,
}
impl Flt2 {
    /// `kind`: 0 and 1 low pass, 2 band pass, 3 high pass.
    #[inline(always)]
    pub fn run(&mut self, f: &Flt, x: f32, kind: usize) -> f32 {
        let v3 = x - self.s2;
        let v1 = f.a1 * self.s1 + f.a2 * v3;
        let v2 = self.s2 + f.a2 * self.s1 + f.a3 * v3;
        self.s1 = 2.0 * v1 - self.s1;
        self.s2 = 2.0 * v2 - self.s2;
        match kind {
            2 => v1 * f.k,
            3 => x - f.k * v1 - v2,
            _ => v2,
        }
    }
}

/// One sample of a wave: 0 sawtooth, 1 pulse, 2 triangle, 3 sine. `phase` runs from 0 to 1.
#[inline(always)]
pub fn wave(tabs: &Tables, kind: usize, level: usize, phase: f32, width: f32) -> f32 {
    match kind {
        0 => read(tabs.saw_table(level), phase),
        // A pulse is the difference of two sawtooth waves, one of them shifted by the pulse's width.
        1 => {
            let saw = tabs.saw_table(level);
            let shifted = phase + width;
            read(saw, phase) - read(saw, crate::dsp::frac(shifted))
        }
        2 => read(tabs.tri_table(level), phase),
        _ => tabs.sin(phase),
    }
}

/// A slow wave for moving things, -1 to 1: 0 sine, 1 triangle, 2 sawtooth down, 3 square, 4 a new random value on
/// each turn. `step` is how far the phase moves until the next call.
pub fn shape(kind: usize, phase: f32, hold: &mut f32, step: f32, rng: &mut Rng) -> f32 {
    match kind {
        0 => (phase * crate::dsp::TAU).sin(),
        1 => 1.0 - 4.0 * (phase - 0.5).abs(),
        2 => 1.0 - 2.0 * phase,
        3 => if phase < 0.5 { 1.0 } else { -1.0 },
        _ => {
            if phase + step >= 1.0 || *hold == 0.0 {
                *hold = rng.bi();
            }
            *hold
        }
    }
}
