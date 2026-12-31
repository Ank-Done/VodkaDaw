//! An automation point is a share of its parameter's range, and a project names a choice by its number. So the
//! ranges and lists of the first version are pinned here: a parameter may get new choices at the end, but the
//! share of an old line must still mean the same value.
use vodkadaw_engine::catalog;

#[test]
fn no_parameter_of_the_first_version_changed_what_an_automation_point_means() {
    let cat = catalog();
    let mut wrong = Vec::new();
    for line in include_str!("data/ranges-0.3.0.txt").lines().filter(|l| !l.trim().is_empty()) {
        let part: Vec<&str> = line.split(' ').collect();
        let (kind, id, min, max, curve, choices) = (part[0], part[1], part[2].parse::<f32>().unwrap(), part[3].parse::<f32>().unwrap(), part[4], part[5].parse::<usize>().unwrap());
        let Some(p) = cat.units.iter().find(|u| u.kind == kind).and_then(|u| u.params.iter().find(|p| p.id == id)) else {
            wrong.push(format!("{kind}.{id} is gone"));
            continue;
        };
        let now = format!("{:?}", p.curve).to_lowercase();
        if p.min != min || p.auto_max.unwrap_or(p.max) != max || now != curve || p.max < max || p.choices.len() < choices {
            wrong.push(format!("{kind}.{id}: was {min}..{max} {curve} with {choices} choices, is {}..{} (lines to {:?}) {now} with {}", p.min, p.max, p.auto_max, p.choices.len()));
        }
        // Every old place on the line still lands on the old value.
        for step in 0..=20 {
            let u = step as f32 / 20.0;
            let old = if curve == "log" && min > 0.0 { min * (max / min).powf(u) } else { min + (max - min) * u };
            let old = if p.whole { old.round() } else { old };
            if (p.at(u) - old).abs() > 1e-4 * old.abs().max(1.0) {
                wrong.push(format!("{kind}.{id}: the place {u} was {old} and is {}", p.at(u)));
                break;
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn an_old_line_on_the_drum_model_still_plays_the_old_drum() {
    let cat = catalog();
    let model = cat.units.iter().find(|u| u.kind == "drum").and_then(|u| u.params.iter().find(|p| p.id == "model")).expect("the drum has models");
    // The crash was model 8 of 0 to 17: a point drawn for it stands at 8/17.
    assert_eq!(model.at(8.0 / 17.0), 8.0);
    assert_eq!(model.at(1.0), 17.0);
    // The list is longer now, and a preset still reaches all of it.
    assert!(model.max >= 46.0 && model.clean(40.0) == 40.0);
    // Sorted into short lists, each model in exactly one.
    let mut seen: Vec<u32> = model.sets.iter().flat_map(|s| s.items.clone()).collect();
    seen.sort_unstable();
    assert_eq!(seen, (0..model.choices.len() as u32).collect::<Vec<_>>());
    assert!(model.sets.iter().all(|s| s.items.len() <= 12));
}
