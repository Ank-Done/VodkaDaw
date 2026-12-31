//! Channels: adding an instrument (from a preset, a whole drum kit, or a plain unit), changing its sound and its
//! place in the mix, and taking it away.
use super::{channel, color, next_id, params_into, presets, text, unit, within};
use crate::Res;
use crate::theory::note;
use serde_json::Value;
use vodkadaw_engine::Preset;
use vodkadaw_engine::model::{Channel, ClipWhat, Instrument, Project, Strip, Target};

fn preset(id: &str) -> Res<&'static Preset> {
    let word = id.trim().to_lowercase();
    if let Some(found) = presets().iter().find(|p| p.id == word || p.name.en.to_lowercase() == word) {
        return Ok(found);
    }
    let close: Vec<&Preset> = presets().iter().filter(|p| p.id.contains(&word) || p.name.en.to_lowercase().contains(&word)).collect();
    match close.as_slice() {
        [one] => Ok(one),
        [] => Err(format!("There is no preset \"{id}\". See what there is with vodka_look (what: \"sounds\", filter: a word like bass, pad, kick, house, warm).")),
        many => Err(format!("\"{id}\" fits several presets: {}. Write one id whole.", many.iter().take(12).map(|p| p.id.as_str()).collect::<Vec<_>>().join(", "))),
    }
}

/// The strip of that name; made, playing into the master, when there is none.
pub fn strip_or_new(p: &mut Project, name: &str) -> u32 {
    if let Some(found) = p.mixer.iter().find(|s| s.name.eq_ignore_ascii_case(name)) {
        return found.id;
    }
    let id = next_id(p.mixer.iter().map(|s| s.id));
    p.mixer.push(Strip { id, name: name.to_string(), color: color(p.mixer.len() + 3), volume_db: 0.0, pan: 0.0, width: 1.0, mute: false, solo: false, slots: Vec::new(), sends: Vec::new(), out: 0 });
    id
}

fn new_channel(p: &mut Project, name: &str, from: Option<&Preset>, kind: &str) -> usize {
    let id = next_id(p.channels.iter().map(|c| c.id));
    let instrument = Instrument { kind: kind.to_string(), params: from.map(|f| f.params.clone()).unwrap_or_default(), sample: None, preset: from.map(|f| f.id.clone()), pack: from.and_then(|f| f.pack.clone()) };
    p.channels.push(Channel { id, name: name.to_string(), color: color(p.channels.len()), instrument, volume_db: 0.0, pan: 0.0, mute: false, solo: false, strip: 0, root: 60, choke: 0, hole: false });
    p.channels.len() - 1
}

/// Volume, pan, strip and the rest: what a channel has beside its sound.
fn place(p: &mut Project, at: usize, args: &Value, said: &mut Vec<String>) -> Res<()> {
    if let Some(v) = within(args, "volume_db", -60.0, 12.0)? {
        p.channels[at].volume_db = v as f32;
        said.push(format!("volume {v} dB"));
    }
    if let Some(v) = within(args, "pan", -1.0, 1.0)? {
        p.channels[at].pan = v as f32;
        said.push(format!("pan {v}"));
    }
    if let Some(name) = text(args, "strip") {
        let id = strip_or_new(p, name);
        p.channels[at].strip = id;
        said.push(format!("plays into strip \"{}\"", p.mixer.iter().find(|s| s.id == id).map_or(name, |s| &s.name)));
    }
    if let Some(root) = text(args, "root") {
        p.channels[at].root = note(root)?;
        said.push(format!("a step plays {root}"));
    }
    if let Some(v) = within(args, "choke", 0.0, 64.0)? {
        p.channels[at].choke = v as u32;
        said.push(if v == 0.0 { "cuts nothing off".to_string() } else { format!("choke group {v}") });
    }
    if let Some(mute) = args["mute"].as_bool() {
        p.channels[at].mute = mute;
        said.push(if mute { "muted" } else { "not muted" }.to_string());
    }
    if let Some(hole) = args["player_line"].as_bool() {
        if hole {
            p.channels.iter_mut().for_each(|c| c.hole = false);
        }
        p.channels[at].hole = hole;
        said.push(if hole { "is the line the player plays in the games (left out of the .rtsong recording)" } else { "is no longer the player's line" }.to_string());
    }
    let kind = p.channels[at].instrument.kind.clone();
    let mut params = std::mem::take(&mut p.channels[at].instrument.params);
    let set = params_into(unit(&kind)?, &args["params"], &mut params);
    p.channels[at].instrument.params = params;
    said.extend(set?);
    Ok(())
}

pub fn order(p: &mut Project, args: &Value) -> Res<String> {
    match text(args, "action").unwrap_or("add") {
        "add" => add(p, args),
        "change" => change(p, args),
        "remove" => remove(p, args),
        other => Err(format!("\"{other}\" is no action for an instrument. Use \"add\", \"change\" or \"remove\".")),
    }
}

