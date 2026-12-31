//! Metal: hats, ride, crash, splash, china, tambourine and struck metal.
//!
//! A cymbal has no pitch because its overtones fit no pattern. The old drum machines found a cheap way to that
//! sound: six square waves at odd distances, mixed and filtered. That is the source here too, with two things
//! added so that it shimmers instead of hissing: each side has its own set of six, a little apart in pitch, and
//! the filter that shapes them breathes slowly, each side at its own pace.
use super::drum::{put, Hit};
use crate::dsp::osc::{blep, tables};
use crate::dsp::{fall, pole};
use crate::units::specs::drum::*;

/// The six pitches, in Hz. No two stand in a simple ratio.
const SIX: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];
/// How struck metal of three shapes divides its overtones: a block, a tube, a plate.
const LADDERS: [[f32; 6]; 3] = [[1.0, 1.48, 2.09, 2.61, 3.34, 4.12], [1.0, 2.756, 5.404, 8.933, 13.34, 18.64], [1.0, 1.59, 2.14, 2.65, 3.16, 3.5]];

pub fn start(h: &mut Hit) {
    let sr = h.rate;
    // (band centre, band Q, low cut) of each model.
    let (centre, q, cut) = match h.model {
        CLOSED_HAT => (9000.0, 1.1, 7000.0),
        OPEN_HAT => (8500.0, 0.9, 6000.0),
        RIDE => (5600.0, 0.7, 3000.0),
        CRASH => (6800.0, 0.5, 2600.0),
        PEDAL_HAT => (6800.0, 1.3, 4800.0),
        SPLASH => (8200.0, 0.6, 3800.0),
        CHINA => (4300.0, 0.9, 1700.0),
        TAMBOURINE => (9800.0, 1.4, 6400.0),
        _ => (0.0, 1.0, 0.0),
    };
    if h.model == METAL {
        for k in 0..6 {
            h.lp[k] = 1.0 / (1.0 + 0.55 * k as f32);
        }
        h.env = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        return;
    }
    let bright = 0.6 + 0.8 * h.tone;
    for side in 0..2 {
        h.f[side].set(centre * bright, q, sr);
        h.f[2 + side].set(cut * bright, 0.7, sr);
    }
    for k in 0..12 {
        h.ph[k] = h.rng.uni();
    }
    // env: 0 the ring, 1 the stroke, 2 the bell of the ride, 3 the breath's phase left, 4 right.
    h.env = [1.0, 1.0, 1.0, h.rng.uni(), h.rng.uni(), centre * bright];
}

