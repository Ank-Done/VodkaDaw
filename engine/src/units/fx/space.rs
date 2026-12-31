//! `gate`, which chops the sound in time with the song, and `width`, which opens or closes the stereo picture.
use crate::dsp::biquad::{Biquad, Coefs, Shape};
use crate::dsp::delay::Delay;
use crate::dsp::{pole, Ctx};
use crate::units::specs::fx::{gate, width};
use crate::units::Effect;

pub struct Gate {
    rate: f32,
    p: [f32; gate::STEP16 + 1],
    gain: f32,
}

impl Gate {
    pub fn new(rate: f32) -> Gate {
        let mut g = Gate { rate, p: [0.0; gate::STEP16 + 1], gain: 1.0 };
        for (i, param) in gate::params().iter().enumerate() {
            g.p[i] = param.default;
        }
        g
    }
}

impl Effect for Gate {
    fn set(&mut self, param: usize, value: f32) {
        if let Some(p) = self.p.get_mut(param) {
            *p = value;
        }
    }
    fn process(&mut self, ctx: &Ctx, left: &mut [f32], right: &mut [f32], _: Option<(&[f32], &[f32])>) {
        use gate::*;
        let p = &self.p;
        let step = [0.125, 0.25, 0.5, 1.0 / 3.0][(p[RATE] as usize).min(3)];
        let per_frame = ctx.bpm as f64 / 60.0 / self.rate as f64;
        // From half a millisecond, which is as sharp as it can be without a click, to a soft 30 ms.
        let slew = pole(1.0 / (std::f32::consts::TAU * (0.0005 + 0.03 * p[SMOOTH] * p[SMOOTH])), self.rate);
        for i in 0..left.len() {
            // The sixteen steps are counted from the start of the song. While the song stands the gate is open.
            let want = if ctx.playing {
                let at = ((ctx.beat + i as f64 * per_frame) / step) as u64 % 16;
                1.0 - p[DEPTH] * (1.0 - p[STEP1 + at as usize])
            } else {
                1.0
            };
            self.gain += slew * (want - self.gain);
            left[i] *= self.gain;
            right[i] *= self.gain;
        }
    }
    fn reset(&mut self) {
        self.gain = 1.0;
    }
}

pub struct Width {
    rate: f32,
    p: [f32; width::HAAS + 1],
    /// Takes the lowest tones out of what differs between the sides.
    low: Biquad,
    line: Delay,
}

impl Width {
    pub fn new(rate: f32) -> Width {
        let mut w = Width { rate, p: [0.0; width::HAAS + 1], low: Biquad::default(), line: Delay::new((0.035 * rate) as usize) };
        for (i, param) in width::params().iter().enumerate() {
            w.p[i] = param.default;
        }
        w
    }
}

impl Effect for Width {
    fn set(&mut self, param: usize, value: f32) {
        if let Some(p) = self.p.get_mut(param) {
            *p = value;
        }
    }
    fn process(&mut self, _: &Ctx, left: &mut [f32], right: &mut [f32], _: Option<(&[f32], &[f32])>) {
        use width::*;
        let p = &self.p;
        // The sound is split into what both sides share (the middle) and what differs between them (the sides).
        // The lowest tones belong in the middle, where both speakers carry them: so they are taken out of the
        // sides only. The middle is never filtered, and a mono sound passes exactly as it came.
        let split = p[BASS_MONO] > 20.5;
        self.low.c = if split { Coefs::new(Shape::HighPass, self.rate, p[BASS_MONO], std::f32::consts::FRAC_1_SQRT_2, 0.0) } else { Coefs::THRU };
        let late = p[HAAS] * self.rate;
        for i in 0..left.len() {
            let (l, mut r) = (left[i], right[i]);
            if late >= 1.0 {
                // One side a few milliseconds late: the ear hears width where there was a point.
                self.line.push(r);
                r = self.line.tap(late + 1.0);
            }
            let (mid, side) = ((l + r) * 0.5, self.low.run((l - r) * 0.5) * p[WIDTH]);
            left[i] = mid + side;
            right[i] = mid - side;
        }
        self.low.settle();
    }
    fn reset(&mut self) {
        self.low.reset();
        self.line.clear();
    }
}
