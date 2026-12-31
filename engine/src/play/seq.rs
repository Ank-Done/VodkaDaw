//! The clock and the sequencer: where the player stands, which notes start and end on which frame.
use super::engine::Engine;
use super::{Mode, Transport};
use crate::model::Ticks;
use crate::plan::{Ev, Plan};
use crate::units::NoteOn;

/// A note of the song that sounds, with the frame it is let go.
#[derive(Clone, Copy, Default)]
struct Held {
    chan: u16,
    key: u8,
    off: u64,
}

const HOLDS: usize = 256;

pub(super) struct Seq {
    pub playing: bool,
    /// Play was pressed while a stop was still fading: it starts as soon as that is done.
    pub play_soon: bool,
    mode: Mode,
    /// The pattern of pattern mode, as its place in the plan.
    pat: Option<usize>,
    /// The frame the player stands on, counted from the start of the song or of the pattern.
    pub pos: u64,
    /// The next note of the plan's list that has not started yet.
    cursor: usize,
    looped: Option<(Ticks, Ticks)>,
    pub metronome: bool,
    /// A count-in that runs: the frames it has in all, and those that are left.
    pub count: Option<(u64, u64)>,
    held: [Held; HOLDS],
    holds: usize,
}

impl Seq {
    pub fn new() -> Seq {
        Seq { playing: false, play_soon: false, mode: Mode::Song, pat: None, pos: 0, cursor: 0, looped: None, metronome: false, count: None, held: [Held::default(); HOLDS], holds: 0 }
    }
    pub fn in_song(&self) -> bool {
        self.mode == Mode::Song
    }
    fn events<'a>(&self, plan: &'a Plan) -> &'a [Ev] {
        match (self.mode, self.pat) {
            (Mode::Song, _) => &plan.song,
            (Mode::Pattern(_), Some(i)) => &plan.patterns[i].events,
            _ => &[],
        }
    }
    /// From where to where the player runs, and whether it starts over at the end.
    fn bounds(&self, plan: &Plan) -> Option<(u64, u64, bool)> {
        match (self.mode, self.pat) {
            (Mode::Song, _) => match self.looped.map(|(a, b)| (plan.frame_of(a as f64), plan.frame_of(b as f64))) {
                Some((a, b)) if b > a => Some((a, b, true)),
                _ => Some((0, plan.frames(), false)),
            },
            (Mode::Pattern(_), Some(i)) => Some((0, plan.patterns[i].frames, true)),
            _ => None,
        }
    }
    /// After a new plan, a seek or a change of mode: finds the pattern and the next note again.
    pub fn settle(&mut self, plan: &Plan) {
        self.pat = match self.mode {
            Mode::Pattern(id) => plan.patterns.iter().position(|p| p.id == id),
            Mode::Song => None,
        };
        if let (Mode::Pattern(_), Some(i)) = (self.mode, self.pat) {
            self.pos %= plan.patterns[i].frames.max(1);
        }
        let pos = self.pos;
        self.cursor = self.events(plan).partition_point(|e| e.frame < pos);
    }
    /// A new plan may have another tempo and other channels: the place and the held notes move with it.
    pub fn rescale(&mut self, scale: f64, chan_from: &[Option<usize>]) {
        if scale != 1.0 {
            self.pos = (self.pos as f64 * scale).round() as u64;
        }
        let mut i = 0;
        while i < self.holds {
            let h = &mut self.held[i];
            match chan_from.iter().position(|f| *f == Some(h.chan as usize)) {
                Some(now) => {
                    h.chan = now as u16;
                    if scale != 1.0 {
                        h.off = (h.off as f64 * scale).round() as u64;
                    }
                    i += 1;
                }
                // Its channel is gone, and the sound with it.
                None => {
                    self.holds -= 1;
                    self.held[i] = self.held[self.holds];
                }
            }
        }
    }
}

