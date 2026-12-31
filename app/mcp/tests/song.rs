//! The tools as Claude uses them: messages in, messages out, on a project file. A small song is made from nothing,
//! looked at, measured, written out and opened again.
use serde_json::{Value, json};
use vodkadaw_mcp::rpc::serve;

/// Sends the calls to a fresh server and gives back the text of each answer and whether it was a failure.
fn talk(calls: &[(&str, Value)]) -> Vec<(String, bool)> {
    let mut input = String::from("{\"jsonrpc\":\"2.0\",\"id\":0,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-06-18\"}}\n{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n");
    for (i, (name, args)) in calls.iter().enumerate() {
        input.push_str(&(json!({ "jsonrpc": "2.0", "id": i + 1, "method": "tools/call", "params": { "name": name, "arguments": args } }).to_string() + "\n"));
    }
    let mut output = Vec::new();
    serve(input.as_bytes(), &mut output).expect("served");
    let lines: Vec<Value> = String::from_utf8(output).expect("text").lines().map(|l| serde_json::from_str(l).expect("JSON")).collect();
    assert_eq!(lines.len(), calls.len() + 1, "one answer for each request, none for the notification");
    assert_eq!(lines[0]["result"]["serverInfo"]["name"], "vodkadaw");
    lines[1..].iter().map(|l| (l["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string(), l["result"]["isError"] == true)).collect()
}

#[test]
fn the_tools_are_listed_with_what_they_need() {
    let mut out = Vec::new();
    serve("{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/list\"}\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"nonsense\"}\n".as_bytes(), &mut out).expect("served");
    let text = String::from_utf8(out).expect("text");
    let mut lines = text.lines().map(|l| serde_json::from_str::<Value>(l).expect("JSON"));
    let tools = lines.next().expect("answer")["result"]["tools"].as_array().expect("tools").clone();
    assert_eq!(tools.len(), 11, "few tools, at the level of a musician");
    for tool in &tools {
        assert!(tool["name"].as_str().is_some_and(|n| n.starts_with("vodka_")));
        assert!(tool["description"].as_str().is_some_and(|d| d.len() > 80), "{}", tool["name"]);
        assert_eq!(tool["inputSchema"]["type"], "object");
    }
    assert_eq!(lines.next().expect("answer")["error"]["code"], -32601);
}

#[test]
fn a_song_from_nothing_to_a_file_and_back() {
    let folder = std::env::temp_dir().join(format!("vodkadaw-mcp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let at = |name: &str| folder.join(name).to_string_lossy().replace('\\', "/");
    let said = talk(&[
        ("vodka_look", json!({ "what": "song" })),
        ("vodka_session", json!({ "action": "new", "name": "Test Song", "bpm": 128, "key": "A minor" })),
        ("vodka_instrument", json!({ "kit": "house" })),
        ("vodka_instrument", json!({ "preset": "bass.sub", "name": "Bass", "strip": "Bass", "volume_db": -6 })),
        ("vodka_instrument", json!({ "preset": "pad.calido", "name": "Pad", "strip": "Pads", "volume_db": -10 })),
        ("vodka_write", json!({ "pattern": "Drums", "parts": [
            { "channel": "House kick", "steps": "x---x---x---x---" },
            { "channel": "House clap", "steps": "----x-------x---" },
            { "channel": "House hat", "steps": "--x---x---x---x-", "humanize": 0.5 },
        ] })),
        ("vodka_write", json!({ "pattern": "Bass", "channel": "Bass", "notes": "r:1/8 A3:1/8 r A3 r A3 r G3" })),
        ("vodka_write", json!({ "pattern": "Chords", "channel": "Pad", "notes": "[i]:1 | [VI]:1 | [III]:1 | [VII]:1" })),
        ("vodka_arrange", json!({ "sections": [
            { "name": "Intro", "bars": 4, "patterns": ["Chords"] },
            { "name": "Drop", "bars": 8, "patterns": ["Drums", "Bass", "Chords"] },
        ] })),
        ("vodka_mix", json!({ "strip": "Bass", "effect": { "kind": "duck", "listens": "Drums", "params": { "depth": 0.6 } } })),
        ("vodka_mix", json!({ "strip": "Master", "effect": { "kind": "limiter", "params": { "ceiling": -1, "gain": 4 } } })),
        ("vodka_automate", json!({ "target": "channel:Pad:cutoff", "points": [{ "bar": 1, "value": 300 }, { "bar": 5, "value": 6000 }] })),
        ("vodka_look", json!({ "what": "song" })),
        ("vodka_look", json!({ "what": "pattern", "name": "Drums" })),
        ("vodka_look", json!({ "what": "mixer" })),
        ("vodka_listen", json!({ "picture": at("song.png") })),
        ("vodka_render", json!({ "path": at("song.wav") })),
        ("vodka_session", json!({ "action": "save", "path": at("song") })),
        ("vodka_session", json!({ "action": "undo" })),
        ("vodka_session", json!({ "action": "open", "path": at("song.vodka") })),
        ("vodka_look", json!({ "what": "mixer" })),
        // What cannot be done says what to do instead, and changes nothing.
        ("vodka_write", json!({ "pattern": "Bass", "channel": "Bas s", "notes": "A3" })),
        ("vodka_write", json!({ "pattern": "Bass", "channel": "Bass", "notes": "H3:1/4" })),
        ("vodka_instrument", json!({ "preset": "bass.nothing" })),
        ("vodka_mix", json!({ "strip": "Bass", "effect": { "kind": "comp", "params": { "ratio": 99 } } })),
        ("vodka_render", json!({ "path": at("song.rtsong"), "format": "rtsong" })),
        ("vodka_theory", json!({ "chord": "iv7" })),
    ]);
    for (i, (text, failed)) in said.iter().enumerate() {
        println!("--- {i} {}\n{text}", if *failed { "(refused)" } else { "" });
    }
    assert!(said[0].1 && said[0].0.contains("vodka_session"), "no song yet: said so");
    for i in 1..21 {
        assert!(!said[i].1, "call {i} failed: {}", said[i].0);
    }
    assert!(said[1].0.contains("128 BPM") && said[1].0.contains("A minor"));
    assert!(said[2].0.contains("6 channels"));
    assert!(said[12].0.contains("12 bars") && said[12].0.contains("Intro at bar 1, Drop at bar 5"), "{}", said[12].0);
    assert!(said[13].0.contains("x---x---x---x---"), "the drums come back as they were written");
    assert!(said[14].0.contains("duck") && said[14].0.contains("listens to Drums") && said[14].0.contains("limiter"));
    assert!(said[15].0.contains("LUFS") && said[15].0.contains("Kick and bass") && said[15].0.contains("Loudness by section"));
    assert!(said[18].0.contains("Taken back"));
    assert!(said[20].0.contains("moves: channel Pad cutoff"), "the saved file holds what was made before the undo");
    for i in 21..26 {
        assert!(said[i].1, "call {i} should have been refused: {}", said[i].0);
    }
    assert!(said[21].0.contains("\"Bass\""), "the names that exist are listed");
    assert!(said[22].0.contains("not a note"));
    assert!(said[23].0.contains("vodka_look"));
    assert!(said[24].0.contains("1 to 20"));
    assert!(said[25].0.contains("player_line"));
    assert!(said[26].0.contains("D4 F4 A4 C5"), "{}", said[26].0);

    let wav = std::fs::read(folder.join("song.wav")).expect("the sound file");
    assert_eq!(&wav[..4], b"RIFF");
    assert!(wav.len() > 48_000 * 2 * 3 * 20, "over twenty seconds of 24 bit stereo");
    assert_eq!(&std::fs::read(folder.join("song.png")).expect("the picture")[1..4], b"PNG");
    assert!(folder.join("song.vodka").is_file(), "the ending is added");
    let _ = std::fs::remove_dir_all(&folder);
}
