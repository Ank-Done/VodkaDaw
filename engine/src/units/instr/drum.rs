//! `drum`: one drum voice made from a model. Nothing is a recording: every hit is worked out, so it follows its
//! knobs, its key and the strength of the hit.
use super::drum_kit as kit;
use super::drum_metal as metal;
use super::drum_modal as modal;
use super::drum_noise as noise;
use crate::dsp::svf::Svf;
use crate::dsp::{balance, db_gain, semis, Ctx, Rng};
use crate::units::specs::drum::*;
use crate::units::{Instrument, NoteOn};

/// One hit that sounds. The models share this one shape; each uses of it what it needs.
#[derive(Clone, Copy)]
pub struct Hit {
    pub on: bool,
    pub model: usize,
    pub rate: f32,
    /// Frames since the hit.
    pub t: u32,
    pub key: u8,
    pub vel: f32,
    /// The pitch as a factor: 1 on the channel's root key with the tune knob in the middle.
    pub ratio: f32,
    /// Where the pitch is heading (the 808 glides).
    pub ratio_to: f32,
    pub glide: f32,
    /// The decay knob as a factor of the model's own length: 0.25 to 4.
    pub len: f32,
    pub tone: f32,
    pub punch: f32,
    pub bend: f32,
    pub noise: f32,
    pub drive: f32,
    pub width: f32,
    pub held: bool,
    /// 1 normally; runs to 0 when the hit is choked or its place is needed.
    pub gate: f32,
    pub gate_step: f32,
    pub gl: f32,
    pub gr: f32,
    pub ph: [f32; 12],
    pub env: [f32; 6],
    pub lp: [f32; 6],
    pub f: [Svf; 6],
    pub rng: Rng,
}

impl Hit {
    fn off() -> Hit {
        Hit {
            on: false, model: 0, rate: 48_000.0, t: 0, key: 60, vel: 0.0, ratio: 1.0, ratio_to: 1.0, glide: 0.0, len: 1.0, tone: 0.5, punch: 0.5, bend: 0.5, noise: 0.5, drive: 0.0, width: 0.5,
            held: false, gate: 1.0, gate_step: 0.0, gl: 1.0, gr: 1.0, ph: [0.0; 12], env: [0.0; 6], lp: [0.0; 6], f: [Svf::new(); 6], rng: Rng::new(1),
        }
    }
    /// Seconds since the hit.
    #[inline(always)]
    pub fn secs(&self) -> f32 {
        self.t as f32 / self.rate
    }
    /// Ends the hit within `seconds`.
    pub fn fade(&mut self, seconds: f32) {
        let step = 1.0 / (seconds * self.rate);
        self.gate_step = self.gate_step.max(step);
    }
}

const HITS: usize = 5;
/// Fingers that come down within this time, in seconds, meant one chord.
const CHORD: f32 = 0.04;

pub struct Drum {
    rate: f32,
    p: [f32; LEVEL + 1],
    hits: [Hit; HITS],
    seed: Rng,
    sounding: u32,
}

impl Drum {
    pub fn new(rate: f32) -> Drum {
        let mut d = Drum { rate, p: [0.0; LEVEL + 1], hits: [Hit::off(); HITS], seed: Rng::new(0xd2_0b1e), sounding: 0 };
        for (i, param) in params().iter().enumerate() {
            d.p[i] = param.default;
        }
        d
    }
    fn ratio(&self, n_key: u8, root: u8) -> f32 {
        semis(n_key as f32 - root as f32 + self.p[TUNE])
    }
}

/// Models whose hits ring over each other, like a cymbal struck twice. All others start over.
fn rings(model: usize) -> bool {
    matches!(
        model,
        CLAP | RIDE | CRASH | METAL | SHAKER | IMPACT | CONGA | TOM | TOM_ACOUSTIC | BONGO | DJEMBE | TIMBALE | TRIANGLE | AGOGO | CABASA | MARACA | VIBRASLAP | TAIKO | TIMPANI | SPLASH | CHINA | TAMBOURINE
    )
}

/// Which file makes a model.
#[derive(Clone, Copy, PartialEq)]
enum Family {
    Kit,
    Metal,
    Noise,
    Modal,
}
fn family(model: usize) -> Family {
    match model {
        KICK | K808 | SNARE | TOM | CONGA | RIM | TICK | COWBELL => Family::Kit,
        CLOSED_HAT | OPEN_HAT | RIDE | CRASH | METAL | PEDAL_HAT | SPLASH | CHINA | TAMBOURINE => Family::Metal,
        CLAP | SHAKER | IMPACT | RISER | GUIRO => Family::Noise,
        _ => Family::Modal,
    }
}

