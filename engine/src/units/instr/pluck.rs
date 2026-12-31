//! `pluck`: strings and bars by physical modelling. Nothing is drawn as a wave here; the sound is what a simple
//! model of the thing itself does when it is struck.
//!
//! - A string is a line of memory exactly one period long. A burst of noise is put in; on each round it loses a
//!   little, the high tones first. That is all a plucked string does, and it sounds like one.
//! - A bar is a handful of pure tones at the distances the bar's shape dictates (they fit no chord), each fading
//!   at its own pace.
use super::{take, Slot};
use crate::dsp::delay::Delay;
use crate::dsp::svf::Svf;
use crate::dsp::{balance, db_gain, fall, midi_hz, pole, Ctx, Rng, TAU};
use crate::units::specs::keys::pluck::*;
use crate::units::{Instrument, NoteOn};

/// For wood, metal, glass and bell: where the overtones lie, how loud they are and how long they ring.
const BARS: [([f32; 8], [f32; 8], [f32; 8]); 4] = [
    ([1.0, 3.93, 9.24, 16.27, 24.2, 33.4, 0.0, 0.0], [1.0, 0.35, 0.12, 0.05, 0.02, 0.01, 0.0, 0.0], [1.0, 0.25, 0.1, 0.06, 0.04, 0.03, 0.0, 0.0]),
    ([1.0, 2.756, 5.404, 8.933, 13.34, 18.64, 0.0, 0.0], [1.0, 0.5, 0.3, 0.18, 0.1, 0.06, 0.0, 0.0], [1.0, 0.6, 0.4, 0.28, 0.2, 0.15, 0.0, 0.0]),
    ([1.0, 1.0035, 2.32, 2.328, 4.25, 4.262, 6.63, 6.65], [1.0, 0.9, 0.4, 0.35, 0.2, 0.18, 0.1, 0.08], [1.0, 0.95, 0.55, 0.5, 0.3, 0.28, 0.18, 0.16]),
    ([0.5, 1.0, 1.183, 1.506, 2.0, 2.514, 2.662, 3.011], [0.6, 1.0, 0.7, 0.5, 0.8, 0.4, 0.35, 0.3], [1.6, 1.0, 0.8, 0.6, 0.5, 0.35, 0.3, 0.25]),
];

/// One string: its line and the small filters in its loop.
struct Str {
    line: Delay,
    whole: usize,
    tune: f32,
    tx: f32,
    ty: f32,
    lp: f32,
    stiff: [(f32, f32); 2],
}

struct Voice {
    key: u8,
    age: u32,
    dying: bool,
    on: bool,
    held: bool,
    model: usize,
    gate: f32,
    gate_step: f32,
    level: f32,
    // Strings.
    strs: [Str; 2],
    pick: Delay,
    pick_at: usize,
    burst: u32,
    soft: f32,
    twin: bool,
    // Bars: each tone is a point that turns in a circle and falls towards its centre.
    tone: [[f32; 6]; 8],
    thump: f32,
    trem: f32,
    body: [Svf; 3],
    rng: Rng,
    gl: f32,
    gr: f32,
}

impl Slot for Voice {
    fn done(&self) -> bool {
        !self.on
    }
    fn released(&self) -> bool {
        !self.held
    }
    fn age(&self) -> u32 {
        self.age
    }
    fn dying(&self) -> bool {
        self.dying
    }
    fn kill(&mut self, rate: f32) {
        self.dying = true;
        self.gate_step = 1.0 / (0.004 * rate);
    }
}

const VOICES: usize = 14;

pub struct Pluck {
    rate: f32,
    p: [f32; LEVEL + 1],
    voices: Vec<Voice>,
    age: u32,
    /// How many notes were struck since sound was last worked out: the notes of one chord.
    together: u32,
    seed: Rng,
    sounding: u32,
}

