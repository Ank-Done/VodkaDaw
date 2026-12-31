//! The words of the screens for the transport and for hearing a sound once, as bridge.ts sends them.
use crate::say::{Said, say};
use vodkadaw_engine::model::{Channel, Clip, ClipWhat, Instrument, Lane, Note, Pattern, Playlist, Project, Strip, Ticks};
use vodkadaw_engine::{Mode, Transport, catalog};
use serde::Deserialize;

/// `TransportCmd` of bridge.ts: the engine's own words, with numbers that may come as fractions.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Cmd {
    Play,
    Pause,
    Stop,
    Seek(f64),
    Mode(Which),
    Loop(Option<(f64, f64)>),
    Metronome(bool),
    CountIn(f64),
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Which {
    Song,
    Pattern(u32),
}

fn ticks(v: f64) -> Ticks {
    if v.is_finite() { v.clamp(0.0, f64::from(u32::MAX)) as Ticks } else { 0 }
}

pub fn transport_of(cmd: Cmd) -> Transport {
    match cmd {
        Cmd::Play => Transport::Play,
        Cmd::Pause => Transport::Pause,
        Cmd::Stop => Transport::Stop,
        Cmd::Seek(at) => Transport::Seek(ticks(at)),
        Cmd::Mode(Which::Song) => Transport::Mode(Mode::Song),
        Cmd::Mode(Which::Pattern(id)) => Transport::Mode(Mode::Pattern(id)),
        Cmd::Loop(range) => Transport::Loop(range.map(|(a, b)| (ticks(a), ticks(b))).filter(|(a, b)| b > a)),
        Cmd::Metronome(on) => Transport::Metronome(on),
        Cmd::CountIn(bars) => Transport::CountIn(if bars.is_finite() { bars.round().clamp(1.0, 4.0) as u32 } else { 1 }),
    }
}

