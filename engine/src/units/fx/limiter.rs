//! `limiter`: louder, and never above the ceiling.
//!
//! Between two samples the wave can rise higher than either of them; a player's converter rebuilds that peak and
//! clips on it. So the level is measured on the wave as it will be rebuilt (eight points for each sample), and the
//! limiter looks 2 ms ahead: it has turned down by the time a peak arrives, in a smooth ramp instead of a jolt.
use crate::dsp::delay::Delay;
use crate::dsp::{db_gain, Ctx};
use crate::units::specs::fx::limiter::*;
use crate::units::Effect;

/// Samples on each side of a point that take part in rebuilding it.
pub const REACH: usize = 24;
/// Points looked at between two samples, the samples themselves not counted.
const BETWEEN: usize = 7;

/// The smallest value of the last `len` pushes, found without looking at them all each time.
struct Lowest {
    vals: Vec<f32>,
    ages: Vec<u64>,
    head: usize,
    count: usize,
    now: u64,
    len: u64,
}
impl Lowest {
    fn new(len: usize) -> Lowest {
        Lowest { vals: vec![1.0; len + 1], ages: vec![0; len + 1], head: 0, count: 0, now: 0, len: len as u64 }
    }
    #[inline]
    fn push(&mut self, v: f32) -> f32 {
        let room = self.vals.len();
        // Whatever is not smaller than the new value can never be the smallest again.
        while self.count > 0 && self.vals[(self.head + self.count - 1) % room] >= v {
            self.count -= 1;
        }
        self.vals[(self.head + self.count) % room] = v;
        self.ages[(self.head + self.count) % room] = self.now;
        self.count += 1;
        if self.now - self.ages[self.head] >= self.len {
            self.head = (self.head + 1) % room;
            self.count -= 1;
        }
        self.now += 1;
        self.vals[self.head]
    }
    fn clear(&mut self) {
        (self.head, self.count, self.now) = (0, 0, 0);
    }
}

pub struct Limiter {
    p: [f32; RELEASE + 1],
    rate: f32,
    /// How far it looks ahead, in frames.
    ahead: usize,
    lines: [Delay; 2],
    /// The last samples of both sides, each written twice, so that the newest `REACH * 2` always lie in a row.
    past: [[f32; REACH * 4]; 2],
    at: usize,
    /// For each of the points between two samples: the weights of the samples around it.
    weights: [[f32; REACH * 2]; BETWEEN],
    /// Frames for which the wave has to be rebuilt: after quiet samples there is nothing to find.
    hot: usize,
    env: f32,
    lowest: Lowest,
    ramp: Vec<f32>,
    ramp_at: usize,
    sum: f64,
}

impl Limiter {
    pub fn new(rate: f32) -> Limiter {
        let ahead = (rate * 0.002).round() as usize;
        let mut weights = [[0f32; REACH * 2]; BETWEEN];
        for (phase, w) in weights.iter_mut().enumerate() {
            let f = (phase + 1) as f64 / (BETWEEN + 1) as f64;
            for (j, slot) in w.iter_mut().enumerate() {
                // The ideal rebuilding curve, faded out towards the ends of its reach.
                let x = j as f64 - (REACH as f64 - 1.0) - f;
                let sinc = if x.abs() < 1e-9 { 1.0 } else { (std::f64::consts::PI * x).sin() / (std::f64::consts::PI * x) };
                let fade = 0.5 + 0.5 * (std::f64::consts::PI * x / REACH as f64).cos();
                *slot = (sinc * fade) as f32;
            }
        }
        let mut l = Limiter {
            p: [0.0; RELEASE + 1], rate, ahead, lines: [Delay::new(ahead + REACH + 2), Delay::new(ahead + REACH + 2)], past: [[0.0; REACH * 4]; 2], at: 0, weights, hot: 0,
            env: 1.0, lowest: Lowest::new(ahead + 2), ramp: vec![1.0; ahead + 1], ramp_at: 0, sum: (ahead + 1) as f64,
        };
        for (i, param) in params().iter().enumerate() {
            l.p[i] = param.default;
        }
        l
    }
}

impl Effect for Limiter {
    fn set(&mut self, param: usize, value: f32) {
        if let Some(p) = self.p.get_mut(param) {
            *p = value;
        }
    }
    fn process(&mut self, _: &Ctx, left: &mut [f32], right: &mut [f32], _: Option<(&[f32], &[f32])>) {
        let p = &self.p;
        let top = db_gain(p[CEILING]);
        // A hair under the ceiling (0.18 dB): the wave is rebuilt here from 48 samples, a perfect converter uses
        // more, and the highest tones a file can hold are rebuilt least exactly.
        let aim = top * 0.98;
        let gain = db_gain(p[GAIN]);
        let back = 1.0 - (-1.0 / (p[RELEASE] * self.rate)).exp();
        let wait = self.ahead + REACH;
        let n = REACH * 2;
        for i in 0..left.len() {
            let (l, r) = (left[i] * gain, right[i] * gain);
            self.lines[0].push(l);
            self.lines[1].push(r);
            for (side, x) in [l, r].into_iter().enumerate() {
                self.past[side][self.at] = x;
                self.past[side][self.at + n] = x;
            }
            self.at = (self.at + 1) % n;
            if l.abs().max(r.abs()) > aim * 0.3 {
                self.hot = n;
            }
            // The highest point of the rebuilt wave between the two samples that now lie `REACH` back.
            let mut peak = 0f32;
            for side in 0..2 {
                // From `at` on lie the newest samples, oldest first; the two in the middle are the ones the
                // points lie between.
                let past = &self.past[side][self.at..self.at + n];
                peak = peak.max(past[REACH - 1].abs()).max(past[REACH].abs());
                if self.hot > 0 {
                    for w in &self.weights {
                        let v: f32 = past.iter().zip(w).map(|(x, w)| x * w).sum();
                        peak = peak.max(v.abs());
                    }
                }
            }
            self.hot = self.hot.saturating_sub(1);
            let want = if peak > aim { aim / peak } else { 1.0 };
            // Down at once, back up slowly.
            self.env = want.min(self.env + (1.0 - self.env) * back);
            // The lowest over the time it looks ahead, then evened out over the same time: the gain is down
            // before the peak leaves the line, and gets there in a straight ramp.
            let low = self.lowest.push(self.env);
            self.sum += low as f64 - self.ramp[self.ramp_at] as f64;
            self.ramp[self.ramp_at] = low;
            self.ramp_at = (self.ramp_at + 1) % self.ramp.len();
            let g = (self.sum / self.ramp.len() as f64) as f32;
            left[i] = (self.lines[0].read(wait + 1) * g).clamp(-top, top);
            right[i] = (self.lines[1].read(wait + 1) * g).clamp(-top, top);
        }
    }
    fn reset(&mut self) {
        self.lines.iter_mut().for_each(|l| l.clear());
        self.past = [[0.0; REACH * 4]; 2];
        self.hot = 0;
        self.env = 1.0;
        self.lowest.clear();
        self.ramp.fill(1.0);
        self.sum = self.ramp.len() as f64;
    }
}
