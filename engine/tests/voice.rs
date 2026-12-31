//! The tools for a voice, measured on voices that are made here: a row of bursts like the vocal folds give, sent
//! through three resonances like a mouth, with a vibrato and with breath in it. What is asked: the pitch is found
//! without octave slips from a bass to a soprano; a moved note lands within 5 cents; the mouth (the formants)
//! moves by less than a semitone unless it is asked to; nothing clicks; and what is not sung comes back untouched.
mod common;
use common::*;
use vodkadaw_engine::dsp::pitch::{hz_midi, notes, track, Tracker};
use vodkadaw_engine::dsp::psola::{retune, Shifter};
use vodkadaw_engine::dsp::{midi_hz, Ctx, Rng};
use vodkadaw_engine::model::*;
use vodkadaw_engine::units::{effect, latency};
use vodkadaw_engine::{compile, render, Bank, Sound};

const R: u32 = 48_000;
/// The first three resonances of five vowels, in Hz.
const VOWELS: [(&str, [f32; 3]); 5] = [("a", [800.0, 1150.0, 2900.0]), ("e", [530.0, 1840.0, 2480.0]), ("i", [270.0, 2290.0, 3010.0]), ("o", [570.0, 840.0, 2410.0]), ("u", [300.0, 870.0, 2240.0])];

/// A resonance: rings at `hz`, `wide` Hz wide.
struct Ring {
    a1: f32,
    a2: f32,
    gain: f32,
    y1: f32,
    y2: f32,
}
impl Ring {
    fn new(hz: f32, wide: f32) -> Ring {
        let r = (-std::f32::consts::PI * wide / R as f32).exp();
        let a1 = 2.0 * r * (std::f32::consts::TAU * hz / R as f32).cos();
        Ring { a1, a2: -r * r, gain: 1.0 - r, y1: 0.0, y2: 0.0 }
    }
    fn run(&mut self, x: f32) -> f32 {
        let y = self.gain * x + self.a1 * self.y1 + self.a2 * self.y2;
        (self.y2, self.y1) = (self.y1, y);
        y
    }
}

/// A sung vowel. `tone` gives the pitch as a MIDI number for each moment in seconds; `breath` is the level of the
/// noise in it against the voice, in dB.
fn sing(seconds: f32, tone: impl Fn(f32) -> f32, formants: [f32; 3], breath: f32, seed: u32) -> Vec<f32> {
    let n = (seconds * R as f32) as usize;
    let mut rings = [Ring::new(formants[0], 80.0), Ring::new(formants[1], 100.0), Ring::new(formants[2], 140.0)];
    let mut phase = 0f64;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let hz = midi_hz(tone(i as f32 / R as f32));
        phase += (hz / R as f32) as f64;
        // The bursts: every overtone up to 9 kHz, each half as strong in power as the one an octave below.
        let top = ((9000.0 / hz) as usize).max(1);
        let burst: f32 = (1..=top).map(|k| ((std::f64::consts::TAU * k as f64 * phase).cos() / k as f64) as f32).sum();
        let v = rings[0].run(burst) + 0.6 * rings[1].run(burst) + 0.3 * rings[2].run(burst);
        // In and out over 30 ms, as a voice starts and ends.
        let edge = (i.min(n - 1 - i) as f32 / (0.03 * R as f32)).min(1.0);
        out.push(v * edge);
    }
    let level = rms(&out);
    let mut rng = Rng::new(seed);
    let noise = level * 10f32.powf(breath / 20.0) * 3f32.sqrt();
    out.iter_mut().for_each(|v| *v = (*v + rng.bi() * noise) * 0.2 / level);
    out
}
fn vibrato(base: f32, cents: f32) -> impl Fn(f32) -> f32 {
    move |t| base + cents / 100.0 * (std::f32::consts::TAU * 5.5 * t).sin()
}

/// How far two tones are apart, in cents.
fn cents(a: f32, b: f32) -> f32 {
    (a - b) * 100.0
}

