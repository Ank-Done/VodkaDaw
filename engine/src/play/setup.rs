//! Everything the sound thread needs for one plan, made ready off the sound thread: instruments, effects, buffers.
//! A new plan arrives as a whole `Setup`; the sound thread moves what still sounds over from the old one (moving a
//! box costs nothing) and hands the old one back, to be freed elsewhere.
use crate::dsp::delay::Delay;
use crate::dsp::{balance, fader, BLOCK};
use crate::plan::Plan;
use crate::units::{self, Effect, Instrument, Nothing};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

/// The highest levels since they were last read, as the bits of an `f32`.
pub(crate) struct Meters {
    pub strips: Vec<[AtomicU32; 2]>,
    pub chans: Vec<AtomicU32>,
}
impl Meters {
    fn new(strips: usize, chans: usize) -> Meters {
        Meters { strips: (0..strips).map(|_| [AtomicU32::new(0), AtomicU32::new(0)]).collect(), chans: (0..chans).map(|_| AtomicU32::new(0)).collect() }
    }
    /// Only the sound thread raises a level, only the reader sets it back; a level raised in the same instant may
    /// be lost, which a meter can bear.
    #[inline]
    pub fn raise(cell: &AtomicU32, level: f32) {
        if level > f32::from_bits(cell.load(Ordering::Relaxed)) {
            cell.store(level.to_bits(), Ordering::Relaxed);
        }
    }
    pub fn take(cell: &AtomicU32) -> f32 {
        f32::from_bits(cell.swap(0, Ordering::Relaxed))
    }
}

/// A wait for both sides, so that this way arrives together with a later one.
pub(crate) struct Line {
    l: Delay,
    r: Delay,
    pub len: usize,
}
impl Line {
    fn new(len: usize) -> Option<Line> {
        (len > 0).then(|| Line { l: Delay::new(len), r: Delay::new(len), len })
    }
    #[inline]
    pub fn run(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (a, b) in left.iter_mut().zip(right.iter_mut()) {
            self.l.push(*a);
            self.r.push(*b);
            *a = self.l.read(self.len + 1);
            *b = self.r.read(self.len + 1);
        }
    }
    pub fn clear(&mut self) {
        self.l.clear();
        self.r.clear();
    }
}

pub(crate) struct ChanState {
    pub inst: Box<dyn Instrument>,
    /// Where each parameter is heading: the last value that was sent to the instrument or is gliding there.
    pub vals: Vec<f32>,
    pub volume_db: f32,
    pub pan: f32,
    pub mute: bool,
    pub strip: usize,
    /// The gains in use right now; they follow volume, pan and mute smoothly.
    pub gl: f32,
    pub gr: f32,
    /// 1 normally; runs to 0 before the channel is taken away or moved to another strip.
    pub gate: f32,
    pub gate_to: f32,
}

impl ChanState {
    /// The gains of both sides that volume, pan and mute ask for.
    pub fn target(&self) -> (f32, f32) {
        let g = if self.mute { 0.0 } else { fader(self.volume_db) };
        let (l, r) = balance(self.pan);
        (g * l, g * r)
    }
}

pub(crate) struct SlotState {
    pub fx: Box<dyn Effect>,
    pub vals: Vec<f32>,
    pub on: bool,
    pub mix: f32,
    /// The share of the effect in use right now. It follows `on` and `mix`, and runs to 0 before the slot goes.
    pub wet: f32,
    pub leaving: bool,
    pub listens: Option<usize>,
    /// Makes the sound it listens to wait until the sound it works on has come as far.
    pub key: Option<Line>,
    /// Makes the untouched sound wait as long as the effect needs, so both can be mixed.
    pub dry: Option<Line>,
    /// True once the effect has been cleared after falling silent.
    pub idle: bool,
}

pub(crate) struct SendState {
    pub to: usize,
    pub db: f32,
    pub gain: f32,
    pub line: Option<Line>,
}

