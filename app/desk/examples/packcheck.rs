//! Plays every pack of recordings of a folder through the real player and measures what nobody can listen to:
//! pitch of every note of a scale at two strengths, level against the synth sounds, clicks where a loop repeats
//! and steps where the recording changes, memory, time to load and the time until a note speaks.
//! `cargo run --release -p vodkadaw-desk --example packcheck -- <packs folder> [out.jsonl]`
#[path = "../../../engine/tests/common/measure.rs"]
mod measure;

use std::time::Instant;
use vodkadaw_engine::model::{Note, Project, PPQ};
use vodkadaw_engine::pack;
use vodkadaw_engine::{render, Bank, Sound};

const RATE: f32 = 48_000.0;

fn hz(key: f32) -> f32 {
    440.0 * 2f32.powf((key - 69.0) / 12.0)
}
fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}
fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}
fn left(s: &Sound) -> Vec<f32> {
    let ch = s.channels.max(1) as usize;
    s.data.chunks_exact(ch).map(|f| f.iter().sum::<f32>() / ch as f32).collect()
}
fn song(info: &pack::PackInfo, notes: Vec<Note>, beats: u32) -> Project {
    let mut p = vodkadaw_desk::ask::one_note("multi", "", Some(&info.id), &info.params, 60, PPQ);
    let len = beats * PPQ;
    p.channels[0].volume_db = -12.0;
    p.patterns[0].len = len;
    p.patterns[0].parts = [(1, notes)].into();
    p.playlist.clips[0].len = len;
    p
}
fn play(info: &pack::PackInfo, notes: Vec<Note>, beats: u32) -> Sound {
    render(&song(info, notes, beats), &Bank::new(), RATE, None, None, &mut |_| true)
}
/// How many cents a stretch is off the pitch it should have, looked for within a semitone either way: the sound
/// is laid over itself a few waves later, and the shift that fits best says how long a wave really is. `None`
/// when it does not repeat (noise, silence).
fn cents_off(x: &[f32], rate: f32, should: f32) -> Option<f32> {
    let wave = rate / should;
    let fit = |lag: usize, n: usize| -> f32 {
        let (mut ab, mut aa, mut bb) = (0f32, 1e-12f32, 1e-12f32);
        for i in 0..n {
            ab += x[i] * x[i + lag];
            aa += x[i] * x[i];
            bb += x[i + lag] * x[i + lag];
        }
        ab / (aa * bb).sqrt()
    };
    let best = |middle: f32, spread: f32| -> Option<(f32, f32)> {
        let (a, b) = ((middle * (1.0 - spread)).floor() as usize, (middle * (1.0 + spread)).ceil() as usize + 1);
        let n = x.len().checked_sub(b + 2)?.min(8192);
        if n < 256 {
            return None;
        }
        let fits: Vec<f32> = (a.max(2) - 1..=b + 1).map(|lag| fit(lag, n)).collect();
        let at = (1..fits.len() - 1).max_by(|i, j| fits[*i].total_cmp(&fits[*j]))?;
        let (l, m, r) = (fits[at - 1], fits[at], fits[at + 1]);
        let fine = if (l - 2.0 * m + r).abs() > 1e-9 { 0.5 * (l - r) / (l - 2.0 * m + r) } else { 0.0 };
        Some(((a.max(2) - 1 + at) as f32 + fine.clamp(-1.0, 1.0), m))
    };
    // First a few waves, where a semitone either way cannot be taken for a wave more or less; then many, for the cents.
    let few = (48.0 / wave).ceil().max(1.0);
    let (lag, _) = best(few * wave, 0.06)?;
    let found = lag / few;
    let many = (700.0 / found).ceil().max(few);
    let (lag, how_well) = best(many * found, (0.45 / many).min(0.06))?;
    (how_well > 0.5).then(|| -1200.0 * (lag / many / wave).log2())
}

