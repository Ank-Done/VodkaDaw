//! Each effect, checked by measurement: what it promises on its knobs is what comes out.
mod common;
use common::*;
use vodkadaw_engine::dsp::{Ctx, Rng};
use vodkadaw_engine::units::specs::fx;
use vodkadaw_engine::units::{effect, fx as units, latency, Effect};

fn make(kind: &str, set: &[(usize, f32)]) -> Box<dyn Effect> {
    let mut e = effect(kind, RATE).expect("an effect of the catalog");
    for (param, value) in set {
        e.set(*param, *value);
    }
    e
}
/// Runs the effect over a sound in the engine's own block size, with the song playing at 120.
fn run(e: &mut dyn Effect, left: &mut [f32], right: &mut [f32]) {
    let mut ctx = Ctx::new(RATE);
    ctx.playing = true;
    let mut at = 0;
    while at < left.len() {
        let n = 64.min(left.len() - at);
        ctx.beat = at as f64 * 2.0 / RATE as f64;
        e.process(&ctx, &mut left[at..at + n], &mut right[at..at + n], None);
        at += n;
    }
}
fn tone(hz: f32, level: f32, frames: usize) -> Vec<f32> {
    (0..frames).map(|i| level * (std::f32::consts::TAU * hz * i as f32 / RATE).sin()).collect()
}
fn through(e: &mut dyn Effect, input: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = (input.to_vec(), input.to_vec());
    run(e, &mut l, &mut r);
    (l, r)
}

#[test]
fn the_equaliser_draws_the_curve_it_shows() {
    use fx::eq::*;
    let set = [(GAIN1, 4.0), (GAIN3, 6.0), (Q3, 2.0), (GAIN4, -9.0), (GAIN5, 3.0), (LOW_CUT, 60.0)];
    let mut p: Vec<f32> = params().iter().map(|x| x.default).collect();
    set.iter().for_each(|(i, v)| p[*i] = *v);
    for hz in [40.0, 90.0, 300.0, 1000.0, 1400.0, 3500.0, 9000.0, 15000.0] {
        let mut e = make("eq", &set);
        let (out, _) = through(e.as_mut(), &tone(hz, 0.1, 48_000));
        let got = db(rms(&out[24_000..]) / rms(&tone(hz, 0.1, 24_000)));
        let want = units::eq::response(&p, RATE, hz);
        assert!((got - want).abs() < 0.1, "{hz} Hz: {got} dB, the curve says {want}");
    }
    // The bell alone is 6 dB up at its centre.
    let only: Vec<f32> = params().iter().enumerate().map(|(i, x)| if i == GAIN3 { 6.0 } else { x.default }).collect();
    assert!((units::eq::response(&only, RATE, 1000.0) - 6.0).abs() < 0.01);
}

#[test]
fn the_compressor_keeps_its_ratio_and_its_times() {
    use fx::comp::*;
    let set = [(THRESHOLD, -18.0), (RATIO, 4.0), (KNEE, 0.0), (ATTACK, 0.02), (RELEASE, 0.2)];
    let mut e = make("comp", &set);
    // Quiet, then 12 dB over the threshold for a second, then quiet again.
    let mut input = tone(1000.0, 0.01, 144_000);
    for (i, v) in input.iter_mut().enumerate().skip(48_000).take(48_000) {
        *v = 0.501_187 * (std::f32::consts::TAU * 1000.0 * i as f32 / RATE).sin();
    }
    let (out, _) = through(e.as_mut(), &input);
    let down = |at: usize| -db(peak(&out[at..at + 96]) / peak(&input[at..at + 96]));
    // 12 dB over at 4:1 comes out 3 dB over: 9 dB down.
    let full = down(48_000 + 40_000);
    assert!((full - 9.0).abs() < 0.3, "reduction {full} dB, the ratio says 9");
    assert!(down(40_000) < 0.05, "below the threshold nothing is turned down");
    // After the attack time 63 % of the way down is done, after the release time 63 % of the way back.
    let after_attack = down(48_000 + 960);
    assert!((after_attack / 9.0 - 0.632).abs() < 0.08, "after the attack time {after_attack} dB of 9");
    let after_release = down(96_000 + 9600);
    assert!((after_release / 9.0 - 0.368).abs() < 0.1, "after the release time {after_release} dB of 9 are left");
}

