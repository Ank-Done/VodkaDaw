//! `organ`: nine drawbars. Each adds a pure tone at a fixed step above or below the key; all of a note's tones
//! run off one phase, as the wheels of the old organs ran off one shaft, so they never drift against each other.
//! Then the speaker that turns: its horn passes the listener's ears a few times a second, which bends pitch and
//! level a little, each side in turn.
use super::{take, Slot};
use crate::dsp::delay::Delay;
use crate::dsp::env::Adsr;
use crate::dsp::osc::tables;
use crate::dsp::{db_gain, fall, midi_hz, pole, tanh, Ctx, Rng, BLOCK};
use crate::units::specs::keys::organ::*;
use crate::units::{Instrument, NoteOn};

/// How many times the half of the key's pitch each drawbar sounds: 16', 5 1/3', 8', 4', 2 2/3', 2', 1 3/5', 1 1/3', 1'.
const BARS: [f32; 9] = [1.0, 3.0, 2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 16.0];

#[derive(Clone, Copy, Default)]
struct Voice {
    key: u8,
    phase: f32,
    step: f32,
    vel: f32,
    perc: f32,
    click: f32,
    env: Adsr,
    age: u32,
    dying: bool,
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

const VOICES: usize = 20;

pub struct Organ {
    rate: f32,
    p: [f32; LEVEL + 1],
    voices: [Voice; VOICES],
    age: u32,
    rng: Rng,
    sounding: u32,
    /// The turning speaker: its line of the last few milliseconds, where horn and drum stand, how fast they turn.
    line: Delay,
    horn: f32,
    drum: f32,
    speed: f32,
    low: f32,
    /// How long the speaker still has something to say after the last voice ended.
    tail: u32,
}

impl Organ {
    pub fn new(rate: f32) -> Organ {
        let mut o = Organ { rate, p: [0.0; LEVEL + 1], voices: [Voice::default(); VOICES], age: 0, rng: Rng::new(0x0c_6a_11), sounding: 0, line: Delay::new((rate * 0.006) as usize), horn: 0.0, drum: 0.0, speed: 0.0, low: 0.0, tail: 0 };
        for (i, param) in params().iter().enumerate() {
            o.p[i] = param.default;
        }
        o
    }
}

impl Instrument for Organ {
    fn set(&mut self, param: usize, value: f32) {
        if let Some(p) = self.p.get_mut(param) {
            *p = value;
        }
    }

    fn note_on(&mut self, n: &NoteOn) {
        // The percussion of these organs sounds only on a note played from silence, not in a legato line.
        let fresh = !self.voices.iter().any(|v| !v.env.released());
        let i = take(&mut self.voices[..], 16, self.rate);
        self.age += 1;
        let mut v = Voice { key: n.key, step: midi_hz(n.key as f32) * 0.5 / self.rate, vel: n.vel, perc: if fresh { 1.0 } else { 0.0 }, click: 1.0, age: self.age, ..Voice::default() };
        v.env.set(self.p[ATTACK], 0.01, 1.0, self.p[RELEASE], self.rate);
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
        let n = left.len();
        let live = self.voices.iter().any(|v| !v.env.done());
        if live {
            self.tail = (self.rate * 0.05) as u32;
        } else if self.tail == 0 {
            self.sounding = 0;
            return;
        }
        let (rate, tabs) = (self.rate, tables());
        let p = &self.p;
        let mut bus = [0f32; BLOCK];
        let perc_mult = if p[PERC_HARM] < 0.5 { 4.0 } else { 6.0 };
        let perc_fall = fall(p[PERC_DECAY] / 2.0, rate);
        let click_fall = fall(0.0018, rate);
        for v in self.voices.iter_mut().filter(|v| !v.env.done()) {
            // Tones above what can be played back are left out.
            let mut bars = [0f32; 9];
            for k in 0..9 {
                bars[k] = if v.step * BARS[k] < 0.45 { p[BAR16 + k] } else { 0.0 };
            }
            let by_vel = 1.0 - p[VELOCITY] * (1.0 - v.vel);
            for s in bus[..n].iter_mut() {
                v.phase += v.step;
                // The phase runs at half the pitch; it starts over every 16 turns, where every tone is at zero.
                if v.phase >= 16.0 {
                    v.phase -= 16.0;
                }
                let mut x = 0.0;
                for k in 0..9 {
                    if bars[k] > 0.0 {
                        x += bars[k] * tabs.sin(v.phase * BARS[k]);
                    }
                }
                x += tabs.sin(v.phase * perc_mult) * v.perc * p[PERC] * 2.5;
                x += self.rng.bi() * v.click * p[CLICK] * 0.8;
                v.perc *= perc_fall;
                v.click *= click_fall;
                *s += x * v.env.next() * by_vel * 0.11;
            }
        }
        self.sounding = self.voices.iter().filter(|v| !v.env.done()).count() as u32;
        if !live {
            self.tail = self.tail.saturating_sub(n as u32);
        }

        // The speaker.
        let push = 1.0 + 5.0 * p[DRIVE];
        let even = 1.0 / push.sqrt();
        let aim = [0.0, 0.8, 6.7][(p[ROTARY] as usize).min(2)];
        let inertia = pole(1.2, rate);
        let depth = p[ROTARY_DEPTH];
        let cross = pole(800.0, rate);
        let base = rate * 0.0012;
        let out = 0.7 * db_gain(p[LEVEL]);
        for i in 0..n {
            let x = tanh(bus[i] * push) * even;
            self.speed += inertia * (aim - self.speed);
            self.horn = crate::dsp::frac(self.horn + self.speed / rate);
            self.drum = crate::dsp::frac(self.drum + self.speed * 0.86 / rate);
            self.low += cross * (x - self.low);
            self.line.push(x - self.low);
            // Still, the speaker is a plain box; the faster it turns, the more it is heard to turn.
            let turn = depth * (self.speed / 6.7).min(1.0).sqrt();
            let (hs, hc) = (tabs.sin(self.horn), tabs.sin(self.horn + 0.25));
            let far = base * 0.45 * turn;
            let (hl, hr) = (self.line.tap(base + 1.0 + far * hs), self.line.tap(base + 1.0 - far * hs));
            let bass = self.low * (1.0 + 0.25 * turn * tabs.sin(self.drum));
            left[i] += (hl * (1.0 + 0.45 * turn * hc) + bass) * out;
            right[i] += (hr * (1.0 - 0.45 * turn * hc) + bass) * out;
        }
    }

    fn voices(&self) -> u32 {
        self.sounding
    }

    fn reset(&mut self) {
        self.voices = [Voice::default(); VOICES];
        self.line.clear();
        self.low = 0.0;
        self.tail = 0;
        self.sounding = 0;
    }
}
