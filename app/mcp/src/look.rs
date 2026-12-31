//! The song as text, short enough to read in one go: a summary, a pattern as a grid, the mixer, the playlist,
//! and the list of sounds the program has.
use crate::Res;
use crate::edit::{bar, channel, kinds, pattern, presets, shown, text, unit};
use crate::notation;
use crate::theory::key_name;
use serde_json::Value;
use vodkadaw_engine::model::{ClipWhat, Project, Target, Ticks};
use vodkadaw_engine::units::catalog;

/// The end of the last clip, in ticks.
pub fn song_end(p: &Project) -> Ticks {
    p.playlist.clips.iter().filter(|c| !c.mute).map(|c| c.at + c.len).max().unwrap_or(0)
}

pub fn headline(p: &Project) -> String {
    let end = song_end(p);
    let seconds = end as f64 / 960.0 * 60.0 / p.bpm;
    format!(
        "\"{}\": {} BPM, {}/4, {}{}, {} channels, {} patterns, {} bars in the playlist ({}:{:02}).",
        if p.name.is_empty() { "Untitled" } else { &p.name },
        p.bpm,
        p.beats_per_bar,
        p.key.map_or("no key set".to_string(), key_name),
        if p.swing > 0.0 { format!(", swing {}", p.swing) } else { String::new() },
        p.channels.len(),
        p.patterns.len(),
        end.div_ceil(bar(p).max(1)),
        seconds as u32 / 60,
        seconds as u32 % 60
    )
}

fn strip_name(p: &Project, id: u32) -> &str {
    p.mixer.iter().find(|s| s.id == id).map_or("?", |s| &s.name)
}

pub fn song(p: &Project) -> String {
    let mut out = headline(p) + "\n\nChannels (name: sound, strip, volume):\n";
    for c in &p.channels {
        let notes: usize = p.patterns.iter().filter_map(|x| x.parts.get(&c.id)).map(Vec::len).sum();
        out.push_str(&format!(
            "  {}: {}, strip {}, {} dB{}{}{}{}, {notes} notes\n",
            c.name,
            c.instrument.preset.as_deref().unwrap_or(&c.instrument.kind),
            strip_name(p, c.strip),
            c.volume_db,
            if c.pan != 0.0 { format!(", pan {}", c.pan) } else { String::new() },
            if c.mute { ", MUTED" } else { "" },
            if c.hole { ", the player's line" } else { "" },
            if c.root != 60 { format!(", steps play {}", crate::theory::note_in(c.root, p.key)) } else { String::new() },
        ));
    }
    if p.channels.is_empty() {
        out.push_str("  (none: add instruments with vodka_instrument)\n");
    }
    out.push_str("\nPatterns (name: bars, who plays in it):\n");
    for x in &p.patterns {
        let who: Vec<String> = x.parts.iter().filter(|(_, notes)| !notes.is_empty()).map(|(id, notes)| format!("{} {}", p.channels.iter().find(|c| c.id == *id).map_or("?", |c| &c.name), notes.len())).collect();
        out.push_str(&format!("  {}: {} bars, {}\n", x.name, x.len as f64 / bar(p) as f64, if who.is_empty() { "empty".to_string() } else { who.join(", ") }));
    }
    out.push('\n');
    out.push_str(&playlist(p));
    out
}

/// One line for each lane, one sign for each bar: the first letters tell the patterns apart in the key below.
pub fn playlist(p: &Project) -> String {
    let (whole, end) = (bar(p), song_end(p));
    if end == 0 {
        return "Playlist: empty. Nothing sounds until patterns lie in it: vodka_arrange.\n".to_string();
    }
    let bars = end.div_ceil(whole) as usize;
    let mut out = format!("Playlist, {bars} bars (one sign a bar, | every 4 bars, . nothing, ~ automation):\n");
    for (i, lane) in p.playlist.lanes.iter().enumerate() {
        let clips: Vec<_> = p.playlist.clips.iter().filter(|c| c.lane as usize == i && !c.mute).collect();
        if clips.is_empty() {
            continue;
        }
        let mut row = String::new();
        for b in 0..bars {
            if b > 0 && b % 4 == 0 {
                row.push('|');
            }
            let (from, to) = (b as Ticks * whole, (b as Ticks + 1) * whole);
            row.push(match clips.iter().find(|c| c.at < to && from < c.at + c.len).map(|c| &c.what) {
                None => '.',
                Some(ClipWhat::Automation { .. }) => '~',
                Some(ClipWhat::Audio { .. }) => '=',
                Some(ClipWhat::Pattern { .. }) => '#',
            });
        }
        let name = if lane.name.is_empty() { clips.iter().find_map(|c| if let ClipWhat::Pattern { pattern } = c.what { p.patterns.iter().find(|x| x.id == pattern).map(|x| x.name.clone()) } else { None }).unwrap_or_default() } else { lane.name.clone() };
        out.push_str(&format!("  {name:<22.22} {row}\n"));
    }
    if !p.markers.is_empty() {
        let marks: Vec<String> = p.markers.iter().map(|m| format!("{} at bar {}", m.name, m.at / whole + 1)).collect();
        out.push_str(&format!("Sections: {}.\n", marks.join(", ")));
    }
    out
}