#[test]
fn the_compressor_can_listen_to_another_strip() {
    let mut e = make("comp", &[(fx::comp::THRESHOLD, -30.0), (fx::comp::RATIO, 10.0)]);
    let (mut l, mut r) = (tone(300.0, 0.02, 24_000), tone(300.0, 0.02, 24_000));
    let key = tone(60.0, 0.8, 24_000);
    e.process(&Ctx::new(RATE), &mut l, &mut r, Some((&key, &key)));
    assert!(peak(&l[12_000..]) < 0.02 * 0.2, "the quiet sound should give way to the loud key");
}

/// The time a tail takes to fall 60 dB, read from its fall between -5 and -35 dB.
fn t60(tail: &[f32]) -> f32 {
    let mut left: Vec<f64> = tail.iter().map(|v| (*v as f64).powi(2)).collect();
    for i in (0..left.len() - 1).rev() {
        left[i] += left[i + 1];
    }
    let at = |dbs: f64| left.iter().position(|e| 10.0 * (e / left[0]).log10() < dbs).unwrap_or(left.len()) as f32;
    (at(-35.0) - at(-5.0)) / RATE * 2.0
}

#[test]
fn the_reverb_lasts_as_long_as_it_says_and_does_not_ring() {
    use fx::reverb::*;
    for (size, decay) in [(0.2, 0.6), (0.55, 2.2), (0.9, 5.0)] {
        let mut e = make("reverb", &[(SIZE, size), (DECAY, decay), (DAMP, 0.0), (LOW_CUT, 20.0)]);
        let mut input = vec![0f32; (decay * 1.6 * RATE) as usize];
        input[0] = 1.0;
        let (l, r) = through(e.as_mut(), &input);
        let got = t60(&l);
        assert!((got / decay - 1.0).abs() < 0.2, "size {size}: lasts {got} s, the knob says {decay}");
        // Ringing is one pitch that outlives the others. In a good tail no pitch stands far above the crowd.
        let from = (decay * 0.35 * RATE) as usize;
        let s = spectrum(&l[from..from + 16_384]);
        let mut band: Vec<f32> = s[70..1700].to_vec();
        band.sort_by(|a, b| a.total_cmp(b));
        let stands_out = db(band[band.len() - 1] / band[band.len() / 2]);
        assert!(stands_out < 17.0, "size {size}: one pitch stands {stands_out} dB above the middle");
        // The two sides are not copies of each other.
        let same: f32 = l[from..from + 8192].iter().zip(&r[from..from + 8192]).map(|(a, b)| a * b).sum::<f32>() / (rms(&l[from..from + 8192]) * rms(&r[from..from + 8192]) * 8192.0);
        assert!(same.abs() < 0.5, "size {size}: left and right are {same} alike");
        assert!(peak(&l) < 1.0 && l.iter().all(|v| v.is_finite()));
    }
}

#[test]
fn the_delay_repeats_on_the_beat() {
    use fx::delay::*;
    // A quarter note at 120 is half a second: 24000 frames.
    let mut input = vec![0f32; 80_000];
    input[0] = 1.0;
    let mut e = make("delay", &[(TIME, 8.0), (MODE, 0.0), (FEEDBACK, 0.5), (TONE, 1.0), (LOW_CUT, 20.0)]);
    let (l, _) = through(e.as_mut(), &input);
    let top = |x: &[f32], from: usize, to: usize| (from..to).max_by(|a, b| x[*a].abs().total_cmp(&x[*b].abs())).unwrap_or(0);
    assert_eq!(top(&l, 0, 30_000), 24_000);
    assert_eq!(top(&l, 30_000, 60_000), 48_000);
    assert!((l[48_000].abs() / l[24_000].abs() - 0.5).abs() < 0.05, "each repeat is the feedback's share of the last");
    assert!(peak(&l[..23_990]) == 0.0);
    // From side to side: first left, then right.
    let mut e = make("delay", &[(TIME, 8.0), (MODE, 1.0), (FEEDBACK, 0.5), (TONE, 1.0), (LOW_CUT, 20.0)]);
    let (l, r) = through(e.as_mut(), &input);
    assert_eq!(top(&l, 0, 30_000), 24_000);
    assert_eq!(top(&r, 0, 60_000), 48_000);
    assert!(r[24_000].abs() < 1e-4 && l[48_000].abs() < 0.01);
    // A dotted eighth at 97 beats a minute.
    let mut e = make("delay", &[(TIME, 6.0), (MODE, 0.0)]);
    let mut ctx = Ctx::new(RATE);
    ctx.bpm = 97.0;
    let (mut l, mut r) = (input.clone(), input.clone());
    e.process(&ctx, &mut l, &mut r, None);
    assert_eq!(top(&l, 0, 40_000), (0.75f64 * 60.0 / 97.0 * 48_000.0).round() as usize);
}

