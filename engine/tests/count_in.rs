//! The count before a recording: bars of metronome while the music stands still, then play on the frame of beat one.
mod common;
use common::*;
use vodkadaw_engine::Transport;

/// The frames on which a tick starts: a sudden rise out of near-silence.
fn ticks(mono: &[f32]) -> Vec<usize> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < mono.len() {
        if mono[i].abs() > 0.02 && (i < 8 || peak(&mono[i.saturating_sub(400)..i - 4]) < 0.01) {
            found.push(i);
            i += 4000;
        }
        i += 1;
    }
    found
}

#[test]
fn a_bar_is_counted_and_then_play_begins_on_beat_one() {
    let mut p = project();
    p.channels.push(sine(1));
    song(&mut p, 1, 3840, &[note(0, 480, 69)]);
    let (mut engine, mut remote) = live(&p);
    let beat = FPT * 960;
    remote.transport(Transport::CountIn(1));
    // Odd sizes, as a sound card asks for them: the count may not depend on where the blocks end.
    let mut out = Vec::new();
    while out.len() / 2 + 333 <= 4 * beat - 100 {
        fill(&mut engine, 333, &mut out);
    }
    let now = remote.state();
    assert!(!now.playing, "the music stands still while the count runs");
    assert_eq!(now.at, 0.0);
    assert!(now.count > 0.0 && now.count < 960.0, "the screens can see how much of the count is left: {}", now.count);
    let heard = ticks(&left(&out));
    let near = |a: usize, b: usize| a.abs_diff(b) <= 2;
    assert!(heard.len() == 4 && heard.iter().enumerate().all(|(i, &f)| near(f, i * beat)), "four ticks, one on each beat, though the metronome is off: {heard:?}");
    // The rest of the bar, and a little of the song.
    let before = out.len() / 2;
    fill(&mut engine, 4 * beat - before + 480, &mut out);
    let then = remote.state();
    assert!(then.playing && then.count == 0.0);
    // The engine works some frames ahead of what it has handed out, at most one block of 64.
    let ahead = then.at * FPT as f64 - 480.0;
    assert!((0.0..64.0).contains(&ahead), "play began where the count ended: {}", then.at);
    let mono = left(&out);
    assert!(peak(&mono[4 * beat - 2000..4 * beat]) < 0.002, "nothing of the song sounds before beat one");
    assert!(peak(&mono[4 * beat..4 * beat + 120]) > 0.05, "the first note sounds from the frame of beat one");
}

#[test]
fn stop_ends_a_count_and_play_cuts_it_short() {
    let mut p = project();
    p.channels.push(sine(1));
    song(&mut p, 1, 3840, &[note(0, 480, 69)]);
    let (mut engine, mut remote) = live(&p);
    let mut out = Vec::new();
    remote.transport(Transport::CountIn(2));
    fill(&mut engine, 1000, &mut out);
    assert!(remote.state().count > 0.0);
    remote.transport(Transport::Stop);
    fill(&mut engine, 8 * FPT * 960, &mut out);
    let now = remote.state();
    assert!(!now.playing && now.count == 0.0, "a stopped count never starts the music");
    remote.transport(Transport::CountIn(2));
    fill(&mut engine, 1000, &mut out);
    remote.transport(Transport::Play);
    fill(&mut engine, 1000, &mut out);
    let now = remote.state();
    assert!(now.playing && now.count == 0.0, "play during a count starts at once");
}
