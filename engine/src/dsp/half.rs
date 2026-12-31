//! Working at four times the sample rate. Distortion makes new overtones; at the plain rate those above half of it
//! fold back as false tones. So the signal is first brought to four times the rate, bent there, and brought back
//! with everything above the old limit filtered away.
//!
//! The filters are "polyphase all-pass half-band" filters: two chains of tiny all-pass filters whose sum is a steep
//! low pass. They cost little and add no delay that the mixer would have to make up for.

#[derive(Clone, Copy, Debug, Default)]
struct Ap {
    x1: f32,
    y1: f32,
}
impl Ap {
    #[inline(always)]
    fn run(&mut self, c: f32, x: f32) -> f32 {
        let y = self.x1 + c * (x - self.y1);
        self.x1 = x;
        self.y1 = y;
        y
    }
}

/// 104 dB down from 0.26 of the rate on: for the step between the plain rate and its double, where the wanted band
/// reaches right up to the edge.
const STEEP_A: [f32; 6] = [0.036_681_502, 0.274_631_76, 0.561_098_97, 0.769_741_83, 0.892_260_8, 0.962_094_55];
const STEEP_B: [f32; 6] = [0.136_547_62, 0.423_138_62, 0.677_540_05, 0.839_889_6, 0.931_541_96, 0.987_816_4];
/// 69 dB down from 0.3 on: for the step from double to fourfold, where the wanted band ends far below the edge.
const EASY_A: [f32; 2] = [0.079_866_43, 0.545_353_65];
const EASY_B: [f32; 2] = [0.283_829_34, 0.834_411_9];

#[derive(Clone, Copy, Debug)]
struct Half<const N: usize> {
    a: [Ap; N],
    b: [Ap; N],
    held: f32,
}
impl<const N: usize> Default for Half<N> {
    fn default() -> Self {
        Half { a: [Ap::default(); N], b: [Ap::default(); N], held: 0.0 }
    }
}
impl<const N: usize> Half<N> {
    /// One sample in, two out at double the rate.
    #[inline(always)]
    fn up(&mut self, ca: &[f32; N], cb: &[f32; N], x: f32) -> (f32, f32) {
        let (mut p, mut q) = (x, x);
        for i in 0..N {
            p = self.a[i].run(ca[i], p);
            q = self.b[i].run(cb[i], q);
        }
        (p, q)
    }
    /// Two samples of the double rate in, one out.
    #[inline(always)]
    fn down(&mut self, ca: &[f32; N], cb: &[f32; N], x0: f32, x1: f32) -> f32 {
        let (mut p, mut q) = (x0, x1);
        for i in 0..N {
            p = self.a[i].run(ca[i], p);
            q = self.b[i].run(cb[i], q);
        }
        // The second chain is one sample of the double rate behind the first.
        let y = (p + self.held) * 0.5;
        self.held = q;
        y
    }
}

/// One channel's way up to four times the rate and back.
#[derive(Clone, Copy, Debug, Default)]
pub struct Over4 {
    up1: Half<6>,
    up2: Half<2>,
    down2: Half<2>,
    down1: Half<6>,
}
impl Over4 {
    /// Runs `bend` on four samples for each one that comes in.
    #[inline(always)]
    pub fn run(&mut self, x: f32, mut bend: impl FnMut(f32) -> f32) -> f32 {
        let (a, b) = self.up1.up(&STEEP_A, &STEEP_B, x);
        let (a0, a1) = self.up2.up(&EASY_A, &EASY_B, a);
        let (b0, b1) = self.up2.up(&EASY_A, &EASY_B, b);
        let lo = self.down2.down(&EASY_A, &EASY_B, bend(a0), bend(a1));
        let hi = self.down2.down(&EASY_A, &EASY_B, bend(b0), bend(b1));
        self.down1.down(&STEEP_A, &STEEP_B, lo, hi)
    }
    pub fn reset(&mut self) {
        *self = Over4::default();
    }
}

/// From double the rate back to the plain one, for sound that was made at double the rate to keep its overtones
/// clean (the FM instrument does that).
#[derive(Clone, Copy, Debug, Default)]
pub struct Down2 {
    half: Half<6>,
}
impl Down2 {
    #[inline(always)]
    pub fn run(&mut self, first: f32, second: f32) -> f32 {
        self.half.down(&STEEP_A, &STEEP_B, first, second)
    }
}