#[test]
fn drive_makes_overtones_but_no_false_tones() {
    use fx::drive::*;
    let input = tone(4321.0, 0.5, 65_536 + 8192);
    for (kind, name, limit) in [(0.0, "soft", -65.0), (1.0, "hard", -45.0), (2.0, "fold", -45.0)] {
        let mut e = make("drive", &[(TYPE, kind), (AMOUNT, 0.8), (TONE, 1.0)]);
        let (out, _) = through(e.as_mut(), &input);
        let stray = strangers(&out[8192..], 4321.0, RATE);
        // The same bend without the detour over four times the rate, for comparison.
        let plain: Vec<f32> = input.iter().map(|x| units::drive::bend(kind as usize, x * 15.85)).collect();
        let plain_stray = strangers(&plain[8192..], 4321.0, RATE);
        eprintln!("drive {name}: false tones {stray:.1} dB (without oversampling {plain_stray:.1} dB)");
        assert!(stray < limit, "{name}: false tones at {stray} dB");
        assert!(stray < plain_stray - 15.0, "{name}: oversampling should help: {stray} against {plain_stray}");
        let s = spectrum(&out[8192..]);
        let third = s[(3.0 * 4321.0 / (RATE / 65_536.0)).round() as usize - 3..][..7].iter().fold(0f32, |m, v| m.max(*v));
        assert!(third > 0.01, "{name}: no overtones?");
        assert!(peak(&out) < 1.5);
    }
    // Without drive it changes nothing that could be heard.
    let mut e = make("drive", &[(AMOUNT, 0.0), (TONE, 1.0)]);
    let (out, _) = through(e.as_mut(), &tone(440.0, 0.05, 48_000));
    assert!((db(rms(&out[24_000..]) / rms(&tone(440.0, 0.05, 24_000)))).abs() < 0.1);
}

/// The highest point of the wave between the samples too, as a player's converter rebuilds it.
fn true_peak(x: &[f32]) -> f32 {
    const HALF: isize = 48;
    let mut top = peak(x);
    for i in HALF as usize..x.len() - HALF as usize {
        // Only near the high places: the rest cannot be higher.
        if x[i].abs() < top * 0.6 {
            continue;
        }
        for phase in 1..8 {
            let f = phase as f64 / 8.0;
            let mut v = 0f64;
            for j in -HALF + 1..=HALF {
                let t = j as f64 - f;
                let sinc = (std::f64::consts::PI * t).sin() / (std::f64::consts::PI * t);
                let fade = 0.5 + 0.5 * (std::f64::consts::PI * t / HALF as f64).cos();
                v += x[(i as isize + j) as usize] as f64 * sinc * fade;
            }
            top = top.max(v.abs() as f32);
        }
    }
    top
}

