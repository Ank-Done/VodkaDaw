//! A project that is bigger than what most people make: to measure the load honestly. Every instrument and every
//! effect of the catalog is in it, so a unit that is expensive cannot hide.
use vodkadaw_engine::catalog;
use serde_json::{Value, json};

pub const CHANNELS: u32 = 24;
pub const STRIPS: u32 = 12;
pub const BARS: u32 = 8;
const BAR: u32 = 3840;

/// 24 channels playing sixteenth notes and chords, 12 strips with 20 effects between them, 8 bars at 128.
/// `sample` is a sound that is already in the store, for the sampler and for an audio clip.
pub fn project(sample: Option<&Value>) -> Value {
    let all = catalog();
    let instruments: Vec<&str> = all.units.iter().filter(|u| u.group == "instrument" && (u.kind != "sampler" || sample.is_some())).map(|u| u.kind).collect();
    let effects: Vec<(&str, f32)> = all.units.iter().filter(|u| u.group == "effect").map(|u| (u.kind, u.mix.unwrap_or(1.0))).collect();
    let sample_id = sample.and_then(|s| s["id"].as_u64());

    let channels: Vec<Value> = (1..=CHANNELS)
        .map(|id| {
            let kind = instruments[(id as usize - 1) % instruments.len().max(1)];
            let mut instrument = json!({ "kind": kind });
            if kind == "sampler" {
                instrument["sample"] = json!(sample_id);
            }
            json!({ "id": id, "name": format!("{kind} {id}"), "color": "#8899aa", "instrument": instrument, "volumeDb": -14.0, "pan": ((id % 5) as f32 - 2.0) / 4.0, "strip": 1 + (id - 1) % (STRIPS - 1), "root": 48 + (id % 3) * 12, "hole": id == 1 })
        })
        .collect();

    // Channel n plays a note on every step it shares a divisor with, three channels play chords: about 40 voices.
    let mut parts = serde_json::Map::new();
    for id in 1..=CHANNELS {
        let mut notes = Vec::new();
        for step in 0..16u32 {
            if id <= 8 || (step + id) % 2 == 0 {
                let root = 48 + (id % 3) * 12 + [0, 3, 7, 10][(step as usize + id as usize) % 4];
                notes.push(json!({ "t": step * 240, "d": if id % 4 == 0 { 480 } else { 200 }, "n": root, "v": 0.6 + 0.3 * ((step % 4 == 0) as u32 as f32) }));
                if id % 8 == 0 {
                    notes.push(json!({ "t": step * 240, "d": 480, "n": root + 7, "v": 0.6 }));
                }
            }
        }
        parts.insert(id.to_string(), json!(notes));
    }

    // Twenty effects over the strips, each kind of the catalog in its turn; the master gets the last two.
    let mut slots: Vec<Vec<Value>> = vec![Vec::new(); STRIPS as usize];
    for i in 0..20usize {
        if effects.is_empty() {
            break;
        }
        let (kind, mix) = effects[i % effects.len()];
        let strip = if i >= 18 { 0 } else { 1 + i % (STRIPS as usize - 1) };
        slots[strip].push(json!({ "kind": kind, "mix": mix }));
    }
    let mixer: Vec<Value> = (0..STRIPS).map(|id| json!({ "id": id, "name": if id == 0 { "Master".to_string() } else { format!("Bus {id}") }, "color": "#667788", "slots": slots[id as usize], "sends": if id % 4 == 1 { json!([{ "to": 2, "db": -12.0 }]) } else { json!([]) } })).collect();

    let mut clips = vec![json!({ "id": 1, "lane": 0, "at": 0, "len": BAR * BARS, "what": { "kind": "pattern", "pattern": 1 } })];
    if let Some(id) = sample_id {
        clips.push(json!({ "id": 2, "lane": 1, "at": 0, "len": BAR, "what": { "kind": "audio", "sample": id, "gainDb": -12.0, "strip": 3, "fadeIn": 0, "fadeOut": 240 } }));
    }
    json!({
        "format": 1, "name": "Ensayo grande", "by": "", "bpm": 128.0, "beatsPerBar": 4, "swing": 0.1,
        "channels": channels,
        "patterns": [{ "id": 1, "name": "Todo", "color": "#8899aa", "len": BAR, "parts": parts }],
        "playlist": { "lanes": [{ "name": "1" }, { "name": "2" }], "clips": clips },
        "automations": [], "mixer": mixer,
        "markers": [{ "at": 0, "name": "Intro" }, { "at": BAR * 4, "name": "Drop" }],
        "samples": sample.map(|s| vec![s.clone()]).unwrap_or_default(),
        "game": { "previewBar": 0 },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_big_project_is_one_the_engine_takes_whole() {
        let value = project(None);
        let typed = crate::project_of(value).expect("a project");
        assert_eq!((typed.channels.len(), typed.mixer.len()), (CHANNELS as usize, STRIPS as usize));
        let effects: usize = typed.mixer.iter().map(|s| s.slots.len()).sum();
        assert!(effects == 20 || catalog().units.iter().all(|u| u.group != "effect"), "{effects} effects");
        let plan = vodkadaw_engine::compile(&typed, &vodkadaw_engine::Bank::new(), 48_000.0);
        assert!(plan.notes.is_empty(), "left out: {:?}", plan.notes);
        assert_eq!(plan.length, BAR * BARS);
    }
}
