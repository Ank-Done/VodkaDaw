//! The drums with a pitch: kick, 808, snare, tom, conga, rim, tick and cowbell.
use super::drum::{put, Hit};
use crate::dsp::osc::{blep, tables};
use crate::dsp::{fall, pole, tanh};
use crate::units::specs::drum::*;

pub fn start(h: &mut Hit) {
    let sr = h.rate;
    let bend = h.bend * 2.0;
    match h.model {
        KICK => {
            // Two falls of pitch: a short knock that is the "click" of the beater, and the longer drop of the skin.
            h.env = [2.8 * bend * (0.4 + 1.2 * h.punch), 1.2 * bend, 1.0, 1.0, 0.0, 0.0];
        }
        K808 => h.env = [1.6 * bend * (0.3 + 1.4 * h.punch), 0.0, 1.0, 1.0, 0.0, 0.0],
        SNARE => {
            h.env = [0.55 * bend, 1.0, 1.0, 1.0, 1.0, 0.0];
            h.f[0].set(1800.0 + 5200.0 * h.tone, 0.6, sr);
            h.f[1].set(1800.0 + 5200.0 * h.tone, 0.6, sr);
            h.f[2].set(190.0 * h.ratio, 0.7, sr);
            h.f[3].set(190.0 * h.ratio, 0.7, sr);
        }
        TOM | CONGA => h.env = [if h.model == TOM { 0.7 } else { 0.22 } * bend, 1.0, 1.0, 1.0, 0.0, 0.0],
        RIM | TICK => {
            h.env = [1.0, 1.0, 1.0, 0.0, 0.0, 0.0];
            let centre = if h.model == RIM { 1750.0 } else { 3400.0 };
            h.f[0].set(centre * h.ratio * (0.7 + 0.6 * h.tone), 3.0, sr);
        }
        _ => {
            h.env = [1.0, 1.0, 0.0, 0.0, 0.0, 0.0];
            h.f[0].set(2640.0 * h.ratio * (0.6 + 0.8 * h.tone), 1.6, sr);
        }
    }
}

pub fn run(h: &mut Hit, left: &mut [f32], right: &mut [f32]) {
    match h.model {
        KICK => kick(h, left, right),
        K808 => bass(h, left, right),
        SNARE => snare(h, left, right),
        TOM | CONGA => skin(h, left, right),
        RIM | TICK => tick(h, left, right),
        _ => cowbell(h, left, right),
    }
}

/// A sine that falls in pitch, pressed a little into saturation, with a short burst of filtered noise on top.
fn kick(h: &mut Hit, left: &mut [f32], right: &mut [f32]) {
    let (sr, tabs) = (h.rate, tables());
    let f0 = 49.0 * h.ratio / sr;
    let (knock, drop) = (fall(0.004, sr), fall(0.05 + 0.03 * h.tone, sr));
    let (ring, snap) = (fall(0.21 * h.len, sr), fall(0.0025, sr));
    let hold = (0.012 * sr) as u32;
    let push = 1.0 + 5.0 * h.drive;
    let even = 1.0 / tanh(push).max(0.5);
    let (lp, hp) = (pole(5500.0, sr), pole(900.0, sr));
    for i in 0..left.len() {
        h.ph[0] += f0 * (1.0 + h.env[0] + h.env[1]);
        h.ph[0] = crate::dsp::frac(h.ph[0]);
        let body = tabs.sin(h.ph[0]);
        // A touch of the second overtone gives the note its place in small speakers.
        let mut s = (body + 0.18 * h.tone * tabs.sin(h.ph[0] * 2.0) * h.env[2]) * h.env[2];
        s = tanh(s * push) * even;
        let n = h.rng.bi();
        h.lp[0] += lp * (n - h.lp[0]);
        h.lp[1] += hp * (h.lp[0] - h.lp[1]);
        s += (h.lp[0] - h.lp[1]) * h.env[3] * h.noise * h.punch * 1.4;
        h.env[0] *= knock;
        h.env[1] *= drop;
        h.env[3] *= snap;
        if h.t > hold {
            h.env[2] *= ring;
        }
        let level = h.env[2];
        put(h, i, left, right, s * 0.9, s * 0.9, level);
    }
}

