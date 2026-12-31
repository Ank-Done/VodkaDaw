//! Writes every voice of the engine as a sound file, to look at as pictures (and never to play on this machine):
//! `cargo run --release -p vodkadaw-engine --example look -- out/look`
//! Each drum model, each instrument with its default sound, a few effects, and the export formats.
use vodkadaw_engine::export::{flac, game, wav, Bits};
use vodkadaw_engine::model::*;
use vodkadaw_engine::{catalog, render, Bank, Sound};
use std::path::Path;

fn strip(id: u32) -> Strip {
    Strip { id, name: format!("Strip {id}"), color: String::new(), volume_db: 0.0, pan: 0.0, width: 1.0, mute: false, solo: false, slots: Vec::new(), sends: Vec::new(), out: 0 }
}
fn project() -> Project {
    Project {
        format: 1, name: "Look".into(), by: String::new(), bpm: 120.0, beats_per_bar: 4, swing: 0.0, key: None, channels: Vec::new(), patterns: Vec::new(), playlist: Playlist::default(),
        automations: Vec::new(), mixer: vec![strip(0)], markers: Vec::new(), samples: Vec::new(), game: GameInfo::default(), sung: Vec::new(),
    }
}
fn channel(id: u32, kind: &str, params: &[(&str, f32)]) -> Channel {
    Channel {
        id, name: format!("{kind} {id}"), color: String::new(),
        instrument: Instrument { kind: kind.into(), params: params.iter().map(|(k, v)| (k.to_string(), *v)).collect(), sample: None, preset: None, pack: None },
        volume_db: 0.0, pan: 0.0, mute: false, solo: false, strip: 0, root: 60, choke: 0, hole: false,
    }
}
fn note(t: Ticks, d: Ticks, n: u8, v: f32) -> Note {
    Note { t, d, n, v, p: 0.0, glide: false }
}
fn song(p: &mut Project, chan: u32, len: Ticks, notes: Vec<Note>) {
    let id = p.patterns.len() as u32 + 1;
    let mut pat = Pattern { id, name: String::new(), color: String::new(), len, parts: Default::default() };
    pat.parts.insert(chan, notes);
    p.patterns.push(pat);
    if p.playlist.lanes.is_empty() {
        p.playlist.lanes.push(Lane { name: String::new(), mute: false });
    }
    p.playlist.clips.push(Clip { id, lane: 0, at: 0, len, from: 0, mute: false, what: ClipWhat::Pattern { pattern: id } });
}
fn one(kind: &str, params: &[(&str, f32)], len: Ticks, notes: Vec<Note>, slots: Vec<Slot>) -> Sound {
    let mut p = project();
    p.channels.push(channel(1, kind, params));
    // 12 dB down, so that the master's guard has nothing to do and the voice's own peak can be read.
    p.channels[0].volume_db = -12.0;
    p.mixer[0].slots = slots;
    song(&mut p, 1, len, notes);
    render(&p, &Bank::new(), 48_000.0, None, None, &mut |_| true)
}
fn slot(kind: &str, mix: f32, params: &[(&str, f32)]) -> Slot {
    Slot { kind: kind.into(), params: params.iter().map(|(k, v)| (k.to_string(), *v)).collect(), on: true, mix, listens: None }
}
fn save(folder: &Path, name: &str, sound: &Sound) {
    let path = folder.join(format!("{name}.wav"));
    let written = std::fs::File::create(&path).and_then(|mut f| wav(sound, Bits::F32, &mut f));
    match written {
        Ok(()) => {
            let lift = if name.starts_with("export") { 0.0 } else { 12.0 };
            println!("{name:<22} {:>6.2} s  peak {:>6.1} dB with the fader at 0", sound.seconds(), 20.0 * sound.peak().max(1e-9).log10() + lift)
        }
        Err(e) => eprintln!("{}: {e}", path.display()),
    }
}

