//! What a musician would notice: notes on time, no clicks, no hanging notes, the same song every time.
mod common;
use common::*;
use vodkadaw_engine::model::*;
use vodkadaw_engine::{compile, render, Bank, Mode, Transport};
use std::sync::Arc;

fn all(_: f32) -> bool {
    true
}

#[test]
fn a_note_starts_on_its_frame() {
    for kind in ["synth", "drum", "fm", "pluck", "organ", "choir"] {
        let mut p = project();
        p.channels.push(channel(1, kind, &[]));
        song(&mut p, 1, 3840, &[note(480, 240, 60)]);
        let out = left(&play(&p, 20_000));
        let start = 480 * FPT;
        assert!(out[..start].iter().all(|v| *v == 0.0), "{kind}: sound before the note");
        assert!(out[start..start + 48].iter().any(|v| *v != 0.0), "{kind}: the note is late");
    }
}

#[test]
fn every_rate_of_a_sound_card_gives_the_same_music() {
    for rate in [44_100.0f32, 88_200.0, 96_000.0, 192_000.0] {
        let mut p = project();
        p.channels.push(sine(1));
        p.channels.push(channel(2, "drum", &[]));
        p.mixer[0].slots.push(slot("limiter", &[]));
        song(&mut p, 1, 1920, &[note(480, 900, 69)]);
        song(&mut p, 2, 1920, &[note(0, 200, 60)]);
        let tone = left(&render(&p, &Bank::new(), rate, None, Some(&[1]), &mut all).data);
        // Tick 480 at 120 is a quarter of a second, at any rate; the limiter's delay is taken off again.
        let start = (rate * 0.25) as usize;
        assert!(peak(&tone[..start - 2]) < 1e-6 && peak(&tone[start..start + (rate / 400.0) as usize]) > 0.01, "{rate} Hz: the note is not on its frame");
        let steady = &tone[start + (rate * 0.05) as usize..start + (rate * 0.4) as usize];
        let ups = steady.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f32 / 0.35;
        assert!((ups - 440.0).abs() < 3.0, "{rate} Hz: the A sounds at {ups} Hz");
        let both = render(&p, &Bank::new(), rate, None, None, &mut all);
        assert!(both.rate == rate as u32 && both.data.iter().all(|v| v.is_finite()) && both.peak() > 0.2);
    }
}

#[test]
fn swing_moves_every_second_step() {
    let mut p = project();
    p.swing = 1.0;
    p.channels.push(channel(1, "drum", &[]));
    song(&mut p, 1, 960, &[note(240, 120, 60)]);
    let out = left(&play(&p, 12_000));
    // A triplet feel: the second sixteenth comes a third of a step late, at tick 320.
    let start = 320 * FPT;
    assert!(out[..start].iter().all(|v| *v == 0.0));
    assert!(out[start..start + 48].iter().any(|v| *v != 0.0));
}

#[test]
fn a_chord_stops_when_it_should() {
    let mut p = project();
    p.channels.push(sine(1));
    song(&mut p, 1, 3840, &[note(0, 960, 57), note(0, 960, 60), note(0, 960, 64)]);
    let out = left(&play(&p, 60_000));
    let off = 960 * FPT;
    assert!(peak(&out[off - 2000..off]) > 0.1, "the chord should sound until its end");
    assert!(peak(&out[off + 12_000..]) < 1e-4, "the chord hangs: {}", peak(&out[off + 12_000..]));
}

/// The steepest step a 110 Hz tone of this level makes by itself is about 0.004; a click is far above that.
const SMOOTH: f32 = 0.012;

fn tone_project() -> Project {
    let mut p = project();
    p.channels.push(sine(1));
    song(&mut p, 1, 7680, &[note(0, 7000, 45), note(0, 7000, 52)]);
    p
}

#[test]
fn no_click_at_start_stop_seek_pause_and_loop_end() {
    let p = tone_project();
    let (mut engine, mut remote) = live(&p);
    let mut out = Vec::new();
    remote.transport(Transport::Play);
    fill(&mut engine, 9_000, &mut out);
    remote.transport(Transport::Seek(1920));
    fill(&mut engine, 9_001, &mut out);
    remote.transport(Transport::Pause);
    fill(&mut engine, 9_000, &mut out);
    remote.transport(Transport::Play);
    fill(&mut engine, 9_003, &mut out);
    remote.transport(Transport::Loop(Some((960, 1440))));
    remote.transport(Transport::Seek(960));
    fill(&mut engine, 40_000, &mut out);
    remote.transport(Transport::Stop);
    fill(&mut engine, 9_000, &mut out);
    assert!(peak(&out) > 0.1);
    assert!(jump(&out) < SMOOTH, "a click: {}", jump(&out));
}