/// The long bass drum of drum machines: a sine that can be played as a bass line. It rings while its note is held
/// and slides to the next note when that one glides.
fn bass(h: &mut Hit, left: &mut [f32], right: &mut [f32]) {
    let (sr, tabs) = (h.rate, tables());
    let knock = fall(0.012, sr);
    let ring = fall(if h.held { 1.1 * h.len } else { 0.09 }, sr);
    let snap = fall(0.002, sr);
    let push = 1.0 + 9.0 * h.drive;
    let even = 1.0 / tanh(push).max(0.5);
    let lp = pole(3000.0, sr);
    for i in 0..left.len() {
        if h.ratio != h.ratio_to {
            let up = h.ratio_to > h.ratio;
            h.ratio *= if up { 1.0 + h.glide } else { 1.0 / (1.0 + h.glide) };
            if (h.ratio > h.ratio_to) == up {
                h.ratio = h.ratio_to;
            }
        }
        h.ph[0] += 65.406 * h.ratio / sr * (1.0 + h.env[0]);
        h.ph[0] = crate::dsp::frac(h.ph[0]);
        let mut s = tabs.sin(h.ph[0]) * h.env[2];
        s = tanh(s * push + 0.25 * h.tone * s * s) * even;
        h.lp[0] += lp * (h.rng.bi() - h.lp[0]);
        s += h.lp[0] * h.env[3] * h.noise * h.punch;
        h.env[0] *= knock;
        h.env[3] *= snap;
        h.env[2] *= ring;
        let level = h.env[2];
        put(h, i, left, right, s * 0.85, s * 0.85, level);
    }
}

/// Two tones of the skin and the rattle of the wires: noise through a wide band, each side with noise of its own.
fn snare(h: &mut Hit, left: &mut [f32], right: &mut [f32]) {
    let (sr, tabs) = (h.rate, tables());
    let f = 186.0 * h.ratio / sr;
    let drop = fall(0.018, sr);
    let (skin, skin2) = (fall(0.11 * h.len, sr), fall(0.06 * h.len, sr));
    let wires = fall((0.13 + 0.1 * h.noise) * h.len, sr);
    let snap = fall(0.0015, sr);
    let push = 1.0 + 4.0 * h.drive;
    let body = 1.1 - 0.6 * h.noise;
    let rattle = 0.5 + 1.1 * h.noise;
    let wide = 0.5 * h.width;
    for i in 0..left.len() {
        let bend = 1.0 + h.env[0];
        h.ph[0] += f * bend;
        h.ph[1] += f * 1.62 * bend;
        h.ph[0] = crate::dsp::frac(h.ph[0]);
        h.ph[1] = crate::dsp::frac(h.ph[1]);
        let tone = (tabs.sin(h.ph[0]) * h.env[1] + 0.55 * tabs.sin(h.ph[1]) * h.env[2]) * body;
        let (a, b) = (h.rng.bi(), h.rng.bi());
        let (nl, nr) = (a + wide * b, a - wide * b);
        h.f[0].run(nl);
        h.f[1].run(nr);
        // The wires: mostly the band, with some of what lies above it for the sizzle.
        let wl = h.f[0].band * 0.9 + h.f[0].high * 0.35;
        let wr = h.f[1].band * 0.9 + h.f[1].high * 0.35;
        // Nothing of the rattle below the skin's own note.
        h.f[2].run(wl);
        h.f[3].run(wr);
        let click = a * h.env[4] * h.punch * 0.8;
        let (l, r) = (tone + h.f[2].high * h.env[3] * rattle + click, tone + h.f[3].high * h.env[3] * rattle + click);
        h.env[0] *= drop;
        h.env[1] *= skin;
        h.env[2] *= skin2;
        h.env[3] *= wires;
        h.env[4] *= snap;
        let level = h.env[1].max(h.env[3]);
        put(h, i, left, right, tanh(l * push * 0.6) / push.sqrt() * 1.2, tanh(r * push * 0.6) / push.sqrt() * 1.2, level);
    }
}

