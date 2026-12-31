//! `filter`: one filter for the whole strip, moved by hand, in time with the song, or by the sound's own level.
use crate::dsp::svf::{g_for, q_for, Svf};
use crate::dsp::{pole, tanh, Ctx, TAU};
use crate::units::specs::fx::filter::*;
use crate::units::Effect;

pub struct Filter {
    rate: f32,
    p: [f32; FOLLOW + 1],
    f: [[Svf; 2]; 2],
    g: f32,
    level: f32,
    /// The slow wave's place when the song stands still; while it plays, the place in the song decides.
    turn: f32,
    count: usize,
}

impl Filter {
    pub fn new(rate: f32) -> Filter {
        let mut f = Filter { rate, p: [0.0; FOLLOW + 1], f: [[Svf::new(); 2]; 2], g: -1.0, level: 0.0, turn: 0.0, count: 0 };
        for (i, param) in params().iter().enumerate() {
            f.p[i] = param.default;
        }
        f
    }
}

/// The length of the wave's turn in quarter notes, for each choice of "rate".
pub fn turn_beats(choice: usize, beats_per_bar: u32) -> f64 {
    let bar = beats_per_bar.max(1) as f64;
    [4.0 * bar, 2.0 * bar, bar, 2.0, 1.0, 0.5, 0.25, 2.0 / 3.0, 1.0 / 3.0, 0.75][choice.min(9)]
}

impl Effect for Filter {
    fn set(&mut self, param: usize, value: f32) {
        if let Some(p) = self.p.get_mut(param) {
            *p = value;
        }
    }
    fn process(&mut self, ctx: &Ctx, left: &mut [f32], right: &mut [f32], _: Option<(&[f32], &[f32])>) {
        let (p, rate) = (&self.p, self.rate);
        let kind = p[TYPE] as usize;
        let q = q_for(p[RESO]);
        let beats = turn_beats(p[LFO_RATE] as usize, ctx.beats_per_bar);
        let per_frame = ctx.bpm as f64 / 60.0 / rate as f64 / beats;
        let (push, even) = (1.0 + 6.0 * p[DRIVE], 1.0 / (1.0 + 2.5 * p[DRIVE]));
        let (up, down) = (pole(120.0, rate), pole(8.0, rate));
        for i in 0..left.len() {
            if self.count == 0 {
                // A few times each millisecond: where the filter should stand now.
                let turn = if ctx.playing {
                    let turns = (ctx.beat + i as f64 * per_frame * beats) / beats;
                    (turns - turns as i64 as f64) as f32
                } else {
                    self.turn
                };
                let octaves = p[LFO_DEPTH] * (turn * TAU).sin() + p[FOLLOW] * (self.level * 2.0).min(1.0);
                let aim = g_for(p[CUTOFF] * 2f32.powf(octaves), rate);
                self.g = if self.g < 0.0 { aim } else { self.g + (aim - self.g) * 0.5 };
                for side in &mut self.f {
                    side[0].set_g(self.g, q);
                    side[1].set_g(self.g, std::f32::consts::FRAC_1_SQRT_2);
                }
                self.count = 8;
            }
            self.count -= 1;
            self.turn = crate::dsp::frac(self.turn + per_frame as f32);
            let peak = left[i].abs().max(right[i].abs());
            self.level += if peak > self.level { up } else { down } * (peak - self.level);
            for (side, x) in [&mut left[i], &mut right[i]].into_iter().enumerate() {
                let f = &mut self.f[side];
                let input = if p[DRIVE] > 0.0 { tanh(*x * push) * even } else { *x };
                f[0].run(input);
                *x = match kind {
                    0 => f[0].low,
                    1 => f[1].run(f[0].low),
                    2 => f[0].band_unit(),
                    3 => f[0].high,
                    _ => f[0].notch(),
                };
            }
        }
        for side in &mut self.f {
            side[0].settle();
            side[1].settle();
        }
    }
    fn reset(&mut self) {
        self.f.iter_mut().flatten().for_each(|f| f.reset());
        self.level = 0.0;
        self.g = -1.0;
    }
}
