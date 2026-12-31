//! Sawtooth and triangle waves without aliasing. A naive sawtooth has overtones far above what the sound card can
//! play; they fold back as tones that do not belong to the note. Here every wave is read from a table that holds only
//! the overtones that fit below half the sample rate at the pitch played: 31 tables, three for each octave.
use std::sync::OnceLock;

pub const SIZE: usize = 2048;
const MASK: usize = SIZE - 1;
const LEVELS: usize = 31;
const SINE: usize = 4096;

pub struct Tables {
    saw: Vec<[f32; SIZE]>,
    tri: Vec<[f32; SIZE]>,
    sine: Box<[f32; SINE]>,
}

/// Made once, off the sound thread: `engine()` and `render()` call this before the first sound.
pub fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(Tables::build)
}

/// How many overtones table `level` holds: 1024 in the lowest, one (a sine) in the highest.
fn overtones(level: usize) -> usize {
    ((1024.0 * 2f64.powf(-(level as f64) / 3.0)).floor() as usize).max(1)
}

impl Tables {
    fn build() -> Tables {
        let turn: Vec<f64> = (0..SIZE).map(|i| (std::f64::consts::TAU * i as f64 / SIZE as f64).sin()).collect();
        let mut saw = vec![[0f32; SIZE]; LEVELS];
        let mut tri = vec![[0f32; SIZE]; LEVELS];
        let (mut s, mut t) = (vec![0f64; SIZE], vec![0f64; SIZE]);
        let mut have = 0;
        // From the table with the fewest overtones to the fullest: each one is the one before plus some more.
        for level in (0..LEVELS).rev() {
            let want = overtones(level);
            for h in have + 1..=want {
                let odd = h % 2 == 1;
                let sa = -2.0 / (std::f64::consts::PI * h as f64);
                let ta = if odd { 8.0 / (std::f64::consts::PI.powi(2) * (h * h) as f64) * if h % 4 == 1 { 1.0 } else { -1.0 } } else { 0.0 };
                for i in 0..SIZE {
                    let v = turn[(h * i) & MASK];
                    s[i] += sa * v;
                    if odd {
                        t[i] += ta * v;
                    }
                }
            }
            have = want;
            for i in 0..SIZE {
                saw[level][i] = s[i] as f32;
                tri[level][i] = t[i] as f32;
            }
        }
        let mut sine = Box::new([0f32; SINE]);
        for (i, v) in sine.iter_mut().enumerate() {
            *v = (std::f64::consts::TAU * i as f64 / SINE as f64).sin() as f32;
        }
        Tables { saw, tri, sine }
    }

    /// The table for a wave that moves `dt` of its cycle in one sample: the fullest one whose overtones all stay
    /// below half the sample rate.
    #[inline]
    pub fn level(dt: f32) -> usize {
        let k = (3.0 * (SIZE as f32 * dt.abs().max(1e-6)).log2()).ceil();
        (k.max(0.0) as usize).min(LEVELS - 1)
    }
    #[inline(always)]
    pub fn saw_table(&self, level: usize) -> &[f32; SIZE] {
        &self.saw[level.min(LEVELS - 1)]
    }
    #[inline(always)]
    pub fn tri_table(&self, level: usize) -> &[f32; SIZE] {
        &self.tri[level.min(LEVELS - 1)]
    }
    /// A sine for a phase in turns. Any phase will do, also a negative one.
    #[inline(always)]
    pub fn sin(&self, turns: f32) -> f32 {
        let x = crate::dsp::frac(turns) * SINE as f32;
        let i = x as usize;
        let f = x - i as f32;
        let a = self.sine[i & (SINE - 1)];
        a + (self.sine[(i + 1) & (SINE - 1)] - a) * f
    }
}

/// Reads a table at a phase of 0 to 1, with a straight line between two entries.
#[inline(always)]
pub fn read(table: &[f32; SIZE], phase: f32) -> f32 {
    let x = phase * SIZE as f32;
    let i = x as usize;
    let f = x - i as f32;
    let a = table[i & MASK];
    a + (table[(i + 1) & MASK] - a) * f
}

/// The correction that takes the step out of a naive sawtooth or square near its jump ("polyBLEP"). Cheaper than a
/// table and good enough for the clashing squares of a cymbal, whose sound is noise anyway.
#[inline(always)]
pub fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let u = t / dt;
        u + u - u * u - 1.0
    } else if t > 1.0 - dt {
        let u = (t - 1.0) / dt;
        u * u + u + u + 1.0
    } else {
        0.0
    }
}