pub fn pattern_grid(p: &Project, wanted: &Value) -> Res<String> {
    let x = &p.patterns[pattern(p, wanted)?];
    let whole = bar(p);
    let mut out = format!("Pattern \"{}\", {} bars. Each line can be written back with vodka_write (steps: one sign a sixteenth; C5 is middle C).\n", x.name, x.len as f64 / whole as f64);
    for c in &p.channels {
        if let Some(notes) = x.parts.get(&c.id).filter(|n| !n.is_empty()) {
            out.push_str(&format!("  {:<18.18} {}\n", c.name, notation::show(notes, x.len, whole, p.key)));
        }
    }
    if x.parts.values().all(Vec::is_empty) {
        out.push_str("  (empty)\n");
    }
    Ok(out)
}

pub fn mixer(p: &Project) -> String {
    let mut out = "Mixer (each strip: volume, where it plays into, its effects in order):\n".to_string();
    for s in &p.mixer {
        let from: Vec<&str> = p.channels.iter().filter(|c| c.strip == s.id).map(|c| c.name.as_str()).collect();
        out.push_str(&format!(
            "  {}: {} dB{}{}{}{}\n",
            s.name,
            s.volume_db,
            if s.pan != 0.0 { format!(", pan {}", s.pan) } else { String::new() },
            if s.width != 1.0 { format!(", width {}", s.width) } else { String::new() },
            if s.mute { ", MUTED" } else { "" },
            if s.id == 0 { String::new() } else { format!(", into {}", strip_name(p, s.out)) },
        ));
        if !from.is_empty() {
            out.push_str(&format!("      channels: {}\n", from.join(", ")));
        }
        for send in &s.sends {
            out.push_str(&format!("      sends to {} at {} dB\n", strip_name(p, send.to), send.db));
        }
        for (i, slot) in s.slots.iter().enumerate() {
            let set: Vec<String> = catalog::unit(&slot.kind).map(|u| u.params.iter().filter_map(|param| slot.params.get(param.id).filter(|v| **v != param.default).map(|v| format!("{} {}", param.id, shown(param, *v)))).collect()).unwrap_or_default();
            out.push_str(&format!(
                "      {}. {}{}{}{}: {}\n",
                i + 1,
                slot.kind,
                if slot.on { "" } else { " (off)" },
                if slot.mix != 1.0 { format!(", mix {}", slot.mix) } else { String::new() },
                slot.listens.map_or(String::new(), |id| format!(", listens to {}", strip_name(p, id))),
                if set.is_empty() { "as it comes".to_string() } else { set.join(", ") }
            ));
        }
    }
    for a in &p.automations {
        let what = match &a.target {
            Target::Channel { id, param } => format!("channel {} {param}", p.channels.iter().find(|c| c.id == *id).map_or("?", |c| &c.name)),
            Target::Strip { id, param } => format!("strip {} {param}", strip_name(p, *id)),
            Target::Slot { strip, slot, param } => format!("strip {} effect {} {param}", strip_name(p, *strip), slot + 1),
        };
        out.push_str(&format!("  moves: {what}, {} points\n", a.points.len()));
    }
    out
}

/// One channel's sound: every knob that is not where the instrument puts it by itself, and what else it has.
pub fn channel_sound(p: &Project, wanted: &Value) -> Res<String> {
    let c = &p.channels[channel(p, wanted)?];
    let u = unit(&c.instrument.kind)?;
    let mut out = format!("Channel \"{}\": {} ({}){}. Parameters (id: value now, range):\n", c.name, u.kind, u.what.en, c.instrument.preset.as_ref().map_or(String::new(), |id| format!(", from preset {id}")));
    for param in &u.params {
        let now = c.instrument.params.get(param.id).copied().unwrap_or(param.default);
        let range = if param.choices.is_empty() { format!("{} to {}", param.min, param.max) } else { param.choices.iter().map(|x| x.en.as_str()).collect::<Vec<_>>().join(" / ") };
        out.push_str(&format!("  {}: {} ({}; {range})\n", param.id, shown(param, now), param.name.en));
    }
    Ok(out)
}

/// What the program has to make sound with. Without a filter: the instruments, the effects and how many presets
/// of each family; with one: the presets and units that fit every word of it.
/// The most presets one answer lists.
const MAX_ROWS: usize = 60;

