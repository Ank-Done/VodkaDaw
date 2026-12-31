//! The mixer: strips, where they play into, what they send, and the effects on them.
use super::instrument::drop_automations;
use super::{color, next_id, number, params_into, strip, text, unit, within};
use crate::Res;
use serde_json::Value;
use vodkadaw_engine::model::{Project, Send, Slot, Strip, Target};

/// The place of an effect on a strip: by its number (1 is the first) or by its kind.
fn slot_at(strip: &Strip, wanted: &Value, kind: Option<&str>) -> Res<Option<usize>> {
    if let Some(n) = wanted.as_u64() {
        return if n >= 1 && (n as usize) <= strip.slots.len() { Ok(Some(n as usize - 1)) } else { Err(format!("Strip \"{}\" has {} effects; there is no effect number {n}.", strip.name, strip.slots.len())) };
    }
    Ok(kind.and_then(|k| strip.slots.iter().position(|s| s.kind == k)))
}

fn effect(p: &mut Project, at: usize, args: &Value, said: &mut Vec<String>) -> Res<()> {
    let kind = text(args, "kind");
    if let Some(kind) = kind {
        if unit(kind)?.group != "effect" {
            return Err(format!("\"{kind}\" is an instrument, not an effect. Effects: {}.", super::kinds("effect")));
        }
    }
    let found = slot_at(&p.mixer[at], &args["slot"], kind)?;
    let strip_id = p.mixer[at].id;
    if args["remove"].as_bool().unwrap_or(false) {
        let i = found.ok_or_else(|| format!("Strip \"{}\" has no such effect to remove. It has: {}.", p.mixer[at].name, list(&p.mixer[at])))?;
        let gone = p.mixer[at].slots.remove(i);
        // Automations name effects by their place: those of this one go, those behind it move up.
        drop_automations(p, |t| matches!(t, Target::Slot { strip, slot, .. } if *strip == strip_id && *slot == i));
        for a in &mut p.automations {
            if let Target::Slot { strip, slot, .. } = &mut a.target {
                if *strip == strip_id && *slot > i {
                    *slot -= 1;
                }
            }
        }
        said.push(format!("removed the {}", gone.kind));
        return Ok(());
    }
    let add = args["add"].as_bool().unwrap_or(false) || found.is_none();
    let i = if add {
        let kind = kind.ok_or("Say which effect by \"kind\" (eq, filter, comp, duck, reverb, delay, chorus, phaser, drive, gate, width, limiter).")?;
        if p.mixer[at].slots.len() >= 16 {
            return Err(format!("Strip \"{}\" has 16 effects already: remove one first.", p.mixer[at].name));
        }
        let made = unit(kind)?;
        p.mixer[at].slots.push(Slot { kind: made.kind.to_string(), params: Default::default(), on: true, mix: made.mix.unwrap_or(1.0), listens: None });
        p.mixer[at].slots.len() - 1
    } else {
        found.unwrap_or(0)
    };
    let slot_kind = p.mixer[at].slots[i].kind.clone();
    let mut params = std::mem::take(&mut p.mixer[at].slots[i].params);
    let set = params_into(unit(&slot_kind)?, &args["params"], &mut params);
    p.mixer[at].slots[i].params = params;
    let mut what = set?;
    if let Some(mix) = within(args, "mix", 0.0, 1.0)? {
        p.mixer[at].slots[i].mix = mix as f32;
        what.push(format!("mix {mix}"));
    }
    if let Some(on) = args["on"].as_bool() {
        p.mixer[at].slots[i].on = on;
        what.push(if on { "on" } else { "off (bypassed)" }.to_string());
    }
    match &args["listens"] {
        Value::Null => {}
        Value::String(none) if ["none", "off", ""].contains(&none.trim()) => p.mixer[at].slots[i].listens = None,
        other => {
            if !["comp", "duck"].contains(&slot_kind.as_str()) {
                return Err(format!("Only a compressor (comp) or a ducker (duck) can listen to another strip; this is a {slot_kind}."));
            }
            let to = strip(p, other)?;
            p.mixer[at].slots[i].listens = Some(p.mixer[to].id);
            what.push(format!("listens to strip \"{}\"", p.mixer[to].name));
        }
    }
    said.push(format!("{} {slot_kind} (effect {}){}", if add { "added" } else { "changed" }, i + 1, if what.is_empty() { String::new() } else { format!(": {}", what.join(", ")) }));
    Ok(())
}

fn list(strip: &Strip) -> String {
    if strip.slots.is_empty() { "no effects".to_string() } else { strip.slots.iter().enumerate().map(|(i, s)| format!("{} {}", i + 1, s.kind)).collect::<Vec<_>>().join(", ") }
}

