//! Claude's link, the window's side. The door itself is `vodkadaw_desk::link`; here is what a request means.
//!
//! The song lives in the screens (docs/plan.md, "The screens own the project"), so every request about it is
//! passed to the page as a `claude` event and the page answers with the command `link_answer`. That is why a
//! change by Claude is one step of the page's own undo, and why the person sees it at the moment it happens.
use crate::program::Program;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use vodkadaw_desk::desk::hold;
use vodkadaw_desk::files::project::with_ending;
use vodkadaw_desk::files::target;
use vodkadaw_desk::home::{PROJECT_ENDING, is_project, key};
use vodkadaw_desk::link::Desk;

type Answer = Result<Value, String>;

pub struct Page {
    app: AppHandle,
    waiting: Mutex<HashMap<u64, Sender<Answer>>>,
    next: AtomicU64,
}

impl Page {
    pub fn new(app: AppHandle) -> Page {
        Page { app, waiting: Mutex::default(), next: AtomicU64::new(1) }
    }

    /// Asks the page and waits for its answer. A page that hangs must not hang Claude for ever.
    fn page(&self, mut what: Value, wait: Duration) -> Answer {
        let id = self.next.fetch_add(1, Relaxed);
        let (tell, heard) = channel();
        hold(&self.waiting).insert(id, tell);
        what["id"] = id.into();
        let sent = self.app.emit("claude", what);
        let answer = if sent.is_ok() { heard.recv_timeout(wait).ok() } else { None };
        hold(&self.waiting).remove(&id);
        answer.unwrap_or_else(|| Err("The VodkaDaw window did not answer. It may be showing a question to the person, or still starting. Try again in a moment.".to_string()))
    }

    /// Asks the page to open or save `path`, which it may touch for this request. A file it could touch before
    /// (the person chose it) stays theirs; one that was named only now is forgotten again if the request fails.
    fn lent(&self, path: &std::path::Path, request: Value) -> Answer {
        let program = self.app.state::<Program>();
        let grants = &program.session.grants;
        let before = grants.may_write(path).is_ok();
        grants.write(path);
        let answer = self.page(request, Duration::from_secs(40));
        if answer.is_err() && !before {
            grants.forget(path);
        }
        answer
    }

    /// The page's answer to the request `id` (`link_answer`).
    pub fn answered(&self, id: u64, answer: Answer) {
        if let Some(tell) = hold(&self.waiting).remove(&id) {
            let _ = tell.send(answer);
        }
    }
}

impl Desk for Page {
    fn ask(&self, mut request: Value) -> Answer {
        let session = self.app.state::<Program>().session.clone();
        let short = Duration::from_secs(15);
        match request["do"].as_str().unwrap_or_default() {
            "get" | "undo" | "apply" | "new" => self.page(request, short),
            // The same rules for a path as the tools have on a project file (`files::target`), decided here, before
            // the page hears of it. The page may touch the file only for this one request: if it refuses (unsaved
            // work, a file that is no project), the file is as unknown to it as before.
            "open" => {
                let path = target::plain(request["path"].as_str().unwrap_or_default())?;
                if !is_project(&path) || !path.is_file() {
                    return Err(format!("There is no project file at \"{}\". Give the full path of a .{PROJECT_ENDING} file.", path.display()));
                }
                if self.page(json!({ "do": "get" }), short)?["dirty"] == true {
                    return Err("The song that is open has changes that are not saved. Ask the person to save it (or call vodka_session with action \"save\"), then open the other one.".to_string());
                }
                request["path"] = path.to_string_lossy().into_owned().into();
                self.lent(&path, request)
            }
            "save" => {
                let Some(asked) = request["path"].as_str() else { return self.page(request, Duration::from_secs(40)) };
                // Only ever a project file: the ending is ours, whatever was asked for.
                let path = with_ending(target::plain(asked)?, PROJECT_ENDING);
                let now = self.page(json!({ "do": "get" }), short)?;
                let own: HashSet<String> = now["path"].as_str().filter(|p| !p.is_empty()).map(|p| key(std::path::Path::new(p))).into_iter().collect();
                target::free(&path, &own, request["overwrite"] == true)?;
                request["path"] = path.to_string_lossy().into_owned().into();
                self.lent(&path, request)
            }
            // The song with its sounds as a file of its own, for Claude's side to render and measure.
            "snapshot" => {
                let got = self.page(json!({ "do": "get" }), short)?;
                let folder = session.home.data.join("link");
                std::fs::create_dir_all(&folder).map_err(|e| format!("VodkaDaw could not make its folder for the link ({e})."))?;
                let path = folder.join(format!("heard.{PROJECT_ENDING}"));
                session.snapshot(got["project"].clone(), &path)?;
                Ok(json!({ "path": path.to_string_lossy(), "rev": got["rev"] }))
            }
            other => Err(format!("This VodkaDaw does not know the request \"{other}\". Program and tools must be of the same version.")),
        }
    }

    fn guests(&self, now: u32) {
        let _ = self.app.emit("claude", json!({ "guests": now }));
    }
}