#[test]
fn no_click_at_mute_or_a_new_plan() {
    let mut p = tone_project();
    p.mixer.push(strip(1));
    p.mixer[1].slots.push(slot("eq", &[("gain3", 6.0)]));
    p.channels[0].strip = 1;
    let (mut engine, mut remote) = live(&p);
    let mut out = Vec::new();
    remote.transport(Transport::Play);
    fill(&mut engine, 9_000, &mut out);
    let mut send = |p: &Project, out: &mut Vec<f32>| {
        remote.plan(Arc::new(compile(p, &Bank::new(), RATE)));
        fill(&mut engine, 9_000, out);
    };
    p.channels[0].mute = true;
    send(&p, &mut out);
    p.channels[0].mute = false;
    send(&p, &mut out);
    // The effect goes, the channel moves to the master, the strip goes, the tempo changes, the channel goes.
    p.mixer[1].slots.clear();
    send(&p, &mut out);
    p.channels[0].strip = 0;
    send(&p, &mut out);
    p.mixer.pop();
    send(&p, &mut out);
    p.bpm = 97.0;
    send(&p, &mut out);
    p.channels[0].volume_db = -9.0;
    p.channels[0].pan = 0.7;
    send(&p, &mut out);
    p.channels.clear();
    send(&p, &mut out);
    assert!(peak(&out) > 0.1);
    assert!(jump(&out) < SMOOTH, "a click: {}", jump(&out));
    assert!(peak(&out[out.len() - 4000..]) == 0.0, "the channel is gone but still sounds");
}

#[test]
fn a_new_plan_leaves_no_hanging_note() {
    let mut p = tone_project();
    let (mut engine, mut remote) = live(&p);
    let mut out = Vec::new();
    remote.transport(Transport::Play);
    fill(&mut engine, 9_000, &mut out);
    // The note is deleted while it sounds. It ends where it was to end, and nothing new starts.
    p.patterns[0].parts.clear();
    remote.plan(Arc::new(compile(&p, &Bank::new(), RATE)));
    fill(&mut engine, 7100 * FPT, &mut out);
    let out = left(&out);
    assert!(peak(&out[out.len() - 2000..]) < 1e-4, "the deleted note hangs");
}

#[test]
fn stop_is_silent_within_fifty_milliseconds() {
    let mut p = tone_project();
    p.mixer[0].slots.push(slot("reverb", &[("decay", 8.0)]));
    p.mixer[0].slots[0].mix = 0.5;
    let (mut engine, mut remote) = live(&p);
    let mut out = Vec::new();
    remote.transport(Transport::Play);
    fill(&mut engine, 30_000, &mut out);
    remote.transport(Transport::Stop);
    out.clear();
    fill(&mut engine, 12_000, &mut out);
    assert!(jump(&out) < SMOOTH);
    assert!(peak(&out[2 * 2400..]) == 0.0, "sound 50 ms after stop: {}", peak(&out[2 * 2400..]));
    assert_eq!(remote.state().at, 0.0);
}

#[test]
fn the_same_project_gives_the_same_samples() {
    let p = busy();
    let a = render(&p, &Bank::new(), RATE, None, None, &mut all);
    let b = render(&p, &Bank::new(), RATE, None, None, &mut all);
    assert!(a.frames() > 48_000 && peak(&a.data) > 0.05);
    assert!(a == b, "two renders differ");
}

#[test]
fn nothing_is_nan_or_above_the_ceiling() {
    let mut p = busy();
    for c in &mut p.channels {
        c.volume_db = 12.0;
    }
    p.mixer[0].volume_db = 12.0;
    let out = render(&p, &Bank::new(), RATE, None, None, &mut all);
    assert!(out.data.iter().all(|v| v.is_finite()));
    assert!(peak(&out.data) <= 0.9886 + 1e-6, "above the ceiling: {}", peak(&out.data));
    assert!(peak(&out.data) > 0.9, "this test should push the guard");
}

