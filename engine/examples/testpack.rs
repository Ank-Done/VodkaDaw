//! Writes a small pack of recordings made of generated tones, as `docs/packs.md` describes it: three keys in two
//! strengths, two takes of one of them, loops. A pattern for people who make packs, and what the tests read.
//! `cargo run -p vodkadaw-engine --example testpack -- <folder>`
use vodkadaw_engine::export::{flac, Bits};
use vodkadaw_engine::Sound;

/// A tone on a key with a few overtones, `seconds` long. `soft` has fewer overtones and less level, as a softly
/// played note has; `seed` moves the overtones a little, as a second take differs from the first.
fn tone(key: u8, rate: u32, seconds: f32, soft: bool, seed: f32) -> Sound {
    let hz = 440.0 * 2f32.powf((key as f32 - 69.0) / 12.0);
    let frames = (seconds * rate as f32) as usize;
    let data = (0..frames)
        .map(|i| {
            let t = i as f32 / rate as f32;
            let start = (t / 0.01).min(1.0);
            let sum: f32 = (1..=if soft { 3 } else { 8 }).map(|h| (std::f32::consts::TAU * hz * h as f32 * t + seed * h as f32).sin() / (h * h) as f32).sum();
            sum * start * if soft { 0.2 } else { 0.5 }
        })
        .collect();
    Sound::new(rate, 1, data)
}

fn main() {
    let Some(folder) = std::env::args().nth(1) else {
        eprintln!("usage: testpack <folder>");
        std::process::exit(2);
    };
    let folder = std::path::Path::new(&folder).join("test-tones");
    if let Err(e) = std::fs::create_dir_all(&folder) {
        eprintln!("{}: {e}", folder.display());
        std::process::exit(1);
    }
    let rate = 44_100u32;
    let mut zones = Vec::new();
    for key in [48u8, 60, 72] {
        let hz = 440.0 * 2f64.powf((key as f64 - 69.0) / 12.0);
        // A loop of whole waves repeats without a step.
        let wave = rate as f64 / hz;
        let (a, b) = ((wave * (0.5 * hz).round()).round() as u32, (wave * (1.5 * hz).round()).round() as u32);
        for (soft, low, high) in [(true, 1, 80), (false, 81, 127)] {
            let takes = if key == 60 && !soft { 2 } else { 1 };
            for take in 0..takes {
                let file = format!("k{key}-{}{}.flac", if soft { "soft" } else { "loud" }, if take > 0 { "-2" } else { "" });
                let written = std::fs::File::create(folder.join(&file)).and_then(|mut out| flac(&tone(key, rate, 2.0, soft, take as f32 * 0.7), Bits::I16, &mut out));
                if let Err(e) = written {
                    eprintln!("{file}: {e}");
                    std::process::exit(1);
                }
                zones.push(format!(r#"    {{ "file": "{file}", "root": {key}, "velLow": {low}, "velHigh": {high}, "loopStart": {a}, "loopEnd": {b}, "loopFade": 256 }}"#));
            }
        }
    }
    let json = format!(
        "{{\n  \"format\": 1,\n  \"id\": \"test-tones\",\n  \"name\": {{ \"es\": \"Tonos de prueba\", \"en\": \"Test tones\" }},\n  \"group\": \"strings\",\n  \"tags\": [\"soft\"],\n  \"by\": \"Made by a script of this program\",\n  \"licence\": \"CC0-1.0\",\n  \"params\": {{ \"attack\": 0.02, \"release\": 0.3 }},\n  \"zones\": [\n{}\n  ]\n}}\n",
        zones.join(",\n")
    );
    if let Err(e) = std::fs::write(folder.join("pack.json"), json) {
        eprintln!("pack.json: {e}");
        std::process::exit(1);
    }
    println!("{}: {} recordings", folder.display(), zones.len());
}
