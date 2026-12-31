//! One stretch of sound: instruments into strips, strips through their effects into each other, the master out.
use super::engine::Engine;
use super::setup::{Meters, Setup, StripState};
use crate::dsp::delay::hermite;
use crate::dsp::{fader, TAU};
use crate::plan::Plan;

/// The level nothing leaves the engine above: just under full scale, so that rounding to 16 bit cannot pass it.
pub const CEILING: f32 = 0.9886;

#[inline]
fn toward(now: f32, to: f32, k: f32) -> f32 {
    if (to - now).abs() < 1e-5 { to } else { now + (to - now) * k }
}
#[inline]
fn ramp(now: f32, to: f32, step: f32) -> f32 {
    now + (to - now).clamp(-step, step)
}

/// Adds a signal to a bus with gains that move evenly from one value to another. Returns the highest level added.
#[inline]
fn add(src_l: &[f32], src_r: &[f32], dst_l: &mut [f32], dst_r: &mut [f32], from: (f32, f32), to: (f32, f32)) -> f32 {
    let n = src_l.len();
    let mut peak = 0f32;
    if from == to {
        if from == (0.0, 0.0) {
            return 0.0;
        }
        for i in 0..n {
            let (l, r) = (src_l[i] * from.0, src_r[i] * from.1);
            dst_l[i] += l;
            dst_r[i] += r;
            peak = peak.max(l.abs()).max(r.abs());
        }
    } else {
        let (dl, dr) = ((to.0 - from.0) / n as f32, (to.1 - from.1) / n as f32);
        for i in 0..n {
            let t = (i + 1) as f32;
            let (l, r) = (src_l[i] * (from.0 + dl * t), src_r[i] * (from.1 + dr * t));
            dst_l[i] += l;
            dst_r[i] += r;
            peak = peak.max(l.abs()).max(r.abs());
        }
    }
    peak
}

/// The audio clips that sound at `pos`, added to their strips. The gain moves from `g0` to `g1` over the stretch.
fn audio(plan: &Plan, strips: &mut [StripState], pos: u64, n: usize, g0: f32, g1: f32) {
    for clip in &plan.audio {
        if clip.end <= pos || clip.start >= pos + n as u64 {
            continue;
        }
        let Some(strip) = strips.get_mut(clip.strip) else { continue };
        let frames = clip.sound.frames();
        for i in 0..n {
            let frame = pos + i as u64;
            if frame < clip.start || frame >= clip.end {
                continue;
            }
            let at = clip.offset + (frame - clip.start) as f64 * clip.step;
            let whole = at as usize;
            if whole + 1 >= frames {
                break;
            }
            let f = (at - whole as f64) as f32;
            let (a, b, c, d) = (clip.sound.at(whole.saturating_sub(1)), clip.sound.at(whole), clip.sound.at(whole + 1), clip.sound.at(whole + 2));
            let edge = ((frame - clip.start + 1) as f32 / clip.fade_in as f32).min((clip.end - frame) as f32 / clip.fade_out as f32).min(1.0);
            let g = clip.gain * edge * (g0 + (g1 - g0) * (i + 1) as f32 / n as f32);
            strip.dl[i] += hermite(a.0, b.0, c.0, d.0, f) * g;
            strip.dr[i] += hermite(a.1, b.1, c.1, d.1, f) * g;
        }
    }
}

