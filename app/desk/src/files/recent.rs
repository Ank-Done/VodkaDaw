//! Lists of projects for the start of the program: the ones the person had open lately, and the demos.
use crate::home::{Home, write_whole};
use serde::{Deserialize, Serialize};
use std::path::Path;

const KEPT: usize = 12;

/// `FileEntry` of bridge.ts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub name: String,
    pub path: String,
    /// Milliseconds since 1970.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bpm: Option<f64>,
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn changed_ms(path: &Path) -> Option<u64> {
    let at = std::fs::metadata(path).ok()?.modified().ok()?;
    Some(at.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64)
}

/// The recent projects that still exist, newest first.
pub fn recent(home: &Home) -> Vec<Entry> {
    let all: Vec<Entry> = std::fs::read(home.file("recent.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    all.into_iter().filter(|e| Path::new(&e.path).is_file()).take(KEPT).collect()
}

/// Puts a project that was opened or saved at the top of the list.
pub fn remember(home: &Home, path: &Path, name: &str, bpm: Option<f64>) {
    let text = path.to_string_lossy().into_owned();
    let same = crate::home::key(path);
    let mut all = recent(home);
    all.retain(|e| crate::home::key(Path::new(&e.path)) != same);
    let name = if name.trim().is_empty() { path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() } else { name.to_string() };
    all.insert(0, Entry { name, path: text, date: Some(now_ms()), bpm });
    all.truncate(KEPT);
    write_whole(&home.file("recent.json"), &serde_json::to_vec_pretty(&all).unwrap_or_default());
}

/// The projects that come with the program, by name.
pub fn demos(home: &Home) -> Vec<Entry> {
    let Some(folder) = &home.demos else { return Vec::new() };
    let mut all: Vec<Entry> = std::fs::read_dir(folder)
        .map(|list| {
            list.flatten()
                .map(|e| e.path())
                .filter(|p| crate::home::is_project(p))
                .take(200)
                .filter_map(|path| {
                    let project = super::project::peek(&path)?;
                    let name = project["name"].as_str().filter(|n| !n.is_empty()).map(str::to_string).or_else(|| Some(path.file_stem()?.to_string_lossy().into_owned()))?;
                    Some(Entry { name, date: changed_ms(&path), bpm: project["bpm"].as_f64(), path: path.to_string_lossy().into_owned() })
                })
                .collect()
        })
        .unwrap_or_default();
    all.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_project_is_first_and_gone_files_drop_out() {
        let data = std::env::temp_dir().join(format!("vodkadaw-recent-{}", std::process::id()));
        std::fs::create_dir_all(&data).expect("folder");
        let home = Home { data: data.clone(), music: None, documents: None, demos: None, games: Vec::new(), contained: true };
        let (a, b) = (data.join("a.vodka"), data.join("b.vodka"));
        std::fs::write(&a, b"x").expect("file");
        std::fs::write(&b, b"x").expect("file");
        remember(&home, &a, "A", Some(120.0));
        remember(&home, &b, "", None);
        remember(&home, &a, "A again", Some(90.0));
        let list = recent(&home);
        assert_eq!(list.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["A again", "b"]);
        assert_eq!(list[0].bpm, Some(90.0));
        std::fs::remove_file(&a).expect("removed");
        assert_eq!(recent(&home).len(), 1);
        assert!(demos(&home).is_empty());
        let _ = std::fs::remove_dir_all(&data);
    }
}