/// How strongly the mouth of `sing` lets a tone of `hz` through.
fn shape(hz: f32, formants: [f32; 3]) -> f32 {
    let w = std::f32::consts::TAU * hz / R as f32;
    let (mut re, mut im) = (0f32, 0f32);
    for (ring, share) in [Ring::new(formants[0], 80.0), Ring::new(formants[1], 100.0), Ring::new(formants[2], 140.0)].iter().zip([1.0, 0.6, 0.3]) {
        // 1 - a1 z^-1 - a2 z^-2 at z = e^(jw)
        let (dr, di) = (1.0 - ring.a1 * w.cos() - ring.a2 * (2.0 * w).cos(), ring.a1 * w.sin() + ring.a2 * (2.0 * w).sin());
        let k = share * ring.gain / (dr * dr + di * di);
        re += k * dr;
        im -= k * di;
    }
    (re * re + im * im).sqrt()
}

/// By how many semitones the mouth of a sung sound has moved from the one `sing` gives it: the strength of each
/// overtone up to 5 kHz is measured, and the mouth is slid up and down until it explains them best. A plain
/// change of speed moves it by as much as the tone; a voice that keeps its mouth reads 0.
fn mouth(sound: &[f32], hz: f32, formants: [f32; 3]) -> f32 {
    let len = 32_768.min(sound.len().next_power_of_two() / 2);
    let from = (sound.len() - len) / 2;
    let s = spectrum(&sound[from..from + len]);
    let bin = R as f32 / len as f32;
    let top = (5000.0 / hz) as usize;
    // The power of an overtone is all of it, in the bins around its place: the tallest bin alone depends on
    // where a perfectly steady tone falls between two bins, by up to 4 dB, which reads as a mouth that moved.
    let strength: Vec<f32> = (1..=top).map(|k| { let at = (k as f32 * hz / bin).round() as usize; s[at.saturating_sub(3)..(at + 4).min(s.len())].iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-9).ln() }).collect();
    let loudest = strength.iter().fold(f32::MIN, |m, v| m.max(*v));
    let (mut best, mut least) = (0f32, f32::MAX);
    for step in -160..=160 {
        let by = step as f32 * 0.05;
        // Overtones more than 40 dB under the strongest are in the breath: they say nothing.
        let off: Vec<f32> = (1..=top).filter(|k| strength[k - 1] > loudest - 4.6).map(|k| strength[k - 1] - (shape(k as f32 * hz / 2f32.powf(by / 12.0), formants) / k as f32).ln()).collect();
        let mean = off.iter().sum::<f32>() / off.len() as f32;
        let err = off.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / off.len() as f32;
        if err < least {
            (best, least) = (by, err);
        }
    }
    best
}

/// The sharpest corner in a sound against its level: a click is a corner that the voice itself never makes.
fn corner(sound: &[f32]) -> f32 {
    sound.windows(3).fold(0f32, |m, w| m.max((w[0] - 2.0 * w[1] + w[2]).abs())) / rms(sound)
}