/// A skin without wires: toms and congas. The first two ways a round skin swings, and the slap of the hand or stick.
fn skin(h: &mut Hit, left: &mut [f32], right: &mut [f32]) {
    let (sr, tabs) = (h.rate, tables());
    let tom = h.model == TOM;
    let f = if tom { 112.0 } else { 232.0 } * h.ratio / sr;
    let drop = fall(if tom { 0.07 } else { 0.03 }, sr);
    let ring = fall(if tom { 0.28 } else { 0.16 } * h.len, sr);
    let over = fall(if tom { 0.09 } else { 0.05 } * h.len, sr);
    let snap = fall(if tom { 0.004 } else { 0.007 }, sr);
    let lp = pole(if tom { 4000.0 } else { 2500.0 + 5000.0 * h.tone }, sr);
    let push = 1.0 + 4.0 * h.drive;
    for i in 0..left.len() {
        let bend = 1.0 + h.env[0];
        h.ph[0] += f * bend;
        h.ph[1] += f * 1.593 * bend;
        h.ph[0] = crate::dsp::frac(h.ph[0]);
        h.ph[1] = crate::dsp::frac(h.ph[1]);
        let mut s = tabs.sin(h.ph[0]) * h.env[1] + (0.2 + 0.4 * h.tone) * tabs.sin(h.ph[1]) * h.env[2];
        h.lp[0] += lp * (h.rng.bi() - h.lp[0]);
        s += h.lp[0] * h.env[3] * h.noise * (0.4 + h.punch);
        s = tanh(s * push) / push.sqrt();
        h.env[0] *= drop;
        h.env[1] *= ring;
        h.env[2] *= over;
        h.env[3] *= snap;
        let level = h.env[1];
        put(h, i, left, right, s, s, level);
    }
}

/// Wood on a rim, or a plain tick: two short tones that do not fit each other, a click, and a small box around them.
fn tick(h: &mut Hit, left: &mut [f32], right: &mut [f32]) {
    let (sr, tabs) = (h.rate, tables());
    let rim = h.model == RIM;
    let f = if rim { 470.0 } else { 1250.0 } * h.ratio / sr;
    let (a, b) = (fall(if rim { 0.022 } else { 0.011 } * h.len, sr), fall(if rim { 0.012 } else { 0.006 } * h.len, sr));
    let snap = fall(0.0012, sr);
    for i in 0..left.len() {
        h.ph[0] += f;
        h.ph[1] += f * 2.13;
        h.ph[0] = crate::dsp::frac(h.ph[0]);
        h.ph[1] = crate::dsp::frac(h.ph[1]);
        let tone = tabs.sin(h.ph[0]) * h.env[0] + 0.7 * tabs.sin(h.ph[1]) * h.env[1];
        let click = h.rng.bi() * h.env[2] * (0.3 + h.noise);
        h.f[0].run(tone * 0.6 + click);
        let s = tone * 0.5 + h.f[0].band * (0.5 + h.punch);
        h.env[0] *= a;
        h.env[1] *= b;
        h.env[2] *= snap;
        let level = h.env[0];
        put(h, i, left, right, s, s, level);
    }
}

/// Two square waves a fifth and a bit apart, through a band: the cowbell of the old machines.
fn cowbell(h: &mut Hit, left: &mut [f32], right: &mut [f32]) {
    let sr = h.rate;
    let (f1, f2) = (540.0 * h.ratio / sr, 800.0 * h.ratio / sr);
    let (fast, slow) = (fall(0.012, sr), fall(0.11 * h.len, sr));
    let square = |ph: f32, dt: f32| {
        let half = crate::dsp::frac(ph + 0.5);
        (if ph < 0.5 { 1.0 } else { -1.0 }) + blep(ph, dt) - blep(half, dt)
    };
    for i in 0..left.len() {
        h.ph[0] += f1;
        h.ph[1] += f2;
        h.ph[0] = crate::dsp::frac(h.ph[0]);
        h.ph[1] = crate::dsp::frac(h.ph[1]);
        let x = square(h.ph[0], f1) + square(h.ph[1], f2);
        h.f[0].run(x * 0.5);
        let env = 0.6 * h.env[0] * (0.5 + h.punch) + 0.5 * h.env[1];
        let s = (h.f[0].band * 0.8 + x * 0.08) * env;
        h.env[0] *= fast;
        h.env[1] *= slow;
        let level = h.env[1];
        put(h, i, left, right, s, s, level);
    }
}
