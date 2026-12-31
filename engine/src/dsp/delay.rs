//! Delay lines: memory of the last moments of a signal. Echo, chorus, reverb, strings and look-ahead are all built
//! on them. The length is a power of two, so that walking round the ring is one `and`.

#[derive(Clone, Debug)]
pub struct Delay {
    buf: Vec<f32>,
    mask: usize,
    w: usize,
}

impl Delay {
    /// Room for at least `frames` of the past.
    pub fn new(frames: usize) -> Self {
        let size = (frames + 4).next_power_of_two().max(8);
        Delay { buf: vec![0.0; size], mask: size - 1, w: 0 }
    }
    pub fn room(&self) -> usize {
        self.buf.len() - 4
    }
    #[inline(always)]
    pub fn push(&mut self, x: f32) {
        self.buf[self.w & self.mask] = x;
        self.w = self.w.wrapping_add(1);
    }
    /// What was pushed `back` pushes ago: 1 is the newest.
    #[inline(always)]
    pub fn read(&self, back: usize) -> f32 {
        self.buf[self.w.wrapping_sub(back) & self.mask]
    }
    /// Between two samples, by a straight line. For delays that move slowly (chorus, reverb).
    #[inline(always)]
    pub fn tap(&self, back: f32) -> f32 {
        let i = back as usize;
        let f = back - i as f32;
        let a = self.read(i);
        a + (self.read(i + 1) - a) * f
    }
    /// Between two samples, by a curve through four of them (Hermite). For delays whose length is the pitch.
    #[inline(always)]
    pub fn tap_cubic(&self, back: f32) -> f32 {
        let i = back as usize;
        let f = back - i as f32;
        hermite(self.read(i.wrapping_sub(1).max(1).min(i + 1)), self.read(i), self.read(i + 1), self.read(i + 2), f)
    }
    pub fn clear(&mut self) {
        self.buf.fill(0.0);
    }
}

/// The curve through four neighbours, at `f` between the second and the third.
#[inline(always)]
pub fn hermite(xm1: f32, x0: f32, x1: f32, x2: f32, f: f32) -> f32 {
    let c = (x1 - xm1) * 0.5;
    let v = x0 - x1;
    let w = c + v;
    let a = w + v + (x2 - x0) * 0.5;
    let b = w + a;
    ((a * f - b) * f + c) * f + x0
}

/// An all-pass: every frequency comes out as loud as it went in, but smeared in time. A few of these in a row turn a
/// click into a soft cloud, which is what a reverb wants at its door.
#[derive(Clone, Debug)]
pub struct AllPass {
    line: Delay,
    len: usize,
    pub g: f32,
}
impl AllPass {
    pub fn new(len: usize, g: f32) -> Self {
        AllPass { line: Delay::new(len.max(1)), len: len.max(1), g }
    }
    #[inline(always)]
    pub fn run(&mut self, x: f32) -> f32 {
        let d = self.line.read(self.len);
        let v = x + d * self.g;
        self.line.push(v);
        d - v * self.g
    }
    pub fn clear(&mut self) {
        self.line.clear();
    }
}
