//! From a project to what plays when. `compile` runs off the sound thread, as often as the person edits; the
//! result is never changed again, so the sound thread can read it without asking anybody.
mod auto;
mod graph;
mod notes;

use crate::model::{Project, Ticks, PPQ};
use crate::sound::{Bank, Sound};
use crate::units::catalog;
use crate::units::spec::{Param, Unit};
use std::sync::Arc;

pub use auto::bend;

/// One note of the song or of a pattern, with the frame it starts on and the frame it is let go.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Ev {
    pub frame: u64,
    pub off: u64,
    pub chan: u16,
    pub key: u8,
    pub glide: bool,
    pub vel: f32,
    pub pan: f32,
}

#[derive(Debug, Clone)]
pub(crate) struct ChanPlan {
    pub id: u32,
    pub unit: &'static Unit,
    /// A value for every parameter of the unit, in the catalog's order.
    pub params: Vec<f32>,
    pub volume_db: f32,
    pub pan: f32,
    /// Muted by its own switch or by another channel's solo.
    pub mute: bool,
    pub strip: usize,
    pub root: u8,
    pub choke: u32,
    pub hole: bool,
    pub sample: Option<Arc<Sound>>,
    /// The recordings `multi` plays.
    pub pack: Option<Arc<crate::pack::Pack>>,
}

#[derive(Debug, Clone)]
pub(crate) struct SlotPlan {
    /// Its place among the project's slots of this strip: targets name slots by it.
    pub index: usize,
    pub unit: &'static Unit,
    pub params: Vec<f32>,
    pub on: bool,
    pub mix: f32,
    pub listens: Option<usize>,
    pub latency: usize,
    /// How long the sound it listens to waits, so that it arrives together with the sound it works on.
    pub key_delay: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SendPlan {
    pub to: usize,
    pub db: f32,
    /// Frames this way has to wait so that it arrives together with the latest way into the same strip.
    pub delay: usize,
}

#[derive(Debug, Clone)]
pub(crate) struct StripPlan {
    pub id: u32,
    pub volume_db: f32,
    pub pan: f32,
    pub width: f32,
    pub mute: bool,
    pub slots: Vec<SlotPlan>,
    pub sends: Vec<SendPlan>,
    /// Where it plays into; the master has none.
    pub out: Option<usize>,
    pub out_delay: usize,
    /// The wait for channels and audio clips that play straight into this strip.
    pub in_delay: usize,
}

#[derive(Debug, Clone)]
pub(crate) struct PatPlan {
    pub id: u32,
    pub frames: u64,
    pub events: Vec<Ev>,
}

#[derive(Debug, Clone)]
pub(crate) struct AudioClip {
    pub start: u64,
    pub end: u64,
    pub sound: Arc<Sound>,
    /// Where in the sound the clip starts, and how far the sound moves for each frame of the song.
    pub offset: f64,
    pub step: f64,
    pub gain: f32,
    pub strip: usize,
    pub fade_in: u64,
    pub fade_out: u64,
}

/// A place a value can be sent to while the music plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Loc {
    ChanVolume(usize),
    ChanPan(usize),
    ChanParam(usize, usize),
    StripVolume(usize),
    StripPan(usize),
    StripWidth(usize),
    /// Strip, then the slot's place in the plan (not in the project).
    SlotMix(usize, usize),
    SlotParam(usize, usize, usize),
}

/// What is known about the value at a `Loc`.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Range {
    Fixed(f32, f32),
    Of(&'static Param),
}
impl Range {
    pub fn clean(&self, v: f32) -> f32 {
        match self {
            Range::Fixed(lo, hi) => if v.is_finite() { v.clamp(*lo, *hi) } else { *lo },
            Range::Of(p) => p.clean(v),
        }
    }
    pub fn at(&self, unit: f32) -> f32 {
        match self {
            Range::Fixed(lo, hi) => lo + (hi - lo) * unit.clamp(0.0, 1.0),
            Range::Of(p) => p.at(unit),
        }
    }
    /// A choice or a whole number jumps; everything else glides.
    pub fn whole(&self) -> bool {
        matches!(self, Range::Of(p) if p.whole)
    }
}

