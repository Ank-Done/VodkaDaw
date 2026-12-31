//! Helpers for the tests: small projects, and ways to look at sound.
#![allow(dead_code)]
use vodkadaw_engine::model::*;
use vodkadaw_engine::{compile, engine, Bank, Engine, Remote, Transport};
use std::sync::Arc;

pub mod flac;
pub mod measure;

pub const RATE: f32 = 48_000.0;
/// At 120 beats a minute and 48 kHz one tick is exactly 25 frames.
pub const FPT: usize = 25;

pub fn strip(id: u32) -> Strip {
    Strip { id, name: format!("Strip {id}"), color: String::new(), volume_db: 0.0, pan: 0.0, width: 1.0, mute: false, solo: false, slots: Vec::new(), sends: Vec::new(), out: 0 }
}
pub fn slot(kind: &str, params: &[(&str, f32)]) -> Slot {
    Slot { kind: kind.into(), params: params.iter().map(|(k, v)| (k.to_string(), *v)).collect(), on: true, mix: 1.0, listens: None }
}
pub fn project() -> Project {
    Project {
        format: 1, name: "test".into(), by: String::new(), bpm: 120.0, beats_per_bar: 4, swing: 0.0, key: None, channels: Vec::new(), patterns: Vec::new(), playlist: Playlist::default(),
        automations: Vec::new(), mixer: vec![strip(0)], markers: Vec::new(), samples: Vec::new(), game: GameInfo::default(), sung: Vec::new(),
    }
}
pub fn channel(id: u32, kind: &str, params: &[(&str, f32)]) -> Channel {
    Channel {
        id, name: format!("{kind} {id}"), color: String::new(),
        instrument: Instrument { kind: kind.into(), params: params.iter().map(|(k, v)| (k.to_string(), *v)).collect(), sample: None, preset: None, pack: None },
        volume_db: 0.0, pan: 0.0, mute: false, solo: false, strip: 0, root: 60, choke: 0, hole: false,
    }
}
/// A pure tone without a filter: every jump in it is the engine's doing.
pub fn sine(id: u32) -> Channel {
    channel(id, "synth", &[("wave1", 3.0), ("filterType", 4.0), ("sustain", 1.0), ("release", 0.05), ("velocity", 0.0)])
}
pub fn note(t: Ticks, d: Ticks, n: u8) -> Note {
    Note { t, d, n, v: 0.8, p: 0.0, glide: false }
}
/// Adds a pattern with these notes for one channel and a clip that plays it once from the start of the song.
pub fn song(p: &mut Project, chan: u32, len: Ticks, notes: &[Note]) {
    let id = p.patterns.len() as u32 + 1;
    let mut pat = Pattern { id, name: format!("P{id}"), color: String::new(), len, parts: Default::default() };
    pat.parts.insert(chan, notes.to_vec());
    p.patterns.push(pat);
    if p.playlist.lanes.is_empty() {
        p.playlist.lanes.push(Lane { name: "1".into(), mute: false });
    }
    p.playlist.clips.push(Clip { id, lane: 0, at: 0, len, from: 0, mute: false, what: ClipWhat::Pattern { pattern: id } });
}

/// The engine as the program runs it, with the project loaded and standing at the start.
pub fn live(p: &Project) -> (Engine, Remote) {
    let (engine, mut remote) = engine(RATE);
    remote.plan(Arc::new(compile(p, &Bank::new(), RATE)));
    (engine, remote)
}
pub fn fill(engine: &mut Engine, frames: usize, out: &mut Vec<f32>) {
    let mut buf = vec![0f32; frames * 2];
    engine.fill(&mut buf);
    out.extend_from_slice(&buf);
}
pub fn play(p: &Project, frames: usize) -> Vec<f32> {
    let (mut engine, mut remote) = live(p);
    remote.transport(Transport::Play);
    let mut out = Vec::new();
    fill(&mut engine, frames, &mut out);
    out
}

