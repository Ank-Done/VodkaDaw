//! Where the program keeps its own things, and which files of the person it may touch.
//!
//! The screens are our own pages, but a path is still only a string that came over a bridge. So a path is used
//! only when the person chose it in a file question of the system, when it lies in a folder they opened or in
//! their Music folder, or when the program itself listed it (recent files, demos, the file it was started with).
use crate::say::{Said, say};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The ending of a project file. The same word stands in `app/brand.json` for the installer.
pub const PROJECT_ENDING: &str = "vodka";
/// The ending of the time when the program was called Redoble. Such files open as before and are saved under the
/// name they have; a new file never gets it.
pub const OLD_PROJECT_ENDING: &str = "redoble";
/// The data folder of that time, beside the one of today.
pub const OLD_ID: &str = "app.redoble.studio";

/// Whether a file's ending is one of a project, whatever its case.
pub fn is_project(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(PROJECT_ENDING) || e.eq_ignore_ascii_case(OLD_PROJECT_ENDING))
}

/// The folder the program kept its things in under its old name becomes the folder of today: settings, recent
/// files and recovery copies come along. Only when today's folder does not exist yet, so nothing is ever written
/// over. True when it was moved.
pub fn take_over(today: &Path, before: &Path) -> bool {
    !today.exists() && before.is_dir() && std::fs::rename(before, today).is_ok()
}

pub struct Home {
    /// Settings, recent files, recovery copies. The uninstaller offers to remove exactly this folder.
    pub data: PathBuf,
    /// The person's Music folder: where the browser of sounds starts.
    pub music: Option<PathBuf>,
    pub documents: Option<PathBuf>,
    /// The projects that come with the program.
    pub demos: Option<PathBuf>,
    /// The data folders of the games that may be installed, by the identifiers in their `brand.json`.
    pub games: Vec<PathBuf>,
    /// A rehearsal in a folder of its own: no question of the system is ever opened.
    pub contained: bool,
}

impl Home {
    pub fn file(&self, name: &str) -> PathBuf {
        self.data.join(name)
    }
}

/// What is remembered between starts. Field names as the screens read them (`Settings` in bridge.ts).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buffer: Option<u32>,
    /// Folders the person opened for the browser of sounds.
    pub folders: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub games_folder: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub midi: Option<String>,
    /// The folder of the singing program, when the person chose one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub singer_folder: Option<String>,
}

