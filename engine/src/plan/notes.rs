//! From patterns and clips to notes on frames.
use super::{AudioClip, Ev, PatPlan, Plan};
use crate::dsp::db_gain;
use crate::model::{ClipWhat, Note, Project, Ticks, PPQ, STEP};
use crate::sound::Bank;

pub(super) fn lane_muted(p: &Project, lane: u32) -> bool {
    p.playlist.lanes.get(lane as usize).is_some_and(|l| l.mute)
}

/// Swing: of every two steps the second comes late, by up to a third of a step. Time is stretched in the first
/// step and squeezed in the second, so notes keep their order and a note that ends on a step still ends on it.
pub(crate) fn swung(tick: f64, swing: f64) -> f64 {
    if swing <= 0.0 {
        return tick;
    }
    let pair = (2 * STEP) as f64;
    let step = STEP as f64;
    let late = step / 3.0 * swing;
    let base = (tick / pair).floor() * pair;
    let x = tick - base;
    base + if x < step { x * (step + late) / step } else { step + late + (x - step) * (step - late) / step }
}

fn event(plan: &Plan, chan: usize, note: &Note, start: f64, end: f64, swing: f64) -> Option<Ev> {
    if !(note.v > 0.0) {
        return None;
    }
    let frame = plan.frame_of(swung(start, swing));
    let off = plan.frame_of(swung(end, swing)).max(frame + 1);
    let pan = if note.p.is_finite() { note.p.clamp(-1.0, 1.0) } else { 0.0 };
    Some(Ev { frame, off, chan: chan as u16, key: note.n.min(127), glide: note.glide, vel: note.v.min(1.0), pan })
}

/// The notes of all pattern clips of the playlist. A pattern that is shorter than its clip repeats; a note that
/// begins before the clip's cut is not played, one that is still sounding at the clip's end is let go there.
pub(super) fn song(p: &Project, plan: &mut Plan, swing: f64, notes: &mut Vec<String>) {
    let mut out = Vec::new();
    for clip in &p.playlist.clips {
        let ClipWhat::Pattern { pattern } = clip.what else { continue };
        if clip.mute || lane_muted(p, clip.lane) || clip.len == 0 {
            continue;
        }
        let Some(pat) = p.patterns.iter().find(|x| x.id == pattern) else {
            notes.push(format!("a clip at tick {} plays pattern {pattern}, which does not exist; left out", clip.at));
            continue;
        };
        if pat.len == 0 {
            continue;
        }
        let (from, to) = (clip.from as u64, clip.from as u64 + clip.len as u64);
        let len = pat.len as u64;
        for (chan_id, part) in &pat.parts {
            let Some(chan) = plan.channel(*chan_id) else { continue };
            let mut round = from / len;
            while round * len < to {
                for note in part {
                    if note.t >= pat.len {
                        continue;
                    }
                    let t = round * len + note.t as u64;
                    if t < from || t >= to {
                        continue;
                    }
                    let end = (t + note.d.max(1) as u64).min(to);
                    let at = clip.at as f64 - from as f64;
                    out.extend(event(plan, chan, note, at + t as f64, at + end as f64, swing));
                }
                round += 1;
            }
        }
    }
    out.sort_by_key(|e| e.frame);
    plan.song = out;
}

/// Each pattern on its own, for pattern mode: it loops over its length.
pub(super) fn patterns(p: &Project, plan: &mut Plan, swing: f64, notes: &mut Vec<String>) {
    let mut all = Vec::new();
    for pat in &p.patterns {
        if all.iter().any(|x: &PatPlan| x.id == pat.id) {
            notes.push(format!("pattern \"{}\": its id {} is taken twice; the second one is left out", pat.name, pat.id));
            continue;
        }
        let len: Ticks = if pat.len == 0 { PPQ * 4 } else { pat.len };
        let mut events = Vec::new();
        for (chan_id, part) in &pat.parts {
            let Some(chan) = plan.channel(*chan_id) else { continue };
            for note in part.iter().filter(|n| n.t < len) {
                let end = note.t as f64 + note.d.max(1) as f64;
                events.extend(event(plan, chan, note, note.t as f64, end, swing));
            }
        }
        events.sort_by_key(|e| e.frame);
        all.push(PatPlan { id: pat.id, frames: plan.frame_of(len as f64).max(1), events });
    }
    plan.patterns = all;
}

/// Sound files in the playlist. They are not swung: a recording has its own time.
pub(super) fn audio(p: &Project, bank: &Bank, plan: &mut Plan, notes: &mut Vec<String>) {
    let mut out = Vec::new();
    for clip in &p.playlist.clips {
        let ClipWhat::Audio { sample, gain_db, strip, fade_in, fade_out, fit, semitones, ref tune } = clip.what else { continue };
        if clip.mute || lane_muted(p, clip.lane) || clip.len == 0 {
            continue;
        }
        let Some(sound) = bank.get(sample).cloned() else {
            notes.push(format!("a clip at tick {} plays sample {sample}, which is missing; left out", clip.at));
            continue;
        };
        // Notes moved by hand come first: the result is as long as the recording, and everything after this
        // treats it as the recording.
        let sound = if tune.is_empty() { sound } else { bank.tuned(sample, tune).unwrap_or(sound) };
        // A fitted sound is as long as its ticks are at this tempo; another pitch alone keeps the file's length.
        // Either way the work is done here and kept in the bank, and the sound thread plays the result like a file.
        let semitones = if semitones.is_finite() { semitones.clamp(-24.0, 24.0) } else { 0.0 };
        let own = sound.frames();
        let wanted = match fit.filter(|t| *t > 0) {
            Some(ticks) => (ticks as f64 / PPQ as f64 * 60.0 / plan.bpm * sound.rate as f64).round() as usize,
            None => own,
        };
        // Beyond eight times longer or shorter there is no sound left to speak of, only memory to lose.
        let frames = wanted.clamp(own / 8, own.saturating_mul(8)).max(1);
        if frames != wanted {
            notes.push(format!("a clip at tick {} fits its sound to more than eight times its length or less than an eighth; held at that", clip.at));
        }
        let sound = if frames == own && semitones == 0.0 { sound } else { bank.fitted_from(&sound, frames, semitones) };
        let strip = plan.strips.iter().position(|s| s.id == strip).unwrap_or_else(|| {
            notes.push(format!("a clip at tick {} plays into strip {strip}, which does not exist; it plays into the master", clip.at));
            0
        });
        let start = plan.frame_of(clip.at as f64);
        let end = plan.frame_of(clip.at as f64 + clip.len as f64);
        let seconds = clip.from as f64 / PPQ as f64 * 60.0 / plan.bpm;
        // At least a millisecond of fade at both ends: a recording cut in mid-wave would click.
        let least = (plan.rate as f64 * 0.001) as u64;
        out.push(AudioClip {
            start,
            end,
            offset: seconds * sound.rate as f64,
            step: sound.rate as f64 / plan.rate as f64,
            gain: if gain_db.is_finite() { db_gain(gain_db.clamp(-60.0, 24.0)) } else { 1.0 },
            strip,
            fade_in: plan.frame_of(fade_in as f64).max(least),
            fade_out: plan.frame_of(fade_out as f64).max(least),
            sound,
        });
    }
    plan.audio = out;
}
