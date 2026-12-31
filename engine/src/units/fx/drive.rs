//! `drive`: bending the wave. Bending makes overtones, and at the plain sample rate those above its half would
//! fold back as tones that belong to no note. So the bending is done at four times the rate (`dsp::half`).
//! Only "crush" is left as it is: there the false tones are the effect.
use crate::dsp::half::Over4;
use crate::dsp::{db_gain, pole, tanh, Ctx};
use crate::units::specs::fx::drive::*;
use crate::units::Effect;

pub struct Drive {
    rate: f32,
    p: [f32; OUT + 1],
    over: [Over4; 2],
    /// Takes away the standing offset that an uneven bend leaves.
    block: [(f32, f32); 2],
    tone: [f32; 2],
    held: [f32; 2],
    count: f32,
}

impl Drive {
    pub fn new(rate: f32) -> Drive {
        let mut d = Drive { rate, p: [0.0; OUT + 1], over: [Over4::default(); 2], block: [(0.0, 0.0); 2], tone: [0.0; 2], held: [0.0; 2], count: 0.0 };
        for (i, param) in params().iter().enumerate() {
            d.p[i] = param.default;
        }
        d
    }
}

/// The bend itself: 0 soft (rounds the tops), 1 hard (cuts them off), 2 fold (turns them back down).
#[inline(always)]
pub fn bend(kind: usize, x: f32) -> f32 {
    match kind {
        0 => tanh(x),
        1 => x.clamp(-1.0, 1.0),
        _ => (x * std::f32::consts::FRAC_PI_2).sin(),
    }
}

impl Effect for Drive {
    fn set(&mut self, param: usize, value: f32) {
        if let Some(p) = self.p.get_mut(param) {
            *p = value;
        }
    }
    fn process(&mut self, _: &Ctx, left: &mut [f32], right: &mut [f32], _: Option<(&[f32], &[f32])>) {
        let p = self.p;
        let kind = p[TYPE] as usize;
        let out = db_gain(p[OUT]);
        let tone = if p[TONE] >= 0.99 { 1.0 } else { pole(700.0 * 30f32.powf(p[TONE]), self.rate) };
        if kind == 3 {
            // Fewer steps of level and fewer samples a second, as in the first digital machines.
            let steps = 2f32.powf(15.0 - 12.5 * p[AMOUNT]);
            let every = 1.0 + p[AMOUNT] * p[AMOUNT] * 30.0;
            for i in 0..left.len() {
                self.count += 1.0;
                if self.count >= every {
                    self.count -= every;
                    self.held = [(left[i] * steps).round() / steps, (right[i] * steps).round() / steps];
                }
                for (side, x) in [&mut left[i], &mut right[i]].into_iter().enumerate() {
                    self.tone[side] += tone * (self.held[side] - self.tone[side]);
                    *x = self.tone[side] * out;
                }
            }
            return;
        }
        // Up to 30 dB into the bend; the output is turned down by about what the bend makes louder.
        let push = db_gain(p[AMOUNT] * 30.0);
        let even = if kind == 2 { 1.0 } else { 1.0 / push.powf(0.55) };
        let bias = p[BIAS] * 0.6;
        let rest = bend(kind, bias);
        for (side, buf) in [left, right].into_iter().enumerate() {
            let over = &mut self.over[side];
            let (mut x1, mut y1) = self.block[side];
            let mut smooth = self.tone[side];
            for x in buf.iter_mut() {
                let y = over.run(*x * push, |v| bend(kind, v + bias) - rest) * even;
                let clean = y - x1 + 0.9995 * y1;
                (x1, y1) = (y, clean);
                smooth += tone * (clean - smooth);
                *x = smooth * out;
            }
            self.block[side] = (x1, crate::dsp::tiny(y1));
            self.tone[side] = crate::dsp::tiny(smooth);
        }
    }
    fn reset(&mut self) {
        self.over.iter_mut().for_each(|o| o.reset());
        (self.block, self.tone, self.held) = ([(0.0, 0.0); 2], [0.0; 2], [0.0; 2]);
    }
}
