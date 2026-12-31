//! Finds the packs of recordings (`docs/packs.md`) and puts them on the engine's shelf. A pack is a folder with a
//! `pack.json` and its sounds, or the same zipped into one `.vodkapack` file. Only the descriptions are read at
//! the start; a pack's sounds are decoded when a song or a listener first asks for them.
use crate::files::decode;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use vodkadaw_engine::pack::{self, Pack, PackInfo};

pub const ENDING: &str = "vodkapack";
/// How deep under a packs folder a pack may lie: `packs/strings/violin/pack.json` is two folders down.
const DEPTH: usize = 3;
/// A pack is an instrument, not a library: a gigabyte of files is somebody's mistake.
const MAX_PACK_BYTES: u64 = 1024 * 1024 * 1024;

/// Where packs are looked for, in the order they are read; a later pack with the same id wins, so a person's
/// own folder can replace what came with the program.
pub fn places(data: Option<&Path>, demos: Option<&Path>) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = Vec::new();
    // Beside the demos, as the program is packed and as the repository lies.
    all.extend(demos.and_then(Path::parent).map(|p| p.join("packs")));
    if let Ok(exe) = std::env::current_exe() {
        all.extend(exe.parent().map(|p| p.join("packs")));
        all.extend(exe.parent().map(|p| p.join("resources").join("packs")));
    }
    all.extend(data.map(|p| p.join("packs")));
    all.extend(std::env::var_os("VODKADAW_PACKS").map(PathBuf::from));
    all.dedup();
    all.into_iter().filter(|p| p.is_dir()).collect()
}

/// The identifier of the program, as `app/brand.json` has it: the name of its data folder.
pub const IDENTIFIER: &str = "app.vodkadaw.studio";

/// Where the window keeps its data on this system, as far as the environment says.
pub fn window_data() -> Option<PathBuf> {
    data_from(|name| std::env::var_os(name).map(PathBuf::from), std::env::consts::OS)
}
fn data_from(env: impl Fn(&str) -> Option<PathBuf>, os: &str) -> Option<PathBuf> {
    let base = match os {
        "windows" => env("APPDATA")?,
        "macos" => env("HOME")?.join("Library").join("Application Support"),
        _ => env("XDG_DATA_HOME").filter(|p| !p.as_os_str().is_empty()).or_else(|| env("HOME").map(|home| home.join(".local").join("share")))?,
    };
    Some(base.join(IDENTIFIER))
}

/// Lets go of the packs nobody uses, every half minute, for as long as the program runs. Without it a pack
/// tried by ear would stay in memory until the next edit of the song.
pub fn keep_memory_low() {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        let _ = std::thread::Builder::new().name("packs".into()).spawn(|| loop {
            std::thread::sleep(std::time::Duration::from_secs(30));
            pack::release_unused(pack::IDLE);
        });
    });
}

/// Every pack under a folder: a folder that holds a `pack.json`, or a `.vodkapack` file.
fn found(folder: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if folder.join("pack.json").is_file() {
        out.push(folder.to_path_buf());
        return;
    }
    let Ok(list) = std::fs::read_dir(folder) else { return };
    let mut entries: Vec<PathBuf> = list.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            if depth > 0 {
                found(&path, depth - 1, out);
            }
        } else if decode::ending(&path).as_deref() == Some(ENDING) {
            out.push(path);
        }
    }
}

/// `pack.json` is a description, not a store: a megabyte is far more than 2048 zones need.
const MAX_JSON_BYTES: u64 = 1024 * 1024;
/// One recording of a pack as it lies on the disk. An instrument's note is seconds long, not an album.
const MAX_RECORDING_BYTES: u64 = 64 * 1024 * 1024;
/// The sounds of one pack in memory once decoded. Compressed sizes say little: silence packs a thousandfold.
const MAX_DECODED_BYTES: u64 = 768 * 1024 * 1024;

/// Reads at most `limit` bytes, and says so when there are more. What a file or a zip claims about its size is
/// never believed: the bytes are counted as they come.
fn read_within(from: impl Read, limit: u64, name: &str) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    from.take(limit + 1).read_to_end(&mut bytes).map_err(|e| format!("{name}: {e}"))?;
    if bytes.len() as u64 > limit {
        return Err(format!("{name} is larger than {} MB", limit.div_ceil(1024 * 1024)));
    }
    Ok(bytes)
}

