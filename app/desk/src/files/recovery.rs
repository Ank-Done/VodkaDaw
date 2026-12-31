//! Copies of unsaved work, for the one case that the program dies: a crash, a power cut, a full disk.
//! One a minute while something changed, ten at most, in the program's own data folder. Saving removes them, and so
//! does a session that ends in order; only a session that died with unsaved work leaves them, and then the next
//! start offers the newest.
use super::recent::now_ms;
use super::store::Store;
use crate::home::{Home, write_whole};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;

pub const KEPT: usize = 10;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Copy {
    /// Milliseconds since 1970.
    pub at: u64,
    /// The file the project was saved in, if it ever was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    pub project: Value,
}

pub struct Recovery {
    folder: PathBuf,
    /// Sounds already written for this session, so each goes to the disk once: by number, and which sound it
    /// was. The number alone says too little, because another project that is opened counts its sounds from 1
    /// again. A weak hold: it keeps no sound of a project that is gone in memory, and it can never be taken for a
    /// newer sound that happens to lie at the same address.
    written: std::collections::HashMap<u32, std::sync::Weak<Vec<u8>>>,
}

/// Opens the folder of copies. The second value is what an earlier session left behind without ending in order,
/// newest copy first in time; `None` after a normal end.
pub fn open(home: &Home) -> (Recovery, Option<Copy>) {
    let folder = home.file("recovery");
    let marker = folder.join("running");
    let crashed = marker.is_file();
    let mut found = None;
    if crashed {
        found = copies(&folder).into_iter().rev().find_map(|file| serde_json::from_slice::<Copy>(&std::fs::read(file).ok()?).ok());
    } else {
        // Nothing to offer: whatever lies here is from a session that ended in order but could not clean up.
        let _ = std::fs::remove_dir_all(&folder);
    }
    let _ = std::fs::create_dir_all(folder.join("samples"));
    let _ = std::fs::write(&marker, format!("{}", now_ms()));
    (Recovery { folder, written: Default::default() }, found)
}

/// The copies on the disk, oldest first. Their names are their time, with leading zeros, so names sort by time.
fn copies(folder: &std::path::Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(folder).map(|list| list.flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("copy-")) && p.extension().is_some_and(|e| e == "json")).collect()).unwrap_or_default();
    all.sort();
    all
}

impl Recovery {
    /// Writes one copy and drops the oldest beyond ten. True when it is on the disk.
    pub fn keep(&mut self, project: &Value, path: Option<&str>, store: &Store) -> bool {
        // The sounds first: a copy must never name a sound that is not there.
        for sample in project["samples"].as_array().map(Vec::as_slice).unwrap_or_default() {
            let Some(id) = sample["id"].as_u64().and_then(|id| u32::try_from(id).ok()) else { continue };
            let Some(kept) = store.get(id).filter(|_| !self.holds(id, store)) else { continue };
            if write_whole(&self.sound_file(id), &kept.bytes) {
                self.written.insert(id, std::sync::Arc::downgrade(&kept.bytes));
            }
        }
        let copy = Copy { at: now_ms(), path: path.map(str::to_string), project: project.clone() };
        let Ok(bytes) = serde_json::to_vec(&copy) else { return false };
        let done = write_whole(&self.folder.join(format!("copy-{:020}.json", copy.at)), &bytes);
        let all = copies(&self.folder);
        for old in all.iter().take(all.len().saturating_sub(KEPT)) {
            let _ = std::fs::remove_file(old);
        }
        done
    }

    /// True when the sound the project has under this number now is on the disk for the copies of this sitting.
    pub fn holds(&self, id: u32, store: &Store) -> bool {
        match (self.written.get(&id), store.get(id)) {
            (Some(written), Some(kept)) => std::sync::Weak::ptr_eq(written, &std::sync::Arc::downgrade(&kept.bytes)),
            _ => false,
        }
    }

    /// Another project came in: its sounds have the numbers of the old ones. The copies of the old project go,
    /// because the files of their sounds are about to be written over, and nothing counts as written.
    pub fn replaced(&mut self) {
        self.forget();
        self.written.clear();
    }

    fn sound_file(&self, id: u32) -> PathBuf {
        self.folder.join("samples").join(format!("{id}.bin"))
    }

    /// Puts the sounds of a copy from an earlier session back into memory. They stay on the disk for the copies
    /// of this session.
    pub fn bring_back(&mut self, copy: &Copy, store: &mut Store) {
        for sample in copy.project["samples"].as_array().map(Vec::as_slice).unwrap_or_default() {
            let (Some(id), Some(file)) = (sample["id"].as_u64().and_then(|id| u32::try_from(id).ok()), sample["file"].as_str()) else { continue };
            let Ok(bytes) = std::fs::read(self.sound_file(id)) else { continue };
            if bytes.len() as u64 <= super::decode::MAX_FILE_BYTES && store.put(id, sample["name"].as_str().unwrap_or(file), file, bytes).is_ok() {
                if let Some(kept) = store.get(id) {
                    self.written.insert(id, std::sync::Arc::downgrade(&kept.bytes));
                }
            }
        }
    }

