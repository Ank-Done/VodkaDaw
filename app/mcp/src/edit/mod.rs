//! The orders that change a song. Each is a function on a `Project`: it changes it and says what it did, or says
//! why it cannot and what to do instead. What they share stands here: finding things by name, reading arguments.
pub mod arrange;
pub mod automate;
pub mod instrument;
pub mod mix;
pub mod song;
pub mod write;

use crate::Res;
use serde_json::Value;
use std::collections::HashSet;
use std::sync::OnceLock;
use vodkadaw_engine::model::{PPQ, Project, Ticks};
use vodkadaw_engine::units::catalog;
use vodkadaw_engine::{Param, Preset, Unit};

/// The colours the screens give new things, in their order (`PALETTE` in app/ui/src/model.ts).
const PALETTE: [&str; 12] = ["#e5736b", "#e59a52", "#d9c24e", "#9fca5a", "#5cc48d", "#4fc3c0", "#58a9e6", "#7b8ff0", "#a882ec", "#d47fd8", "#e77aa8", "#aab2c0"];
pub fn color(i: usize) -> String {
    PALETTE[i % PALETTE.len()].to_string()
}

pub fn bar(p: &Project) -> Ticks {
    p.beats_per_bar * PPQ
}

pub fn presets() -> &'static [Preset] {
    static ALL: OnceLock<Vec<Preset>> = OnceLock::new();
    ALL.get_or_init(|| vodkadaw_engine::catalog().presets)
}

pub fn text<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args[key].as_str().map(str::trim).filter(|t| !t.is_empty())
}

/// A number, also when it came as text ("120").
pub fn number(args: &Value, key: &str) -> Res<Option<f64>> {
    match &args[key] {
        Value::Null => Ok(None),
        Value::Number(n) => Ok(n.as_f64()),
        Value::String(s) => s.trim().parse().map(Some).map_err(|_| format!("\"{key}\" must be a number, not \"{s}\".")),
        other => Err(format!("\"{key}\" must be a number, not {other}.")),
    }
}

pub fn within(args: &Value, key: &str, lo: f64, hi: f64) -> Res<Option<f64>> {
    match number(args, key)? {
        Some(v) if v < lo || v > hi || !v.is_finite() => Err(format!("\"{key}\" is {v}; it goes from {lo} to {hi}.")),
        other => Ok(other),
    }
}

/// A bar as a musician counts it (the first is 1, 2.5 is the middle of the second), in ticks.
pub fn bar_at(p: &Project, args: &Value, key: &str) -> Res<Option<Ticks>> {
    Ok(within(args, key, 1.0, 4000.0)?.map(|b| ((b - 1.0) * bar(p) as f64).round() as Ticks))
}

/// Finds one of a list by what Claude called it: its id, its name, or the only name that contains the word.
fn find<T>(list: &[T], wanted: &Value, kind: &str, id: impl Fn(&T) -> u32, name: impl Fn(&T) -> &str, how_to_add: &str) -> Res<usize> {
    let names = || {
        let all: Vec<String> = list.iter().map(|x| format!("\"{}\"", name(x))).collect();
        if all.is_empty() { format!("There is no {kind} yet. {how_to_add}") } else { format!("The {kind}s are: {}. {how_to_add}", all.join(", ")) }
    };
    let word = match wanted {
        Value::Number(n) => return list.iter().position(|x| Some(id(x) as u64) == n.as_u64()).ok_or_else(|| format!("No {kind} has the id {n}. {}", names())),
        Value::String(s) if !s.trim().is_empty() => s.trim().to_lowercase(),
        _ => return Err(format!("Say which {kind}, by its name. {}", names())),
    };
    if let Some(i) = list.iter().position(|x| name(x).to_lowercase() == word) {
        return Ok(i);
    }
    let close: Vec<usize> = list.iter().enumerate().filter(|(_, x)| name(x).to_lowercase().contains(&word)).map(|(i, _)| i).collect();
    match close.as_slice() {
        [one] => Ok(*one),
        [] => Err(format!("No {kind} is called \"{word}\". {}", names())),
        _ => Err(format!("\"{word}\" fits more than one {kind}. Write the whole name. {}", names())),
    }
}

pub fn channel(p: &Project, wanted: &Value) -> Res<usize> {
    find(&p.channels, wanted, "channel", |c| c.id, |c| &c.name, "Add one with vodka_instrument.")
}
pub fn pattern(p: &Project, wanted: &Value) -> Res<usize> {
    find(&p.patterns, wanted, "pattern", |x| x.id, |x| &x.name, "Write one with vodka_write.")
}
pub fn strip(p: &Project, wanted: &Value) -> Res<usize> {
    find(&p.mixer, wanted, "mixer strip", |x| x.id, |x| &x.name, "Add one with vodka_mix (add: true).")
}

pub fn next_id(ids: impl Iterator<Item = u32>) -> u32 {
    ids.max().unwrap_or(0) + 1
}

pub fn unit(kind: &str) -> Res<&'static Unit> {
    catalog::unit(kind).ok_or_else(|| format!("VodkaDaw has no \"{kind}\". Instruments: {}. Effects: {}.", kinds("instrument"), kinds("effect")))
}
pub fn kinds(group: &str) -> String {
    catalog::units().iter().filter(|u| u.group == group).map(|u| u.kind).collect::<Vec<_>>().join(", ")
}

