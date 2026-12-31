//! Second order filters by the well known cookbook formulas (Bristow-Johnson), for the equaliser and for fixed
//! filters. They are not meant to be swept fast: for that there is the state variable filter.
use super::TAU;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    LowPass,
    HighPass,
    Peak,
    LowShelf,
    HighShelf,
}

/// The five numbers of the filter, apart from its memory, so that a curve can be drawn from them.
#[derive(Clone, Copy, Debug)]
pub struct Coefs {
    pub b0: f32,
    pub b1: f32,
    pub b2: f32,
    pub a1: f32,
    pub a2: f32,
}

impl Coefs {
    pub const THRU: Coefs = Coefs { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0 };
    pub fn new(shape: Shape, rate: f32, hz: f32, q: f32, db: f32) -> Coefs {
        let w = TAU * hz.clamp(10.0, rate * 0.45) / rate;
        let (sin, cos) = w.sin_cos();
        let alpha = sin / (2.0 * q.max(0.05));
        let a = 10f32.powf(db / 40.0);
        let (b0, b1, b2, a0, a1, a2);
        match shape {
            Shape::LowPass => {
                b0 = (1.0 - cos) / 2.0; b1 = 1.0 - cos; b2 = b0; a0 = 1.0 + alpha; a1 = -2.0 * cos; a2 = 1.0 - alpha;
            }
            Shape::HighPass => {
                b0 = (1.0 + cos) / 2.0; b1 = -(1.0 + cos); b2 = b0; a0 = 1.0 + alpha; a1 = -2.0 * cos; a2 = 1.0 - alpha;
            }
            Shape::Peak => {
                b0 = 1.0 + alpha * a; b1 = -2.0 * cos; b2 = 1.0 - alpha * a; a0 = 1.0 + alpha / a; a1 = -2.0 * cos; a2 = 1.0 - alpha / a;
            }
            Shape::LowShelf | Shape::HighShelf => {
                let s = 2.0 * a.sqrt() * alpha;
                let sign = if shape == Shape::LowShelf { 1.0 } else { -1.0 };
                b0 = a * (a + 1.0 - sign * (a - 1.0) * cos + s);
                b1 = sign * 2.0 * a * (a - 1.0 - sign * (a + 1.0) * cos);
                b2 = a * (a + 1.0 - sign * (a - 1.0) * cos - s);
                a0 = a + 1.0 + sign * (a - 1.0) * cos + s;
                a1 = -sign * 2.0 * (a - 1.0 + sign * (a + 1.0) * cos);
                a2 = a + 1.0 + sign * (a - 1.0) * cos - s;
            }
        }
        Coefs { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0 }
    }
    /// How loud a sine of `hz` comes out, as a factor. The screens draw the equaliser's curve with the same formula.
    pub fn gain_at(&self, hz: f32, rate: f32) -> f32 {
        let w = (TAU * hz / rate) as f64;
        let (c1, s1, c2, s2) = (w.cos(), w.sin(), (2.0 * w).cos(), (2.0 * w).sin());
        let (b0, b1, b2, a1, a2) = (self.b0 as f64, self.b1 as f64, self.b2 as f64, self.a1 as f64, self.a2 as f64);
        let (nr, ni) = (b0 + b1 * c1 + b2 * c2, -(b1 * s1 + b2 * s2));
        let (dr, di) = (1.0 + a1 * c1 + a2 * c2, -(a1 * s1 + a2 * s2));
        ((nr * nr + ni * ni) / (dr * dr + di * di)).sqrt() as f32
    }
}

/// One filter with its memory. The form with two states ("transposed direct form 2") keeps its numbers small, which
/// matters for low cuts at 30 Hz in single precision.
#[derive(Clone, Copy, Debug)]
pub struct Biquad {
    pub c: Coefs,
    z1: f32,
    z2: f32,
}
impl Default for Biquad {
    fn default() -> Self {
        Biquad { c: Coefs::THRU, z1: 0.0, z2: 0.0 }
    }
}
impl Biquad {
    pub fn new(shape: Shape, rate: f32, hz: f32, q: f32, db: f32) -> Self {
        Biquad { c: Coefs::new(shape, rate, hz, q, db), z1: 0.0, z2: 0.0 }
    }
    #[inline(always)]
    pub fn run(&mut self, x: f32) -> f32 {
        let y = self.c.b0 * x + self.z1;
        self.z1 = self.c.b1 * x - self.c.a1 * y + self.z2;
        self.z2 = self.c.b2 * x - self.c.a2 * y;
        y
    }
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
    pub fn settle(&mut self) {
        self.z1 = super::tiny(self.z1);
        self.z2 = super::tiny(self.z2);
    }
}