/// How sharp the sharpest corner of a stretch is against its usual corners: a click is one sample that bends
/// many times harder than the sound around it.
/// Comes with the time of that corner in seconds.
fn corner_at(x: &[f32]) -> (f32, f32) {
    let bend: Vec<f32> = x.windows(3).map(|w| (w[2] - 2.0 * w[1] + w[0]).abs()).collect();
    let tops: Vec<f32> = bend.chunks(480).map(|c| c.iter().cloned().fold(0.0, f32::max)).collect();
    let loudest = tops.iter().cloned().fold(0.0, f32::max);
    // A stretch of 10 ms against the two before and the two after it; what is 50 dB under the loudest is not heard.
    (2..tops.len().saturating_sub(2)).map(|i| (tops[i] / tops[i - 2].max(tops[i - 1]).max(tops[i + 1]).max(tops[i + 2]).max(loudest * 0.003).max(1e-7), i as f32 * 0.01)).fold((0.0, 0.0), |a, b| if b.0 > a.0 { b } else { a })
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let Some(folder) = args.get(1) else {
        eprintln!("usage: packcheck <packs folder> [out.jsonl]");
        std::process::exit(2);
    };
    let t = Instant::now();
    let wrong = vodkadaw_desk::packs::offer_all(&[folder.into()]);
    let listed = t.elapsed().as_secs_f32() * 1000.0;
    for line in &wrong {
        println!("LEFT OUT {line}");
    }
    let known = pack::known();
    let presets = vodkadaw_engine::catalog().presets.iter().filter(|p| p.pack.is_some()).count();
    println!("{} packs described in {listed:.0} ms; {presets} sounds of the catalog play them", known.len());
    println!("{:<28} {:>5} {:>6} {:>6} {:>7} | {:>6} {:>6} {:>5} | {:>6} {:>6} | {:>6} {:>5} {:>5} {:>5} | {:>6}", "pack", "zones", "MB", "load", "speaks", "cents", "worst", "none", "loud", "peak", "click", "dip", "held", "step", "chord");
    let mut lines = Vec::new();
    let (mut total_bytes, mut total_load) = (0usize, 0f32);
    for info in known.iter().filter(|i| args.get(3).is_none_or(|only| i.id.contains(only.as_str()))) {
        let t = Instant::now();
        let pack = match pack::fetch(&info.id) {
            Ok(pack) => pack,
            Err(why) => {
                println!("{:<28} CANNOT BE READ: {why}", info.id);
                continue;
            }
        };
        let load = t.elapsed().as_secs_f32() * 1000.0;
        let bytes = pack.bytes();
        total_bytes += bytes;
        total_load += load;
        let roots: Vec<f32> = pack.zones.iter().map(|z| z.root).collect();
        let (lo, hi) = (roots.iter().cloned().fold(f32::MAX, f32::min).round() as u8, roots.iter().cloned().fold(0.0, f32::max).round() as u8);
        let looped = pack.zones.iter().filter(|z| z.looped.is_some()).count();
        let rates: std::collections::BTreeSet<u32> = pack.zones.iter().map(|z| z.sound.rate).collect();
        // Each recording by itself, before the player touches it: is it on the key and the cents its pack says?
        let mut mistuned = Vec::new();
        let mut late = Vec::new();
        for (z, zi) in pack.zones.iter().zip(&info.zones) {
            let ch = z.sound.channels.max(1) as usize;
            let own: Vec<f32> = z.sound.data.chunks_exact(ch).map(|f| f.iter().sum::<f32>() / ch as f32).collect();
            let r = z.sound.rate as f32;
            let top = own.iter().fold(0f32, |m, v| m.max(v.abs()));
            let start = own.iter().position(|v| v.abs() >= top / 3.0).unwrap_or(0);
            if start as f32 / r > 0.08 {
                late.push(format!("{} {:.0}ms", zi.file, start as f32 / r * 1000.0));
            }
            let from = (start + (0.08 * r) as usize).min(own.len());
            let to = (from + (0.35 * r) as usize).min(own.len());
            if let Some(c) = cents_off(&own[from..to], r, hz(z.root)) {
                if c.abs() > 20.0 {
                    mistuned.push(format!("{} {c:+.0}", zi.file));
                }
            }
        }

        // A whole-tone scale over the recorded range, half a second a note, soft and loud.
        let keys: Vec<u8> = (lo..=hi).step_by(2).collect();
        let (mut cents, mut silent, mut speaks, mut steps) = (Vec::new(), 0usize, Vec::new(), Vec::new());
        let mut off_notes = Vec::new();
        for vel in [0.45f32, 0.95] {
            let notes: Vec<Note> = keys.iter().enumerate().map(|(i, k)| Note { t: i as u32 * PPQ, d: PPQ * 4 / 5, n: *k, v: vel, p: 0.0, glide: false }).collect();
            let out = left(&play(info, notes, keys.len() as u32 + 2));
            let mut before: Option<f32> = None;
            for (i, k) in keys.iter().enumerate() {
                let at = (i as f32 * 0.5 * RATE) as usize;
                let part = &out[at.min(out.len())..(at + (0.4 * RATE) as usize).min(out.len())];
                let top = part.iter().fold(0f32, |m, v| m.max(v.abs()));
                if top < 1e-4 {
                    silent += 1;
                    before = None;
                    continue;
                }
                // The time until the note speaks: when it first reaches a third of its top.
                speaks.push(part.iter().position(|v| v.abs() >= top / 3.0).unwrap_or(0) as f32 / RATE * 1000.0);
                let body = &part[(0.12 * RATE) as usize..];
                if let Some(c) = cents_off(body, RATE, hz(*k as f32)) {
                    cents.push(c);
                    if c.abs() > 25.0 {
                        off_notes.push(format!("{k}@{:.0}:{c:+.0}", vel * 127.0));
                    }
                }
                let level = db(rms(body));
                if let Some(b) = before {
                    steps.push((level - b).abs());
                }
                before = Some(level);
            }
        }
        let mean = cents.iter().sum::<f32>() / cents.len().max(1) as f32;
        let worst = cents.iter().fold(0f32, |m, c| m.max(c.abs()));
        let speak = { let mut s = speaks.clone(); s.sort_by(f32::total_cmp); s.get(s.len() / 2).copied().unwrap_or(0.0) };
        let step = steps.iter().cloned().fold(0.0, f32::max);

        // One note in the middle, as the synth sounds are measured: loudness and peak with the fader at -12 dB.
        let mid = if info.group.starts_with("bass") || info.tags.iter().any(|t| t == "bass") { 36 } else { 60 }.clamp(lo, hi);
        let one = play(info, vec![Note { t: 0, d: 2 * PPQ, n: mid, v: 0.8, p: 0.0, glide: false }], 6);
        let look = measure::look(&one, 0.4);

        // A note held for eight seconds on a low, a middle and a high key: clicks where the loop repeats, dips, and
        // how much of the note is left at the end.
        let (mut click, mut dip, mut kept) = (0f32, 0f32, 0f32);
        let mut clicks = Vec::new();
        for k in [lo, ((lo as u16 + hi as u16) / 2) as u8, hi] {
            let out = left(&play(info, vec![Note { t: 0, d: 16 * PPQ, n: k, v: 0.9, p: 0.0, glide: false }], 20));
            let body = &out[(0.6 * RATE) as usize..(7.9 * RATE) as usize];
            let (c, when) = corner_at(body);
            if c > 4.0 {
                clicks.push(format!("key {k} at {:.2} s ({c:.0}x)", when + 0.6));
            }
            click = click.max(c);
            let blocks: Vec<f32> = body.chunks(2400).map(rms).collect();
            let mut sorted = blocks.clone();
            sorted.sort_by(f32::total_cmp);
            let usual = sorted[sorted.len() / 2];
            // A dip is judged only while the note is still there: a plucked string fades by itself.
            if usual > 1e-4 && rms(&out[(7.0 * RATE) as usize..(7.9 * RATE) as usize]) > 0.25 * rms(&out[(0.6 * RATE) as usize..(1.5 * RATE) as usize]) {
                dip = dip.max(-db(blocks.iter().cloned().fold(f32::MAX, f32::min) / usual));
            }
            kept = kept.max(db(rms(&out[(7.0 * RATE) as usize..(7.9 * RATE) as usize]) / rms(&out[(0.6 * RATE) as usize..(1.5 * RATE) as usize])).max(-99.0));
            if k == lo { kept = db(rms(&out[(7.0 * RATE) as usize..(7.9 * RATE) as usize]) / rms(&out[(0.6 * RATE) as usize..(1.5 * RATE) as usize]).max(1e-9)).max(-99.0) }
        }

        // On request (PACKCHECK_HELD=79-96): each of these keys held for eight seconds, and the deepest fall of its
        // level under its usual level, 30 ms at a time, from 0.3 s on. Finds a hole a note passes through once.
        if let Ok(range) = std::env::var("PACKCHECK_HELD") {
            let ends: Vec<u8> = range.split('-').filter_map(|x| x.trim().parse().ok()).collect();
            if let [from, to] = ends[..] {
                for k in from..=to {
                    let out = left(&play(info, vec![Note { t: 0, d: 16 * PPQ, n: k, v: 0.9, p: 0.0, glide: false }], 20));
                    let body = &out[(0.3 * RATE) as usize..(7.9 * RATE) as usize];
                    let blocks: Vec<f32> = body.chunks(1440).map(rms).collect();
                    let mut sorted = blocks.clone();
                    sorted.sort_by(f32::total_cmp);
                    let usual = sorted[sorted.len() / 2].max(1e-9);
                    let (at, low) = blocks.iter().enumerate().fold((0, f32::MAX), |m, (i, b)| if *b < m.1 { (i, *b) } else { m });
                    let top = sorted[sorted.len() - 1];
                    println!("    held key {k}: deepest {:.1} dB under its usual level at {:.2} s, highest {:.1} dB over it", -db(low.max(1e-9) / usual), 0.3 + at as f32 * 0.03, db(top / usual));
                }
            }
        }

        // A chord of three, loud, with the fader at -12 dB: its peak says how much room a new channel has.
        let chord = play(info, [0u8, 4, 7].iter().map(|s| Note { t: 0, d: 4 * PPQ, n: (mid + s).min(127), v: 0.95, p: 0.0, glide: false }).collect(), 8);
        let chord_peak = db(chord.peak());

        println!(
            "{:<28} {:>5} {:>6.1} {:>6.0} {:>7.1} | {:>+6.1} {:>6.1} {:>5} | {:>6.1} {:>6.1} | {:>6.1} {:>5.1} {:>5.0} {:>5.1} | {:>6.1}{}",
            info.id, pack.zones.len(), bytes as f32 / 1e6, load, speak, mean, worst, silent, look.loud_db, look.peak_db, click, dip, kept, step, chord_peak,
            if off_notes.is_empty() { String::new() } else { format!("  off: {}", off_notes.join(" ")) }
        );
        if !mistuned.is_empty() {
            println!("    recordings off their own root+fine: {}", mistuned.join(", "));
        }
        if !clicks.is_empty() {
            println!("    a held note has a sharp corner: {}", clicks.join(", "));
        }
        if !late.is_empty() {
            println!("    recordings that start late: {}", late.join(", "));
        }
        lines.push(serde_json::json!({
            "id": info.id, "group": info.group, "zones": pack.zones.len(), "looped": looped, "rates": rates, "lo": lo, "hi": hi, "bytes": bytes, "loadMs": load,
            "speaksMs": speak, "centsMean": mean, "centsWorst": worst, "silentNotes": silent, "offNotes": off_notes, "mistuned": mistuned, "clicks": clicks, "late": late, "loud": look.loud_db, "peak": look.peak_db,
            "click": click, "dipDb": dip, "keptDb": kept, "stepDb": step, "chordPeak": chord_peak,
        }));
        drop(pack);
        // As the program does it: what is not used any more goes, so the check never holds all packs at once.
        pack::release_unused(std::time::Duration::ZERO);
    }
    println!("all packs: {:.0} MB in memory if all were loaded at once, {:.1} s to load them all; in memory now: {}", total_bytes as f32 / 1e6, total_load / 1000.0, pack::in_memory().len());
    if let Some(path) = args.get(2) {
        let text: String = lines.iter().map(|l| l.to_string() + "\n").collect();
        if let Err(e) = std::fs::write(path, text) {
            eprintln!("{path}: {e}");
        }
    }
}
