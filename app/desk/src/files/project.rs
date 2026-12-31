//! The project file: a zip without compression with `project.json` and the sounds in `samples/`.
//! It may come from a stranger, so reading has limits and never writes anything to the disk; writing goes to a
//! file beside the old one first and swaps them at the end.
use super::store::Store;
use crate::say::{Said, say, say_with};
use vodkadaw_engine::model::Project;
use serde_json::Value;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const MAX_ENTRIES: usize = 4096;
const MAX_JSON: u64 = 32 * 1024 * 1024;
const MAX_SAMPLES: usize = 2000;
/// All sounds of one project together. They are held in memory, on a computer that may have 8 GB.
const MAX_ALL_SOUNDS: u64 = 1536 * 1024 * 1024;

fn not_a_project() -> String {
    say("Este archivo no es un proyecto de VodkaDaw, o está dañado.", "This file is not a VodkaDaw project, or it is damaged.")
}

fn read_entry<R: Read + std::io::Seek>(zip: &mut ZipArchive<R>, name: &str, limit: u64) -> Said<Vec<u8>> {
    let entry = zip.by_name(name).map_err(|_| not_a_project())?;
    if entry.size() > limit {
        return Err(say("El proyecto es demasiado grande para abrirlo.", "The project is too large to open."));
    }
    // The size in the list is only what the file claims. The reading itself stops at the limit.
    let mut bytes = Vec::with_capacity(entry.size().min(limit) as usize);
    entry.take(limit + 1).read_to_end(&mut bytes).map_err(|_| not_a_project())?;
    if bytes.len() as u64 > limit {
        return Err(say("El proyecto es demasiado grande para abrirlo.", "The project is too large to open."));
    }
    Ok(bytes)
}

/// A name like `samples/3.flac`: one plain file name in that one folder.
fn sample_path_ok(file: &str) -> bool {
    file.strip_prefix("samples/").is_some_and(|name| !name.is_empty() && name.len() <= 120 && !name.starts_with('.') && name.chars().all(|c| c.is_ascii_alphanumeric() || "._- ".contains(c)))
}

/// The `project.json` of a project file, without its sounds: for lists that show name and tempo.
pub fn peek(path: &Path) -> Option<Value> {
    let mut zip = ZipArchive::new(std::fs::File::open(path).ok()?).ok()?;
    serde_json::from_slice(&read_entry(&mut zip, "project.json", MAX_JSON).ok()?).ok()
}

/// Reads a project file. The sounds go into `store`; what comes back is the project as it stands in the file.
/// A sound that cannot be read is left out and named in the second value, the project still opens.
pub fn read(path: &Path, store: &mut Store) -> Said<(Value, Vec<String>)> {
    let file = std::fs::File::open(path).map_err(|e| say_with("No se pudo abrir el archivo.", "The file could not be opened.", e))?;
    read_from(std::io::BufReader::new(file), store)
}

/// The same for a project that is already in memory, as one dropped on the window is.
pub fn read_from<R: Read + std::io::Seek>(from: R, store: &mut Store) -> Said<(Value, Vec<String>)> {
    let mut zip = ZipArchive::new(from).map_err(|_| not_a_project())?;
    if zip.len() > MAX_ENTRIES {
        return Err(not_a_project());
    }
    let project: Value = serde_json::from_slice(&read_entry(&mut zip, "project.json", MAX_JSON)?).map_err(|_| not_a_project())?;
    if !project.is_object() {
        return Err(not_a_project());
    }
    let mut fresh = Store::default();
    let (mut missing, mut total) = (Vec::new(), 0u64);
    for sample in project["samples"].as_array().map(Vec::as_slice).unwrap_or_default().iter().take(MAX_SAMPLES) {
        let (Some(id), Some(file)) = (sample["id"].as_u64().and_then(|id| u32::try_from(id).ok()), sample["file"].as_str()) else { continue };
        let name = sample["name"].as_str().unwrap_or(file);
        if !sample_path_ok(file) {
            missing.push(name.to_string());
            continue;
        }
        let loaded = read_entry(&mut zip, file, super::decode::MAX_FILE_BYTES).and_then(|bytes| {
            total += bytes.len() as u64;
            if total > MAX_ALL_SOUNDS {
                return Err(say("El proyecto es demasiado grande para abrirlo.", "The project is too large to open."));
            }
            fresh.put(id, name, file, bytes)
        });
        if loaded.is_err() {
            if total > MAX_ALL_SOUNDS {
                return loaded.map(|()| (Value::Null, Vec::new()));
            }
            missing.push(name.to_string());
        }
    }
    *store = fresh;
    Ok((project, missing))
}