pub fn order(p: &mut Project, args: &Value) -> Res<String> {
    let name = text(args, "strip").ok_or("Say which \"strip\" by name (\"Master\" is the last one everything plays through).")?;
    let mut said = Vec::new();
    let at = if args["add"].as_bool().unwrap_or(false) && args["effect"].is_null() {
        if p.mixer.iter().any(|s| s.name.eq_ignore_ascii_case(name)) {
            return Err(format!("There is a strip \"{name}\" already."));
        }
        if p.mixer.len() >= 100 {
            return Err("The mixer has 100 strips already.".to_string());
        }
        let id = next_id(p.mixer.iter().map(|s| s.id));
        p.mixer.push(Strip { id, name: name.to_string(), color: color(p.mixer.len() + 3), volume_db: 0.0, pan: 0.0, width: 1.0, mute: false, solo: false, slots: Vec::new(), sends: Vec::new(), out: 0 });
        said.push("added".to_string());
        p.mixer.len() - 1
    } else {
        strip(p, &Value::from(name))?
    };
    if args["remove"].as_bool().unwrap_or(false) {
        if at == 0 {
            return Err("The master cannot be removed: everything plays through it.".to_string());
        }
        let gone = p.mixer.remove(at);
        // What played into it plays into where it played.
        p.channels.iter_mut().filter(|c| c.strip == gone.id).for_each(|c| c.strip = gone.out);
        for s in &mut p.mixer {
            if s.out == gone.id {
                s.out = gone.out;
            }
            s.sends.retain(|x| x.to != gone.id);
            s.slots.iter_mut().filter(|x| x.listens == Some(gone.id)).for_each(|x| x.listens = None);
        }
        drop_automations(p, |t| matches!(t, Target::Strip { id, .. } | Target::Slot { strip: id, .. } if *id == gone.id));
        return Ok(format!("Removed strip \"{}\". What played into it now plays into the strip it led to.", gone.name));
    }
    if let Some(v) = within(args, "volume_db", -60.0, 12.0)? {
        p.mixer[at].volume_db = v as f32;
        said.push(format!("volume {v} dB"));
    }
    if let Some(v) = within(args, "pan", -1.0, 1.0)? {
        p.mixer[at].pan = v as f32;
        said.push(format!("pan {v}"));
    }
    if let Some(v) = within(args, "width", 0.0, 2.0)? {
        p.mixer[at].width = v as f32;
        said.push(format!("width {v}"));
    }
    if let Some(mute) = args["mute"].as_bool() {
        p.mixer[at].mute = mute;
        said.push(if mute { "muted" } else { "not muted" }.to_string());
    }
    if let Some(new_name) = text(args, "name") {
        if at == 0 {
            return Err("The master keeps its name.".to_string());
        }
        p.mixer[at].name = new_name.to_string();
        said.push(format!("renamed to \"{new_name}\""));
    }
    if !args["out"].is_null() {
        let to = strip(p, &args["out"])?;
        // A strip may not play into itself, directly or by a round of strips: the sound would never arrive.
        let mut walk = p.mixer[to].id;
        for _ in 0..p.mixer.len() {
            if walk == p.mixer[at].id {
                return Err(format!("\"{}\" cannot play into \"{}\": that strip plays back into it.", p.mixer[at].name, p.mixer[to].name));
            }
            walk = p.mixer.iter().find(|s| s.id == walk).map_or(0, |s| s.out);
        }
        if at == 0 {
            return Err("The master is the end: it plays into nothing.".to_string());
        }
        p.mixer[at].out = p.mixer[to].id;
        said.push(format!("plays into \"{}\"", p.mixer[to].name));
    }
    if !args["send"].is_null() {
        let to = strip(p, &args["send"]["to"])?;
        let to_id = p.mixer[to].id;
        if to == at {
            return Err("A strip cannot send to itself.".to_string());
        }
        p.mixer[at].sends.retain(|s| s.to != to_id);
        match number(&args["send"], "db")? {
            Some(db) if (-60.0..=12.0).contains(&db) => {
                p.mixer[at].sends.push(Send { to: to_id, db: db as f32 });
                said.push(format!("sends to \"{}\" at {db} dB", p.mixer[to].name));
            }
            Some(db) => return Err(format!("A send goes from -60 to 12 dB, not {db}. Leave \"db\" out to take the send away.")),
            None => said.push(format!("no longer sends to \"{}\"", p.mixer[to].name)),
        }
    }
    if !args["effect"].is_null() {
        effect(p, at, &args["effect"], &mut said)?;
    }
    if said.is_empty() {
        return Err("Nothing to do on this strip. Give one of: volume_db, pan, width, mute, name, out, send {to, db}, effect {kind, params, mix, on, listens, remove}, add: true, remove: true.".to_string());
    }
    Ok(format!("Strip \"{}\": {}. Effects now: {}.", p.mixer[at].name, said.join("; "), list(&p.mixer[at])))
}
