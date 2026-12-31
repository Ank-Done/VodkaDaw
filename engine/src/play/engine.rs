//! The half that lives on the sound thread. Nothing in this file or below it may ask for memory, take a lock,
//! touch a file or write a log: a sound card does not wait.
use super::ring::{Rx, Tx};
use super::seq::Seq;
use super::setup::Setup;
use super::{Cmd, Shared, Transport, Trash};
use crate::dsp::{Ctx, BLOCK};
use crate::plan::Loc;
use crate::sound::Sound;
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// A value on its way: parameters do not jump when a knob is turned, they walk there in 20 ms.
#[derive(Clone, Copy)]
pub(super) struct Glide {
    pub loc: Loc,
    pub cur: f32,
    pub to: f32,
    pub left: usize,
}

/// A knob that a hand holds, or that a hand just let go of. While it is held its automation leaves it alone;
/// after that the automation glides to its own value instead of jumping there.
#[derive(Clone, Copy)]
pub(super) struct Grip {
    pub loc: Loc,
    /// Frames until a hold ends by itself, or until a landing is over.
    pub left: usize,
    pub glide: bool,
    pub held: bool,
}
/// As many knobs as hands and controllers can hold at once.
pub(super) const GRIPS: usize = 8;

/// The sound that is played beside everything, for listening to a file before using it.
#[derive(Default)]
pub(super) struct Audition {
    pub sound: Option<Arc<Sound>>,
    pub pos: f64,
    pub step: f64,
    pub gain: f32,
    /// A change that waits until the sound before it has faded.
    pub next: Option<Option<Arc<Sound>>>,
}

#[derive(Default)]
pub(super) struct Click {
    pub phase: f32,
    pub step: f32,
    pub env: f32,
}

pub struct Engine {
    pub(super) rate: f32,
    rx: Rx<Cmd>,
    pub(super) trash: Tx<Trash>,
    pub(super) shared: Arc<Shared>,
    pub(super) cur: Box<Setup>,
    /// A plan that waits for the old one's leftovers to fade.
    pub(super) next: Option<Box<Setup>>,
    pub(super) wait: usize,
    /// True until the first plan has come: then there is nothing that could click.
    pub(super) fresh: bool,
    pub(super) seq: Seq,
    pub(super) glides: Vec<Glide>,
    pub(super) grips: [Option<Grip>; GRIPS],
    pub(super) ctx: Ctx,
    /// Frames made since the start. Blocks are cut on this clock, not on the caller's buffers, so the same
    /// commands give the same samples whatever buffer sizes the sound card asks for.
    clock: u64,
    /// Frames of 5 ms: the length of every fade that hides a change.
    pub(super) fade: usize,
    pub(super) out_gate: f32,
    pub(super) out_gate_to: f32,
    pub(super) stopping: bool,
    pub(super) audio_gate: f32,
    pub(super) audio_gate_to: f32,
    /// Audio clips at the place the player just left, fading out: (frame, frames left).
    pub(super) ghost: Option<(u64, usize)>,
    pub(super) audition: Audition,
    pub(super) click: Click,
    pub(super) guard: f32,
    load: f32,
    pub(super) voices: u32,
    pub(super) a: [f32; BLOCK],
    pub(super) b: [f32; BLOCK],
    pub(super) c: [f32; BLOCK],
    pub(super) d: [f32; BLOCK],
    /// Frames that are made but not yet given out (see `fill`), and how many of them.
    carry: [f32; BLOCK * 2],
    carried: usize,
    /// A place in the song where play pauses by itself: an export ends exactly there.
    until: Option<u64>,
}

impl Grip {
    /// The hand is gone. A value that glides gets four glides' time to come back to its line (the line may move
    /// meanwhile, and each block walks a part of what is left); a choice from a list jumps at once.
    fn let_go(self, fade: usize) -> Option<Grip> {
        self.glide.then_some(Grip { left: fade * 16, held: false, ..self })
    }
}

