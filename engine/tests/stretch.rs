//! A sound clip that follows the tempo: its length to the sample, its hits where they belong, its pitch kept.
mod common;
use common::*;
use vodkadaw_engine::dsp::stretch::fit;
use vodkadaw_engine::model::*;
use vodkadaw_engine::{render, Bank, Sound};
use std::sync::Arc;

fn all(_: f32) -> bool {
    true
}
/// Noise that is the same on every run.
struct Dice(u32);
impl Dice {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / 8_388_608.0 - 1.0
    }
}
const LOOP_RATE: u32 = 44_100;
/// When the hits of the loop start, in seconds: a kick on every beat (with a snare on two and four), hats between.
const HITS: [f32; 8] = [0.0, 0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75];

/// One bar of drums at 120, two seconds, in stereo, over a quiet bass note that never stops.
fn drum_loop() -> Sound {
    let rate = LOOP_RATE as f32;
    let frames = LOOP_RATE as usize * 2;
    let mut dice = Dice(7);
    let mut data = vec![0f32; frames * 2];
    for i in 0..frames {
        let t = i as f32 / rate;
        let mut both = 0.06 * (std::f32::consts::TAU * 80.0 * t).sin();
        let mut side = 0.0;
        for (k, start) in HITS.iter().enumerate() {
            let since = t - start;
            if since < 0.0 {
                continue;
            }
            if k % 2 == 0 {
                both += 0.6 * (-since / 0.06).exp() * (std::f32::consts::TAU * (55.0 + 90.0 * (-since / 0.02).exp()) * since).sin();
                if k % 4 == 2 {
                    both += 0.35 * (-since / 0.05).exp() * dice.next();
                }
            } else {
                side += 0.3 * (-since / 0.012).exp() * dice.next();
            }
        }
        (data[i * 2], data[i * 2 + 1]) = (both + side, both - side * 0.5);
    }
    Sound::new(LOOP_RATE, 2, data)
}
fn mono(s: &Sound) -> Vec<f32> {
    s.mono().data
}
/// Where the hit near `seconds` begins and how hard it is. Both are read from the change between neighbouring
/// samples, not from the level: the bass under the loop is as high as a hat, but it never changes fast.
fn hit(mono: &[f32], rate: f32, seconds: f32) -> (f32, f32) {
    let (from, to) = (((seconds - 0.015) * rate).max(1.0) as usize, (((seconds + 0.015) * rate) as usize).min(mono.len()));
    let change = |i: usize| (mono[i] - mono[i - 1]).abs();
    let top = (from..to).map(change).fold(0f32, f32::max);
    let at = (from..to).find(|i| change(*i) >= top * 0.5).unwrap_or(from);
    (at as f32 / rate, top)
}
/// How many times the sound rises suddenly: in pieces of 4 ms, its level or its change from sample to sample
/// jumps to three times what it was in the 20 ms before, and to a tenth of the most there is.
fn rises(mono: &[f32], rate: f32) -> usize {
    let hop = (rate / 250.0) as usize;
    let loud: Vec<f32> = mono.chunks_exact(hop).map(rms).collect();
    let sharp: Vec<f32> = mono.chunks_exact(hop).map(|p| p.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f32>().sqrt()).collect();
    let top = |all: &[f32]| all.iter().fold(0f32, |m, v| m.max(*v));
    let (top_loud, top_sharp) = (top(&loud), top(&sharp));
    let mut count = 0;
    let mut last = 0usize;
    for i in 0..sharp.len() {
        // The piece just before is left out: a hit that begins at its very end has already raised it.
        let past = |all: &[f32]| top(&all[i.saturating_sub(6)..i.saturating_sub(1)]);
        let rise = (loud[i] > 3.0 * past(&loud) && loud[i] > 0.1 * top_loud) || (sharp[i] > 3.0 * past(&sharp) && sharp[i] > 0.1 * top_sharp);
        if rise && (count == 0 || i > last + 10) {
            count += 1;
            last = i;
        }
    }
    count
}

