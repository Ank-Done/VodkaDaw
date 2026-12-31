//! From the rate of the engine to a faster sound card, by a whole factor.
//!
//! A card set to 96 or 192 kHz gets the engine's 48 kHz (or 44.1) with one, three or seven frames put between
//! each two. Straight lines between them would do, were it not for the ear: they take 1.3 dB away at 10 kHz and
//! 4 dB at 18, so one would mix with dull ears and export songs that are too bright. Here the frames between come
//! from a low-pass filter (a windowed sinc, cut into one small filter for each place between two frames), which
//! leaves everything up to 18 kHz as it is and keeps the mirror images of the sound, which any such stuffing
//! makes above the engine's half rate, more than 80 dB down.
use std::f64::consts::PI;

/// Engine frames each output frame is made of. Twenty would reach 80 dB; the rest is the flat top up to 18 kHz.
pub const TAPS: usize = 32;
/// The shape of the Kaiser window: about 90 dB down outside the pass band.
const BETA: f64 = 9.0;
/// The most steps the tables are made for (384 kHz from 48).
pub const MOST: usize = 8;

/// By how much the engine runs slower than the device: a card at 96 or 192 kHz would make every instrument and
/// effect cost two or four times as much for sound nobody hears.
pub fn divider(device_rate: u32) -> u32 {
    (device_rate / 50_000 + 1).min(MOST as u32)
}

/// The modified Bessel function of the first kind, order zero: what a Kaiser window is made of.
fn bessel(x: f64) -> f64 {
    let (mut sum, mut term, mut k) = (1.0, 1.0, 1.0);
    while term > sum * 1e-17 {
        term *= (x / (2.0 * k)) * (x / (2.0 * k));
        sum += term;
        k += 1.0;
    }
    sum
}

pub struct Upsample {
    step: usize,
    /// `step` filters of `TAPS` numbers each: for place `p` between two frames, number `k` weighs the engine
    /// frame that came `k` frames before the newest.
    phases: Vec<f32>,
    /// The last `TAPS` engine frames of each side, newest first from `at`, written twice so that the window
    /// `at..at + TAPS` never has to wrap around.
    past: [[f32; TAPS * 2]; 2],
    at: usize,
    /// Which place between two engine frames the next output frame has.
    between: usize,
}

impl Upsample {
    /// Everything is computed here, once, when the stream opens; `run` only multiplies and adds.
    pub fn new(step: usize) -> Upsample {
        let step = step.clamp(1, MOST);
        let length = step * TAPS;
        let middle = (length - 1) as f64 / 2.0;
        // The cut lies at half the rate of the engine, which is 1 / (2 * step) of the device's.
        let cut = 0.5 / step as f64;
        let whole: Vec<f64> = (0..length)
            .map(|n| {
                let t = n as f64 - middle;
                let sinc = if t.abs() < 1e-9 { 2.0 * cut } else { (2.0 * PI * cut * t).sin() / (PI * t) };
                let across = t / (middle + 0.5);
                sinc * bessel(BETA * (1.0 - across * across).max(0.0).sqrt()) / bessel(BETA)
            })
            .collect();
        let mut phases = vec![0f32; length];
        for p in 0..step {
            // Each small filter adds up to one on its own, so that a still level stays exactly still.
            let sum: f64 = (0..TAPS).map(|k| whole[p + k * step]).sum();
            for k in 0..TAPS {
                phases[p * TAPS + k] = (whole[p + k * step] / sum) as f32;
            }
        }
        Upsample { step, phases, past: [[0.0; TAPS * 2]; 2], at: 0, between: 0 }
    }

    /// How much later the sound leaves than it came, in seconds: half the length of the filter.
    pub fn delay(&self, device_rate: f64) -> f64 {
        if self.step == 1 { 0.0 } else { (self.step * TAPS - 1) as f64 / 2.0 / device_rate.max(1.0) }
    }

    /// How many new frames of the engine the next `wanted` frames of the device need: one for each that starts
    /// a step.
    pub fn fresh(&self, wanted: usize) -> usize {
        (self.between + wanted + self.step - 1) / self.step - (self.between + self.step - 1) / self.step
    }

