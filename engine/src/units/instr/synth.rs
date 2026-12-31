//! `synth`: two oscillators of up to seven voices each, a sub, noise, a filter with its envelope, two LFOs.
//!
//! Why it sounds the way it does:
//! - Every wave is read from tables that hold only overtones below half the sample rate (`dsp::osc`): no false tones.
//! - The seven voices of an oscillator start at random places of their wave and are spread unevenly in pitch and
//!   alternately left and right, the middle one a little louder. So the sum is wide, never the same twice, and keeps
//!   a firm centre instead of the hollow sound of evenly spaced copies.
//! - The filter keeps the shape of the analogue circuit (`dsp::svf`), so the envelope can sweep it as fast as it likes.
use super::synth_voice::{shape, Flt, Voice, CTRL, UNI};
use crate::dsp::osc::{tables, Tables};
use crate::dsp::svf::{g_for, q_for};
use crate::dsp::{balance, db_gain, midi_hz, semis, Ctx, Rng};
use crate::units::specs::synth::*;
use crate::units::{Instrument, NoteOn};

const VOICES: usize = 20;
/// Notes at once. The four voices beyond this are there so that a stolen voice can fade while the new one starts.
const POLY: usize = 16;

pub struct Synth {
    rate: f32,
    p: [f32; BEND_TIME + 1],
    voices: Box<[Voice; VOICES]>,
    /// The keys held in the mono modes, the newest last.
    stack: [u8; 16],
    held: usize,
    rng: Rng,
    age: u32,
    lfo2: f32,
    lfo2_hold: f32,
    sounding: u32,
    /// Pitch ratio and gains of each of the seven voices, for both oscillators. Worked out when a knob moves.
    ratio: [[f32; UNI]; 2],
    gains: [[(f32, f32); UNI]; 2],
    dirty: bool,
}

impl Synth {
    pub fn new(rate: f32) -> Synth {
        let mut s = Synth {
            rate,
            p: [0.0; BEND_TIME + 1],
            voices: Box::new([Voice::default(); VOICES]),
            stack: [0; 16],
            held: 0,
            rng: Rng::new(0x51_7e_5a),
            age: 0,
            lfo2: 0.0,
            lfo2_hold: 0.0,
            sounding: 0,
            ratio: [[1.0; UNI]; 2],
            gains: [[(0.0, 0.0); UNI]; 2],
            dirty: true,
        };
        for (i, param) in params().iter().enumerate() {
            s.p[i] = param.default;
        }
        s
    }

    fn count(&self, osc: usize) -> usize {
        (self.p[if osc == 0 { VOICES1 } else { VOICES2 }] as usize).clamp(1, UNI)
    }

    /// The spread of the seven voices in pitch and across the stereo field.
    fn refresh(&mut self) {
        self.dirty = false;
        for osc in 0..2 {
            let (detune, spread) = if osc == 0 { (self.p[DETUNE1], self.p[SPREAD1]) } else { (self.p[DETUNE2], self.p[SPREAD2]) };
            let n = self.count(osc);
            let cents = 60.0 * detune.powf(1.5);
            let mut power = 0.0;
            for u in 0..n {
                let x = if n == 1 { 0.0 } else { 2.0 * u as f32 / (n - 1) as f32 - 1.0 };
                // Uneven steps: evenly spaced voices beat in a pattern the ear picks up.
                let uneven = x * x.abs().powf(0.35) * (1.0 + 0.07 * (u as f32 * 2.3).sin());
                self.ratio[osc][u] = 2f32.powf(uneven * cents / 1200.0);
                let side = if u % 2 == 1 { -x } else { x };
                let angle = (side * spread + 1.0) * std::f32::consts::FRAC_PI_4;
                let level = if x == 0.0 { 1.0 } else { 0.8 };
                self.gains[osc][u] = (angle.cos() * level, angle.sin() * level);
                power += level * level;
            }
            let norm = std::f32::consts::SQRT_2 / power.sqrt();
            for g in &mut self.gains[osc][..n] {
                *g = (g.0 * norm, g.1 * norm);
            }
        }
        let (a, d, s, r) = (self.p[ATTACK], self.p[DECAY], self.p[SUSTAIN], self.p[RELEASE]);
        let (fa, fd, fs, fr) = (self.p[F_ATTACK], self.p[F_DECAY], self.p[F_SUSTAIN], self.p[F_RELEASE]);
        for v in self.voices.iter_mut().filter(|v| !v.dying) {
            v.amp.set(a, d, s, r, self.rate);
            v.fenv.set(fa, fd, fs, fr, self.rate);
        }
    }

