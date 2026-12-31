//! Notes into patterns: drum steps, melodies and chords as short text (`notation.rs`), or exact notes.
use super::{bar, channel, color, next_id, number, text, within};
use crate::Res;
use crate::notation::{self, Phrase};
use crate::theory::note;
use serde_json::Value;
use vodkadaw_engine::model::{ClipWhat, Note, Pattern, Project, STEP, Ticks};

/// Not more notes in one part than the screens take (`LIMITS` in app/ui/src/model/check.ts).
const MOST_NOTES: usize = 20_000;

fn exact(list: &Value) -> Res<Phrase> {
    let wrong = "\"exact\" is a list of notes like [{\"t\": 0, \"d\": 480, \"n\": \"C5\", \"v\": 0.8}]: t and d in ticks (960 a beat, 240 a sixteenth) from the start of the pattern, n a note name or MIDI number, v 0 to 1.";
    let list = list.as_array().ok_or(wrong)?;
    let mut notes = Vec::new();
    for item in list {
        let t = number(item, "t")?.filter(|t| *t >= 0.0).ok_or(wrong)? as Ticks;
        let d = number(item, "d")?.filter(|d| *d >= 1.0).ok_or(wrong)? as Ticks;
        let n = match &item["n"] {
            Value::Number(n) => n.as_u64().filter(|n| *n <= 127).ok_or(wrong)? as u8,
            Value::String(name) => note(name)?,
            _ => return Err(wrong.to_string()),
        };
        let v = within(item, "v", 0.01, 1.0)?.unwrap_or(0.8) as f32;
        let p = within(item, "p", -1.0, 1.0)?.unwrap_or(0.0) as f32;
        notes.push(Note { t, d, n, v, p, glide: item["glide"].as_bool().unwrap_or(false) });
    }
    let len = notes.iter().map(|n| n.t + n.d).max().unwrap_or(0);
    Ok(Phrase { notes, len })
}

/// Hits of one strength sound like a machine. This makes them differ a little, the same way every time: off-beat
/// sixteenths softer, each note moved by a share of `amount` that depends only on where it stands.
fn humanize(notes: &mut [Note], amount: f32) {
    for n in notes {
        let step = n.t / STEP;
        let seed = (n.t.wrapping_mul(2_654_435_761) ^ (n.n as u32).wrapping_mul(40_503)) >> 8;
        let wobble = (seed % 1000) as f32 / 1000.0 - 0.5;
        let weak = if n.t % STEP != 0 || step % 2 == 1 { 0.12 } else if step % 4 == 2 { 0.05 } else { 0.0 };
        n.v = (n.v * (1.0 - amount * weak * 2.0) + wobble * 0.25 * amount).clamp(0.05, 1.0);
    }
}

/// One channel's part: what to write and where in the pattern.
fn part(p: &Project, pattern_len: Ticks, args: &Value) -> Res<(u32, String, Vec<Note>, Ticks, bool)> {
    let at = channel(p, &args["channel"])?;
    let chan = &p.channels[at];
    let grid = notation::length(text(args, "grid").unwrap_or("1/16"))?;
    let given = [text(args, "steps").is_some(), text(args, "notes").is_some(), !args["exact"].is_null()].iter().filter(|x| **x).count();
    if given != 1 {
        return Err(format!("For channel \"{}\" give exactly one of \"steps\" (drums: \"x---x---x---x---\"), \"notes\" (melody: \"C5:1/4 E5 G5 | [Am]:1\") or \"exact\".", chan.name));
    }
    let mut phrase = if let Some(steps) = text(args, "steps") {
        let pitch = text(args, "note").map(note).transpose()?.unwrap_or(chan.root);
        notation::steps(steps, grid, pitch)?
    } else if let Some(notes) = text(args, "notes") {
        notation::melody(notes, bar(p), p.key)?
    } else {
        exact(&args["exact"])?
    };
    if let Some(amount) = within(args, "humanize", 0.0, 1.0)? {
        humanize(&mut phrase.notes, amount as f32);
    }
    let offset = within(args, "at_bar", 1.0, 999.0)?.map_or(0, |b| ((b - 1.0) * bar(p) as f64).round() as Ticks);
    // "fill": the phrase again and again to the end of the pattern; else as often as "repeat" says.
    let times = if args["fill"].as_bool().unwrap_or(false) && pattern_len > offset && phrase.len > 0 { ((pattern_len - offset) / phrase.len).max(1) } else { within(args, "repeat", 1.0, 256.0)?.unwrap_or(1.0) as u32 };
    let mut notes = Vec::with_capacity(phrase.notes.len() * times as usize);
    for round in 0..times {
        notes.extend(phrase.notes.iter().map(|n| Note { t: n.t + offset + round * phrase.len, ..*n }));
    }
    if notes.len() > MOST_NOTES {
        return Err(format!("That would be {} notes in one part; a part takes {MOST_NOTES}. Write a shorter pattern and repeat it in the playlist with vodka_arrange.", notes.len()));
    }
    let add = match text(args, "mode").unwrap_or("replace") {
        "replace" => false,
        "add" => true,
        other => return Err(format!("\"{other}\" is no mode. Use \"replace\" (the channel's part in this pattern is written anew) or \"add\" (the notes join what is there).")),
    };
    Ok((chan.id, chan.name.clone(), notes, offset + times * phrase.len, add))
}