#[test]
fn the_limiter_holds_its_ceiling_between_the_samples_too() {
    use fx::limiter::*;
    let ceiling = 10f32.powf(-1.0 / 20.0);
    // A tone at a quarter of the rate whose samples all miss its tops: they read 3 dB less than the wave is high.
    let quarter: Vec<f32> = (0..48_000).map(|i| (std::f32::consts::FRAC_PI_2 * i as f32 + std::f32::consts::FRAC_PI_4).sin()).collect();
    // Drums and a bass: sudden hits on a slow wave, and a high tone that falls between the samples.
    let mut rng = Rng::new(7);
    let busy: Vec<f32> = (0..96_000)
        .map(|i| {
            let hit = (-((i % 12_000) as f32) / 900.0).exp() * rng.bi();
            0.7 * (std::f32::consts::TAU * 55.0 * i as f32 / RATE).sin() + hit + 0.4 * (std::f32::consts::TAU * 11_025.0 * i as f32 / RATE + 0.7).sin()
        })
        .collect();
    for (name, input, gain) in [("quarter", &quarter, 6.0), ("busy", &busy, 12.0), ("quiet", &quarter, 0.0)] {
        let mut e = make("limiter", &[(GAIN, gain), (CEILING, -1.0)]);
        let (out, _) = through(e.as_mut(), input);
        let (plain, real) = (peak(&out), true_peak(&out));
        eprintln!("limiter {name}: sample peak {:.2} dB, true peak {:.2} dB", db(plain), db(real));
        assert!(real <= ceiling * 1.006, "{name}: true peak {} dB over a ceiling of -1", db(real));
        assert!(real > ceiling * 0.8, "{name}: it should come close to the ceiling, got {} dB", db(real));
    }
    // What is below the ceiling passes untouched, only late by what the engine is told.
    let mut e = make("limiter", &[]);
    let mut input = tone(440.0, 0.3, 4800);
    input[0] = 0.25;
    let (out, _) = through(e.as_mut(), &input);
    let late = latency("limiter", RATE);
    assert_eq!(late, 120);
    assert!(out[..late].iter().all(|v| *v == 0.0));
    let worst = (0..4000).fold(0f32, |m, i| m.max((out[i + late] - input[i]).abs()));
    assert!(worst < 1e-6, "below the ceiling the sound should pass as it is: {worst}");
    // It turns down smoothly: no sudden step in the gain.
    let mut e = make("limiter", &[(GAIN, 12.0)]);
    let mut burst = tone(200.0, 0.1, 48_000);
    // Eight times as loud from one pass through zero to another: the wave itself has no step there.
    burst[20_160..30_000].iter_mut().for_each(|v| *v *= 8.0);
    let (out, _) = through(e.as_mut(), &burst);
    let step = jump(&out.iter().flat_map(|v| [*v, *v]).collect::<Vec<_>>());
    assert!(step < 0.09, "the gain moves in steps: {step}");
}

#[test]
fn the_gate_chops_in_time() {
    use fx::gate::*;
    // Steps of a sixteenth at 120: 6000 frames each. The second step is closed by default, the third open.
    let mut e = make("gate", &[(SMOOTH, 0.0)]);
    let (out, _) = through(e.as_mut(), &vec![1.0; 30_000]);
    assert!(out[3000] > 0.999 && out[5990] > 0.999);
    assert!(out[6200] < 0.01 && out[11_990] < 0.001, "the closed step lets {} through", out[6200]);
    assert!(out[12_300] > 0.99);
    assert!(jump(&out.iter().flat_map(|v| [*v, *v]).collect::<Vec<_>>()) < 0.1, "the gate clicks");
    // Half deep: the closed steps are half as loud.
    let mut e = make("gate", &[(DEPTH, 0.5)]);
    let (out, _) = through(e.as_mut(), &vec![1.0; 30_000]);
    assert!((out[11_000] - 0.5).abs() < 0.01);
}

#[test]
fn width_moves_the_sides_and_keeps_the_bass_in_the_middle() {
    use fx::width::*;
    let (mid, side) = (tone(1000.0, 0.3, 48_000), tone(1500.0, 0.1, 48_000));
    let mut wide = |set: &[(usize, f32)], mid: &[f32], side: &[f32]| {
        let mut e = make("width", set);
        let mut l: Vec<f32> = mid.iter().zip(side).map(|(m, s)| m + s).collect();
        let mut r: Vec<f32> = mid.iter().zip(side).map(|(m, s)| m - s).collect();
        run(e.as_mut(), &mut l, &mut r);
        let m: Vec<f32> = l.iter().zip(&r).map(|(a, b)| (a + b) * 0.5).collect();
        let s: Vec<f32> = l.iter().zip(&r).map(|(a, b)| (a - b) * 0.5).collect();
        (rms(&m[24_000..]), rms(&s[24_000..]))
    };
    let (m0, s0) = (rms(&mid[24_000..]), rms(&side[24_000..]));
    let (m, s) = wide(&[(WIDTH, 2.0), (BASS_MONO, 20.0)], &mid, &side);
    assert!((m / m0 - 1.0).abs() < 0.01 && (s / s0 - 2.0).abs() < 0.02);
    let (m, s) = wide(&[(WIDTH, 0.0), (BASS_MONO, 20.0)], &mid, &side);
    assert!((m / m0 - 1.0).abs() < 0.01 && s < 1e-6, "width 0 is mono");
    // A bass that sits on one side comes to the middle; the highs stay wide.
    let low = tone(50.0, 0.1, 48_000);
    let (_, s) = wide(&[(WIDTH, 1.0), (BASS_MONO, 200.0)], &mid, &low);
    assert!(db(s / rms(&low[24_000..])) < -18.0, "the bass is still {} dB on the sides", db(s / rms(&low[24_000..])));
    let (_, s) = wide(&[(WIDTH, 1.0), (BASS_MONO, 200.0)], &mid, &tone(3000.0, 0.1, 48_000));
    assert!(db(s / s0) > -1.0);
}

