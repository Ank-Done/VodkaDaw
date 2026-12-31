//! What a review of the voice tools found, held down by tests: notes from a project file that make no sense cost
//! nothing, and an effect that listens to another strip hears it in step when an effect on the way is late.
mod common;
use common::*;
use std::time::Instant;
use vodkadaw_engine::dsp::pitch::track;
use vodkadaw_engine::dsp::psola::retune;
use vodkadaw_engine::model::*;
use vodkadaw_engine::{render, Bank, Sound};

const R: u32 = 48_000;

fn voice(seconds: usize) -> Vec<f32> {
    (0..R as usize * seconds).map(|i| (1..6).map(|k| (i as f32 * 220.0 * k as f32 * std::f32::consts::TAU / R as f32).sin() / k as f32).sum::<f32>() * 0.2).collect()
}
fn note(s: u32, e: u32, at: u32, len: u32) -> TuneNote {
    TuneNote { s, e, at, len, was: 57.0, pitch: 58.0, keep: 1.0, gain_db: 0.0 }
}

#[test]
fn notes_that_make_no_sense_are_left_out_and_cost_nothing() {
    let src = Sound::new(R, 1, voice(4));
    let pitch = track(&src.data, R);
    let good = note(48_000, 96_000, 48_000, 48_000);
    let wanted = retune(&src, &pitch, &[good]);
    assert_ne!(wanted.data, src.data, "the good note is moved");
    // A note that is to become ten minutes long, one of a whole day, one that ends after the recording, one that
    // starts after it, one that lies beyond its end, and one with a tone that is no number.
    let bad = [
        note(0, 24_000, 0, 28_800_000),
        note(0, 24_000, 0, u32::MAX),
        note(100_000, 400_000, 100_000, 300_000),
        note(900_000, 948_000, 900_000, 48_000),
        note(120_000, 144_000, 190_000, 24_000),
        TuneNote { pitch: f32::NAN, ..note(150_000, 170_000, 150_000, 20_000) },
        // Less than half and more than twice as long as it was sung.
        note(0, 24_000, 0, 6_000),
        note(0, 10_000, 0, 30_000),
    ];
    let started = Instant::now();
    for one in bad {
        let out = retune(&src, &pitch, &[one, good]);
        assert!(out.data == wanted.data, "{one:?} is left out and the good note beside it is still moved");
    }
    assert!(started.elapsed().as_secs_f64() < 20.0, "notes that make no sense took {:?}", started.elapsed());
    // A thousand notes on one spot are one note.
    let started = Instant::now();
    let out = retune(&src, &pitch, &vec![good; 1000]);
    assert!(out.data == wanted.data && started.elapsed().as_secs_f64() < 5.0, "a thousand notes on one spot took {:?}", started.elapsed());
    // Two that share a piece of the recording, or a place in the song: the first one stays.
    let over = retune(&src, &pitch, &[good, note(60_000, 120_000, 100_000, 60_000), note(100_000, 130_000, 70_000, 30_000)]);
    assert!(over.data == wanted.data, "a note that lies over another is left out");
}

fn clip(sample: u32, strip: u32, lane: u32) -> Clip {
    Clip { id: 10 + lane, lane, at: 0, len: 3840, from: 0, mute: false, what: ClipWhat::Audio { sample, gain_db: 0.0, strip, fade_in: 0, fade_out: 0, fit: None, semitones: 0.0, tune: Vec::new() } }
}

/// A steady tone on strip 2 with a ducker, and on strip 1 a burst that starts at frame 24 000 and lasts a quarter
/// of a second. `listens`: the ducker listens to strip 1.
fn duck_song(key_fx: &[&str], before_duck: &[&str], listens: bool) -> (Project, Bank) {
    let tone: Vec<f32> = (0..96_000).map(|i| (i as f32 * 220.0 * std::f32::consts::TAU / R as f32).sin() * 0.5).collect();
    let mut burst = vec![0f32; 96_000];
    for (i, v) in burst[24_000..36_000].iter_mut().enumerate() {
        *v = (i as f32 * 1000.0 * std::f32::consts::TAU / R as f32).sin() * 0.8;
    }
    let mut bank = Bank::new();
    bank.insert(1, Sound::new(R, 1, burst));
    bank.insert(2, Sound::new(R, 1, tone));
    let mut p = project();
    p.mixer.push(strip(1));
    p.mixer.push(strip(2));
    p.mixer[1].pan = -1.0;
    p.mixer[2].pan = 1.0;
    p.mixer[1].slots = key_fx.iter().map(|k| slot(k, &[])).collect();
    p.mixer[2].slots = before_duck.iter().map(|k| slot(k, &[])).collect();
    let mut duck = slot("duck", &[("depth", 1.0), ("threshold", -40.0)]);
    duck.listens = listens.then_some(1);
    p.mixer[2].slots.push(duck);
    p.playlist.lanes = vec![Lane { name: "a".into(), mute: false }, Lane { name: "b".into(), mute: false }];
    p.playlist.clips = vec![clip(1, 1, 0), clip(2, 2, 1)];
    (p, bank)
}
/// The loudest sample of the right side in the 240 frames from `at`.
fn level(stereo: &[f32], at: usize) -> f32 {
    stereo.chunks_exact(2).skip(at).take(240).map(|f| f[1].abs()).fold(0f32, f32::max)
}
/// The frame from which the right side is less than half as loud as `steady`.
fn dip(stereo: &[f32], steady: f32) -> Option<usize> {
    (12_000..stereo.len() / 2 - 240).step_by(16).find(|&at| level(stereo, at) < steady * 0.5)
}