#[test]
fn live_and_export_are_equal() {
    let p = busy();
    let exported = render(&p, &Bank::new(), RATE, None, None, &mut all);
    let (mut engine, mut remote) = live(&p);
    remote.transport(Transport::Play);
    let mut out = Vec::new();
    // A sound card asks for whatever sizes it likes.
    for size in [441usize, 512, 1000, 37, 4096, 1, 64, 63].iter().cycle() {
        if out.len() >= 3840 * FPT * 2 {
            break;
        }
        fill(&mut engine, *size, &mut out);
    }
    let n = 3840 * FPT * 2;
    assert!(out[..n] == exported.data[..n], "live and export differ");
}

#[test]
fn pattern_mode_loops_and_live_notes_play_beside_it() {
    let mut p = project();
    p.channels.push(channel(1, "drum", &[]));
    p.channels.push(sine(2));
    song(&mut p, 1, 960, &[note(0, 120, 60)]);
    p.playlist.clips.clear();
    let (mut engine, mut remote) = live(&p);
    remote.transport(Transport::Mode(Mode::Pattern(1)));
    remote.transport(Transport::Play);
    let mut out = Vec::new();
    fill(&mut engine, 3 * 960 * FPT, &mut out);
    let l = left(&out);
    // The kick comes round on every turn of the pattern, on the frame.
    for turn in 0..3 {
        let at = turn * 960 * FPT;
        assert!(peak(&l[at..at + 480]) > 0.1, "no kick in turn {turn}");
        if turn > 0 {
            assert!(peak(&l[at - 480..at]) < peak(&l[at..at + 480]) * 0.5, "turn {turn} does not start with a new kick");
        }
    }
    let before = remote.state();
    assert!(before.playing && before.channels[0] > 0.1 && before.channels[1] == 0.0);
    remote.note(2, 69, 0.9);
    fill(&mut engine, 4800, &mut out);
    assert!(remote.state().channels[1] > 0.05, "the key does not sound");
    remote.note(2, 69, 0.0);
    fill(&mut engine, 24_000, &mut out);
    remote.state();
    fill(&mut engine, 4800, &mut out);
    assert!(remote.state().channels[1] < 1e-4, "the key hangs");
}

#[test]
fn a_closed_hat_chokes_the_open_one() {
    let mut p = project();
    p.channels.push(channel(1, "drum", &[("model", 6.0), ("decay", 0.9)]));
    p.channels.push(channel(2, "drum", &[("model", 5.0)]));
    p.channels[0].choke = 1;
    p.channels[1].choke = 1;
    song(&mut p, 1, 3840, &[note(0, 240, 60)]);
    song(&mut p, 2, 3840, &[note(480, 240, 60)]);
    let (mut engine, mut remote) = live(&p);
    remote.transport(Transport::Play);
    let mut out = Vec::new();
    fill(&mut engine, 480 * FPT, &mut out);
    assert!(remote.state().channels[0] > 0.02, "the open hat should ring");
    fill(&mut engine, 1200, &mut out);
    remote.state();
    fill(&mut engine, 2400, &mut out);
    assert!(remote.state().channels[0] < 1e-4, "the open hat rings on");
}

#[test]
fn the_808_glides_without_a_new_attack() {
    let mut p = project();
    p.channels.push(channel(1, "drum", &[("model", 1.0), ("glide", 0.05), ("punch", 0.0), ("bend", 0.0), ("drive", 0.0), ("decay", 1.0)]));
    let mut second = note(960, 960, 72);
    second.glide = true;
    song(&mut p, 1, 3840, &[note(0, 1000, 60), second]);
    let out = left(&play(&p, 1900 * FPT));
    let count = |from: usize, to: usize| out[from..to].windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f32 * RATE / (to - from) as f32;
    let (low, high) = (count(10_000, 22_000), count(36_000, 46_000));
    assert!((low - 65.4).abs() < 5.0, "first note at {low} Hz");
    assert!((high - 130.8).abs() < 8.0, "after the glide at {high} Hz");
    assert!(jump(&out[23_000..30_000].iter().flat_map(|v| [*v, *v]).collect::<Vec<_>>()) < 0.03, "the glide clicks");
}

