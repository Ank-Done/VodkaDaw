//! The sounds that ship, measured, since nobody listens while they are made: every shelf holds what it promises,
//! the sounds of a shelf are about equally loud, no two are nearly the same, and each kind of drum is what its
//! name says (a kick is low, a hat is high, a clave is short).
mod common;
use common::measure::{self, Look};
use std::collections::BTreeMap;
use std::sync::OnceLock;
use vodkadaw_engine::{catalog, Preset};

/// Every preset looked at once; the tests share it.
fn looks() -> &'static Vec<(Preset, Look)> {
    static ALL: OnceLock<Vec<(Preset, Look)>> = OnceLock::new();
    ALL.get_or_init(|| catalog().presets.into_iter().filter(|p| p.pack.is_none()).map(|p| { let look = measure::of(&p); (p, look) }).collect())
}
fn is_kit(p: &Preset) -> bool {
    p.tags.iter().any(|t| t.starts_with("kit:"))
}
fn median(mut v: Vec<f32>) -> f32 {
    v.sort_by(f32::total_cmp);
    v[v.len() / 2]
}

/// The sounds of the first version, as they were: id, instrument and every knob.
fn first() -> &'static Vec<(String, String, BTreeMap<String, f32>)> {
    static ALL: OnceLock<Vec<(String, String, BTreeMap<String, f32>)>> = OnceLock::new();
    ALL.get_or_init(|| {
        let list: Vec<serde_json::Value> = serde_json::from_str(include_str!("data/presets-0.3.0.json")).expect("the list reads");
        list.iter().map(|p| (p["id"].as_str().unwrap().to_string(), p["kind"].as_str().unwrap().to_string(), serde_json::from_value(p["params"].clone()).unwrap())).collect()
    })
}

#[test]
fn the_sounds_of_the_first_version_are_what_they_were() {
    let cat = catalog();
    assert!(first().len() >= 140);
    for (id, kind, params) in first() {
        let now = cat.presets.iter().find(|p| &p.id == id).unwrap_or_else(|| panic!("{id} is gone"));
        assert_eq!((&now.kind, &now.params), (kind, params), "{id} changed: a new channel from it would sound different");
    }
}

#[test]
fn every_sound_stands_on_a_shelf_of_the_catalog() {
    let cat = catalog();
    for g in &cat.groups {
        assert!(!g.name.es.trim().is_empty() && !g.name.en.trim().is_empty(), "{} lacks a name", g.id);
        if let Some(parent) = g.parent() {
            assert!(cat.groups.iter().any(|x| x.id == parent), "{}: there is no shelf {parent}", g.id);
        }
    }
    for p in &cat.presets {
        assert!(cat.groups.iter().any(|g| g.id == p.group), "{} stands on \"{}\", which is no shelf", p.id, p.group);
        // A shelf that has shelves inside holds no sounds of its own: the screens show one or the other.
        assert!(!cat.groups.iter().any(|g| g.parent() == Some(p.group.as_str())), "{} stands on {}, which has shelves inside", p.id, p.group);
    }
}

#[test]
fn the_shelves_hold_what_was_promised() {
    let cat = catalog();
    let alone = |group: &str| cat.presets.iter().filter(|p| p.group == group && !is_kit(p)).count();
    for (group, least) in [
        ("drums.kicks", 20), ("drums.snares", 18), ("drums.claps", 8), ("drums.rims", 6), ("drums.closed-hats", 14), ("drums.open-hats", 8), ("drums.cymbals", 8),
        ("drums.toms", 12), ("drums.latin", 16), ("drums.shakers", 6), ("drums.other", 6), ("bass.sub", 8), ("bass.synth", 14), ("bass.plucked", 10),
        ("leads", 18), ("pads", 18), ("plucks", 12), ("keys", 14),
    ] {
        assert!(alone(group) >= least, "{group} has {} sounds besides the kits' pieces, not {least}", alone(group));
        // A list in a menu is 26 px a row: more than this does not fit a window 720 px high.
        assert!(alone(group) <= 22, "{group} has {} sounds: too many for one list of a menu", alone(group));
    }
    // Low, middle and high toms.
    let toms: Vec<f32> = cat.presets.iter().filter(|p| p.group == "drums.toms").map(|p| p.params.get("tune").copied().unwrap_or(0.0)).collect();
    assert!(toms.iter().any(|t| *t <= -5.0) && toms.iter().any(|t| t.abs() <= 2.0) && toms.iter().any(|t| *t >= 5.0));
    let kits: std::collections::BTreeSet<&str> = cat.presets.iter().flat_map(|p| p.tags.iter()).filter_map(|t| t.strip_prefix("kit:")).collect();
    assert!(kits.len() >= 14, "{} kits", kits.len());
    for kit in ["acustico", "rock", "electro", "afro", "urbano", "jazz"] {
        let pieces: Vec<&Preset> = cat.presets.iter().filter(|p| p.tags.iter().any(|t| t == &format!("kit:{kit}"))).collect();
        assert!(pieces.len() >= 8, "kit {kit} has {} pieces", pieces.len());
        // A whole kit: something low to carry the beat, something to answer it, and something to keep time.
        for part in [&["drums.kicks", "drums.other"][..], &["drums.snares", "drums.claps"][..], &["drums.closed-hats", "drums.shakers", "drums.cymbals"][..]] {
            assert!(pieces.iter().any(|p| part.contains(&p.group.as_str())), "kit {kit} lacks one of {part:?}");
        }
    }
}