pub(crate) struct StripState {
    /// What other strips play into this one; after the strip was worked, its own output.
    pub l: [f32; BLOCK],
    pub r: [f32; BLOCK],
    /// What channels and audio clips play straight into it.
    pub dl: [f32; BLOCK],
    pub dr: [f32; BLOCK],
    pub slots: Vec<SlotState>,
    pub sends: Vec<SendState>,
    pub out: Option<usize>,
    pub out_line: Option<Line>,
    pub in_line: Option<Line>,
    pub volume_db: f32,
    pub pan: f32,
    pub width: f32,
    pub mute: bool,
    pub gl: f32,
    pub gr: f32,
    pub w: f32,
    pub gate: f32,
    pub gate_to: f32,
}

impl StripState {
    pub fn target(&self) -> (f32, f32) {
        let g = if self.mute { 0.0 } else { fader(self.volume_db) };
        let (l, r) = balance(self.pan);
        (g * l, g * r)
    }
}

pub(crate) struct Setup {
    pub plan: Arc<Plan>,
    pub chans: Vec<ChanState>,
    pub strips: Vec<StripState>,
    pub meters: Arc<Meters>,
    /// For each channel and strip: its place in the plan before, if it lives on.
    pub chan_from: Vec<Option<usize>>,
    pub strip_from: Vec<Option<usize>>,
    /// For each strip, for each slot: is the effect of the plan before kept?
    pub slot_keep: Vec<Vec<bool>>,
    /// What has to fall silent in the old plan before the change, so that taking it away makes no click.
    pub fade_chans: Vec<usize>,
    pub fade_strips: Vec<usize>,
    pub fade_slots: Vec<(usize, usize)>,
    pub fade_audio: bool,
    /// The waits between strips change: the whole output dips for a moment.
    pub dip: bool,
}

fn same_sample(a: &Option<Arc<crate::sound::Sound>>, b: &Option<Arc<crate::sound::Sound>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => Arc::ptr_eq(x, y),
        _ => false,
    }
}

fn same_pack(a: &Option<Arc<crate::pack::Pack>>, b: &Option<Arc<crate::pack::Pack>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => Arc::ptr_eq(x, y),
        _ => false,
    }
}