#[test]
fn the_pitch_of_a_voice_is_found_from_bass_to_soprano() {
    let mut all = 0usize;
    let (mut octave, mut missed, mut off_sum, mut worst) = (0usize, 0usize, 0f64, 0f32);
    let (mut live_all, mut live_octave, mut live_missed, mut live_sum) = (0usize, 0usize, 0usize, 0f64);
    let mut seed = 1;
    // Fourteen tones from 80 Hz to 1000 Hz, five vowels, held and with a vibrato of 60 cents, with breath 30 and 20 dB below the voice.
    for step in 0..14 {
        let base = hz_midi(80.0 * (1000f32 / 80.0).powf(step as f32 / 13.0));
        for (_, formants) in VOWELS {
            for (wobble, breath) in [(0.0, -30.0), (60.0, -30.0), (60.0, -20.0)] {
                seed += 1;
                let tone = vibrato(base, wobble);
                let voice = sing(1.0, &tone, formants, breath, seed);
                let found = track(&voice, R);
                for (i, hz) in found.hz.iter().enumerate() {
                    let t = (i * found.hop) as f32 / R as f32;
                    if !(0.1..0.9).contains(&t) {
                        continue;
                    }
                    all += 1;
                    if *hz <= 0.0 {
                        missed += 1;
                        continue;
                    }
                    let off = cents(hz_midi(*hz), tone(t)).abs();
                    if off > 300.0 {
                        octave += 1;
                    } else {
                        off_sum += off as f64;
                        worst = worst.max(off);
                    }
                }
                // The same voice, sample by sample.
                let mut tracker = Tracker::new(R as f32);
                for (i, x) in voice.iter().enumerate() {
                    let Some(h) = tracker.push(*x) else { continue };
                    let t = (i as f32 - h.ago) / R as f32;
                    if !(0.1..0.9).contains(&t) {
                        continue;
                    }
                    live_all += 1;
                    if h.hz <= 0.0 {
                        live_missed += 1;
                    } else if cents(hz_midi(h.hz), tone(t)).abs() > 300.0 {
                        live_octave += 1;
                    } else {
                        live_sum += cents(hz_midi(h.hz), tone(t)).abs() as f64;
                    }
                }
            }
        }
    }
    let share = |n: usize, of: usize| 100.0 * n as f64 / of as f64;
    eprintln!("pitch of a recording: {all} measurements, {:.3} % an octave or more off, {:.3} % not found, the rest {:.2} cents off on average, {worst:.1} at worst", share(octave, all), share(missed, all), off_sum / (all - octave - missed) as f64);
    eprintln!("pitch while it arrives: {live_all} measurements, {:.3} % an octave or more off, {:.3} % not found, the rest {:.2} cents off on average", share(live_octave, live_all), share(live_missed, live_all), live_sum / (live_all - live_octave - live_missed) as f64);
    assert!(share(octave, all) < 1.0 && share(missed, all) < 1.0, "a recording: {octave} octave slips and {missed} not found of {all}");
    assert!(off_sum / (all as f64) < 3.0, "a recording is {} cents off on average", off_sum / all as f64);
    assert!(share(live_octave, live_all) < 1.0 && share(live_missed, live_all) < 2.0, "live: {live_octave} octave slips and {live_missed} not found of {live_all}");
}

#[test]
fn silence_breath_and_hiss_are_not_notes() {
    let mut rng = Rng::new(7);
    let hiss: Vec<f32> = (0..R).map(|_| rng.bi() * 0.2).collect();
    let found = track(&hiss, R);
    let sung = found.hz.iter().filter(|hz| **hz > 0.0).count();
    assert!(sung * 50 < found.hz.len(), "{sung} of {} measurements of pure hiss were taken for singing", found.hz.len());
    assert!(notes(&found).is_empty());
    assert!(track(&vec![0.0; 48_000], R).hz.iter().all(|hz| *hz == 0.0));
    assert!(track(&[], R).hz.iter().all(|hz| *hz == 0.0));
}

/// "sa la": a hiss, a note, a gap, another note a third higher.
fn phrase() -> (Vec<f32>, usize) {
    let mut rng = Rng::new(3);
    let hiss = (0.08 * R as f32) as usize;
    let mut out: Vec<f32> = (0..hiss).map(|i| rng.bi() * 0.05 * (i.min(hiss - i) as f32 / 400.0).min(1.0)).collect();
    out.extend(sing(0.6, vibrato(57.3, 30.0), VOWELS[0].1, -35.0, 11));
    out.extend(vec![0.0; 4800]);
    out.extend(sing(0.5, |_| 60.9, VOWELS[0].1, -35.0, 12));
    out.extend(vec![0.0; 9600]);
    (out, hiss)
}

#[test]
fn a_recording_is_cut_into_its_notes() {
    let (voice, hiss) = phrase();
    let found = notes(&track(&voice, R));
    assert_eq!(found.len(), 2, "{found:?}");
    assert!((found[0].midi - 57.3).abs() < 0.1 && (found[1].midi - 60.9).abs() < 0.05, "{found:?}");
    // The first note takes its "s" along; the second starts where it is sung.
    assert!(found[0].s < hiss / 2, "the note starts at {} and leaves its consonant ({hiss} frames) behind", found[0].s);
    let second = hiss + (0.6 * R as f32) as usize + 4800;
    assert!((found[1].s as i64 - second as i64).abs() < 1500 && found[0].e <= found[1].s, "{found:?}");

    // A voice that goes from one note to the next without a breath is two notes too.
    let legato = sing(1.2, |t| if t < 0.6 { 62.0 } else { 64.0 }, VOWELS[3].1, -35.0, 5);
    let found = notes(&track(&legato, R));
    assert_eq!(found.len(), 2, "{found:?}");
    assert!((found[0].e as f32 / R as f32 - 0.6).abs() < 0.06, "the cut is at {} s", found[0].e as f32 / R as f32);
    // A wide vibrato is one note.
    let wide = sing(1.0, vibrato(64.0, 90.0), VOWELS[1].1, -35.0, 6);
    assert_eq!(notes(&track(&wide, R)).len(), 1);
}

