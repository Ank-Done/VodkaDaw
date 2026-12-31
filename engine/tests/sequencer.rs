//! Clips, automations, loops, sound files and the sampler: what is placed in the playlist is what is heard.
mod common;
use common::*;
use vodkadaw_engine::model::*;
use vodkadaw_engine::{compile, render, Bank, Sound, Transport};
use std::sync::Arc;

fn all(_: f32) -> bool {
    true
}
/// The frames on which something starts after silence or near-silence: a sudden rise of the level.
fn onsets(mono: &[f32], above: f32) -> Vec<usize> {
    let mut found = Vec::new();
    let mut i = 256;
    while i < mono.len() {
        if mono[i].abs() > above && peak(&mono[i - 256..i - 8]) < above * 0.5 {
            found.push(i);
            i += 2000;
        }
        i += 1;
    }
    found
}
/// The pitch of a steady tone, from how often it passes zero upwards.
fn pitch(mono: &[f32]) -> f32 {
    let ups: Vec<usize> = mono.windows(2).enumerate().filter(|(_, w)| w[0] < 0.0 && w[1] >= 0.0).map(|(i, _)| i).collect();
    if ups.len() < 2 {
        return 0.0;
    }
    (ups.len() - 1) as f32 * RATE / (ups[ups.len() - 1] - ups[0]) as f32
}

#[test]
fn a_pattern_repeats_inside_its_clip_and_is_cut_at_both_ends() {
    let mut p = project();
    // A tick sound: short, so each one is a separate start.
    p.channels.push(channel(1, "drum", &[("model", 13.0)]));
    p.channels.push(sine(2));
    song(&mut p, 1, 960, &[note(0, 100, 60), note(480, 100, 60)]);
    song(&mut p, 2, 960, &[note(480, 600, 69)]);
    // Both clips start a beat into the song, half a beat into the pattern, and last two and a half rounds.
    for clip in &mut p.playlist.clips {
        (clip.at, clip.len, clip.from) = (960, 2400, 480);
    }
    let ticks = render(&p, &Bank::new(), RATE, None, Some(&[1]), &mut all);
    let found: Vec<usize> = onsets(&left(&ticks.data), 0.02).iter().map(|f| (*f as f32 / FPT as f32).round() as usize).collect();
    assert_eq!(found, vec![960, 1440, 1920, 2400, 2880], "ticks of the song on which the tick sound starts");
    // The long note: it sounds from the pattern's second half into the next round, and the last one is let go
    // where the clip ends (tick 3360), not where the note would end (3480).
    let tone = left(&render(&p, &Bank::new(), RATE, None, Some(&[2]), &mut all).data);
    assert!(peak(&tone[..960 * FPT]) == 0.0);
    assert!(peak(&tone[1500 * FPT..1550 * FPT]) > 0.1, "a note may ring past the end of its pattern's round");
    assert!(peak(&tone[3300 * FPT..3355 * FPT]) > 0.1);
    assert!(peak(&tone[3360 * FPT + 4800..]) < 1e-3, "the note should end with its clip");
    // A muted clip and a muted lane are silent.
    p.playlist.clips[0].mute = true;
    assert_eq!(render(&p, &Bank::new(), RATE, None, Some(&[1]), &mut all).peak(), 0.0);
}

#[test]
fn an_automation_moves_a_knob_along_its_bent_way() {
    for (bend, want_db) in [(0.0f32, -24.0f32), (0.5, -60.0 + 72.0 * 0.5f32.powf(2.5)), (-0.5, -60.0 + 72.0 * (1.0 - 0.5f32.powf(2.5)))] {
        let mut p = project();
        p.channels.push(sine(1));
        song(&mut p, 1, 3840, &[note(0, 3840, 69)]);
        let plain = left(&render(&p, &Bank::new(), RATE, None, None, &mut all).data);
        p.automations.push(Automation { id: 1, name: "vol".into(), target: Target::Channel { id: 1, param: "volumeDb".into() }, points: vec![Point { t: 0, v: 0.0, bend }, Point { t: 3840, v: 1.0, bend: 0.0 }] });
        p.playlist.clips.push(Clip { id: 9, lane: 0, at: 0, len: 3840, from: 0, mute: false, what: ClipWhat::Automation { automation: 1 } });
        let moved = left(&render(&p, &Bank::new(), RATE, None, None, &mut all).data);
        // Half way: the fader goes from -60 to +12 dB.
        let mid = 1920 * FPT;
        let got = db(peak(&moved[mid - 120..mid + 120]) / peak(&plain[mid - 120..mid + 120]));
        assert!((got - want_db).abs() < 0.4, "bend {bend}: half way the fader stands at {got} dB, expected {want_db}");
        assert!(peak(&moved[..2400]) < 1e-3, "it starts from silence");
        assert!(jump(&moved.iter().flat_map(|v| [*v, *v]).collect::<Vec<_>>()) < 0.2);
    }
}

