//! The instruments, measured: clean high notes, a wide unison that is not hollow, a filter that survives any
//! hand on its knob, notes that end.
mod common;
use common::*;
use vodkadaw_engine::dsp::Ctx;
use vodkadaw_engine::units::{instrument, NoteOn};
use vodkadaw_engine::{catalog, render, Bank};

fn all(_: f32) -> bool {
    true
}
fn one(kind: &str, params: &[(&str, f32)], notes: &[vodkadaw_engine::model::Note]) -> vodkadaw_engine::Sound {
    let mut p = project();
    p.channels.push(channel(1, kind, params));
    p.channels[0].volume_db = -12.0;
    song(&mut p, 1, 3840, notes);
    render(&p, &Bank::new(), RATE, None, None, &mut all)
}

#[test]
fn high_notes_have_no_false_tones() {
    // A plain saw or square has overtones without end. Those above half the sample rate would fold back as tones
    // that belong to no note, and a high note has many of them.
    for (wave, name) in [(0.0, "saw"), (1.0, "square"), (2.0, "triangle")] {
        for key in [84u8, 96, 103] {
            let out = one("synth", &[("wave1", wave), ("filterType", 4.0), ("sustain", 1.0), ("lfo1Pitch", 0.0)], &[note(0, 3000, key)]);
            let hz = 440.0 * 2f32.powf((key as f32 - 69.0) / 12.0);
            let stray = strangers(&left(&out.data)[9600..9600 + 32_768], hz, RATE);
            assert!(stray < -66.0, "{name}, key {key}: false tones at {stray} dB");
        }
    }
    // The FM instrument makes its overtones by bending a sine: the same danger.
    let out = one("fm", &[], &[note(0, 3000, 96)]);
    let stray = strangers(&left(&out.data)[9600..9600 + 32_768], 2093.0, RATE);
    assert!(stray < -55.0, "fm: false tones at {stray} dB");
}

#[test]
fn seven_voices_are_wide_and_not_hollow() {
    let params = [("wave1", 0.0), ("voices1", 7.0), ("detune1", 0.35), ("spread1", 1.0), ("filterType", 4.0), ("sustain", 1.0)];
    let out = one("synth", &params, &[note(0, 3840, 57)]);
    let (l, r): (Vec<f32>, Vec<f32>) = out.data.chunks_exact(2).map(|f| (f[0], f[1])).unzip();
    // Detuned voices drift in and out of step. Badly made, they all meet in step and then all cancel: the sound
    // swells and caves in. Here no stretch of 50 ms is far quieter than the whole.
    let whole = rms(&l[4800..90_000]);
    let quietest = l[4800..90_000].chunks(2400).map(rms).fold(f32::MAX, f32::min);
    assert!(quietest > whole * 0.45, "the sound caves in to {} of its level", quietest / whole);
    // Wide: the two sides are different sounds.
    let alike = l[4800..90_000].iter().zip(&r[4800..90_000]).map(|(a, b)| a * b).sum::<f32>() / (rms(&l[4800..90_000]) * rms(&r[4800..90_000]) * 85_200.0);
    assert!(alike < 0.6, "left and right are {alike} alike");
    // And in mono it is still all there.
    let mono: Vec<f32> = l.iter().zip(&r).map(|(a, b)| (a + b) * 0.5).collect();
    assert!(rms(&mono[4800..90_000]) > whole * 0.6, "in mono {} of the level is left", rms(&mono[4800..90_000]) / whole);
    // One voice against seven: about as loud, so that turning the knob does not jump the level.
    let single = one("synth", &[("wave1", 0.0), ("filterType", 4.0), ("sustain", 1.0)], &[note(0, 3840, 57)]);
    let ratio = db(whole / rms(&left(&single.data)[4800..90_000]));
    assert!(ratio.abs() < 4.0, "seven voices are {ratio} dB against one");
}

#[test]
fn no_instrument_bursts_when_its_knobs_are_thrown_about() {
    for unit in catalog().units.iter().filter(|u| u.group == "instrument" && u.kind != "sampler" && u.kind != "multi") {
        let mut inst = instrument(unit.kind, RATE, None).expect("an instrument of the catalog");
        let ctx = Ctx::new(RATE);
        let (mut l, mut r) = (vec![0f32; 64], vec![0f32; 64]);
        let mut top = 0f32;
        for block in 0..3000usize {
            if block % 40 == 0 {
                inst.note_on(&NoteOn { key: 36 + (block / 40 % 48) as u8, vel: 1.0, pan: 0.0, glide: block % 80 == 0, root: 60 });
            }
            if block % 40 == 30 {
                inst.note_off(36 + (block / 40 % 48) as u8);
            }
            // Every knob from one end to the other, on every block: far wilder than any hand or automation.
            if block < 2000 {
                for (i, p) in unit.params.iter().enumerate() {
                    inst.set(i, p.clean(if (block / 3 + i) % 2 == 0 { p.min } else { p.max }));
                }
            } else if block == 2000 {
                unit.params.iter().enumerate().for_each(|(i, p)| inst.set(i, p.default));
            }
            l.fill(0.0);
            r.fill(0.0);
            inst.render(&ctx, &mut l, &mut r);
            assert!(l.iter().chain(&r).all(|v| v.is_finite()), "{}: not a number in block {block}", unit.kind);
            top = top.max(peak(&l)).max(peak(&r));
        }
        assert!(top < 60.0, "{}: bursts to {top}", unit.kind);
        assert!(top > 0.01, "{}: makes no sound", unit.kind);
    }
}