impl Setup {
    pub fn build(plan: Arc<Plan>, prev: &Plan, rate: f32) -> Box<Setup> {
        let chan_from: Vec<Option<usize>> = plan
            .channels
            .iter()
            .map(|c| prev.channel(c.id).filter(|&j| prev.channels[j].unit.kind == c.unit.kind && same_sample(&prev.channels[j].sample, &c.sample) && same_pack(&prev.channels[j].pack, &c.pack)))
            .collect();
        let strip_from: Vec<Option<usize>> = plan.strips.iter().map(|s| prev.strip(s.id)).collect();
        let slot_keep: Vec<Vec<bool>> = plan
            .strips
            .iter()
            .zip(&strip_from)
            .map(|(s, from)| s.slots.iter().enumerate().map(|(k, slot)| from.is_some_and(|j| prev.strips[j].slots.get(k).is_some_and(|old| old.unit.kind == slot.unit.kind))).collect())
            .collect();

        let chans = plan
            .channels
            .iter()
            .zip(&chan_from)
            .map(|(c, from)| {
                let mut inst: Box<dyn Instrument> = match from {
                    Some(_) => Box::new(Nothing),
                    None => units::instrument_from(c.unit.kind, rate, c.sample.clone(), c.pack.clone()).unwrap_or_else(|| Box::new(Nothing)),
                };
                for (i, v) in c.params.iter().enumerate() {
                    inst.set(i, *v);
                }
                let mut state = ChanState { inst, vals: c.params.clone(), volume_db: c.volume_db, pan: c.pan, mute: c.mute, strip: c.strip, gl: 0.0, gr: 0.0, gate: 1.0, gate_to: 1.0 };
                // A new channel starts at its level: the first note of a song must not fade in.
                (state.gl, state.gr) = state.target();
                state
            })
            .collect();
        let strips = plan
            .strips
            .iter()
            .zip(&slot_keep)
            .zip(&strip_from)
            .map(|((s, keep), from)| StripState {
                l: [0.0; BLOCK],
                r: [0.0; BLOCK],
                dl: [0.0; BLOCK],
                dr: [0.0; BLOCK],
                slots: s
                    .slots
                    .iter()
                    .zip(keep)
                    .map(|(slot, keep)| {
                        let mut fx: Box<dyn Effect> = if *keep { Box::new(Nothing) } else { units::effect(slot.unit.kind, rate).unwrap_or_else(|| Box::new(Nothing)) };
                        for (i, v) in slot.params.iter().enumerate() {
                            fx.set(i, *v);
                        }
                        SlotState { fx, vals: slot.params.clone(), on: slot.on, mix: slot.mix, // On a strip that is new itself the effect is there from the first frame; on a strip that already
                        // sounds it comes in over a few milliseconds.
                        wet: if from.is_none() && slot.on { slot.mix } else { 0.0 },
                        leaving: false, listens: slot.listens, key: Line::new(slot.key_delay), dry: Line::new(slot.latency), idle: true }
                    })
                    .collect(),
                sends: s.sends.iter().map(|x| SendState { to: x.to, db: x.db, gain: fader(x.db), line: Line::new(x.delay) }).collect(),
                out: s.out,
                out_line: Line::new(s.out_delay),
                in_line: Line::new(s.in_delay),
                volume_db: s.volume_db,
                pan: s.pan,
                width: s.width,
                mute: s.mute,
                gl: 0.0,
                gr: 0.0,
                w: s.width,
                gate: 1.0,
                gate_to: 1.0,
            })
            .map(|mut s: StripState| {
                (s.gl, s.gr) = s.target();
                s
            })
            .collect();

        // What must be silent before the old plan is let go.
        let id_of = |p: &Plan, i: usize| p.strips[i].id;
        let mut fade_chans = Vec::new();
        for (j, old) in prev.channels.iter().enumerate() {
            match chan_from.iter().position(|f| *f == Some(j)) {
                Some(i) if id_of(&plan, plan.channels[i].strip) == id_of(prev, old.strip) => {}
                _ => fade_chans.push(j),
            }
        }
        let (mut fade_strips, mut fade_slots, mut dip) = (Vec::new(), Vec::new(), plan.latency != prev.latency);
        for (j, old) in prev.strips.iter().enumerate() {
            let Some(i) = strip_from.iter().position(|f| *f == Some(j)) else {
                fade_strips.push(j);
                continue;
            };
            let new = &plan.strips[i];
            let ways = |p: &Plan, s: &crate::plan::StripPlan| (s.out.map(|o| id_of(p, o)), s.sends.iter().map(|x| id_of(p, x.to)).collect::<Vec<_>>());
            let ears = |p: &Plan, s: &crate::plan::StripPlan| s.slots.iter().map(|x| x.listens.map(|k| id_of(p, k))).collect::<Vec<_>>();
            if ways(&plan, new) != ways(prev, old) || ears(&plan, new) != ears(prev, old) {
                fade_strips.push(j);
            }
            let waits = |s: &crate::plan::StripPlan| (s.in_delay, s.out_delay, s.sends.iter().map(|x| x.delay).collect::<Vec<_>>(), s.slots.iter().map(|x| x.key_delay).collect::<Vec<_>>());
            dip |= waits(new) != waits(old);
            for k in 0..old.slots.len() {
                if !slot_keep[i].get(k).copied().unwrap_or(false) {
                    fade_slots.push((j, k));
                }
            }
        }
        let same_audio = plan.audio.len() == prev.audio.len()
            && plan.audio.iter().zip(&prev.audio).all(|(a, b)| a.start == b.start && a.end == b.end && a.offset == b.offset && a.gain == b.gain && a.strip == b.strip && Arc::ptr_eq(&a.sound, &b.sound) && a.fade_in == b.fade_in && a.fade_out == b.fade_out);

        let meters = Arc::new(Meters::new(plan.strips.len(), plan.channels.len()));
        Box::new(Setup { plan, chans, strips, meters, chan_from, strip_from, slot_keep, fade_chans, fade_strips, fade_slots, fade_audio: !same_audio, dip })
    }
}
