//! The forms of a recording with moved notes are kept, so a hand that drags one note does not wait for the others.
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;
use std::time::{Duration, Instant};
use vodkadaw_engine::dsp::psola::retune;
use vodkadaw_engine::model::TuneNote;
use vodkadaw_engine::sound::{pitch_of, PIECES_MADE};
use vodkadaw_engine::{Bank, Sound};

const R: u32 = 48_000;

fn voice(seconds: usize, hz: f32) -> Vec<f32> {
    (0..R as usize * seconds).map(|i| (1..6).map(|k| (i as f32 * hz * k as f32 * std::f32::consts::TAU / R as f32).sin() / k as f32).sum::<f32>() * 0.2).collect()
}
fn note(s: u32, pitch: f32) -> TuneNote {
    TuneNote { s, e: s + 40_000, at: s, len: 40_000, was: 57.0, pitch, keep: 1.0, gain_db: 0.0 }
}

// One test: the count of made notes is one number for the whole program.
#[test]
fn only_the_note_that_changed_is_made_again_and_nobody_waits_for_another_recording() {
    let mut bank = Bank::new();
    bank.insert(1, Sound::new(R, 1, voice(4, 220.0)));
    bank.insert(2, Sound::new(R, 1, voice(1, 330.0)));
    let from = bank.get(1).expect("the recording").clone();
    let track = pitch_of(&from);
    let made = || PIECES_MADE.load(Relaxed);

    let first = [note(0, 58.0), note(48_000, 59.0), note(96_000, 56.0)];
    let before = made();
    let a = bank.tuned(1, &first).expect("a form");
    assert_eq!(made() - before, 3, "three moved notes are made");
    assert!(a.data == retune(&from, &track, &first).data, "the kept form is the one that is made in one go");

    // A drag moves one note: one note is made.
    let second = [first[0], note(48_000, 59.5), first[2]];
    let before = made();
    let b = bank.tuned(1, &second).expect("a form");
    assert_eq!(made() - before, 1, "one note changed");
    assert!(b.data == retune(&from, &track, &second).data);
    // Louder is no new note at all, and an undo makes nothing.
    let before = made();
    let louder = [first[0], TuneNote { gain_db: 3.0, ..second[1] }, first[2]];
    let c = bank.tuned(1, &louder).expect("a form");
    let back = bank.tuned(1, &first).expect("a form");
    assert_eq!(made() - before, 0, "a level and an undo make no note");
    assert!(c.data == retune(&from, &track, &louder).data);
    assert!(Arc::ptr_eq(&a, &back), "the form that is still in use is the same one, not a second copy");

    // While a long retune runs, the pitch of another recording is at hand at once.
    let other = bank.get(2).expect("the other recording").clone();
    pitch_of(&other);
    let mut long = Bank::new();
    long.insert(3, Sound::new(R, 1, voice(40, 196.0)));
    pitch_of(&long.get(3).expect("the long one"));
    let many: Vec<TuneNote> = (0..45).map(|i| TuneNote { was: 55.0, ..note(i * 42_000, 56.0) }).collect();
    let worker = std::thread::spawn(move || {
        let started = Instant::now();
        long.tuned(3, &many).expect("a form");
        started.elapsed()
    });
    std::thread::sleep(Duration::from_millis(60));
    let asked = Instant::now();
    pitch_of(&other);
    let waited = asked.elapsed();
    let busy = !worker.is_finished();
    let took = worker.join().expect("the retune");
    assert!(busy, "the long retune was over before the question was asked ({took:?}): the test measured nothing");
    assert!(waited < took / 4 && waited < Duration::from_millis(200), "the pitch of another recording waited {waited:?} for a retune of {took:?}");
}