impl Engine {
    /// Starts and ends the notes that fall on this frame. Gives back how many frames may be made before the next
    /// thing happens: at most `n`, at least 1.
    pub(super) fn sequence(&mut self, n: usize) -> usize {
        let Some((lo, hi, wraps)) = self.seq.bounds(&self.cur.plan) else {
            self.transport(Transport::Pause);
            return n;
        };
        if self.seq.pos >= hi {
            self.release();
            self.leave();
            if !wraps {
                self.seq.playing = false;
                return n;
            }
            self.seq.pos = lo;
            self.seq.settle(&self.cur.plan);
            self.arrive();
        }
        let pos = self.seq.pos;
        let mut next = hi;
        let mut i = 0;
        while i < self.seq.holds {
            let h = self.seq.held[i];
            if h.off <= pos {
                if let Some(c) = self.cur.chans.get_mut(h.chan as usize) {
                    c.inst.note_off(h.key);
                }
                self.seq.holds -= 1;
                self.seq.held[i] = self.seq.held[self.seq.holds];
            } else {
                next = next.min(h.off);
                i += 1;
            }
        }
        while let Some(ev) = self.seq.events(&self.cur.plan).get(self.seq.cursor).copied() {
            if ev.frame > pos {
                next = next.min(ev.frame);
                break;
            }
            self.seq.cursor += 1;
            if ev.frame < pos || ev.chan as usize >= self.cur.chans.len() {
                continue;
            }
            self.note_on(ev.chan as usize, ev.key, ev.vel, ev.pan, ev.glide);
            if self.seq.holds == HOLDS {
                // More notes at once than anybody plays: the oldest is let go early.
                let h = self.seq.held[0];
                self.cur.chans[h.chan as usize].inst.note_off(h.key);
                self.seq.holds -= 1;
                self.seq.held[0] = self.seq.held[self.seq.holds];
            }
            self.seq.held[self.seq.holds] = Held { chan: ev.chan, key: ev.key, off: ev.off };
            self.seq.holds += 1;
            next = next.min(ev.off);
        }
        n.min((next.max(pos + 1) - pos) as usize)
    }

    /// Lets go of every note the song holds. Notes from the keyboard stay.
    fn release(&mut self) {
        for h in &self.seq.held[..self.seq.holds] {
            if let Some(c) = self.cur.chans.get_mut(h.chan as usize) {
                c.inst.note_off(h.key);
            }
        }
        self.seq.holds = 0;
    }

    /// The player leaves its place: audio clips that sound there fade out instead of breaking off.
    fn leave(&mut self) {
        if self.seq.playing && self.seq.in_song() && !self.cur.plan.audio.is_empty() {
            self.ghost = Some((self.seq.pos, self.fade));
        }
    }
    /// The player lands somewhere: a clip it lands in the middle of fades in, one that starts right here does not.
    fn arrive(&mut self) {
        let pos = self.seq.pos;
        let inside = self.seq.in_song() && self.cur.plan.audio.iter().any(|c| c.start < pos && pos < c.end);
        self.audio_gate = if inside { 0.0 } else { 1.0 };
        self.audio_gate_to = 1.0;
    }

    pub(super) fn note_on(&mut self, chan: usize, key: u8, vel: f32, pan: f32, glide: bool) {
        let s = &mut *self.cur;
        let Some(p) = s.plan.channels.get(chan) else { return };
        if p.choke != 0 {
            for (j, other) in s.chans.iter_mut().enumerate() {
                if j != chan && s.plan.channels[j].choke == p.choke {
                    other.inst.all_off(true);
                }
            }
        }
        s.chans[chan].inst.note_on(&NoteOn { key, vel, pan, glide, root: p.root });
    }

    pub(super) fn transport(&mut self, t: Transport) {
        match t {
            Transport::Play => {
                self.seq.count = None;
                if self.stopping {
                    self.seq.play_soon = true;
                } else if !self.seq.playing {
                    // At the end of the song, play starts over.
                    if let Some((lo, hi, _)) = self.seq.bounds(&self.cur.plan) {
                        if self.seq.pos >= hi {
                            self.seq.pos = lo;
                        }
                    }
                    self.seq.settle(&self.cur.plan);
                    self.seq.playing = true;
                    self.arrive();
                    self.land();
                }
            }
            Transport::Pause => {
                self.seq.count = None;
                self.seq.play_soon = false;
                if self.seq.playing {
                    self.release();
                    self.leave();
                    self.seq.playing = false;
                }
            }
            Transport::Stop => {
                self.seq.count = None;
                self.release();
                self.seq.playing = false;
                self.seq.play_soon = false;
                self.seq.pos = 0;
                self.seq.settle(&self.cur.plan);
                // The output fades in 5 ms; then everything is cleared (see `render`).
                self.stopping = true;
                self.out_gate_to = 0.0;
            }
            Transport::Seek(tick) => {
                self.release();
                self.leave();
                self.seq.pos = self.cur.plan.frame_of(tick as f64);
                self.seq.settle(&self.cur.plan);
                if self.seq.playing {
                    self.arrive();
                }
            }
            Transport::Mode(mode) => {
                if mode != self.seq.mode {
                    self.release();
                    self.leave();
                    self.seq.mode = mode;
                    self.seq.pos = 0;
                    self.seq.settle(&self.cur.plan);
                    if self.seq.playing {
                        self.arrive();
                    }
                }
            }
            Transport::Loop(range) => self.seq.looped = range,
            Transport::Metronome(on) => self.seq.metronome = on,
            Transport::CountIn(bars) => {
                if !self.seq.playing {
                    let beat = self.cur.plan.fpt * crate::model::PPQ as f64;
                    let all = (f64::from(bars.clamp(1, 4) * self.cur.plan.beats_per_bar.max(1)) * beat).round() as u64;
                    self.seq.count = Some((all, all));
                }
            }
        }
    }
}