    fn glide_step(&self, from: f32, to: f32) -> f32 {
        (to - from).abs() / (self.p[GLIDE].max(0.001) * self.rate)
    }

    /// A voice for a new note: a free one, else the one that was let go longest ago, else the oldest. A voice that
    /// still sounds is not cut: it fades in 4 ms on its own while the new note starts in another one.
    fn free_voice(&mut self) -> usize {
        if let Some(i) = self.voices.iter().position(|v| v.amp.done()) {
            return i;
        }
        let live = self.voices.iter().filter(|v| !v.dying).count();
        if live >= POLY {
            let oldest = (0..VOICES).filter(|&i| !self.voices[i].dying).min_by_key(|&i| (!self.voices[i].amp.released(), self.voices[i].age));
            if let Some(i) = oldest {
                self.voices[i].kill(self.rate);
            }
        }
        match self.voices.iter().position(|v| v.amp.done()) {
            Some(i) => i,
            // Every voice is busy fading: the quietest one is taken over.
            None => (0..VOICES).min_by(|&a, &b| self.voices[a].amp.level.total_cmp(&self.voices[b].amp.level)).unwrap_or(0),
        }
    }

    fn start(&mut self, i: usize, n: &NoteOn) {
        self.age += 1;
        let mut v = Voice { key: n.key, note: n.key as f32, target: n.key as f32, vel: n.vel, age: self.age, ..Voice::default() };
        for osc in 0..2 {
            let many = self.count(osc) > 1;
            for u in 0..UNI {
                // One voice alone starts where its wave crosses zero; several start anywhere.
                v.phase[osc][u] = if many { self.rng.uni() } else { 0.5 };
            }
        }
        v.noise = Rng::new(self.rng.next_u32());
        v.bend = self.p[BEND];
        (v.pan_l, v.pan_r) = balance(n.pan);
        v.amp.set(self.p[ATTACK], self.p[DECAY], self.p[SUSTAIN], self.p[RELEASE], self.rate);
        v.fenv.set(self.p[F_ATTACK], self.p[F_DECAY], self.p[F_SUSTAIN], self.p[F_RELEASE], self.rate);
        v.amp.restart();
        v.fenv.restart();
        v.g = -1.0;
        self.voices[i] = v;
    }

    /// The voice that plays alone in the mono modes, or the newest one for a note that glides in.
    fn newest(&self) -> Option<usize> {
        (0..VOICES).filter(|&i| !self.voices[i].amp.done() && !self.voices[i].dying).max_by_key(|&i| self.voices[i].age)
    }

    fn slide(&mut self, i: usize, key: u8, retrigger: bool) {
        let step = self.glide_step(self.voices[i].note, key as f32);
        let v = &mut self.voices[i];
        v.key = key;
        v.target = key as f32;
        v.step = step;
        if retrigger || v.amp.released() {
            v.amp.gate_on();
            v.fenv.gate_on();
        }
    }
}

impl Instrument for Synth {
    fn set(&mut self, param: usize, value: f32) {
        if let Some(p) = self.p.get_mut(param) {
            *p = value;
            self.dirty = true;
        }
    }

    fn note_on(&mut self, n: &NoteOn) {
        if self.dirty {
            self.refresh();
        }
        let mode = self.p[MODE] as usize;
        if mode != 0 {
            if self.held < self.stack.len() {
                self.stack[self.held] = n.key;
                self.held += 1;
            }
            if let Some(i) = self.newest() {
                let legato = (mode == 2 && !self.voices[i].amp.released()) || n.glide;
                if legato {
                    self.slide(i, n.key, false);
                } else {
                    // The same voice goes on: its waves keep running, its envelopes start again from where they are.
                    let v = &mut self.voices[i];
                    (v.key, v.note, v.target, v.vel) = (n.key, n.key as f32, n.key as f32, n.vel);
                    v.bend = self.p[BEND];
                    v.amp.gate_on();
                    v.fenv.gate_on();
                }
                return;
            }
        } else if n.glide {
            if let Some(i) = self.newest() {
                self.slide(i, n.key, false);
                return;
            }
        }
        let i = self.free_voice();
        self.start(i, n);
    }