impl Settings {
    pub fn read(home: &Home) -> Settings {
        std::fs::read(home.file("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    pub fn write(&self, home: &Home) {
        write_whole(&home.file("settings.json"), &serde_json::to_vec_pretty(self).unwrap_or_default());
    }
}

/// Writes beside the file and swaps: a crash in the middle leaves the old file, never half a new one.
pub fn write_whole(file: &Path, bytes: &[u8]) -> bool {
    let part = file.with_extension(format!("part-{}", std::process::id()));
    let done = std::fs::write(&part, bytes).and_then(|()| std::fs::rename(&part, file)).is_ok();
    if !done {
        let _ = std::fs::remove_file(&part);
    }
    done
}

/// As `write_whole`, for a file with a secret in it: where the system knows owners (macOS, Linux), nobody but the
/// owner may read it, from the moment it exists. On Windows the data folder of the user is closed to others already.
pub fn write_private(file: &Path, bytes: &[u8]) -> bool {
    let part = file.with_extension(format!("part-{}", std::process::id()));
    let _ = std::fs::remove_file(&part);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let done = options.open(&part).and_then(|mut f| std::io::Write::write_all(&mut f, bytes)).and_then(|()| std::fs::rename(&part, file)).is_ok();
    if !done {
        let _ = std::fs::remove_file(&part);
    }
    done
}

/// One spelling for one file: whole path, links followed, and on Windows without regard to capitals.
pub fn key(path: &Path) -> String {
    let path = &std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let whole = std::fs::canonicalize(path).ok().or_else(|| {
        // A file that is not there yet (save as), perhaps in a folder that is not there yet either: the nearest folder
        // that exists decides, so that a short name of Windows (RUNNER~1) and the long one give the same key.
        let mut rest = vec![path.file_name()?];
        let mut folder = path.parent()?;
        loop {
            if let Ok(real) = std::fs::canonicalize(folder) {
                return Some(rest.iter().rev().fold(real, |whole, name| whole.join(name)));
            }
            rest.push(folder.file_name()?);
            folder = folder.parent()?;
        }
    });
    let text = whole.unwrap_or_else(|| path.clone()).to_string_lossy().replace('/', "\\");
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text).to_string();
    if cfg!(windows) { text.to_lowercase() } else { text.replace('\\', "/") }
}

#[derive(Default)]
struct Allowed {
    read: HashSet<String>,
    write: HashSet<String>,
    /// Folders whose content may be read: Music, folders the person opened, the demos.
    roots: Vec<String>,
    /// Folders the person chose for stems.
    write_roots: Vec<String>,
}

/// The paths the screens may name.
#[derive(Default)]
pub struct Grants(Mutex<Allowed>);

fn under(root: &str, path: &str) -> bool {
    path.strip_prefix(root).is_some_and(|rest| rest.is_empty() || rest.starts_with(['\\', '/']) || root.ends_with(['\\', '/']))
}

impl Grants {
    fn with<T>(&self, f: impl FnOnce(&mut Allowed) -> T) -> T {
        let mut all = self.0.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut all)
    }
    pub fn read(&self, path: &Path) {
        self.with(|a| a.read.insert(key(path)));
    }
    /// The person chose this place to write to, or opened this project and may save it again.
    pub fn write(&self, path: &Path) {
        self.with(|a| {
            a.read.insert(key(path));
            a.write.insert(key(path))
        });
    }
    /// Takes back what `write` gave: the thing it was given for did not happen.
    pub fn forget(&self, path: &Path) {
        let k = key(path);
        self.with(|a| {
            a.read.remove(&k);
            a.write.remove(&k)
        });
    }
    pub fn root(&self, folder: &Path) {
        let k = key(folder);
        self.with(|a| if !a.roots.contains(&k) { a.roots.push(k) });
    }
    pub fn forget_root(&self, folder: &Path) {
        let k = key(folder);
        self.with(|a| a.roots.retain(|r| *r != k));
    }
    pub fn write_root(&self, folder: &Path) {
        let k = key(folder);
        self.with(|a| if !a.write_roots.contains(&k) { a.write_roots.push(k) });
    }
    pub fn roots(&self) -> Vec<String> {
        self.with(|a| a.roots.clone())
    }
    pub fn may_read(&self, path: &Path) -> Said<()> {
        let k = key(path);
        if self.with(|a| a.read.contains(&k) || a.roots.iter().any(|r| under(r, &k))) { Ok(()) } else { Err(not_allowed()) }
    }
    pub fn may_write(&self, path: &Path) -> Said<()> {
        let k = key(path);
        if self.with(|a| a.write.contains(&k) || a.write_roots.iter().any(|r| under(r, &k))) { Ok(()) } else { Err(not_allowed()) }
    }
}

fn not_allowed() -> String {
    say("El programa solo toca archivos y carpetas que tú elegiste. Elige este lugar otra vez.", "The program only touches files and folders you chose. Please choose this place again.")
}

/// A path as the screens send it: whole, and nothing strange in it.
pub fn path_from_page(text: &str) -> Said<PathBuf> {
    let path = PathBuf::from(text);
    if text.is_empty() || text.len() > 2048 || text.contains('\0') || !path.is_absolute() {
        return Err(say("Esta no es la ruta de un archivo.", "This is not the path of a file."));
    }
    Ok(path)
}

