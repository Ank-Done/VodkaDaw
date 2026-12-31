//! What the tools must never do to a person's files, and smaller things a musician notices: sections of an
//! excerpt, flats in flat keys, one spelling for dotted values.
use serde_json::{Value, json};
use std::path::PathBuf;
use vodkadaw_mcp::rpc::serve;

/// Sends the calls to a fresh server and gives back the text of each answer and whether it was a refusal.
fn talk(calls: &[(&str, Value)]) -> Vec<(String, bool)> {
    let mut input = String::from("{\"jsonrpc\":\"2.0\",\"id\":0,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-06-18\"}}\n");
    for (i, (name, args)) in calls.iter().enumerate() {
        input.push_str(&(json!({ "jsonrpc": "2.0", "id": i + 1, "method": "tools/call", "params": { "name": name, "arguments": args } }).to_string() + "\n"));
    }
    let mut output = Vec::new();
    serve(input.as_bytes(), &mut output).expect("served");
    let lines: Vec<Value> = String::from_utf8(output).expect("text").lines().map(|l| serde_json::from_str(l).expect("JSON")).collect();
    lines[1..].iter().map(|l| (l["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string(), l["result"]["isError"] == true)).collect()
}

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("vodkadaw-review-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder of its own");
    folder
}

/// A song of eight bars with a bass that is the player's line: Intro (4 bars), Drop (4 bars).
fn song() -> Vec<(&'static str, Value)> {
    vec![
        ("vodka_session", json!({ "action": "new", "name": "Review", "bpm": 120, "key": "F minor" })),
        ("vodka_instrument", json!({ "preset": "bass.sub", "name": "Bass", "player_line": true })),
        ("vodka_write", json!({ "pattern": "Line", "channel": "Bass", "notes": "F3:1/4 Ab3 C4 Eb4" })),
        ("vodka_arrange", json!({ "sections": [{ "name": "Intro", "bars": 4, "patterns": ["Line"] }, { "name": "Drop", "bars": 4, "patterns": ["Line"] }] })),
    ]
}

#[test]
fn a_file_that_is_there_is_not_replaced_unasked() {
    let folder = folder("files");
    let at = |name: &str| folder.join(name).to_string_lossy().replace('\\', "/");
    let theirs = ["taken.wav", "taken.flac", "taken.rtsong", "taken.png", "other.vodka", "stems/Review - 01 Bass.wav"];
    std::fs::create_dir_all(folder.join("stems")).expect("folder");
    for name in theirs {
        std::fs::write(folder.join(name), b"the person's own").expect("their file");
    }
    let mut calls = song();
    let first = calls.len();
    calls.extend([
        ("vodka_render", json!({ "path": at("taken.wav") })),
        ("vodka_render", json!({ "path": at("taken"), "format": "flac" })),
        ("vodka_render", json!({ "path": at("taken.rtsong"), "format": "rtsong" })),
        ("vodka_render", json!({ "path": at("stems"), "format": "stems" })),
        ("vodka_listen", json!({ "picture": at("taken.png") })),
        ("vodka_session", json!({ "action": "save", "path": at("other.vodka") })),
        ("vodka_session", json!({ "action": "save", "path": at("other") })),
    ]);
    let said = talk(&calls);
    for (text, refused) in &said[first..] {
        assert!(*refused && text.contains("overwrite: true") && text.contains("already"), "it must refuse and say how to replace: {text}");
    }
    for name in theirs {
        assert_eq!(std::fs::read(folder.join(name)).expect("still there"), b"the person's own", "{name} was touched");
    }

    // Asked for in so many words, it is replaced. What this session wrote itself it may write again without asking.
    let mut calls = song();
    let first = calls.len();
    calls.extend([
        ("vodka_render", json!({ "path": at("taken.wav"), "overwrite": true })),
        ("vodka_render", json!({ "path": at("taken.wav") })),
        ("vodka_listen", json!({ "picture": at("taken.png"), "overwrite": true })),
        ("vodka_session", json!({ "action": "save", "path": at("other.vodka"), "overwrite": true })),
        ("vodka_session", json!({ "action": "save" })),
        ("vodka_render", json!({ "path": at("new.wav") })),
        ("vodka_render", json!({ "path": at("new.wav") })),
    ]);
    let said = talk(&calls);
    for (i, (text, refused)) in said[first..].iter().enumerate() {
        assert!(!refused, "call {i} should have been carried out: {text}");
    }
    assert_eq!(&std::fs::read(folder.join("taken.wav")).expect("file")[..4], b"RIFF");
    assert_eq!(&std::fs::read(folder.join("taken.png")).expect("file")[1..4], b"PNG");
    assert_eq!(&std::fs::read(folder.join("other.vodka")).expect("file")[..2], b"PK");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_path_that_is_not_a_plain_place_on_a_disk_is_refused() {
    let folder = folder("paths");
    let at = |name: &str| folder.join(name).to_string_lossy().replace('\\', "/");
    let escaped = folder.parent().expect("parent").join(format!("vodkadaw-escaped-{}", std::process::id()));
    let mut strange = vec![format!("{}/../../{}/x.flac", at("a"), escaped.file_name().expect("name").to_string_lossy()), "song.wav".to_string(), at("a/./../b.wav")];
    if cfg!(windows) {
        let no_drive = at("unc.wav").split_once(':').expect("a drive").1.to_string();
        let drive = at("x")[..1].to_string();
        strange.extend([
            format!("//localhost/{drive}${no_drive}"),
            format!("\\\\localhost\\{drive}${}", no_drive.replace('/', "\\")),
            format!("\\\\?\\{}", at("long.wav").replace('/', "\\")),
            format!("\\\\.\\{}", at("device.wav").replace('/', "\\")),
            at("NUL.wav"),
            at("con/x.wav"),
            at("x.wav:stream"),
            at("dot./x.wav"),
            no_drive.clone(),
        ]);
    } else {
        strange.push(format!("/{}", at("double.wav")));
    }
    for path in &strange {
        let mut calls = song();
        let first = calls.len();
        calls.extend([
            ("vodka_render", json!({ "path": path, "overwrite": true })),
            ("vodka_render", json!({ "path": path, "format": "stems", "overwrite": true })),
            ("vodka_listen", json!({ "picture": format!("{path}.png"), "overwrite": true })),
            ("vodka_session", json!({ "action": "save", "path": path, "overwrite": true })),
        ]);
        let said = talk(&calls);
        for (text, refused) in &said[first..] {
            assert!(*refused, "{path} was taken: {text}");
        }
    }
    assert!(!escaped.exists(), "a folder was made outside");
    assert_eq!(std::fs::read_dir(&folder).expect("folder").count(), 0, "something was written: {:?}", std::fs::read_dir(&folder).expect("folder").flatten().map(|e| e.file_name()).collect::<Vec<_>>());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn an_excerpt_names_its_own_sections_only() {
    let mut calls = song();
    let first = calls.len();
    calls.extend([
        ("vodka_listen", json!({ "from_bar": 3, "to_bar": 6 })),
        ("vodka_listen", json!({ "from_bar": 1, "to_bar": 1 })),
        ("vodka_listen", json!({})),
    ]);
    let said = talk(&calls);
    let (middle, short, whole) = (&said[first].0, &said[first + 1].0, &said[first + 2].0);
    // Bars 3 to 6 at 120 BPM: two bars (4 s) of the intro and two of the drop.
    assert!(middle.contains("Loudness by section") && middle.contains("Intro (from bar 3)") && middle.contains("Drop (bar 5)"), "{middle}");
    assert!(middle.contains("loudest 3 s"), "{middle}");
    // One bar is two seconds: no three seconds to be the loudest.
    assert!(short.contains("LUFS integrated") && !short.contains("loudest 3 s") && !short.contains("Loudness by section"), "{short}");
    assert!(whole.contains("Intro (bar 1)") && whole.contains("Drop (bar 5)"), "{whole}");
}

#[test]
fn what_a_musician_reads_and_writes() {
    let mut calls = song();
    let first = calls.len();
    calls.extend([
        ("vodka_look", json!({ "what": "sounds", "filter": "bass" })),
        ("vodka_theory", json!({ "chord": "[Fm9]" })),
        ("vodka_theory", json!({ "chord": "[Fm9]3" })),
        ("vodka_theory", json!({})),
        ("vodka_look", json!({ "what": "pattern", "name": "Line" })),
        ("vodka_mix", json!({ "strip": "Master", "effect": { "kind": "delay", "params": { "time": "1/8." } } })),
        ("vodka_mix", json!({ "strip": "Master", "effect": { "kind": "delay", "params": { "time": "1/8t" } } })),
        ("vodka_mix", json!({ "strip": "Master", "effect": { "kind": "delay", "params": { "time": "1/8 dotted" } } })),
        ("vodka_theory", json!({ "key": "E major", "chord": "V" })),
        ("vodka_song", json!({ "key": "Bb minor" })),
    ]);
    let said = talk(&calls);
    for (i, (text, refused)) in said[first..].iter().enumerate() {
        assert!(!refused, "call {i}: {text}");
    }
    let said: Vec<&str> = said[first..].iter().map(|s| s.0.as_str()).collect();
    let listed: Vec<&str> = said[0].lines().filter(|l| l.starts_with("  ")).collect();
    let basses = listed.iter().take_while(|l| l.trim_start().starts_with("bass.")).count();
    assert!(basses >= 3 && listed.len() > basses, "the family that was asked for comes first: {}", said[0]);
    assert!(listed[basses..].iter().all(|l| !l.trim_start().starts_with("bass.")), "{}", said[0]);
    assert!(said[1].contains("F4 Ab4 C5 Eb5 G5") && said[1].contains("[Fm9]4"), "{}", said[1]);
    assert!(said[2].contains("F3 Ab3 C4 Eb4 G4"), "{}", said[2]);
    assert!(said[3].starts_with("F minor: F G Ab Bb C Db Eb") && said[3].contains("Abmaj7") && !said[3].contains('#'), "{}", said[3]);
    assert!(said[4].contains("Ab3") && said[4].contains("Eb4") && !said[4].contains('#'), "{}", said[4]);
    assert!(said[5].contains("1/8 dotted") && said[6].contains("1/8 triplet") && said[7].contains("1/8 dotted"), "{} / {} / {}", said[5], said[6], said[7]);
    assert!(said[8].contains("B4 D#5 F#5"), "sharp keys keep their sharps: {}", said[8]);
    assert!(said[9].contains("Bb minor"), "{}", said[9]);
}
