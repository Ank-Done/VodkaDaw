//! Where the song lies that the tools work on: in a project file that this process holds in memory, or in the
//! open program, which is asked for it and handed every change (`vodkadaw_desk::link`).
use crate::Res;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use vodkadaw_desk::files::project as file;
use vodkadaw_desk::files::store::Store;
use vodkadaw_desk::files::target;
use vodkadaw_desk::home::{PROJECT_ENDING, is_project, key};
use vodkadaw_desk::link::Guest;
use vodkadaw_desk::project_of;
use vodkadaw_engine::Bank;
use vodkadaw_engine::model::Project;

/// A project file in this process's hands. Its steps of undo are its own; nobody else sees them.
struct Sheet {
    project: Project,
    store: Store,
    path: Option<PathBuf>,
    past: Vec<(String, Project)>,
    saved: bool,
}

enum Place {
    Nowhere,
    File(Box<Sheet>),
    Live(Guest),
}

pub struct Desk {
    place: Place,
    /// The files this session wrote itself (as `home::key` spells them): it may write them again without asking.
    made: HashSet<String>,
}

const NOWHERE: &str = "No song is open yet. Call vodka_session first: action \"live\" for the song that is open in VodkaDaw, \"new\" for a new project file, or \"open\" with the path of a .vodka file.";
const KEPT: usize = 100;

/// The program's data folder, where the link's file lies: as Tauri names it from the identifier in `brand.json`.
/// A rehearsal keeps everything in a folder of its own and says so in `VODKADAW_HOME`.
fn data_folder() -> Res<PathBuf> {
    if let Some(home) = std::env::var_os("VODKADAW_HOME") {
        return Ok(PathBuf::from(home).join("data"));
    }
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
    };
    base.map(|b| b.join("app.vodkadaw.studio")).ok_or_else(|| "This computer does not say where programs keep their data, so the open VodkaDaw cannot be found. Work on a project file instead: vodka_session with action \"new\" or \"open\".".to_string())
}

fn typed(value: Value) -> Res<Project> {
    serde_json::from_value(value).map_err(|e| format!("VodkaDaw sent a project this server does not understand ({e}). Both must be of the same version: install the current VodkaDaw."))
}

impl Desk {
    pub fn new() -> Desk {
        Desk { place: Place::Nowhere, made: HashSet::new() }
    }
    pub fn is_live(&self) -> bool {
        matches!(self.place, Place::Live(_))
    }

    /// From now on the tools work on the song in the open program.
    pub fn attach(&mut self) -> Res<String> {
        self.place = Place::Live(Guest::knock(&data_folder()?)?);
        // A program that was opened this very moment has its door shut until its window is up: a short wait, not a failure.
        let mut status = self.status();
        for _ in 0..20 {
            if !status.as_ref().is_err_and(|why| why.contains("still starting")) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
            status = self.status();
        }
        Ok(format!("Connected to the open VodkaDaw. The person sees each change at once and can undo each order with Ctrl+Z. {}", status?))
    }

    /// Whether a tool may write this file (`files::target`): nothing is there, or it is the session's own, or
    /// replacing it was asked for. Call it before the work, and `wrote` after.
    pub fn may_write(&self, file: &Path, overwrite: bool) -> Res<()> {
        let mut own = self.made.clone();
        if let Place::File(sheet) = &self.place {
            own.extend(sheet.path.as_deref().map(key));
        }
        target::free(file, &own, overwrite)
    }
    pub fn wrote(&mut self, file: &Path) {
        self.made.insert(key(file));
    }

    /// A new song. `live`: in the open program (which refuses while it holds unsaved work); else as a file in memory
    /// that `save` writes.
    pub fn fresh(&mut self, project: Project, live: bool) -> Res<String> {
        if live {
            if !self.is_live() {
                self.attach()?;
            }
            self.guest()?.ask(json!({ "do": "new", "project": project }))?;
            return self.status();
        }
        self.place = Place::File(Box::new(Sheet { project, store: Store::default(), path: None, past: Vec::new(), saved: false }));
        self.status()
    }

    pub fn open(&mut self, path: &str, live: bool) -> Res<String> {
        let place = target::plain(path)?;
        let (place, path) = (place.as_path(), place.to_string_lossy());
        if !is_project(place) {
            return Err(format!("\"{path}\" is not the full path of a project. Give an absolute path that ends in .{PROJECT_ENDING} (older .redoble files open too)."));
        }
        if !place.is_file() {
            return Err(format!("There is no file at \"{path}\". Check the path, or start a new song with action \"new\"."));
        }
        if live {
            if !self.is_live() {
                self.attach()?;
            }
            self.guest()?.ask(json!({ "do": "open", "path": path }))?;
            return self.status();
        }
        let mut store = Store::default();
        let (value, missing) = file::read(place, &mut store)?;
        let project = project_of(value)?;
        self.place = Place::File(Box::new(Sheet { project, store, path: Some(place.to_path_buf()), past: Vec::new(), saved: true }));
        let lost = if missing.is_empty() { String::new() } else { format!(" Sounds that are missing in the file and will be silent: {}.", missing.join(", ")) };
        Ok(format!("{}{lost}", self.status()?))
    }

