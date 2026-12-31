//! The state variable filter in its topology-preserving form (Zavalishin). It keeps the shape of the analogue circuit,
//! so its two states stay bounded whatever is done to cutoff and resonance between two samples: it can be swept as fast
//! as an envelope likes without bursting.
use super::tiny;

#[derive(Clone, Copy, Debug, Default)]
pub struct Svf {
    g: f32,
    k: f32,
    a1: f32,
    a2: f32,
    a3: f32,
    s1: f32,
    s2: f32,
    pub low: f32,
    pub band: f32,
    pub high: f32,
}

impl Svf {
    pub fn new() -> Self {
        Svf { k: 1.0, ..Default::default() }
    }
    /// `q` 0.5 is no resonance at all, 20 nearly sings.
    pub fn set(&mut self, hz: f32, q: f32, rate: f32) {
        self.set_g(g_for(hz, rate), q);
    }
    /// For callers that worked out `g` themselves (to share it between several filters).
    pub fn set_g(&mut self, g: f32, q: f32) {
        self.g = g;
        self.k = 1.0 / q.max(0.3);
        self.a1 = 1.0 / (1.0 + g * (g + self.k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }
    /// Runs one sample and leaves the three outputs in `low`, `band` and `high`. Returns the low pass.
    #[inline(always)]
    pub fn run(&mut self, x: f32) -> f32 {
        let v3 = x - self.s2;
        let v1 = self.a1 * self.s1 + self.a2 * v3;
        let v2 = self.s2 + self.a2 * self.s1 + self.a3 * v3;
        self.s1 = 2.0 * v1 - self.s1;
        self.s2 = 2.0 * v2 - self.s2;
        self.low = v2;
        self.band = v1;
        self.high = x - self.k * v1 - v2;
        v2
    }
    /// The band pass at the level of its input (the plain one grows with the resonance).
    #[inline(always)]
    pub fn band_unit(&self) -> f32 {
        self.band * self.k
    }
    #[inline(always)]
    pub fn notch(&self) -> f32 {
        self.low + self.high
    }
    pub fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
        self.low = 0.0;
        self.band = 0.0;
        self.high = 0.0;
    }
    /// Called once in a while on filters that may sit idle for long: keeps tiny numbers from slowing the processor.
    pub fn settle(&mut self) {
        self.s1 = tiny(self.s1);
        self.s2 = tiny(self.s2);
    }
}

/// The warped frequency of the filter. Above 0.45 of the rate the tangent runs away, so it stops there.
#[inline]
pub fn g_for(hz: f32, rate: f32) -> f32 {
    (std::f32::consts::PI * (hz.clamp(5.0, rate * 0.45) / rate)).tan()
}

/// How the knob "resonance", 0 to 1, becomes a Q: slow at first, where the ear hears little, steep at the end.
pub fn q_for(reso: f32) -> f32 {
    0.5 * 40f32.powf(reso.clamp(0.0, 1.0))
}
