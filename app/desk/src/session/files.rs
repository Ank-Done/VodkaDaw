//! The commands of a sitting that read and write files: sounds, projects, the lists of the browser.
use super::*;

impl Session {
    /// Takes a sound file into the project. Answers with its entry for `project.samples` and its picture.
    pub fn add_sample(&self, path: &str) -> Said<Value> {
        let path = path_from_page(path)?;
        self.grants.may_read(&path)?;
        let kept = hold(&self.studio.store).add_file(&path)?;
        Ok(json!({ "sample": kept.sample, "peaks": peaks::base64_f32(&peaks::peaks(&kept.sound, PEAKS)) }))
    }

    /// The same for a sound that was dropped on the window: the page hands over the file's name and its bytes.
    pub fn add_sample_bytes(&self, name: &str, bytes: Vec<u8>) -> Said<Value> {
        let kept = hold(&self.studio.store).add_bytes(name, bytes)?;
        Ok(json!({ "sample": kept.sample, "peaks": peaks::base64_f32(&peaks::peaks(&kept.sound, PEAKS)) }))
    }

    pub fn peaks(&self, sample: u32, buckets: usize) -> Said<String> {
        let sound = hold(&self.studio.store).get(sample).map(|kept| kept.sound.clone()).ok_or_else(|| say("Este sonido no está en el proyecto.", "This sound is not in the project."))?;
        Ok(peaks::base64_f32(&peaks::peaks(&sound, buckets)))
    }

    /// Reads a project file. The same for a file of the person, a recent one and a demo.
    pub fn open_project(&self, path: &str) -> Said<Value> {
        let path = path_from_page(path)?;
        self.grants.may_read(&path)?;
        if let Some(gone) = gone(&path) {
            return Err(gone);
        }
        let mut fresh = crate::files::store::Store::default();
        let (project, missing) = project::read(&path, &mut fresh)?;
        self.mic.shelve();
        *hold(&self.studio.store) = fresh;
        // A demo is never written over: it opens without a place, and "save" asks for one.
        let demo = self.home.demos.as_ref().is_some_and(|folder| path.starts_with(folder));
        let shown = if demo { String::new() } else { path.to_string_lossy().into_owned() };
        hold(&self.work).opened((!demo).then(|| shown.clone()));
        if !demo {
            self.grants.write(&path);
            recent::remember(&self.home, &path, project["name"].as_str().unwrap_or_default(), project["bpm"].as_f64());
        }
        Ok(json!({ "project": project, "path": shown, "missing": missing }))
    }

    /// Opens a project that was dropped on the window. The page has only its bytes, so it opens without a place,
    /// as a demo does: the first "save" asks where, and the file that was dropped is never written over unasked.
    pub fn open_project_bytes(&self, bytes: Vec<u8>) -> Said<Value> {
        let mut fresh = crate::files::store::Store::default();
        let (project, missing) = project::read_from(std::io::Cursor::new(bytes), &mut fresh)?;
        self.mic.shelve();
        *hold(&self.studio.store) = fresh;
        hold(&self.work).opened(None);
        Ok(json!({ "project": project, "path": "", "missing": missing }))
    }

    pub fn save_project(&self, value: Value, path: &str) -> Said<String> {
        let path = project::with_ending(path_from_page(path)?, PROJECT_ENDING);
        self.grants.may_write(&path)?;
        let mark = fingerprint(&value);
        let typed = project_of(value)?;
        project::write(&path, &typed, &hold(&self.studio.store))?;
        let text = path.to_string_lossy().into_owned();
        hold(&self.work).saved_as(mark, Some(text.clone()));
        self.forget_copies();
        // The takes in this file are safe now: their own files can go.
        self.mic.safe(&|id| typed.samples.iter().any(|s| s.id == id));
        recent::remember(&self.home, &path, &typed.name, Some(typed.bpm));
        Ok(text)
    }

    /// The project as the window has it, with its sounds, written as a file of its own: for whoever listens from
    /// outside (Claude's link). Nothing counts as saved by it, and no list of recent files learns of it.
    pub fn snapshot(&self, value: Value, path: &Path) -> Said<()> {
        project::write(path, &project_of(value)?, &hold(&self.studio.store))
    }

    pub fn recent(&self) -> Vec<Entry> {
        let list = recent::recent(&self.home);
        // The person had these open before: they may be opened and saved again.
        for entry in &list {
            self.grants.write(Path::new(&entry.path));
        }
        list
    }

    pub fn demos(&self) -> Vec<Entry> {
        recent::demos(&self.home)
    }

    /// What is in a folder of the browser of sounds. `""` lists the folders it may show at all.
    pub fn browse(&self, folder: &str) -> Said<Vec<browse::Entry>> {
        if folder.is_empty() {
            let shown: Vec<PathBuf> = self.home.music.iter().cloned().chain(self.settings().folders.iter().map(PathBuf::from)).collect();
            return Ok(browse::roots(&self.grants, &shown));
        }
        browse::list(&self.grants, &path_from_page(folder)?)
    }

    /// The person took a folder out of the browser of sounds: it is not shown, remembered or read any more.
    pub fn forget_folder(&self, folder: &str) {
        self.change_settings(|s| s.folders.retain(|f| f != folder));
        self.grants.forget_root(Path::new(folder));
    }

    /// The person chose this place in a question of the system. `kind` is the kind of `ask_open`.
    pub fn chosen_to_open(&self, kind: &str, path: &Path) {
        match kind {
            "project" => self.grants.write(path),
            "sound" => self.grants.read(path),
            _ => {
                self.grants.root(path);
                let text = path.to_string_lossy().into_owned();
                self.change_settings(|s| {
                    if !s.folders.contains(&text) {
                        s.folders.push(text.clone());
                    }
                });
            }
        }
    }

    /// The person chose this place to write to. Stems go into a folder, everything else is one file.
    pub fn chosen_to_save(&self, stems: bool, path: &Path) {
        if stems { self.grants.write_root(path) } else { self.grants.write(path) }
    }

    /// Where a question about a project should start: beside the open project, else in Documents.
    pub fn project_folder(&self) -> Option<PathBuf> {
        hold(&self.work).path.as_ref().and_then(|p| Some(PathBuf::from(p).parent()?.to_path_buf())).filter(|p| p.is_dir()).or_else(|| self.home.documents.clone())
    }

    /// The folder offered for a song for the games: the one the person set, else the folder where an installed
    /// game keeps the player's songs (`<data of the game>/songs`), else Music.
    pub fn games_folder(&self) -> Option<PathBuf> {
        let chosen = self.settings().games_folder.map(PathBuf::from).filter(|p| p.is_dir());
        let installed = self.home.games.iter().map(|data| data.join("songs")).find(|p| p.is_dir());
        chosen.or(installed).or_else(|| self.home.music.clone())
    }
}

/// A project that is not where it was: double-clicked in a list that is older than the file, or on a disk that
/// was taken out. One sentence that says so, with the place, and not the system's words for a failed read.
fn gone(path: &Path) -> Option<String> {
    (!path.exists()).then(|| {
        format!("{} {}", say("Ese proyecto ya no está en su lugar: lo movieron, le cambiaron el nombre o lo borraron.", "That project is no longer in its place: it was moved, renamed or deleted."), path.display())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_that_is_gone_gets_its_own_sentence() {
        let here = std::env::temp_dir();
        assert_eq!(gone(&here), None);
        let lost = here.join(format!("no-such-song-{}.vodka", std::process::id()));
        let said = gone(&lost).expect("a sentence");
        assert!(said.contains("no-such-song") && !said.contains("os error"), "{said}");
    }
}