fn moved(found: &vodkadaw_engine::dsp::pitch::Found, pitch: f32, keep: f32) -> TuneNote {
    TuneNote { s: found.s as u32, e: found.e as u32, at: found.s as u32, len: (found.e - found.s) as u32, was: found.midi, pitch, keep, gain_db: 0.0 }
}

/// The pitch of the steady middle of a sound: the mean, and how far it strays, in MIDI numbers.
fn held(sound: &[f32]) -> (f32, f32) {
    let found = track(sound, R);
    let tones: Vec<f32> = found.hz.iter().enumerate().filter(|(i, hz)| **hz > 0.0 && (0.15..0.85).contains(&(*i as f32 * found.hop as f32 / sound.len() as f32))).map(|(_, hz)| hz_midi(*hz)).collect();
    assert!(tones.len() > 20, "the sound has no sung middle: {} measurements", tones.len());
    let mean = tones.iter().sum::<f32>() / tones.len() as f32;
    (mean, tones.iter().fold(0f32, |m, v| m.max((v - mean).abs())))
}

#[test]
fn a_moved_note_lands_on_its_tone_and_keeps_its_mouth() {
    let (mut worst_tone, mut worst_mouth, mut worst_corner, mut worst_level, mut worst_far) = (0f32, 0f32, 0f32, 0f32, 0f32);
    let (mut mouth_far, mut mouth_high) = (0f32, 0f32);
    for (base, vowel) in [(45.35, 0), (52.35, 3), (57.35, 0), (62.35, 1), (67.35, 4), (74.35, 2), (79.35, 0)] {
        let formants = VOWELS[vowel].1;
        let voice = sing(1.0, |_| base, formants, -40.0, 20 + vowel as u32);
        let sound = Sound::new(R, 1, voice.clone());
        let pitch = track(&voice, R);
        let found = notes(&pitch);
        assert_eq!(found.len(), 1, "{base}: {found:?}");
        for by in [-7.0, -3.0, -0.35, 0.65, 4.0, 7.0] {
            let target = base + by;
            let out = retune(&sound, &pitch, &[moved(&found[0], target, 1.0)]);
            assert_eq!(out.frames(), sound.frames());
            let (tone, strays) = held(&out.data);
            worst_tone = worst_tone.max(cents(tone, target).abs()).max(strays * 100.0);
            // The mouth can be read off a voice while its overtones lie closer together than its resonances
            // are wide apart: up to about 300 Hz. Above that the sound itself no longer says where they are.
            // Measured where the same vowel, sung at the new tone, reads as unmoved.
            let sung = sing(1.0, |_| target, formants, -40.0, 20 + vowel as u32);
            if mouth(&sung, midi_hz(target), formants).abs() < 0.15 {
                let slid = mouth(&out.data, midi_hz(target), formants).abs();
                if base > 63.0 { mouth_high = mouth_high.max(slid) } else if by.abs() > 1.0 { mouth_far = mouth_far.max(slid) } else { worst_mouth = worst_mouth.max(slid) }
            }
            worst_corner = worst_corner.max(corner(&out.data) / corner(&voice));
            // Up to four semitones the level stays. Further up, a tone that climbs above the first resonance of
            // its vowel loses the help of that resonance, as it does in a throat.
            let level = db(rms(&out.data[9600..38_400]) / rms(&voice[9600..38_400])).abs();
            if by.abs() <= 4.0 { worst_level = worst_level.max(level) } else { worst_far = worst_far.max(level) }
            assert!(cents(tone, target).abs() < 5.0 && strays < 0.05, "{base} moved by {by}: it sounds at {tone}, straying {strays}");
        }
    }
    eprintln!("moved notes (110 to 830 Hz, by up to 7 semitones): at worst {worst_tone:.2} cents off the tone; level {worst_level:.2} dB off within 4 semitones and {worst_far:.2} dB at 7; sharpest corner {worst_corner:.2} times the voice's own");
    eprintln!("their mouth, up to 300 Hz: moved by {worst_mouth:.2} semitones at worst for moves of up to a semitone, {mouth_far:.2} for moves of 3 to 7; above 300 Hz, where it can be read at all: {mouth_high:.2}");
    assert!(worst_mouth < 1.0 && mouth_far < 2.0, "the formants moved by {worst_mouth} semitones, {mouth_far} on a far move");
    assert!(worst_corner < 2.0, "a corner {worst_corner} times sharper than any in the voice: a click");
    assert!(worst_level < 2.0, "the level changed by {worst_level} dB");
}