#[test]
fn a_drum_loop_keeps_its_hits_sharp_and_in_place_from_half_to_double() {
    let sound = drum_loop();
    let rate = LOOP_RATE as f32;
    let before = mono(&sound);
    assert_eq!(rises(&before, rate), 8, "the test's own loop has eight hits");
    for ratio in [0.5f32, 0.75, 0.9, 1.25, 1.37, 2.0] {
        let frames = (sound.frames() as f32 * ratio).round() as usize;
        let out = fit(&sound, frames, 0.0);
        assert_eq!((out.frames(), out.channels, out.rate), (frames, 2, LOOP_RATE), "length to the sample at {ratio}");
        let after = mono(&out);
        assert!(after.iter().all(|v| v.is_finite()));
        for start in HITS {
            let (was_at, was_high) = hit(&before, rate, start);
            let (is_at, is_high) = hit(&after, rate, start * ratio);
            let late = (is_at - was_at * ratio) * 1000.0;
            assert!(late.abs() <= 3.0, "at {ratio} the hit of {start} s is {late:.2} ms from its place");
            let level = db(is_high / was_high);
            assert!(level.abs() <= 1.0, "at {ratio} the hit of {start} s is {level:.2} dB off");
        }
        assert_eq!(rises(&after, rate), 8, "at {ratio} a hit is doubled or lost");
        // The bass between the hits is still there, as loud as it was: the 40 ms before the last hat.
        let quiet = |m: &[f32], s: f32| rms(&m[((s - 0.05) * rate) as usize..((s - 0.01) * rate) as usize]);
        let level = db(quiet(&after, 1.75 * ratio) / quiet(&before, 1.75));
        assert!(level.abs() <= 3.0, "at {ratio} the sound between the hits is {level:.2} dB off");
    }
}

/// A chord that fades in slowly and has no hit in it: overtones 2 to 5 of 110 Hz.
fn pad() -> Sound {
    let data = (0..144_000)
        .map(|i| {
            let t = i as f32 / 48_000.0;
            (t / 0.5).min(1.0) * [2.0f32, 3.0, 4.0, 5.0].iter().map(|k| 0.15 * (std::f32::consts::TAU * 110.0 * k * t + k).sin()).sum::<f32>()
        })
        .collect();
    Sound::new(48_000, 1, data)
}
/// The loudest and the quietest 20 ms of the held part, as a ratio in dB: flutter shows here.
fn flutter(mono: &[f32]) -> f32 {
    let held = &mono[mono.len() / 4..mono.len() * 9 / 10];
    let levels: Vec<f32> = held.chunks_exact(960).map(rms).collect();
    db(levels.iter().fold(0f32, |m, v| m.max(*v)) / levels.iter().fold(f32::MAX, |m, v| m.min(*v)))
}
fn step(mono: &[f32]) -> f32 {
    mono.windows(2).fold(0f32, |m, w| m.max((w[1] - w[0]).abs()))
}

#[test]
fn a_pad_keeps_its_pitch_and_level_and_does_not_flutter_or_click() {
    let sound = pad();
    let (own_flutter, own_step) = (flutter(&sound.data), step(&sound.data));
    for ratio in [0.5f32, 0.8, 1.1, 1.5, 2.0] {
        let frames = (sound.frames() as f32 * ratio).round() as usize;
        let out = fit(&sound, frames, 0.0);
        assert_eq!(out.frames(), frames, "length to the sample at {ratio}");
        let held = |m: &[f32]| rms(&m[m.len() / 4..m.len() * 9 / 10]);
        let level = db(held(&out.data) / held(&sound.data));
        assert!(level.abs() <= 1.0, "at {ratio} the level is {level:.2} dB off");
        let moves = flutter(&out.data);
        assert!(moves <= own_flutter + 1.5, "at {ratio} the level flutters by {moves:.2} dB (the sound itself: {own_flutter:.2})");
        assert!(step(&out.data) <= own_step * 1.5, "at {ratio} there is a click: a step of {} against {own_step}", step(&out.data));
        // Still the same chord: what is no overtone of 110 Hz stays far below it.
        let middle = out.data.len() / 2;
        let stray = strangers(&out.data[middle - 8192..middle + 8192], 110.0, 48_000.0);
        assert!(stray < -30.0, "at {ratio} there are false tones at {stray:.1} dB");
    }
}

fn pitch(mono: &[f32], rate: f32) -> f32 {
    let ups: Vec<usize> = mono.windows(2).enumerate().filter(|(_, w)| w[0] < 0.0 && w[1] >= 0.0).map(|(i, _)| i).collect();
    (ups.len() - 1) as f32 * rate / (ups[ups.len() - 1] - ups[0]) as f32
}

#[test]
fn the_pitch_moves_without_the_length() {
    let tone = Sound::new(44_100, 1, (0..44_100).map(|i| 0.5 * (std::f32::consts::TAU * 441.0 * i as f32 / 44_100.0).sin()).collect());
    for (semitones, hz) in [(12.0f32, 882.0f32), (-12.0, 220.5), (7.0, 441.0 * 2f32.powf(7.0 / 12.0)), (24.0, 1764.0)] {
        let out = fit(&tone, 44_100, semitones);
        assert_eq!(out.frames(), 44_100, "the length stays at {semitones} semitones");
        let found = pitch(&out.data[4000..40_000], 44_100.0);
        assert!((found / hz - 1.0).abs() < 0.003, "{semitones} semitones give {found} Hz, not {hz}");
        let level = db(rms(&out.data[4000..40_000]) / rms(&tone.data[4000..40_000]));
        assert!(level.abs() <= 1.0, "{semitones} semitones change the level by {level:.2} dB");
    }
    // Both at once: half as long and a fifth up.
    let out = fit(&tone, 22_050, 7.0);
    let found = pitch(&out.data[2000..20_000], 44_100.0);
    assert!(out.frames() == 22_050 && (found / (441.0 * 2f32.powf(7.0 / 12.0)) - 1.0).abs() < 0.003, "{} frames at {found} Hz", out.frames());
}

