//! `comp` and `duck`: effects that turn the sound down by its own level or by another strip's.
use crate::dsp::{db_gain, gain_db, pole, Ctx};
use crate::units::specs::fx::{comp, duck};
use crate::units::Effect;

/// How many dB a compressor turns down a level, both in dB. Inside the knee the bend is round instead of sharp.
pub fn reduction(level: f32, threshold: f32, ratio: f32, knee: f32) -> f32 {
    let over = level - threshold;
    let slope = 1.0 / ratio.max(1.0) - 1.0;
    if 2.0 * over < -knee {
        0.0
    } else if knee > 0.0 && 2.0 * over.abs() <= knee {
        slope * (over + knee / 2.0).powi(2) / (2.0 * knee)
    } else {
        slope * over
    }
}

pub struct Comp {
    rate: f32,
    p: [f32; comp::MAKEUP + 1],
    /// The reduction that is wanted, in dB (0 or above): it rises at once and falls with the release time.
    held: f32,
    /// The reduction in use, in dB: it follows `held` with the attack time.
    now: f32,
}

impl Comp {
    pub fn new(rate: f32) -> Comp {
        let mut c = Comp { rate, p: [0.0; comp::MAKEUP + 1], held: 0.0, now: 0.0 };
        for (i, param) in comp::params().iter().enumerate() {
            c.p[i] = param.default;
        }
        c
    }
}

impl Effect for Comp {
    fn set(&mut self, param: usize, value: f32) {
        if let Some(p) = self.p.get_mut(param) {
            *p = value;
        }
    }
    fn process(&mut self, _: &Ctx, left: &mut [f32], right: &mut [f32], key: Option<(&[f32], &[f32])>) {
        use comp::*;
        let p = &self.p;
        // Attack and release are the times in which 63 % of the way is done, as on most compressors.
        let (attack, release) = (1.0 - (-1.0 / (p[ATTACK] * self.rate)).exp(), 1.0 - (-1.0 / (p[RELEASE] * self.rate)).exp());
        let makeup = db_gain(p[MAKEUP]);
        for i in 0..left.len() {
            // Both sides are turned down alike, by the louder one: else the picture would shift.
            let heard = match key {
                Some((l, r)) => l[i].abs().max(r[i].abs()),
                None => left[i].abs().max(right[i].abs()),
            };
            // A wave passes through zero twice in each cycle. The wanted reduction must not follow it down there:
            // it is held at the wave's tops and let go slowly, so a steady tone gets a steady reduction, the one
            // the ratio promises for its peak level.
            let want = -reduction(gain_db(heard), p[THRESHOLD], p[RATIO], p[KNEE]);
            self.held = want.max(self.held + release * (want - self.held));
            self.now += attack * (self.held - self.now);
            let g = db_gain(-self.now) * makeup;
            left[i] *= g;
            right[i] *= g;
        }
        if self.now < 1e-6 && self.held < 1e-6 {
            (self.now, self.held) = (0.0, 0.0);
        }
    }
    fn reset(&mut self) {
        (self.now, self.held) = (0.0, 0.0);
    }
}

pub struct Duck {
    rate: f32,
    p: [f32; duck::THRESHOLD + 1],
    gain: f32,
    /// Frames since the strip it listens to was last loud.
    since: f32,
}

impl Duck {
    pub fn new(rate: f32) -> Duck {
        let mut d = Duck { rate, p: [0.0; duck::THRESHOLD + 1], gain: 1.0, since: f32::MAX };
        for (i, param) in duck::params().iter().enumerate() {
            d.p[i] = param.default;
        }
        d
    }
}

impl Effect for Duck {
    fn set(&mut self, param: usize, value: f32) {
        if let Some(p) = self.p.get_mut(param) {
            *p = value;
        }
    }
    fn process(&mut self, ctx: &Ctx, left: &mut [f32], right: &mut [f32], key: Option<(&[f32], &[f32])>) {
        use duck::*;
        let (p, rate) = (&self.p, self.rate);
        let beats = [0.5, 1.0, 2.0, ctx.beats_per_bar.max(1) as f64][(p[RATE] as usize).min(3)];
        let per_frame = ctx.bpm as f64 / 60.0 / rate as f64;
        let open = db_gain(p[THRESHOLD]);
        // Down in 3 ms, so that the duck itself makes no click.
        let (down, hold, back) = (pole(110.0, rate), p[HOLD] * rate, p[RELEASE] / 3.0 * rate);
        for i in 0..left.len() {
            match key {
                Some((l, r)) => {
                    if l[i].abs().max(r[i].abs()) > open {
                        self.since = 0.0;
                    }
                }
                // Alone it ducks on every beat of its choice, counted from the start of the song.
                None if ctx.playing => {
                    let place = (ctx.beat + i as f64 * per_frame) % beats;
                    self.since = (place / per_frame) as f32;
                }
                None => self.since = f32::MAX,
            }
            let want = if self.since <= hold { 1.0 - p[DEPTH] } else { 1.0 - p[DEPTH] * (-(self.since - hold) / back).exp() };
            self.gain += if want < self.gain { down } else { 1.0 } * (want - self.gain);
            self.since += 1.0;
            left[i] *= self.gain;
            right[i] *= self.gain;
        }
    }
    fn reset(&mut self) {
        self.gain = 1.0;
        self.since = f32::MAX;
    }
}