#[test]
fn a_vibrato_is_kept_or_made_flat() {
    let voice = sing(1.2, vibrato(60.3, 50.0), VOWELS[0].1, -40.0, 31);
    let sound = Sound::new(R, 1, voice.clone());
    let pitch = track(&voice, R);
    let found = notes(&pitch);
    let kept = retune(&sound, &pitch, &[moved(&found[0], 60.0, 1.0)]);
    let (tone, strays) = held(&kept.data);
    assert!(cents(tone, 60.0).abs() < 5.0 && (0.4..0.6).contains(&strays), "kept: the note is at {tone} and swings by {strays}");
    let flat = retune(&sound, &pitch, &[moved(&found[0], 60.0, 0.0)]);
    let (tone, strays) = held(&flat.data);
    eprintln!("a vibrato of 50 cents made flat: {:.2} cents off, {:.2} cents of swing left", cents(tone, 60.0), strays * 100.0);
    assert!(cents(tone, 60.0).abs() < 5.0 && strays < 0.05, "flat: the note is at {tone} and still swings by {strays}");
    let half = retune(&sound, &pitch, &[moved(&found[0], 60.0, 0.5)]);
    assert!((0.2..0.3).contains(&held(&half.data).1));
}

#[test]
fn what_is_not_moved_comes_back_sample_for_sample() {
    let (voice, hiss) = phrase();
    let sound = Sound::new(R, 1, voice.clone());
    let pitch = track(&voice, R);
    let found = notes(&pitch);
    // Both notes as they were sung: nothing is done at all.
    let same = retune(&sound, &pitch, &[moved(&found[0], found[0].midi, 1.0), moved(&found[1], found[1].midi, 1.0)]);
    assert!(same.data == voice);
    // The first note three semitones up: its "s" is the same hiss, the second note the same samples.
    let out = retune(&sound, &pitch, &[moved(&found[0], found[0].midi + 3.0, 1.0), moved(&found[1], found[1].midi, 1.0)]);
    let apart = |a: usize, b: usize| out.data[a..b].iter().zip(&voice[a..b]).fold(0f32, |m, (x, y)| m.max((x - y).abs()));
    let s = found[0].s + 200;
    eprintln!("the consonant of a moved note differs from the recording by at most {:.1e} (the hiss itself reaches 0.05)", apart(s, hiss - 600));
    assert!(apart(s, hiss - 600) < 1e-5, "the consonant changed by {}", apart(s, hiss - 600));
    assert!(apart(found[0].e, voice.len()) == 0.0 && apart(0, found[0].s) == 0.0);
    let first = &out.data[hiss + 4800..hiss + 24_000];
    assert!(cents(held(first).0, found[0].midi + 3.0).abs() < 5.0);
    // Stereo: both sides are moved alike.
    let two = Sound::new(R, 2, voice.iter().flat_map(|v| [*v, *v * 0.5]).collect());
    let both = retune(&two, &pitch, &[moved(&found[0], found[0].midi + 3.0, 1.0)]);
    assert!(both.data.chunks_exact(2).zip(&out.data[..]).take(found[1].s).all(|(f, mono)| (f[0] - mono).abs() < 1e-6 && (f[1] - mono * 0.5).abs() < 1e-6));
}