/// The biggest step between two neighbouring samples of the same side.
pub fn jump(stereo: &[f32]) -> f32 {
    stereo.windows(4).step_by(2).fold(0f32, |m, w| m.max((w[2] - w[0]).abs()).max((w[3] - w[1]).abs()))
}
pub fn peak(data: &[f32]) -> f32 {
    data.iter().fold(0f32, |m, v| m.max(v.abs()))
}
pub fn left(stereo: &[f32]) -> Vec<f32> {
    stereo.iter().step_by(2).copied().collect()
}
pub fn rms(data: &[f32]) -> f32 {
    (data.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / data.len().max(1) as f64).sqrt() as f32
}
pub fn db(x: f32) -> f32 {
    20.0 * x.max(1e-12).log10()
}

/// The strength of each frequency in a stretch of sound whose length is a power of two. Entry `k` is the tone of
/// `k * rate / len` Hz; a full-scale sine reads 1.
pub fn spectrum(data: &[f32]) -> Vec<f32> {
    let n = data.len();
    assert!(n.is_power_of_two());
    // A window that falls to nothing at both ends (Blackman-Harris): a tone then shows as a narrow peak 90 dB
    // above its skirts, whether or not a whole number of its waves fits.
    let w = |i: usize| {
        let x = std::f64::consts::TAU * i as f64 / n as f64;
        0.35875 - 0.48829 * x.cos() + 0.14128 * (2.0 * x).cos() - 0.01168 * (3.0 * x).cos()
    };
    let (mut re, mut im): (Vec<f64>, Vec<f64>) = (data.iter().enumerate().map(|(i, v)| *v as f64 * w(i)).collect(), vec![0.0; n]);
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let angle = -std::f64::consts::TAU / len as f64;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (c, s) = ((angle * k as f64).cos(), (angle * k as f64).sin());
                let (a, b) = (start + k, start + k + len / 2);
                let (tr, ti) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                (re[b], im[b]) = (re[a] - tr, im[a] - ti);
                (re[a], im[a]) = (re[a] + tr, im[a] + ti);
            }
        }
        len *= 2;
    }
    (0..n / 2).map(|k| ((re[k] * re[k] + im[k] * im[k]).sqrt() / (n as f64 * 0.35875 / 2.0)) as f32).collect()
}

/// How loud everything is that is neither the tone of `hz` nor one of its overtones, against the loudest of them,
/// in dB. In a clean wave only noise is left; false tones from aliasing show up here.
pub fn strangers(data: &[f32], hz: f32, rate: f32) -> f32 {
    let s = spectrum(data);
    let bin = rate / data.len() as f32;
    let near = (60.0 / bin).ceil() as i64 + 6;
    let (mut own, mut other) = (0f32, 0f32);
    for (k, v) in s.iter().enumerate().skip((40.0 / bin) as usize) {
        let f = k as f32 * bin;
        let harmonic = (f / hz).round().max(1.0);
        if ((f - harmonic * hz) / bin).abs() as i64 <= near {
            own = own.max(*v);
        } else {
            other = other.max(*v);
        }
    }
    db(other) - db(own)
}