/// How a parameter is written for a person: with its unit, or as the word of its choice.
pub fn shown(param: &Param, value: f32) -> String {
    match param.choices.get(value.round() as usize) {
        Some(choice) if !param.choices.is_empty() => format!("\"{}\"", choice.en),
        _ => format!("{}{}", (value * 1000.0).round() / 1000.0, if param.unit.is_empty() { String::new() } else { format!(" {}", param.unit) }),
    }
}

/// A choice like "1/8 dotted" or "1/16 triplet" as lengths are written in notes: "1/8." and "1/16t". Both are taken.
fn as_note_length(choice: &str) -> String {
    match choice.split_once(' ') {
        Some((length, "dotted")) => format!("{length}."),
        Some((length, "triplet")) => format!("{length}t"),
        _ => choice.to_string(),
    }
}

/// One value for one parameter of an instrument or an effect: a number in its range, or the word of a choice.
pub fn value_of(unit: &Unit, id: &str, value: &Value) -> Res<(&'static str, f32)> {
    let param = unit.params.iter().find(|p| p.id.eq_ignore_ascii_case(id)).ok_or_else(|| format!("\"{}\" has no parameter \"{id}\". It has: {}.", unit.kind, unit.params.iter().map(|p| p.id).collect::<Vec<_>>().join(", ")))?;
    Ok((param.id, value_for(param, value)?))
}

/// A value for this parameter, in its own unit.
pub fn value_for(param: &Param, value: &Value) -> Res<f32> {
    let range = || {
        if param.choices.is_empty() { format!("{} to {}{}", param.min, param.max, if param.unit.is_empty() { String::new() } else { format!(" {}", param.unit) }) } else { format!("one of {}", param.choices.iter().map(|c| format!("\"{}\"", c.en)).collect::<Vec<_>>().join(", ")) }
    };
    let v = match value {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN) as f32,
        Value::String(s) => match param.choices.iter().position(|c| c.en.eq_ignore_ascii_case(s.trim()) || c.es.eq_ignore_ascii_case(s.trim()) || as_note_length(&c.en).eq_ignore_ascii_case(s.trim())) {
            Some(i) => i as f32,
            None => s.trim().parse().map_err(|_| format!("\"{s}\" is no value for {} ({}): it takes {}.", param.id, param.name.en, range()))?,
        },
        Value::Bool(b) => f32::from(*b),
        other => return Err(format!("{other} is no value for {}: it takes {}.", param.id, range())),
    };
    if !v.is_finite() || v < param.min || v > param.max {
        return Err(format!("{} ({}) cannot be {v}: it takes {}.", param.id, param.name.en, range()));
    }
    Ok(param.clean(v))
}

/// Reads `{"cutoff": 800, "filterType": "Low pass 24"}` into the map of a unit's parameters.
pub fn params_into(unit: &Unit, given: &Value, into: &mut vodkadaw_engine::model::Params) -> Res<Vec<String>> {
    let Some(given) = given.as_object() else {
        return if given.is_null() { Ok(Vec::new()) } else { Err("\"params\" must be an object of parameter ids and values, like {\"cutoff\": 800}.".to_string()) };
    };
    let mut said = Vec::new();
    for (id, value) in given {
        let (id, v) = value_of(unit, id, value)?;
        into.insert(id.to_string(), v);
        if let Some(param) = unit.params.iter().find(|p| p.id == id) {
            said.push(format!("{id} {}", shown(param, v)));
        }
    }
    Ok(said)
}

/// What must hold for every project, whatever an order did. A failure here is a fault of this server, said so.
pub fn check(p: &Project) -> Res<()> {
    let fault = |what: &str| Err(format!("The order would have left the song in a state the program cannot hold ({what}), so nothing was changed. This is a fault of the VodkaDaw tools: try the order in smaller parts."));
    let unique = |ids: Vec<u32>| ids.iter().collect::<HashSet<_>>().len() == ids.len();
    if p.mixer.first().is_none_or(|m| m.id != 0) {
        return fault("the master strip is gone");
    }
    if !unique(p.channels.iter().map(|c| c.id).collect()) || !unique(p.patterns.iter().map(|x| x.id).collect()) || !unique(p.mixer.iter().map(|x| x.id).collect()) || !unique(p.playlist.clips.iter().map(|x| x.id).collect()) || !unique(p.automations.iter().map(|x| x.id).collect()) {
        return fault("two things share an id");
    }
    if p.channels.iter().any(|c| c.id == 0 || !p.mixer.iter().any(|s| s.id == c.strip)) {
        return fault("a channel plays into a strip that is not there");
    }
    if p.playlist.clips.iter().any(|c| c.lane as usize >= p.playlist.lanes.len() || c.len == 0) {
        return fault("a clip lies on no lane");
    }
    if !(40.0..=300.0).contains(&p.bpm) || !(2..=7).contains(&p.beats_per_bar) {
        return fault("tempo or bar are out of range");
    }
    Ok(())
}
