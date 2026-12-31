//! `delay`: repeats in time with the song, and `chorus`, which is a very short delay that moves.
use crate::dsp::delay::Delay;
use crate::dsp::{pole, tiny, Ctx, TAU};
use crate::units::specs::fx::{chorus, delay};
use crate::units::Effect;

/// The length of each choice of "time" in quarter notes.
pub fn time_beats(choice: usize, beats_per_bar: u32) -> f64 {
    [0.125, 1.0 / 6.0, 0.25, 1.0 / 3.0, 0.375, 0.5, 0.75, 2.0 / 3.0, 1.0, 1.5, 2.0, beats_per_bar.max(1) as f64][choice.min(11)]
}

/// The longest wait in seconds. A time that would be longer is halved until it fits.
const LONGEST: f32 = 8.0;

pub struct Echo {
    rate: f32,
    p: [f32; delay::MOD + 1],
    lines: [Delay; 2],
    /// The wait in frames right now. It walks to its aim, so a change of time or tempo bends the pitch for a
    /// moment, like a tape, instead of clicking.
    wait: f32,
    tone: [f32; 2],
    low: [f32; 2],
    wob: f32,
    idle: usize,
}

impl Echo {
    pub fn new(rate: f32) -> Echo {
        let room = (LONGEST * rate) as usize + 64;
        let mut e = Echo { rate, p: [0.0; delay::MOD + 1], lines: [Delay::new(room), Delay::new(room)], wait: 0.0, tone: [0.0; 2], low: [0.0; 2], wob: 0.0, idle: usize::MAX / 2 };
        for (i, param) in delay::params().iter().enumerate() {
            e.p[i] = param.default;
        }
        e
    }
}

impl Effect for Echo {
    fn set(&mut self, param: usize, value: f32) {
        if let Some(p) = self.p.get_mut(param) {
            *p = value;
        }
    }
    fn process(&mut self, ctx: &Ctx, left: &mut [f32], right: &mut [f32], _: Option<(&[f32], &[f32])>) {
        use delay::*;
        let (rate, p) = (self.rate, self.p);
        let mut seconds = time_beats(p[TIME] as usize, ctx.beats_per_bar) * 60.0 / ctx.bpm.max(20.0) as f64;
        while seconds > (LONGEST - 0.1) as f64 {
            seconds *= 0.5;
        }
        // Exactly on the frame the beat falls on.
        let aim = (seconds * rate as f64).round() as f32;
        let loud = left.iter().chain(right.iter()).any(|x| x.abs() > 1e-6);
        self.idle = if loud { 0 } else { self.idle.saturating_add(left.len()) };
        // Each repeat is `feedback` as loud as the one before: when even the last one is below a whisper, rest.
        let rounds = if p[FEEDBACK] > 0.01 { (-5.0 / p[FEEDBACK].log10()).min(400.0) } else { 1.0 };
        if self.idle as f32 > aim * (rounds + 1.0) {
            if self.wait != aim {
                self.wait = aim;
            }
            left.fill(0.0);
            right.fill(0.0);
            return;
        }
        if self.wait == 0.0 {
            self.wait = aim;
        }
        let ping = p[MODE] >= 0.5;
        // With the tone fully open the repeats keep all their highs.
        let tone = if p[TONE] >= 0.99 { 1.0 } else { pole(400.0 * 50f32.powf(p[TONE]), rate) };
        let low = if p[LOW_CUT] <= 20.5 { 0.0 } else { pole(p[LOW_CUT], rate) };
        let walk = pole(2.5, rate);
        let steady = (self.wait - aim).abs() < 0.01 && p[MOD] == 0.0;
        for i in 0..left.len() {
            let (out_l, out_r);
            if steady {
                self.wait = aim;
                (out_l, out_r) = (self.lines[0].read(aim as usize), self.lines[1].read(aim as usize));
            } else {
                self.wait += walk * (aim - self.wait);
                self.wob = crate::dsp::frac(self.wob + 0.6 / rate);
                let at = self.wait * (1.0 + 0.004 * p[MOD] * (self.wob * TAU).sin());
                (out_l, out_r) = (self.lines[0].tap(at.max(1.0)), self.lines[1].tap(at.max(1.0)));
            }
            // What goes round again loses highs and lows on every round, as on a tape.
            let mut back = [out_l, out_r];
            for side in 0..2 {
                self.tone[side] += tone * (back[side] - self.tone[side]);
                self.low[side] += low * (self.tone[side] - self.low[side]);
                back[side] = tiny((self.tone[side] - self.low[side]) * p[FEEDBACK]);
            }
            if ping {
                // The sound goes in on the left; the left's echo feeds the right, the right's echo the left.
                self.lines[0].push((left[i] + right[i]) * 0.5 + back[1]);
                self.lines[1].push(out_l);
            } else {
                self.lines[0].push(left[i] + back[0]);
                self.lines[1].push(right[i] + back[1]);
            }
            left[i] = out_l;
            right[i] = out_r;
        }
    }
    fn reset(&mut self) {
        self.lines.iter_mut().for_each(|l| l.clear());
        (self.tone, self.low, self.idle) = ([0.0; 2], [0.0; 2], usize::MAX / 2);
    }
}

pub struct Chorus {
    rate: f32,
    p: [f32; chorus::WIDTH + 1],
    lines: [Delay; 2],
    turn: [f32; 2],
    back: [f32; 2],
}

impl Chorus {
    pub fn new(rate: f32) -> Chorus {
        let room = (0.07 * rate) as usize;
        let mut c = Chorus { rate, p: [0.0; chorus::WIDTH + 1], lines: [Delay::new(room), Delay::new(room)], turn: [0.0, 0.0], back: [0.0; 2] };
        for (i, param) in chorus::params().iter().enumerate() {
            c.p[i] = param.default;
        }
        c
    }
}

impl Effect for Chorus {
    fn set(&mut self, param: usize, value: f32) {
        if let Some(p) = self.p.get_mut(param) {
            *p = value;
        }
    }
    fn process(&mut self, _: &Ctx, left: &mut [f32], right: &mut [f32], _: Option<(&[f32], &[f32])>) {
        use chorus::*;
        let (rate, p) = (self.rate, self.p);
        let base = p[DELAY] * rate;
        let far = base * 0.45 * p[DEPTH];
        // Two copies on each side, at paces that never line up; the sides a quarter turn apart.
        let steps = [p[RATE] / rate, p[RATE] * 1.52 / rate];
        for i in 0..left.len() {
            for t in 0..2 {
                self.turn[t] = crate::dsp::frac(self.turn[t] + steps[t]);
            }
            let dry = [left[i], right[i]];
            let mut wet = [0f32; 2];
            for side in 0..2 {
                self.lines[side].push(tiny(dry[side] + self.back[side] * p[FEEDBACK]));
                let shift = side as f32 * 0.25 * p[WIDTH];
                let a = self.lines[side].tap(base + 2.0 + far * ((self.turn[0] + shift) * TAU).sin());
                let b = self.lines[side].tap(base * 1.31 + 2.0 + far * ((self.turn[1] + shift + 0.37) * TAU).sin());
                wet[side] = (a + b) * 0.707;
                self.back[side] = a;
            }
            left[i] = wet[0];
            right[i] = wet[1];
        }
    }
    fn reset(&mut self) {
        self.lines.iter_mut().for_each(|l| l.clear());
        self.back = [0.0; 2];
    }
}
