//! Name and identifier of the program stand in one place, `app/brand.json`, and can change any day. They reach
//! Tauri as a patch of `tauri.conf.json`, the way its own command line tool would pass it.
use serde_json::{Value, json};

fn main() {
    println!("cargo:rerun-if-changed=../brand.json");
    println!("cargo:rerun-if-changed=tauri.conf.json");
    let brand: Value = serde_json::from_str(&std::fs::read_to_string("../brand.json").expect("app/brand.json is readable")).expect("app/brand.json is JSON");
    let name = brand["name"].as_str().expect("brand.json has a name");
    let patch = json!({ "productName": name, "identifier": brand["id"] }).to_string();
    // For tauri-build below (same process) and for the macro that reads the configuration while compiling main.rs.
    // SAFETY: a build script has one thread.
    unsafe { std::env::set_var("TAURI_CONFIG", &patch) };
    println!("cargo:rustc-env=TAURI_CONFIG={patch}");
    println!("cargo:rustc-env=VODKADAW_NAME={name}");
    println!("cargo:rustc-env=VODKADAW_FILE_TYPE={}", brand["fileType"].as_str().expect("brand.json has a fileType"));
    tauri_build::build();
}