#[test]
fn a_loop_comes_round_on_the_frame_and_a_seek_lands_on_it() {
    let mut p = project();
    p.channels.push(channel(1, "drum", &[("model", 13.0)]));
    song(&mut p, 1, 3840, &[note(0, 100, 60), note(960, 100, 60), note(1440, 100, 60)]);
    let (mut engine, mut remote) = live(&p);
    // Loop the second beat: its tick sound is at the start of every round, 12000 frames apart.
    remote.transport(Transport::Loop(Some((960, 1440))));
    remote.transport(Transport::Seek(960));
    remote.transport(Transport::Play);
    let mut out = Vec::new();
    for _ in 0..100 {
        fill(&mut engine, 487, &mut out);
    }
    // Some silence in front, so that a start on the very first frame is seen as a start.
    let padded: Vec<f32> = std::iter::repeat_n(0.0, 300).chain(left(&out)).collect();
    let found: Vec<usize> = onsets(&padded, 0.02).iter().map(|f| f - 300).collect();
    assert!(found[0] < 4, "{found:?}");
    assert_eq!(&found[..4], &[0, 12_000, 24_000, 36_000].map(|f| f + (found[0])), "{found:?}");
    let at = remote.state().at;
    assert!((960.0..1440.0).contains(&at), "the player stands at tick {at}, outside the loop");
    // A seek while playing: the next sound is the one at the new place, on its frame.
    remote.transport(Transport::Loop(None));
    fill(&mut engine, 5000, &mut out);
    out.clear();
    remote.transport(Transport::Seek(1400));
    fill(&mut engine, 4000, &mut out);
    let found = onsets(&left(&out), 0.02);
    // The engine was up to a block ahead when the seek came: the sound at tick 1440 is 1000 frames after it.
    assert!(found.len() == 1 && (1000..1000 + 64).contains(&found[0]), "{found:?}");
}

fn bank_with_tone() -> Bank {
    let mut bank = Bank::new();
    // One second of 441 Hz at 44.1 kHz, mono: another rate than the engine's, as most files have.
    let data: Vec<f32> = (0..44_100).map(|i| 0.5 * (std::f32::consts::TAU * 441.0 * i as f32 / 44_100.0).sin()).collect();
    bank.insert(7, Sound::new(44_100, 1, data));
    // A ramp, to see which way a sound is played and which part of it.
    bank.insert(8, Sound::new(48_000, 1, (0..48_000).map(|i| i as f32 / 48_000.0).collect()));
    bank
}

#[test]
fn a_sound_file_in_the_playlist_plays_where_it_is_placed() {
    let bank = bank_with_tone();
    let mut p = project();
    p.playlist.lanes.push(Lane { name: "audio".into(), mute: false });
    // From tick 480 for one beat, starting half a beat into the file.
    p.playlist.clips.push(Clip { id: 1, lane: 0, at: 480, len: 960, from: 480, mute: false, what: ClipWhat::Audio { sample: 7, gain_db: -6.0, strip: 0, fade_in: 0, fade_out: 0, fit: None, semitones: 0.0, tune: Vec::new() } });
    let out = left(&render(&p, &bank, RATE, None, None, &mut all).data);
    let (start, end) = (480 * FPT, 1440 * FPT);
    assert!(peak(&out[..start]) == 0.0 && out.len() <= end + 64, "it plays from its place to its end: {} frames", out.len());
    // The pitch is the file's own although the rates differ, and the level is the clip's.
    let middle = &out[start + 2000..end - 2000];
    assert!((pitch(middle) - 441.0).abs() < 0.5, "pitch {}", pitch(middle));
    assert!((peak(middle) / 0.25 - 1.0).abs() < 0.01, "level {}", peak(middle));
    assert!(jump(&out.iter().flat_map(|v| [*v, *v]).collect::<Vec<_>>()) < 0.03, "the cut ends click");
    // A missing file is named and left out.
    let plan = compile(&p, &Bank::new(), RATE);
    assert!(plan.notes.iter().any(|n| n.contains("sample 7")), "{:?}", plan.notes);
}

