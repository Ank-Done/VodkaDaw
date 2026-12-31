//! `multi`: plays an instrument made of recordings (a pack, `crate::pack`). Every note finds the recording made
//! for its key and its strength; between two recorded keys both neighbours can sound together, so that the step
//! from one recording to the next is not heard. The takes of one note are played in turn, a held note repeats its
//! loop, and with legato a new note grows out of the old one instead of being struck again.
use super::{take, Slot};
use crate::dsp::delay::hermite;
use crate::dsp::env::Adsr;
use crate::dsp::osc::tables;
use crate::dsp::svf::Svf;
use crate::dsp::{balance, db_gain, frac, Ctx};
use crate::pack::{Pack, Zone};
use crate::sound::Sound;
use crate::units::specs::multi::*;
use crate::units::{Instrument, NoteOn};
use std::sync::Arc;

/// Pitch and filter are worked out once for this many frames.
const CTRL: usize = 16;
const VOICES: usize = 24;
/// Notes at once; the voices beyond this let a stolen note fade while the new one starts.
const POLY: usize = 20;
const NONE: u16 = u16::MAX;

/// One recording that a voice reads.
#[derive(Clone, Copy)]
struct Layer {
    zone: u16,
    pos: f64,
    /// Frames of the file for one frame of output at the note's own pitch.
    step: f64,
    gain: f32,
}
impl Layer {
    const OFF: Layer = Layer { zone: NONE, pos: 0.0, step: 0.0, gain: 0.0 };
}

