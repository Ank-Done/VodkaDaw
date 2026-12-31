//! Every preset of the catalog as numbers, one JSON object on a line, for the scripts that level the presets and
//! look for sounds that are too much alike (`presets/tools`):
//! `cargo run -p vodkadaw-engine --example measure -- out/measure.jsonl [a word the ids must hold]`
//! Nothing is played: each sound is rendered into memory and looked at.
#[path = "../tests/common/measure.rs"]
mod measure;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next();
    let only = args.next();
    let mut out = String::new();
    for p in vodkadaw_engine::catalog().presets {
        if only.as_ref().is_some_and(|word| !p.id.contains(word.as_str()) && !p.group.contains(word.as_str())) {
            continue;
        }
        let l = measure::of(&p);
        let line = serde_json::json!({
            "id": p.id, "kind": p.kind, "group": p.group, "peak": l.peak_db, "loud": l.loud_db, "seconds": l.seconds, "attack": l.attack_ms, "pitch": l.pitch_hz,
            "centroid": l.centroid_hz, "bands": l.bands, "shape": l.shape, "width": l.width_db, "sweep": l.sweep,
        });
        out.push_str(&line.to_string());
        out.push('\n');
    }
    match path {
        Some(path) => {
            if let Err(e) = std::fs::write(&path, &out) {
                eprintln!("{path}: {e}");
                std::process::exit(1);
            }
            println!("{path}: {} sounds", out.lines().count());
        }
        None => print!("{out}"),
    }
}
