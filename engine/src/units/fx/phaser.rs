//! `phaser`: a row of filters that shift the phase; mixed with the plain sound they cut notches, which sweep.
use crate::dsp::{tiny, Ctx, TAU};
use crate::units::specs::fx::phaser::*;
use crate::units::Effect;

pub struct Phaser {
    rate: f32,
    p: [f32; SPREAD + 1],
    mem: [[f32; 12]; 2],
    coef: [f32; 2],
    back: [f32; 2],
    turn: f32,
    count: usize,
}

impl Phaser {
    pub fn new(rate: f32) -> Phaser {
        let mut ph = Phaser { rate, p: [0.0; SPREAD + 1], mem: [[0.0; 12]; 2], coef: [0.0; 2], back: [0.0; 2], turn: 0.0, count: 0 };
        for (i, param) in params().iter().enumerate() {
            ph.p[i] = param.default;
        }
        ph
    }
}

impl Effect for Phaser {
    fn set(&mut self, param: usize, value: f32) {
        if let Some(p) = self.p.get_mut(param) {
            *p = value;
        }
    }
    fn process(&mut self, _: &Ctx, left: &mut [f32], right: &mut [f32], _: Option<(&[f32], &[f32])>) {
        let (rate, p) = (self.rate, self.p);
        let stages = [4, 6, 8, 12][(p[STAGES] as usize).min(3)];
        for i in 0..left.len() {
            if self.count == 0 {
                self.count = 8;
                self.turn = crate::dsp::frac(self.turn + 8.0 * p[RATE] / rate);
                for side in 0..2 {
                    // Up and down by up to two octaves around the centre.
                    let turn = self.turn + side as f32 * 0.25 * p[SPREAD];
                    let hz = (p[CENTER] * 4f32.powf(p[DEPTH] * (turn * TAU).sin())).clamp(20.0, rate * 0.45);
                    let t = (std::f32::consts::PI * hz / rate).tan();
                    self.coef[side] = (t - 1.0) / (t + 1.0);
                }
            }
            self.count -= 1;
            for (side, x) in [&mut left[i], &mut right[i]].into_iter().enumerate() {
                let a = self.coef[side];
                let mut y = *x + self.back[side] * p[FEEDBACK];
                for m in &mut self.mem[side][..stages] {
                    let out = a * y + *m;
                    *m = tiny(y - a * out);
                    y = out;
                }
                self.back[side] = y;
                // The effect alone is the shifted sound; the notches appear when the slot mixes it with the plain one.
                *x = y;
            }
        }
    }
    fn reset(&mut self) {
        self.mem = [[0.0; 12]; 2];
        self.back = [0.0; 2];
    }
}
