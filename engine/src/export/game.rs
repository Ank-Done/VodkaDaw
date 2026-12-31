//! The file the games play (docs/from-the-games.md): the song with a hole in it, and every sound of the missing
//! line on its own, so that the game can play each one when the player hits.
use super::{flac, Bits, GameSong};
use crate::dsp::balance;
use crate::model::{Clip, ClipWhat, Lane, Note, Pattern, Project, PPQ};
use crate::plan::compile;
use crate::render::{render, AUDIO_CLIPS};
use crate::sound::{Bank, Sound};
use std::f32::consts::{FRAC_PI_4, SQRT_2};

/// The games play at this rate.
pub const RATE: f32 = 48_000.0;

/// The project with nothing in it but one note of one channel, through that channel's own strip and the master.
fn alone(p: &Project, channel: u32, key: u8, vel: f32, ticks: u32) -> Project {
    let mut one = p.clone();
    one.channels.retain(|c| c.id == channel);
    for c in &mut one.channels {
        // The game places the sound itself.
        (c.mute, c.solo, c.pan, c.hole) = (false, false, 0.0, false);
    }
    one.automations.clear();
    one.swing = 0.0;
    let mut pattern = Pattern { id: 1, name: String::new(), color: String::new(), len: ticks.max(1), parts: Default::default() };
    pattern.parts.insert(channel, vec![Note { t: 0, d: ticks.max(1), n: key, v: vel, p: 0.0, glide: false }]);
    one.patterns = vec![pattern];
    one.playlist.lanes = vec![Lane { name: String::new(), mute: false }];
    one.playlist.clips = vec![Clip { id: 1, lane: 0, at: 0, len: ticks.max(1), from: 0, mute: false, what: ClipWhat::Pattern { pattern: 1 } }];
    one
}

/// Gain and place of a cue. The games lay a mono sound between the speakers at equal power: in the middle each side
/// gets 0.707 of it. Our own balance leaves both sides whole in the middle. So the cue says the gain and the place at
/// which the games' law makes the two sides that ours makes; without this the line lies 3 dB too low in the games.
fn for_the_games(pan: f32) -> (f32, f32) {
    let (left, right) = balance(pan);
    (left.hypot(right), right.atan2(left) / FRAC_PI_4 - 1.0)
}

/// How much quieter a sound gets when its two sides become one: 1 when they are alike, more for a wide sound. The cue
/// makes up for it, so a line with a chorus or an echo on it is as loud in the games as in the song.
fn lost_in_mono(sound: &Sound) -> f32 {
    if sound.channels != 2 {
        return 1.0;
    }
    let (sides, middle) = sound.data.chunks_exact(2).fold((0f64, 0f64), |(sides, middle), f| {
        let (l, r) = (f[0] as f64, f[1] as f64);
        (sides + (l * l + r * r) / 2.0, middle + (l + r) * (l + r) / 4.0)
    });
    if sides <= 0.0 { 1.0 } else { ((sides / middle.max(1e-12)).sqrt() as f32).clamp(1.0, SQRT_2) }
}

fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars().flat_map(|c| c.to_lowercase()) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() { "song".to_string() } else { out }
}

