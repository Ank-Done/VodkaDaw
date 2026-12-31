//! Playing. `engine()` gives two halves: the `Engine` goes to the sound thread and only ever fills buffers; the
//! `Remote` stays with the program and tells it what to do. Between them run queues that never wait.
mod engine;
mod mix;
mod ring;
mod seq;
mod swap;
pub(crate) mod setup;

pub use engine::Engine;

use crate::model::{Target, Ticks};
use crate::plan::{Loc, Plan};
use crate::sound::Sound;
use serde::{Deserialize, Serialize};
use setup::{Meters, Setup};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    /// The playlist.
    Song,
    /// One pattern by its id, round and round.
    Pattern(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Transport {
    Play,
    /// Stops where it is. Notes are let go and ring out.
    Pause,
    /// Stops, goes back to the start and silences everything within 50 ms, tails included.
    Stop,
    Seek(Ticks),
    Mode(Mode),
    /// From and to, in song mode. `None` plays to the end of the song and stops there.
    Loop(Option<(Ticks, Ticks)>),
    Metronome(bool),
    /// Before a recording: this many bars of metronome while the music stands still, then play. It ticks whether
    /// the metronome is on or not. Play starts at once and ends the count; Pause and Stop end it without playing.
    CountIn(u32),
}

/// What the screens show while the music plays.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct State {
    /// The place in ticks: in the song, or in the pattern in pattern mode.
    pub at: f64,
    pub playing: bool,
    /// The share of real time the engine needed lately: 0.25 is a quarter of one processor core.
    pub load: f32,
    pub voices: u32,
    /// The highest level of each strip, left and right, since the last call: one entry for each strip of the
    /// project's mixer, in its order (0 for one that was left out).
    pub strips: Vec<[f32; 2]>,
    /// The same for each channel, in the project's order.
    pub channels: Vec<f32>,
    /// Frames that the sound comes late because of effects that look ahead.
    pub latency: u32,
    /// Ticks that are left of a count-in; 0 when none runs.
    #[serde(default)]
    pub count: f64,
}

pub(crate) struct Shared {
    at: AtomicU64,
    playing: AtomicBool,
    load: AtomicU32,
    voices: AtomicU32,
    latency: AtomicU32,
    count: AtomicU64,
}

pub(crate) enum Cmd {
    Plan(Box<Setup>),
    Set(Loc, f32, bool),
    /// A hand takes a knob (true) or lets it go. The last flag: the value glides, it is no choice from a list.
    Hold(Loc, bool, bool),
    Transport(Transport),
    Note(u32, u8, f32),
    Audition(Option<Arc<Sound>>),
}

/// What the sound thread no longer needs. It is freed on the other side.
pub(crate) enum Trash {
    Setup(Box<Setup>),
    Sound(Arc<Sound>),
}

pub struct Remote {
    rate: f32,
    tx: ring::Tx<Cmd>,
    trash: ring::Rx<Trash>,
    shared: Arc<Shared>,
    plan: Arc<Plan>,
    meters: Arc<Meters>,
    /// Commands that did not fit into the queue, in their order.
    late: VecDeque<Cmd>,
    /// The knobs that hands hold, and since when. A new plan forgets holds, so they are said again right behind it.
    held: Vec<(Target, std::time::Instant)>,
}

/// The two halves for one sample rate, 44100 to 192000.
pub fn engine(rate: f32) -> (Engine, Remote) {
    let rate = if rate.is_finite() { rate.clamp(8_000.0, 384_000.0) } else { 48_000.0 };
    crate::dsp::osc::tables();
    let empty = crate::model::Project {
        format: 1, name: String::new(), by: String::new(), bpm: 120.0, beats_per_bar: 4, swing: 0.0, key: None, channels: Vec::new(), patterns: Vec::new(),
        playlist: Default::default(), automations: Vec::new(), mixer: Vec::new(), markers: Vec::new(), samples: Vec::new(), game: Default::default(), sung: Vec::new(),
    };
    let mut plan = crate::plan::compile(&empty, &crate::sound::Bank::new(), rate);
    plan.notes.clear();
    let plan = Arc::new(plan);
    let first = Setup::build(plan.clone(), &plan, rate);
    let meters = first.meters.clone();
    let (tx, rx) = ring::ring(4096);
    let (back, trash) = ring::ring(1024);
    let shared = Arc::new(Shared { at: AtomicU64::new(0), playing: AtomicBool::new(false), load: AtomicU32::new(0), voices: AtomicU32::new(0), latency: AtomicU32::new(0), count: AtomicU64::new(0) });
    (Engine::new(rate, rx, back, shared.clone(), first), Remote { rate, tx, trash, shared, plan, meters, late: VecDeque::new(), held: Vec::new() })
}

