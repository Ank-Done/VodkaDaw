//! `fm`: four sine waves that bend each other's phase. A sine bent by another one grows overtones, more the
//! harder it is bent; since each of the four has its own envelope, the colour of a note changes while it sounds:
//! the bark of an electric piano, the long ring of a bell.
//!
//! Bending makes overtones without end, so the voices are worked out at twice the sample rate and brought back
//! through a steep filter: what would fold back as a false tone is gone before it can.
use super::{take, Slot};
use crate::dsp::env::Adsr;
use crate::dsp::half::Down2;
use crate::dsp::osc::tables;
use crate::dsp::{balance, db_gain, midi_hz, semis, Ctx};
use crate::units::specs::fm::*;
use crate::units::{Instrument, NoteOn};

/// For each algorithm, for each operator (1 to 4): which operators bend it, as bits (bit 0 is operator 1), and
/// whether it is heard.
const WIRES: [[(u8, bool); 4]; 8] = [
    [(0b0010, true), (0b0100, false), (0b1000, false), (0, false)],
    [(0b0010, true), (0b1100, false), (0, false), (0, false)],
    [(0b0110, true), (0b1000, false), (0, false), (0, false)],
    [(0b1110, true), (0, false), (0, false), (0, false)],
    [(0b0010, true), (0, false), (0b1000, true), (0, false)],
    [(0b1000, true), (0b1000, true), (0b1000, true), (0, false)],
    [(0, true), (0, true), (0b1000, true), (0, false)],
    [(0, true), (0, true), (0, true), (0, true)],
];

#[derive(Clone, Copy, Default)]
struct Voice {
    key: u8,
    note: f32,
    target: f32,
    step: f32,
    vel: f32,
    age: u32,
    dying: bool,
    phase: [f32; 4],
    out: [f32; 4],
    fb: f32,
    env: [Adsr; 4],
    vib: f32,
    down: Down2,
    gl: f32,
    gr: f32,
}

impl Slot for Voice {
    fn done(&self) -> bool {
        self.env.iter().all(|e| e.done())
    }
    fn released(&self) -> bool {
        self.env[0].released()
    }
    fn age(&self) -> u32 {
        self.age
    }
    fn dying(&self) -> bool {
        self.dying
    }
    fn kill(&mut self, rate: f32) {
        self.dying = true;
        for e in &mut self.env {
            e.set(0.001, 0.1, 0.0, 0.004, rate);
            e.gate_off();
        }
    }
}

const VOICES: usize = 16;

pub struct Fm {
    rate: f32,
    p: [f32; VEL4 + 1],
    voices: Box<[Voice; VOICES]>,
    age: u32,
    sounding: u32,
}

impl Fm {
    pub fn new(rate: f32) -> Fm {
        let mut f = Fm { rate, p: [0.0; VEL4 + 1], voices: Box::new([Voice::default(); VOICES]), age: 0, sounding: 0 };
        for (i, param) in params().iter().enumerate() {
            f.p[i] = param.default;
        }
        f
    }
    fn envelopes(&self, v: &mut Voice) {
        for k in 0..4 {
            let at = RATIO1 + k * PER_OP;
            // The envelopes run at twice the rate, like the voice.
            v.env[k].set(self.p[at + 3], self.p[at + 4], self.p[at + 5], self.p[at + 6], self.rate);
        }
    }
}

impl Instrument for Fm {
    fn set(&mut self, param: usize, value: f32) {
        if let Some(p) = self.p.get_mut(param) {
            *p = value;
        }
    }

    fn note_on(&mut self, n: &NoteOn) {
        if n.glide {
            if let Some(i) = (0..VOICES).filter(|&i| !self.voices[i].done() && !self.voices[i].dying).max_by_key(|&i| self.voices[i].age) {
                let v = &mut self.voices[i];
                v.step = (n.key as f32 - v.note).abs() / (self.p[GLIDE].max(0.001) * self.rate * 2.0);
                (v.key, v.target) = (n.key, n.key as f32);
                if v.env[0].released() {
                    v.env.iter_mut().for_each(|e| e.gate_on());
                }
                return;
            }
        }
        let i = take(&mut self.voices[..], 12, self.rate);
        self.age += 1;
        let (l, r) = balance(n.pan);
        let mut v = Voice { key: n.key, note: n.key as f32, target: n.key as f32, vel: n.vel, age: self.age, gl: l, gr: r, ..Voice::default() };
        self.envelopes(&mut v);
        v.env.iter_mut().for_each(|e| e.restart());
        self.voices[i] = v;
    }

