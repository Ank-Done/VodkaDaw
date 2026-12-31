//! Writes the catalog as JSON, for the screens to work with before the program exists:
//! `cargo run -p vodkadaw-engine --example catalog -- app/ui/src/dev/catalog.json`
//! Without a path it goes to the standard output.
fn main() {
    let json = match serde_json::to_string_pretty(&vodkadaw_engine::catalog()) {
        Ok(json) => json,
        Err(e) => {
            eprintln!("the catalog could not be written as JSON: {e}");
            std::process::exit(1);
        }
    };
    match std::env::args().nth(1) {
        Some(path) => {
            if let Err(e) = std::fs::write(&path, json + "\n") {
                eprintln!("{path}: {e}");
                std::process::exit(1);
            }
            let c = vodkadaw_engine::catalog();
            println!("{path}: {} units, {} parameters, {} presets", c.units.len(), c.units.iter().map(|u| u.params.len()).sum::<usize>(), c.presets.len());
        }
        None => println!("{json}"),
    }
}