impl Pluck {
    pub fn new(rate: f32) -> Pluck {
        // Room for the lowest note a string may be asked for: 20 Hz.
        let room = (rate / 20.0) as usize + 8;
        let string = || Str { line: Delay::new(room), whole: 8, tune: 0.0, tx: 0.0, ty: 0.0, lp: 0.0, stiff: [(0.0, 0.0); 2] };
        let voices = (0..VOICES)
            .map(|_| Voice {
                key: 0, age: 0, dying: false, on: false, held: false, model: 0, gate: 1.0, gate_step: 0.0, level: 0.0, strs: [string(), string()], pick: Delay::new(room), pick_at: 1, burst: 0, soft: 0.0, twin: false,
                tone: [[0.0; 6]; 8], thump: 0.0, trem: 0.0, body: [Svf::new(); 3], rng: Rng::new(3), gl: 1.0, gr: 1.0,
            })
            .collect();
        let mut s = Pluck { rate, p: [0.0; LEVEL + 1], voices, age: 0, together: 0, seed: Rng::new(0x91_0c_c7), sounding: 0 };
        for (i, param) in params().iter().enumerate() {
            s.p[i] = param.default;
        }
        s
    }
}

impl Instrument for Pluck {
    fn set(&mut self, param: usize, value: f32) {
        if let Some(p) = self.p.get_mut(param) {
            *p = value;
        }
    }

    fn note_on(&mut self, n: &NoteOn) {
        let (rate, p) = (self.rate, self.p);
        let i = take(&mut self.voices[..], 12, rate);
        self.age += 1;
        let v = &mut self.voices[i];
        let hz = midi_hz(n.key as f32).clamp(20.0, rate * 0.3);
        let (l, r) = balance(n.pan);
        let amp = 0.7 * (1.0 - p[VELOCITY] * (1.0 - n.vel)) * db_gain(p[LEVEL]);
        (v.key, v.age, v.dying, v.on, v.held, v.model) = (n.key, self.age, false, true, true, p[MODEL] as usize);
        (v.gate, v.gate_step, v.level, v.gl, v.gr, v.trem) = (1.0, 0.0, 1.0, l * amp, r * amp, 0.0);
        v.rng = Rng::new(self.seed.next_u32());
        let bright = p[BRIGHT] * (0.45 + 0.55 * n.vel);
        for (k, hz) in [110.0, 205.0, 390.0].into_iter().enumerate() {
            v.body[k].reset();
            v.body[k].set(hz, 5.0, rate);
        }
        if v.model == 0 {
            v.twin = p[DETUNE] > 0.0;
            // The loop's filter lets less through the more the string is damped; its own lag is part of the period.
            let through = 1.0 - 0.82 * p[DAMP].powf(1.3);
            let lag = (1.0 - through) / through;
            let period = rate / hz;
            // A stiff string lets high tones run ahead, which makes its overtones sharp, as on a piano.
            let mut a = -0.7 * p[STIFF];
            let mut ahead = 2.0 * (1.0 - a) / (1.0 + a);
            if a == 0.0 || period - lag - ahead < 4.0 {
                (a, ahead) = (0.0, 0.0);
            }
            for (k, s) in v.strs.iter_mut().enumerate() {
                let cents = if k == 0 { 0.0 } else { 9.0 * p[DETUNE] };
                let want = (period / 2f32.powf(cents / 1200.0) - lag - ahead).max(2.2);
                s.whole = (want - 0.1).floor() as usize;
                let part = want - s.whole as f32;
                s.tune = (1.0 - part) / (1.0 + part);
                (s.tx, s.ty, s.lp) = (0.0, 0.0, 0.0);
                s.stiff = [(a, 0.0); 2];
                s.line.clear();
            }
            v.pick.clear();
            v.pick_at = ((period * p[POS]) as usize).max(1);
            v.burst = period as u32 + 1;
            v.soft = 0.0;
            // Kept for the run: what the loop's filter lets through, and the brightness of the pluck.
            // The rounding of the push follows the note: a few overtones for a dull pluck, many for a bright one.
            v.tone[0] = [through, pole((hz * (2.5 + 45.0 * bright * bright)).min(rate * 0.4), rate), hz, 0.0, 0.0, 0.0];
            // In a chord every second string is pulled the other way. Pulled all one way, their pushes would arrive
            // as one: three notes peaked 9 dB over one, far more than they sound. A line of single notes is pulled
            // one way throughout, so that a note meets the ring of the one before it always alike.
            v.tone[1] = [0.0, 0.0, 0.0, 0.0, 0.0, if self.together % 2 == 0 { 1.0 } else { -1.0 }];
            self.together += 1;
        } else {
            let (ratios, louds, rings) = &BARS[(v.model - 1).min(3)];
            let stretch = 1.0 + 0.12 * p[STIFF];
            for k in 0..8 {
                let f = hz * ratios[k].powf(stretch);
                if ratios[k] == 0.0 || f > rate * 0.45 {
                    v.tone[k] = [0.0; 6];
                    continue;
                }
                // Struck in the middle a bar sounds hollow, near the end bright: each overtone has its own places
                // where striking wakes it and where it does not.
                let wake = (std::f32::consts::PI * p[POS] * (k as f32 + 1.0)).sin().abs() * 0.7 + 0.3;
                let level = louds[k] * wake * (0.25 + bright * 1.5).min(1.0).powf(k as f32 * 0.5);
                let ring = p[DECAY] * rings[k] * (1.0 - 0.7 * p[DAMP] * k as f32 / 7.0);
                let turn = TAU * f / rate;
                // It starts at the top of its circle, so that the sound itself starts at zero.
                v.tone[k] = [0.0, level, level, turn.cos(), turn.sin(), fall(ring / 3.0, rate)];
            }
            v.thump = 1.0;
        }
    }