/// Everything the sound thread needs to play a project at one sample rate.
#[derive(Debug, Clone)]
pub struct Plan {
    /// What could not be played and was left out, in words for the person.
    pub notes: Vec<String>,
    pub rate: f32,
    pub bpm: f64,
    pub beats_per_bar: u32,
    /// Where the last clip of the song ends.
    pub length: Ticks,
    /// Frames that the master's own effects hold the sound back (a limiter looks ahead). `render` cuts them off.
    pub latency: usize,
    /// The notes of the song's key, one bit for each of the twelve (bit 0 is C). All twelve when it has none.
    pub key: u16,
    /// Frames in one tick.
    pub(crate) fpt: f64,
    pub(crate) channels: Vec<ChanPlan>,
    pub(crate) strips: Vec<StripPlan>,
    /// The strips in the order they are worked: every strip after all that play into it or that it listens to.
    pub(crate) order: Vec<usize>,
    pub(crate) song: Vec<Ev>,
    pub(crate) patterns: Vec<PatPlan>,
    pub(crate) audio: Vec<AudioClip>,
    pub(crate) autos: Vec<auto::Lane>,
    /// For each channel and each strip of the project, in its order: the place in this plan, if it is played.
    pub(crate) chan_at: Vec<Option<usize>>,
    pub(crate) strip_at: Vec<Option<usize>>,
}

impl Plan {
    /// The frame a tick falls on. Clips, loops and seeks all use this one rounding, so they meet exactly.
    pub fn frame_of(&self, tick: f64) -> u64 {
        (tick.max(0.0) * self.fpt).round() as u64
    }
    pub fn tick_of(&self, frame: u64) -> f64 {
        frame as f64 / self.fpt
    }
    /// The length of the song in frames.
    pub fn frames(&self) -> u64 {
        self.frame_of(self.length as f64)
    }
    pub fn channel_ids(&self) -> Vec<u32> {
        self.channels.iter().map(|c| c.id).collect()
    }
    pub fn strip_ids(&self) -> Vec<u32> {
        self.strips.iter().map(|s| s.id).collect()
    }
    pub(crate) fn channel(&self, id: u32) -> Option<usize> {
        self.channels.iter().position(|c| c.id == id)
    }
    pub(crate) fn strip(&self, id: u32) -> Option<usize> {
        self.strips.iter().position(|s| s.id == id)
    }
    /// Where a target of the project lies in this plan, and what its value may be.
    pub(crate) fn find(&self, target: &crate::model::Target) -> Option<(Loc, Range)> {
        use crate::model::Target;
        let fixed = |name: &str| catalog::fixed(name).map(|(lo, hi, _)| Range::Fixed(lo, hi));
        match target {
            Target::Channel { id, param } => {
                let c = self.channel(*id)?;
                match param.as_str() {
                    catalog::VOLUME => Some((Loc::ChanVolume(c), fixed(param)?)),
                    catalog::PAN => Some((Loc::ChanPan(c), fixed(param)?)),
                    name => {
                        let unit = self.channels[c].unit;
                        let i = unit.params.iter().position(|p| p.id == name)?;
                        Some((Loc::ChanParam(c, i), Range::Of(&unit.params[i])))
                    }
                }
            }
            Target::Strip { id, param } => {
                let s = self.strip(*id)?;
                match param.as_str() {
                    catalog::VOLUME => Some((Loc::StripVolume(s), fixed(param)?)),
                    catalog::PAN => Some((Loc::StripPan(s), fixed(param)?)),
                    catalog::WIDTH => Some((Loc::StripWidth(s), fixed(param)?)),
                    _ => None,
                }
            }
            Target::Slot { strip, slot, param } => {
                let s = self.strip(*strip)?;
                let k = self.strips[s].slots.iter().position(|x| x.index == *slot)?;
                if param == catalog::MIX {
                    return Some((Loc::SlotMix(s, k), fixed(param)?));
                }
                let unit = self.strips[s].slots[k].unit;
                let i = unit.params.iter().position(|p| p.id == param.as_str())?;
                Some((Loc::SlotParam(s, k, i), Range::Of(&unit.params[i])))
            }
        }
    }
    /// The value the project itself gives a place, before any automation.
    pub(crate) fn base(&self, loc: Loc) -> f32 {
        match loc {
            Loc::ChanVolume(c) => self.channels[c].volume_db,
            Loc::ChanPan(c) => self.channels[c].pan,
            Loc::ChanParam(c, i) => self.channels[c].params[i],
            Loc::StripVolume(s) => self.strips[s].volume_db,
            Loc::StripPan(s) => self.strips[s].pan,
            Loc::StripWidth(s) => self.strips[s].width,
            Loc::SlotMix(s, k) => self.strips[s].slots[k].mix,
            Loc::SlotParam(s, k, i) => self.strips[s].slots[k].params[i],
        }
    }
}

/// The values of a unit in the catalog's order: what the project says, else the default, always inside the range.
fn values(unit: &Unit, given: &crate::model::Params) -> Vec<f32> {
    unit.params.iter().map(|p| p.clean(given.get(p.id).copied().unwrap_or(p.default))).collect()
}

