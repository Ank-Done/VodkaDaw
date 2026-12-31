//! `reverb`: a room made of eight delay lines that feed each other.
//!
//! A single line that feeds itself rings at its own pitch: a pipe, not a room. Here eight lines of lengths that
//! share no common measure are mixed into each other after every round (each line gets the same share of all
//! eight, with signs that keep the energy), so an echo is split eight ways on each round and soon there are too
//! many to tell apart. Four small smearing filters at the door make the first echoes dense, and the lines' lengths
//! drift slowly, which keeps any pitch from building up.
use crate::dsp::biquad::{Biquad, Shape};
use crate::dsp::delay::{AllPass, Delay};
use crate::dsp::{pole, tiny, Ctx, TAU};
use crate::units::specs::fx::reverb::*;
use crate::units::Effect;

/// The lines' lengths in milliseconds for a room of middle size.
const LINES: [f32; 8] = [29.7, 37.1, 41.1, 43.7, 53.3, 59.9, 67.3, 73.1];
const SMEAR: [f32; 4] = [4.77, 3.59, 12.73, 9.31];

pub struct Reverb {
    rate: f32,
    p: [f32; WIDTH + 1],
    pre: [Delay; 2],
    smear: [[AllPass; 4]; 2],
    lines: [Delay; 8],
    /// Each line's length right now, in frames; it walks slowly to where the size knob wants it.
    len: [f32; 8],
    dark: [f32; 8],
    cut: [Biquad; 2],
    drift: [f32; 4],
    /// Frames of silence in: when the tail must be over, the work can rest.
    idle: usize,
}

impl Reverb {
    pub fn new(rate: f32) -> Reverb {
        let ms = |x: f32| (x * 0.001 * rate) as usize;
        let mut r = Reverb {
            rate,
            p: [0.0; WIDTH + 1],
            pre: [Delay::new(ms(260.0)), Delay::new(ms(260.0))],
            smear: [0, 1].map(|side| [0, 1, 2, 3].map(|k| AllPass::new(ms(SMEAR[k] * if side == 0 { 1.0 } else { 1.08 }), 0.6))),
            lines: LINES.map(|x| Delay::new(ms(x * 1.75) + 32)),
            len: [0.0; 8],
            dark: [0.0; 8],
            cut: [Biquad::default(); 2],
            drift: [0.0, 0.25, 0.5, 0.75],
            idle: usize::MAX / 2,
        };
        for (i, param) in params().iter().enumerate() {
            r.p[i] = param.default;
        }
        r
    }
    fn want(&self, k: usize) -> f32 {
        LINES[k] * 0.001 * self.rate * (0.35 + 1.3 * self.p[SIZE])
    }
}

impl Effect for Reverb {
    fn set(&mut self, param: usize, value: f32) {
        if let Some(p) = self.p.get_mut(param) {
            *p = value;
        }
    }
    fn process(&mut self, _: &Ctx, left: &mut [f32], right: &mut [f32], _: Option<(&[f32], &[f32])>) {
        let (rate, p) = (self.rate, self.p);
        let loud = left.iter().chain(right.iter()).any(|x| x.abs() > 1e-6);
        self.idle = if loud { 0 } else { self.idle.saturating_add(left.len()) };
        if self.idle > ((p[DECAY] * 1.6 + 1.0) * rate) as usize {
            left.fill(0.0);
            right.fill(0.0);
            return;
        }
        let cut = Biquad::new(Shape::HighPass, rate, p[LOW_CUT], 0.7, 0.0).c;
        self.cut[0].c = cut;
        self.cut[1].c = cut;
        let pre = (p[PREDELAY] * rate) as usize + 1;
        // Highs die sooner than lows, as in a room with soft walls.
        let damp = pole(18_000.0 * (1.0 - p[DAMP]).powi(2) + 900.0, rate);
        let walk = pole(3.0, rate);
        let sway = p[MOD] * 0.0009 * rate;
        let mut keep = [0f32; 8];
        for k in 0..8 {
            if self.len[k] == 0.0 {
                self.len[k] = self.want(k);
            }
            // After `decay` seconds the sound is 60 dB down: each round takes its share of that.
            keep[k] = 0.001f32.powf(self.want(k) / rate / p[DECAY]);
        }
        let width = p[WIDTH];
        for i in 0..left.len() {
            let mut input = [0f32; 2];
            for (side, x) in [left[i], right[i]].into_iter().enumerate() {
                self.pre[side].push(self.cut[side].run(x));
                let mut y = self.pre[side].read(pre);
                for ap in &mut self.smear[side] {
                    y = ap.run(y);
                }
                input[side] = y;
            }
            // Four slow turns at paces that share no beat, so the swaying never repeats within a tail.
            for (d, hz) in self.drift.iter_mut().zip([0.37, 0.53, 0.71, 0.91]) {
                *d += hz / rate;
                *d = crate::dsp::frac(*d);
            }
            let mut out = [0f32; 8];
            for k in 0..8 {
                self.len[k] += walk * (self.want(k) - self.len[k]);
                // Every second line sways a little, each at its own pace.
                let off = if k % 2 == 0 { sway * (self.drift[k / 2] * TAU).sin() } else { 0.0 };
                let x = self.lines[k].tap(self.len[k] + off + sway + 1.0);
                self.dark[k] += damp * (x - self.dark[k]);
                out[k] = self.dark[k] * keep[k];
            }
            // The mix: each line gets the sum or difference of all, by a pattern in which no round favours a line.
            let mut v = out;
            for span in [1, 2, 4] {
                let mut k = 0;
                while k < 8 {
                    for j in k..k + span {
                        let (a, b) = (v[j], v[j + span]);
                        v[j] = a + b;
                        v[j + span] = a - b;
                    }
                    k += span * 2;
                }
            }
            const SHARE: f32 = 0.353_553_4;
            for k in 0..8 {
                self.lines[k].push(tiny(v[k] * SHARE + input[k % 2] * 0.5));
            }
            let l = out[0] - out[3] + out[4] - out[7];
            let r = out[1] - out[2] + out[5] - out[6];
            let (mid, side) = ((l + r) * 0.5, (l - r) * 0.5 * width);
            left[i] = (mid + side) * 0.5;
            right[i] = (mid - side) * 0.5;
        }
    }
    fn reset(&mut self) {
        self.pre.iter_mut().chain(self.lines.iter_mut()).for_each(|d| d.clear());
        self.smear.iter_mut().flatten().for_each(|a| a.clear());
        self.cut.iter_mut().for_each(|c| c.reset());
        self.dark = [0.0; 8];
        self.idle = usize::MAX / 2;
    }
}
