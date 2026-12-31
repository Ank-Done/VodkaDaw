//! The singing voice. VodkaDaw does not sing itself: a program of somebody else does (OpenUtau, in the build that
//! can be run without its window), with a voice that has terms of its own. We find that program, hand it a line
//! as a score, wait while it sings, and take the sound it wrote into the project. docs/singer.md has the whole
//! story: what was tried, what the voice asks for, and why none of it comes inside our installer.
//!
//! Only we start it, with arguments that are fixed here, straight as a program and never through a shell, without
//! a window. It is never asked to talk to anything: no `serve`, no `send`, no `mcp`.
mod child;
pub mod fetch;
pub mod score;
pub mod sha;

use crate::files::store::{Kept, Store};
use crate::home::{Home, file_name};
use crate::say::{Said, say, say_with};
use score::Job;
use serde::Serialize;
use serde_json::{Value, json};
use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// Where the terms of the voice we offer to download stand.
pub const TERMS_WEB: &str = "https://chiaki.ch/en/character/chiaki#chiaki-terms";

/// The program that sings without a window, when this folder is one of its kind: the unpacked archive, an
/// installed copy, or the inner folder itself.
pub fn program_in(folder: &Path) -> Option<PathBuf> {
    ["current/OpenUtau.Cli.exe", "OpenUtau.Cli.exe", "current/OpenUtau.Cli", "OpenUtau.Cli"].iter().map(|inner| folder.join(inner)).find(|p| p.is_file())
}

/// A voice of the singing program, as the screens show it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Voice {
    /// The name of its folder.
    pub id: String,
    pub name: String,
    pub version: String,
    /// The line its maker asks to be shown with a song, ready to copy.
    pub credit: String,
    /// Its terms as they lie in its folder, and where they stand on the web when we know.
    pub terms: String,
    pub web: String,
    #[serde(skip)]
    pub path: PathBuf,
}

/// "CHiAKi v1.8.3" is the name "CHiAKi" in version "v1.8.3".
fn name_and_version(text: &str) -> (String, String) {
    match text.rsplit_once(' ') {
        Some((name, last)) if last.len() > 1 && last.starts_with(['v', 'V']) && last[1..].starts_with(|c: char| c.is_ascii_digit()) => (name.trim().to_string(), last.to_string()),
        _ => (text.trim().to_string(), String::new()),
    }
}

/// A short text file of a voice. Files of strangers: never more than a few pages are read.
fn text_of(file: &Path) -> String {
    let mut text = String::new();
    if let Ok(open) = std::fs::File::open(file) {
        let _ = open.take(40_000).read_to_string(&mut text);
    }
    text
}

/// The voices that lie beside the program and are of the kind it sings without a window.
fn voices(exe: &Path) -> Vec<Voice> {
    let Some(folder) = exe.parent().map(|p| p.join("Singers")) else { return Vec::new() };
    let mut found: Vec<Voice> = std::fs::read_dir(folder).into_iter().flatten().flatten().filter_map(|entry| {
        let path = entry.path();
        if !path.join("dsconfig.yaml").is_file() {
            return None;
        }
        let id = entry.file_name().to_string_lossy().into_owned();
        let named = text_of(&path.join("character.txt")).lines().find_map(|line| line.trim().strip_prefix("name=").map(str::to_string)).unwrap_or_else(|| id.clone());
        let (name, version) = name_and_version(&named);
        let web = if id.eq_ignore_ascii_case("chiaki") { TERMS_WEB.to_string() } else { String::new() };
        Some(Voice { credit: format!("Vocal: {name} (DiffSinger)"), id, name, version, terms: text_of(&path.join("terms.txt")), web, path })
    }).collect();
    found.sort_by(|a, b| a.id.cmp(&b.id));
    found
}

pub struct Found {
    pub folder: PathBuf,
    pub exe: PathBuf,
    pub voices: Vec<Voice>,
    /// It is the copy we downloaded into our own data folder.
    pub ours: bool,
}