/// The frame at which the tone on the right side gives way to the burst, in an export.
fn gives_way(key_fx: &[&str], before_duck: &[&str]) -> usize {
    let (p, bank) = duck_song(key_fx, before_duck, true);
    let out = render(&p, &bank, RATE, Some((0, 3840)), None, &mut |_| true);
    let steady = level(&out.data, 12_000);
    assert!(steady > 0.2, "the tone plays before the burst ({steady})");
    dip(&out.data, steady).expect("the tone gives way to the burst")
}

#[test]
fn a_key_chosen_while_the_song_plays_is_heard_in_step_at_once() {
    use std::sync::Arc;
    use vodkadaw_engine::{compile, engine, Transport};
    // The tuner stands before the ducker from the start; what the ducker listens to is chosen while it plays.
    let live = |first: bool| {
        let (p, bank) = duck_song(&[], &["tune"], true);
        let (plain, _) = duck_song(&[], &["tune"], false);
        let (mut engine, mut remote) = engine(RATE);
        remote.plan(Arc::new(compile(if first { &p } else { &plain }, &bank, RATE)));
        remote.transport(Transport::Play);
        let mut out = Vec::new();
        fill(&mut engine, 4800, &mut out);
        remote.plan(Arc::new(compile(&p, &bank, RATE)));
        fill(&mut engine, 60_000, &mut out);
        let steady = level(&out, 16_000);
        assert!(steady > 0.2, "the tone plays before the burst ({steady})");
        dip(&out, steady).expect("the tone gives way to the burst")
    };
    let (from_the_start, chosen_later) = (live(true), live(false));
    assert!(chosen_later.abs_diff(from_the_start) < 100, "chosen while it plays the tone gives way at frame {chosen_later}, chosen before at {from_the_start}");
}

#[test]
fn stop_empties_the_line_a_key_waits_in() {
    use std::sync::Arc;
    use vodkadaw_engine::{compile, engine, Transport};
    let (p, bank) = duck_song(&[], &["tune"], true);
    let (mut engine, mut remote) = engine(RATE);
    remote.plan(Arc::new(compile(&p, &bank, RATE)));
    remote.transport(Transport::Play);
    let mut first = Vec::new();
    fill(&mut engine, 30_000, &mut first);
    // Stopped in the middle of the burst: the last 31 ms of it wait in the key's line.
    // Play follows at once: the song starts again as soon as the 50 ms of the stop are over, and what the line
    // held of the fading burst must not be heard by the ducker then.
    remote.transport(Transport::Stop);
    remote.transport(Transport::Play);
    let mut second = Vec::new();
    fill(&mut engine, 16_000, &mut second);
    let (was, now) = (level(&first, 4000), level(&second, 2400 + 4000));
    assert!(was > 0.2 && (now - was).abs() < was * 0.1, "after a stop the song starts as it did the first time: {now} against {was}");
}

#[test]
fn an_effect_that_listens_hears_its_key_in_step_when_an_effect_is_late() {
    let plain = gives_way(&[], &[]);
    assert!((24_000..30_000).contains(&plain), "without late effects the tone gives way at frame {plain}");
    // The tone goes through the tuner (30.8 ms late) before the ducker: the key waits for it.
    let late_tone = gives_way(&[], &["tune"]);
    assert!(late_tone.abs_diff(plain) < 200, "with a tuner before the ducker the tone gives way at {late_tone}, without at {plain}");
    // The key itself is late: the tone waits for it.
    let late_key = gives_way(&["tune"], &[]);
    assert!(late_key.abs_diff(plain) < 400, "with a tuner on the key the tone gives way at {late_key}, without at {plain}");
    // A limiter's 2.5 ms count the same way.
    let limited = gives_way(&["limiter"], &[]);
    assert!(limited.abs_diff(plain) < 60, "with a limiter on the key the tone gives way at {limited}, without at {plain}");
}

/// The page has a check of its own (`checkTune` in app/ui/src/model/check.ts). Its test writes lists of notes, good
/// and bad, with the ones the page keeps; the engine must keep the same ones. A note that only one of the two
/// keeps is a note on the screen that is not heard, or the other way round.
#[test]
fn the_engine_and_the_page_drop_the_same_notes() {
    #[derive(serde::Deserialize)]
    struct Case {
        frames: usize,
        notes: Vec<TuneNote>,
        kept: Vec<usize>,
    }
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/tune_cases.json")).expect("the lists the page's test wrote");
    let cases: Vec<Case> = serde_json::from_str(&text).expect("lists of notes");
    assert!(cases.len() >= 200);
    for (k, case) in cases.iter().enumerate() {
        let sane = vodkadaw_engine::dsp::psola::sane(&case.notes, case.frames);
        // The page gives them in the order of the list, the engine in the order of where they lie.
        let mut wanted: Vec<TuneNote> = case.kept.iter().map(|i| case.notes[*i]).collect();
        wanted.sort_by_key(|n| (n.at, n.s));
        let places = |all: &[TuneNote]| all.iter().map(|n| (n.s, n.e, n.at, n.len, n.was, n.pitch)).collect::<Vec<_>>();
        assert_eq!(places(&sane), places(&wanted), "list {k} of {} frames: {:?}", case.frames, case.notes);
    }
}
