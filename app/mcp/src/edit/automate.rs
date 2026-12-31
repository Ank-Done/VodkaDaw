//! Values that move while the song plays: a filter that opens over eight bars, a volume that fades.
use super::instrument::drop_automations;
use super::{bar, channel, next_id, strip, text, unit, value_for, within};
use crate::Res;
use serde_json::Value;
use vodkadaw_engine::model::{Automation, Clip, ClipWhat, Lane, Point, Project, Target, Ticks};
use vodkadaw_engine::units::catalog::fixed;
use vodkadaw_engine::{Curve, Param};

/// What a target's values mean: a parameter of the catalog, or one of the fixed ones (volume, pan, width, mix).
enum Range {
    Of(&'static Param),
    Fixed(f32, f32),
}

/// Where on the knob, 0 to 1, a value lies: the reverse of `Param::at`.
fn on_knob(range: &Range, value: f32) -> f32 {
    match range {
        Range::Fixed(lo, hi) => (value - lo) / (hi - lo),
        Range::Of(p) if p.curve == Curve::Log && p.min > 0.0 => (value / p.min).ln() / (p.max / p.min).ln(),
        Range::Of(p) => (value - p.min) / (p.max - p.min),
    }
}

fn fixed_range(name: &str, of: &str) -> Res<Range> {
    fixed(name).map(|(lo, hi, _)| Range::Fixed(lo, hi)).ok_or_else(|| format!("{of} has no \"{name}\" to move."))
}

/// "channel:Bass:cutoff", "strip:Pads:volumeDb", "effect:Pads:filter:cutoff" (the effect by kind or by number).
fn target(p: &Project, text: &str) -> Res<(Target, Range, String)> {
    let parts: Vec<&str> = text.split(':').map(str::trim).collect();
    let wrong = || "A target is written \"channel:<name>:<parameter>\", \"strip:<name>:<volumeDb, pan or width>\" or \"effect:<strip>:<effect kind or number>:<parameter or mix>\". Example: \"channel:Bass:cutoff\".".to_string();
    match parts.as_slice() {
        ["channel", name, param] => {
            let c = &p.channels[channel(p, &Value::from(*name))?];
            let (param, range) = if ["volumedb", "volume", "volume_db"].contains(&param.to_lowercase().as_str()) {
                ("volumeDb".to_string(), fixed_range("volumeDb", "A channel")?)
            } else if param.eq_ignore_ascii_case("pan") {
                ("pan".to_string(), fixed_range("pan", "A channel")?)
            } else {
                let u = unit(&c.instrument.kind)?;
                let found = u.params.iter().find(|x| x.id.eq_ignore_ascii_case(param)).ok_or_else(|| format!("The {} of channel \"{}\" has no parameter \"{param}\". It has: {}, and volumeDb and pan.", u.kind, c.name, u.params.iter().map(|x| x.id).collect::<Vec<_>>().join(", ")))?;
                (found.id.to_string(), Range::Of(found))
            };
            Ok((Target::Channel { id: c.id, param: param.clone() }, range, format!("{} {param}", c.name)))
        }
        ["strip", name, param] => {
            let s = &p.mixer[strip(p, &Value::from(*name))?];
            let param = match param.to_lowercase().as_str() {
                "volumedb" | "volume" | "volume_db" => "volumeDb",
                "pan" => "pan",
                "width" => "width",
                _ => return Err(format!("A strip's \"{param}\" cannot move. volumeDb, pan and width can; an effect's parameters are reached with \"effect:{}:<effect>:<parameter>\".", s.name)),
            };
            Ok((Target::Strip { id: s.id, param: param.to_string() }, fixed_range(param, "A strip")?, format!("{} {param}", s.name)))
        }
        ["effect", name, which, param] => {
            let s = &p.mixer[strip(p, &Value::from(*name))?];
            let slot = match which.parse::<usize>() {
                Ok(n) if n >= 1 && n <= s.slots.len() => n - 1,
                _ => s.slots.iter().position(|x| x.kind.eq_ignore_ascii_case(which)).ok_or_else(|| format!("Strip \"{}\" has no effect \"{which}\". Add it first with vodka_mix.", s.name))?,
            };
            let kind = &s.slots[slot].kind;
            let (param, range) = if param.eq_ignore_ascii_case("mix") {
                ("mix".to_string(), fixed_range("mix", "An effect")?)
            } else {
                let u = unit(kind)?;
                let found = u.params.iter().find(|x| x.id.eq_ignore_ascii_case(param)).ok_or_else(|| format!("The {kind} has no parameter \"{param}\". It has: {}, and mix.", u.params.iter().map(|x| x.id).collect::<Vec<_>>().join(", ")))?;
                (found.id.to_string(), Range::Of(found))
            };
            Ok((Target::Slot { strip: s.id, slot, param: param.clone() }, range, format!("{} {kind} {param}", s.name)))
        }
        _ => Err(wrong()),
    }
}

pub fn order(p: &mut Project, args: &Value) -> Res<String> {
    let (to, range, name) = target(p, text(args, "target").ok_or("Say what moves: \"target\", like \"channel:Bass:cutoff\" or \"strip:Pads:volumeDb\".")?)?;
    if args["remove"].as_bool().unwrap_or(false) {
        let before = p.automations.len();
        drop_automations(p, |t| *t == to);
        return if p.automations.len() < before { Ok(format!("\"{name}\" no longer moves.")) } else { Err(format!("\"{name}\" has no automation to remove.")) };
    }
    let whole = bar(p);
    let list = args["points"].as_array().filter(|l| !l.is_empty()).ok_or("Give \"points\": where the value is when, like [{\"bar\": 1, \"value\": 200}, {\"bar\": 9, \"value\": 4000}]. \"bar\" counts from 1 and may have a fraction; \"value\" is in the parameter's own unit.")?;
    let mut points: Vec<(Ticks, f32, f32)> = Vec::new();
    for item in list {
        let at = within(item, "bar", 1.0, 4000.0)?.ok_or("Each point needs \"bar\" and \"value\".")?;
        let value = match &range {
            Range::Of(param) => value_for(param, &item["value"])?,
            Range::Fixed(lo, hi) => within(item, "value", *lo as f64, *hi as f64)?.ok_or("Each point needs \"bar\" and \"value\".")? as f32,
        };
        let bend = within(item, "bend", -1.0, 1.0)?.unwrap_or(0.0) as f32;
        points.push((((at - 1.0) * whole as f64).round() as Ticks, on_knob(&range, value).clamp(0.0, 1.0), bend));
    }
    points.sort_by_key(|x| x.0);
    let first = points[0].0 / whole * whole;
    let last = points[points.len() - 1].0;
    // The clip ends on a bar line after the last point, or where "until_bar" says: there the last value holds.
    let end = match within(args, "until_bar", 1.0, 4000.0)? {
        Some(b) => ((b * whole as f64).round() as Ticks).max(last + 1),
        None => (last.div_ceil(whole) * whole).max(first + whole),
    };
    drop_automations(p, |t| *t == to);
    let id = next_id(p.automations.iter().map(|a| a.id));
    p.automations.push(Automation { id, name: name.clone(), target: to, points: points.iter().map(|(t, v, bend)| Point { t: t - first, v: *v, bend: *bend }).collect() });
    let lane_name = format!("Auto {name}");
    let lane = match p.playlist.lanes.iter().position(|l| l.name == lane_name) {
        Some(i) => i,
        None => {
            p.playlist.lanes.push(Lane { name: lane_name, mute: false });
            p.playlist.lanes.len() - 1
        }
    };
    let clip = next_id(p.playlist.clips.iter().map(|c| c.id));
    p.playlist.clips.push(Clip { id: clip, lane: lane as u32, at: first, len: end - first, from: 0, mute: false, what: ClipWhat::Automation { automation: id } });
    Ok(format!("\"{name}\" now moves through {} points from bar {} to bar {}. Outside that range the knob's own value holds.", points.len(), first / whole + 1, end as f64 / whole as f64))
}