pub fn game(p: &Project, bank: &Bank, tell: &mut dyn FnMut(f32) -> bool) -> Result<GameSong, String> {
    let plan = compile(p, bank, RATE);
    if plan.length == 0 {
        return Err("the playlist is empty: there is no song to export".to_string());
    }
    let hole: Vec<u32> = p.channels.iter().filter(|c| c.hole).map(|c| c.id).collect();
    if hole.is_empty() {
        return Err("no channel is marked as the line the player plays".to_string());
    }
    // The recording: everything but the hole.
    let rest: Vec<u32> = p.channels.iter().filter(|c| !c.hole).map(|c| c.id).chain([AUDIO_CLIPS]).collect();
    let mut go_on = true;
    let recording = render(p, bank, RATE, None, Some(&rest), &mut |x| {
        go_on = tell(x * 0.6);
        go_on
    });
    if !go_on {
        return Err("stopped".to_string());
    }

    // The missing line: its notes in the order of the song. Notes that are the same sound share one recording.
    let ms = |frame: u64| frame as f64 * 1000.0 / RATE as f64;
    let mut kinds: Vec<(u32, u8, u32, u32)> = Vec::new();
    let (mut cues, mut events): (Vec<(usize, f32, f32)>, Vec<serde_json::Value>) = (Vec::new(), Vec::new());
    // Rounded: a float written out in full would show digits that mean nothing.
    let round = |x: f32| (x as f64 * 10_000.0).round() / 10_000.0;
    for ev in &plan.song {
        let chan = &plan.channels[ev.chan as usize];
        if !chan.hole || chan.mute {
            continue;
        }
        // Notes of nearly the same strength share one sound: 64 steps are finer than an ear can tell apart.
        let vel = ((ev.vel * 64.0).round() as u32).clamp(1, 64);
        let ticks = (plan.tick_of(ev.off - ev.frame).round() as u32).max(1);
        let kind = (chan.id, ev.key, vel, ticks);
        let sound = kinds.iter().position(|k| *k == kind).unwrap_or_else(|| {
            kinds.push(kind);
            kinds.len() - 1
        });
        let (gain, place) = for_the_games(chan.pan + ev.pan);
        cues.push((sound, gain, place));
        events.push(serde_json::json!({ "t": ms(ev.frame), "d": ms(ev.off - ev.frame), "note": ev.key, "vel": round(ev.vel), "accent": ev.vel >= 0.9 }));
    }
    if kinds.len() > 8192 || events.len() > 100_000 {
        return Err(format!("the missing line has {} different sounds and {} notes; the games take 8192 and 100000", kinds.len(), events.len()));
    }
    let mut sound_frames = Vec::with_capacity(kinds.len());
    let mut sounds: Vec<f32> = Vec::new();
    for (i, (channel, key, vel, ticks)) in kinds.iter().enumerate() {
        let one = render(&alone(p, *channel, *key, *vel as f32 / 64.0, *ticks), bank, RATE, None, None, &mut |_| true);
        let mono = one.mono();
        let louder = lost_in_mono(&one);
        cues.iter_mut().filter(|c| c.0 == i).for_each(|c| c.1 *= louder);
        sound_frames.push(mono.frames());
        sounds.extend_from_slice(&mono.data);
        if !tell(0.6 + 0.4 * (i + 1) as f32 / kinds.len() as f32) {
            return Err("stopped".to_string());
        }
    }

    let mut music = Vec::new();
    flac(&recording, Bits::I16, &mut music).map_err(|e| e.to_string())?;
    let mut missing = Vec::new();
    if !sound_frames.is_empty() {
        flac(&Sound::new(RATE as u32, 1, sounds), Bits::I16, &mut missing).map_err(|e| e.to_string())?;
    }
    let bar = (PPQ * p.beats_per_bar.max(1)) as f64;
    let beat_ms = 60_000.0 / plan.bpm;
    let id = slug(&p.name);
    let header = serde_json::json!({
        "id": id,
        "rate": RATE as u32,
        "frames": recording.frames(),
        "soundFrames": sound_frames,
        "cues": cues.iter().map(|(sound, gain, place)| (sound, round(*gain), round(*place))).collect::<Vec<_>>(),
        "musicBytes": music.len(),
        "soundBytes": missing.len(),
        "song": {
            "title": p.name,
            "artist": p.by,
            "bpm": plan.bpm,
            "beatsPerBar": p.beats_per_bar,
            "durationMs": ms(recording.frames() as u64),
            "previewMs": p.game.preview_bar as f64 * p.beats_per_bar as f64 * beat_ms,
            "firstBeatMs": 0,
            "sections": p.markers.iter().map(|m| serde_json::json!({ "name": m.name, "fromBar": (m.at as f64 / bar).floor() as u32 })).collect::<Vec<_>>(),
            "events": events,
        },
    });
    let text = serde_json::to_vec(&header).map_err(|e| e.to_string())?;
    let mut bytes = Vec::with_capacity(12 + text.len() + music.len() + missing.len());
    bytes.extend_from_slice(b"RTSONG1\n");
    bytes.extend_from_slice(&(text.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&text);
    bytes.extend_from_slice(&music);
    bytes.extend_from_slice(&missing);
    Ok(GameSong { id, bytes, header })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the games do with a sound that both sides have alike: crates/sound/src/filter.rs there, `pan_gains`.
    fn in_the_games(gain: f32, pan: f32) -> (f32, f32) {
        let x = (pan + 1.0) * FRAC_PI_4;
        (gain * x.cos(), gain * x.sin())
    }

    #[test]
    fn a_cue_makes_the_same_two_sides_in_the_games_as_here() {
        for i in -20..=20 {
            let pan = i as f32 / 20.0;
            let (gain, place) = for_the_games(pan);
            let ((a, b), (c, d)) = (balance(pan), in_the_games(gain, place));
            assert!((a - c).abs() < 1e-5 && (b - d).abs() < 1e-5 && (-1.0..=1.0).contains(&place), "{pan}: {a} {b} here, {c} {d} there");
        }
    }

    #[test]
    fn a_wide_sound_keeps_its_loudness() {
        let sound = |f: &dyn Fn(f32) -> [f32; 2]| Sound::new(48_000, 2, (0..4800).flat_map(|i| f(i as f32 * 0.05)).collect());
        let near = |what: &str, x: f32, want: f32| assert!((x - want).abs() < 0.01, "{what}: {x} instead of {want}");
        near("both sides alike", lost_in_mono(&sound(&|x| [x.sin(), x.sin()])), 1.0);
        near("two sides that have nothing in common", lost_in_mono(&sound(&|x| [x.sin(), x.cos()])), SQRT_2);
        near("one side only", lost_in_mono(&sound(&|x| [x.sin(), 0.0])), SQRT_2);
        near("sides that cancel each other", lost_in_mono(&sound(&|x| [x.sin(), -x.sin()])), SQRT_2);
        near("silence", lost_in_mono(&sound(&|_| [0.0, 0.0])), 1.0);
    }
}