#[derive(Clone, Copy)]
struct Voice {
    key: u8,
    vel: f32,
    age: u32,
    dying: bool,
    /// Seconds since the note began, for the vibrato's delay.
    time: f32,
    vib: f32,
    layers: [Layer; 2],
    env: Adsr,
    fl: Svf,
    fr: Svf,
    gl: f32,
    gr: f32,
}
impl Voice {
    fn off() -> Voice {
        Voice { key: 0, vel: 0.0, age: 0, dying: false, time: 0.0, vib: 0.0, layers: [Layer::OFF; 2], env: Adsr::default(), fl: Svf::new(), fr: Svf::new(), gl: 0.0, gr: 0.0 }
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

pub struct Multi {
    rate: f32,
    pack: Option<Arc<Pack>>,
    p: [f32; LEVEL + 1],
    voices: [Voice; VOICES],
    /// The keys held with legato on, the newest last.
    stack: [u8; 16],
    held: usize,
    /// How often each key was struck: which take is next.
    turns: [u8; 128],
    age: u32,
    sounding: u32,
}

/// One frame of the file at a place between its samples.
#[inline(always)]
fn read(sound: &Sound, pos: f64) -> (f32, f32) {
    let whole = pos as usize;
    let f = (pos - whole as f64) as f32;
    let (a, b, c, d) = (sound.at(whole.saturating_sub(1)), sound.at(whole), sound.at(whole + 1), sound.at(whole + 2));
    (hermite(a.0, b.0, c.0, d.0, f), hermite(a.1, b.1, c.1, d.1, f))
}

/// How far a key or a strength lies outside a zone: 0 inside it.
fn outside(z: &Zone, key: u8, vel: f32) -> f32 {
    let keys = if key < z.low { (z.low - key) as f32 } else if key > z.high { (key - z.high) as f32 } else { 0.0 };
    let strength = if vel < z.vel_low { z.vel_low - vel } else if vel > z.vel_high { vel - z.vel_high } else { 0.0 };
    // A strength between two layers (the pack left a gap) is nearer than any wrong key.
    keys * 4.0 + strength
}

impl Multi {
    pub fn new(rate: f32, pack: Option<Arc<Pack>>) -> Multi {
        let mut m = Multi { rate, pack, p: [0.0; LEVEL + 1], voices: [Voice::off(); VOICES], stack: [0; 16], held: 0, turns: [0; 128], age: 0, sounding: 0 };
        for (i, param) in params().iter().enumerate() {
            m.p[i] = param.default;
        }
        m
    }

    /// The recording for a key and a strength: the zone made for them, else the nearest one. Of several takes, the
    /// one whose turn it is.
    fn pick(zones: &[Zone], key: u8, vel: f32, turn: u8) -> Option<usize> {
        let mut best = f32::MAX;
        for z in zones {
            best = best.min(outside(z, key, vel));
        }
        let fits = |z: &Zone| outside(z, key, vel) <= best;
        let first = zones.iter().position(fits)?;
        let takes = zones[first].takes.max(1);
        let want = turn as u16 % takes;
        Some(zones.iter().position(|z| fits(z) && z.takes == takes && z.take == want).unwrap_or(first))
    }

    /// The recording of the next recorded key towards `key`, in the same strengths, and how much of it to mix in.
    fn neighbour(zones: &[Zone], at: usize, key: u8, blend: f32, turn: u8) -> Option<(usize, f32)> {
        let a = &zones[at];
        let off = key as f32 - a.root;
        if blend <= 0.0 || off.abs() < 0.5 {
            return None;
        }
        let same_layer = |z: &Zone| z.vel_low == a.vel_low && z.vel_high == a.vel_high;
        let mut found: Option<usize> = None;
        for (i, z) in zones.iter().enumerate().filter(|(_, z)| same_layer(z)) {
            let beyond = if off > 0.0 { z.root > a.root + 0.5 } else { z.root < a.root - 0.5 };
            if beyond && found.is_none_or(|j| (z.root - a.root).abs() < (zones[j].root - a.root).abs()) {
                found = Some(i);
            }
        }
        let b = found?;
        // Takes of the neighbour go in turn too.
        let takes = zones[b].takes.max(1);
        let b = zones.iter().position(|z| same_layer(z) && z.root == zones[b].root && z.takes == takes && z.take == turn as u16 % takes).unwrap_or(b);
        // Halfway between the two recorded keys both are equal. `blend` says how wide the stretch around that
        // middle is in which both sound: 1 is the whole way from one key to the other.
        let t = off / (zones[b].root - a.root);
        let half = 0.5 * blend;
        let share = ((t - (0.5 - half)) / (2.0 * half)).clamp(0.0, 1.0);
        (share > 0.01).then_some((b, share))
    }

    /// Starts a note. `joined`: it grows out of the note before (legato), without the recording's own attack.
    fn start(&mut self, n: &NoteOn, joined: bool) {
        let Some(pack) = &self.pack else { return };
        let zones = &pack.zones[..];
        let turn = if self.p[ROBIN] >= 0.5 { self.turns[n.key as usize & 127] } else { 0 };
        self.turns[n.key as usize & 127] = self.turns[n.key as usize & 127].wrapping_add(1);
        let Some(a) = Multi::pick(zones, n.key, n.vel, turn) else { return };
        let other = Multi::neighbour(zones, a, n.key, self.p[BLEND], turn);
        let tune = self.p[PITCH] + self.p[FINE] / 100.0;
        let rate = self.rate;
        let layer = |i: usize, share: f32| {
            let z = &zones[i];
            let step = 2f64.powf((n.key as f32 + tune - z.root) as f64 / 12.0) * z.sound.rate as f64 / rate as f64;
            // A joined note starts past the stroke of the bow or the tongue: at the loop, or a little way in.
            let skip = if joined { z.looped.map_or(0.06 * z.sound.rate as f64, |l| l.0).min(z.sound.frames() as f64 * 0.25) } else { 0.0 };
            Layer { zone: i as u16, pos: 1.0 + skip, step, gain: z.gain * share }
        };
        // Equal power: two recordings of the same note do not add up like one.
        let layers = match other {
            Some((b, share)) => [layer(a, (share * std::f32::consts::FRAC_PI_2).cos()), layer(b, (share * std::f32::consts::FRAC_PI_2).sin())],
            None => [layer(a, 1.0), Layer::OFF],
        };
        let (l, r) = balance(n.pan);
        let amp = (1.0 - self.p[VELOCITY] * (1.0 - n.vel)) * db_gain(self.p[LEVEL]);
        let i = take(&mut self.voices[..], POLY, rate);
        self.age += 1;
        let mut v = Voice { key: n.key, vel: n.vel, age: self.age, layers, gl: l * amp, gr: r * amp, ..Voice::off() };
        v.env.set(if joined { self.p[GLIDE] } else { self.p[ATTACK] }, 0.1, 1.0, self.p[RELEASE], rate);
        v.env.restart();
        self.voices[i] = v;
    }

    /// The note that sounds alone when legato is on.
    fn newest(&self) -> Option<usize> {
        (0..VOICES).filter(|&i| !self.voices[i].env.released() && !self.voices[i].dying).max_by_key(|&i| self.voices[i].age)
    }

    /// Lets a voice go within the time a legato change takes.
    fn hand_over(&mut self, i: usize) {
        let v = &mut self.voices[i];
        v.env.set(0.001, 0.1, 1.0, self.p[GLIDE] * 1.5, self.rate);
        v.env.gate_off();
    }
}

impl Instrument for Multi {
    fn set(&mut self, param: usize, value: f32) {
        if let Some(p) = self.p.get_mut(param) {
            *p = value;
            if param == RELEASE || param == ATTACK {
                let (a, r, rate) = (self.p[ATTACK], self.p[RELEASE], self.rate);
                for v in self.voices.iter_mut().filter(|v| !v.env.released() && !v.dying) {
                    v.env.set(a, 0.1, 1.0, r, rate);
                }
            }
        }
    }

    fn note_on(&mut self, n: &NoteOn) {
        let legato = self.p[LEGATO] >= 0.5;
        if legato {
            if self.held < self.stack.len() {
                self.stack[self.held] = n.key;
                self.held += 1;
            }
            if let Some(i) = self.newest() {
                self.hand_over(i);
                return self.start(n, true);
            }
        } else if n.glide {
            // A note drawn as a slide joins the newest one even when legato is off.
            if let Some(i) = self.newest() {
                self.hand_over(i);
                return self.start(n, true);
            }
        }
        self.start(n, false);
    }

    fn note_off(&mut self, key: u8) {
        if let Some(at) = self.stack[..self.held].iter().rposition(|k| *k == key) {
            self.stack.copy_within(at + 1..self.held, at);
            self.held -= 1;
        }
        if self.p[LEGATO] >= 0.5 && self.held > 0 {
            // A key that is still down takes over again, joined to the one let go.
            if let Some(i) = self.newest().filter(|&i| self.voices[i].key == key) {
                let back = NoteOn { key: self.stack[self.held - 1], vel: self.voices[i].vel, pan: 0.0, glide: true, root: 60 };
                self.hand_over(i);
                return self.start(&back, true);
            }
        }
        for v in self.voices.iter_mut().filter(|v| v.key == key && !v.env.released()) {
            v.env.gate_off();
        }
    }

    fn all_off(&mut self, choke: bool) {
        self.held = 0;
        let rate = self.rate;
        for v in self.voices.iter_mut().filter(|v| !v.env.done()) {
            if choke { v.kill(rate) } else { v.env.gate_off() }
        }
    }

    fn render(&mut self, _: &Ctx, left: &mut [f32], right: &mut [f32]) {
        let Some(pack) = &self.pack else { return };
        if self.voices.iter().all(|v| v.env.done()) {
            self.sounding = 0;
            return;
        }
        let (p, rate, tabs) = (&self.p, self.rate, tables());
        let vib_step = p[VIB_RATE] / rate;
        let n = left.len();
        for v in self.voices.iter_mut().filter(|v| !v.env.done()) {
            // Brightness: a low pass that opens with the knob and with the strength of the note. Fully open it is
            // left out, so that a pack sounds exactly as it was recorded.
            let open = (p[BRIGHT] - p[VEL_BRIGHT] * 0.6 * (1.0 - v.vel)).clamp(0.0, 1.0);
            let dull = open < 0.995;
            if dull {
                let hz = (18_000.0 * 2f32.powf(-6.0 * (1.0 - open))).min(rate * 0.45);
                v.fl.set(hz, 0.707, rate);
                v.fr.set(hz, 0.707, rate);
            }
            let mut done = 0;
            let mut alive = false;
            while done < n {
                let m = (n - done).min(CTRL);
                v.time += m as f32 / rate;
                v.vib = frac(v.vib + vib_step * m as f32);
                let grown = if p[VIB_DELAY] > 0.0 { (v.time / p[VIB_DELAY]).min(1.0) } else { 1.0 };
                let bend = if p[VIBRATO] > 0.0 { 2f64.powf((tabs.sin(v.vib) * p[VIBRATO] * grown) as f64 / 1200.0) } else { 1.0 };
                let start = done;
                let mut amps = [0f32; CTRL];
                for a in amps[..m].iter_mut() {
                    *a = v.env.next();
                }
                let mut mix = [(0f32, 0f32); CTRL];
                for layer in v.layers.iter_mut().filter(|l| l.zone != NONE) {
                    let Some(z) = pack.zones.get(layer.zone as usize) else {
                        layer.zone = NONE;
                        continue;
                    };
                    let sound = &*z.sound;
                    let step = layer.step * bend;
                    let end = (sound.frames() - 2) as f64;
                    // The last milliseconds of a file are faded: a recording cut in mid-wave would click.
                    let edge = (0.004 * sound.rate as f64).max(8.0);
                    for slot in mix[..m].iter_mut() {
                        let (mut l, mut r) = read(sound, layer.pos);
                        let mut near = 1.0f32;
                        match z.looped {
                            Some((a, b, fade)) => {
                                if fade > 0.0 && layer.pos > b - fade {
                                    let w = ((layer.pos - (b - fade)) / fade) as f32;
                                    let (l2, r2) = read(sound, layer.pos - (b - a));
                                    (l, r) = (l + (l2 - l) * w, r + (r2 - r) * w);
                                }
                                layer.pos += step;
                                if layer.pos >= b {
                                    layer.pos -= b - a;
                                }
                            }
                            None => {
                                near = ((end - layer.pos) / edge).clamp(0.0, 1.0) as f32;
                                layer.pos += step;
                            }
                        }
                        slot.0 += l * layer.gain * near;
                        slot.1 += r * layer.gain * near;
                        if layer.pos >= end {
                            layer.zone = NONE;
                            break;
                        }
                    }
                }
                for (k, (l, r)) in mix[..m].iter().enumerate() {
                    let (mut l, mut r) = (*l, *r);
                    if dull {
                        v.fl.run(l);
                        v.fr.run(r);
                        (l, r) = (v.fl.low, v.fr.low);
                    }
                    left[start + k] += l * amps[k] * v.gl;
                    right[start + k] += r * amps[k] * v.gr;
                }
                done += m;
                alive = v.layers.iter().any(|l| l.zone != NONE);
                if !alive || v.env.done() {
                    break;
                }
            }
            if !alive {
                // The recording has ended by itself: the voice is free.
                v.env = Adsr::default();
            }
        }
        self.sounding = self.voices.iter().filter(|v| !v.env.done()).count() as u32;
    }

    fn voices(&self) -> u32 {
        self.sounding
    }

    fn reset(&mut self) {
        self.voices = [Voice::off(); VOICES];
        self.held = 0;
        self.sounding = 0;
    }
}