impl Engine {
    pub(super) fn new(rate: f32, rx: Rx<Cmd>, trash: Tx<Trash>, shared: Arc<Shared>, first: Box<Setup>) -> Engine {
        Engine {
            rate,
            rx,
            trash,
            shared,
            cur: first,
            next: None,
            wait: 0,
            fresh: true,
            seq: Seq::new(),
            glides: Vec::with_capacity(512),
            grips: [None; GRIPS],
            ctx: Ctx::new(rate),
            clock: 0,
            fade: ((rate * 0.005) as usize).max(8),
            out_gate: 1.0,
            out_gate_to: 1.0,
            stopping: false,
            audio_gate: 1.0,
            audio_gate_to: 1.0,
            ghost: None,
            audition: Audition::default(),
            click: Click::default(),
            guard: 1.0,
            load: 0.0,
            voices: 0,
            a: [0.0; BLOCK],
            b: [0.0; BLOCK],
            c: [0.0; BLOCK],
            d: [0.0; BLOCK],
            carry: [0.0; BLOCK * 2],
            carried: 0,
            until: None,
        }
    }

    /// Fills a buffer of any length with stereo sound, left and right in turn.
    /// Makes the next frames, two numbers each (left, right).
    ///
    /// The engine works in blocks of its own, cut on its own clock and at the notes, never at the end of the
    /// caller's buffer: a block that does not fit is finished anyway and its rest is kept for the next call. So the
    /// same song gives the same samples whatever buffer sizes the sound card asks for, and an export is the live
    /// sound, sample for sample.
    pub fn fill(&mut self, out: &mut [f32]) {
        let started = std::time::Instant::now();
        self.commands();
        let frames = out.len() / 2;
        let mut done = self.carried.min(frames);
        out[..done * 2].copy_from_slice(&self.carry[..done * 2]);
        self.carry.copy_within(done * 2..self.carried * 2, 0);
        self.carried -= done;
        let mut block = [0f32; BLOCK * 2];
        while done < frames {
            let n = self.chunk(&mut block);
            let fits = n.min(frames - done);
            out[done * 2..(done + fits) * 2].copy_from_slice(&block[..fits * 2]);
            self.carried = n - fits;
            self.carry[..self.carried * 2].copy_from_slice(&block[fits * 2..n * 2]);
            done += fits;
        }
        if let Some(odd) = out.get_mut(frames * 2) {
            *odd = 0.0;
        }
        if frames > 0 {
            let share = started.elapsed().as_secs_f32() * self.rate / frames as f32;
            self.load += (share - self.load) * 0.1;
            self.shared.load.store(self.load.to_bits(), Ordering::Relaxed);
        }
        self.shared.at.store(self.cur.plan.tick_of(self.seq.pos).to_bits(), Ordering::Relaxed);
        self.shared.playing.store(self.seq.playing, Ordering::Relaxed);
        let counting = self.seq.count.map_or(0.0, |(_, left)| left as f64 / self.cur.plan.fpt.max(1e-9));
        self.shared.count.store(counting.to_bits(), Ordering::Relaxed);
        self.shared.voices.store(self.voices, Ordering::Relaxed);
    }
    /// Lets play pause by itself when it reaches this frame of the song.
    pub(crate) fn pause_at(&mut self, frame: Option<u64>) {
        self.until = frame;
    }
    /// Makes one block into the start of `out` and says how many frames it has.
    fn chunk(&mut self, out: &mut [f32]) -> usize {
        if self.next.is_some() && self.wait == 0 {
            self.swap();
            self.commands();
        }
        let mut n = BLOCK - (self.clock % BLOCK as u64) as usize;
        if self.next.is_some() {
            n = n.min(self.wait);
        }
        if let (true, Some(end)) = (self.seq.playing, self.until) {
            if self.seq.pos >= end {
                self.transport(Transport::Pause);
            } else {
                n = n.min((end - self.seq.pos) as usize);
            }
        }
        if self.seq.playing {
            n = self.sequence(n);
        } else if let Some((_, left)) = self.seq.count {
            // The block ends where the count ends, so that play begins on the frame of beat one.
            n = n.min(left.max(1) as usize);
        }
        self.automate(n);
        self.render(n, out);
        self.clock += n as u64;
        if self.seq.playing {
            self.seq.pos += n as u64;
        }
        if let Some((all, left)) = self.seq.count {
            let left = left.saturating_sub(n as u64);
            self.seq.count = Some((all, left));
            if left == 0 {
                self.transport(Transport::Play);
            }
        }
        if self.next.is_some() {
            self.wait -= n;
        }
        n
    }
    fn commands(&mut self) {
        // While a plan waits for its turn, what was sent after it waits too: it may speak of the new plan.
        while self.next.is_none() {
            let Some(cmd) = self.rx.pop() else { break };
            match cmd {
                Cmd::Plan(setup) => self.take(setup),
                Cmd::Set(loc, value, glide) => self.apply(loc, value, glide),
                Cmd::Hold(loc, on, glide) => self.hold(loc, on, glide),
                Cmd::Transport(t) => self.transport(t),
                Cmd::Note(channel, key, vel) => {
                    if let Some(c) = self.cur.plan.channel(channel) {
                        if vel > 0.0 { self.note_on(c, key, vel, 0.0, false) } else { self.cur.chans[c].inst.note_off(key) }
                    }
                }
                Cmd::Audition(sound) => {
                    if self.audition.sound.is_none() {
                        self.audition_start(sound);
                    } else if let Some(Some(waiting)) = self.audition.next.replace(sound) {
                        self.discard(Trash::Sound(waiting));
                    }
                }
            }
        }
    }