pub fn sounds(args: &Value) -> String {
    // Accents and hyphens are not asked of whoever types: "bateria" finds "Batería", "hihat" finds "hi-hat".
    let words: Vec<String> = text(args, "filter").map(|f| f.split_whitespace().map(vodkadaw_engine::fold).filter(|w| !w.is_empty()).collect()).unwrap_or_default();
    let mut out = String::new();
    if words.is_empty() {
        out.push_str("Instruments:\n");
        for u in catalog::units().iter().filter(|u| u.group == "instrument") {
            out.push_str(&format!("  {}: {}\n", u.kind, u.what.en));
        }
        out.push_str("Effects (for vodka_mix):\n");
        for u in catalog::units().iter().filter(|u| u.group == "effect") {
            out.push_str(&format!("  {}: {} Parameters: {}.\n", u.kind, u.what.en, u.params.iter().map(|x| x.id).collect::<Vec<_>>().join(", ")));
        }
        // The shelves a musician looks on, as the catalog names them: "drums.kicks 28" is a filter that works.
        let shelves: Vec<String> = vodkadaw_engine::units::presets::groups().iter().filter_map(|g| {
            let n = presets().iter().filter(|x| x.group == g.id).count();
            (n > 0).then(|| format!("{} ({}) {n}", g.id, g.name.en))
        }).collect();
        out.push_str(&format!("Presets, {} in all, by group: {}.\n", presets().len(), shelves.join(", ")));
        let mut kits: Vec<&str> = presets().iter().flat_map(|x| x.tags.iter()).filter_map(|t| t.strip_prefix("kit:")).collect();
        kits.sort_unstable();
        kits.dedup();
        out.push_str(&format!("Drum kits (vodka_instrument with kit): {}.\n", kits.join(", ")));
        out.push_str("List presets with a filter: a group or a part of its name (kicks, drums.snares, bass, pads, sax), a mood (dark, bright, warm, soft, hard, calm, dreamy, wide, retro) or a style (house, techno, trap, dnb, lofi, synthwave, latin, orchestral). Spanish names work too.\n");
        return out;
    }
    let fits = |hay: &str| words.iter().all(|w| hay.contains(w.as_str()));
    // A word that is a family ("bass") brings that family first, then what only mentions the word (a kit "drum and bass").
    let family_of = |id: &str| id.split('.').next().unwrap_or_default().to_string();
    let groups = vodkadaw_engine::units::presets::groups();
    // The names of a preset's shelf and of the shelf that one stands in, in both languages: "kicks", "bombos", "drums".
    let shelf = |id: &str| -> String {
        groups.iter().filter(|g| g.id == id || id.strip_prefix(g.id.as_str()).is_some_and(|rest| rest.starts_with('.'))).map(|g| format!("{} {} {} {}", g.id, g.name.en, g.name.es, g.words.join(" "))).collect::<Vec<_>>().join(" ")
    };
    let mut found: Vec<_> = presets().iter().filter(|x| fits(&vodkadaw_engine::fold(&format!("{} {} {} {} {} {}", x.id, x.name.en, x.name.es, x.kind, x.tags.join(" "), shelf(&x.group))))).collect();
    found.sort_by_key(|x| !(words.contains(&family_of(&x.id)) || words.iter().any(|w| vodkadaw_engine::fold(&x.group) == *w || x.group.split('.').any(|part| vodkadaw_engine::fold(part) == *w))));
    if found.is_empty() {
        out.push_str(&format!("No preset fits \"{}\". Try one word: a group (kicks, bass, pads, keys, strings), a mood (dark, warm, bright) or a style (house, trap, lofi). Instruments: {}.\n", words.join(" "), kinds("instrument")));
    } else {
        // A long answer is read badly and costs the reader: the first rows, then how to ask for less.
        let rows: Vec<String> = found.iter().take(MAX_ROWS).map(|x| format!("  {}: {} ({}; {}; {})", x.id, x.name.en, x.kind, x.group, x.tags.join(", "))).collect();
        out.push_str(&format!("{} presets (id: name (instrument; group; tags)). Add one with vodka_instrument, preset: its id.\n{}\n", found.len(), rows.join("\n")));
        if found.len() > MAX_ROWS {
            let mut shelves: Vec<&str> = found.iter().map(|x| x.group.as_str()).collect();
            shelves.sort_unstable();
            shelves.dedup();
            out.push_str(&format!("... and {} more. Narrow it with a second word or one of these groups: {}.\n", found.len() - MAX_ROWS, shelves.join(", ")));
        }
        // Who recorded a real instrument, once for each pack among the rows shown.
        let mut credits: Vec<(String, &str)> = Vec::new();
        for x in found.iter().take(MAX_ROWS) {
            if let (Some(pack), Some(credit)) = (&x.pack, &x.credit) {
                if !credits.iter().any(|(id, _)| id == pack) {
                    credits.push((pack.clone(), credit));
                }
            }
        }
        if !credits.is_empty() {
            out.push_str(&format!("Recordings (ids pack.<name>...): {}.\n", credits.iter().map(|(id, credit)| format!("{id}: {credit}")).collect::<Vec<_>>().join("; ")));
        }
    }
    for u in catalog::units().iter().filter(|u| words.iter().any(|w| u.kind == w.as_str())) {
        out.push_str(&format!("{} {}: {} Parameters (id: range, default):\n", u.group, u.kind, u.what.en));
        for param in &u.params {
            let range = if param.choices.is_empty() { format!("{} to {} {}", param.min, param.max, param.unit) } else { param.choices.iter().map(|x| x.en.as_str()).collect::<Vec<_>>().join(" / ") };
            out.push_str(&format!("  {}: {range}, default {} ({})\n", param.id, shown(param, param.default), param.name.en));
        }
    }
    out
}
