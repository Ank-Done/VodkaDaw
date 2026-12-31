//! `multi`, the instrument made of recordings: the right recording for a key and a strength, takes in turn, the
//! blend between two recorded keys, loops, legato, a pack that is not there, and no memory asked for while it plays.
mod common;
use common::measure::look;
use common::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use vodkadaw_engine::model::Project;
use vodkadaw_engine::pack::{self, Pack, PackInfo};
use vodkadaw_engine::{compile, engine, render, Bank, Sound, Transport};

struct Counting;
static ASKED: AtomicUsize = AtomicUsize::new(0);
thread_local! {
    static WATCH: Cell<bool> = const { Cell::new(false) };
}
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if WATCH.with(|w| w.get()) {
            ASKED.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if WATCH.with(|w| w.get()) {
            ASKED.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { System.dealloc(ptr, layout) }
    }
}
#[global_allocator]
static COUNTING: Counting = Counting;

fn hz(key: f32) -> f32 {
    440.0 * 2f32.powf((key - 69.0) / 12.0)
}
/// A pure tone on a key, as a recording of that key would be: `seconds` long at a rate of its own.
fn tone(key: u8, rate: u32, seconds: f32, level: f32) -> Arc<Sound> {
    let step = hz(key as f32) / rate as f32;
    Arc::new(Sound::new(rate, 1, (0..(seconds * rate as f32) as usize).map(|i| (i as f32 * step * std::f32::consts::TAU).sin() * level).collect()))
}
/// Installs a pack whose zones are written as JSON and whose sounds come from `sound(file name)`.
fn install(id: &str, zones: &str, sound: impl Fn(&str) -> Arc<Sound>) {
    let json = format!(r#"{{"format":1,"id":"{id}","name":{{"es":"Prueba","en":"Test"}},"group":"strings","licence":"CC0-1.0","zones":[{zones}]}}"#);
    let built = Pack::build(PackInfo::read(&json).expect("the description reads"), &mut |name| Ok(sound(name))).expect("the pack builds");
    pack::install(built);
}
fn song_of(id: &str, params: &[(&str, f32)], notes: &[vodkadaw_engine::model::Note]) -> Project {
    let mut p = project();
    p.channels.push(channel(1, "multi", params));
    p.channels[0].instrument.pack = Some(id.to_string());
    p.channels[0].volume_db = -12.0;
    song(&mut p, 1, 4 * 3840, notes);
    p
}
fn play_pack(id: &str, params: &[(&str, f32)], notes: &[vodkadaw_engine::model::Note]) -> Sound {
    render(&song_of(id, params, notes), &Bank::new(), RATE, None, None, &mut |_| true)
}
fn at(sound: &Sound, seconds: f32, long: f32) -> Vec<f32> {
    let (a, b) = ((seconds * RATE) as usize, ((seconds + long) * RATE) as usize);
    left(&sound.data)[a.min(sound.frames())..b.min(sound.frames())].to_vec()
}
/// `file`: "k60-r44100-l50" is a tone on key 60 at 44.1 kHz, half as loud.
fn by_name(file: &str) -> Arc<Sound> {
    let part = |c: char, def: f32| file.trim_end_matches(".flac").split('-').find_map(|p| p.strip_prefix(c)).and_then(|v| v.parse::<f32>().ok()).unwrap_or(def);
    tone(part('k', 60.0) as u8, part('r', 48_000.0) as u32, part('s', 2.0), part('l', 50.0) / 100.0)
}

#[test]
fn every_key_sounds_at_its_pitch_from_the_recording_made_for_it() {
    // Three recordings an octave apart, each at another sample rate.
    install("multi-keys", r#"{"file":"k48-r32000.flac","root":48},{"file":"k60-r44100.flac","root":60},{"file":"k72-r48000.flac","root":72,"fine":0}"#, by_name);
    for key in [40u8, 48, 53, 55, 60, 66, 67, 72, 84] {
        let out = play_pack("multi-keys", &[("blend", 0.0)], &[note(0, 1920, key)]);
        let found = look(&out, 0.4).pitch_hz.unwrap_or(0.0);
        let cents = 1200.0 * (found / hz(key as f32)).log2();
        assert!(cents.abs() < 8.0, "key {key} sounds {cents:.1} cents off ({found:.1} Hz)");
    }
    // A recording that is 40 cents sharp, and says so, is played in tune.
    install("multi-fine", r#"{"file":"sharp.flac","root":60,"fine":40}"#, |_| {
        let step = hz(60.4) / 48_000.0;
        Arc::new(Sound::new(48_000, 1, (0..96_000).map(|i| (i as f32 * step * std::f32::consts::TAU).sin() * 0.5).collect()))
    });
    let found = look(&play_pack("multi-fine", &[], &[note(0, 1920, 60)]), 0.4).pitch_hz.unwrap_or(0.0);
    assert!((1200.0 * (found / hz(60.0)).log2()).abs() < 8.0, "the sharp recording plays at {found:.1} Hz");
}

#[test]
fn a_soft_note_and_a_hard_note_get_their_own_recordings() {
    // Soft is recorded quiet, loud is recorded loud; one key has only the loud one.
    let zones = r#"{"file":"k60-l10.flac","root":60,"low":0,"high":63,"velLow":1,"velHigh":80},{"file":"k60-l80.flac","root":60,"low":0,"high":63,"velLow":81,"velHigh":127},{"file":"k67-l80.flac","root":67,"low":64,"high":127,"velLow":81,"velHigh":127}"#;
    install("multi-strengths", zones, by_name);
    let level = |key: u8, vel: f32| {
        let mut n = note(0, 1920, key);
        n.v = vel;
        rms(&at(&play_pack("multi-strengths", &[("velocity", 0.0), ("velBright", 0.0)], &[n]), 0.2, 0.5))
    };
    let (soft, hard) = (level(60, 0.3), level(60, 0.95));
    assert!((db(hard / soft) - 18.06).abs() < 1.0, "the loud recording is {} dB over the soft one, not the 18 dB between them", db(hard / soft));
    // No soft recording for this key: the loud one of the right key plays, not silence and not a wrong key.
    let alone = play_pack("multi-strengths", &[("velocity", 0.0), ("velBright", 0.0)], &[{ let mut n = note(0, 1920, 67); n.v = 0.3; n }]);
    assert!(rms(&at(&alone, 0.2, 0.5)) > soft * 4.0, "a soft note on a key with only a loud recording is silent");
    let found = look(&alone, 0.4).pitch_hz.unwrap_or(0.0);
    assert!((1200.0 * (found / hz(67.0)).log2()).abs() < 8.0, "{found}");
}

#[test]
fn takes_of_one_note_are_played_in_turn() {
    install("multi-takes", r#"{"file":"k60-l20-s0.4.flac","root":60},{"file":"k60-l40-s0.4.flac","root":60},{"file":"k60-l80-s0.4.flac","root":60}"#, by_name);
    let notes: Vec<_> = (0..6).map(|i| note(i * 960, 480, 60)).collect();
    let levels = |robin: f32| -> Vec<i32> {
        let out = play_pack("multi-takes", &[("robin", robin), ("velocity", 0.0), ("velBright", 0.0), ("release", 0.01)], &notes);
        (0..6).map(|i| (db(rms(&at(&out, i as f32 * 0.5 + 0.05, 0.15))) / 3.0).round() as i32).collect()
    };
    let turned = levels(1.0);
    assert_eq!(turned[0], turned[3]);
    assert_eq!(turned[1], turned[4]);
    assert!(turned[1] - turned[0] == 2 && turned[2] - turned[1] == 2, "three takes 6 dB apart, in turn: {turned:?}");
    let fixed = levels(0.0);
    assert!(fixed.iter().all(|l| *l == fixed[0]), "with the turns off, always the first take: {fixed:?}");
}

#[test]
fn between_two_recorded_keys_both_sound_and_at_a_recorded_key_only_its_own() {
    // The upper recording is silence, so what is heard says how much of the lower one plays.
    install("multi-blend", r#"{"file":"k60.flac","root":60},{"file":"quiet.flac","root":72}"#, |name| if name.starts_with('q') { Arc::new(Sound::new(48_000, 1, vec![0.0; 96_000])) } else { by_name(name) });
    let level = |key: u8, blend: f32| rms(&at(&play_pack("multi-blend", &[("blend", blend), ("velocity", 0.0)], &[note(0, 1920, key)]), 0.2, 0.5));
    let whole = level(60, 1.0);
    assert!((db(level(60, 0.0) / whole)).abs() < 0.1);
    // Halfway (key 66) with the blend wide open: equal parts, each 3 dB down.
    assert!((db(level(66, 1.0) / whole) + 3.0).abs() < 0.5, "halfway the lower recording is at {} dB", db(level(66, 1.0) / whole));
    // A quarter of the way up: mostly the lower one. With no blend: only the lower one.
    let quarter = db(level(63, 1.0) / whole);
    assert!(quarter < -0.2 && quarter > -1.5, "{quarter}");
    assert!((db(level(66, 0.0) / whole)).abs() < 0.2, "without blend a key has one recording");
    // A narrow blend leaves the keys near a recording alone.
    assert!((db(level(62, 0.3) / whole)).abs() < 0.1);
}

#[test]
fn a_held_note_repeats_its_loop_without_a_click_and_ends_when_let_go() {
    // Half a second of tone with a loop of whole waves; the same without one.
    let waves = |n: f32| (n * 48_000.0 / hz(57.0)).round() as u32;
    let (a, b) = (waves(40.0), waves(100.0));
    install("multi-loop", &format!(r#"{{"file":"k57-s0.5.flac","root":57,"loopStart":{a},"loopEnd":{b},"loopFade":256}}"#), by_name);
    install("multi-once", r#"{"file":"k57-s0.5.flac","root":57}"#, by_name);
    let held = play_pack("multi-loop", &[("release", 0.05)], &[note(0, 2 * 3840, 57)]);
    assert!(rms(&at(&held, 3.0, 0.5)) > 0.5 * rms(&at(&held, 0.1, 0.3)), "the loop does not carry the note");
    // The biggest step of the tone itself is its slope at a crossing; the loop adds nothing beyond it.
    let own = 0.5 * 0.2512 * std::f32::consts::TAU * hz(57.0) / RATE;
    assert!(jump(&held.data[9600..(3.5 * RATE) as usize * 2]) < own * 1.3, "the loop clicks: a step of {}", jump(&held.data[9600..(3.5 * RATE) as usize * 2]));
    assert!(peak(&at(&held, 4.5, 0.5)) < 1e-3, "the note goes on after its key was let go");
    let once = play_pack("multi-once", &[], &[note(0, 2 * 3840, 57)]);
    assert!(peak(&at(&once, 0.7, 1.0)) < 1e-4, "a recording without a loop plays once");
    assert!(jump(&once.data) < own * 1.3, "the end of a recording clicks");
}

#[test]
fn legato_joins_two_notes_into_one_voice() {
    let (a, b) = (4800, 48_000);
    install("multi-legato", &format!(r#"{{"file":"k60.flac","root":60,"loopStart":{a},"loopEnd":{b},"loopFade":2048}},{{"file":"k67.flac","root":67,"loopStart":{a},"loopEnd":{b},"loopFade":2048}}"#), by_name);
    // The second note starts while the first is held.
    let notes = [note(0, 2880, 60), note(1920, 1920, 67)];
    let voices_at = |legato: f32| {
        let p = song_of("multi-legato", &[("legato", legato), ("glide", 0.05), ("release", 0.3)], &notes);
        let (mut engine, mut remote) = engine(RATE);
        remote.plan(Arc::new(compile(&p, &Bank::new(), RATE)));
        remote.transport(Transport::Play);
        let mut out = Vec::new();
        // Shortly before the first key is let go (1.5 s), well after the second note began (1 s).
        fill(&mut engine, (1.45 * RATE) as usize, &mut out);
        (remote.state().voices, out)
    };
    let (joined, sound) = voices_at(1.0);
    let (apart, _) = voices_at(0.0);
    assert_eq!((joined, apart), (1, 2), "with legato the old note makes way for the new one");
    // The change is a crossfade: the level never drops out and nothing clicks.
    let around = &left(&sound)[(0.98 * RATE) as usize..(1.12 * RATE) as usize];
    let quietest = around.chunks(480).map(rms).fold(f32::MAX, f32::min);
    assert!(quietest > 0.3 * rms(&left(&sound)[24_000..43_200]), "the sound drops out between the notes");
    assert!(jump(&sound) < 0.02, "the change of note clicks: {}", jump(&sound));
}

#[test]
fn attack_release_vibrato_and_brightness_do_what_they_say() {
    install("multi-knobs", r#"{"file":"k57.flac","root":57,"loopStart":4800,"loopEnd":90000}"#, |_| {
        // A bright recording: a tone with strong overtones.
        let step = hz(57.0) / 48_000.0;
        Arc::new(Sound::new(48_000, 1, (0..96_000).map(|i| (1..=20).map(|h| (i as f32 * step * h as f32 * std::f32::consts::TAU).sin() / h as f32).sum::<f32>() * 0.25).collect()))
    });
    let one = |params: &[(&str, f32)]| play_pack("multi-knobs", params, &[note(0, 1920, 57)]);
    let slow = one(&[("attack", 0.5)]);
    assert!(rms(&at(&slow, 0.05, 0.05)) < 0.3 * rms(&at(&slow, 0.7, 0.2)), "a slow attack starts at once");
    let (short, long) = (one(&[("release", 0.02)]), one(&[("release", 2.0)]));
    assert!(peak(&at(&short, 1.2, 0.3)) < 1e-3 && rms(&at(&long, 1.2, 0.3)) > 0.01, "the release knob does not set how a note ends");
    let (open, dull) = (look(&one(&[("bright", 1.0), ("velBright", 0.0)]), 0.4), look(&one(&[("bright", 0.3), ("velBright", 0.0)]), 0.4));
    assert!(dull.centroid_hz < 0.8 * open.centroid_hz, "brightness {} against {}", dull.centroid_hz, open.centroid_hz);
    // Vibrato moves the pitch up and down: the tone is no longer one sharp line.
    let (still, moved) = (one(&[("vibrato", 0.0)]), one(&[("vibrato", 80.0), ("vibDelay", 0.0)]));
    let line = |s: &Sound| { let sp = spectrum(&at(s, 0.3, 0.6)[..16_384]); let top = sp.iter().cloned().fold(0f32, f32::max); sp.iter().filter(|v| **v > top * 0.25).count() };
    assert!(line(&moved) > line(&still), "vibrato changes nothing");
}

#[test]
fn a_song_whose_pack_is_not_there_opens_says_so_and_plays_the_rest() {
    let mut p = song_of("multi-nowhere", &[], &[note(0, 960, 60)]);
    p.channels.push(sine(2));
    song(&mut p, 2, 3840, &[note(0, 960, 69)]);
    let plan = compile(&p, &Bank::new(), RATE);
    assert!(plan.notes.iter().any(|n| n.contains("multi-nowhere") && n.contains("not installed")), "{:?}", plan.notes);
    let out = render(&p, &Bank::new(), RATE, None, None, &mut |_| true);
    assert!(peak(&out.data) > 0.01, "the rest of the song is silent too");
    // The pack's id is kept in the file, and a song without one reads and writes as it always did.
    let json = serde_json::to_string(&p).expect("writes");
    assert!(json.contains(r#""pack":"multi-nowhere""#));
    let back: Project = serde_json::from_str(&json).expect("reads");
    assert_eq!(back, p);
    let mut plain = project();
    plain.channels.push(sine(1));
    assert!(!serde_json::to_string(&plain).expect("writes").contains("pack"));
}

#[test]
fn a_pack_is_a_preset_of_the_catalog_only_while_it_is_there() {
    install("multi-listed", r#"{"file":"k60.flac","root":60}"#, by_name);
    let found = vodkadaw_engine::catalog().presets.into_iter().find(|p| p.pack.as_deref() == Some("multi-listed")).expect("the pack is a preset");
    assert_eq!((found.id.as_str(), found.kind.as_str(), found.group.as_str()), ("pack.multi-listed", "multi", "strings"));
    pack::remove("multi-listed");
    assert!(!vodkadaw_engine::catalog().presets.iter().any(|p| p.pack.as_deref() == Some("multi-listed")));
}

#[test]
fn playing_a_pack_asks_for_no_memory() {
    install("multi-realtime", r#"{"file":"k48-l30.flac","root":48,"velHigh":80},{"file":"k48-l60.flac","root":48,"velLow":81},{"file":"k60-l30.flac","root":60,"loopStart":4800,"loopEnd":48000,"loopFade":480},{"file":"k60-l31.flac","root":60,"loopStart":4800,"loopEnd":48000,"loopFade":480},{"file":"k72-r44100.flac","root":72}"#, by_name);
    let notes: Vec<_> = (0..64).map(|i| { let mut n = note(i * 120, 400, 40 + (i * 7 % 45) as u8); n.v = 0.2 + 0.8 * (i % 5) as f32 / 4.0; n.glide = i % 9 == 0; n }).collect();
    let p = song_of("multi-realtime", &[("vibrato", 30.0), ("bright", 0.6), ("blend", 1.0)], &notes);
    let (mut engine, mut remote) = engine(RATE);
    let mut buf = vec![0f32; 512 * 2];
    remote.plan(Arc::new(compile(&p, &Bank::new(), RATE)));
    remote.transport(Transport::Play);
    let mut loud = 0f32;
    for block in 0..400 {
        if block == 150 {
            remote.param(&vodkadaw_engine::model::Target::Channel { id: 1, param: "legato".into() }, 1.0);
        }
        if block % 50 == 20 {
            remote.note(1, 62, 0.9);
        }
        if block % 50 == 45 {
            remote.note(1, 62, 0.0);
        }
        WATCH.with(|w| w.set(true));
        engine.fill(&mut buf);
        WATCH.with(|w| w.set(false));
        loud = buf.iter().fold(loud, |m, v| m.max(v.abs()));
    }
    assert!(loud > 0.01, "nothing was played");
    assert_eq!(ASKED.load(Ordering::Relaxed), 0, "the sound thread asked for memory while a pack played");
}