#[test]
fn the_sounds_of_a_shelf_are_about_equally_loud() {
    let mut shelves: BTreeMap<&str, Vec<&(Preset, Look)>> = BTreeMap::new();
    for one in looks() {
        shelves.entry(one.0.group.as_str()).or_default().push(one);
    }
    for (group, list) in shelves {
        // A riser and an impact have no loudness in common.
        if group == "fx" {
            continue;
        }
        let middle = median(list.iter().map(|(_, l)| l.loud_db).collect());
        // The sounds of the first version keep the level people know them at, and a kit is balanced as a whole,
        // not piece by piece against the other kits: neither is brought to the shelf's loudness.
        for (p, l) in list.into_iter().filter(|(p, _)| !is_kit(p) && !first().iter().any(|old| old.0 == p.id)) {
            // A click is all peak and little loudness: it may stay quieter instead of being driven into the guard.
            // And a thin sound whose level knob is at its end (12 dB) cannot be brought up further.
            let at_ceiling = l.peak_db > -17.7 || p.params.get("level").is_some_and(|v| *v >= 11.9);
            assert!((l.loud_db - middle).abs() <= 4.0 || (at_ceiling && l.loud_db < middle), "{}: {:.1} dB where its shelf {group} is at {middle:.1} dB (peak {:.1})", p.id, l.loud_db, l.peak_db);
            // 12 dB were taken off for the measurement: no sound peaks higher than 4 dB under full scale on a new channel.
            assert!(l.peak_db <= -16.0, "{} peaks at {:.1} dB", p.id, l.peak_db + 12.0);
            assert!(l.peak_db > -45.0, "{} is nearly silent: {:.1} dB", p.id, l.peak_db + 12.0);
        }
    }
}

#[test]
fn no_two_sounds_of_a_shelf_are_nearly_the_same() {
    let all = looks();
    let mut near = Vec::new();
    for (i, (a, la)) in all.iter().enumerate() {
        for (b, lb) in &all[i + 1..] {
            if a.group != b.group || is_kit(a) || is_kit(b) {
                continue;
            }
            let d = measure::distance(la, lb);
            // 1 is a difference anybody hears at once; the same sound twice gives 0, a knob moved a little 0.2.
            if d < 0.6 && a.id != "bell.caja-de-musica" {
                near.push(format!("{} ~ {} ({d:.2})", a.id, b.id));
            }
        }
    }
    assert!(near.is_empty(), "too much alike: {}", near.join(", "));
    // A kit may hold a drum close to one that stands alone, but never the very same sound under another name.
    let fresh = ["acustico", "rock", "electro", "afro", "urbano", "jazz"];
    for (a, la) in all.iter().filter(|(p, _)| fresh.iter().any(|k| p.tags.contains(&format!("kit:{k}")))) {
        for (b, lb) in all.iter().filter(|(p, _)| p.group == a.group && p.id != a.id) {
            let d = measure::distance(la, lb);
            assert!(d >= 0.12, "{} is the same sound as {} ({d:.2})", a.id, b.id);
        }
    }
}

#[test]
fn each_kind_of_drum_is_what_its_name_says() {
    for (p, l) in looks().iter().filter(|(p, _)| p.group.starts_with("drums.")) {
        let (bright, long, low) = (l.centroid_hz, l.seconds, l.bands[0].max(l.bands[1]).max(l.bands[2]));
        let say = format!("{}: brightness {bright:.0} Hz, {long:.2} s, lows {low:.1} dB", p.id);
        match p.group.as_str() {
            // The weight of a kick is under 180 Hz, and it is over within a few seconds at the very longest.
            "drums.kicks" => assert!(low > -6.0 && bright < 600.0 && long < 5.0, "{say}"),
            "drums.snares" => assert!(bright > 500.0 && long < 4.0, "{say}"),
            // A clap in a hall rings for seconds.
            "drums.claps" => assert!(bright > 900.0 && long < 6.0, "{say}"),
            "drums.closed-hats" => assert!(bright > 3000.0 && long < 1.3, "{say}"),
            "drums.open-hats" => assert!(bright > 3000.0 && long > 0.25, "{say}"),
            // A ride is the dark one among cymbals: its bell sits near 1 kHz.
            "drums.cymbals" => assert!(bright > 1000.0 && long > 0.4, "{say}"),
            "drums.toms" => assert!(bright < 1500.0 && low > -30.0, "{say}"),
            "drums.shakers" => assert!(bright > 3000.0 && long < 2.5, "{say}"),
            "drums.rims" => assert!(long < 1.2 && bright > 400.0, "{say}"),
            _ => {}
        }
    }
    // A closed hat is shorter than the open one of the same kit.
    let all = looks();
    for kit in ["acustico", "rock", "electro", "urbano"] {
        let of = |group: &str| all.iter().find(|(p, _)| p.group == group && p.tags.contains(&format!("kit:{kit}"))).map(|(_, l)| l.seconds).unwrap_or_else(|| panic!("kit {kit} has no {group}"));
        assert!(of("drums.closed-hats") < of("drums.open-hats"), "kit {kit}: the closed hat is not shorter than the open one");
    }
}

#[test]
fn a_bass_is_low_and_plays_its_note() {
    for (p, l) in looks().iter().filter(|(p, _)| p.group.starts_with("bass")) {
        // The key C1 is tried: 65.4 Hz. The 808 an octave up and the log drum are tuned by their knob.
        let Some(hz) = l.pitch_hz else { continue };
        let off = (12.0 * (hz / 65.41).log2()).rem_euclid(12.0);
        let off = off.min(12.0 - off);
        assert!(off < 0.6 || p.kind == "drum", "{} plays {hz:.1} Hz on a C", p.id);
        assert!(l.centroid_hz < 1500.0, "{}: a bass with its weight at {:.0} Hz", p.id, l.centroid_hz);
    }
}