/// Where we look, in this order: the folder the person chose, our own download, and the places where the
/// program's installer and people who unpack it by hand usually put it.
fn places(home: &Home, chosen: Option<&str>) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = chosen.filter(|c| !c.is_empty()).map(PathBuf::from).into_iter().collect();
    all.push(home.data.join("singer").join("app"));
    // A rehearsal lives in a folder of its own and sees nothing of the person's.
    if !home.contained {
        all.extend(std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("OpenUtau.Chiaki")));
        all.extend(home.documents.iter().map(|p| p.join("OpenUtau-Chiaki")));
        let user = std::env::var_os("USERPROFILE").map(PathBuf::from);
        all.extend(user.iter().flat_map(|p| [p.join("Downloads").join("OpenUtau-Chiaki-win-x64-Portable"), p.join("OpenUtau-Chiaki")]));
    }
    all
}

pub fn find(home: &Home, chosen: Option<&str>) -> Option<Found> {
    let ours = home.data.join("singer").join("app");
    places(home, chosen).into_iter().find_map(|folder| {
        let exe = program_in(&folder)?;
        Some(Found { voices: voices(&exe), ours: folder == ours, folder, exe })
    })
}

/// What a run of the program left: how it ended and what it wrote to its two pipes.
struct Ran {
    ok: bool,
    out: String,
    err: String,
}

/// Turning the words into a score takes a second or two.
const WORDS_LIMIT: Duration = Duration::from_secs(120);

/// How long a line may take before we say that the program hangs: ten minutes and thirty times what it took on
/// the desktop it was measured on. An old laptop is several times slower, never that much.
fn patience(guess: f64) -> Duration {
    Duration::from_secs_f64(600.0 + 30.0 * guess.max(0.0))
}

/// Runs the program and waits for it, at most `limit`. `each` is called a few times a second with the time so far.
fn run(exe: &Path, args: &[OsString], folder: &Path, stop: &AtomicBool, limit: Duration, each: &mut dyn FnMut(Duration)) -> Said<Ran> {
    let cannot = |e: &dyn std::fmt::Display| say_with("No se pudo iniciar el programa de canto.", "The singing program could not be started.", e);
    let mut command = Command::new(exe);
    command.args(args).current_dir(folder).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = child::start(&mut command, true).map_err(|e| cannot(&e))?;
    // Both pipes are read while it runs: a full pipe would make it wait for ever.
    let pipe = |mut from: Box<dyn Read + Send>| std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = from.read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    });
    let out = child.stdout.take().map(|p| pipe(Box::new(p)));
    let err = child.stderr.take().map(|p| pipe(Box::new(p)));
    let started = Instant::now();
    let status = loop {
        if stop.load(Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("stopped".to_string());
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(e) => {
                let _ = child.kill();
                return Err(cannot(&e));
            }
        }
        // It hangs: without this the line would say "singing" for ever and no other could be sung.
        if started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err(say("El programa de canto tardó demasiado y lo detuvimos. Inténtalo otra vez; si se repite, parte la línea en trozos más cortos.", "The singing program took far too long, so we stopped it. Try again; if it happens again, split the line into shorter ones."));
        }
        each(started.elapsed());
        std::thread::sleep(Duration::from_millis(60));
    };
    let read = |thread: Option<std::thread::JoinHandle<String>>| thread.and_then(|t| t.join().ok()).unwrap_or_default();
    Ok(Ran { ok: status.success(), out: read(out), err: read(err) })
}

/// The program's own words for why it failed: on a failure the last line it writes is `{"ok":false,"error":{..}}`.
fn its_reason(ran: &Ran) -> String {
    let said = |text: &str| text.lines().rev().find_map(|line| serde_json::from_str::<Value>(line.trim()).ok());
    let from_err = said(&ran.err).and_then(|v| v["error"]["message"].as_str().map(str::to_string));
    // Words it could not say come in the result itself, one entry for each.
    let from_out = said(&ran.out).and_then(|v| {
        let list: Vec<String> = v["errors"].as_array()?.iter().map(|e| e.as_str().map(str::to_string).or_else(|| e["message"].as_str().map(str::to_string)).unwrap_or_else(|| e.to_string())).take(6).collect();
        (!list.is_empty()).then(|| list.join("; "))
    });
    let reason = from_out.or(from_err).unwrap_or_else(|| ran.err.lines().last().unwrap_or_default().to_string());
    reason.chars().take(400).collect()
}

/// What a line became.
pub struct Sung {
    pub kept: Kept,
    /// Milliseconds of sound before the line's own start: the voice breathes in and begins consonants early.
    pub lead_ms: f64,
    pub ms: f64,
    /// The sounds the program made of the words, in order, as it names them ("es/k", "es/a").
    pub said: Vec<String>,
}