/// A name that is safe as the name of a file on every system.
pub fn file_name(wish: &str, fallback: &str) -> String {
    let clean: String = wish.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { ' ' } else { c }).collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean = clean.trim_matches(['.', ' ']).chars().take(80).collect::<String>();
    let reserved = ["con", "prn", "aux", "nul"].contains(&clean.to_lowercase().as_str()) || (clean.len() == 4 && clean.get(..3).is_some_and(|start| ["com", "lpt"].contains(&start.to_lowercase().as_str())) && clean.as_bytes()[3].is_ascii_digit());
    if clean.is_empty() || reserved { fallback.to_string() } else { clean }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn a_folder_that_is_not_there_yet_has_one_key_in_every_spelling() {
        let folder = std::env::temp_dir().join(format!("VodkaDaw-long-folder-name-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("folder");
        let short = std::process::Command::new("cmd").args(["/d", "/c", "for %I in (.) do @echo %~sI"]).current_dir(&folder).output().expect("short name");
        let short = std::path::PathBuf::from(String::from_utf8_lossy(&short.stdout).trim());
        for tail in ["song.vodka", "new\\song.vodka", "new\\deeper\\song.vodka"] {
            assert_eq!(super::key(&short.join(tail)), super::key(&folder.join(tail)), "{} and {}", short.display(), folder.display());
        }
        let out = folder.join("new\\..\\..\\song.vodka");
        assert!(!super::key(&out).starts_with(&super::key(&folder)), "a way out through a folder that is not there");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_old_name_still_opens_and_its_folder_comes_along() {
        assert!(is_project(Path::new("a/song.vodka")) && is_project(Path::new("a/Old.REDOBLE")));
        assert!(!is_project(Path::new("a/song.wav")) && !is_project(Path::new("a/vodka")));
        let base = std::env::temp_dir().join(format!("vodkadaw-takeover-{}", std::process::id()));
        let (before, today) = (base.join(OLD_ID), base.join("app.vodkadaw.studio"));
        std::fs::create_dir_all(&before).expect("folder");
        std::fs::write(before.join("settings.json"), b"{}").expect("file");
        assert!(take_over(&today, &before));
        assert!(today.join("settings.json").is_file() && !before.exists());
        // A second start finds nothing to move; and what is there today is never written over.
        assert!(!take_over(&today, &before));
        std::fs::create_dir_all(&before).expect("folder");
        assert!(!take_over(&today, &before));
        assert!(before.is_dir());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn only_chosen_files_and_opened_folders_are_touched() {
        crate::say::set_language("en");
        let base = std::env::temp_dir().join(format!("vodkadaw-grants-{}", std::process::id()));
        let (music, other) = (base.join("Music"), base.join("Other"));
        std::fs::create_dir_all(music.join("kit")).expect("folder");
        std::fs::create_dir_all(&other).expect("folder");
        std::fs::write(music.join("kit").join("kick.wav"), b"x").expect("file");
        std::fs::write(other.join("secret.txt"), b"x").expect("file");
        let grants = Grants::default();
        grants.root(&music);
        assert!(grants.may_read(&music.join("kit").join("kick.wav")).is_ok());
        assert!(grants.may_read(&music.join("KIT").join("Kick.wav")).is_ok() || !cfg!(windows));
        assert!(grants.may_read(&other.join("secret.txt")).is_err());
        assert!(grants.may_read(&music.join("..").join("Other").join("secret.txt")).is_err(), "a way around through ..");
        assert!(grants.may_read(&base.join("Music2")).is_err(), "a folder that only starts with the same letters");
        // A file named for one thing that then did not happen is not kept.
        let named = other.join("named.vodka");
        grants.write(&named);
        assert!(grants.may_write(&named).is_ok() && grants.may_read(&named).is_ok());
        grants.forget(&named);
        assert!(grants.may_write(&named).is_err() && grants.may_read(&named).is_err());
        assert!(grants.may_write(&music.join("kit").join("kick.wav")).is_err(), "reading is not writing");
        let song = other.join("song.vodka");
        grants.write(&song);
        assert!(grants.may_write(&song).is_ok() && grants.may_read(&song).is_ok());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn names_of_files_are_made_safe() {
        assert_eq!(file_name("  My: song?  ", "x"), "My song");
        assert_eq!(file_name("..", "Untitled"), "Untitled");
        assert_eq!(file_name("COM1", "Untitled"), "Untitled");
        assert_eq!(file_name("a/b\\c", "x"), "a b c");
        assert_eq!(file_name("abñ", "x"), "abñ");
        assert!(path_from_page("relative/file.wav").is_err());
        assert!(path_from_page("").is_err());
    }
}