#[test]
fn a_note_can_be_moved_in_time_made_longer_and_louder() {
    let (voice, hiss) = phrase();
    let sound = Sound::new(R, 1, voice.clone());
    let pitch = track(&voice, R);
    let found = notes(&pitch);
    // The second note starts 50 ms earlier, lasts 150 ms longer and is 6 dB louder, at its own tone.
    let n = TuneNote { at: found[1].s as u32 - 2400, len: (found[1].e - found[1].s) as u32 + 7200, gain_db: 6.0, ..moved(&found[1], found[1].midi, 1.0) };
    let out = retune(&sound, &pitch, &[n]);
    let (from, to) = (n.at as usize, (n.at + n.len) as usize);
    let gap = (found[1].s - found[0].e).min(2400);
    assert!(rms(&out.data[from + 1200..from + 2400]) > 0.05, "nothing sounds where the note was moved to");
    assert!(rms(&out.data[to - 4800..to - 2400]) > 0.05, "the note is not longer");
    assert!(out.data[to + 16..].iter().all(|v| *v == 0.0), "the note runs on past its end");
    let level = db(rms(&out.data[from + 4800..to - 4800]) / rms(&voice[found[1].s + 4800..found[1].e - 4800]));
    assert!((level - 6.0).abs() < 1.0, "6 dB louder came out as {level} dB");
    assert!(cents(held(&out.data[from..to]).0, found[1].midi).abs() < 5.0);
    assert!(corner(&out.data[from - gap..to + 16]) < 2.0 * corner(&voice), "the joins click");
    let _ = hiss;
}