    /// Makes `wanted` device frames from `made` (the engine's frames, left and right in turn, `fresh(wanted)` of
    /// them) and hands each to `put` with its number. No memory is asked for and nothing can wait here: this
    /// runs on the sound's thread.
    pub fn run(&mut self, made: &[f32], wanted: usize, mut put: impl FnMut(usize, f32, f32)) {
        let mut next = made.chunks_exact(2);
        for i in 0..wanted {
            if self.between == 0 {
                // Too few frames cannot happen with `fresh`; if it ever did, the last one is held.
                let frame = next.next().map_or([self.past[0][self.at], self.past[1][self.at]], |f| [f[0], f[1]]);
                self.at = if self.at == 0 { TAPS - 1 } else { self.at - 1 };
                for (side, value) in frame.into_iter().enumerate() {
                    self.past[side][self.at] = value;
                    self.past[side][self.at + TAPS] = value;
                }
            }
            let (left, right) = if self.step == 1 {
                (self.past[0][self.at], self.past[1][self.at])
            } else {
                let weights = &self.phases[self.between * TAPS..(self.between + 1) * TAPS];
                let (l, r) = (&self.past[0][self.at..self.at + TAPS], &self.past[1][self.at..self.at + TAPS]);
                let (mut a, mut b) = (0f32, 0f32);
                for k in 0..TAPS {
                    a += weights[k] * l[k];
                    b += weights[k] * r[k];
                }
                (a, b)
            };
            put(i, left, right);
            self.between = (self.between + 1) % self.step;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sine of `hz` at the engine's rate, sent through the filter in pieces as a sound card asks for them.
    /// Gives a tenth of a second of the left side at the device's rate, after the filter has filled.
    fn through(step: usize, engine_rate: f64, hz: f64) -> Vec<f64> {
        let mut up = Upsample::new(step);
        let device_frames = (engine_rate * step as f64 / 10.0) as usize;
        let (mut out, mut n) = (Vec::new(), 0usize);
        let pieces = [1usize, 3, 480, 7, 1920, 2, 333];
        let mut piece = 0;
        while out.len() < device_frames + step * TAPS * 2 {
            let wanted = pieces[piece % pieces.len()];
            piece += 1;
            let made: Vec<f32> = (0..up.fresh(wanted))
                .flat_map(|_| {
                    let x = (2.0 * PI * hz * n as f64 / engine_rate).sin() as f32;
                    n += 1;
                    [x, -x]
                })
                .collect();
            let before = out.len();
            up.run(&made, wanted, |i, left, right| {
                assert_eq!(out.len(), before + i);
                assert_eq!(left, -right, "both sides get the same filter");
                out.push(f64::from(left));
            });
            assert_eq!(out.len(), before + wanted);
        }
        assert_eq!(n, out.len().div_ceil(step), "one engine frame for each step, over any split");
        out[step * TAPS * 2..step * TAPS * 2 + device_frames].to_vec()
    }

    /// How strong `hz` is in `sound`, as the height of a sine. A tenth of a second holds a whole number of
    /// waves of every frequency asked for here, so nothing leaks from one into another.
    fn level(sound: &[f64], rate: f64, hz: f64) -> f64 {
        let (mut re, mut im) = (0.0, 0.0);
        for (n, x) in sound.iter().enumerate() {
            let w = 2.0 * PI * hz * n as f64 / rate;
            re += x * w.cos();
            im += x * w.sin();
        }
        2.0 * (re * re + im * im).sqrt() / sound.len() as f64
    }

    fn db(x: f64) -> f64 {
        20.0 * x.max(1e-12).log10()
    }

    #[test]
    fn the_treble_stays_and_the_mirror_images_are_gone() {
        for (step, engine_rate, tones) in [(4usize, 48_000.0, [1000.0, 10_000.0, 15_000.0, 18_000.0]), (2, 48_000.0, [1000.0, 10_000.0, 15_000.0, 18_000.0]), (8, 48_000.0, [1000.0, 10_000.0, 15_000.0, 18_000.0]), (4, 44_100.0, [1000.0, 10_000.0, 14_000.0, 16_000.0]), (2, 44_100.0, [1000.0, 10_000.0, 14_000.0, 16_000.0])] {
            let device_rate = engine_rate * step as f64;
            let reference = level(&through(step, engine_rate, 1000.0), device_rate, 1000.0);
            assert!(db(reference).abs() < 0.01, "step {step}: 1 kHz comes out at {} dB", db(reference));
            for hz in tones {
                let out = through(step, engine_rate, hz);
                let here = db(level(&out, device_rate, hz) / reference);
                assert!(here.abs() < 0.1, "step {step} at {engine_rate}: {hz} Hz is {here} dB against 1 kHz");
                // The images of a tone lie at every multiple of the engine's rate, below and above it.
                for k in 1..=step / 2 {
                    for image in [k as f64 * engine_rate - hz, k as f64 * engine_rate + hz] {
                        if image < device_rate / 2.0 {
                            let there = db(level(&out, device_rate, image) / reference);
                            assert!(there < -80.0, "step {step} at {engine_rate}: the image of {hz} Hz at {image} Hz is {there} dB");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_very_fast_sound_card_does_not_make_the_engine_work_for_nothing() {
        for (device, engine) in [(44_100, 44_100), (48_000, 48_000), (88_200, 44_100), (96_000, 48_000), (176_400, 44_100), (192_000, 48_000), (384_000, 48_000)] {
            assert_eq!(device / divider(device), engine, "{device}");
        }
        // Under half a millisecond at every rate, and nothing at all when the rates are the same.
        for device in [88_200u32, 96_000, 176_400, 192_000, 384_000] {
            let delay = Upsample::new(divider(device) as usize).delay(f64::from(device));
            assert!(delay > 0.0 && delay < 0.0005, "{device}: {delay} s");
        }
        assert_eq!(Upsample::new(1).delay(48_000.0), 0.0);
        // At the same rate every frame goes through untouched.
        let mut same = Upsample::new(1);
        let mut got = Vec::new();
        same.run(&[0.25, -0.5, 1.0, 0.125], 2, |_, l, r| got.push((l, r)));
        assert_eq!(got, [(0.25, -0.5), (1.0, 0.125)]);
    }
}