    fn note_off(&mut self, key: u8) {
        // Taken off the pile in every mode: the mode may have changed while the key was down.
        if let Some(at) = self.stack[..self.held].iter().rposition(|k| *k == key) {
            self.stack.copy_within(at + 1..self.held, at);
            self.held -= 1;
        }
        if self.p[MODE] as usize != 0 {
            let newest = self.newest();
            // The rest of a chord that was held when the instrument became one of single notes.
            for (_, v) in self.voices.iter_mut().enumerate().filter(|(i, v)| Some(*i) != newest && v.key == key && !v.amp.released()) {
                v.amp.gate_off();
                v.fenv.gate_off();
            }
            if let Some(i) = newest.filter(|&i| self.voices[i].key == key) {
                match self.held {
                    0 => {
                        self.voices[i].amp.gate_off();
                        self.voices[i].fenv.gate_off();
                    }
                    // A key that is still held takes over again.
                    held => self.slide(i, self.stack[held - 1], false),
                }
            }
            return;
        }
        for v in self.voices.iter_mut().filter(|v| v.key == key && !v.amp.released()) {
            v.amp.gate_off();
            v.fenv.gate_off();
        }
    }

    fn all_off(&mut self, choke: bool) {
        self.held = 0;
        for v in self.voices.iter_mut().filter(|v| !v.amp.done()) {
            if choke {
                v.kill(self.rate);
            } else {
                v.amp.gate_off();
                v.fenv.gate_off();
            }
        }
    }