pub fn order(p: &mut Project, args: &Value) -> Res<String> {
    let name = text(args, "pattern").ok_or("Say which \"pattern\" by name. A name that does not exist yet makes a new pattern.")?;
    let whole = bar(p);
    let found = p.patterns.iter().position(|x| x.name.eq_ignore_ascii_case(name));
    if args["remove"].as_bool().unwrap_or(false) {
        let at = found.ok_or_else(|| format!("There is no pattern \"{name}\" to remove."))?;
        let gone = p.patterns.remove(at);
        let before = p.playlist.clips.len();
        p.playlist.clips.retain(|c| !matches!(c.what, ClipWhat::Pattern { pattern } if pattern == gone.id));
        return Ok(format!("Removed pattern \"{}\" and its {} clips in the playlist.", gone.name, before - p.playlist.clips.len()));
    }
    let bars = within(args, "bars", 1.0, 64.0)?.map(|b| b.round() as Ticks * whole);
    let at = match found {
        Some(at) => at,
        None => {
            // The empty pattern "1" of a new song is taken instead of being left lying around.
            let spare = p.patterns.iter().position(|x| x.name == "1" && x.parts.values().all(Vec::is_empty) && !p.playlist.clips.iter().any(|c| matches!(c.what, ClipWhat::Pattern { pattern } if pattern == x.id)));
            match spare {
                Some(at) => {
                    p.patterns[at].name = name.to_string();
                    p.patterns[at].len = whole;
                    at
                }
                None => {
                    if p.patterns.len() >= 900 {
                        return Err("The song has 900 patterns already. Remove some (vodka_write with remove: true) before writing more.".to_string());
                    }
                    let id = next_id(p.patterns.iter().map(|x| x.id));
                    p.patterns.push(Pattern { id, name: name.to_string(), color: color(p.patterns.len() + 6), len: whole, parts: Default::default() });
                    p.patterns.len() - 1
                }
            }
        }
    };
    if let Some(len) = bars {
        p.patterns[at].len = len;
    }
    if let Some(new_name) = text(args, "rename") {
        if p.patterns.iter().enumerate().any(|(i, x)| i != at && x.name.eq_ignore_ascii_case(new_name)) {
            return Err(format!("Another pattern is called \"{new_name}\" already."));
        }
        p.patterns[at].name = new_name.to_string();
    }
    let single = [args.clone()];
    let parts: &[Value] = match &args["parts"] {
        Value::Array(list) => list,
        Value::Null if !args["channel"].is_null() => &single,
        Value::Null if bars.is_some() || text(args, "rename").is_some() => &[],
        _ => return Err("Say what to write: \"channel\" with \"steps\" or \"notes\", or \"parts\": a list of such objects, one for each channel.".to_string()),
    };
    let mut said = Vec::new();
    for one in parts {
        if one["clear"].as_bool().unwrap_or(false) {
            let id = p.channels[channel(p, &one["channel"])?].id;
            p.patterns[at].parts.remove(&id);
            said.push(format!("\"{}\" cleared", p.channels.iter().find(|c| c.id == id).map_or("", |c| &c.name)));
            continue;
        }
        let (id, chan, mut notes, end, add) = part(p, p.patterns[at].len, one)?;
        let pattern = &mut p.patterns[at];
        // A pattern grows in whole bars to hold what was written, unless its length was said.
        if bars.is_none() && end > pattern.len {
            pattern.len = end.div_ceil(whole) * whole;
        }
        let cut = notes.len();
        notes.retain(|n| n.t < pattern.len);
        let lost = cut - notes.len();
        let count = notes.len();
        let slot = pattern.parts.entry(id).or_default();
        if !add {
            slot.clear();
        }
        slot.extend(notes);
        slot.sort_by(|a, b| a.t.cmp(&b.t).then(a.n.cmp(&b.n)));
        slot.dedup_by(|a, b| a.t == b.t && a.n == b.n);
        said.push(format!("\"{chan}\" {count} notes{}", if lost > 0 { format!(" ({lost} left out: they start after the pattern's {} bars; give more \"bars\")", pattern.len / whole) } else { String::new() }));
    }
    let pattern = &p.patterns[at];
    let placed = p.playlist.clips.iter().any(|c| matches!(c.what, ClipWhat::Pattern { pattern: id } if id == pattern.id));
    Ok(format!("Pattern \"{}\" ({} bars){}{}.{}", pattern.name, pattern.len as f64 / whole as f64, if said.is_empty() { "" } else { ": " }, said.join("; "), if placed { "" } else { " It sounds only once it lies in the playlist: vodka_arrange." }))
}
