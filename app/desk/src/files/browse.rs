//! The browser of sounds: folders and sound files, only below the folders the person opened or their Music folder.
use super::decode;
use crate::home::Grants;
use crate::say::{Said, say_with};
use serde::Serialize;
use std::path::Path;

/// More than this in one folder is a folder nobody browses by hand.
const MOST: usize = 3000;

/// `BrowseEntry` of bridge.ts.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub dir: bool,
}

/// The top of the browser: the folders that may be read.
pub fn roots(grants: &Grants, shown: &[std::path::PathBuf]) -> Vec<Entry> {
    let allowed = grants.roots();
    shown
        .iter()
        .filter(|folder| folder.is_dir() && allowed.contains(&crate::home::key(folder)))
        .map(|folder| Entry { name: folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| folder.to_string_lossy().into_owned()), path: folder.to_string_lossy().into_owned(), dir: true })
        .collect()
}

/// What is in one folder: folders first, then sounds and projects, each by name. Hidden things are left out.
pub fn list(grants: &Grants, folder: &Path) -> Said<Vec<Entry>> {
    grants.may_read(folder)?;
    let read = std::fs::read_dir(folder).map_err(|e| say_with("No se pudo leer la carpeta.", "The folder could not be read.", e))?;
    let mut all: Vec<Entry> = read
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let kind = entry.file_type().ok()?;
            let path = entry.path();
            let wanted = !name.starts_with('.') && (kind.is_dir() || (kind.is_file() && (decode::is_sound(&path) || crate::home::is_project(&path))));
            wanted.then(|| Entry { name, path: path.to_string_lossy().into_owned(), dir: kind.is_dir() })
        })
        .take(MOST)
        .collect();
    all.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_browser_shows_folders_and_sounds_of_opened_folders_only() {
        let base = std::env::temp_dir().join(format!("vodkadaw-browse-{}", std::process::id()));
        std::fs::create_dir_all(base.join("Music").join("Drums")).expect("folder");
        std::fs::create_dir_all(base.join("Private")).expect("folder");
        for name in ["b.WAV", "a.mp3", "notes.txt", ".hidden.wav", "song.vodka", "old.redoble"] {
            std::fs::write(base.join("Music").join(name), b"x").expect("file");
        }
        let grants = Grants::default();
        grants.root(&base.join("Music"));
        let names: Vec<String> = list(&grants, &base.join("Music")).expect("list").into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["Drums", "a.mp3", "b.WAV", "old.redoble", "song.vodka"]);
        assert!(list(&grants, &base.join("Music").join("Drums")).expect("inside").is_empty());
        assert!(list(&grants, &base.join("Private")).is_err());
        assert!(list(&grants, &base).is_err(), "the folder above is not opened by opening one inside it");
        assert_eq!(roots(&grants, &[base.join("Music"), base.join("Private")]).len(), 1);
        let _ = std::fs::remove_dir_all(&base);
    }
}