fn main() {
    let folder = std::env::args().nth(1).unwrap_or_else(|| "out/look".to_string());
    let folder = Path::new(&folder);
    if let Err(e) = std::fs::create_dir_all(folder) {
        eprintln!("{}: {e}", folder.display());
        std::process::exit(1);
    }
    let cat = catalog();
    // Every drum model, as it comes.
    if let Some(models) = cat.units.iter().find(|u| u.kind == "drum").and_then(|u| u.params.iter().find(|p| p.id == "model")) {
        for (i, name) in models.choices.iter().enumerate() {
            let file = format!("drum-{i:02}-{}", name.en.to_lowercase().replace(' ', "-"));
            // The riser lasts as long as its note; the others ring by themselves.
            let len = if i == 16 { 3840 } else { 240 };
            save(folder, &file, &one("drum", &[("model", i as f32)], 3840, vec![note(0, len, 60, 0.9)], Vec::new()));
        }
    }
    // The 808 with a slide up an octave, as a bass line uses it.
    let mut slide = note(960, 960, 48, 0.9);
    slide.glide = true;
    save(folder, "bass-808-glide", &one("drum", &[("model", 1.0), ("decay", 0.9), ("glide", 0.08)], 1920, vec![note(0, 1000, 36, 0.9), slide], Vec::new()));
    // The instruments with the sound they start with: one low note, then a chord.
    let phrase = || vec![note(0, 900, 45, 0.8), note(960, 1800, 57, 0.8), note(960, 1800, 60, 0.8), note(960, 1800, 64, 0.8)];
    for kind in ["synth", "fm", "pluck", "organ", "choir"] {
        save(folder, &format!("inst-{kind}"), &one(kind, &[], 2880, phrase(), Vec::new()));
    }
    // A low string and a middle one, alone: the fundamental has to be the loudest part.
    save(folder, "pluck-c2", &one("pluck", &[], 3840, vec![note(0, 3840, 36, 0.8)], Vec::new()));
    save(folder, "pluck-c4", &one("pluck", &[], 3840, vec![note(0, 3840, 60, 0.8)], Vec::new()));
    // Seven detuned saws, wide; and the same in the middle of the keyboard held long, to see that it is not hollow.
    let wide = [("wave1", 0.0), ("voices1", 7.0), ("detune1", 0.35), ("spread1", 1.0), ("filterType", 4.0), ("sustain", 1.0), ("mix2", 0.0)];
    save(folder, "synth-supersaw", &one("synth", &wide, 3840, vec![note(0, 3600, 57, 0.8)], Vec::new()));
    save(folder, "synth-saw-high", &one("synth", &[("wave1", 0.0), ("filterType", 4.0), ("sustain", 1.0), ("mix2", 0.0)], 1920, vec![note(0, 1800, 96, 0.8)], Vec::new()));
    save(folder, "synth-square-high", &one("synth", &[("wave1", 1.0), ("filterType", 4.0), ("sustain", 1.0), ("mix2", 0.0)], 1920, vec![note(0, 1800, 91, 0.8)], Vec::new()));
    // A filter turned fast by its envelope, with much resonance.
    save(folder, "synth-filter-sweep", &one("synth", &[("wave1", 0.0), ("cutoff", 200.0), ("reso", 0.85), ("filterEnv", 6.0), ("filterDecay", 0.25), ("sustain", 1.0)], 1920, vec![note(0, 1800, 40, 0.9)], Vec::new()));
    // Effects on a snare: a room, and repeats.
    let snare = || vec![note(0, 240, 60, 0.9)];
    save(folder, "fx-reverb", &one("drum", &[("model", 2.0)], 960, snare(), vec![slot("reverb", 0.5, &[("decay", 2.5)])]));
    save(folder, "fx-delay", &one("drum", &[("model", 2.0)], 960, snare(), vec![slot("delay", 0.5, &[])]));

    // The export formats, for readers outside this program to check.
    let mut p = project();
    p.name = "Look at me".into();
    p.channels.push(channel(1, "drum", &[]));
    p.channels.push(channel(2, "drum", &[("model", 2.0)]));
    p.channels.push(channel(3, "synth", &[]));
    p.channels[1].hole = true;
    p.channels[1].pan = -0.3;
    p.channels[2].pan = 0.4;
    song(&mut p, 1, 3840, (0..4).map(|i| note(i * 960, 240, 60, 0.9)).collect());
    song(&mut p, 2, 3840, vec![note(960, 240, 60, 1.0), note(2880, 240, 60, 0.6), note(3360, 120, 60, 0.6)]);
    song(&mut p, 3, 3840, vec![note(0, 1800, 45, 0.8), note(1920, 1800, 48, 0.8)]);
    p.markers.push(Marker { at: 0, name: "Intro".into() });
    let mix = render(&p, &Bank::new(), 48_000.0, None, None, &mut |_| true);
    save(folder, "export-mix", &mix);
    for (name, bits, as_flac) in [("export-16.wav", Bits::I16, false), ("export-24.wav", Bits::I24, false), ("export-16.flac", Bits::I16, true), ("export-24.flac", Bits::I24, true)] {
        let mut bytes = Vec::new();
        let done = if as_flac { flac(&mix, bits, &mut bytes) } else { wav(&mix, bits, &mut bytes) };
        if let Err(e) = done.and_then(|()| std::fs::write(folder.join(name), &bytes)) {
            eprintln!("{name}: {e}");
        } else {
            println!("{name:<22} {} bytes", bytes.len());
        }
    }
    match game(&p, &Bank::new(), &mut |_| true) {
        Ok(song) => {
            println!("{}.rtsong: {} bytes; header {}", song.id, song.bytes.len(), song.header.to_string().chars().take(400).collect::<String>());
            if let Err(e) = std::fs::write(folder.join(format!("{}.rtsong", song.id)), &song.bytes) {
                eprintln!("{e}");
            }
        }
        Err(e) => eprintln!("the game's file: {e}"),
    }
}
