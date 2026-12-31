//! Measures the plan's third goal: a song of three minutes with 24 channels, 12 strips and 20 effects, played as
//! a sound card would ask for it (10 ms at a time), must need less than a third of one core and never be late.
//! `cargo run --release -p vodkadaw-engine --example bench [bars]`
#[path = "../tests/common/mod.rs"]
mod common;
use vodkadaw_engine::{compile, engine, Bank, Transport};
use std::sync::Arc;
use std::time::Instant;

/// What each instrument and effect costs alone: `bench units`. Tells where the time of a song goes.
fn units() {
    use vodkadaw_engine::dsp::{Ctx, Rng};
    use vodkadaw_engine::units::{effect, instrument, NoteOn};
    let rate = 48_000.0;
    let ctx = Ctx { playing: true, ..Ctx::new(rate) };
    // Other programs run on this machine too. Each unit is timed five times for a second; the fastest of the five
    // is the unit's own cost, the rest is waiting for others.
    let blocks = rate as usize / 64;
    let (mut l, mut r) = ([0f32; 64], [0f32; 64]);
    let cat = vodkadaw_engine::catalog();
    let best = |work: &mut dyn FnMut()| (0..5).map(|_| { let t = Instant::now(); work(); t.elapsed().as_secs_f64() }).fold(f64::MAX, f64::min) * 100.0;
    for unit in cat.units.iter().filter(|u| u.group == "instrument" && u.kind != "sampler") {
        let models: Vec<Option<usize>> = if unit.kind == "drum" { vec![Some(0), Some(2), Some(3), Some(5), Some(7), Some(8)] } else { vec![None] };
        for model in models {
            let Some(mut inst) = instrument(unit.kind, rate, None) else { continue };
            if let Some(m) = model {
                inst.set(0, m as f32);
            }
            let share = best(&mut || {
                for b in 0..blocks {
                    // Four notes, struck again twice a second.
                    if b % 375 == 0 {
                        for key in [48u8, 55, 60, 64] {
                            inst.note_off(key);
                            inst.note_on(&NoteOn { key, vel: 0.9, pan: 0.0, glide: false, root: 60 });
                        }
                    }
                    l.fill(0.0);
                    r.fill(0.0);
                    inst.render(&ctx, &mut l, &mut r);
                }
            });
            println!("{:<8}{:<4} four notes: {:>5.2} % of one core, {} voices", unit.kind, model.map(|m| m.to_string()).unwrap_or_default(), share, inst.voices());
        }
    }
    let mut rng = Rng::new(1);
    let noise: Vec<f32> = (0..64 * 64).map(|_| rng.bi() * 0.5).collect();
    for unit in cat.units.iter().filter(|u| u.group == "effect") {
        let Some(mut fx) = effect(unit.kind, rate) else { continue };
        let share = best(&mut || {
            for b in 0..blocks {
                l.copy_from_slice(&noise[(b % 64) * 64..][..64]);
                r.copy_from_slice(&noise[((b + 7) % 64) * 64..][..64]);
                fx.process(&ctx, &mut l, &mut r, None);
            }
        });
        println!("{:<12} {:>5.2} % of one core", unit.kind, share);
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("units") {
        return units();
    }
    // `bench big [bars]`: 8 bars (15 s, three times) unless told otherwise; 96 bars are the plan's three minutes.
    let bars: u32 = std::env::args().skip(1).find_map(|a| a.parse().ok()).unwrap_or(8);
    let p = common::big(bars);
    let effects: usize = p.mixer.iter().map(|s| s.slots.len()).sum();
    let rate = 48_000.0;
    let started = Instant::now();
    let plan = compile(&p, &Bank::new(), rate);
    let compiled = started.elapsed();
    for note in &plan.notes {
        println!("left out: {note}");
    }
    let frames = plan.frames() as usize;
    // Three runs of the whole song. Other programs run on this machine too, and whatever they take shows up as
    // buffers that came late. The engine does the same work in every run, so the fastest of the three times of a
    // buffer is what that buffer costs; the single runs are shown beside it.
    const BUFFER: usize = 480;
    let buffer = BUFFER as f64 / rate as f64;
    let seconds = frames as f64 / rate as f64;
    let count = frames.div_ceil(BUFFER);
    let mut best = vec![f64::MAX; count];
    let (mut peak, mut most_voices, mut built) = (0f32, 0, 0.0);
    let plan = Arc::new(plan);
    for run in 0..3 {
        let (mut engine, mut remote) = engine(rate);
        let started = Instant::now();
        remote.plan(plan.clone());
        built = started.elapsed().as_secs_f64();
        remote.transport(Transport::Play);
        let mut buf = [0f32; BUFFER * 2];
        let mut times = Vec::with_capacity(count);
        let started = Instant::now();
        for i in 0..count {
            let t = Instant::now();
            engine.fill(&mut buf);
            let took = t.elapsed().as_secs_f64();
            times.push(took);
            best[i] = best[i].min(took);
            peak = buf.iter().fold(peak, |m, v| m.max(v.abs()));
            if i % 50 == 0 {
                most_voices = most_voices.max(remote.state().voices);
            }
        }
        let total = started.elapsed().as_secs_f64();
        times.sort_by(|a, b| a.total_cmp(b));
        println!("run {}: {:.1} % of one core, middle buffer {:.1} % of its 10 ms, worst {:.1} %, late {}", run + 1, total / seconds * 100.0, times[count / 2] / buffer * 100.0, times[count - 1] / buffer * 100.0, times.iter().filter(|t| **t > buffer).count());
    }
    let total: f64 = best.iter().sum();
    best.sort_by(|a, b| a.total_cmp(b));
    let at = |share: f64| best[((count - 1) as f64 * share) as usize] / buffer * 100.0;
    println!("{} channels, {} strips, {} effects, {:.0} s of song at {} Hz in buffers of {} frames", p.channels.len(), p.mixer.len(), effects, seconds, rate, BUFFER);
    println!("processor: {}", std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_else(|_| "unknown".into()));
    println!("compile {:.1} ms, build {:.1} ms", compiled.as_secs_f64() * 1000.0, built * 1000.0);
    println!("share of one core, fastest of three for each buffer: {:.1} %  ({:.1} times as fast as it sounds)", total / seconds * 100.0, seconds / total);
    println!("one buffer, share of its 10 ms: middle {:.1} %, 99 of 100 below {:.1} %, worst {:.1} %", at(0.5), at(0.99), at(1.0));
    println!("buffers that were late in all three runs: {}", best.iter().filter(|t| **t > buffer).count());
    println!("most voices at once: {most_voices}, peak {:.2} dB", 20.0 * peak.max(1e-9).log10());
}