fn add(p: &mut Project, args: &Value) -> Res<String> {
    if p.channels.len() >= 200 {
        return Err("The song has 200 channels already. Remove some before adding more.".to_string());
    }
    if let Some(kit) = text(args, "kit") {
        let tag = format!("kit:{}", kit.to_lowercase());
        let parts: Vec<&Preset> = presets().iter().filter(|x| x.tags.contains(&tag)).collect();
        if parts.is_empty() {
            let mut kits: Vec<&str> = presets().iter().flat_map(|x| x.tags.iter()).filter_map(|t| t.strip_prefix("kit:")).collect();
            kits.sort_unstable();
            kits.dedup();
            return Err(format!("There is no drum kit \"{kit}\". The kits are: {}.", kits.join(", ")));
        }
        let strip_name = text(args, "strip").unwrap_or("Drums").to_string();
        let strip = strip_or_new(p, &strip_name);
        let mut names = Vec::new();
        let mut hats = Vec::new();
        for part in parts {
            let at = new_channel(p, &part.name.en, Some(part), &part.kind);
            p.channels[at].strip = strip;
            // A closed hat ends the open one, as on a real kit.
            if part.id.contains("hat") || matches!(part.group.as_str(), "drums.closed-hats" | "drums.open-hats") {
                p.channels[at].choke = 1;
                hats.push(format!("\"{}\"", part.name.en));
            }
            names.push(format!("\"{}\"", part.name.en));
        }
        let cut = if hats.len() > 1 { format!(" The hats cut each other off (choke group 1): {}.", hats.join(", ")) } else { String::new() };
        return Ok(format!("Added the {kit} kit as {} channels on strip \"{strip_name}\": {}.{cut} Write their steps with vodka_write.", names.len(), names.join(", ")));
    }
    let from = text(args, "preset").map(preset).transpose()?;
    let kind = match (from, text(args, "kind")) {
        (Some(from), _) => from.kind.clone(),
        (None, Some(kind)) => unit(kind).and_then(|u| if u.group == "instrument" { Ok(u.kind.to_string()) } else { Err(format!("\"{kind}\" is an effect. Effects go on a mixer strip: vodka_mix.")) })?,
        (None, None) => return Err("Say which sound: \"preset\" (an id from vodka_look, what: \"sounds\"), \"kit\" (a whole drum kit, like \"house\"), or \"kind\" for a plain instrument (drum, synth, fm, pluck, organ, choir).".to_string()),
    };
    if kind == "sampler" {
        return Err("A sampler needs a sound file, which these tools cannot bring in yet. The person can drop a sound on the window; use the built-in instruments here.".to_string());
    }
    let name = text(args, "name").or(text(args, "channel")).map(str::to_string).unwrap_or_else(|| from.map_or(kind.clone(), |f| f.name.en.clone()));
    if p.channels.iter().any(|c| c.name.eq_ignore_ascii_case(&name)) {
        return Err(format!("There is a channel \"{name}\" already. Give this one another \"name\", or change that one with action \"change\"."));
    }
    let at = new_channel(p, &name, from, &kind);
    let mut said = Vec::new();
    place(p, at, args, &mut said)?;
    Ok(format!("Added channel \"{name}\" ({}){}.", from.map_or(format!("a plain {kind}"), |f| format!("preset {}", f.id)), if said.is_empty() { String::new() } else { format!(": {}", said.join(", ")) }))
}

fn change(p: &mut Project, args: &Value) -> Res<String> {
    let at = channel(p, &args["channel"])?;
    let mut said = Vec::new();
    if let Some(from) = text(args, "preset").map(preset).transpose()? {
        // A new sound: the notes stay, the knobs start from the preset.
        p.channels[at].instrument = Instrument { kind: from.kind.clone(), params: from.params.clone(), sample: None, preset: Some(from.id.clone()), pack: from.pack.clone() };
        said.push(format!("sound is now preset {}", from.id));
        let id = p.channels[at].id;
        drop_automations(p, |t| matches!(t, Target::Channel { id: c, param } if *c == id && param != "volumeDb" && param != "pan"));
    }
    if let Some(name) = text(args, "name") {
        if p.channels.iter().enumerate().any(|(i, c)| i != at && c.name.eq_ignore_ascii_case(name)) {
            return Err(format!("Another channel is called \"{name}\" already."));
        }
        p.channels[at].name = name.to_string();
        said.push(format!("renamed to \"{name}\""));
    }
    place(p, at, args, &mut said)?;
    if said.is_empty() {
        return Err("Nothing to change. Give one of: preset, name, params, volume_db, pan, strip, root, choke, mute, player_line.".to_string());
    }
    Ok(format!("Channel \"{}\": {}.", p.channels[at].name, said.join(", ")))
}

/// Takes automations away, with the clips that play them.
pub fn drop_automations(p: &mut Project, which: impl Fn(&Target) -> bool) {
    let gone: Vec<u32> = p.automations.iter().filter(|a| which(&a.target)).map(|a| a.id).collect();
    p.automations.retain(|a| !gone.contains(&a.id));
    p.playlist.clips.retain(|c| !matches!(&c.what, ClipWhat::Automation { automation } if gone.contains(automation)));
}

fn remove(p: &mut Project, args: &Value) -> Res<String> {
    let at = channel(p, &args["channel"])?;
    let gone = p.channels.remove(at);
    let notes: usize = p.patterns.iter_mut().filter_map(|x| x.parts.remove(&gone.id)).map(|part| part.len()).sum();
    drop_automations(p, |t| matches!(t, Target::Channel { id, .. } if *id == gone.id));
    Ok(format!("Removed channel \"{}\" with its {notes} notes. vodka_session undo brings it back.", gone.name))
}