impl Engine {
    pub(super) fn render(&mut self, n: usize, out: &mut [f32]) {
        let rate = self.rate;
        let k = 1.0 - (-(n as f32) / (0.004 * rate)).exp();
        let step = n as f32 / self.fade as f32;
        let (pos, playing, in_song) = (self.seq.pos, self.seq.playing, self.seq.in_song());
        {
            let plan = &self.cur.plan;
            self.ctx.bpm = plan.bpm as f32;
            self.ctx.beats_per_bar = plan.beats_per_bar;
            self.ctx.beat = plan.tick_of(pos) / crate::model::PPQ as f64;
            self.ctx.playing = playing;
            self.ctx.key = plan.key;
        }
        let audio_from = self.audio_gate;
        self.audio_gate = ramp(self.audio_gate, self.audio_gate_to, step);
        let ghost = self.ghost.take();

        let Engine { cur, a, b, c, d, ctx, .. } = self;
        let Setup { plan, chans, strips, meters, .. } = &mut **cur;
        for s in strips.iter_mut() {
            s.l[..n].fill(0.0);
            s.r[..n].fill(0.0);
            s.dl[..n].fill(0.0);
            s.dr[..n].fill(0.0);
        }

        // Instruments.
        let mut voices = 0;
        let count = strips.len();
        let last = count - 1;
        for (ci, ch) in chans.iter_mut().enumerate() {
            a[..n].fill(0.0);
            b[..n].fill(0.0);
            ch.inst.render(ctx, &mut a[..n], &mut b[..n]);
            voices += ch.inst.voices();
            let from = (ch.gl * ch.gate, ch.gr * ch.gate);
            let (tl, tr) = ch.target();
            (ch.gl, ch.gr) = (toward(ch.gl, tl, k), toward(ch.gr, tr, k));
            ch.gate = ramp(ch.gate, ch.gate_to, step);
            let s = &mut strips[ch.strip.min(last)];
            let peak = add(&a[..n], &b[..n], &mut s.dl[..n], &mut s.dr[..n], from, (ch.gl * ch.gate, ch.gr * ch.gate));
            Meters::raise(&meters.chans[ci], peak);
        }

        // Recordings.
        if playing && in_song {
            audio(plan, strips, pos, n, audio_from, self.audio_gate);
        }
        if let Some((at, left)) = ghost {
            let m = n.min(left);
            audio(plan, strips, at, m, left as f32 / self.fade as f32, (left - m) as f32 / self.fade as f32);
            if left > m {
                self.ghost = Some((at + m as u64, left - m));
            }
        }

        // Strips, each after all that play into it.
        for oi in 0..plan.order.len() {
            let si = plan.order[oi];
            {
                let s = &mut strips[si];
                if let Some(line) = &mut s.in_line {
                    line.run(&mut s.dl[..n], &mut s.dr[..n]);
                }
                for i in 0..n {
                    s.l[i] += s.dl[i];
                    s.r[i] += s.dr[i];
                }
            }
            for slot_at in 0..strips[si].slots.len() {
                let key = strips[si].slots[slot_at].listens.filter(|&key| key < count && key != si);
                if let Some(key) = key {
                    c[..n].copy_from_slice(&strips[key].l[..n]);
                    d[..n].copy_from_slice(&strips[key].r[..n]);
                    if let Some(line) = &mut strips[si].slots[slot_at].key {
                        line.run(&mut c[..n], &mut d[..n]);
                    }
                }
                let StripState { l, r, slots, .. } = &mut strips[si];
                let slot = &mut slots[slot_at];
                let want = if slot.on && !slot.leaving { slot.mix } else { 0.0 };
                if slot.wet == 0.0 && want == 0.0 {
                    // Switched off. It is cleared once, so that it does not come back with old sound in it. An
                    // effect that makes the sound late still does so while off: the other ways count on it.
                    if !slot.idle {
                        slot.fx.reset();
                        slot.idle = true;
                    }
                    if let Some(line) = &mut slot.dry {
                        line.run(&mut l[..n], &mut r[..n]);
                    }
                    continue;
                }
                slot.idle = false;
                let (w0, w1) = (slot.wet, ramp(slot.wet, want, step));
                slot.wet = w1;
                let blend = w0 != 1.0 || w1 != 1.0;
                if blend || slot.dry.is_some() {
                    a[..n].copy_from_slice(&l[..n]);
                    b[..n].copy_from_slice(&r[..n]);
                    if let Some(line) = &mut slot.dry {
                        line.run(&mut a[..n], &mut b[..n]);
                    }
                }
                slot.fx.process(ctx, &mut l[..n], &mut r[..n], key.map(|_| (&c[..n], &d[..n])));
                if blend {
                    for i in 0..n {
                        let w = w0 + (w1 - w0) * (i + 1) as f32 / n as f32;
                        l[i] = a[i] + (l[i] - a[i]) * w;
                        r[i] = b[i] + (r[i] - b[i]) * w;
                    }
                }
            }

            // Width, pan, fader.
            let s = &mut strips[si];
            let (w0, w1) = (s.w, toward(s.w, s.width, k));
            s.w = w1;
            if w0 != 1.0 || w1 != 1.0 {
                for i in 0..n {
                    let w = w0 + (w1 - w0) * (i + 1) as f32 / n as f32;
                    let (mid, side) = ((s.l[i] + s.r[i]) * 0.5, (s.l[i] - s.r[i]) * 0.5 * w);
                    s.l[i] = mid + side;
                    s.r[i] = mid - side;
                }
            }
            let from = (s.gl * s.gate, s.gr * s.gate);
            let (tl, tr) = s.target();
            (s.gl, s.gr) = (toward(s.gl, tl, k), toward(s.gr, tr, k));
            s.gate = ramp(s.gate, s.gate_to, step);
            let to = (s.gl * s.gate, s.gr * s.gate);
            let (mut pl, mut pr) = (0f32, 0f32);
            for i in 0..n {
                let t = (i + 1) as f32 / n as f32;
                s.l[i] *= from.0 + (to.0 - from.0) * t;
                s.r[i] *= from.1 + (to.1 - from.1) * t;
                pl = pl.max(s.l[i].abs());
                pr = pr.max(s.r[i].abs());
            }
            Meters::raise(&meters.strips[si][0], pl);
            Meters::raise(&meters.strips[si][1], pr);

            // On to where it plays.
            let out = s.out;
            if let Some(out) = out.filter(|&o| o < count && o != si) {
                let s = &mut strips[si];
                a[..n].copy_from_slice(&s.l[..n]);
                b[..n].copy_from_slice(&s.r[..n]);
                if let Some(line) = &mut s.out_line {
                    line.run(&mut a[..n], &mut b[..n]);
                }
                let to = &mut strips[out];
                add(&a[..n], &b[..n], &mut to.l[..n], &mut to.r[..n], (1.0, 1.0), (1.0, 1.0));
            }
            for send_at in 0..strips[si].sends.len() {
                let s = &mut strips[si];
                let send = &mut s.sends[send_at];
                let (g0, g1) = (send.gain, toward(send.gain, fader(send.db), k));
                send.gain = g1;
                a[..n].fill(0.0);
                b[..n].fill(0.0);
                add(&s.l[..n], &s.r[..n], &mut a[..n], &mut b[..n], (g0, g0), (g1, g1));
                if let Some(line) = &mut send.line {
                    line.run(&mut a[..n], &mut b[..n]);
                }
                let to = send.to;
                if to < count && to != si {
                    let to = &mut strips[to];
                    add(&a[..n], &b[..n], &mut to.l[..n], &mut to.r[..n], (1.0, 1.0), (1.0, 1.0));
                }
            }
        }
        a[..n].copy_from_slice(&strips[0].l[..n]);
        b[..n].copy_from_slice(&strips[0].r[..n]);
        let beat = plan.fpt * crate::model::PPQ as f64;
        let bar = plan.beats_per_bar.max(1) as u64;
        self.voices = voices;
        self.finish(n, out, beat, bar);
    }