    pub fn save(&mut self, path: Option<&str>, overwrite: bool) -> Res<String> {
        let path = path.map(|text| target::plain(text).map(|p| file::with_ending(p, PROJECT_ENDING))).transpose()?;
        if let (Some(to), Place::File(_)) = (&path, &self.place) {
            self.may_write(to, overwrite)?;
        }
        match &mut self.place {
            Place::Nowhere => Err(NOWHERE.to_string()),
            Place::Live(guest) => {
                // The program has the same rules and the last word: it knows which file is the song's own.
                let said = guest.ask(json!({ "do": "save", "path": path.as_ref().map(|p| p.to_string_lossy()), "overwrite": overwrite }))?;
                Ok(format!("Saved in the program as {}.", said["path"].as_str().unwrap_or("its file")))
            }
            Place::File(sheet) => {
                let to = path.or_else(|| sheet.path.clone()).ok_or("This song has no file yet. Give a path, like C:/Users/you/Music/song.vodka.")?;
                if let Some(folder) = to.parent() {
                    std::fs::create_dir_all(folder).map_err(|e| format!("The folder {} could not be made ({e}). Choose a path in a folder you may write to.", folder.display()))?;
                }
                file::write(&to, &sheet.project, &sheet.store)?;
                sheet.saved = true;
                sheet.path = Some(to.clone());
                Ok(format!("Saved as {}. Opened in VodkaDaw (double click, or File, Open) it shows and plays exactly this.", to.display()))
            }
        }
    }

    /// Takes back the last order. In the open program only what Claude did: the person's own steps are theirs.
    pub fn undo(&mut self) -> Res<String> {
        match &mut self.place {
            Place::Nowhere => Err(NOWHERE.to_string()),
            Place::Live(guest) => {
                let said = guest.ask(json!({ "do": "undo" }))?;
                Ok(format!("Taken back in the program: {}.", said["label"].as_str().unwrap_or("the last step")))
            }
            Place::File(sheet) => {
                let (label, before) = sheet.past.pop().ok_or("There is nothing to take back: no order has changed this song since it was opened.")?;
                sheet.project = before;
                sheet.saved = false;
                Ok(format!("Taken back: {label}."))
            }
        }
    }

    fn guest(&mut self) -> Res<&mut Guest> {
        match &mut self.place {
            Place::Live(guest) => Ok(guest),
            _ => Err(NOWHERE.to_string()),
        }
    }

    pub fn status(&mut self) -> Res<String> {
        let (what, place) = match &mut self.place {
            Place::Nowhere => return Err(NOWHERE.to_string()),
            Place::Live(guest) => {
                let got = guest.ask(json!({ "do": "get" }))?;
                let place = match got["path"].as_str() {
                    Some(path) if !path.is_empty() => format!("in the open program, file {path}{}", if got["dirty"] == true { " (has unsaved changes)" } else { "" }),
                    _ => "in the open program, not saved to a file yet".to_string(),
                };
                (typed(got["project"].clone())?, place)
            }
            Place::File(sheet) => {
                let place = match &sheet.path {
                    Some(path) => format!("project file {}{}", path.display(), if sheet.saved { "" } else { " (changes not saved: vodka_session save)" }),
                    None => "a new project file, in memory only until vodka_session save gets a path".to_string(),
                };
                (sheet.project.clone(), place)
            }
        };
        Ok(format!("Working on: {place}.\n{}", crate::look::headline(&what)))
    }

    /// The song as it is now.
    pub fn project(&mut self) -> Res<Project> {
        match &mut self.place {
            Place::Nowhere => Err(NOWHERE.to_string()),
            Place::Live(guest) => typed(guest.ask(json!({ "do": "get" }))?["project"].take()),
            Place::File(sheet) => Ok(sheet.project.clone()),
        }
    }

    /// One order: one step of undo, whatever it changed. `make` says what it did, or why it could not; then
    /// nothing is changed at all.
    pub fn change(&mut self, label: &str, make: &dyn Fn(&mut Project) -> Res<String>) -> Res<String> {
        match &mut self.place {
            Place::Nowhere => Err(NOWHERE.to_string()),
            Place::File(sheet) => {
                let mut next = sheet.project.clone();
                let said = make(&mut next)?;
                crate::edit::check(&next)?;
                if next != sheet.project {
                    sheet.past.push((label.to_string(), std::mem::replace(&mut sheet.project, next)));
                    if sheet.past.len() > KEPT {
                        sheet.past.remove(0);
                    }
                    sheet.saved = false;
                }
                Ok(said)
            }
            Place::Live(guest) => {
                // The person may change the song between our reading and our writing. Then the program refuses,
                // and the order is made again on what is there now: nothing of theirs is ever written over.
                for _ in 0..4 {
                    let mut got = guest.ask(json!({ "do": "get" }))?;
                    let mut next = typed(got["project"].take())?;
                    let before = next.clone();
                    let said = make(&mut next)?;
                    crate::edit::check(&next)?;
                    if next == before {
                        return Ok(said);
                    }
                    match guest.ask(json!({ "do": "apply", "project": next, "label": label, "rev": got["rev"] })) {
                        Ok(_) => return Ok(said),
                        Err(why) if why == "changed" => continue,
                        Err(why) => return Err(why),
                    }
                }
                Err("The person keeps changing the song in the program at this moment, so the order was not carried out. Wait a moment and send it again.".to_string())
            }
        }
    }

    /// The song with its sounds, to render and to listen to.
    pub fn sound(&mut self) -> Res<(Project, Bank)> {
        match &mut self.place {
            Place::Nowhere => Err(NOWHERE.to_string()),
            Place::File(sheet) => Ok((sheet.project.clone(), sheet.store.bank())),
            Place::Live(guest) => {
                let said = guest.ask(json!({ "do": "snapshot" }))?;
                let path = said["path"].as_str().ok_or("VodkaDaw did not say where it wrote the song. Install the current version.")?;
                let mut store = Store::default();
                let (value, _) = file::read(Path::new(path), &mut store)?;
                Ok((project_of(value)?, store.bank()))
            }
        }
    }
}
