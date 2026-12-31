//! Drums made of noise: clap, shaker, güiro, impact and riser.
use super::drum::{put, Hit};
use crate::dsp::osc::tables;
use crate::dsp::svf::g_for;
use crate::dsp::{fall, pole, tanh};
use crate::units::specs::drum::*;

pub fn start(h: &mut Hit) {
    let sr = h.rate;
    let bright = 0.7 + 0.6 * h.tone;
    match h.model {
        CLAP => {
            // Four hands, a hundredth of a second apart and never quite even.
            let mut at = 0.0;
            for k in 0..4 {
                h.ph[k] = at * sr;
                at += 0.0095 + 0.003 * h.rng.uni();
            }
            for side in 0..2 {
                h.f[side].set(1150.0 * h.ratio * bright, 1.5, sr);
                h.f[2 + side].set(2700.0 * h.ratio * bright, 0.9, sr);
            }
        }
        SHAKER => {
            for side in 0..2 {
                h.f[side].set(5600.0 * h.ratio * bright, 0.9, sr);
            }
        }
        IMPACT => h.env = [1.0, 1.0, 1.0, 1.0, 0.0, 0.0],
        GUIRO => {
            // The hollow of the gourd, and the scratch of the stick above it. The first ridge is met at once.
            for side in 0..2 {
                h.f[side].set(2500.0 * h.ratio * bright, 2.2, sr);
                h.f[2 + side].set(5200.0 * h.ratio * bright, 1.2, sr);
            }
            h.ph[0] = 1.0;
        }
        _ => {}
    }
}

pub fn run(h: &mut Hit, left: &mut [f32], right: &mut [f32]) {
    match h.model {
        CLAP => clap(h, left, right),
        SHAKER => shaker(h, left, right),
        IMPACT => impact(h, left, right),
        GUIRO => guiro(h, left, right),
        _ => riser(h, left, right),
    }
}

/// Noise with a little of its own on each side.
#[inline(always)]
fn pair(h: &mut Hit) -> (f32, f32) {
    let (a, b) = (h.rng.bi(), h.rng.bi());
    let wide = 0.3 + 0.7 * h.width;
    (a + wide * b, a - wide * b)
}

/// Several hands that do not meet at the same instant, then the room. Each hand falls only part of the way before
/// the next one lands, so there is no gap between them, and the last one rings out into the tail.
fn clap(h: &mut Hit, left: &mut [f32], right: &mut [f32]) {
    let sr = h.rate;
    let hand = fall(0.0065, sr);
    let tail = fall(0.085 * h.len, sr);
    let room = fall(0.22 * h.len, sr);
    for i in 0..left.len() {
        let t = h.t as f32;
        for k in 0..4 {
            if t >= h.ph[k] && t < h.ph[k] + 1.0 {
                h.env[0] = [0.75, 0.9, 0.82, 1.0][k];
                h.env[2] = k as f32;
                if k == 3 {
                    h.env[1] = 0.28;
                }
            }
        }
        let (nl, nr) = pair(h);
        h.f[0].run(nl);
        h.f[1].run(nr);
        h.f[2].run(nl);
        h.f[3].run(nr);
        let env = h.env[0] + h.env[1];
        let air = 0.3 + 0.5 * h.noise;
        let l = (h.f[0].band_unit() + h.f[2].band_unit() * air) * env;
        let r = (h.f[1].band_unit() + h.f[3].band_unit() * air) * env;
        h.env[0] *= if h.env[2] < 3.0 { hand } else { tail };
        h.env[1] *= room;
        let level = if h.env[2] < 3.0 { 1.0 } else { env };
        let push = 1.0 + 3.0 * h.drive;
        put(h, i, left, right, tanh(l * push) * 0.8, tanh(r * push) * 0.8, level);
    }
}

/// Seeds thrown forward and falling back: the sound swells for an instant before it dies.
fn shaker(h: &mut Hit, left: &mut [f32], right: &mut [f32]) {
    let swell = 0.004 + 0.02 * (1.0 - h.punch);
    let ring = 0.05 * h.len;
    for i in 0..left.len() {
        let t = h.secs();
        let env = if t < swell { t / swell } else { (-(t - swell) / ring).exp() };
        let (nl, nr) = pair(h);
        h.f[0].run(nl);
        h.f[1].run(nr);
        let (l, r) = ((h.f[0].band_unit() + 0.3 * h.f[0].high) * env, (h.f[1].band_unit() + 0.3 * h.f[1].high) * env);
        let level = if t < swell { 1.0 } else { env };
        put(h, i, left, right, l * 0.5, r * 0.5, level);
    }
}

