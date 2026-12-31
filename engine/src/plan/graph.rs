//! The mixer's wiring: which strip plays into which, in what order they are worked, and how long each way has
//! to wait so that all ways into a strip arrive together.
use super::{SendPlan, SlotPlan, StripPlan};
use crate::model::{Project, Strip};
use crate::units::catalog;

fn master() -> Strip {
    Strip { id: 0, name: "Master".into(), color: String::new(), volume_db: 0.0, pan: 0.0, width: 1.0, mute: false, solo: false, slots: Vec::new(), sends: Vec::new(), out: 0 }
}

/// The strips with their effects, the master first. The second list says where each one stands in the project
/// (`None` for a master that the project forgot).
pub(super) fn strips(p: &Project, rate: f32, notes: &mut Vec<String>) -> (Vec<StripPlan>, Vec<Option<usize>>) {
    let mut from: Vec<Option<usize>> = Vec::new();
    match p.mixer.iter().position(|s| s.id == 0) {
        Some(i) => from.push(Some(i)),
        None => {
            notes.push("the mixer has no master (strip 0); a plain one is used".to_string());
            from.push(None);
        }
    }
    for (i, s) in p.mixer.iter().enumerate() {
        if s.id == 0 {
            continue;
        }
        if from.iter().flatten().any(|&j| p.mixer[j].id == s.id) {
            notes.push(format!("strip \"{}\": its id {} is taken twice; the second one is left out", s.name, s.id));
            continue;
        }
        from.push(Some(i));
    }
    let plain = master();
    let fin = |v: f32, lo: f32, hi: f32, or: f32| if v.is_finite() { v.clamp(lo, hi) } else { or };
    let plans = from
        .iter()
        .map(|f| {
            let s = f.map(|i| &p.mixer[i]).unwrap_or(&plain);
            let mut slots = Vec::new();
            for (index, slot) in s.slots.iter().enumerate() {
                let Some(unit) = catalog::unit(&slot.kind).filter(|u| u.group == "effect") else {
                    notes.push(format!("strip \"{}\": there is no effect \"{}\"; left out", s.name, slot.kind));
                    continue;
                };
                slots.push(SlotPlan {
                    index,
                    unit,
                    params: super::values(unit, &slot.params),
                    on: slot.on,
                    mix: fin(slot.mix, 0.0, 1.0, 1.0),
                    listens: None,
                    latency: crate::units::latency(unit.kind, rate),
                    key_delay: 0,
                });
            }
            StripPlan { id: s.id, volume_db: fin(s.volume_db, -60.0, 12.0, 0.0), pan: fin(s.pan, -1.0, 1.0, 0.0), width: fin(s.width, 0.0, 2.0, 1.0), mute: s.mute, slots, sends: Vec::new(), out: None, out_delay: 0, in_delay: 0 }
        })
        .collect();
    (plans, from)
}

/// Can sound that leaves `a` reach `b` over the ways laid so far?
fn reaches(feeds: &[Vec<usize>], a: usize, b: usize) -> bool {
    let mut seen = vec![false; feeds.len()];
    let mut todo = vec![a];
    while let Some(x) = todo.pop() {
        if x == b {
            return true;
        }
        if !std::mem::replace(&mut seen[x], true) {
            todo.extend(feeds[x].iter().copied());
        }
    }
    false
}