#[test]
fn every_way_through_the_mixer_arrives_together() {
    // One short tone, heard twice: straight into the master, and over a strip with a limiter, which is late by itself.
    let mut p = project();
    p.mixer.push(strip(1));
    p.mixer[1].slots.push(slot("limiter", &[]));
    p.channels.push(sine(1));
    p.channels.push(sine(2));
    p.channels[1].strip = 1;
    song(&mut p, 1, 960, &[note(0, 120, 60)]);
    song(&mut p, 2, 960, &[note(0, 120, 60)]);
    let both = render(&p, &Bank::new(), RATE, None, None, &mut all);
    p.channels[1].mute = true;
    let one = render(&p, &Bank::new(), RATE, None, None, &mut all);
    // The two tones are the same sound: if they arrive together, both together are twice one of them.
    let (a, b) = (left(&both.data), left(&one.data));
    let worst = a.iter().zip(&b).take(4000).fold(0f32, |m, (x, y)| m.max((x - 2.0 * y).abs()));
    assert!(peak(&b) > 0.05 && worst < 1e-3, "the ways are {worst} apart");
}

#[test]
fn a_loop_in_the_mixer_is_refused_and_named() {
    let mut p = project();
    p.mixer.push(strip(1));
    p.mixer.push(strip(2));
    p.mixer[1].out = 2;
    p.mixer[2].sends.push(Send { to: 1, db: 0.0 });
    p.channels.push(channel(1, "nothing", &[]));
    let plan = compile(&p, &Bank::new(), RATE);
    assert!(plan.notes.iter().any(|n| n.contains("loop") && n.contains("Strip 2")), "{:?}", plan.notes);
    assert!(plan.notes.iter().any(|n| n.contains("no instrument")), "{:?}", plan.notes);
    // And it still plays.
    p.channels[0] = sine(1);
    p.channels[0].strip = 1;
    song(&mut p, 1, 960, &[note(0, 480, 60)]);
    assert!(peak(&play(&p, 9000)) > 0.05);
}

/// A small song with a bit of everything in it.
fn busy() -> Project {
    let mut p = project();
    p.swing = 0.3;
    p.mixer.push(strip(1));
    p.mixer.push(strip(2));
    p.mixer[1].slots = vec![slot("eq", &[("gain1", 3.0), ("gain4", -4.0)]), slot("comp", &[]), slot("drive", &[("amount", 0.3)])];
    p.mixer[1].sends.push(Send { to: 2, db: -9.0 });
    p.mixer[2].slots = vec![slot("reverb", &[]), slot("delay", &[]), slot("chorus", &[]), slot("phaser", &[]), slot("filter", &[("lfoDepth", 1.0)]), slot("gate", &[]), slot("width", &[])];
    let mut duck = slot("duck", &[]);
    duck.listens = Some(1);
    p.mixer[2].slots.push(duck);
    p.channels.push(channel(1, "drum", &[]));
    p.channels.push(channel(2, "drum", &[("model", 5.0)]));
    p.channels.push(channel(3, "synth", &[("voices1", 7.0), ("lfo2Wave", 4.0), ("lfo2Cutoff", 1.0), ("cutoff", 1500.0), ("filterEnv", 3.0)]));
    p.channels.push(channel(4, "fm", &[]));
    p.channels.push(channel(5, "pluck", &[]));
    p.channels.push(channel(6, "choir", &[]));
    p.channels.push(channel(7, "organ", &[]));
    p.channels[0].strip = 1;
    p.channels[1].strip = 1;
    p.channels[2].strip = 2;
    let beats: Vec<Note> = (0..4).map(|i| note(i * 960, 240, 60)).collect();
    let hats: Vec<Note> = (0..16).map(|i| note(i * 240, 120, 60)).collect();
    song(&mut p, 1, 3840, &beats);
    song(&mut p, 2, 3840, &hats);
    song(&mut p, 3, 3840, &[note(0, 1900, 48), note(0, 1900, 55), note(1920, 1900, 51)]);
    song(&mut p, 4, 3840, &[note(480, 400, 72), note(1440, 400, 75)]);
    song(&mut p, 5, 3840, &[note(0, 200, 60), note(960, 200, 64), note(1920, 200, 67)]);
    song(&mut p, 6, 3840, &[note(0, 3000, 60)]);
    song(&mut p, 7, 3840, &[note(1920, 1800, 48)]);
    p.automations.push(Automation { id: 1, name: "cut".into(), target: Target::Channel { id: 3, param: "cutoff".into() }, points: vec![Point { t: 0, v: 0.2, bend: 0.5 }, Point { t: 3840, v: 0.9, bend: 0.0 }] });
    p.playlist.clips.push(Clip { id: 99, lane: 0, at: 0, len: 3840, from: 0, mute: false, what: ClipWhat::Automation { automation: 1 } });
    p
}