/// `Audition` of bridge.ts.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum Hear {
    Path { path: String },
    Sample { sample: u32 },
    Preset { preset: String, #[serde(default)] note: Option<u8> },
    /// An instrument as it comes, every knob at its default.
    Unit { unit: String, #[serde(default)] note: Option<u8> },
}

/// A project of one note, to hear what a preset sounds like before it is put on a channel. A drum is heard as it was
/// made, whatever the note: a channel that gets it has that note as its root.
pub fn one_note(kind: &str, preset: &str, pack: Option<&str>, params: &std::collections::BTreeMap<String, f32>, note: u8, long: u32) -> Project {
    let bar = 4 * vodkadaw_engine::model::PPQ;
    Project {
        format: 1,
        name: String::new(),
        by: String::new(),
        bpm: 120.0,
        beats_per_bar: 4,
        swing: 0.0,
        key: None,
        channels: vec![Channel { id: 1, name: String::new(), color: "#888888".into(), instrument: Instrument { kind: kind.into(), params: params.clone(), sample: None, preset: (!preset.is_empty()).then(|| preset.into()), pack: pack.map(str::to_string) }, volume_db: 0.0, pan: 0.0, mute: false, solo: false, strip: 0, root: if kind == "drum" { note } else { 60 }, choke: 0, hole: false }],
        patterns: vec![Pattern { id: 1, name: String::new(), color: "#888888".into(), len: bar, parts: [(1, vec![Note { t: 0, d: long.min(bar), n: note.min(127), v: 0.8, p: 0.0, glide: false }])].into() }],
        playlist: Playlist { lanes: vec![Lane { name: String::new(), mute: false }], clips: vec![Clip { id: 1, lane: 0, at: 0, len: bar, from: 0, mute: false, what: ClipWhat::Pattern { pattern: 1 } }] },
        automations: Vec::new(),
        mixer: vec![Strip { id: 0, name: String::new(), color: "#888888".into(), volume_db: 0.0, pan: 0.0, width: 1.0, mute: false, solo: false, slots: Vec::new(), sends: Vec::new(), out: 0 }],
        markers: Vec::new(),
        samples: Vec::new(),
        game: Default::default(),
        sung: Vec::new(),
    }
}

/// How long a key is held to judge a sound, in beats at 120: a drum is over at once, a pad or a riser needs time to open.
fn held_beats(kind: &str, tags: &[String]) -> u32 {
    let is = |words: &[&str]| tags.iter().any(|tag| words.contains(&tag.as_str()));
    if is(&["pad", "strings", "choir", "organ", "fx"]) {
        4
    } else if kind == "drum" && !is(&["bass"]) {
        1
    } else {
        2
    }
}

pub fn hear_unit(rate: f32, kind: &str, note: u8) -> Said<vodkadaw_engine::Sound> {
    if !catalog().units.iter().any(|u| u.kind == kind) {
        return Err(say("Este instrumento no está en el programa.", "This instrument is not in the program."));
    }
    let long = held_beats(kind, &[]) * vodkadaw_engine::model::PPQ;
    Ok(vodkadaw_engine::render(&one_note(kind, "", None, &Default::default(), note, long), &vodkadaw_engine::Bank::new(), rate, None, None, &mut |_| true))
}

pub fn hear_preset(rate: f32, preset: &str, note: u8) -> Said<vodkadaw_engine::Sound> {
    let all = catalog();
    let found = all.presets.iter().find(|p| p.id == preset).ok_or_else(|| say("Este sonido ya no está en el programa.", "This sound is not in the program any more."))?;
    Ok(vodkadaw_engine::render(&one_note(&found.kind, &found.id, found.pack.as_deref(), &found.params, note, held_beats(&found.kind, &found.tags) * vodkadaw_engine::model::PPQ), &vodkadaw_engine::Bank::new(), rate, None, None, &mut |_| true))
}

/// Text that came in a header of a request, where only plain letters travel: the page writes each byte of
/// its UTF-8 as two hex digits. Nothing is returned for anything else.
pub fn text_from_hex(hex: &str) -> Option<String> {
    if hex.len() % 2 != 0 || hex.len() > 2048 || !hex.is_ascii() {
        return None;
    }
    let bytes: Option<Vec<u8>> = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok()).collect();
    String::from_utf8(bytes?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_travels_as_hex() {
        assert_eq!(text_from_hex("476f6c706520c3b12e776176").as_deref(), Some("Golpe ñ.wav"));
        assert_eq!(text_from_hex(""), Some(String::new()));
        assert_eq!(text_from_hex("4"), None);
        assert_eq!(text_from_hex("zz"), None);
        assert_eq!(text_from_hex("ff"), None, "not UTF-8");
    }

    #[test]
    fn the_transport_words_of_the_screens_are_understood() {
        let read = |text: &str| transport_of(serde_json::from_str(text).expect(text));
        assert_eq!(read(r#""play""#), Transport::Play);
        assert_eq!(read(r#""stop""#), Transport::Stop);
        assert_eq!(read(r#"{"seek":1920}"#), Transport::Seek(1920));
        assert_eq!(read(r#"{"seek":-5.5}"#), Transport::Seek(0));
        assert_eq!(read(r#"{"mode":"song"}"#), Transport::Mode(Mode::Song));
        assert_eq!(read(r#"{"mode":{"pattern":3}}"#), Transport::Mode(Mode::Pattern(3)));
        assert_eq!(read(r#"{"loop":[0,3840]}"#), Transport::Loop(Some((0, 3840))));
        assert_eq!(read(r#"{"loop":null}"#), Transport::Loop(None));
        assert_eq!(read(r#"{"loop":[100,100]}"#), Transport::Loop(None), "a loop of no length is no loop");
        assert_eq!(read(r#"{"metronome":true}"#), Transport::Metronome(true));
        assert_eq!(read(r#"{"countIn":2}"#), Transport::CountIn(2));
        assert_eq!(read(r#"{"countIn":99.5}"#), Transport::CountIn(4));
        assert!(serde_json::from_str::<Cmd>(r#""explode""#).is_err());
        let hear = |text: &str| serde_json::from_str::<Option<Hear>>(text).expect(text);
        assert!(matches!(hear(r#"{"path":"C:/a.wav"}"#), Some(Hear::Path { .. })));
        assert!(matches!(hear(r#"{"sample":4}"#), Some(Hear::Sample { sample: 4 })));
        assert!(matches!(hear(r#"{"preset":"kick-808"}"#), Some(Hear::Preset { note: None, .. })));
        assert!(hear("null").is_none());
    }

    #[test]
    fn every_preset_of_an_instrument_can_be_heard() {
        crate::say::set_language("en");
        let all = catalog();
        let mut heard = 0;
        for preset in all.presets.iter().filter(|p| all.unit(&p.kind).is_some()).take(12) {
            let sound = hear_preset(48_000.0, &preset.id, 60).expect("a sound");
            // One bar at 120, and the time the sound needs to die away.
            assert!((1.5..8.0).contains(&sound.seconds()), "{}: {} s", preset.id, sound.seconds());
            heard += usize::from(sound.peak() > 0.001);
        }
        assert!(all.presets.is_empty() || heard > 0, "no preset made a sound");
        assert!(hear_preset(48_000.0, "no such preset", 60).is_err());
    }

    /// Pointing at a sound must tell what it is, soon: every one is heard, basses low and pads until they are open.
    #[test]
    fn every_sound_of_the_menus_is_heard_before_it_is_chosen() {
        let all = catalog();
        let level = |s: &vodkadaw_engine::Sound| s.peak();
        let mut slowest = (0.0f32, String::new());
        for preset in &all.presets {
            let note = if preset.tags.iter().any(|t| t == "bass") { 36 } else { 60 };
            let start = std::time::Instant::now();
            let sound = hear_preset(48_000.0, &preset.id, note).expect("a sound");
            let took = start.elapsed().as_secs_f32();
            if took > slowest.0 {
                slowest = (took, preset.id.clone());
            }
            assert!(level(&sound) > 0.03 && level(&sound) < 1.6, "{} peaks at {}", preset.id, level(&sound));
        }
        println!("slowest: {} {} s", slowest.1, slowest.0);
        for unit in all.units.iter().filter(|u| ["drum", "synth", "fm", "pluck", "organ", "choir"].contains(&u.kind)) {
            assert!(level(&hear_unit(48_000.0, &unit.kind, 60).expect("a sound")) > 0.03, "{}", unit.kind);
        }
        assert!(hear_unit(48_000.0, "no such unit", 60).is_err());
        let hear = |text: &str| serde_json::from_str::<Hear>(text).ok();
        assert!(matches!(hear(r#"{"unit":"synth","note":60}"#), Some(Hear::Unit { note: Some(60), .. })));
        assert_eq!((held_beats("drum", &[]), held_beats("drum", &["bass".into()]), held_beats("synth", &["pad".into()]), held_beats("synth", &[])), (1, 2, 4, 2));
    }

    /// The deep 808 on its low key is heard as the channel will play it, not two octaves under it.
    #[test]
    fn a_drum_is_heard_at_its_own_pitch() {
        let (low, middle) = (hear_preset(48_000.0, "bass.808-largo", 36).expect("a sound"), hear_preset(48_000.0, "bass.808-largo", 60).expect("a sound"));
        let turns = |s: &vodkadaw_engine::Sound| (4800..24_000).filter(|&i| (s.at(i).0 < 0.0) != (s.at(i + 1).0 < 0.0)).count();
        assert!(turns(&low) > 10 && turns(&low) == turns(&middle), "{} and {}", turns(&low), turns(&middle));
    }
}