    pub(super) fn audition_start(&mut self, sound: Option<Arc<Sound>>) {
        self.audition.step = sound.as_ref().map(|s| s.rate as f64 / self.rate as f64).unwrap_or(1.0);
        self.audition.pos = 0.0;
        self.audition.gain = 1.0;
        if let Some(old) = std::mem::replace(&mut self.audition.sound, sound) {
            self.discard(Trash::Sound(old));
        }
    }

    /// Hands something back to be freed on the other side. If that side never listens and the queue is full,
    /// the thing is leaked: better a little lost memory than a free on the sound thread.
    pub(super) fn discard(&mut self, trash: Trash) {
        if let Err(trash) = self.trash.push(trash) {
            std::mem::forget(trash);
        }
    }

    /// Sends a value to its place. With `glide` it walks there in 20 ms.
    pub(super) fn apply(&mut self, loc: Loc, value: f32, glide: bool) {
        let s = &mut *self.cur;
        let from = match loc {
            Loc::ChanVolume(c) => return if let Some(x) = s.chans.get_mut(c) { x.volume_db = value },
            Loc::ChanPan(c) => return if let Some(x) = s.chans.get_mut(c) { x.pan = value },
            Loc::StripVolume(i) => return if let Some(x) = s.strips.get_mut(i) { x.volume_db = value },
            Loc::StripPan(i) => return if let Some(x) = s.strips.get_mut(i) { x.pan = value },
            Loc::StripWidth(i) => return if let Some(x) = s.strips.get_mut(i) { x.width = value },
            Loc::SlotMix(i, k) => return if let Some(x) = s.strips.get_mut(i).and_then(|x| x.slots.get_mut(k)) { x.mix = value },
            Loc::ChanParam(c, i) => s.chans.get_mut(c).and_then(|x| x.vals.get_mut(i)).map(|v| std::mem::replace(v, value)),
            Loc::SlotParam(i, k, x) => s.strips.get_mut(i).and_then(|s| s.slots.get_mut(k)).and_then(|s| s.vals.get_mut(x)).map(|v| std::mem::replace(v, value)),
        };
        let Some(from) = from else { return };
        let at = self.glides.iter().position(|g| g.loc == loc);
        let left = self.fade * 4;
        match (glide, at) {
            (true, Some(i)) => (self.glides[i].to, self.glides[i].left) = (value, left),
            (true, None) if self.glides.len() < self.glides.capacity() && from != value => self.glides.push(Glide { loc, cur: from, to: value, left }),
            (_, at) => {
                if let Some(i) = at {
                    self.glides.swap_remove(i);
                }
                self.send(loc, value);
            }
        }
    }

    /// A hand takes a knob or lets it go. A hold lasts two seconds unless it is said again. A ninth knob held at
    /// once is not held: its automation keeps writing it, as before there were holds.
    fn hold(&mut self, loc: Loc, on: bool, glide: bool) {
        let at = self.grips.iter().position(|g| g.is_some_and(|g| g.loc == loc));
        if on {
            if let Some(i) = at.or_else(|| self.grips.iter().position(|g| g.is_none())) {
                self.grips[i] = Some(Grip { loc, left: (self.rate * 2.0) as usize, glide, held: true });
            }
        } else if let Some(i) = at {
            self.grips[i] = self.grips[i].and_then(|g| g.let_go(self.fade));
        }
    }