fn finite(v: f32, lo: f32, hi: f32, or: f32) -> f32 {
    if v.is_finite() { v.clamp(lo, hi) } else { or }
}

/// Never fails: what cannot be played is left out and listed in `Plan::notes`.
pub fn compile(p: &Project, bank: &Bank, rate: f32) -> Plan {
    // Packs of recordings that no song plays any more give their memory back; those of this project are fetched below.
    crate::pack::release_unused(crate::pack::IDLE);
    let mut notes = Vec::new();
    let rate = if rate.is_finite() { rate.clamp(8_000.0, 384_000.0) } else { 48_000.0 };
    let bpm = if p.bpm.is_finite() { p.bpm.clamp(40.0, 300.0) } else { 120.0 };
    if bpm != p.bpm {
        notes.push(format!("tempo {} is outside 40 to 300; playing at {bpm}", p.bpm));
    }
    let fpt = rate as f64 * 60.0 / (bpm * PPQ as f64);

    let (mut strips, lost) = graph::strips(p, rate, &mut notes);
    let strip_of = |id: u32| strips.iter().position(|s| s.id == id);

    // Channels. One that is soloed silences all that are not.
    let any_solo = p.channels.iter().any(|c| c.solo);
    let mut channels: Vec<ChanPlan> = Vec::new();
    let mut chan_at = Vec::new();
    for c in &p.channels {
        chan_at.push(None);
        if channels.iter().any(|x| x.id == c.id) {
            notes.push(format!("channel \"{}\": its id {} is taken twice; the second one is left out", c.name, c.id));
            continue;
        }
        let Some(unit) = catalog::unit(&c.instrument.kind).filter(|u| u.group == "instrument") else {
            notes.push(format!("channel \"{}\": there is no instrument \"{}\"; left out", c.name, c.instrument.kind));
            continue;
        };
        let sample = c.instrument.sample.and_then(|id| {
            let found = bank.get(id).cloned();
            if found.is_none() {
                notes.push(format!("channel \"{}\": sample {id} is missing; it stays silent", c.name));
            }
            found
        });
        let pack = c.instrument.pack.as_deref().and_then(|id| match crate::pack::fetch(id) {
            Ok(pack) => Some(pack),
            Err(why) => {
                notes.push(format!("channel \"{}\": the pack of recordings \"{id}\" {why}; it stays silent", c.name));
                None
            }
        });
        let strip = strip_of(c.strip).unwrap_or_else(|| {
            notes.push(format!("channel \"{}\": strip {} does not exist; it plays into the master", c.name, c.strip));
            0
        });
        if let Some(last) = chan_at.last_mut() {
            *last = Some(channels.len());
        }
        channels.push(ChanPlan {
            id: c.id,
            unit,
            params: values(unit, &c.instrument.params),
            volume_db: finite(c.volume_db, -60.0, 12.0, 0.0),
            pan: finite(c.pan, -1.0, 1.0, 0.0),
            mute: c.mute || (any_solo && !c.solo),
            strip,
            root: c.root.min(127),
            choke: c.choke,
            hole: c.hole,
            sample,
            pack,
        });
    }
    if channels.len() > u16::MAX as usize {
        notes.push("more than 65535 channels; the rest is left out".to_string());
        channels.truncate(u16::MAX as usize);
        chan_at.iter_mut().for_each(|x| *x = x.filter(|&i| i < u16::MAX as usize));
    }

    let mut plan = Plan {
        notes: Vec::new(),
        rate,
        bpm,
        beats_per_bar: p.beats_per_bar.clamp(1, 16),
        length: 0,
        latency: 0,
        key: p.key.map_or(0xFFF, |k| crate::dsp::pitch::key_notes(k.root, k.scale)),
        fpt,
        channels,
        strips: Vec::new(),
        order: Vec::new(),
        song: Vec::new(),
        patterns: Vec::new(),
        audio: Vec::new(),
        autos: Vec::new(),
        chan_at,
        strip_at: (0..p.mixer.len()).map(|i| lost.iter().position(|f| *f == Some(i))).collect(),
    };
    plan.order = graph::route(p, &mut strips, &lost, &mut notes);
    plan.latency = graph::delays(&mut strips, &plan.order);
    plan.strips = strips;

    let swing = finite(p.swing, 0.0, 1.0, 0.0) as f64;
    notes::song(p, &mut plan, swing, &mut notes);
    notes::patterns(p, &mut plan, swing, &mut notes);
    notes::audio(p, bank, &mut plan, &mut notes);
    auto::lanes(p, &mut plan, &mut notes);
    plan.length = p.playlist.clips.iter().map(|c| c.at.saturating_add(c.len)).max().unwrap_or(0);
    plan.notes = notes;
    plan
}