/// One line at a time, and one download at a time.
#[derive(Default)]
pub struct Singer {
    busy: AtomicBool,
    stop: AtomicBool,
    fetching: AtomicBool,
    fetch_stop: AtomicBool,
    turn: AtomicU64,
}

/// Lets go of a flag when the work ends, however it ends.
struct Held<'a>(&'a AtomicBool);
impl Drop for Held<'_> {
    fn drop(&mut self) {
        self.0.store(false, Relaxed);
    }
}

/// Removes the work folder when the work ends, however it ends: the score, the sound, and what the program
/// kept for itself while it sang.
struct Tidy(PathBuf);
impl Drop for Tidy {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Singer {
    pub fn busy(&self) -> bool {
        self.busy.load(Relaxed)
    }
    pub fn fetching(&self) -> bool {
        self.fetching.load(Relaxed)
    }
    pub fn stop(&self) {
        self.stop.store(true, Relaxed);
    }
    pub fn stop_fetch(&self) {
        self.fetch_stop.store(true, Relaxed);
    }

    /// What the screens need to know before anything is sung.
    pub fn status(&self, home: &Home, chosen: Option<&str>) -> Value {
        let found = find(home, chosen);
        let package = &fetch::PACKAGE;
        json!({
            "found": found.is_some(),
            "folder": found.as_ref().map(|f| f.folder.to_string_lossy().into_owned()),
            "ours": found.as_ref().is_some_and(|f| f.ours),
            "voices": found.map(|f| f.voices).unwrap_or_default(),
            "busy": self.busy(),
            "fetching": self.fetching(),
            // The archive is the program for Windows.
            "package": { "url": package.url, "bytes": package.bytes, "unpacked": package.unpacked, "sha256": package.sha256, "terms": TERMS_WEB, "here": cfg!(windows) },
        })
    }

    /// Sings a line and takes the sound into the project's store. Blocks until it is done: call it off the
    /// threads that answer the window. `tell` gets the step ("words", "sing", "take") and the share that is done.
    pub fn sing(&self, home: &Home, chosen: Option<&str>, store: &Mutex<Store>, job: &Job, tell: &dyn Fn(&str, f32)) -> Said<Sung> {
        if self.busy.swap(true, Relaxed) {
            return Err(say("Ya se está cantando una línea. Espera a que termine o detenla.", "A line is being sung already. Wait for it or stop it."));
        }
        let _held = Held(&self.busy);
        self.stop.store(false, Relaxed);
        let found = find(home, chosen).ok_or_else(|| say("Falta el programa de canto. Ábrelo desde la vista Voz cantada.", "The singing program is missing. Set it up in the Sung voice view."))?;
        let voice = found.voices.iter().find(|v| v.id == job.voice).or_else(|| found.voices.first()).ok_or_else(|| say("El programa de canto no tiene ninguna voz instalada.", "The singing program has no voice installed."))?;
        let (score, ticks) = score::score(job, &voice.path.to_string_lossy())?;

        // What an earlier sitting left when it was killed in the middle goes first.
        let all = home.data.join("singer").join("work");
        let _ = std::fs::remove_dir_all(&all);
        let work = all.join(format!("{}-{}", std::process::id(), self.turn.fetch_add(1, Relaxed)));
        let cannot = |e: &dyn std::fmt::Display| say_with("No se pudo preparar la línea para cantarla.", "The line could not be prepared for singing.", e);
        std::fs::create_dir_all(&work).map_err(|e| cannot(&e))?;
        let _tidy = Tidy(all);
        let (score_file, ustx, wav) = (work.join("score.json"), work.join("line.ustx"), work.join(format!("{}.wav", file_name(&job.name, "Voz"))));
        std::fs::write(&score_file, serde_json::to_vec(&score).map_err(|e| cannot(&e))?).map_err(|e| cannot(&e))?;
        let arg = |text: &str| OsString::from(text);
        let failed = |ran: &Ran| say_with("El programa de canto no pudo con esta línea.", "The singing program could not do this line.", its_reason(ran));

        tell("words", 0.02);
        let made = run(&found.exe, &[arg("ustx"), score_file.clone().into(), arg("--out"), ustx.clone().into(), arg("--prefs"), arg("default")], &work, &self.stop, WORDS_LIMIT, &mut |_| {})?;
        if !made.ok || !ustx.is_file() {
            return Err(failed(&made));
        }
        // Its own settings stand here and not in the person's copy of the program: the same line gives the same
        // sound on this computer, and nothing of theirs is read or changed.
        let mut args = vec![arg("render"), ustx.into(), arg("--singer"), voice.path.clone().into(), arg("--load-pitch"), arg("untuned"), arg("--runner"), arg("cpu"), arg("--steps"), arg("20"), arg("--steps-variance"), arg("40"), arg("--steps-pitch"), arg("10"), arg("--seed"), arg("1"), arg("--prefs"), arg("default"), arg("--cache-dir"), work.clone().into(), arg("--out"), wav.clone().into()];
        for curve in score::curves(job) {
            args.extend([arg("--curve"), arg(&curve)]);
        }
        // Measured on an ordinary desktop: six seconds to wake up, then about as long as the line itself.
        let seconds = f64::from(ticks) / 960.0 * 60.0 / job.bpm;
        let guess = 6.0 + 1.1 * (seconds + score::lead_ms(job.bpm) / 1000.0);
        let sang = run(&found.exe, &args, &work, &self.stop, patience(guess), &mut |so_far| tell("sing", 0.05 + 0.87 * (so_far.as_secs_f64() / guess).min(1.0) as f32))?;
        let result: Value = sang.out.lines().rev().find_map(|line| serde_json::from_str(line.trim()).ok()).unwrap_or(Value::Null);
        if !sang.ok || result["ok"] != true || !wav.is_file() {
            return Err(failed(&sang));
        }
        tell("take", 0.94);
        let kept = store.lock().unwrap_or_else(|e| e.into_inner()).add_file(&wav)?;
        let ms = kept.sound.frames() as f64 * 1000.0 / f64::from(kept.sound.rate.max(1));
        let said = result["parts"][0]["phonemes"].as_array().map(|all| all.iter().filter_map(|p| p["phoneme"].as_str().map(str::to_string)).collect()).unwrap_or_default();
        Ok(Sung { kept, lead_ms: score::lead_ms(job.bpm), ms, said })
    }