#[test]
fn the_sampler_plays_pitches_loops_slices_and_backwards() {
    let bank = bank_with_tone();
    let play = |sample: u32, params: &[(&str, f32)], notes: &[Note]| {
        let mut p = project();
        p.channels.push(channel(1, "sampler", params));
        // Every note as loud as the file, however hard it is hit.
        p.channels[0].instrument.params.insert("velocity".into(), 0.0);
        p.channels[0].instrument.sample = Some(sample);
        song(&mut p, 1, 3840, notes);
        left(&render(&p, &bank, RATE, None, None, &mut all).data)
    };
    // At the root key the file's own pitch; an octave up twice that, and no false tones from reading between samples.
    let own = play(7, &[], &[note(0, 900, 60)]);
    assert!((pitch(&own[2000..20_000]) - 441.0).abs() < 0.5, "pitch at the root: {}", pitch(&own[2000..20_000]));
    let up = play(7, &[], &[note(0, 400, 72)]);
    assert!((pitch(&up[2000..16_000]) - 882.0).abs() < 1.0, "an octave up: {}", pitch(&up[2000..16_000]));
    let fifth = play(7, &[], &[note(0, 900, 67)]);
    let stray = strangers(&fifth[2000..2000 + 16_384], 441.0 * 2f32.powf(7.0 / 12.0), RATE);
    assert!(stray < -70.0, "reading between the samples adds false tones at {stray} dB");
    // Without a loop the sound ends with the file; with one it lasts as long as the key is held.
    let once = play(7, &[], &[note(0, 3800, 60)]);
    assert!(peak(&once[50_000..]) < 1e-3, "the file is one second long");
    let looped = play(7, &[("loop", 1.0), ("loopStart", 0.2), ("loopEnd", 0.8)], &[note(0, 3800, 60)]);
    assert!(peak(&looped[80_000..90_000]) > 0.3, "the loop should keep sounding");
    assert!((pitch(&looped[40_000..90_000]) - 441.0).abs() < 1.0, "the loop's seam changes the pitch: {}", pitch(&looped[40_000..90_000]));
    assert!(jump(&looped.iter().flat_map(|v| [*v, *v]).collect::<Vec<_>>()) < 0.05, "the loop's seam clicks");
    // Backwards: the ramp falls instead of rising.
    let forward = play(8, &[("mode", 1.0)], &[note(0, 480, 60)]);
    let backward = play(8, &[("mode", 1.0), ("reverse", 1.0)], &[note(0, 480, 60)]);
    assert!(forward[20_000] > forward[10_000] && backward[20_000] < backward[10_000]);
    assert!((backward[10_000] - (1.0 - 10_000.0 / 48_000.0)).abs() < 0.02, "backwards starts at the end: {}", backward[10_000]);
    // Slices: eight parts on eight keys from the root up. The fourth key plays from three eighths of the file.
    let slice = play(8, &[("mode", 2.0), ("slices", 8.0)], &[note(0, 480, 63)]);
    assert!((slice[1000] - (3.0 / 8.0 + 1000.0 / 48_000.0)).abs() < 0.01, "slice 4 starts at {}", slice[1000]);
    assert!(peak(&slice[6400..]) < 1e-3, "a slice ends where the next begins");
}

/// A tone for eight seconds whose loudness a line holds at the bottom (-60 dB), playing in the song.
fn held_down_by_a_line() -> (vodkadaw_engine::Engine, vodkadaw_engine::Remote, Target) {
    let mut p = project();
    p.channels.push(sine(1));
    song(&mut p, 1, 15_360, &[note(0, 15_360, 69)]);
    let target = Target::Channel { id: 1, param: "volumeDb".into() };
    p.automations.push(Automation { id: 1, name: "vol".into(), target: target.clone(), points: vec![Point { t: 0, v: 0.0, bend: 0.0 }, Point { t: 15_360, v: 0.0, bend: 0.0 }] });
    p.playlist.clips.push(Clip { id: 9, lane: 0, at: 0, len: 15_360, from: 0, mute: false, what: ClipWhat::Automation { automation: 1 } });
    let (engine, mut remote) = live(&p);
    remote.transport(Transport::Play);
    (engine, remote, target)
}
/// The loudest sample of the next stretch of sound.
fn loud(engine: &mut vodkadaw_engine::Engine, frames: usize) -> f32 {
    let mut out = Vec::new();
    fill(engine, frames, &mut out);
    peak(&left(&out))
}