fn from_zip(path: &Path, name: &str, limit: u64) -> Result<Vec<u8>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let entry = zip.by_name(name).map_err(|_| format!("{name} is not in the pack"))?;
    read_within(entry, limit, name)
}

/// The bytes of one file of a pack, whether the pack is a folder or one zipped file, and never more than `limit`.
fn bytes_of(pack: &Path, name: &str, limit: u64) -> Result<Vec<u8>, String> {
    if pack.is_dir() {
        read_within(std::fs::File::open(pack.join(name)).map_err(|e| format!("{name}: {e}"))?, limit, name)
    } else {
        from_zip(pack, name, limit)
    }
}

/// The description of the pack at a place.
pub fn describe(pack: &Path) -> Result<PackInfo, String> {
    let json = String::from_utf8(bytes_of(pack, "pack.json", MAX_JSON_BYTES)?).map_err(|_| "pack.json is not text".to_string())?;
    PackInfo::read(&json)
}

/// Reads a pack whole, with its sounds decoded. The files are decoded on a few threads at once: a guitar of
/// ninety recordings is there in a fraction of the time, and a sound that is tried by ear answers sooner.
pub fn read(pack: &Path) -> Result<Pack, String> {
    let info = describe(pack)?;
    let files: Vec<String> = info.files().into_iter().map(str::to_string).collect();
    let mut total = 0u64;
    let mut raw = Vec::with_capacity(files.len());
    for name in &files {
        let bytes = bytes_of(pack, name, MAX_RECORDING_BYTES.min(MAX_PACK_BYTES - total))?;
        total += bytes.len() as u64;
        if total > MAX_PACK_BYTES {
            return Err("the pack is larger than 1 GB".to_string());
        }
        raw.push(bytes);
    }
    // What the sounds take once decoded is counted across the threads: past the limit no further file is decoded.
    let in_memory = std::sync::atomic::AtomicU64::new(0);
    let decode_one = |name: &str, bytes: Vec<u8>| {
        use std::sync::atomic::Ordering;
        let too_much = || format!("the pack's sounds take more than {} MB of memory", MAX_DECODED_BYTES / (1024 * 1024));
        if in_memory.load(Ordering::Relaxed) > MAX_DECODED_BYTES {
            return Err(too_much());
        }
        let ending = Path::new(name).extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
        let sound = decode::decode_bytes(bytes, ending.as_deref()).map_err(|said| format!("{name}: {said}"))?;
        if in_memory.fetch_add((sound.data.len() * std::mem::size_of::<f32>()) as u64, Ordering::Relaxed) + (sound.data.len() * std::mem::size_of::<f32>()) as u64 > MAX_DECODED_BYTES {
            return Err(too_much());
        }
        Ok(Arc::new(sound))
    };
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 6).min(files.len().max(1));
    let mut work: Vec<Vec<(usize, Vec<u8>)>> = (0..threads).map(|_| Vec::new()).collect();
    for (i, bytes) in raw.into_iter().enumerate() {
        work[i % threads].push((i, bytes));
    }
    let mut decoded: Vec<Option<Result<Arc<vodkadaw_engine::Sound>, String>>> = (0..files.len()).map(|_| None).collect();
    std::thread::scope(|scope| {
        let handles: Vec<_> = work.into_iter().map(|part| { let (files, decode_one) = (&files, &decode_one); scope.spawn(move || part.into_iter().map(|(i, bytes)| (i, decode_one(&files[i], bytes))).collect::<Vec<_>>()) }).collect();
        for handle in handles {
            match handle.join() {
                Ok(done) => done.into_iter().for_each(|(i, sound)| decoded[i] = Some(sound)),
                // A decoder that gave up on a file takes only that pack with it.
                Err(_) => {}
            }
        }
    });
    Pack::build(info, &mut |name| {
        let at = files.iter().position(|f| f == name).ok_or_else(|| format!("{name} is missing"))?;
        decoded[at].clone().unwrap_or_else(|| Err(format!("{name} could not be read")))
    })
}