    /// The work is saved: the copies are older than the file now and go. The sitting itself goes on.
    pub fn forget(&self) {
        for copy in copies(&self.folder) {
            let _ = std::fs::remove_file(copy);
        }
    }

    /// The session ends in order: nothing is offered next time.
    pub fn end(&self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }

    pub fn count(&self) -> usize {
        copies(&self.folder).len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::decode::tests::tone_wav;

    #[test]
    fn copies_are_offered_after_a_crash_and_only_then() {
        let data = std::env::temp_dir().join(format!("vodkadaw-recovery-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).expect("folder");
        let home = Home { data: data.clone(), music: None, documents: None, demos: None, games: Vec::new(), contained: true };
        std::fs::write(data.join("hit.wav"), tone_wav(48_000, 1, 0.1)).expect("file");

        // A first session works, keeps copies and ends in order.
        let (mut first, offered) = open(&home);
        assert!(offered.is_none());
        let mut store = Store::default();
        let sound = store.add_file(&data.join("hit.wav")).expect("sound");
        let project = serde_json::json!({ "name": "Work", "samples": [sound.sample] });
        assert!(first.keep(&project, Some("C:/songs/work.vodka"), &store));
        first.end();
        let (mut second, offered) = open(&home);
        assert!(offered.is_none(), "a session that ended in order leaves nothing to offer");

        // The second one dies: it keeps more than ten copies and never calls `end`.
        for i in 0..13 {
            std::thread::sleep(std::time::Duration::from_millis(2));
            assert!(second.keep(&serde_json::json!({ "name": format!("Work {i}"), "samples": [sound.sample] }), None, &store));
        }
        assert_eq!(second.count(), KEPT);
        drop(second);
        let (mut third, offered) = open(&home);
        let copy = offered.expect("the crash left work behind");
        assert_eq!(copy.project["name"], "Work 12", "the newest copy");
        let mut fresh = Store::default();
        third.bring_back(&copy, &mut fresh);
        assert_eq!(fresh.get(sound.sample.id).expect("its sound came back").sound.frames(), sound.sound.frames());
        third.end();
        assert!(open(&home).1.is_none());
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn saved_work_is_not_offered_after_a_crash() {
        let data = std::env::temp_dir().join(format!("vodkadaw-recovery-saved-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let home = Home { data: data.clone(), music: None, documents: None, demos: None, games: Vec::new(), contained: true };
        let store = Store::default();
        let (mut first, _) = open(&home);
        assert!(first.keep(&serde_json::json!({ "name": "Before the save" }), Some("C:/songs/work.vodka"), &store));
        // The person saves, and then the power goes.
        first.forget();
        assert_eq!(first.count(), 0);
        drop(first);
        let (mut second, offered) = open(&home);
        assert!(offered.is_none(), "the file on the disk is newer than any copy: nothing to offer");
        // Work after a save is kept as before.
        assert!(second.keep(&serde_json::json!({ "name": "After the save" }), None, &store));
        second.forget();
        assert!(second.keep(&serde_json::json!({ "name": "Changed again" }), None, &store));
        drop(second);
        assert_eq!(open(&home).1.expect("unsaved work").project["name"], "Changed again");
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_sound_of_another_project_with_the_same_number_is_written_anew() {
        let data = std::env::temp_dir().join(format!("vodkadaw-recovery-numbers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).expect("folder");
        let home = Home { data: data.clone(), music: None, documents: None, demos: None, games: Vec::new(), contained: true };
        let (mut recovery, _) = open(&home);
        let voice = |hz: f32| vodkadaw_engine::Sound::new(48_000, 1, (0..4800).map(|i| (i as f32 * hz / 48_000.0 * std::f32::consts::TAU).sin() * 0.5).collect());

        // A take in the first song is sound 1, and a copy holds it.
        let mut first = Store::default();
        let one = first.add_sound("Voice 1", &voice(220.0)).expect("sound");
        assert!(!recovery.holds(one.sample.id, &first));
        assert!(recovery.keep(&serde_json::json!({ "samples": [one.sample] }), None, &first));
        assert!(recovery.holds(one.sample.id, &first));

        // Another project is opened: it counts its sounds from 1 again. A take in it is sound 1 too.
        let mut second = Store::default();
        let other = second.add_sound("Voice 1", &voice(330.0)).expect("sound");
        assert_eq!(other.sample.id, one.sample.id);
        assert_ne!(other.bytes, one.bytes);
        assert!(!recovery.holds(other.sample.id, &second), "this voice is on no disk yet: its own file must stay");
        assert!(recovery.keep(&serde_json::json!({ "samples": [other.sample] }), None, &second));
        assert!(recovery.holds(other.sample.id, &second));
        let on_disk = std::fs::read(recovery.sound_file(other.sample.id)).expect("the sound of the copy");
        assert!(on_disk == *other.bytes, "the copy holds the voice of the song it is a copy of");

        // With the store the copies of the old project go, and nothing counts as written.
        recovery.replaced();
        assert!(recovery.count() == 0 && !recovery.holds(other.sample.id, &second));
        recovery.end();
        let _ = std::fs::remove_dir_all(&data);
    }
}
