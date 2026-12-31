//! Drums that are a struck body: skins, wood, small metal, and the hands and seeds of hand percussion.
//!
//! A struck thing rings in a few tones of its own (its modes) that are rarely whole multiples of each other, and
//! the stroke itself adds a short noise. Every model here is one line of numbers for those two parts: which tones,
//! how loud, how long; which noise, how bright, how long. The same six knobs then mean the same on all of them.
use super::drum::{put, Hit};
use crate::dsp::osc::tables;
use crate::dsp::{fall, frac, tanh};
use crate::units::specs::drum::*;

/// One tone of the body: its pitch as a multiple of the lowest, its share, and the seconds it takes to die away.
type Mode = (f32, f32, f32);
const NO: Mode = (0.0, 0.0, 0.0);

struct Recipe {
    /// The lowest tone on the channel's root key, in Hz.
    hz: f32,
    modes: [Mode; 6],
    /// How far above its pitch the body starts (1 = twice as high), and the seconds it takes to come down.
    sweep: (f32, f32),
    /// The stroke: the band's centre in Hz, how narrow it is, its share, its seconds, and the seconds it swells.
    noise: (f32, f32, f32, f32, f32),
    /// The share of the noise an octave above the band: the wires of a snare, the seeds of a maraca.
    air: f32,
    /// The first instant, before any tone has formed.
    click: f32,
    /// How hard the drive knob presses this body. Wood and small metal stay clean.
    press: f32,
    /// How many times a second the noise rattles (a vibraslap, the scrape of a cabasa). 0: it does not.
    rattle: f32,
}