/// A stick drawn over the ridges of a gourd: a row of short ticks that come faster towards the end of the stroke,
/// each ringing in the hollow body. A short decay is the short stroke, a long one the long scrape.
fn guiro(h: &mut Hit, left: &mut [f32], right: &mut [f32]) {
    let sr = h.rate;
    let stroke = 0.16 * h.len;
    let rise = (0.12 * stroke * (1.5 - h.punch)).max(0.003);
    let tick = fall(0.0022, sr);
    let after = fall(0.014, sr);
    // What is heard between two ridges: the stick never quite leaves the gourd.
    let hiss = 0.04 + 0.25 * h.noise;
    for i in 0..left.len() {
        let t = h.secs();
        if t < stroke {
            let along = t / stroke;
            // Ridges in a second. The hand speeds up through the stroke.
            h.ph[0] += (55.0 + 60.0 * h.bend + 75.0 * along) / sr;
            if h.ph[0] >= 1.0 {
                h.ph[0] -= 1.0;
                h.env[0] = 0.55 + 0.45 * h.rng.uni();
            }
            h.env[1] = (t / rise).min(1.0) * (1.0 - 0.45 * along * along);
        } else {
            h.env[1] *= after;
        }
        let (nl, nr) = pair(h);
        let scrape = h.env[0] + hiss;
        h.env[0] *= tick;
        for (k, n) in [nl, nr, nl, nr].into_iter().enumerate() {
            h.f[k].run(n * scrape);
        }
        let l = (h.f[0].band_unit() + 0.5 * h.f[2].band_unit()) * h.env[1];
        let r = (h.f[1].band_unit() + 0.5 * h.f[3].band_unit()) * h.env[1];
        let level = if t < stroke { 1.0 } else { h.env[1] };
        put(h, i, left, right, l, r, level);
    }
}

/// A blow: a tone that falls into the depth, and dark noise that closes behind it.
fn impact(h: &mut Hit, left: &mut [f32], right: &mut [f32]) {
    let (sr, tabs) = (h.rate, tables());
    let drop = fall(0.11 + 0.1 * h.bend, sr);
    let boom = fall(0.85 * h.len, sr);
    let dust = fall(0.55 * h.len, sr);
    let close = fall(0.22 * h.len, sr);
    let crack = fall(0.004, sr);
    let push = 1.0 + 5.0 * h.drive;
    for i in 0..left.len() {
        if h.t % 16 == 0 {
            // The noise's filter falls from bright to dull.
            h.env[4] = g_for((140.0 + 7000.0 * (0.3 + 0.7 * h.tone) * h.env[3]) * h.ratio, sr);
        }
        let g = h.env[4] / (1.0 + h.env[4]);
        h.ph[0] += (36.0 + 110.0 * h.env[0]) * h.ratio / sr;
        h.ph[0] = crate::dsp::frac(h.ph[0]);
        let tone = tanh(tabs.sin(h.ph[0]) * h.env[1] * push) / push.sqrt();
        let (nl, nr) = pair(h);
        h.lp[0] += g * (nl - h.lp[0]);
        h.lp[1] += g * (nr - h.lp[1]);
        h.lp[2] += g * (h.lp[0] - h.lp[2]);
        h.lp[3] += g * (h.lp[1] - h.lp[3]);
        let hit = nl * h.env[5] * h.punch;
        let amount = (0.5 + h.noise) * h.env[2] * 1.6;
        let (l, r) = (tone + h.lp[2] * amount + hit, tone + h.lp[3] * amount + hit);
        if h.t == 0 {
            h.env[5] = 1.0;
        }
        h.env[0] *= drop;
        h.env[1] *= boom;
        h.env[2] *= dust;
        h.env[3] *= close;
        h.env[5] *= crack;
        let level = h.env[1].max(h.env[2]);
        put(h, i, left, right, l * 0.8, r * 0.8, level);
    }
}

/// The way up to a drop: noise through a band that climbs, and a tone that climbs with it, growing all the way.
/// It lasts as long as the decay knob says (half a second to eight), or until its note ends.
fn riser(h: &mut Hit, left: &mut [f32], right: &mut [f32]) {
    let (sr, tabs) = (h.rate, tables());
    let length = 2.0 * h.len;
    let wet = pole(9000.0, sr);
    for i in 0..left.len() {
        let x = (h.secs() / length).min(1.0);
        if h.t % 16 == 0 {
            let hz = 260.0 * 34f32.powf(x) * h.ratio;
            let q = 1.5 + 5.0 * h.tone;
            h.f[0].set(hz, q, sr);
            h.f[1].set(hz * 1.07, q, sr);
        }
        if (x >= 1.0 || !h.held) && h.gate_step == 0.0 {
            h.fade(0.03);
        }
        let (nl, nr) = pair(h);
        h.f[0].run(nl);
        h.f[1].run(nr);
        // A tremble that gets faster makes the last moment tense.
        h.ph[1] = crate::dsp::frac(h.ph[1] + (4.0 + 14.0 * x * x) / sr);
        let tremble = 1.0 - h.punch * 0.5 * (0.5 + 0.5 * tabs.sin(h.ph[1]));
        h.ph[0] += 110.0 * 2f32.powf(4.0 * h.bend * x) * h.ratio / sr;
        h.ph[0] = crate::dsp::frac(h.ph[0]);
        let tone = tabs.sin(h.ph[0]) * (1.0 - h.noise) * 0.5;
        let grow = x * x * tremble;
        h.lp[0] += wet * ((h.f[0].band * (0.4 + h.noise) + tone) * grow - h.lp[0]);
        h.lp[1] += wet * ((h.f[1].band * (0.4 + h.noise) + tone) * grow - h.lp[1]);
        let (l, r) = (h.lp[0] * 0.5, h.lp[1] * 0.5);
        put(h, i, left, right, l, r, 1.0);
    }
}