#[test]
fn a_knob_in_a_hand_is_not_written_by_its_line() {
    // Without a hold the line takes the knob back at once: a turn is heard for a moment at most.
    let (mut engine, mut remote, target) = held_down_by_a_line();
    loud(&mut engine, 4800);
    remote.param(&target, 0.0);
    loud(&mut engine, 4800);
    assert!(loud(&mut engine, 4800) < 0.01, "a knob that nobody holds belongs to its line");

    // Held, the hand is heard for as long as it holds and says so.
    let (mut engine, mut remote, target) = held_down_by_a_line();
    loud(&mut engine, 4800);
    remote.hold(&target, true);
    remote.param(&target, 0.0);
    loud(&mut engine, 4800);
    for round in 0..8 {
        // Said again every half second, as the screens do, for four seconds: twice as long as a hold lasts by itself.
        remote.hold(&target, true);
        let level = loud(&mut engine, 24_000);
        assert!(level > 0.15, "round {round}: the hand's 0 dB is heard while it holds, got {level}");
    }
    // Let go: the line has the knob again, and comes back to it without a step in the sound.
    remote.hold(&target, false);
    let mut out = Vec::new();
    fill(&mut engine, 9600, &mut out);
    assert!(jump(&out) < 0.05, "letting go clicked: {}", jump(&out));
    assert!(peak(&left(&out)[7200..]) < 0.01, "after letting go the line's silence is back");
}

#[test]
fn a_hold_outlives_a_new_plan() {
    // The screens send the whole project while the hand still holds: after a take, or when anything else changed.
    let (mut engine, mut remote, target) = held_down_by_a_line();
    loud(&mut engine, 4800);
    remote.hold(&target, true);
    remote.param(&target, 0.0);
    loud(&mut engine, 4800);
    let plan = remote.current().clone();
    remote.plan(plan);
    // Nobody says the hold again here. The knob is the hand's all the same. The first tenth of a second is left
    // out: a knob given back to its line would still be heard there, on its way down.
    loud(&mut engine, 4800);
    let level = loud(&mut engine, 19_200);
    assert!(level > 0.15, "the new plan gave the held knob back to its line: {level}");
    // Let go after the plan: the line comes back softly, as it does without a plan in between.
    remote.hold(&target, false);
    let mut out = Vec::new();
    fill(&mut engine, 9600, &mut out);
    assert!(jump(&out) < 0.05, "letting go after a new plan clicked: {}", jump(&out));
    assert!(peak(&left(&out)[7200..]) < 0.01, "after letting go the line's silence is back");
}

#[test]
fn a_hold_that_is_never_let_go_ends_by_itself() {
    let (mut engine, mut remote, target) = held_down_by_a_line();
    loud(&mut engine, 4800);
    remote.hold(&target, true);
    remote.param(&target, 0.0);
    assert!(loud(&mut engine, 48_000) > 0.15, "one second in, the hand still has the knob");
    // The window is gone and says nothing more. After two seconds the line has its knob back, softly.
    let mut out = Vec::new();
    fill(&mut engine, 96_000, &mut out);
    assert!(jump(&out) < 0.05, "the hold ended with a click: {}", jump(&out));
    assert!(peak(&left(&out)[72_000..]) < 0.01, "a hold nobody repeats must end by itself");
}

#[test]
fn a_filter_let_go_glides_back_to_its_line() {
    // A bright saw whose filter a line keeps almost shut. The hand opens it, then lets go.
    let mut p = project();
    p.channels.push(channel(1, "synth", &[("wave1", 0.0), ("cutoff", 200.0), ("sustain", 1.0), ("velocity", 0.0)]));
    song(&mut p, 1, 15_360, &[note(0, 15_360, 45)]);
    let target = Target::Channel { id: 1, param: "cutoff".into() };
    p.automations.push(Automation { id: 1, name: "cut".into(), target: target.clone(), points: vec![Point { t: 0, v: 0.1, bend: 0.0 }, Point { t: 15_360, v: 0.1, bend: 0.0 }] });
    p.playlist.clips.push(Clip { id: 9, lane: 0, at: 0, len: 15_360, from: 0, mute: false, what: ClipWhat::Automation { automation: 1 } });
    let (mut engine, mut remote) = live(&p);
    remote.transport(Transport::Play);
    // The first half second is the note's own start; after it the tone stands.
    loud(&mut engine, 24_000);
    let shut = loud(&mut engine, 9600);
    remote.hold(&target, true);
    remote.param(&target, 12_000.0);
    loud(&mut engine, 4800);
    let open = loud(&mut engine, 19_200);
    assert!(open > shut * 1.5, "held open, the filter lets more through: {shut} then {open}");
    remote.hold(&target, false);
    // 2 ms after letting go the filter is still mostly open: it walks back, it does not jump.
    let soon = loud(&mut engine, 96);
    assert!(soon > shut * 1.3, "the filter jumped shut on release: {soon} against {shut} shut and {open} open");
    loud(&mut engine, 9600);
    let back = loud(&mut engine, 9600);
    assert!((back - shut).abs() < shut * 0.15, "a fifth of a second later the line has it again: {back} against {shut}");
}
