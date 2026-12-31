//! A new plan takes over: what lives on is carried, what is gone fades first.
use super::engine::{Engine, Glide};
use super::setup::Setup;
use super::Trash;
use crate::plan::Loc;
use std::sync::atomic::Ordering;

impl Engine {
    /// A new plan has come. What it takes away is faded first; if it takes nothing away it is used at once.
    pub(super) fn take(&mut self, setup: Box<Setup>) {
        let cur = &mut *self.cur;
        let mut any = false;
        if !self.fresh {
            for &j in &setup.fade_chans {
                if let Some(c) = cur.chans.get_mut(j) {
                    c.gate_to = 0.0;
                    any = true;
                }
            }
            for &j in &setup.fade_strips {
                if let Some(s) = cur.strips.get_mut(j) {
                    s.gate_to = 0.0;
                    any = true;
                }
            }
            for &(j, k) in &setup.fade_slots {
                if let Some(slot) = cur.strips.get_mut(j).and_then(|s| s.slots.get_mut(k)) {
                    slot.leaving = true;
                    any |= slot.wet > 0.0;
                }
            }
            if setup.fade_audio && self.seq.playing && !cur.plan.audio.is_empty() {
                self.audio_gate_to = 0.0;
                any = true;
            }
            if setup.dip {
                self.out_gate_to = 0.0;
                any = true;
            }
        }
        self.next = Some(setup);
        self.wait = if any { self.fade + 1 } else { 0 };
        if !any {
            self.swap();
        }
    }

    pub(super) fn swap(&mut self) {
        let Some(mut new) = self.next.take() else { return };
        self.fresh = false;
        // Values on their way arrive now: their places are counted in the old plan.
        while let Some(g) = self.glides.pop() {
            self.send(g.loc, g.to);
        }
        // Holds too are counted in the old plan. A hand that still holds says so again within a second.
        self.grips = [None; super::engine::GRIPS];
        let old = &mut *self.cur;
        let fade = self.fade;
        let mut starts: [Option<(Loc, f32, f32)>; 64] = [None; 64];
        let mut n_starts = 0;
        let mut later = |loc: Loc, from: f32, to: f32, whole: bool| -> bool {
            if whole || n_starts == 64 {
                return false;
            }
            starts[n_starts] = Some((loc, from, to));
            n_starts += 1;
            true
        };
        let Setup { plan, chans, strips, chan_from, strip_from, slot_keep, .. } = &mut *new;
        for (i, from) in chan_from.iter().enumerate() {
            let Some(c) = from.and_then(|j| old.chans.get_mut(j)) else { continue };
            std::mem::swap(&mut chans[i], c);
            let (c, p) = (&mut chans[i], &plan.channels[i]);
            (c.volume_db, c.pan, c.mute, c.strip, c.gate_to) = (p.volume_db, p.pan, p.mute, p.strip, 1.0);
            for (k, want) in p.params.iter().enumerate() {
                if c.vals.get(k).is_some_and(|have| have != want) {
                    if !later(Loc::ChanParam(i, k), c.vals[k], *want, p.unit.params[k].whole) {
                        c.inst.set(k, *want);
                    }
                    c.vals[k] = *want;
                }
            }
        }
        for (i, from) in strip_from.iter().enumerate() {
            let Some(o) = from.and_then(|j| old.strips.get_mut(j)) else { continue };
            let (s, p) = (&mut strips[i], &plan.strips[i]);
            (s.gl, s.gr, s.w, s.gate, s.gate_to) = (o.gl, o.gr, o.w, o.gate, 1.0);
            for (mine, theirs) in [(&mut s.in_line, &mut o.in_line), (&mut s.out_line, &mut o.out_line)] {
                if let (Some(a), Some(b)) = (mine.as_mut(), theirs.as_mut()) {
                    if a.len == b.len {
                        std::mem::swap(a, b);
                    }
                }
            }
            for (send, was) in s.sends.iter_mut().zip(o.sends.iter_mut()) {
                if plan.strips[send.to].id == old.plan.strips.get(was.to).map(|x| x.id).unwrap_or(u32::MAX) {
                    send.gain = was.gain;
                    if let (Some(a), Some(b)) = (send.line.as_mut(), was.line.as_mut()) {
                        if a.len == b.len {
                            std::mem::swap(a, b);
                        }
                    }
                }
            }
            for (k, slot) in s.slots.iter_mut().enumerate() {
                let Some(was) = o.slots.get_mut(k).filter(|_| slot_keep[i][k]) else { continue };
                std::mem::swap(slot, was);
                // The line its key waits in belongs to the new wiring: which strip it listens to, and how late
                // that one is, may have changed while the effect stayed. The old line goes away with the old setup.
                let same = match (&slot.key, &was.key) {
                    (Some(a), Some(b)) => a.len == b.len,
                    (None, None) => true,
                    _ => false,
                };
                if !same {
                    std::mem::swap(&mut slot.key, &mut was.key);
                }
                let sp = &p.slots[k];
                (slot.on, slot.mix, slot.listens, slot.leaving) = (sp.on, sp.mix, sp.listens, false);
                for (x, want) in sp.params.iter().enumerate() {
                    if slot.vals.get(x).is_some_and(|have| have != want) {
                        if !later(Loc::SlotParam(i, k, x), slot.vals[x], *want, sp.unit.params[x].whole) {
                            slot.fx.set(x, *want);
                        }
                        slot.vals[x] = *want;
                    }
                }
            }
        }
        // The place in the song and the notes that are held move over to the new plan's tempo and channels.
        let scale = plan.fpt / old.plan.fpt;
        self.seq.rescale(scale, chan_from);
        self.shared.latency.store(plan.latency as u32, Ordering::Relaxed);
        std::mem::swap(&mut self.cur, &mut new);
        self.discard(Trash::Setup(new));
        for (loc, from, to) in starts.iter().take(n_starts).flatten().copied() {
            self.glides.push(Glide { loc, cur: from, to, left: fade * 4 });
        }
        self.seq.settle(&self.cur.plan);
        if !self.stopping {
            self.out_gate_to = 1.0;
        }
        self.audio_gate_to = 1.0;
    }
}