    fn note_off(&mut self, key: u8) {
        for v in self.voices.iter_mut().filter(|v| v.key == key && !v.env[0].released()) {
            v.env.iter_mut().for_each(|e| e.gate_off());
        }
    }

    fn all_off(&mut self, choke: bool) {
        let rate = self.rate;
        for v in self.voices.iter_mut().filter(|v| !v.done()) {
            if choke { v.kill(rate) } else { v.env.iter_mut().for_each(|e| e.gate_off()) }
        }
    }

    fn render(&mut self, _: &Ctx, left: &mut [f32], right: &mut [f32]) {
        if self.voices.iter().all(|v| v.done()) {
            self.sounding = 0;
            return;
        }
        let (p, tabs) = (&self.p, tables());
        let rate2 = self.rate * 2.0;
        let wires = WIRES[(p[ALGO] as usize).min(7)];
        let heard = wires.iter().filter(|w| w.1).count() as f32;
        let out = 0.25 * db_gain(p[LEVEL]) / heard.sqrt();
        let vib_step = p[VIB_RATE] / rate2;
        for v in self.voices.iter_mut().filter(|v| !v.done()) {
            // High notes are bent less: their overtones would be shrill, and beyond what can be played back.
            let dull = 1.0 - p[KEY_SCALE] * ((v.note - 60.0) / 48.0).clamp(0.0, 1.0) * 0.85;
            let mut level = [0f32; 4];
            let mut ratio = [0f32; 4];
            for k in 0..4 {
                let at = RATIO1 + k * PER_OP;
                let by_vel = 1.0 - p[at + 7] * (1.0 - v.vel);
                // An operator that is heard is a volume; one that bends another is a depth, in turns of phase.
                level[k] = if wires[k].1 { p[at + 2] * by_vel } else { p[at + 2] * p[at + 2] * 2.2 * by_vel * dull };
                ratio[k] = p[at] * semis(p[at + 1] / 100.0);
            }
            let feedback = p[FEEDBACK] * p[FEEDBACK] * 0.9 * dull;
            let gain = out * (1.0 - p[VELOCITY] * (1.0 - v.vel));
            // The pitch of the note is worked out anew only while it slides; the vibrato's few cents are added by
            // their tangent, which is close enough and spares a power on every sample.
            let mut base = midi_hz(v.note);
            let vib = p[VIB_DEPTH] / 100.0 * 0.057_762;
            let per_rate: [f32; 4] = std::array::from_fn(|k| ratio[k] / rate2);
            for i in 0..left.len() {
                if v.note != v.target {
                    v.note += (v.target - v.note).clamp(-v.step * 2.0, v.step * 2.0);
                    base = midi_hz(v.note);
                }
                v.vib = crate::dsp::frac(v.vib + vib_step * 2.0);
                let hz = base * (1.0 + tabs.sin(v.vib) * vib);
                // The envelopes move once for each frame that is heard, not for each of the two that are worked.
                let amp: [f32; 4] = std::array::from_fn(|k| v.env[k].next() * level[k]);
                let mut pair = [0f32; 2];
                for half in &mut pair {
                    let mut sum = 0.0;
                    // From operator 4 down to 1, so that each finds the fresh output of those that bend it.
                    for k in (0..4).rev() {
                        let mut bend = 0.0;
                        for m in k + 1..4 {
                            if wires[k].0 & (1 << m) != 0 {
                                bend += v.out[m];
                            }
                        }
                        if k == 3 {
                            bend += v.fb * feedback;
                        }
                        let step = (hz * per_rate[k]).min(0.45);
                        v.phase[k] += step;
                        v.phase[k] = crate::dsp::frac(v.phase[k]);
                        let s = tabs.sin(v.phase[k] + bend) * amp[k];
                        if k == 3 {
                            // The mean of two samples keeps the feedback from screaming.
                            v.fb = (v.fb + s) * 0.5;
                        }
                        v.out[k] = s;
                        if wires[k].1 {
                            sum += s;
                        }
                    }
                    *half = sum;
                }
                let s = v.down.run(pair[0], pair[1]) * gain;
                left[i] += s * v.gl;
                right[i] += s * v.gr;
            }
            if v.env.iter().zip(&wires).all(|(e, w)| !w.1 || e.faded()) {
                v.env = [Adsr::default(); 4];
            }
        }
        self.sounding = self.voices.iter().filter(|v| !v.done()).count() as u32;
    }

    fn voices(&self) -> u32 {
        self.sounding
    }

    fn reset(&mut self) {
        self.voices.iter_mut().for_each(|v| *v = Voice::default());
        self.sounding = 0;
    }
}