#[test]
fn the_filter_cuts_where_it_says() {
    use fx::filter::*;
    for (kind, slope) in [(0.0, -24.0), (1.0, -48.0)] {
        let level = |hz: f32| {
            let mut e = make("filter", &[(TYPE, kind), (CUTOFF, 1000.0), (RESO, 0.0)]);
            let (out, _) = through(e.as_mut(), &tone(hz, 0.1, 48_000));
            db(rms(&out[24_000..]) / rms(&tone(hz, 0.1, 24_000)))
        };
        assert!(level(100.0).abs() < 0.5, "below the cutoff it should pass: {}", level(100.0));
        let two_octaves = level(4000.0);
        assert!((two_octaves - slope).abs() < 3.0, "two octaves up: {two_octaves} dB, expected about {slope}");
    }
}

#[test]
fn chorus_and_phaser_move_without_changing_the_level_much() {
    let input = tone(440.0, 0.3, 96_000);
    for kind in ["chorus", "phaser"] {
        let mut e = make(kind, &[]);
        let (l, r) = through(e.as_mut(), &input);
        let level = db(rms(&l[48_000..]) / rms(&input[48_000..]));
        assert!(level.abs() < 4.0, "{kind}: level changes by {level} dB");
        let apart = l[48_000..].iter().zip(&r[48_000..]).fold(0f32, |m, (a, b)| m.max((a - b).abs()));
        assert!(apart > 0.01, "{kind}: left and right should differ");
        assert!(jump(&l.iter().zip(&r).flat_map(|(a, b)| [*a, *b]).collect::<Vec<_>>()) < 0.05, "{kind} clicks");
    }
}

#[test]
fn every_effect_survives_abuse_and_goes_quiet_again() {
    let mut rng = Rng::new(3);
    for unit in vodkadaw_engine::catalog().units.iter().filter(|u| u.group == "effect") {
        let mut e = make(unit.kind, &[]);
        // Full-scale noise, every knob thrown from end to end while it plays, then silence.
        let mut l: Vec<f32> = (0..96_000).map(|i| if i < 48_000 { rng.bi() * 2.0 } else { 0.0 }).collect();
        let mut r = l.clone();
        let mut ctx = Ctx::new(RATE);
        ctx.playing = true;
        for (block, (a, b)) in l.chunks_mut(64).zip(r.chunks_mut(64)).enumerate() {
            if block < 750 {
                for (i, p) in unit.params.iter().enumerate() {
                    e.set(i, p.clean(if (block + i) % 2 == 0 { p.min } else { p.max }));
                }
            } else if block == 750 {
                unit.params.iter().enumerate().for_each(|(i, p)| e.set(i, p.default));
            }
            ctx.beat = block as f64 * 64.0 * 2.0 / RATE as f64;
            e.process(&ctx, a, b, None);
        }
        let bad = l.iter().position(|v| !v.is_finite());
        assert!(bad.is_none() && r.iter().all(|v| v.is_finite()), "{}: not a number from frame {bad:?}, after {:?}", unit.kind, bad.map(|i| peak(&l[i.saturating_sub(300)..i])));
        assert!(peak(&l) < 1e5, "{}: blows up to {}", unit.kind, peak(&l));
        if !matches!(unit.kind, "reverb" | "delay") {
            assert!(peak(&l[60_000..]) < 1e-3, "{}: does not go quiet: {}", unit.kind, peak(&l[60_000..]));
        }
    }
}
