//! `sampler`: plays a sound from a file. Tuned across the keys, as a one shot, or cut into slices that lie on
//! the keys one after the other. Between two samples of the file it reads along a curve through four of them,
//! which keeps the highs that a straight line would dull.
use super::{take, Slot};
use crate::dsp::delay::hermite;
use crate::dsp::env::Adsr;
use crate::dsp::svf::{q_for, Svf};
use crate::dsp::{balance, db_gain, semis, Ctx};
use crate::sound::Sound;
use crate::units::specs::keys::sampler::*;
use crate::units::{Instrument, NoteOn};
use std::sync::Arc;

#[derive(Clone, Copy, Default)]
struct Voice {
    key: u8,
    vel: f32,
    age: u32,
    dying: bool,
    /// Where it reads, in frames of the file, and how far it moves for each frame of output (negative: backwards).
    pos: f64,
    step: f64,
    /// The part of the file this voice may play.
    lo: f64,
    hi: f64,
    /// Lets go of the key only matter in the "keys" mode.
    free: bool,
    env: Adsr,
    fl: Svf,
    fr: Svf,
    gl: f32,
    gr: f32,
}

impl Slot for Voice {
    fn done(&self) -> bool {
        self.env.done()
    }
    fn released(&self) -> bool {
        self.env.released()
    }
    fn age(&self) -> u32 {
        self.age
    }
    fn dying(&self) -> bool {
        self.dying
    }
    fn kill(&mut self, rate: f32) {
        self.dying = true;
        self.env.set(0.001, 0.1, 1.0, 0.004, rate);
        self.env.gate_off();
    }
}

const VOICES: usize = 20;

pub struct Sampler {
    rate: f32,
    sound: Option<Arc<Sound>>,
    p: [f32; LEVEL + 1],
    voices: [Voice; VOICES],
    age: u32,
    sounding: u32,
}

impl Sampler {
    pub fn new(rate: f32, sound: Option<Arc<Sound>>) -> Sampler {
        let mut s = Sampler { rate, sound: sound.filter(|s| s.frames() > 8), p: [0.0; LEVEL + 1], voices: [Voice::default(); VOICES], age: 0, sounding: 0 };
        for (i, param) in params().iter().enumerate() {
            s.p[i] = param.default;
        }
        s
    }
    /// The chosen part of the file, in frames.
    fn region(&self, frames: usize) -> (f64, f64) {
        let last = (frames - 2) as f64;
        let lo = (self.p[START].min(self.p[END]) as f64 * last).clamp(1.0, last - 4.0);
        let hi = (self.p[START].max(self.p[END]) as f64 * last).clamp(lo + 4.0, last);
        (lo, hi)
    }
}

/// One frame of the file at a place between its samples.
#[inline(always)]
fn read(sound: &Sound, pos: f64) -> (f32, f32) {
    let whole = pos as usize;
    let f = (pos - whole as f64) as f32;
    let (a, b, c, d) = (sound.at(whole.saturating_sub(1)), sound.at(whole), sound.at(whole + 1), sound.at(whole + 2));
    (hermite(a.0, b.0, c.0, d.0, f), hermite(a.1, b.1, c.1, d.1, f))
}

impl Instrument for Sampler {
    fn set(&mut self, param: usize, value: f32) {
        if let Some(p) = self.p.get_mut(param) {
            *p = value;
        }
    }

    fn note_on(&mut self, n: &NoteOn) {
        let Some(sound) = &self.sound else { return };
        let p = &self.p;
        let mode = p[MODE] as usize;
        let (mut lo, mut hi) = self.region(sound.frames());
        let mut pitch = p[PITCH] + p[FINE] / 100.0;
        if mode == 2 {
            // Slices: the root key plays the first, the next key the second, and so on, all at the file's own pitch.
            let count = p[SLICES].max(1.0) as i32;
            let which = n.key as i32 - n.root as i32;
            if which < 0 || which >= count {
                return;
            }
            let each = (hi - lo) / count as f64;
            (lo, hi) = (lo + each * which as f64, lo + each * (which + 1) as f64);
        } else {
            pitch += n.key as f32 - n.root as f32;
        }
        let speed = semis(pitch) as f64 * sound.rate as f64 / self.rate as f64;
        let back = p[REVERSE] >= 0.5;
        let (l, r) = balance(n.pan);
        let amp = (1.0 - p[VELOCITY] * (1.0 - n.vel)) * db_gain(p[LEVEL]);
        let i = take(&mut self.voices[..], 16, self.rate);
        self.age += 1;
        let mut v = Voice { key: n.key, vel: n.vel, age: self.age, pos: if back { hi } else { lo }, step: if back { -speed } else { speed }, lo, hi, free: mode != 0, gl: l * amp, gr: r * amp, fl: Svf::new(), fr: Svf::new(), ..Voice::default() };
        v.env.set(self.p[ATTACK], self.p[DECAY], self.p[SUSTAIN], self.p[RELEASE], self.rate);
        v.env.restart();
        self.voices[i] = v;
    }