    fn render(&mut self, _: &Ctx, left: &mut [f32], right: &mut [f32]) {
        let rate = self.rate;
        let lfo2_step = self.p[LFO2_RATE] / rate;
        if self.voices.iter().all(|v| v.amp.done()) {
            self.sounding = 0;
            self.lfo2 = crate::dsp::frac(self.lfo2 + lfo2_step * left.len() as f32);
            return;
        }
        if self.dirty {
            self.refresh();
        }
        let tabs: &Tables = tables();
        let p = &self.p;
        let counts = [self.count(0), self.count(1)];
        let waves = [p[WAVE1] as usize, p[WAVE2] as usize];
        let tune = [semis(p[PITCH1] + p[FINE1] / 100.0), semis(p[PITCH2] + p[FINE2] / 100.0)];
        let level = [p[MIX1], p[MIX2]];
        let width = [p[PULSE1], p[PULSE2]];
        let sub_ratio = [1.0, 0.5, 0.25][(p[SUB_OCT] as usize).min(2)];
        let q = q_for(p[RESO]);
        let kind = p[FILTER_TYPE] as usize;
        let drive = p[FILTER_DRIVE];
        let (pre, post) = (1.0 + 6.0 * drive, 1.0 / (1.0 + 2.5 * drive));
        let out = 0.25 * db_gain(p[LEVEL]);
        let lfo1_step = p[LFO1_RATE] / rate;
        let bend_fall = (-1.0 / (p[BEND_TIME] / 3.0 * rate)).exp();
        let n = left.len();
        let mut done = 0;
        while done < n {
            let m = (n - done).min(CTRL);
            let lfo2 = shape(p[LFO2_WAVE] as usize, self.lfo2, &mut self.lfo2_hold, lfo2_step * m as f32, &mut self.rng);
            self.lfo2 = crate::dsp::frac(self.lfo2 + lfo2_step * m as f32);
            let (lfo_l, lfo_r) = balance(lfo2 * p[LFO2_PAN]);
            for v in self.voices.iter_mut().filter(|v| !v.amp.done()) {
                // Once for these few frames: pitch, wave tables, the filter's aim.
                v.note += (v.target - v.note).clamp(-v.step * m as f32, v.step * m as f32);
                v.bend *= bend_fall.powi(m as i32);
                let lfo1 = shape(p[LFO1_WAVE] as usize, v.lfo, &mut v.lfo_hold, lfo1_step * m as f32, &mut v.noise);
                v.lfo = crate::dsp::frac(v.lfo + lfo1_step * m as f32);
                v.time += m as f32 / rate;
                let lfo1 = lfo1 * if p[LFO1_DELAY] > 0.0 { (v.time / p[LFO1_DELAY]).min(1.0) } else { 1.0 };
                let pitch = v.note + v.bend + lfo1 * p[LFO1_PITCH] / 100.0;
                let hz = midi_hz(pitch);
                let mut steps = [[0f32; UNI]; 2];
                let mut table = [0usize; 2];
                for o in 0..2 {
                    let base = hz * tune[o] / rate;
                    for u in 0..counts[o] {
                        steps[o][u] = (base * self.ratio[o][u]).min(0.49);
                    }
                    table[o] = Tables::level(base * self.ratio[o][counts[o] - 1].max(self.ratio[o][0]));
                }
                let sub_step = (hz * sub_ratio / rate).min(0.49);
                let pulse = [(width[0] + lfo2 * p[LFO2_PULSE]).clamp(0.03, 0.97), (width[1] + lfo2 * p[LFO2_PULSE]).clamp(0.03, 0.97)];
                let vel_env = 1.0 - p[F_VELOCITY] * (1.0 - v.vel);
                let octaves = p[KEY_TRACK] * (v.note - 60.0) / 12.0 + p[FILTER_ENV] * v.fenv.level * vel_env + p[LFO1_CUTOFF] * lfo1 + p[LFO2_CUTOFF] * lfo2;
                let aim = g_for(p[CUTOFF] * 2f32.powf(octaves.clamp(-12.0, 12.0)), rate);
                if v.g < 0.0 {
                    v.g = aim;
                }
                let dg = (aim - v.g) / m as f32;
                let gain = out * (1.0 - p[VELOCITY] * (1.0 - v.vel)) * (1.0 - p[LFO1_AMP] * (0.5 - 0.5 * lfo1));
                let (gl, gr) = (gain * v.pan_l * lfo_l, gain * v.pan_r * lfo_r);

                for i in done..done + m {
                    let (mut l, mut r) = (0f32, 0f32);
                    for o in 0..2 {
                        if level[o] <= 0.0 {
                            continue;
                        }
                        let (mut ol, mut or) = (0f32, 0f32);
                        for u in 0..counts[o] {
                            let ph = &mut v.phase[o][u];
                            let s = super::synth_voice::wave(tabs, waves[o], table[o], *ph, pulse[o]);
                            *ph += steps[o][u];
                            *ph = crate::dsp::frac(*ph);
                            ol += s * self.gains[o][u].0;
                            or += s * self.gains[o][u].1;
                        }
                        l += ol * level[o];
                        r += or * level[o];
                    }
                    let mut mid = 0.0;
                    if p[SUB] > 0.0 {
                        mid += tabs.sin(v.sub) * p[SUB] * 1.4;
                        v.sub += sub_step;
                        v.sub = crate::dsp::frac(v.sub);
                    }
                    if p[NOISE] > 0.0 {
                        mid += v.noise.bi() * p[NOISE] * 0.7;
                    }
                    l += mid;
                    r += mid;
                    v.g += dg;
                    let amp = v.amp.next();
                    v.fenv.next();
                    if kind < 4 {
                        if drive > 0.0 {
                            l = crate::dsp::tanh(l * pre) * post;
                            r = crate::dsp::tanh(r * pre) * post;
                        }
                        let f = Flt::new(v.g, q);
                        l = v.fl[0].run(&f, l, kind);
                        r = v.fr[0].run(&f, r, kind);
                        if kind == 1 {
                            let second = Flt::new(v.g, std::f32::consts::FRAC_1_SQRT_2);
                            l = v.fl[1].run(&second, l, 0);
                            r = v.fr[1].run(&second, r, 0);
                        }
                    }
                    left[i] += l * amp * gl;
                    right[i] += r * amp * gr;
                }
                if v.amp.faded() {
                    v.amp = Default::default();
                }
            }
            done += m;
        }
        self.sounding = self.voices.iter().filter(|v| !v.amp.done()).count() as u32;
    }

    fn voices(&self) -> u32 {
        self.sounding
    }

    fn reset(&mut self) {
        for v in self.voices.iter_mut() {
            *v = Voice::default();
        }
        self.held = 0;
        self.sounding = 0;
    }
}