/// Lays the ways between the strips and gives back the order to work them in. A way that would close a loop is
/// refused and named: sound that feeds itself has no answer in a block-wise mixer.
pub(super) fn route(p: &Project, strips: &mut [StripPlan], from: &[Option<usize>], notes: &mut Vec<String>) -> Vec<usize> {
    let n = strips.len();
    let find = |strips: &[StripPlan], id: u32| strips.iter().position(|s| s.id == id);
    let name = |i: usize| from[i].map(|j| p.mixer[j].name.clone()).unwrap_or_else(|| "Master".to_string());
    // feeds[a] holds b when a has to be worked before b.
    let mut feeds: Vec<Vec<usize>> = vec![Vec::new(); n];

    for i in 1..n {
        let Some(j) = from[i] else { continue };
        let mut out = find(strips, p.mixer[j].out).unwrap_or(0);
        if out == i || reaches(&feeds, out, i) {
            notes.push(format!("strip \"{}\": playing into \"{}\" would make a loop; it plays into the master", name(i), name(out)));
            out = 0;
        }
        strips[i].out = Some(out);
        feeds[i].push(out);
    }
    for i in 0..n {
        let Some(j) = from[i] else { continue };
        for send in &p.mixer[j].sends {
            let Some(to) = find(strips, send.to) else {
                notes.push(format!("strip \"{}\": a send goes to strip {}, which does not exist; left out", name(i), send.to));
                continue;
            };
            if i == 0 || to == i || reaches(&feeds, to, i) {
                notes.push(format!("strip \"{}\": a send to \"{}\" would make a loop; left out", name(i), name(to)));
                continue;
            }
            let db = if send.db.is_finite() { send.db.clamp(-60.0, 12.0) } else { -60.0 };
            strips[i].sends.push(SendPlan { to, db, delay: 0 });
            feeds[i].push(to);
        }
    }
    // Soloed strips silence the others, but not those on their own way in or out.
    let solo: Vec<usize> = (1..n).filter(|&i| from[i].is_some_and(|j| p.mixer[j].solo)).collect();
    if !solo.is_empty() {
        for i in 1..n {
            if !solo.iter().any(|&s| s == i || reaches(&feeds, s, i) || reaches(&feeds, i, s)) {
                strips[i].mute = true;
            }
        }
    }
    for i in 0..n {
        let Some(j) = from[i] else { continue };
        for k in 0..strips[i].slots.len() {
            let Some(id) = p.mixer[j].slots[strips[i].slots[k].index].listens else { continue };
            let Some(key) = find(strips, id) else {
                notes.push(format!("strip \"{}\": an effect listens to strip {id}, which does not exist; it listens to its own sound", name(i)));
                continue;
            };
            if key == i {
                continue;
            }
            if reaches(&feeds, i, key) {
                notes.push(format!("strip \"{}\": an effect that listens to \"{}\" would make a loop; it listens to its own sound", name(i), name(key)));
                continue;
            }
            strips[i].slots[k].listens = Some(key);
            feeds[key].push(i);
        }
    }

    // Each strip after all that it waits for; among those that are free, the first of the project first.
    let mut waits = vec![0usize; n];
    for list in &feeds {
        for &b in list {
            waits[b] += 1;
        }
    }
    let mut order = Vec::with_capacity(n);
    let mut done = vec![false; n];
    while order.len() < n {
        let Some(next) = (0..n).find(|&i| !done[i] && waits[i] == 0) else { break };
        done[next] = true;
        order.push(next);
        for &b in &feeds[next] {
            waits[b] -= 1;
        }
    }
    order
}

/// Works out the waits. Returns how late the master's output is.
pub(super) fn delays(strips: &mut [StripPlan], order: &[usize]) -> usize {
    let n = strips.len();
    let (mut late_in, mut late_out) = (vec![0usize; n], vec![0usize; n]);
    for &s in order {
        // An effect that listens to another strip hears it as late as that strip's own effects made it, and
        // works on sound that is as late as the effects before it made that. The earlier of the two waits: the
        // key in a line of its own, or, when the key is the later one, everything that comes into this strip.
        let mut before = 0;
        for k in 0..strips[s].slots.len() {
            if let Some(key) = strips[s].slots[k].listens {
                late_in[s] = late_in[s].max(late_out[key].saturating_sub(before));
            }
            before += strips[s].slots[k].latency;
        }
        let mut before = 0;
        for k in 0..strips[s].slots.len() {
            if let Some(key) = strips[s].slots[k].listens {
                strips[s].slots[k].key_delay = late_in[s] + before - late_out[key];
            }
            before += strips[s].slots[k].latency;
        }
        late_out[s] = late_in[s] + before;
        for to in strips[s].out.iter().copied().chain(strips[s].sends.iter().map(|x| x.to)) {
            late_in[to] = late_in[to].max(late_out[s]);
        }
    }
    for s in 0..n {
        strips[s].in_delay = late_in[s];
        if let Some(out) = strips[s].out {
            strips[s].out_delay = late_in[out] - late_out[s];
        }
        for send in &mut strips[s].sends {
            send.delay = late_in[send.to] - late_out[s];
        }
    }
    late_out.first().copied().unwrap_or(0)
}
