//! The playlist: which patterns play when. The whole song at once as a list of sections, or single clips.
use super::{bar, bar_at, next_id, pattern, text, within};
use crate::Res;
use serde_json::Value;
use vodkadaw_engine::model::{Clip, ClipWhat, Lane, Marker, Project, Ticks};

/// The lane a pattern's clips lie on: the one of its name, else a free one, else a new one.
fn lane_for(p: &mut Project, name: &str) -> u32 {
    if let Some(i) = p.playlist.lanes.iter().position(|l| l.name == name) {
        return i as u32;
    }
    let used = |i: usize| p.playlist.clips.iter().any(|c| c.lane as usize == i);
    let free = (0..p.playlist.lanes.len()).find(|i| p.playlist.lanes[*i].name.is_empty() && !used(*i));
    match free {
        Some(i) => {
            p.playlist.lanes[i].name = name.to_string();
            i as u32
        }
        None => {
            p.playlist.lanes.push(Lane { name: name.to_string(), mute: false });
            p.playlist.lanes.len() as u32 - 1
        }
    }
}

fn put(p: &mut Project, pattern_at: usize, at: Ticks, len: Ticks) {
    let (id, name) = (p.patterns[pattern_at].id, p.patterns[pattern_at].name.clone());
    let lane = lane_for(p, &name);
    // What lay there on this lane before gives way: two clips of one pattern on top of each other play twice.
    p.playlist.clips.retain(|c| !(c.lane == lane && c.at < at + len && at < c.at + c.len && matches!(c.what, ClipWhat::Pattern { .. })));
    let clip = next_id(p.playlist.clips.iter().map(|c| c.id));
    p.playlist.clips.push(Clip { id: clip, lane, at, len, from: 0, mute: false, what: ClipWhat::Pattern { pattern: id } });
}

/// "Drums A", or "Fill@8" (from the section's bar 8 to its end), or "Drums A@1-7".
fn entry<'a>(text: &'a str, bars: u32) -> Res<(&'a str, u32, u32)> {
    let Some((name, range)) = text.rsplit_once('@') else { return Ok((text.trim(), 1, bars)) };
    let wrong = || format!("In \"{text}\": after @ stand bars of the section, like @8 or @1-7, from 1 to {bars}.");
    let (from, to) = match range.split_once('-') {
        Some((a, b)) => (a.trim().parse::<u32>().map_err(|_| wrong())?, b.trim().parse::<u32>().map_err(|_| wrong())?),
        None => (range.trim().parse::<u32>().map_err(|_| wrong())?, bars),
    };
    if from < 1 || to < from || to > bars { Err(wrong()) } else { Ok((name.trim(), from, to)) }
}

pub fn order(p: &mut Project, args: &Value) -> Res<String> {
    let whole = bar(p);
    let mut said = Vec::new();
    if let Some(sections) = args["sections"].as_array() {
        // The song is laid out anew from bar 1. Automation and sound clips are not touched.
        p.playlist.clips.retain(|c| !matches!(c.what, ClipWhat::Pattern { .. }));
        p.markers.clear();
        let mut at = 0;
        for section in sections {
            let name = text(section, "name").ok_or("Every section needs a \"name\" (Intro, Verse, Drop ...), \"bars\" and \"patterns\".")?;
            let bars = within(section, "bars", 1.0, 512.0)?.ok_or_else(|| format!("Section \"{name}\" needs \"bars\": how many bars long it is."))?.round() as u32;
            let list = section["patterns"].as_array().ok_or_else(|| format!("Section \"{name}\" needs \"patterns\": the names of the patterns that play in it, like [\"Drums A\", \"Bass A\"]. An empty list is a section of silence."))?;
            p.markers.push(Marker { at, name: name.to_string() });
            for item in list {
                let (pattern_name, from, to) = entry(item.as_str().ok_or("Each pattern of a section is its name as text, like \"Drums A\" or \"Fill@8\".")?, bars)?;
                let which = pattern(p, &Value::from(pattern_name))?;
                put(p, which, at + (from - 1) * whole, (to - from + 1) * whole);
            }
            at += bars * whole;
        }
        let seconds = at as f64 / 960.0 * 60.0 / p.bpm;
        said.push(format!("laid out {} sections, {} bars, {}:{:02} at {} BPM", sections.len(), at / whole, seconds as u32 / 60, seconds as u32 % 60, p.bpm));
    }
    if let Some(list) = args["place"].as_array() {
        for item in list {
            let which = pattern(p, &item["pattern"])?;
            let at = bar_at(p, item, "bar")?.ok_or("Each clip to place needs \"bar\": the bar it starts at, counted from 1.")?;
            let len = within(item, "bars", 0.25, 512.0)?.map_or(p.patterns[which].len, |b| (b * whole as f64).round() as Ticks);
            put(p, which, at, len);
            said.push(format!("\"{}\" at bar {}", p.patterns[which].name, at as f64 / whole as f64 + 1.0));
        }
    }
    if !args["remove"].is_null() {
        let item = &args["remove"];
        let from = bar_at(p, item, "from_bar")?.unwrap_or(0);
        let to = bar_at(p, item, "to_bar")?.map_or(Ticks::MAX, |t| t + whole);
        let only = if item["pattern"].is_null() { None } else { Some(p.patterns[pattern(p, &item["pattern"])?].id) };
        let before = p.playlist.clips.len();
        // A clip that reaches into the range is cut at its edge; one that lies inside goes.
        let mut kept = Vec::new();
        for mut c in std::mem::take(&mut p.playlist.clips) {
            let ours = matches!(c.what, ClipWhat::Pattern { pattern } if only.is_none_or(|id| id == pattern));
            if !ours || c.at + c.len <= from || c.at >= to {
                kept.push(c);
            } else if c.at < from {
                c.len = from - c.at;
                kept.push(c);
            }
        }
        p.playlist.clips = kept;
        said.push(format!("removed {} clips", before.saturating_sub(p.playlist.clips.len())));
    }
    if let Some(list) = args["markers"].as_array() {
        for item in list {
            let at = bar_at(p, item, "bar")?.ok_or("Each marker needs \"bar\" and \"name\".")?;
            let name = text(item, "name").ok_or("Each marker needs \"bar\" and \"name\".")?;
            p.markers.retain(|m| m.at != at);
            p.markers.push(Marker { at, name: name.to_string() });
        }
        p.markers.sort_by_key(|m| m.at);
        said.push(format!("{} markers set", list.len()));
    }
    if said.is_empty() {
        return Err("Say how to arrange: \"sections\" lays the whole song out, like [{\"name\": \"Intro\", \"bars\": 8, \"patterns\": [\"Drums A\"]}]; \"place\" puts single clips, like [{\"pattern\": \"Fill\", \"bar\": 16}]; \"remove\" takes clips away, like {\"from_bar\": 9, \"to_bar\": 16}; \"markers\" names places.".to_string());
    }
    Ok(format!("Playlist: {}.", said.join("; ")))
}