/// Puts every pack of these folders on the engine's shelf. What comes back is one line for each pack that could
/// not be offered, for whoever wants to say so.
pub fn offer_all(places: &[PathBuf]) -> Vec<String> {
    let mut wrong = Vec::new();
    for place in places {
        // Ready-made sounds for the packs of this folder.
        let ready = place.join("presets.json");
        if ready.is_file() {
            match std::fs::read_to_string(&ready).map_err(|e| e.to_string()).and_then(|json| serde_json::from_str::<Vec<vodkadaw_engine::Preset>>(&json).map_err(|e| e.to_string())) {
                Ok(list) => pack::offer_presets(list),
                Err(why) => wrong.push(format!("{}: {why}", ready.display())),
            }
        }
        let mut packs = Vec::new();
        found(place, DEPTH, &mut packs);
        for path in packs {
            match describe(&path) {
                Ok(info) => {
                    let from = path.clone();
                    pack::offer(info, Box::new(move || read(&from)));
                }
                Err(why) => wrong.push(format!("{}: {why}", path.display())),
            }
        }
    }
    wrong
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::decode::tests::tone_wav;

    fn pack_json(id: &str) -> String {
        format!(r#"{{"format":1,"id":"{id}","name":{{"es":"Tono","en":"Tone"}},"group":"strings","by":"A test","licence":"CC0-1.0","zones":[{{"file":"a.wav","root":57}},{{"file":"b.wav","root":69,"loopStart":4800,"loopEnd":24000}}]}}"#)
    }

    #[test]
    fn the_tools_find_the_data_folder_of_the_window() {
        let env = |pairs: &'static [(&'static str, &'static str)]| move |name: &str| pairs.iter().find(|(k, _)| *k == name).map(|(_, v)| PathBuf::from(v));
        assert_eq!(data_from(env(&[("APPDATA", "C:/Users/a/AppData/Roaming")]), "windows"), Some(PathBuf::from("C:/Users/a/AppData/Roaming").join("app.vodkadaw.studio")));
        assert_eq!(data_from(env(&[("HOME", "/Users/a")]), "macos"), Some(PathBuf::from("/Users/a/Library/Application Support/app.vodkadaw.studio")));
        assert_eq!(data_from(env(&[("HOME", "/home/a")]), "linux"), Some(PathBuf::from("/home/a/.local/share/app.vodkadaw.studio")));
        assert_eq!(data_from(env(&[("HOME", "/home/a"), ("XDG_DATA_HOME", "/data")]), "linux"), Some(PathBuf::from("/data/app.vodkadaw.studio")));
        assert_eq!(data_from(env(&[]), "windows"), None);
        // The same name as the window's own configuration.
        let brand: serde_json::Value = serde_json::from_str(include_str!("../../brand.json")).expect("brand.json reads");
        assert_eq!(brand["id"], IDENTIFIER);
    }

    #[test]
    fn a_pack_cannot_take_more_than_it_may_whatever_it_says_about_itself() {
        let root = std::env::temp_dir().join(format!("vodkadaw-packs-limits-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("big-json")).expect("a folder");
        // A description of two megabytes is not read into memory.
        std::fs::write(root.join("big-json").join("pack.json"), vec![b' '; 2 * 1024 * 1024]).expect("writes");
        assert!(describe(&root.join("big-json")).expect_err("too large").contains("larger than 1 MB"));
        // A zip whose entry unpacks to far more than it weighs: the bytes are counted as they come out.
        let path = root.join("bomb.vodkapack");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).expect("a file"));
        let packed = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        use std::io::Write;
        zip.start_file("pack.json", packed).expect("starts");
        zip.write_all(&vec![b' '; 8 * 1024 * 1024]).expect("writes");
        zip.finish().expect("closes");
        assert!(std::fs::metadata(&path).expect("is there").len() < 100_000);
        assert!(describe(&path).expect_err("too large").contains("larger than 1 MB"));
        assert!(read_within(&[0u8; 100][..], 99, "x").is_err() && read_within(&[0u8; 100][..], 100, "x").is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_folder_two_levels_down_and_a_zipped_pack_are_both_found_and_read_when_asked() {
        let root = std::env::temp_dir().join(format!("vodkadaw-packs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = root.join("strings").join("desk-test-folder");
        std::fs::create_dir_all(&folder).expect("a folder");
        std::fs::write(folder.join("pack.json"), pack_json("desk-test-folder")).expect("writes");
        std::fs::write(folder.join("a.wav"), tone_wav(48_000, 1, 1.0)).expect("writes");
        std::fs::write(folder.join("b.wav"), tone_wav(44_100, 2, 1.0)).expect("writes");
        // The same pack as one file.
        std::fs::write(root.join("presets.json"), r#"[{"id":"pack.desk-test-folder.soft","kind":"multi","name":{"es":"Tono suave","en":"Soft tone"},"tags":["soft"],"group":"strings","pack":"desk-test-folder","params":{"attack":0.2}},{"id":"pack.nowhere.soft","kind":"multi","name":{"es":"Nada","en":"Nothing"},"tags":[],"group":"strings","pack":"nowhere","params":{}}]"#).expect("writes");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(root.join("one.vodkapack")).expect("a file"));
        let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for (name, bytes) in [("pack.json", pack_json("desk-test-zip").into_bytes()), ("a.wav", tone_wav(48_000, 1, 1.0)), ("b.wav", tone_wav(44_100, 2, 1.0))] {
            use std::io::Write;
            zip.start_file(name, stored).expect("starts");
            zip.write_all(&bytes).expect("writes");
        }
        zip.finish().expect("closes");
        // And one that is broken: it is named, and the others are still offered.
        std::fs::create_dir_all(root.join("broken")).expect("a folder");
        std::fs::write(root.join("broken").join("pack.json"), "{").expect("writes");

        let wrong = offer_all(&[root.clone()]);
        assert_eq!(wrong.len(), 1, "{wrong:?}");
        assert!(wrong[0].contains("broken"));
        let presets = vodkadaw_engine::catalog().presets;
        for id in ["desk-test-folder", "desk-test-zip"] {
            let preset = presets.iter().find(|p| p.pack.as_deref() == Some(id)).unwrap_or_else(|| panic!("{id} is not in the catalog"));
            assert_eq!((preset.kind.as_str(), preset.group.as_str()), ("multi", "strings"));
            assert!(preset.credit.as_deref().is_some_and(|c| c.contains("CC0-1.0") && c.contains("A test")));
            let pack = pack::fetch(id).expect("reads when asked");
            assert_eq!(pack.zones.len(), 2);
            assert_eq!(pack.zones[1].sound.rate, 44_100);
            assert!(pack.zones[1].looped.is_some());
            // Heard through the same way as every other sound of the browser.
            let heard = crate::ask::hear_preset(48_000.0, &preset.id, 60).expect("plays");
            assert!(heard.peak() > 0.01, "{id} is silent: {}", heard.peak());
        }
        // The ready-made sound of a pack that is there is listed with the pack's credit; one for a pack that is not, is not.
        let soft = presets.iter().find(|p| p.id == "pack.desk-test-folder.soft").expect("the ready-made sound is listed");
        assert!(soft.credit.as_deref().is_some_and(|c| c.contains("CC0-1.0")) && soft.params.get("attack") == Some(&0.2));
        assert!(!presets.iter().any(|p| p.id == "pack.nowhere.soft"));
        // A pack nobody uses gives its memory back, and comes again when asked for.
        assert!(pack::in_memory().iter().any(|(id, bytes)| id == "desk-test-zip" && *bytes > 100_000));
        pack::release_unused(std::time::Duration::ZERO);
        assert!(!pack::in_memory().iter().any(|(id, _)| id.starts_with("desk-test")), "{:?}", pack::in_memory());
        assert_eq!(pack::fetch("desk-test-zip").expect("reads again").zones.len(), 2);
        // A sound that is gone is said by name when the pack is asked for, not at the start.
        std::fs::remove_file(folder.join("b.wav")).expect("removes");
        pack::remove("desk-test-folder");
        assert!(offer_all(&[root.clone()]).len() == 1);
        let why = pack::fetch("desk-test-folder").expect_err("cannot be read");
        assert!(why.contains("b.wav"), "{why}");
        pack::remove("desk-test-folder");
        pack::remove("desk-test-zip");
        let _ = std::fs::remove_dir_all(&root);
    }
}