    /// The last steps after the master strip: the sound to listen to beside the song, the metronome, the guard
    /// that lets nothing pass the ceiling, and the gate that closes on Stop.
    fn finish(&mut self, n: usize, out: &mut [f32], beat: f64, bar: u64) {
        // The metronome's tick, if a beat falls into this stretch.
        let mut tick = None;
        // During a count-in the beats are counted from its start, and the tick comes whether the metronome is on or not.
        let counted = self.seq.count.filter(|_| !self.seq.playing).map(|(all, left)| all - left);
        if let Some(pos) = counted.or((self.seq.playing && self.seq.metronome).then_some(self.seq.pos)) {
            let number = (pos as f64 / beat).ceil();
            let frame = (number * beat).round() as u64;
            if frame >= pos && frame < pos + n as u64 {
                tick = Some(((frame - pos) as usize, number as u64 % bar == 0));
            }
        }
        let fall = (-1.0 / (0.012 * self.rate)).exp();
        let rise = 1.0 - (-1.0 / (0.08 * self.rate)).exp();
        let gate_step = 1.0 / self.fade as f32;
        let mut bad = false;
        for i in 0..n {
            let (mut l, mut r) = (self.a[i], self.b[i]);
            if let Some(sound) = &self.audition.sound {
                let whole = self.audition.pos as usize;
                if whole + 1 < sound.frames() {
                    let f = (self.audition.pos - whole as f64) as f32;
                    let (x, y) = (sound.at(whole), sound.at(whole + 1));
                    l += (x.0 + (y.0 - x.0) * f) * self.audition.gain;
                    r += (x.1 + (y.1 - x.1) * f) * self.audition.gain;
                    self.audition.pos += self.audition.step;
                    if self.audition.next.is_some() {
                        self.audition.gain = (self.audition.gain - gate_step).max(0.0);
                    }
                } else {
                    self.audition.gain = 0.0;
                    self.audition.next.get_or_insert(None);
                }
            }
            if let Some((at, accent)) = tick {
                if at == i {
                    self.click = super::engine::Click { phase: 0.0, step: if accent { 1760.0 } else { 1320.0 } / self.rate, env: 1.0 };
                }
            }
            if self.click.env > 1e-4 {
                let s = (self.click.phase * TAU).sin() * self.click.env * 0.4;
                self.click.phase += self.click.step;
                self.click.phase = crate::dsp::frac(self.click.phase);
                self.click.env *= fall;
                l += s;
                r += s;
            }
            if !(l.is_finite() && r.is_finite()) {
                (l, r) = (0.0, 0.0);
                bad = true;
            }
            // The guard: down at once when a sample would pass the ceiling, back up slowly. A mix that stays
            // below the ceiling never meets it.
            let peak = l.abs().max(r.abs());
            let want = if peak > CEILING { CEILING / peak } else { 1.0 };
            self.guard = if want < self.guard { want } else { self.guard + (want - self.guard) * rise };
            self.out_gate = ramp(self.out_gate, self.out_gate_to, gate_step);
            let g = self.guard * self.out_gate;
            out[i * 2] = l * g;
            out[i * 2 + 1] = r * g;
        }
        if self.audition.gain <= 0.0 {
            if let Some(next) = self.audition.next.take() {
                self.audition_start(next);
            }
        }
        if bad {
            // Something inside went wrong. Rather a moment of silence than noise that never ends.
            self.reset();
        }
        if self.stopping && self.out_gate == 0.0 {
            self.reset();
            self.stopping = false;
            self.out_gate_to = 1.0;
            if std::mem::take(&mut self.seq.play_soon) {
                self.transport(super::Transport::Play);
            }
        }
    }
}