#[test]
fn every_instrument_ends_its_notes() {
    for kind in ["synth", "fm", "pluck", "organ", "choir"] {
        let out = one(kind, &[], &[note(0, 480, 48), note(0, 480, 55), note(240, 480, 60)]);
        assert!(out.peak() > 0.02, "{kind} makes no sound");
        // The export waits until all has rung out; a note that hangs would keep it waiting its full 20 seconds.
        assert!(out.seconds() < 12.0, "{kind} still sounds after {} s", out.seconds());
        // Nothing sudden at the start or the end of a note.
        assert!(jump(&out.data) < 0.2, "{kind}: a step of {}", jump(&out.data));
    }
    // A drum rings out by itself, whatever the note's length.
    for model in 0..16 {
        let out = one("drum", &[("model", model as f32)], &[note(0, 60, 60)]);
        assert!(out.peak() > 0.02 && out.seconds() < 16.0, "drum model {model}: {} s, peak {}", out.seconds(), out.peak());
        // With the fader at 0 a single hard hit stays under full scale (here it is 12 dB down).
        assert!(out.peak() < 0.25, "drum model {model} is too loud: {} dB at 0", db(out.peak()) + 12.0);
    }
}

/// How many voices still sound a moment after three keys went down one shortly after the other, as fingers do.
fn three_keys(kind: &str, params: &std::collections::BTreeMap<String, f32>, apart: usize) -> u32 {
    let all = catalog();
    let unit = all.unit(kind).expect("an instrument of the catalog");
    let mut inst = instrument(kind, RATE, None).expect("an instrument");
    for (i, p) in unit.params.iter().enumerate() {
        inst.set(i, params.get(p.id).copied().unwrap_or(p.default));
    }
    let ctx = Ctx::new(RATE);
    let run = |inst: &mut Box<dyn vodkadaw_engine::units::Instrument>, frames: usize| {
        for _ in 0..frames / 64 {
            inst.render(&ctx, &mut [0f32; 64], &mut [0f32; 64]);
        }
    };
    for key in [60u8, 64, 67] {
        inst.note_on(&NoteOn { key, vel: 0.8, pan: 0.0, glide: false, root: 60 });
        run(&mut inst, apart);
    }
    run(&mut inst, 1024);
    inst.voices()
}

#[test]
fn a_chord_played_by_hand_sounds_as_a_chord() {
    // Two sounds are made to slide from note to note; one note at a time is what they are.
    let slides = ["bass.acido", "lead.deslizante"];
    for p in catalog().presets.iter().filter(|p| p.kind != "drum" && p.pack.is_none()) {
        let voices = three_keys(&p.kind, &p.params, 480);
        assert_eq!(voices, if slides.contains(&&*p.id) { 1 } else { 3 }, "{}", p.id);
    }
    // The pitched drums: together they are a chord, one after the other the new one still cuts the old one.
    for model in [1.0, 11.0] {
        let params = [("model".to_string(), model)].into();
        assert_eq!(three_keys("drum", &params, 480), 3, "drum model {model}");
        assert_eq!(three_keys("drum", &params, 9600), 1, "drum model {model}, a line");
    }
}

#[test]
fn no_note_hangs_when_the_way_of_playing_changes_under_the_fingers() {
    let all = catalog();
    let unit = all.unit("synth").expect("the synth");
    let at = |id: &str| unit.params.iter().position(|p| p.id == id).expect("a parameter");
    let ctx = Ctx::new(RATE);
    let run = |inst: &mut Box<dyn vodkadaw_engine::units::Instrument>, frames: usize| {
        for _ in 0..frames / 64 {
            inst.render(&ctx, &mut [0f32; 64], &mut [0f32; 64]);
        }
    };
    let on = |key: u8| NoteOn { key, vel: 0.8, pan: 0.0, glide: false, root: 60 };
    for (before, after) in [(0.0, 1.0), (0.0, 2.0), (1.0, 0.0), (2.0, 0.0)] {
        let mut inst = instrument("synth", RATE, None).expect("an instrument");
        for (i, p) in unit.params.iter().enumerate() {
            inst.set(i, p.default);
        }
        inst.set(at("sustain"), 1.0);
        inst.set(at("release"), 0.05);
        inst.set(at("mode"), before);
        for key in [60, 64, 67] {
            inst.note_on(&on(key));
            run(&mut inst, 480);
        }
        inst.set(at("mode"), after);
        for key in [60, 64, 67] {
            inst.note_off(key);
        }
        run(&mut inst, 48_000);
        assert_eq!(inst.voices(), 0, "from {before} to {after}");
        // And back again: nothing of the old keys is remembered.
        inst.set(at("mode"), 2.0);
        inst.note_on(&on(72));
        run(&mut inst, 480);
        inst.note_off(72);
        run(&mut inst, 48_000);
        assert_eq!(inst.voices(), 0, "a phantom key after {before} to {after}");
    }
}