    /// The value the place is heading for.
    fn aim(&self, loc: Loc) -> Option<f32> {
        let s = &*self.cur;
        match loc {
            Loc::ChanVolume(c) => s.chans.get(c).map(|x| x.volume_db),
            Loc::ChanPan(c) => s.chans.get(c).map(|x| x.pan),
            Loc::ChanParam(c, i) => s.chans.get(c).and_then(|x| x.vals.get(i)).copied(),
            Loc::StripVolume(i) => s.strips.get(i).map(|x| x.volume_db),
            Loc::StripPan(i) => s.strips.get(i).map(|x| x.pan),
            Loc::StripWidth(i) => s.strips.get(i).map(|x| x.width),
            Loc::SlotMix(i, k) => s.strips.get(i).and_then(|x| x.slots.get(k)).map(|x| x.mix),
            Loc::SlotParam(i, k, x) => s.strips.get(i).and_then(|s| s.slots.get(k)).and_then(|s| s.vals.get(x)).copied(),
        }
    }

    /// Gives a value to the unit itself.
    pub(super) fn send(&mut self, loc: Loc, value: f32) {
        match loc {
            Loc::ChanParam(c, i) => {
                if let Some(x) = self.cur.chans.get_mut(c) {
                    x.inst.set(i, value)
                }
            }
            Loc::SlotParam(i, k, x) => {
                if let Some(slot) = self.cur.strips.get_mut(i).and_then(|s| s.slots.get_mut(k)) {
                    slot.fx.set(x, value)
                }
            }
            _ => {}
        }
    }

    /// Automations and gliding values, once for each stretch.
    /// Puts every automated knob where its lane has it at the player's place. This is done while the song stands
    /// too, so a knob is already in its place when play is pressed after a seek.
    fn lanes(&mut self) {
        if self.seq.in_song() {
            let tick = self.cur.plan.tick_of(self.seq.pos);
            for i in 0..self.cur.plan.autos.len() {
                let lane = &self.cur.plan.autos[i];
                let (loc, value) = (lane.loc, lane.value(tick));
                // A knob in a hand is the hand's. One that was just let go is walked back to its line.
                let grip = self.grips.iter().flatten().find(|g| g.loc == loc).map(|g| g.held);
                if grip == Some(true) {
                    continue;
                }
                if self.aim(loc) != Some(value) {
                    self.apply(loc, value, grip.is_some());
                }
            }
        }
    }
    /// Play starts here: the faders stand at once where the automation has them at this place, instead of
    /// sliding there while the first note already sounds.
    pub(super) fn land(&mut self) {
        self.lanes();
        for c in &mut self.cur.chans {
            (c.gl, c.gr) = c.target();
        }
        for s in &mut self.cur.strips {
            (s.gl, s.gr) = s.target();
            s.w = s.width;
        }
    }
    fn automate(&mut self, n: usize) {
        self.lanes();
        for g in &mut self.grips {
            if let Some(grip) = g {
                grip.left = grip.left.saturating_sub(n);
                if grip.left == 0 {
                    // A hold that nobody said again is over, and ends as softly as one that was let go.
                    *g = if grip.held { grip.let_go(self.fade) } else { None };
                }
            }
        }
        let mut i = 0;
        while i < self.glides.len() {
            let mut g = self.glides[i];
            let step = n.min(g.left);
            g.cur += (g.to - g.cur) * step as f32 / g.left.max(1) as f32;
            g.left -= step;
            if g.left == 0 {
                g.cur = g.to;
                self.glides.swap_remove(i);
            } else {
                self.glides[i] = g;
                i += 1;
            }
            self.send(g.loc, g.cur);
        }
    }

    /// Silences every instrument and effect at once. Only called while nothing can be heard.
    pub(super) fn reset(&mut self) {
        let s = &mut *self.cur;
        for c in &mut s.chans {
            c.inst.reset();
        }
        for strip in &mut s.strips {
            for slot in &mut strip.slots {
                slot.fx.reset();
                for line in slot.dry.iter_mut().chain(slot.key.iter_mut()) {
                    line.clear();
                }
            }
            for line in strip.in_line.iter_mut().chain(strip.out_line.iter_mut()).chain(strip.sends.iter_mut().filter_map(|x| x.line.as_mut())) {
                line.clear();
            }
        }
        self.guard = 1.0;
        self.ghost = None;
        self.click.env = 0.0;
    }
}