fn recipe(model: usize) -> Recipe {
    let r = |hz, modes, sweep, noise, air, click, press, rattle| Recipe { hz, modes, sweep, noise, air, click, press, rattle };
    match model {
        // A felt beater on a wide skin: the tone is short and low, the skin's other modes give it its "boxy" body.
        KICK_ACOUSTIC => r(62.0, [(1.0, 1.0, 0.11), (1.6, 0.35, 0.06), (2.3, 0.18, 0.05), (3.2, 0.08, 0.03), NO, NO], (0.9, 0.018), (2800.0, 0.7, 0.22, 0.02, 0.0), 0.3, 0.5, 0.6, 0.0),
        // Pressed until it is nearly square: the overtones come from the saturation, not from the skin.
        KICK_HARD => r(55.0, [(1.0, 1.0, 0.1), (2.0, 0.25, 0.05), (3.0, 0.12, 0.035), NO, NO, NO], (4.0, 0.03), (4500.0, 0.8, 0.15, 0.012, 0.0), 0.2, 0.8, 4.0, 0.0),
        // Two skins and a shell: the modes of a round skin (1 : 1.59 : 2.14 : 2.65) under the hiss of the wires.
        SNARE_ACOUSTIC => r(185.0, [(1.0, 0.8, 0.11), (1.59, 0.5, 0.07), (2.14, 0.3, 0.05), (2.65, 0.15, 0.04), NO, NO], (0.25, 0.012), (4200.0, 0.5, 0.9, 0.11, 0.0), 0.6, 0.5, 0.5, 0.0),
        SNARE_TIGHT => r(240.0, [(1.0, 0.7, 0.05), (1.5, 0.4, 0.035), NO, NO, NO, NO], (0.8, 0.01), (6500.0, 0.6, 0.8, 0.075, 0.0), 0.8, 0.5, 1.0, 0.0),
        // Wires drawn over the skin: almost no tone, and the noise swells before it falls.
        BRUSH => r(200.0, [(1.0, 0.12, 0.05), NO, NO, NO, NO, NO], (0.0, 0.01), (3200.0, 0.6, 0.9, 0.12, 0.035), 0.5, 0.0, 0.0, 0.0),
        SNAP => r(1200.0, [(1.0, 0.08, 0.012), NO, NO, NO, NO, NO], (0.0, 0.01), (2400.0, 2.4, 1.2, 0.035, 0.0), 0.25, 0.3, 0.0, 0.0),
        // The stick lies on the skin and strikes the rim: wood on metal, dry, with the shell answering.
        SIDESTICK => r(480.0, [(1.0, 0.6, 0.03), (2.37, 0.7, 0.022), (3.9, 0.4, 0.015), (5.3, 0.25, 0.01), NO, NO], (0.0, 0.01), (3000.0, 1.5, 0.3, 0.008, 0.0), 0.2, 1.0, 0.3, 0.0),
        TOM_ACOUSTIC => r(130.0, [(1.0, 1.0, 0.22), (1.59, 0.45, 0.13), (2.14, 0.25, 0.09), (2.3, 0.12, 0.07), NO, NO], (0.35, 0.05), (2500.0, 0.7, 0.25, 0.03, 0.0), 0.2, 0.5, 0.4, 0.0),
        BONGO => r(400.0, [(1.0, 1.0, 0.09), (1.6, 0.4, 0.05), (2.5, 0.2, 0.03), NO, NO, NO], (0.15, 0.01), (3500.0, 1.0, 0.2, 0.012, 0.0), 0.2, 0.6, 0.3, 0.0),
        // A goblet: the tone knob goes from the bass of the open palm to the slap of the fingers at the edge.
        DJEMBE => r(150.0, [(1.0, 1.0, 0.18), (1.5, 0.5, 0.1), (2.4, 0.4, 0.06), (3.6, 0.3, 0.04), (5.1, 0.2, 0.025), NO], (0.2, 0.02), (4500.0, 0.9, 0.35, 0.02, 0.0), 0.3, 0.7, 0.4, 0.0),
        // A metal shell with no bottom skin: the shell rings longer than the skin does.
        TIMBALE => r(300.0, [(1.0, 0.9, 0.25), (1.5, 0.6, 0.2), (2.0, 0.5, 0.3), (2.9, 0.45, 0.35), (4.1, 0.3, 0.25), (5.4, 0.2, 0.2)], (0.1, 0.01), (5000.0, 0.8, 0.3, 0.02, 0.0), 0.3, 0.8, 0.4, 0.0),
        CLAVE => r(2500.0, [(1.0, 1.0, 0.045), (2.7, 0.1, 0.012), NO, NO, NO, NO], (0.0, 0.01), (5000.0, 1.0, 0.05, 0.004, 0.0), 0.0, 0.3, 0.0, 0.0),
        WOODBLOCK => r(900.0, [(1.0, 1.0, 0.03), (1.47, 0.6, 0.022), (2.6, 0.2, 0.012), NO, NO, NO], (0.0, 0.01), (2000.0, 1.2, 0.15, 0.006, 0.0), 0.0, 0.5, 0.0, 0.0),
        // A bent steel rod: high tones that fit no scale, and a low hum under them.
        TRIANGLE => r(4400.0, [(1.0, 0.6, 0.5), (1.52, 0.5, 0.4), (2.35, 0.35, 0.3), (3.27, 0.25, 0.2), (0.37, 0.15, 0.22), (4.6, 0.15, 0.14)], (0.0, 0.01), (9000.0, 1.0, 0.04, 0.004, 0.0), 0.0, 0.3, 0.0, 0.0),
        AGOGO => r(900.0, [(1.0, 1.0, 0.22), (1.48, 0.7, 0.2), (2.98, 0.25, 0.1), (4.2, 0.15, 0.07), NO, NO], (0.0, 0.01), (4000.0, 1.0, 0.08, 0.005, 0.0), 0.0, 0.5, 0.5, 0.0),
        // A box you sit on: the bass of the front plate and the wires behind it.
        CAJON => r(95.0, [(1.0, 1.0, 0.14), (1.8, 0.3, 0.06), (3.1, 0.15, 0.03), NO, NO, NO], (0.5, 0.02), (3800.0, 0.6, 0.5, 0.06, 0.0), 0.5, 0.6, 0.4, 0.0),
        // Steel beads turned against a ridged cylinder: a scrape made of many small ticks.
        CABASA => r(1000.0, [NO; 6], (0.0, 0.01), (7500.0, 1.2, 1.0, 0.045, 0.012), 0.7, 0.0, 0.0, 90.0),
        MARACA => r(1000.0, [NO; 6], (0.0, 0.01), (6200.0, 0.9, 1.0, 0.03, 0.004), 0.8, 0.1, 0.0, 0.0),
        // A ball on a bent wire sets the teeth in a box chattering, slower and slower.
        VIBRASLAP => r(1100.0, [(1.0, 0.25, 0.5), (1.9, 0.15, 0.4), NO, NO, NO, NO], (0.0, 0.01), (3200.0, 2.5, 1.0, 0.55, 0.0), 0.3, 0.4, 0.0, 24.0),
        ZAP => r(220.0, [(1.0, 1.0, 0.12), (2.0, 0.2, 0.06), NO, NO, NO, NO], (14.0, 0.035), (5000.0, 1.0, 0.0, 0.01, 0.0), 0.0, 0.2, 1.0, 0.0),
        // Nothing but noise through a high band: the hat of the first drum machines that had no metal in them.
        HAT_NOISE => r(1000.0, [NO; 6], (0.0, 0.01), (9000.0, 0.7, 1.0, 0.03, 0.0), 0.9, 0.3, 0.0, 0.0),
        // Six high tones that fit no scale, as two sines beating on each other give them: glassy, with little hiss.
        HAT_FM => r(3200.0, [(1.0, 0.5, 0.035), (1.34, 0.5, 0.03), (1.83, 0.45, 0.03), (2.41, 0.4, 0.025), (3.17, 0.35, 0.02), (4.21, 0.3, 0.02)], (0.0, 0.01), (10_000.0, 0.8, 0.25, 0.02, 0.0), 0.6, 0.4, 0.0, 0.0),
        // A slit in a hollow trunk: a drum that is a bass note. It is played by its keys.
        LOGDRUM => r(98.0, [(1.0, 1.0, 0.5), (2.0, 0.45, 0.25), (3.0, 0.2, 0.12), (4.2, 0.1, 0.06), NO, NO], (0.3, 0.012), (1800.0, 1.0, 0.1, 0.008, 0.0), 0.0, 0.5, 1.5, 0.0),
        TAIKO => r(70.0, [(1.0, 1.0, 0.35), (1.59, 0.6, 0.25), (2.14, 0.4, 0.18), (2.65, 0.25, 0.13), (3.5, 0.15, 0.09), NO], (0.3, 0.06), (1800.0, 0.6, 0.4, 0.05, 0.0), 0.2, 0.8, 0.6, 0.0),
        // A kettle under the skin pulls its modes near 1 : 1.5 : 2 : 2.5, so this drum has a note.
        _ => r(98.0, [(1.0, 1.0, 0.7), (1.5, 0.7, 0.55), (1.99, 0.45, 0.42), (2.44, 0.3, 0.3), (2.89, 0.2, 0.24), NO], (0.06, 0.08), (900.0, 0.6, 0.25, 0.04, 0.0), 0.1, 0.3, 0.2, 0.0),
    }
}

