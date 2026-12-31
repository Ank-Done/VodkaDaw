//! `choir`: several singers on every note. A voice is a buzz from the throat shaped by the mouth: the mouth lets
//! three or four narrow bands through, and where those bands lie is what makes an "ah" an "ah". Here each singer
//! is a soft sawtooth with breath in it, a little off the pitch and with a vibrato of their own; all singers of a
//! note pass through one mouth for each side.
use super::{take, Slot};
use crate::dsp::env::Adsr;
use crate::dsp::osc::{read, tables, Tables};
use crate::dsp::svf::Svf;
use crate::dsp::{balance, db_gain, midi_hz, pole, semis, Ctx, Rng};
use crate::units::specs::keys::choir::*;
use crate::units::{Instrument, NoteOn};

/// The mouth for a, e, i, o, u: three bands in Hz and how loud the second and third are beside the first.
const VOWELS: [([f32; 3], [f32; 2]); 5] = [
    ([800.0, 1150.0, 2900.0], [0.5, 0.25]),
    ([400.0, 1900.0, 2700.0], [0.25, 0.22]),
    ([280.0, 2250.0, 3000.0], [0.18, 0.25]),
    ([450.0, 800.0, 2830.0], [0.35, 0.1]),
    ([325.0, 700.0, 2700.0], [0.18, 0.06]),
];
const SINGERS: usize = 6;

#[derive(Clone, Copy, Default)]
struct Voice {
    key: u8,
    vel: f32,
    age: u32,
    dying: bool,
    env: Adsr,
    phase: [f32; SINGERS],
    vib: [f32; SINGERS],
    /// Each singer wanders around the pitch, slowly and on their own.
    drift: [f32; SINGERS],
    drift_to: [f32; SINGERS],
    soft: [f32; 2],
    mouth: [[Svf; 4]; 2],
    rng: Rng2,
    gl: f32,
    gr: f32,
}

/// `Rng` with a default, so that a voice can be made empty.
#[derive(Clone, Copy)]
struct Rng2(Rng);
impl Default for Rng2 {
    fn default() -> Self {
        Rng2(Rng::new(7))
    }
}

impl Slot for Voice {
    fn done(&self) -> bool {
        self.env.done()
    }
    fn released(&self) -> bool {
        self.env.released()
    }
    fn age(&self) -> u32 {
        self.age
    }
    fn dying(&self) -> bool {
        self.dying
    }
    fn kill(&mut self, rate: f32) {
        self.dying = true;
        self.env.set(0.001, 0.1, 1.0, 0.004, rate);
        self.env.gate_off();
    }
}

const VOICES: usize = 10;

pub struct Choir {
    rate: f32,
    p: [f32; LEVEL + 1],
    voices: Box<[Voice; VOICES]>,
    age: u32,
    seed: Rng,
    sounding: u32,
}

impl Choir {
    pub fn new(rate: f32) -> Choir {
        let mut c = Choir { rate, p: [0.0; LEVEL + 1], voices: Box::new([Voice::default(); VOICES]), age: 0, seed: Rng::new(0xc4_01_12), sounding: 0 };
        for (i, param) in params().iter().enumerate() {
            c.p[i] = param.default;
        }
        c
    }
}

impl Instrument for Choir {
    fn set(&mut self, param: usize, value: f32) {
        if let Some(p) = self.p.get_mut(param) {
            *p = value;
        }
    }

    fn note_on(&mut self, n: &NoteOn) {
        let i = take(&mut self.voices[..], 8, self.rate);
        self.age += 1;
        let (l, r) = balance(n.pan);
        let mut v = Voice { key: n.key, vel: n.vel, age: self.age, gl: l, gr: r, rng: Rng2(Rng::new(self.seed.next_u32())), ..Voice::default() };
        for s in 0..SINGERS {
            v.phase[s] = v.rng.0.uni();
            v.vib[s] = v.rng.0.uni();
            v.drift[s] = v.rng.0.bi();
            v.drift_to[s] = v.rng.0.bi();
        }
        v.env.set(self.p[ATTACK], 0.1, 1.0, self.p[RELEASE], self.rate);
        v.env.restart();
        self.voices[i] = v;
    }

    fn note_off(&mut self, key: u8) {
        for v in self.voices.iter_mut().filter(|v| v.key == key) {
            v.env.gate_off();
        }
    }

    fn all_off(&mut self, choke: bool) {
        let rate = self.rate;
        for v in self.voices.iter_mut().filter(|v| !v.env.done()) {
            if choke { v.kill(rate) } else { v.env.gate_off() }
        }
    }

