//! Finding sounds through Claude's tools: without accents or hyphens, in short answers, with the credit of a
//! recorded instrument said once, and a kit whose hats cut each other off.
use serde_json::{json, Value};
use std::sync::Arc;
use vodkadaw_engine::pack::{self, Pack, PackInfo};
use vodkadaw_engine::Sound;
use vodkadaw_mcp::rpc::serve;

fn talk(calls: &[(&str, Value)]) -> Vec<String> {
    let mut input = String::from("{\"jsonrpc\":\"2.0\",\"id\":0,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-06-18\"}}\n{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n");
    for (i, (name, args)) in calls.iter().enumerate() {
        input.push_str(&(json!({ "jsonrpc": "2.0", "id": i + 1, "method": "tools/call", "params": { "name": name, "arguments": args } }).to_string() + "\n"));
    }
    let mut output = Vec::new();
    serve(input.as_bytes(), &mut output).expect("served");
    let lines: Vec<Value> = String::from_utf8(output).expect("text").lines().map(|l| serde_json::from_str(l).expect("JSON")).collect();
    lines[1..].iter().map(|l| l["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string()).collect()
}

#[test]
fn sounds_are_found_as_people_type_them_and_answers_stay_short() {
    // A recorded instrument with two ready-made sounds, there before the tools first read the catalog.
    let json = r#"{"format":1,"id":"mcp-sax","name":{"es":"Saxofón de prueba","en":"Test sax"},"group":"winds.sax","by":"Somebody","licence":"CC-BY-4.0","source":"https://example.org/sax","zones":[{"file":"a.flac","root":60}]}"#;
    let info = PackInfo::read(json).expect("reads");
    pack::install(Pack::build(info, &mut |_| Ok(Arc::new(Sound::new(48_000, 1, vec![0.1; 4800])))).expect("builds"));
    pack::offer_presets(serde_json::from_str(r#"[{"id":"pack.mcp-sax.soft","kind":"multi","name":{"es":"Saxofón suave","en":"Soft sax"},"tags":[],"group":"winds.sax","pack":"mcp-sax","params":{}}]"#).expect("reads"));

    let look = |filter: &str| ("vodka_look", json!({ "what": "sounds", "filter": filter }));
    let said = talk(&[look("bateria"), look("batería"), look("organo"), look("calido"), look("guiro"), look("acido"), look("hihat"), look("hi-hat"), look("drum"), look("saxofon"), ("vodka_session", json!({ "action": "new", "name": "Kit" })), ("vodka_instrument", json!({ "kit": "acustico" }))]);
    // The rows of presets; a word that is also an instrument ("drum") is followed by that instrument's knobs.
    let rows = |text: &str| text.split("\ninstrument ").next().unwrap_or_default().lines().filter(|l| l.starts_with("  ")).count();
    let count = |text: &str| text.split(' ').next().and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
    assert!(count(&said[0]) > 100 && count(&said[0]) == count(&said[1]), "without the accent the same sounds are found: {}", &said[0][..80]);
    for (i, word) in ["organo", "calido", "guiro", "acido"].iter().enumerate() {
        assert!(count(&said[2 + i]) >= 1, "\"{word}\" finds nothing: {}", said[2 + i]);
    }
    assert!(count(&said[6]) >= 20 && count(&said[6]) == count(&said[7]), "hihat: {}", &said[6][..120]);
    // A word that fits hundreds: the first rows, and how to ask for less.
    assert!(count(&said[8]) > 200 && rows(&said[8]) == 60, "{} rows of {}", rows(&said[8]), count(&said[8]));
    assert!(said[8].contains("more. Narrow it") && said[8].contains("drums.kicks"));
    assert!(said.iter().all(|s| s.len() < 9000), "an answer of {} characters", said.iter().map(String::len).max().unwrap_or(0));
    // Both sounds of the recorded saxophone, and who recorded it said once.
    assert!(said[9].contains("pack.mcp-sax:") && said[9].contains("pack.mcp-sax.soft:"), "{}", said[9]);
    assert_eq!(said[9].matches("CC-BY-4.0").count(), 1, "{}", said[9]);
    assert!(said[9].contains("Somebody") && said[9].contains("https://example.org/sax"));
    // The pedal hat of the acoustic kit is a hat like the others: it ends the open one.
    let cut = said[11].split("cut each other off").nth(1).unwrap_or_default().to_lowercase();
    assert!(cut.contains("pedal") && cut.matches('"').count() >= 6, "{}", said[11]);
    pack::remove("mcp-sax");
}