/// `name.vodka`, whatever ending was typed.
pub fn with_ending(mut path: PathBuf, ending: &str) -> PathBuf {
    let has = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
    // A project of the old name keeps its file: it is written where it was opened.
    let old_project = ending == crate::home::PROJECT_ENDING && has.as_deref() == Some(crate::home::OLD_PROJECT_ENDING);
    if has.as_deref() != Some(ending) && !old_project {
        path.as_mut_os_string().push(format!(".{ending}"));
    }
    path
}

/// Writes the project and the sounds it names. The old file stays whole until the new one is complete.
pub fn write(path: &Path, project: &Project, store: &Store) -> Said<()> {
    let cannot = |e: &dyn std::fmt::Display| say_with("No se pudo guardar el proyecto. El archivo anterior sigue intacto.", "The project could not be saved. The file from before is untouched.", e);
    let json = serde_json::to_vec_pretty(project).map_err(|e| cannot(&e))?;
    let part = path.with_extension(format!("{}.part-{}", crate::home::PROJECT_ENDING, std::process::id()));
    let written = (|| -> Result<(), Box<dyn std::error::Error>> {
        let mut zip = ZipWriter::new(std::io::BufWriter::new(std::fs::File::create(&part)?));
        // No compression: FLAC and MP3 do not get smaller, and a stored file can be read by any tool.
        let plain = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        zip.start_file("project.json", plain)?;
        zip.write_all(&json)?;
        for sample in &project.samples {
            // A sound the project names but the program does not hold (it could not be read when the project was
            // opened) cannot be written. The project is saved without it rather than not at all.
            let Some(kept) = store.get(sample.id).filter(|_| sample_path_ok(&sample.file)) else { continue };
            zip.start_file(sample.file.as_str(), plain.large_file(kept.bytes.len() > 3_000_000_000))?;
            zip.write_all(&kept.bytes)?;
        }
        let file = zip.finish()?.into_inner().map_err(|e| e.into_error())?;
        // On the disk before the swap: a power cut must not leave a name that points at nothing.
        file.sync_all()?;
        Ok(())
    })();
    let swapped = written.and_then(|()| Ok(std::fs::rename(&part, path)?));
    if let Err(e) = swapped {
        let _ = std::fs::remove_file(&part);
        return Err(cannot(&e));
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::files::decode::tests::tone_wav;

    pub fn small_project() -> Project {
        serde_json::from_value(serde_json::json!({
            "format": 1, "name": "Prueba ñ", "bpm": 128.0, "beatsPerBar": 4,
            "channels": [{ "id": 1, "name": "Bombo", "color": "#ff8800", "instrument": { "kind": "drum" } }],
            "patterns": [{ "id": 1, "name": "A", "color": "#888888", "len": 3840, "parts": { "1": [{ "t": 0, "d": 240, "n": 60, "v": 0.8 }] } }],
            "playlist": { "lanes": [{ "name": "1" }], "clips": [{ "id": 1, "lane": 0, "at": 0, "len": 3840, "what": { "kind": "pattern", "pattern": 1 } }] },
            "mixer": [{ "id": 0, "name": "Master", "color": "#cccccc" }],
        }))
        .expect("a project")
    }

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("vodkadaw-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("folder");
        folder
    }

    #[test]
    fn a_project_comes_back_as_it_was_saved_with_its_sounds() {
        let dir = folder("project");
        std::fs::write(dir.join("hit.wav"), tone_wav(48_000, 1, 0.25)).expect("file");
        std::fs::write(dir.join("loop.ogg.mp3"), b"not really a sound").expect("file");
        let mut store = Store::default();
        let kept = store.add_file(&dir.join("hit.wav")).expect("sound");
        let mut project = small_project();
        project.samples.push(kept.sample.clone());
        let file = dir.join("song.vodka");
        std::fs::write(&file, b"the old file").expect("file");
        write(&file, &project, &store).expect("saved");
        assert!(std::fs::read_dir(&dir).expect("dir").flatten().all(|e| !e.file_name().to_string_lossy().contains("part-")), "nothing is left beside it");

        let mut again = Store::default();
        let (value, missing) = read(&file, &mut again).expect("opened");
        assert!(missing.is_empty());
        assert_eq!(serde_json::from_value::<Project>(value).expect("typed"), project);
        let back = again.get(kept.sample.id).expect("the sound is in the file");
        assert_eq!(back.sound.frames(), kept.sound.frames());
        assert_eq!(peek(&file).expect("peek")["bpm"], 128.0);
        // Any tool can read it: the entries are stored, not packed.
        let mut zip = ZipArchive::new(std::fs::File::open(&file).expect("file")).expect("zip");
        for i in 0..zip.len() {
            assert_eq!(zip.by_index(i).expect("entry").compression(), CompressionMethod::Stored);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn files_from_strangers_do_no_harm() {
        crate::say::set_language("en");
        let dir = folder("strange");
        let mut store = Store::default();
        let rubbish = dir.join("rubbish.vodka");
        std::fs::write(&rubbish, b"PK\x03\x04 this is no zip at all").expect("file");
        assert!(read(&rubbish, &mut store).is_err());
        assert!(read(&dir.join("missing.vodka"), &mut store).is_err());

        // A zip whose project names a sound outside its folder, and one that is not a sound.
        let evil = dir.join("evil.vodka");
        let mut zip = ZipWriter::new(std::fs::File::create(&evil).expect("file"));
        let plain = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        zip.start_file("project.json", plain).expect("entry");
        zip.write_all(br#"{"format":1,"name":"x","samples":[{"id":1,"name":"up","file":"../../up.wav"},{"id":2,"name":"abs","file":"C:/Windows/win.ini"},{"id":3,"name":"text","file":"samples/3.wav"},{"id":"no","file":7}]}"#).expect("json");
        zip.start_file("samples/3.wav", plain).expect("entry");
        zip.write_all(b"words, not a wave").expect("bytes");
        zip.finish().expect("zip");
        let (project, missing) = read(&evil, &mut store).expect("it still opens");
        assert_eq!(project["name"], "x");
        assert_eq!(missing, vec!["up", "abs", "text"]);
        assert!(store.bank().is_empty());

        let not_object = dir.join("list.vodka");
        let mut zip = ZipWriter::new(std::fs::File::create(&not_object).expect("file"));
        zip.start_file("project.json", plain).expect("entry");
        zip.write_all(b"[1,2,3]").expect("json");
        zip.finish().expect("zip");
        assert!(read(&not_object, &mut store).is_err());
        assert_eq!(with_ending(PathBuf::from("a/song"), "vodka"), PathBuf::from("a/song.vodka"));
        assert_eq!(with_ending(PathBuf::from("a/song.VODKA"), "vodka"), PathBuf::from("a/song.VODKA"));
        assert_eq!(with_ending(PathBuf::from("a/old.redoble"), "vodka"), PathBuf::from("a/old.redoble"), "a project of the old name is saved where it is");
        assert_eq!(with_ending(PathBuf::from("a/old.redoble"), "wav"), PathBuf::from("a/old.redoble.wav"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