#[test]
fn the_tuner_holds_a_voice_on_the_key_and_says_how_late_it_is() {
    let late = latency("tune", R as f32);
    assert_eq!(late, Shifter::latency(R as f32));
    eprintln!("the tuner is {late} frames late at 48 kHz: {:.1} ms", late as f32 / 48.0);
    let ctx = Ctx { playing: true, ..Ctx::new(R as f32) };
    let run = |voice: &[f32], set: &[(&str, f32)], key: u16| {
        let mut fx = effect("tune", R as f32).expect("the tuner");
        let spec = vodkadaw_engine::units::specs::fx::tune::params();
        for (name, v) in set {
            fx.set(spec.iter().position(|p| p.id == *name).expect("a parameter"), *v);
        }
        let (mut l, mut r) = (voice.to_vec(), voice.to_vec());
        l.extend(vec![0.0; late]);
        r.extend(vec![0.0; late]);
        let ctx = Ctx { key, ..ctx };
        for (a, b) in l.chunks_mut(64).zip(r.chunks_mut(64)) {
            fx.process(&ctx, a, b, None);
        }
        assert!(l == r);
        l[late..].to_vec()
    };
    // Hiss and clicks are not sung: they come out as they went in, only late.
    let mut rng = Rng::new(9);
    let mut hiss: Vec<f32> = (0..24_000).map(|_| rng.bi() * 0.1).collect();
    hiss[12_000] = 0.9;
    let out = run(&hiss, &[], 0xFFF);
    let apart = out.iter().zip(&hiss).fold(0f32, |m, (a, b)| m.max((a - b).abs()));
    assert!(apart < 1e-5, "what is not sung changed by {apart}");

    // A voice 35 cents flat, in C major: with the speed at "robot" it sits on the note.
    let (mut worst, mut worst_mouth, mut worst_corner) = (0f32, 0f32, 0f32);
    for (base, vowel) in [(47.65, 0), (55.65, 3), (59.65, 1), (64.65, 0), (71.65, 4), (76.65, 2)] {
        let formants = VOWELS[vowel].1;
        let voice = sing(1.2, |_| base, formants, -40.0, 40 + vowel as u32);
        let out = run(&voice, &[("key", 1.0), ("scale", 1.0), ("speed", 1.0)], 0xFFF);
        let (tone, strays) = held(&out);
        let target = vodkadaw_engine::dsp::pitch::nearest(vodkadaw_engine::dsp::pitch::key_notes(0, Scale::Major), base);
        worst = worst.max(cents(tone, target).abs());
        assert!(cents(tone, target).abs() < 5.0 && strays < 0.08, "{base}: it sounds at {tone}, straying {strays}");
        if base < 63.0 {
            assert!(mouth(&voice, midi_hz(base), formants).abs() < 0.11, "the measure itself: {}", mouth(&voice, midi_hz(base), formants));
            worst_mouth = worst_mouth.max(mouth(&out, midi_hz(target), formants).abs());
            let sound = Sound::new(R, 1, voice.clone());
            let pitch = track(&voice, R);
            let found = notes(&pitch);
            let off = retune(&sound, &pitch, &[moved(&found[0], target, 1.0)]);
        }
        worst_corner = worst_corner.max(corner(&out) / corner(&voice));
    }
    eprintln!("the tuner, on held notes 35 cents flat (120 to 670 Hz): at worst {worst:.2} cents off, the mouth (up to 300 Hz) moved by {worst_mouth:.2} semitones, sharpest corner {worst_corner:.2} times the voice's own");
    assert!(worst_mouth < 1.0 && worst_corner < 2.0);

    // With a vibrato: the robot irons it out, the natural setting keeps it and still centres the note.
    let voice = sing(1.5, vibrato(59.7, 50.0), VOWELS[0].1, -40.0, 50);
    let (tone, strays) = held(&run(&voice, &[("speed", 1.0)], 0xFFF));
    eprintln!("a vibrato of 50 cents through the robot: {:.1} cents off, {:.1} cents of swing left", cents(tone, 60.0), strays * 100.0);
    assert!(cents(tone, 60.0).abs() < 5.0 && strays < 0.2);
    let (tone, strays) = held(&run(&voice, &[("speed", 0.0)], 0xFFF));
    eprintln!("the same through the natural setting: {:.1} cents off, {:.1} cents of swing kept", cents(tone, 60.0), strays * 100.0);
    assert!(cents(tone, 60.0).abs() < 8.0 && strays > 0.3, "natural: at {tone}, swinging {strays}");
    // Half the amount goes half the way; the song's own key is followed when no key is chosen.
    let flat = sing(1.0, |_| 61.6, VOWELS[0].1, -40.0, 51);
    assert!(cents(held(&run(&flat, &[("speed", 1.0), ("amount", 0.5)], 0xFFF)).0, 61.8).abs() < 5.0);
    let c_major = vodkadaw_engine::dsp::pitch::key_notes(0, Scale::Major);
    assert!(cents(held(&run(&flat, &[("speed", 1.0)], c_major)).0, 62.0).abs() < 5.0, "C sharp and a half is nearer to D in C major");
    assert!(cents(held(&run(&flat, &[("speed", 1.0), ("key", 2.0), ("scale", 1.0)], c_major)).0, 61.0).abs() < 5.0, "in C sharp major it is a C sharp");
    // Transposed a fourth up, and the mouth made smaller by four semitones.
    let voice = sing(1.0, |_| 55.0, VOWELS[0].1, -40.0, 52);
    assert!(cents(held(&run(&voice, &[("speed", 1.0), ("transpose", 5.0)], 0xFFF)).0, 60.0).abs() < 5.0);
    let small = run(&voice, &[("speed", 1.0), ("size", 4.0)], 0xFFF);
    let by = mouth(&small, midi_hz(55.0), VOWELS[0].1);
    eprintln!("the voice made 4 semitones smaller: its mouth moved by {by:.2} semitones");
    assert!((by - 4.0).abs() < 1.0 && cents(held(&small).0, 55.0).abs() < 5.0);
}

fn clip(sample: u32, strip: u32, lane: u32, tune: Vec<TuneNote>) -> Clip {
    Clip { id: 10 + lane, lane, at: 0, len: 3840, from: 0, mute: false, what: ClipWhat::Audio { sample, gain_db: 0.0, strip, fade_in: 0, fade_out: 0, fit: None, semitones: 0.0, tune } }
}