    /// Downloads the program into our data folder, on a thread of its own. `news` gets the step and the share,
    /// and at the end either `done` or `error` ("stopped" when the person stopped it).
    pub fn fetch(self: &std::sync::Arc<Self>, home: &Home, news: impl Fn(Value) + Send + 'static) -> Said<()> {
        if self.busy() {
            return Err(say("Espera a que termine de cantar.", "Wait until the singing is done."));
        }
        if self.fetching.swap(true, Relaxed) {
            return Err(say("La descarga ya está en marcha.", "The download is already running."));
        }
        self.fetch_stop.store(false, Relaxed);
        let (me, folder) = (self.clone(), home.data.join("singer"));
        let spawned = std::thread::Builder::new().name("vodkadaw-singer-fetch".into()).spawn(move || {
            let mut told = Instant::now();
            news(json!({ "step": "download", "share": 0.0 }));
            let made = fetch::install(&fetch::PACKAGE, "https", &folder, &me.fetch_stop, &mut |step, share| {
                if told.elapsed() >= Duration::from_millis(150) {
                    told = Instant::now();
                    news(json!({ "step": step, "share": share }));
                }
            });
            me.fetching.store(false, Relaxed);
            news(match made {
                Ok(()) => json!({ "step": "unpack", "share": 1.0, "done": true }),
                Err(error) => json!({ "step": "download", "share": 0.0, "error": error }),
            });
        });
        if spawned.is_err() {
            self.fetching.store(false, Relaxed);
            return Err(say("No se pudo empezar la descarga.", "The download could not be started."));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use score::Sing;

    fn home(name: &str) -> Home {
        let data = std::env::temp_dir().join(format!("vodkadaw-sing-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).expect("folder");
        Home { data, music: None, documents: None, demos: None, games: Vec::new(), contained: true }
    }

    #[test]
    fn the_program_and_its_voices_are_found_where_the_person_points() {
        crate::say::set_language("en");
        let home = home("find");
        assert!(find(&home, None).is_none() && find(&home, Some("")).is_none());
        let status = Singer::default().status(&home, None);
        assert_eq!((&status["found"], &status["package"]["bytes"], &status["package"]["terms"]), (&json!(false), &json!(622_303_203u64), &json!(TERMS_WEB)));

        // A folder shaped like the unpacked archive, with one voice of the right kind and one that is not.
        let chosen = home.data.join("Programa ñ");
        let voice = chosen.join("current/Singers/Chiaki");
        std::fs::create_dir_all(&voice).expect("folder");
        std::fs::create_dir_all(chosen.join("current/Singers/Classic")).expect("folder");
        std::fs::write(chosen.join("current/OpenUtau.Cli.exe"), b"").expect("file");
        std::fs::write(voice.join("dsconfig.yaml"), b"").expect("file");
        std::fs::write(voice.join("character.txt"), "name=CHiAKi v1.8.3\nimage=icon.png\n").expect("file");
        std::fs::write(voice.join("terms.txt"), "Credit the voice.").expect("file");
        let found = find(&home, Some(&chosen.to_string_lossy())).expect("found");
        assert!(!found.ours);
        assert_eq!(found.voices.len(), 1);
        let v = &found.voices[0];
        assert_eq!((v.id.as_str(), v.name.as_str(), v.version.as_str(), v.credit.as_str(), v.terms.as_str(), v.web.as_str()), ("Chiaki", "CHiAKi", "v1.8.3", "Vocal: CHiAKi (DiffSinger)", "Credit the voice.", TERMS_WEB));
        assert_eq!(name_and_version("Voz de prueba"), ("Voz de prueba".to_string(), String::new()));

        // Our own download is found without being pointed at, and says that it is ours.
        std::fs::create_dir_all(home.data.join("singer/app")).expect("folder");
        std::fs::write(home.data.join("singer/app/OpenUtau.Cli.exe"), b"").expect("file");
        assert!(find(&home, None).expect("found").ours);

        // Without notes nothing is started; a file that is no program gives a sentence, and the work folder is gone.
        let singer = Singer::default();
        let store = Mutex::new(Store::default());
        let mut job = Job { name: "x".into(), bpm: 120.0, lang: "es".into(), voice: String::new(), notes: Vec::new(), breath: 0.0, power: 0.0, vibrato: 0.0 };
        let chosen = chosen.to_string_lossy().into_owned();
        assert!(singer.sing(&home, Some(&chosen), &store, &job, &|_, _| {}).err().expect("no notes").contains("no notes"));
        job.notes.push(Sing { t: 0, d: 960, n: 60, w: "la".into() });
        let said = singer.sing(&home, Some(&chosen), &store, &job, &|_, _| {}).err().expect("an empty file is no program");
        assert!(said.contains("singing program"), "{said}");
        assert!(!home.data.join("singer/work").exists() && !singer.busy());
        let _ = std::fs::remove_dir_all(&home.data);
    }

    #[cfg(windows)]
    #[test]
    fn a_program_that_hangs_is_ended_and_a_stop_ends_it_at_once() {
        crate::say::set_language("en");
        let home = home("hang");
        // A program that only waits stands for a singer that hangs: eight seconds, far beyond the limit it is given.
        let waits = child::waits(8);
        let (exe, args): (PathBuf, Vec<OsString>) = (waits.get_program().into(), waits.get_args().map(OsString::from).collect());
        let never = AtomicBool::new(false);
        let started = Instant::now();
        let said = run(&exe, &args, &home.data, &never, Duration::from_millis(400), &mut |_| {}).err().expect("ended by us");
        assert!(said.contains("too long"), "{said}");
        assert!(started.elapsed() < Duration::from_secs(4), "{:?}", started.elapsed());
        // The person's stop wins over the limit and says its own word.
        let stop = AtomicBool::new(false);
        let started = Instant::now();
        let said = run(&exe, &args, &home.data, &stop, Duration::from_secs(60), &mut |so_far| stop.store(so_far > Duration::from_millis(300), Relaxed)).err().expect("stopped");
        assert_eq!(said, "stopped");
        assert!(started.elapsed() < Duration::from_secs(4));
        // A line of four minutes gets hours of patience, a short one still ten minutes.
        assert!(patience(270.0) > Duration::from_secs(2 * 3600) && patience(8.0) >= Duration::from_secs(600));
        let _ = std::fs::remove_dir_all(&home.data);
    }

    #[test]
    fn lines_live_in_the_project_file_and_older_files_open_as_they_were() {
        use vodkadaw_engine::model::Project;
        let old = crate::files::project::tests::small_project();
        assert!(old.sung.is_empty());
        let written = serde_json::to_value(&old).expect("json");
        assert!(written.get("sung").is_none(), "a song without sung lines says nothing of them");
        // As the screens send a line, and with everything left out that may be left out.
        let mut with = written.clone();
        with["sung"] = json!([{ "id": 1, "name": "Coro", "lang": "en", "voice": "Chiaki", "at": 7680, "words": "to-night", "notes": [{ "t": 0, "d": 960, "n": 64, "w": "to-" }, { "t": 960, "d": 960, "n": 67, "w": "night" }], "breath": 0.25, "power": 0.5, "vibrato": -0.5, "clip": 3, "sample": 12, "sungBpm": 96.5, "sungAt": 7680 }, { "id": 2, "notes": [{ "t": 0, "d": 480, "n": 60 }] }]);
        let project: Project = serde_json::from_value(with.clone()).expect("typed");
        assert_eq!((project.sung[0].clip, project.sung[0].notes[1].w.as_str(), project.sung[0].vibrato), (Some(3), "night", -0.5));
        assert_eq!((project.sung[0].sample, project.sung[0].sung_bpm, project.sung[0].sung_at), (Some(12), Some(96.5), Some(7680)));
        assert_eq!((project.sung[1].lang.as_str(), project.sung[1].clip, project.sung[1].sample, project.sung[1].sung_at, project.sung[1].notes[0].w.as_str()), ("es", None, None, None, ""));
        assert_eq!(serde_json::to_value(&project).expect("json")["sung"][0], with["sung"][0], "nothing of a line is lost on the way through");
        let again: Project = serde_json::from_value(serde_json::to_value(&project).expect("json")).expect("typed");
        assert_eq!(again, project);
    }

    /// With the real program: set VODKADAW_SINGER to its folder. Sings one bar, checks that the sound is as long
    /// as the notes say and holds the pitch that was written, and that a stop ends it at once.
    #[test]
    fn a_line_is_sung_by_the_real_program_when_it_is_there() {
        let Some(folder) = std::env::var("VODKADAW_SINGER").ok().filter(|f| program_in(Path::new(f)).is_some()) else { return };
        crate::say::set_language("en");
        let home = home("real");
        let singer = std::sync::Arc::new(Singer::default());
        let store = Mutex::new(Store::default());
        // A4 for a whole bar at 120: "la" held, so the middle of the sound is one steady vowel.
        let job = Job { name: "Prueba ñ".into(), bpm: 120.0, lang: "es".into(), voice: String::new(), notes: vec![Sing { t: 0, d: 1920, n: 69, w: "la".into() }, Sing { t: 1920, d: 1920, n: 69, w: "-".into() }], breath: 0.2, power: 0.0, vibrato: -1.0 };
        let steps = Mutex::new(Vec::new());
        let sung = singer.sing(&home, Some(&folder), &store, &job, &|step, share| steps.lock().expect("steps").push((step.to_string(), share))).expect("sung");
        assert_eq!((sung.kept.sample.name.as_str(), sung.kept.sound.channels, sung.lead_ms), ("Prueba ñ", 1, 2000.0));
        // One bar of lead, two seconds of notes, and a little air after them.
        assert!((4000.0..5200.0).contains(&sung.ms), "{} ms", sung.ms);
        let (rate, data) = (sung.kept.sound.rate as usize, &sung.kept.sound.data);
        assert!(data[..rate].iter().all(|x| x.abs() < 0.01), "the lead-in is silent");
        // The pitch in the middle of the note: the strongest repeat of the wave, around 440 Hz.
        let middle = &data[rate * 3..rate * 3 + 4096];
        let lag = (rate / 600..rate / 300).max_by(|a, b| {
            let at = |lag: usize| middle.iter().zip(&middle[lag..]).map(|(x, y)| x * y).sum::<f32>();
            at(*a).total_cmp(&at(*b))
        }).expect("a lag");
        let cents = 1200.0 * (rate as f32 / lag as f32 / 440.0).log2();
        assert!(cents.abs() < 60.0, "{cents} cents from the written note");
        assert!(store.lock().expect("store").get(sung.kept.sample.id).is_some());
        assert!(!home.data.join("singer/work").exists(), "nothing is left of the work");
        let steps = steps.into_inner().expect("steps");
        assert!(steps.iter().any(|(s, _)| s == "sing") && steps.last().is_some_and(|(s, _)| s == "take"), "{steps:?}");

        // The same words in the two Spanish ways: Latin America has no "th" sound (the program calls it T), Spain has.
        let said = |lang: &str| {
            let words = Job { lang: lang.into(), vibrato: 0.0, breath: 0.0, notes: ["can-", "ción", "luz", "ca-", "lle"].iter().enumerate().map(|(i, w)| Sing { t: i as u32 * 960, d: 960, n: 64, w: w.to_string() }).collect(), ..job.clone() };
            singer.sing(&home, Some(&folder), &store, &words, &|_, _| {}).expect("sung").said.join(" ")
        };
        let (latin, spain) = (said("es"), said("es-ES"));
        println!("es: {latin}\nes-ES: {spain}");
        assert!(!latin.contains("es/T") && !latin.contains("es/ll") && latin.matches("es/s").count() == 2, "{latin}");
        assert!(spain.matches("es/T").count() == 2, "{spain}");
        // "sc" and "xc" before e and i are one s in Latin America, not two.
        let words = Job { vibrato: 0.0, breath: 0.0, notes: ["es-", "ce-", "na", "ex-", "ce-", "len-", "te"].iter().enumerate().map(|(i, w)| Sing { t: i as u32 * 960, d: 960, n: 64, w: w.to_string() }).collect(), ..job.clone() };
        let said = singer.sing(&home, Some(&folder), &store, &words, &|_, _| {}).expect("sung").said;
        println!("es: {}", said.join(" "));
        assert!(said.windows(2).all(|pair| !(pair[0] == "es/s" && pair[1] == "es/s")) && said.iter().filter(|p| *p == "es/s").count() == 2, "{said:?}");

        // For a person to hear: with VODKADAW_SINGER_LISTEN set to a file, the trial's Spanish line is written there.
        if let Ok(file) = std::env::var("VODKADAW_SINGER_LISTEN") {
            let tune = [60, 62, 64, 67, 69, 67, 64, 62, 60, 64, 67, 72, 71, 67, 64, 60];
            let words = ["can-", "ta", "con-", "mi-", "go", "es-", "ta", "can-", "ción", "la", "lu-", "na", "nos", "mi-", "ra", "hoy"];
            let line = Job { name: "Escucha".into(), bpm: 100.0, lang: "es".into(), voice: String::new(), notes: tune.iter().zip(words).enumerate().map(|(i, (n, w))| Sing { t: i as u32 * 960, d: 960, n: *n, w: w.to_string() }).collect(), breath: 0.0, power: 0.0, vibrato: 0.0 };
            let sung = singer.sing(&home, Some(&folder), &store, &line, &|_, _| {}).expect("sung");
            println!("listen: {}", sung.said.join(" "));
            let mut bytes = Vec::new();
            vodkadaw_engine::export::wav(&sung.kept.sound, vodkadaw_engine::export::Bits::I16, &mut bytes).expect("wave");
            std::fs::write(file, bytes).expect("written");
        }

        // A word no voice can say gives a sentence with the program's reason, not a crash.
        let odd = Job { notes: vec![Sing { t: 0, d: 960, n: 60, w: "xqzt".into() }], ..job.clone() };
        match singer.sing(&home, Some(&folder), &store, &odd, &|_, _| {}) {
            Ok(_) => {}
            Err(said) => assert!(said.contains("could not do this line"), "{said}"),
        }

        // Stopped while it sings: it ends within a moment, with the word the screens know.
        let (again, home2) = (singer.clone(), Home { data: home.data.clone(), music: None, documents: None, demos: None, games: Vec::new(), contained: true });
        let stopper = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            again.stop();
        });
        let started = Instant::now();
        let long = Job { notes: (0..32).map(|i| Sing { t: i * 960, d: 960, n: 60, w: "la".into() }).collect(), ..job };
        assert_eq!(singer.sing(&home2, Some(&folder), &store, &long, &|_, _| {}).err().as_deref(), Some("stopped"));
        assert!(started.elapsed() < Duration::from_secs(6));
        stopper.join().expect("stopper");
        assert!(!home.data.join("singer/work").exists() && !singer.busy());
        let _ = std::fs::remove_dir_all(&home.data);
    }
}