impl Remote {
    fn send(&mut self, cmd: Cmd) {
        self.tidy();
        self.late.push_back(cmd);
        self.flush();
    }
    /// Sends what waits, in its order, as far as the queue has room.
    fn flush(&mut self) {
        while let Some(cmd) = self.late.pop_front() {
            if let Err(cmd) = self.tx.push(cmd) {
                self.late.push_front(cmd);
                break;
            }
        }
    }
    /// Frees what the sound thread handed back.
    fn tidy(&mut self) {
        while self.trash.pop().is_some() {}
    }

    /// The sample rate both halves were made for. A plan has to be compiled for the same rate.
    pub fn rate(&self) -> f32 {
        self.rate
    }
    /// The plan that was sent last.
    pub fn current(&self) -> &Arc<Plan> {
        &self.plan
    }

    /// Takes over without a click, also while playing: what still exists keeps sounding, what is gone fades
    /// within 5 ms, notes that are held end when they were to end.
    pub fn plan(&mut self, plan: Arc<Plan>) {
        let setup = Setup::build(plan.clone(), &self.plan, self.rate);
        self.meters = setup.meters.clone();
        self.plan = plan;
        self.send(Cmd::Plan(setup));
        // The sound thread counts its holds in the old plan and drops them with it. A hand that still holds must
        // not lose its knob to the line for the moment until it says so again: the hold follows the plan at once.
        self.held.retain(|(_, since)| since.elapsed().as_secs_f32() < 2.0);
        for i in 0..self.held.len() {
            if let Some((loc, range)) = self.plan.find(&self.held[i].0) {
                self.send(Cmd::Hold(loc, true, !range.whole()));
            }
        }
    }

    /// A real value, not 0 to 1. It glides there over 20 ms; a choice jumps. A value outside the range is
    /// brought inside, a target that does not exist is ignored.
    pub fn param(&mut self, target: &Target, value: f32) {
        if let Some((loc, range)) = self.plan.find(target) {
            self.send(Cmd::Set(loc, range.clean(value), !range.whole()));
        }
    }

    /// A hand takes a knob, or lets it go. While it is held, an automation does not write the knob: the hand is
    /// heard. When it is let go the automation takes over again, gliding there. A hold that is not said again
    /// ends by itself after two seconds, so a hand that never reports its release cannot hold for ever: whoever
    /// holds says so again at least once a second.
    pub fn hold(&mut self, target: &Target, on: bool) {
        self.held.retain(|(t, _)| t != target);
        if on {
            self.held.push((target.clone(), std::time::Instant::now()));
        }
        if let Some((loc, range)) = self.plan.find(target) {
            self.send(Cmd::Hold(loc, on, !range.whole()));
        }
    }

    pub fn transport(&mut self, t: Transport) {
        self.send(Cmd::Transport(t));
    }

    /// A note from a keyboard, beside the song. Velocity 0 ends it.
    pub fn note(&mut self, channel: u32, note: u8, velocity: f32) {
        let velocity = if velocity.is_finite() { velocity.clamp(0.0, 1.0) } else { 0.0 };
        self.send(Cmd::Note(channel, note.min(127), velocity));
    }

    /// Plays a sound once, beside everything and past the mixer. `None` stops it.
    pub fn audition(&mut self, sound: Option<Arc<Sound>>) {
        self.send(Cmd::Audition(sound));
    }

    /// Where the music is and how loud. The levels are the highest since the last call.
    pub fn state(&mut self) -> State {
        self.tidy();
        self.flush();
        let level = |cells: &[std::sync::atomic::AtomicU32], i: Option<usize>| i.and_then(|i| cells.get(i)).map(Meters::take).unwrap_or(0.0);
        State {
            at: f64::from_bits(self.shared.at.load(Ordering::Relaxed)),
            playing: self.shared.playing.load(Ordering::Relaxed),
            load: f32::from_bits(self.shared.load.load(Ordering::Relaxed)),
            voices: self.shared.voices.load(Ordering::Relaxed),
            strips: self.plan.strip_at.iter().map(|&i| i.and_then(|i| self.meters.strips.get(i)).map(|s| [Meters::take(&s[0]), Meters::take(&s[1])]).unwrap_or([0.0; 2])).collect(),
            channels: self.plan.chan_at.iter().map(|&i| level(&self.meters.chans, i)).collect(),
            latency: self.shared.latency.load(Ordering::Relaxed),
            count: f64::from_bits(self.shared.count.load(Ordering::Relaxed)),
        }
    }
}