/// What each model is turned down by, in dB, so that one hard hit of any of them peaks a few dB under full scale
/// with the fader at 0 (measured with `examples/look.rs`): a new channel is neither a whisper nor a slap.
const TRIM: [f32; LAST + 1] = [
    -2.0, -1.5, 0.0, 0.0, -5.0, 0.0, -1.0, 0.0, -5.0, 0.0, 0.0, -3.0, 0.0, -8.0, -2.0, -4.0, -3.0, 0.0,
    // From the acoustic kick on, in the order of the list.
    0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
];

impl Instrument for Drum {
    fn set(&mut self, param: usize, value: f32) {
        if let Some(p) = self.p.get_mut(param) {
            *p = value;
        }
    }

    fn note_on(&mut self, n: &NoteOn) {
        let model = (self.p[MODEL] as usize).min(LAST);
        let ratio = self.ratio(n.key, n.root);
        if model == K808 && n.glide {
            // The bass slides to the new note and rings on.
            if let Some(h) = self.hits.iter_mut().filter(|h| h.on && h.gate_step == 0.0).max_by_key(|h| u32::MAX - h.t) {
                h.key = n.key;
                h.ratio_to = ratio;
                h.glide = (ratio / h.ratio).ln().abs() / (self.p[GLIDE].max(0.001) * self.rate);
                h.held = true;
                return;
            }
        }
        if !rings(model) {
            // Other keys struck in the same moment are a chord and ring together; anything older is cut.
            let together = (CHORD * self.rate) as u32;
            for h in self.hits.iter_mut().filter(|h| h.on && (h.key == n.key || h.t > together)) {
                h.fade(0.006);
            }
        }
        let slot = (0..HITS).find(|&i| !self.hits[i].on).unwrap_or_else(|| (0..HITS).max_by_key(|&i| self.hits[i].t).unwrap_or(0));
        let amp = n.vel.powf(2.0 * self.p[VELOCITY]) * db_gain(self.p[LEVEL] + TRIM[model]);
        let (l, r) = balance(n.pan);
        let mut h = Hit {
            on: true, model, rate: self.rate, key: n.key, vel: n.vel, ratio, ratio_to: ratio,
            len: 4f32.powf(2.0 * self.p[DECAY] - 1.0), tone: self.p[TONE], punch: self.p[PUNCH], bend: self.p[BEND], noise: self.p[NOISE], drive: self.p[DRIVE], width: self.p[WIDTH],
            held: true, gl: l * amp, gr: r * amp, rng: Rng::new(self.seed.next_u32()), ..Hit::off()
        };
        match family(model) {
            Family::Kit => kit::start(&mut h),
            Family::Metal => metal::start(&mut h),
            Family::Noise => noise::start(&mut h),
            Family::Modal => modal::start(&mut h),
        }
        self.hits[slot] = h;
    }

    fn note_off(&mut self, key: u8) {
        for h in self.hits.iter_mut().filter(|h| h.on && h.key == key) {
            h.held = false;
        }
    }

    fn all_off(&mut self, choke: bool) {
        for h in self.hits.iter_mut().filter(|h| h.on) {
            h.held = false;
            if choke {
                h.fade(0.012);
            }
        }
    }

    fn render(&mut self, _: &Ctx, left: &mut [f32], right: &mut [f32]) {
        let mut sounding = 0;
        for h in self.hits.iter_mut().filter(|h| h.on) {
            match family(h.model) {
                Family::Kit => kit::run(h, left, right),
                Family::Metal => metal::run(h, left, right),
                Family::Noise => noise::run(h, left, right),
                Family::Modal => modal::run(h, left, right),
            }
            sounding += h.on as u32;
        }
        self.sounding = sounding;
    }

    fn voices(&self) -> u32 {
        self.sounding
    }

    fn reset(&mut self) {
        self.hits = [Hit::off(); HITS];
        self.sounding = 0;
    }
}

/// What every model does with a finished sample: the gate, the hit's level and place, and the end of the hit.
/// `level` is the loudness the model still has; below a whisper the hit is over.
#[inline(always)]
pub fn put(h: &mut Hit, i: usize, left: &mut [f32], right: &mut [f32], l: f32, r: f32, level: f32) {
    left[i] += l * h.gl * h.gate;
    right[i] += r * h.gr * h.gate;
    h.gate -= h.gate_step;
    h.t += 1;
    if h.gate <= 0.0 || (level < 2e-5 && h.t > 64) {
        h.on = false;
    }
}