    fn note_off(&mut self, key: u8) {
        for v in self.voices.iter_mut().filter(|v| v.key == key && !v.free) {
            v.env.gate_off();
        }
    }

    fn all_off(&mut self, choke: bool) {
        let rate = self.rate;
        for v in self.voices.iter_mut().filter(|v| !v.env.done()) {
            if choke { v.kill(rate) } else { v.env.gate_off() }
        }
    }

    fn render(&mut self, _: &Ctx, left: &mut [f32], right: &mut [f32]) {
        let Some(sound) = &self.sound else { return };
        if self.voices.iter().all(|v| v.env.done()) {
            self.sounding = 0;
            return;
        }
        let (p, rate) = (&self.p, self.rate);
        let looped = p[LOOP] as usize;
        let filter = p[FILTER_TYPE] as usize;
        let q = q_for(p[RESO]);
        for v in self.voices.iter_mut().filter(|v| !v.env.done()) {
            // The loop lies inside the voice's part; near its end the sound of its start is faded in, so that the
            // jump back is not heard.
            let span = v.hi - v.lo;
            let a = v.lo + span * p[LOOP_START].min(p[LOOP_END]) as f64;
            let b = (v.lo + span * p[LOOP_START].max(p[LOOP_END]) as f64).max(a + 8.0).min(v.hi);
            let cross = ((b - a) * p[LOOP_FADE] as f64).min(a - 1.0).max(0.0);
            // At the ends of the part the sound is faded over a few milliseconds: a file cut in mid-wave would click.
            let edge = (0.003 * rate as f64 * v.step.abs()).max(4.0);
            if filter != 0 {
                v.fl.set(p[CUTOFF], q, rate);
                v.fr.set(p[CUTOFF], q, rate);
            }
            for i in 0..left.len() {
                let (mut l, mut r) = read(sound, v.pos);
                let mut near = ((v.pos - v.lo).min(v.hi - v.pos) / edge).clamp(0.0, 1.0) as f32;
                if looped == 1 && v.step > 0.0 && a < b {
                    if v.pos > b - cross && cross > 0.0 {
                        let w = ((v.pos - (b - cross)) / cross) as f32;
                        let (l2, r2) = read(sound, v.pos - (b - a));
                        (l, r) = (l + (l2 - l) * w, r + (r2 - r) * w);
                    }
                    if v.pos < b {
                        near = near.max(((v.pos - v.lo) / edge).clamp(0.0, 1.0) as f32);
                    }
                }
                if filter != 0 {
                    v.fl.run(l);
                    v.fr.run(r);
                    (l, r) = match filter {
                        1 => (v.fl.low, v.fr.low),
                        2 => (v.fl.band_unit(), v.fr.band_unit()),
                        _ => (v.fl.high, v.fr.high),
                    };
                }
                let amp = v.env.next() * near;
                left[i] += l * amp * v.gl;
                right[i] += r * amp * v.gr;
                v.pos += v.step;
                match looped {
                    1 if v.step > 0.0 && v.pos >= b => v.pos -= b - a,
                    2 if v.pos >= b || v.pos <= a => {
                        // Back and forth: turn round at both ends of the loop.
                        if (v.pos >= b && v.step > 0.0) || (v.pos <= a && v.step < 0.0) {
                            v.step = -v.step;
                            v.pos += 2.0 * v.step;
                        }
                    }
                    _ => {}
                }
                if v.pos >= v.hi || v.pos <= v.lo {
                    v.env = Adsr::default();
                    break;
                }
            }
        }
        self.sounding = self.voices.iter().filter(|v| !v.env.done()).count() as u32;
    }

    fn voices(&self) -> u32 {
        self.sounding
    }

    fn reset(&mut self) {
        self.voices = [Voice::default(); VOICES];
        self.sounding = 0;
    }
}