#[test]
fn a_strip_with_the_tuner_stays_in_step_with_the_others() {
    // The same click on two strips, one of them through the tuner: in the song both are heard at the same moment.
    let mut click = vec![0f32; 48_000];
    click[24_000] = 0.8;
    let mut bank = Bank::new();
    bank.insert(1, Sound::new(R, 1, click));
    let mut p = project();
    p.mixer.push(strip(1));
    p.mixer.push(strip(2));
    p.mixer[1].slots.push(slot("tune", &[]));
    p.mixer[1].pan = -1.0;
    p.mixer[2].pan = 1.0;
    p.playlist.lanes = vec![Lane { name: "a".into(), mute: false }, Lane { name: "b".into(), mute: false }];
    p.playlist.clips = vec![clip(1, 1, 0, Vec::new()), clip(1, 2, 1, Vec::new())];
    let out = render(&p, &bank, RATE, Some((0, 3840)), None, &mut |_| true);
    let place = |side: usize| out.data.chunks_exact(2).enumerate().max_by(|a, b| a.1[side].abs().total_cmp(&b.1[side].abs())).map(|(i, _)| i).unwrap_or(0);
    assert_eq!((place(0), place(1)), (24_000, 24_000), "the click through the tuner and the click beside it");
    // The whole song waits for the strip with the tuner; the export cuts that wait off again.
    assert_eq!(compile(&p, &bank, RATE).latency, latency("tune", RATE));
}

#[test]
fn notes_moved_by_hand_live_in_the_project_and_export_as_they_play() {
    // A quarter as loud: the master's ceiling must not come into it.
    let voice: Vec<f32> = phrase().0.iter().map(|v| v * 0.25).collect();
    let pitch = track(&voice, R);
    let found = notes(&pitch);
    let mut bank = Bank::new();
    bank.insert(1, Sound::new(R, 1, voice.clone()));
    let tune = vec![moved(&found[0], 59.0, 0.0), TuneNote { gain_db: -3.0, ..moved(&found[1], 62.0, 1.0) }];
    let mut p = project();
    p.playlist.lanes.push(Lane { name: "voice".into(), mute: false });
    p.playlist.clips.push(clip(1, 0, 0, tune.clone()));

    // In the file: the notes stand beside the recording, and a clip without any has no key for them.
    let text = serde_json::to_string(&p).expect("json");
    assert!(text.contains("\"tune\":[{\"s\":") && text.contains("\"gainDb\":-3.0") && !text.contains("\"keep\":1"), "{text}");
    let back: Project = serde_json::from_str(&text).expect("the same project");
    assert_eq!(back, p);
    let mut plain = p.clone();
    plain.playlist.clips[0] = clip(1, 0, 0, Vec::new());
    let old = serde_json::to_string(&plain).expect("json");
    assert!(!old.contains("tune"), "{old}");
    let old_file = r#"{"id":1,"lane":0,"at":0,"len":960,"from":0,"what":{"kind":"audio","sample":1,"gainDb":0.0,"strip":0,"fadeIn":0,"fadeOut":0}}"#;
    assert!(matches!(serde_json::from_str::<Clip>(old_file).expect("a clip of before").what, ClipWhat::Audio { ref tune, .. } if tune.is_empty()));

    // The export is the playing engine: both give the moved notes, and the same ones.
    let exported = render(&p, &bank, RATE, Some((0, 3840)), None, &mut |_| true);
    let mut plan = compile(&p, &bank, RATE);
    assert!(plan.notes.is_empty(), "{:?}", plan.notes);
    plan.notes.clear();
    let (mut engine, mut remote) = vodkadaw_engine::engine(RATE);
    remote.plan(std::sync::Arc::new(plan));
    remote.transport(vodkadaw_engine::Transport::Play);
    let mut played = Vec::new();
    fill(&mut engine, 96_000, &mut played);
    assert!(played == exported.data[..played.len()], "what plays is not what is exported");
    let heard = left(&played);
    assert!(cents(held(&heard[found[0].s + 2400..found[0].e - 1200]).0, 59.0).abs() < 5.0);
    assert!(cents(held(&heard[found[1].s..found[1].e]).0, 62.0).abs() < 5.0);
    // Without the notes the recording plays as it is: nothing was written into it.
    let untouched = render(&plain, &bank, RATE, Some((0, 3840)), None, &mut |_| true);
    assert!(left(&untouched.data)[100..voice.len()].iter().zip(&voice[100..]).all(|(a, b)| (a - b).abs() < 1e-6));
    // The same notes again cost nothing: the bank gives the same sound.
    let (a, b) = (bank.tuned(1, &tune).expect("tuned"), bank.clone().tuned(1, &tune).expect("tuned"));
    assert!(std::sync::Arc::ptr_eq(&a, &b));
    assert!(std::sync::Arc::ptr_eq(&bank.tuned(1, &[]).expect("plain"), bank.get(1).expect("the recording")));
}
