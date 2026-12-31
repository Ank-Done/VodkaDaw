//! `eq`: five bands and two cuts.
use crate::dsp::biquad::{Coefs, Shape};
use crate::dsp::{tiny, Ctx};
use crate::units::specs::fx::eq::*;
use crate::units::Effect;

/// The seven filters for a set of values, in the order they are run: low cut, the five bands, high cut, as the
/// textbook formulas that the screens draw the curve with. A band without gain and a cut at the edge of its range
/// do nothing and cost nothing.
pub fn filters(p: &[f32], rate: f32) -> [Coefs; 7] {
    let mut all = [Coefs::THRU; 7];
    if p[LOW_CUT] > 10.5 {
        all[0] = Coefs::new(Shape::HighPass, rate, p[LOW_CUT], std::f32::consts::FRAC_1_SQRT_2, 0.0);
    }
    for band in 0..5 {
        let (hz, db, q) = (p[FREQ1 + band * 3], p[GAIN1 + band * 3], p[Q1 + band * 3]);
        if db.abs() > 0.01 && hz < rate * 0.45 {
            let shape = [Shape::LowShelf, Shape::Peak, Shape::Peak, Shape::Peak, Shape::HighShelf][band];
            all[1 + band] = Coefs::new(shape, rate, hz, q, db);
        }
    }
    if p[HIGH_CUT] < 21_900.0 && p[HIGH_CUT] < rate * 0.45 {
        all[6] = Coefs::new(Shape::LowPass, rate, p[HIGH_CUT], std::f32::consts::FRAC_1_SQRT_2, 0.0);
    }
    all
}

/// How many dB the equaliser changes a tone of `hz`. The screens draw their curve with the same formulas.
pub fn response(p: &[f32], rate: f32, hz: f32) -> f32 {
    filters(p, rate).iter().map(|c| crate::dsp::gain_db(c.gain_at(hz, rate))).sum()
}

/// One of the seven filters as it is run: a state variable filter whose three outputs are mixed into a bell, a
/// shelf or a cut. Its curve is the same as `filters` gives (the test compares them), but its two memories are
/// like the charges of a circuit: they stay bounded however fast the knobs are turned. A plain two-pole filter
/// can burst when its numbers change under a sounding note.
#[derive(Clone, Copy, Default)]
struct Band {
    on: bool,
    k: f32,
    a1: f32,
    a2: f32,
    a3: f32,
    /// How much of the input, the band pass and the low pass goes out.
    m: [f32; 3],
}

impl Band {
    fn new(g: f32, k: f32, m: [f32; 3]) -> Band {
        let a1 = 1.0 / (1.0 + g * (g + k));
        Band { on: true, k, a1, a2: g * a1, a3: g * g * a1, m }
    }
    #[inline(always)]
    fn run(&self, state: &mut (f32, f32), x: f32) -> f32 {
        let v3 = x - state.1;
        let v1 = self.a1 * state.0 + self.a2 * v3;
        let v2 = state.1 + self.a2 * state.0 + self.a3 * v3;
        *state = (2.0 * v1 - state.0, 2.0 * v2 - state.1);
        self.m[0] * x + self.m[1] * v1 + self.m[2] * v2
    }
}

fn bands(p: &[f32], rate: f32) -> [Band; 7] {
    let mut all = [Band::default(); 7];
    let g = |hz: f32| (std::f32::consts::PI * hz.clamp(10.0, rate * 0.45) / rate).tan();
    if p[LOW_CUT] > 10.5 {
        all[0] = Band::new(g(p[LOW_CUT]), std::f32::consts::SQRT_2, [1.0, -std::f32::consts::SQRT_2, -1.0]);
    }
    for band in 0..5 {
        let (hz, db, q) = (p[FREQ1 + band * 3], p[GAIN1 + band * 3], p[Q1 + band * 3].max(0.05));
        if db.abs() > 0.01 && hz < rate * 0.45 {
            let a = 10f32.powf(db / 40.0);
            all[1 + band] = match band {
                0 => Band::new(g(hz) / a.sqrt(), 1.0 / q, [1.0, (a - 1.0) / q, a * a - 1.0]),
                4 => Band::new(g(hz) * a.sqrt(), 1.0 / q, [a * a, (1.0 - a) * a / q, 1.0 - a * a]),
                _ => Band::new(g(hz), 1.0 / (q * a), [1.0, (a * a - 1.0) / (q * a), 0.0]),
            };
        }
    }
    if p[HIGH_CUT] < 21_900.0 && p[HIGH_CUT] < rate * 0.45 {
        all[6] = Band::new(g(p[HIGH_CUT]), std::f32::consts::SQRT_2, [0.0, 0.0, 1.0]);
    }
    all
}

pub struct Eq {
    rate: f32,
    p: [f32; HIGH_CUT + 1],
    bands: [Band; 7],
    left: [(f32, f32); 7],
    right: [(f32, f32); 7],
    dirty: bool,
}

impl Eq {
    pub fn new(rate: f32) -> Eq {
        let mut e = Eq { rate, p: [0.0; HIGH_CUT + 1], bands: [Band::default(); 7], left: [(0.0, 0.0); 7], right: [(0.0, 0.0); 7], dirty: true };
        for (i, param) in params().iter().enumerate() {
            e.p[i] = param.default;
        }
        e
    }
}

impl Effect for Eq {
    fn set(&mut self, param: usize, value: f32) {
        if let Some(p) = self.p.get_mut(param) {
            *p = value;
            self.dirty = true;
        }
    }
    fn process(&mut self, _: &Ctx, left: &mut [f32], right: &mut [f32], _: Option<(&[f32], &[f32])>) {
        if std::mem::take(&mut self.dirty) {
            let all = bands(&self.p, self.rate);
            for k in 0..7 {
                if all[k].on && !self.bands[k].on {
                    (self.left[k], self.right[k]) = ((0.0, 0.0), (0.0, 0.0));
                }
            }
            self.bands = all;
        }
        for k in (0..7).filter(|&k| self.bands[k].on) {
            let band = self.bands[k];
            for (state, side) in [(&mut self.left[k], &mut *left), (&mut self.right[k], &mut *right)] {
                let mut s = *state;
                for x in side.iter_mut() {
                    *x = band.run(&mut s, *x);
                }
                *state = (tiny(s.0), tiny(s.1));
            }
        }
        // A filter keeps what it was fed: one number that is no number would stay in it for ever.
        if left.last().is_some_and(|v| !v.is_finite()) || right.last().is_some_and(|v| !v.is_finite()) {
            self.reset();
            left.fill(0.0);
            right.fill(0.0);
        }
    }
    fn reset(&mut self) {
        (self.left, self.right) = ([(0.0, 0.0); 7], [(0.0, 0.0); 7]);
    }
}