fn song_with_loop(bpm: f64, fit: Option<Ticks>, semitones: f32) -> Project {
    let mut p = project();
    p.bpm = bpm;
    p.playlist.lanes.push(Lane { name: "audio".into(), mute: false });
    p.playlist.clips.push(Clip { id: 1, lane: 0, at: 0, len: 3840, from: 0, mute: false, what: ClipWhat::Audio { sample: 3, gain_db: 0.0, strip: 0, fade_in: 0, fade_out: 0, fit, semitones, tune: Vec::new() } });
    p
}

#[test]
fn a_fitted_clip_follows_the_tempo_of_the_song() {
    let mut bank = Bank::new();
    bank.insert(3, drum_loop());
    let before = mono(bank.get(3).expect("just put there"));
    for bpm in [96.0f64, 120.0, 150.0] {
        let out = left(&render(&song_with_loop(bpm, Some(3840), 0.0), &bank, RATE, None, None, &mut all).data);
        // One bar is 3840 ticks: every hit of the loop lies on its eighth note at any tempo.
        let bar = 240.0 / bpm as f32;
        assert!((out.len() as f32 - bar * RATE).abs() <= 64.0, "at {bpm} the clip is {} frames long, a bar has {}", out.len(), bar * RATE);
        for (k, start) in HITS.iter().enumerate() {
            let (was_at, _) = hit(&before, LOOP_RATE as f32, *start);
            let (is_at, _) = hit(&out, RATE, k as f32 * bar / 8.0);
            let late = (is_at - (k as f32 * bar / 8.0 + (was_at - start) * bar / 2.0)) * 1000.0;
            assert!(late.abs() <= 3.0, "at {bpm} hit {k} is {late:.2} ms from its eighth");
        }
    }
    // Without `fit` the same clip is as long as the file, whatever the tempo: the old meaning.
    let plain = left(&render(&song_with_loop(96.0, None, 0.0), &bank, RATE, None, None, &mut all).data);
    let (is_at, _) = hit(&plain, RATE, 1.0);
    assert!((is_at - 1.0).abs() < 0.003, "an unfitted clip moved with the tempo: its third kick is at {is_at} s");
}

#[test]
fn the_same_fit_is_worked_out_once_and_old_files_read_as_before() {
    let mut bank = Bank::new();
    bank.insert(3, drum_loop());
    let started = std::time::Instant::now();
    let (a, b) = (bank.fitted(3, 100_000, 0.0), bank.clone().fitted(3, 100_000, 0.0));
    eprintln!("two seconds of drums fitted in {:.1} ms", started.elapsed().as_secs_f64() * 1000.0);
    assert!(matches!((&a, &b), (Some(a), Some(b)) if Arc::ptr_eq(a, b)), "the second asking made the sound again");
    assert!(bank.fitted(9, 100, 0.0).is_none(), "a sample that is not there has no fitted form");
    // A sample replaced under the same number is another sound.
    bank.insert(3, pad());
    assert!(matches!((&a, bank.fitted(3, 100_000, 0.0)), (Some(a), Some(c)) if !Arc::ptr_eq(a, &c)));

    let old = r#"{"id":1,"lane":0,"at":0,"len":960,"what":{"kind":"audio","sample":3,"gainDb":0.0,"strip":0,"fadeIn":0,"fadeOut":0}}"#;
    let clip: Clip = serde_json::from_str(old).expect("a clip of today's files");
    assert!(matches!(clip.what, ClipWhat::Audio { fit: None, semitones, .. } if semitones == 0.0));
    let written = serde_json::to_string(&clip).expect("a clip can be written");
    assert!(!written.contains("fit") && !written.contains("semitones"), "unused fields are written: {written}");
    let new = serde_json::to_string(&song_with_loop(120.0, Some(7680), -3.0).playlist.clips[0]).expect("a clip can be written");
    assert!(new.contains(r#""fit":7680"#) && new.contains(r#""semitones":-3.0"#), "{new}");
    assert_eq!(serde_json::from_str::<Clip>(&new).expect("what was written reads").what, song_with_loop(120.0, Some(7680), -3.0).playlist.clips[0].what);
}
