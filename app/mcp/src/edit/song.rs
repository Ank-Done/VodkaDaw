//! The song as a whole: its name, tempo, bar, swing and key.
use super::{bar, color, text, within};
use crate::Res;
use crate::theory::{key, key_name};
use serde_json::Value;
use vodkadaw_engine::model::{GameInfo, Lane, PPQ, Pattern, Playlist, Project, Strip};

/// A project with nothing in it but what must always be there, as the program's own "New" makes it.
pub fn fresh(args: &Value) -> Res<Project> {
    let mut p = Project {
        format: 1,
        name: String::new(),
        by: String::new(),
        bpm: 120.0,
        beats_per_bar: 4,
        swing: 0.0,
        key: None,
        channels: Vec::new(),
        patterns: vec![Pattern { id: 1, name: "1".to_string(), color: color(6), len: 4 * PPQ, parts: Default::default() }],
        playlist: Playlist { lanes: (0..8).map(|_| Lane { name: String::new(), mute: false }).collect(), clips: Vec::new() },
        automations: Vec::new(),
        mixer: vec![Strip { id: 0, name: "Master".to_string(), color: "#aab2c0".to_string(), volume_db: 0.0, pan: 0.0, width: 1.0, mute: false, solo: false, slots: Vec::new(), sends: Vec::new(), out: 0 }],
        markers: Vec::new(),
        samples: Vec::new(),
        game: GameInfo::default(),
        sung: Vec::new(),
    };
    set(&mut p, args)?;
    Ok(p)
}

pub fn set(p: &mut Project, args: &Value) -> Res<String> {
    let mut said = Vec::new();
    if let Some(name) = text(args, "name") {
        p.name = name.chars().filter(|c| !c.is_control()).take(120).collect();
        said.push(format!("name \"{}\"", p.name));
    }
    if let Some(bpm) = within(args, "bpm", 40.0, 300.0)? {
        p.bpm = (bpm * 1000.0).round() / 1000.0;
        said.push(format!("{} BPM", p.bpm));
    }
    if let Some(beats) = within(args, "beats_per_bar", 2.0, 7.0)? {
        let before = bar(p);
        p.beats_per_bar = beats.round() as u32;
        if bar(p) != before && !p.playlist.clips.is_empty() {
            said.push(format!("{} beats in a bar (clips keep their place in beats, so they no longer sit on bar lines: arrange again)", p.beats_per_bar));
        } else {
            said.push(format!("{} beats in a bar", p.beats_per_bar));
        }
    }
    if let Some(swing) = within(args, "swing", 0.0, 1.0)? {
        p.swing = swing as f32;
        said.push(format!("swing {swing} (0 straight, 0.5 a light shuffle, 1 triplets)"));
    }
    match &args["key"] {
        Value::Null => {}
        Value::String(none) if ["none", "off", ""].contains(&none.trim()) => {
            p.key = None;
            said.push("no key".to_string());
        }
        Value::String(name) => {
            let found = key(name)?;
            p.key = Some(found);
            said.push(format!("key {}", key_name(found)));
        }
        other => return Err(format!("\"key\" is text like \"A minor\", not {other}.")),
    }
    if let Some(bar) = within(args, "preview_bar", 1.0, 4000.0)? {
        p.game.preview_bar = bar.round() as u32 - 1;
        said.push(format!("the games' preview starts at bar {}", bar.round()));
    }
    if said.is_empty() { Err("Nothing to set. Give one of: name, bpm (40 to 300), key (like \"A minor\"), swing (0 to 1), beats_per_bar (2 to 7), preview_bar.".to_string()) } else { Ok(format!("Set: {}.", said.join(", "))) }
}