/// A whole song for measuring: 24 channels, 12 strips and 20 effects, as the plan's third goal asks, `bars` long
/// at 128 beats a minute. Every instrument of the catalog plays in it, chords and all.
pub fn big(bars: u32) -> Project {
    let mut p = project();
    p.bpm = 128.0;
    p.swing = 0.15;
    for id in 1..12 {
        p.mixer.push(strip(id));
    }
    // Drums, bass, chords, lead, keys, voices, plucks; two rooms and an echo that the others send into.
    let fx: [&[(&str, &[(&str, f32)])]; 12] = [
        &[("eq", &[("gain5", 1.5)]), ("comp", &[("threshold", -12.0), ("ratio", 2.0)]), ("limiter", &[("gain", 2.0)])],
        &[("eq", &[("gain1", 3.0), ("gain4", 2.0)]), ("comp", &[]), ("drive", &[("amount", 0.2)])],
        &[("eq", &[("lowCut", 40.0)]), ("drive", &[("amount", 0.35)])],
        &[("eq", &[("gain3", -3.0)]), ("chorus", &[]), ("width", &[])],
        &[("filter", &[("lfoDepth", 1.5)]), ("comp", &[])],
        &[("phaser", &[])],
        &[("eq", &[("gain2", -2.0)])],
        &[("gate", &[])],
        &[("comp", &[])],
        &[("reverb", &[("decay", 3.5), ("size", 0.8)])],
        &[("reverb", &[("decay", 0.9), ("size", 0.3)]), ("eq", &[("lowCut", 200.0)])],
        &[("delay", &[])],
    ];
    for (s, list) in fx.iter().enumerate() {
        p.mixer[s].slots = list.iter().map(|(kind, params)| slot(kind, params)).collect();
    }
    for s in 1..9 {
        p.mixer[s].sends.push(Send { to: 9 + (s as u32 % 3), db: -12.0 });
    }
    let mut duck = slot("duck", &[]);
    duck.listens = Some(1);
    p.mixer[3].slots.push(duck);

    let kinds: [(&str, &[(&str, f32)], u32); 24] = [
        ("drum", &[("model", 0.0)], 1), ("drum", &[("model", 2.0)], 1), ("drum", &[("model", 3.0)], 1), ("drum", &[("model", 5.0)], 1),
        ("drum", &[("model", 6.0)], 1), ("drum", &[("model", 7.0)], 1), ("drum", &[("model", 10.0)], 1), ("drum", &[("model", 8.0)], 1),
        ("drum", &[("model", 1.0), ("decay", 0.8)], 2), ("synth", &[("mode", 1.0), ("sub", 0.5)], 2),
        ("synth", &[("voices1", 7.0), ("detune1", 0.3), ("spread1", 1.0)], 3), ("synth", &[("voices1", 5.0), ("wave2", 1.0), ("mix2", 0.5)], 3),
        ("synth", &[("voices1", 3.0), ("lfo1Cutoff", 1.0)], 4), ("synth", &[("wave1", 1.0)], 4),
        ("fm", &[], 5), ("fm", &[("algo", 3.0)], 5), ("organ", &[], 6), ("organ", &[], 6),
        ("choir", &[], 7), ("choir", &[], 7), ("pluck", &[], 8), ("pluck", &[], 8), ("synth", &[("voices1", 7.0), ("voices2", 7.0), ("mix2", 1.0)], 3), ("fm", &[], 4),
    ];
    for (i, (kind, params, strip)) in kinds.iter().enumerate() {
        let id = i as u32 + 1;
        let mut c = channel(id, kind, params);
        c.strip = *strip;
        c.volume_db = -14.0;
        c.pan = ((i % 5) as f32 - 2.0) * 0.2;
        p.channels.push(c);
        // One bar: drums on their steps, the others a four-note chord that changes twice a bar, or a running line.
        let notes: Vec<Note> = match (*kind, i) {
            ("drum", 0) => (0..4).map(|b| note(b * 960, 200, 60)).collect(),
            ("drum", 8) => vec![note(0, 700, 36), note(1440, 400, 39), note(2880, 700, 34)],
            ("drum", _) => (0..16).filter(|s| (s * (i as u32 + 3)) % 5 < 2).map(|s| note(s * 240, 120, 60)).collect(),
            (_, i) if i % 2 == 0 => [0u32, 1920].iter().flat_map(|t| [48u8, 55, 60, 63].map(|n| note(*t, 1800, n + (*t / 1920) as u8 * 2))).collect(),
            _ => (0..16).map(|s| note(s * 240, 200, 60 + [0u8, 3, 7, 10, 12, 7, 3, 10][s as usize % 8])).collect(),
        };
        let pattern = id;
        let mut pat = Pattern { id: pattern, name: format!("P{id}"), color: String::new(), len: 3840, parts: Default::default() };
        pat.parts.insert(id, notes);
        p.patterns.push(pat);
        p.playlist.lanes.push(Lane { name: format!("{id}"), mute: false });
        p.playlist.clips.push(Clip { id, lane: i as u32, at: 0, len: 3840 * bars, from: 0, mute: false, what: ClipWhat::Pattern { pattern } });
    }
    p.automations.push(Automation { id: 1, name: "cut".into(), target: Target::Channel { id: 11, param: "cutoff".into() }, points: vec![Point { t: 0, v: 0.3, bend: 0.4 }, Point { t: 3840 * bars, v: 0.95, bend: 0.0 }] });
    p.playlist.clips.push(Clip { id: 99, lane: 0, at: 0, len: 3840 * bars, from: 0, mute: false, what: ClipWhat::Automation { automation: 1 } });
    p
}