    fn note_off(&mut self, key: u8) {
        for v in self.voices.iter_mut().filter(|v| v.on && v.key == key) {
            v.held = false;
        }
    }

    fn all_off(&mut self, choke: bool) {
        let rate = self.rate;
        for v in self.voices.iter_mut().filter(|v| v.on) {
            v.held = false;
            if choke {
                v.kill(rate);
            }
        }
    }

    fn render(&mut self, _: &Ctx, left: &mut [f32], right: &mut [f32]) {
        self.together = 0;
        let (rate, p) = (self.rate, &self.p);
        let wide = p[WIDTH];
        let body = p[BODY];
        let thump_fall = fall(0.003, rate);
        let trem_step = 5.2 / rate;
        for v in self.voices.iter_mut().filter(|v| v.on) {
            let hz = midi_hz(v.key as f32);
            // What is lost on each round: the string's own ring, or the faster one after the key is let go.
            let seconds = if v.held { p[DECAY] } else { p[RELEASE].min(p[DECAY]) };
            let keep = 0.001f32.powf(1.0 / (hz * seconds));
            let let_go = if v.held { 1.0 } else { fall(p[RELEASE] / 3.0, rate) };
            let quiet = fall(0.05, rate);
            for i in 0..left.len() {
                let (mut l, mut r);
                if v.model == 0 {
                    let [through, soften, ..] = v.tone[0];
                    let mut pluck = [0f32; 2];
                    if v.burst > 0 {
                        v.burst -= 1;
                        // A finger pulls the string aside and lets go: a push that lasts one trip along the string,
                        // rounded twice, with a little grit. Its overtones fall with the square of their number, the
                        // fundamental on top, as on a real string. (Plain noise here made every overtone as loud as
                        // the fundamental: a low note had no bass in it.)
                        v.soft += soften * (0.8 + 0.2 * v.rng.bi() - v.soft);
                        v.tone[1][4] += soften * (v.soft - v.tone[1][4]);
                        let push = v.tone[1][4] * v.tone[1][5];
                        // Plucked at a point, the string lacks the overtones that rest there.
                        let e = push - v.pick.read(v.pick_at);
                        v.pick.push(push);
                        pluck = [e, e * 0.9 + v.rng.bi() * 0.02];
                    }
                    let mut out = [0f32; 2];
                    for (k, s) in v.strs.iter_mut().enumerate().take(if v.twin { 2 } else { 1 }) {
                        let back = s.line.read(s.whole);
                        let mut x = s.tune * (back - s.ty) + s.tx;
                        (s.tx, s.ty) = (back, x);
                        for (a, mem) in &mut s.stiff {
                            if *a != 0.0 {
                                let y = *a * x + *mem;
                                *mem = x - *a * y;
                                x = y;
                            }
                        }
                        s.lp += through * (x - s.lp);
                        s.line.push(s.lp * keep + pluck[k]);
                        // The pluck itself is heard at once, not only after its first trip round the string:
                        // else every note would be late by one period of its pitch.
                        // The push has one direction; what it leaves standing in the loop is no sound and is kept
                        // out of the output (a cut below 20 Hz).
                        let x = s.lp + pluck[k];
                        let y = x - v.tone[1][k * 2] + 0.9975 * v.tone[1][k * 2 + 1];
                        (v.tone[1][k * 2], v.tone[1][k * 2 + 1]) = (x, y);
                        out[k] = y;
                    }
                    if v.twin {
                        let lean = 0.5 * wide;
                        l = out[0] * (0.5 + lean) + out[1] * (0.5 - lean);
                        r = out[0] * (0.5 - lean) + out[1] * (0.5 + lean);
                    } else {
                        (l, r) = (out[0], out[0]);
                    }
                    v.level = (v.level * quiet).max(l.abs()).max(if v.burst > 0 { 1.0 } else { 0.0 });
                } else {
                    (l, r) = (0.0, 0.0);
                    let mut level = 0f32;
                    for (k, t) in v.tone.iter_mut().enumerate() {
                        if t[2] == 0.0 {
                            continue;
                        }
                        // One step round the circle, and a little closer to its centre.
                        let (x, y) = (t[0], t[1]);
                        t[0] = (x * t[3] + y * t[4]) * t[5];
                        t[1] = (y * t[3] - x * t[4]) * t[5];
                        let lean = if k % 2 == 0 { wide } else { -wide } * (k as f32 / 8.0);
                        l += t[0] * (1.0 - lean);
                        r += t[0] * (1.0 + lean);
                        level = level.max(t[0].abs()).max(t[1].abs());
                    }
                    if v.thump > 1e-4 {
                        // The mallet itself is heard as a soft knock.
                        v.soft += 0.2 * (v.rng.bi() - v.soft);
                        l += v.soft * v.thump * 0.5;
                        r += v.soft * v.thump * 0.5;
                        v.thump *= thump_fall;
                    }
                    v.level = level.max(v.thump);
                }
                // The wooden box under the strings or the tubes under the bars.
                if body > 0.0 {
                    let mid = (l + r) * 0.5;
                    let mut hum = 0.0;
                    for b in &mut v.body {
                        b.run(mid);
                        hum += b.band;
                    }
                    l += hum * body * 0.35;
                    r += hum * body * 0.35;
                }
                if p[TREMOLO] > 0.0 {
                    v.trem = crate::dsp::frac(v.trem + trem_step);
                    let t = (v.trem * TAU).sin() * 0.5 * p[TREMOLO];
                    l *= 1.0 - 0.5 * p[TREMOLO] + t;
                    r *= 1.0 - 0.5 * p[TREMOLO] - t;
                }
                left[i] += l * v.gl * v.gate * 0.55;
                right[i] += r * v.gr * v.gate * 0.55;
                v.gate *= let_go;
                v.gate -= v.gate_step;
                if v.gate <= 1e-4 || v.level < 3e-5 {
                    v.on = false;
                    break;
                }
            }
        }
        self.sounding = self.voices.iter().filter(|v| v.on).count() as u32;
    }

    fn voices(&self) -> u32 {
        self.sounding
    }

    fn reset(&mut self) {
        for v in &mut self.voices {
            v.on = false;
        }
        self.sounding = 0;
    }
}