pub fn run(h: &mut Hit, left: &mut [f32], right: &mut [f32]) {
    if h.model == METAL {
        return struck(h, left, right);
    }
    let sr = h.rate;
    let (ring_s, stroke_s, squares, hiss, pitch) = match h.model {
        CLOSED_HAT => (0.038, 0.004, 0.9, 0.45, 1.0),
        OPEN_HAT => (0.3, 0.006, 0.9, 0.55, 1.0),
        RIDE => (0.7, 0.012, 0.7, 0.2, 0.72),
        // The foot closes the pair: a soft "chick", lower and rounder than a stick on the closed hat.
        PEDAL_HAT => (0.05, 0.009, 0.8, 0.3, 0.9),
        // Small and thin: it speaks at once and is gone before a crash has opened.
        SPLASH => (0.36, 0.02, 0.6, 0.8, 1.62),
        // The upturned edge makes it bark: lower, narrower, with the squares to the front.
        CHINA => (0.8, 0.03, 0.95, 0.5, 0.84),
        TAMBOURINE => (0.13, 0.008, 1.0, 0.2, 1.9),
        _ => (1.1, 0.03, 0.55, 0.85, 1.31),
    };
    // The jingles of a tambourine do not land together: two more arrive after the hand.
    let (second, third) = ((0.021 * sr) as u32, (0.046 * sr) as u32);
    let ring = fall(ring_s * h.len, sr);
    let stroke = fall(stroke_s, sr);
    let bell = fall(0.5 * h.len, sr);
    let hiss = hiss * (0.4 + 1.2 * h.noise);
    let breathes = matches!(h.model, OPEN_HAT | RIDE | CRASH | SPLASH | CHINA);
    let tabs = tables();
    let apart = 1.0 + 0.011 * h.width;
    let mut steps = [0f32; 12];
    for k in 0..6 {
        steps[k] = (SIX[k] * pitch * h.ratio / sr).min(0.45);
        steps[6 + k] = (SIX[k] * pitch * h.ratio * apart / sr).min(0.45);
    }
    let bell_step = 587.0 * h.ratio / sr;
    let dark = pole(11_000.0, sr);
    for i in 0..left.len() {
        if breathes && h.t % 16 == 0 {
            // The band moves up and down by a sixth of its place, a few times a second.
            let centre = h.env[5] * if matches!(h.model, CRASH | SPLASH | CHINA) { 0.75 + 0.25 * h.env[0] } else { 1.0 };
            h.env[3] = crate::dsp::frac(h.env[3] + 16.0 * 4.3 / sr);
            h.env[4] = crate::dsp::frac(h.env[4] + 16.0 * 5.9 / sr);
            let q = if h.model == RIDE { 0.7 } else { 0.55 };
            h.f[0].set(centre * (1.0 + 0.16 * tabs.sin(h.env[3])), q, sr);
            h.f[1].set(centre * (1.0 + 0.16 * tabs.sin(h.env[4])), q, sr);
        }
        if h.model == TAMBOURINE && (h.t == second || h.t == third) {
            h.env[0] = h.env[0].max(if h.t == second { 0.7 } else { 0.45 });
            h.env[1] = 0.6;
        }
        let mut side = [0f32; 2];
        for s in 0..2 {
            let mut x = 0.0;
            for k in 0..6 {
                let (ph, dt) = (&mut h.ph[s * 6 + k], steps[s * 6 + k]);
                *ph += dt;
                *ph = crate::dsp::frac(*ph);
                let half = crate::dsp::frac(*ph + 0.5);
                x += (if *ph < 0.5 { 1.0 } else { -1.0 }) + blep(*ph, dt) - blep(half, dt);
            }
            let n = h.rng.bi();
            let mix = x * squares / 3.0 + n * hiss;
            h.f[s].run(mix);
            let shaped = h.f[s].band_unit() + mix * 0.25;
            h.f[2 + s].run(shaped);
            side[s] = h.f[2 + s].high;
        }
        // The first instant is brighter and louder than the ring: the stick itself.
        let env = h.env[0] * (1.0 + (0.6 + 1.6 * h.punch) * h.env[1]);
        let (mut l, mut r) = (side[0] * env, side[1] * env);
        if h.model == RIDE {
            // The ping of a ride: two clear tones under the wash.
            h.lp[2] = crate::dsp::frac(h.lp[2] + bell_step);
            h.lp[3] = crate::dsp::frac(h.lp[3] + bell_step * 1.49);
            let ping = (tabs.sin(h.lp[2]) + 0.6 * tabs.sin(h.lp[3])) * h.env[2] * (0.1 + 0.25 * h.punch);
            l += ping;
            r += ping;
        }
        h.lp[0] += dark * (l - h.lp[0]);
        h.lp[1] += dark * (r - h.lp[1]);
        h.env[0] *= ring;
        h.env[1] *= stroke;
        h.env[2] *= bell;
        let level = h.env[0];
        let (l, r) = (h.lp[0] * 0.55, h.lp[1] * 0.55);
        put(h, i, left, right, l, r, level);
    }
}

/// Six tones that ring down, the high ones first, after the knock of the hit. `tone` moves from a block of iron
/// over a tube to a plate.
fn struck(h: &mut Hit, left: &mut [f32], right: &mut [f32]) {
    let (sr, tabs) = (h.rate, tables());
    let place = (h.tone * 2.0).clamp(0.0, 1.999);
    let (from, mix) = (place as usize, place.fract());
    let base = 523.25 * h.ratio;
    let mut steps = [0f32; 6];
    let mut falls = [0f32; 6];
    for k in 0..6 {
        let ratio = LADDERS[from][k] + (LADDERS[from + 1][k] - LADDERS[from][k]) * mix;
        let hz = base * ratio;
        steps[k] = if hz < sr * 0.45 { hz / sr } else { 0.0 };
        falls[k] = fall(0.9 * h.len / (1.0 + 0.45 * k as f32), sr);
    }
    let snap = fall(0.002, sr);
    let wide = 0.6 * h.width;
    for i in 0..left.len() {
        let (mut l, mut r) = (0f32, 0f32);
        for k in 0..6 {
            if steps[k] == 0.0 {
                continue;
            }
            h.ph[k] += steps[k];
            h.ph[k] = crate::dsp::frac(h.ph[k]);
            let s = tabs.sin(h.ph[k]) * h.lp[k];
            h.lp[k] *= falls[k];
            // The overtones lean to one side and the other in turn.
            let lean = if k % 2 == 0 { wide } else { -wide } * (k as f32 / 6.0);
            l += s * (1.0 - lean);
            r += s * (1.0 + lean);
        }
        let knock = h.rng.bi() * h.env[0] * (0.2 + h.noise) * (0.5 + h.punch);
        h.env[0] *= snap;
        let level = h.lp[0];
        put(h, i, left, right, (l + knock) * 0.3, (r + knock) * 0.3, level);
    }
}