    fn render(&mut self, _: &Ctx, left: &mut [f32], right: &mut [f32]) {
        if self.voices.iter().all(|v| v.env.done()) {
            self.sounding = 0;
            return;
        }
        let (rate, tabs, p) = (self.rate, tables(), &self.p);
        let singers = (p[VOICES_N] as usize).clamp(1, SINGERS);
        // Between two vowels the mouth is partly the one, partly the other.
        let place = p[VOWEL].clamp(0.0, 3.999);
        let (a, b, mix) = (&VOWELS[place as usize], &VOWELS[place as usize + 1], place.fract());
        let size = semis(p[GENDER]);
        let mut bands = [0f32; 3];
        let mut loud = [1f32; 3];
        for k in 0..3 {
            bands[k] = (a.0[k] + (b.0[k] - a.0[k]) * mix) * size;
            if k > 0 {
                loud[k] = (a.1[k - 1] + (b.1[k - 1] - a.1[k - 1]) * mix) * (0.5 + p[BRIGHT]);
            }
        }
        let soften = pole(900.0 + 5000.0 * p[BRIGHT], rate);
        let cents = 22.0 * p[DETUNE];
        let wander = pole(0.7, rate);
        let out = 0.28 * db_gain(p[LEVEL]) / (singers as f32).sqrt();
        for v in self.voices.iter_mut().filter(|v| !v.env.done()) {
            for side in 0..2 {
                for k in 0..3 {
                    v.mouth[side][k].set(bands[k], [7.0, 9.0, 11.0][k], rate);
                }
                // What lies above the mouth's bands: the breath.
                v.mouth[side][3].set(3600.0 * size, 2.0, rate);
            }
            let hz = midi_hz(v.key as f32);
            let table = tabs.saw_table(Tables::level(hz * 1.03 / rate));
            let gain = out * (1.0 - p[VELOCITY] * (1.0 - v.vel));
            let mut places = [(0f32, 0f32); SINGERS];
            for (s, place) in places.iter_mut().enumerate().take(singers) {
                let x = if singers == 1 { 0.0 } else { 2.0 * s as f32 / (singers - 1) as f32 - 1.0 };
                let (l, r) = balance(if s % 2 == 0 { x } else { -x } * p[WIDTH]);
                *place = (l, r);
            }
            for i in 0..left.len() {
                let (mut l, mut r) = (0f32, 0f32);
                for s in 0..singers {
                    v.drift[s] += wander * (v.drift_to[s] - v.drift[s]);
                    v.vib[s] = crate::dsp::frac(v.vib[s] + p[VIB_RATE] * (0.9 + 0.035 * s as f32) / rate);
                    let off = cents * v.drift[s] + p[VIB_DEPTH] * tabs.sin(v.vib[s]);
                    // 2^(c/1200) for a few cents, by its tangent: close enough and far cheaper.
                    v.phase[s] += hz * (1.0 + off * 0.000_577_8) / rate;
                    v.phase[s] = crate::dsp::frac(v.phase[s]);
                    let x = read(table, v.phase[s]);
                    l += x * places[s].0;
                    r += x * places[s].1;
                }
                if v.rng.0.next_u32() & 0x3ff == 0 {
                    let s = (v.rng.0.next_u32() as usize) % SINGERS;
                    v.drift_to[s] = v.rng.0.bi();
                }
                let breath = v.rng.0.bi() * p[BREATH];
                v.soft[0] += soften * (l - v.soft[0]);
                v.soft[1] += soften * (r - v.soft[1]);
                let amp = v.env.next() * gain;
                let mut both = [v.soft[0] + breath * 0.25, v.soft[1] + breath * 0.25];
                for (side, x) in both.iter_mut().enumerate() {
                    let input = *x;
                    let mut y = 0.0;
                    for k in 0..3 {
                        v.mouth[side][k].run(input);
                        y += v.mouth[side][k].band * loud[k];
                    }
                    v.mouth[side][3].run(breath);
                    *x = y * 0.5 + v.mouth[side][3].band * 0.12;
                }
                left[i] += both[0] * amp * v.gl;
                right[i] += both[1] * amp * v.gr;
            }
        }
        self.sounding = self.voices.iter().filter(|v| !v.env.done()).count() as u32;
    }

    fn voices(&self) -> u32 {
        self.sounding
    }

    fn reset(&mut self) {
        self.voices.iter_mut().for_each(|v| *v = Voice::default());
        self.sounding = 0;
    }
}
