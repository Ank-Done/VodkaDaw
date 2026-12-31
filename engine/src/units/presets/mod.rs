//! The presets that ship with the program. They are written as plain lists in `presets/*.json`, one preset on a
//! line, and are built into the program here: a sound can be changed without touching code, and no file has to be
//! found when the program runs.
use crate::units::spec::{Group, Preset};

/// The files in the order the browser shows their sounds: what a song is built from first.
const FILES: [(&str, &str); 13] = [
    ("kits", include_str!("../../../../presets/kits.json")),
    ("drums", include_str!("../../../../presets/drums.json")),
    ("bass", include_str!("../../../../presets/bass.json")),
    ("lead", include_str!("../../../../presets/lead.json")),
    ("pad", include_str!("../../../../presets/pad.json")),
    ("pluck", include_str!("../../../../presets/pluck.json")),
    ("keys", include_str!("../../../../presets/keys.json")),
    ("bell", include_str!("../../../../presets/bell.json")),
    ("organ", include_str!("../../../../presets/organ.json")),
    ("choir", include_str!("../../../../presets/choir.json")),
    ("brass", include_str!("../../../../presets/brass.json")),
    ("strings", include_str!("../../../../presets/strings.json")),
    ("fx", include_str!("../../../../presets/fx.json")),
];

/// One file's presets. A file that cannot be read gives none: the tests below keep that from ever shipping.
fn read(text: &str) -> Result<Vec<Preset>, String> {
    serde_json::from_str(text).map_err(|e| e.to_string())
}

/// The shelves of the sound browser, in the order they are shown (`presets/groups.json`).
pub fn groups() -> Vec<Group> {
    serde_json::from_str(include_str!("../../../../presets/groups.json")).unwrap_or_default()
}

pub fn all() -> Vec<Preset> {
    FILES.iter().flat_map(|(_, text)| read(text).unwrap_or_default()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::catalog::units;
    use std::collections::BTreeSet;

    #[test]
    fn every_file_reads_and_has_sounds() {
        for (name, text) in FILES {
            let list = read(text).unwrap_or_else(|e| panic!("presets/{name}.json: {e}"));
            assert!(list.len() >= 5, "presets/{name}.json has only {} presets", list.len());
        }
        assert!(all().len() >= 400, "{} presets", all().len());
        assert!(groups().len() >= 25, "the shelves could not be read");
    }

    #[test]
    fn every_preset_fits_its_instrument() {
        let mut ids = BTreeSet::new();
        for p in all() {
            assert!(ids.insert(p.id.clone()), "{} stands twice", p.id);
            let unit = units().iter().find(|u| u.kind == p.kind).unwrap_or_else(|| panic!("{}: no instrument {}", p.id, p.kind));
            for (id, value) in &p.params {
                let spec = unit.params.iter().find(|s| s.id == id.as_str()).unwrap_or_else(|| panic!("{}: {} has no knob {id}", p.id, p.kind));
                assert!(*value >= spec.min && *value <= spec.max, "{}: {id} = {value} is outside {}..{}", p.id, spec.min, spec.max);
            }
        }
    }

    #[test]
    fn every_preset_has_both_names_and_says_what_it_is() {
        let kinds = ["drums", "bass", "lead", "pad", "pluck", "keys", "bell", "mallet", "organ", "choir", "brass", "strings", "fx"];
        for p in all() {
            assert!(!p.name.es.trim().is_empty() && !p.name.en.trim().is_empty(), "{} lacks a name", p.id);
            assert!(p.tags.iter().any(|t| kinds.contains(&t.as_str())), "{} does not say which instrument it is", p.id);
            assert!(p.tags.iter().all(|t| !t.is_empty() && t == &t.to_lowercase()), "{}: tags are small letters", p.id);
        }
    }

    #[test]
    fn the_basic_kit_and_the_others_are_there() {
        let presets = all();
        let kit = |name: &str| presets.iter().filter(|p| p.tags.iter().any(|t| t == &format!("kit:{name}"))).count();
        for name in ["basico", "house", "techno", "trap", "dnb", "breaks", "lofi", "latin", "acustico", "rock", "electro", "afro", "urbano", "jazz"] {
            assert!(kit(name) >= 5, "kit {name} has {} pieces", kit(name));
        }
        // The first project of the screens is built from these four.
        for id in ["drum.kick", "drum.clap", "drum.closed-hat", "drum.open-hat"] {
            assert!(presets.iter().any(|p| p.id == id && p.tags.iter().any(|t| t == "kit:basico")), "{id} is missing");
        }
    }
}