/// The modes ring at their share; the stroke's band is set. env: 0 what is left of the sweep, 1 the noise, 2 the
/// click, 3 the rattle's phase.
pub fn start(h: &mut Hit) {
    let (sr, r) = (h.rate, recipe(h.model));
    for (k, (_, share, _)) in r.modes.iter().enumerate() {
        // The tone knob gives the upper modes more or less of the sound: 0.5 is the body as it was measured.
        h.lp[k] = share * (1.0 + (2.0 * h.tone - 1.0) * 0.9 * k as f32 / 5.0).max(0.0);
    }
    let centre = (r.noise.0 * (0.6 + 0.8 * h.tone) * h.ratio.sqrt()).min(sr * 0.4);
    for side in 0..2 {
        h.f[side].set(centre, r.noise.1, sr);
        h.f[2 + side].set((centre * 2.0).min(sr * 0.45), 0.8, sr);
    }
    h.env = [1.0, if r.noise.4 > 0.0 { 0.0 } else { 1.0 }, 1.0, 0.0, 0.0, 0.0];
}

pub fn run(h: &mut Hit, left: &mut [f32], right: &mut [f32]) {
    let (sr, tabs, r) = (h.rate, tables(), recipe(h.model));
    let base = r.hz * h.ratio / sr;
    let depth = r.sweep.0 * 2.0 * h.bend * (0.4 + 1.2 * h.punch);
    let drop = fall(r.sweep.1, sr);
    let mut steps = [0f32; 6];
    let mut falls = [1f32; 6];
    for (k, (ratio, _, seconds)) in r.modes.iter().enumerate() {
        steps[k] = base * ratio;
        falls[k] = if *seconds > 0.0 { fall(seconds * h.len, sr) } else { 0.0 };
    }
    let noise_len = r.noise.3 * h.len.powf(0.7);
    let (hiss, swell) = (fall(noise_len, sr), r.noise.4 * (1.5 - h.punch));
    let amount = r.noise.2 * 2.0 * h.noise;
    let click = r.click * 0.7 * h.punch;
    let snap = fall(0.0015, sr);
    let push = 1.0 + 5.0 * h.drive * r.press;
    let even = 1.0 / tanh(push).max(0.5);
    let wide = 0.5 * h.width;
    let spread = 0.3 + 0.7 * h.width;
    let rattle = r.rattle / sr;
    for i in 0..left.len() {
        let bend = 1.0 + depth * h.env[0];
        let (mut l, mut rt, mut ring) = (0f32, 0f32, 0f32);
        for k in 0..6 {
            if h.lp[k] < 1e-6 || steps[k] * bend > 0.45 {
                continue;
            }
            h.ph[k] = frac(h.ph[k] + steps[k] * bend);
            let s = tabs.sin(h.ph[k]) * h.lp[k];
            ring = ring.max(h.lp[k]);
            h.lp[k] *= falls[k];
            // The lowest tone stays in the middle; the others lean to one side and the other in turn.
            let lean = if k % 2 == 0 { wide } else { -wide } * (k as f32 / 6.0);
            l += s * (1.0 - lean);
            rt += s * (1.0 + lean);
        }
        if r.press > 0.0 {
            l = tanh(l * push) * even;
            rt = tanh(rt * push) * even;
        }
        // The stroke: noise through its band, a part of it an octave higher, and the first instant unfiltered.
        let (a, b) = (h.rng.bi(), h.rng.bi());
        let (nl, nr) = (a + spread * b, a - spread * b);
        if swell > 0.0 && h.env[1] < 1.0 && h.env[3] == 0.0 {
            h.env[1] += 1.0 / (swell * sr);
            if h.env[1] >= 1.0 {
                h.env[3] = 1.0;
            }
        } else {
            h.env[1] *= hiss;
        }
        let mut gate = h.env[1] * amount;
        if rattle > 0.0 {
            // The teeth close and open: the noise comes in bursts, a little slower as it dies.
            h.env[4] = frac(h.env[4] + rattle * (0.6 + 0.4 * h.env[1]));
            let open = 0.5 + 0.5 * tabs.sin(h.env[4]);
            gate *= open * open;
        }
        h.f[0].run(nl);
        h.f[1].run(nr);
        h.f[2].run(nl);
        h.f[3].run(nr);
        let tick = h.env[2] * click;
        l += (h.f[0].band_unit() + r.air * h.f[2].high) * gate + a * tick;
        rt += (h.f[1].band_unit() + r.air * h.f[3].high) * gate + a * tick;
        h.env[0] *= drop;
        h.env[2] *= snap;
        // While the noise still swells nothing has died away yet.
        let level = if h.env[3] == 0.0 && swell > 0.0 { 1.0 } else { ring.max(h.env[1] * amount.min(1.0)).max(h.env[2] * click.min(1.0)) };
        put(h, i, left, right, l * 0.6, rt * 0.6, level);
    }
}
