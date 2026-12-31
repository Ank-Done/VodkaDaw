//! One sitting of the program: everything it holds while it runs, and every command of the screens as a method.
//! Each method checks what it is given, and each failure is a sentence for the person.
use crate::ask::{Cmd, Hear, hear_preset, hear_unit, transport_of};
use crate::desk::{Studio, hold};
use crate::export::{Exports, Job, Kind};
use crate::files::recent::Entry;
use crate::files::recovery::{Copy, Recovery};
use crate::files::{browse, peaks, project, recent};
use crate::home::{Grants, Home, PROJECT_ENDING, Settings, path_from_page};
use crate::midi::{self, Midi};
use crate::say::{Said, say};
use crate::sound::{Now, Sound, Told, Wish};
use crate::work::{Work, fingerprint};
use crate::{Tell, project_of};
use vodkadaw_engine::catalog;
use vodkadaw_engine::model::Target;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;

mod files;
mod singer;
mod voice;

const PEAKS: usize = 1024;

/// How a sitting starts.
pub struct Start {
    pub home: Home,
    /// The sound card runs and gets zeros.
    pub silent: bool,
    /// How old the last copy of unsaved work may get: a minute for a person.
    pub copy_every: Duration,
    /// A project the program was started with (a file that was double-clicked).
    pub started_with: Option<String>,
}

/// What was tasted: "preset" or "unit", its name, the note and the rate.
type Taste = (&'static str, String, u8, u32);

pub struct Session {
    pub home: Home,
    pub studio: Arc<Studio>,
    pub sound: Sound,
    settings: Mutex<Settings>,
    pub grants: Grants,
    pub work: Mutex<Work>,
    pub recovery: Mutex<Recovery>,
    /// What a crash left, until the screens have asked for it once.
    offered: Mutex<Option<Copy>>,
    to_open: Mutex<Option<String>>,
    pub exports: Exports,
    /// The singing voice: one line or one download at a time.
    pub singer: Arc<crate::sing::Singer>,
    midi: Midi,
    /// The microphone. Closed until the person turns it on.
    pub mic: crate::mic::Mic,
    /// How many takes this sitting has named.
    takes: AtomicU32,
    /// The channel of the project a MIDI keyboard plays.
    midi_channel: Arc<AtomicU32>,
    /// Counts the sounds asked to be heard, so that a long file that finishes decoding late does not play over a newer wish.
    audition: AtomicU64,
    /// The sounds tasted last, ready to sound again.
    heard: Mutex<Vec<(Taste, Arc<vodkadaw_engine::Sound>)>>,
    tell: Arc<dyn Tell>,
    quit: Arc<AtomicBool>,
    /// How many states went out: for whoever checks that silence sends nothing.
    pub events: Arc<AtomicU64>,
}

impl Session {
    pub fn open(start: Start, tell: Arc<dyn Tell>) -> std::io::Result<Arc<Session>> {
        let home = start.home;
        std::fs::create_dir_all(&home.data)?;
        let settings = Settings::read(&home);
        let grants = Grants::default();
        for folder in home.music.iter().chain(&home.demos).cloned().chain(settings.folders.iter().map(PathBuf::from)).filter(|p| p.is_dir()) {
            grants.root(&folder);
        }
        // A file that was double-clicked but is gone is still handed to the screens: opening it fails there with a
        // sentence that says so, where a silent start page would leave the person wondering. It may only be read.
        let started_with = start.started_with;
        if let Some(path) = started_with.as_deref().map(Path::new) {
            if path.is_file() { grants.write(path) } else { grants.read(path) }
        }
        // The packs of recordings are sounds of the catalog from the first moment on. A broken one is left out.
        for line in crate::packs::offer_all(&crate::packs::places(Some(&home.data), home.demos.as_deref())) {
            eprintln!("vodkadaw: a pack of recordings was left out: {line}");
        }
        crate::packs::keep_memory_low();
        let studio = Studio::new(48_000);
        let (mut recovery, offered) = crate::files::recovery::open(&home);
        if let Some(copy) = &offered {
            recovery.bring_back(copy, &mut hold(&studio.store));
        }
        let (for_rate, to_page) = (studio.clone(), tell.clone());
        let sound = Sound::start(
            studio.engine.clone(),
            48_000,
            Wish { device: settings.device.clone(), buffer: settings.buffer },
            start.silent,
            Box::new(move |rate| for_rate.new_rate(rate)),
            Box::new(move |told| match told {
                Told::Lost => to_page.tell("sound", json!({ "lost": true })),
                Told::Playing(device) => to_page.tell("sound", json!({ "device": device })),
            }),
        );
        let keyboard = settings.midi.clone();
        let mic = crate::mic::Mic::new(home.file("takes"), tell.clone(), voice::place_of(studio.clone(), sound.meter.clone()));
        let session = Arc::new(Session {
            home,
            studio: studio.clone(),
            sound,
            settings: Mutex::new(settings),
            grants,
            work: Mutex::new(Work::default()),
            recovery: Mutex::new(recovery),
            offered: Mutex::new(offered),
            to_open: Mutex::new(started_with),
            exports: Exports::default(),
            singer: Arc::default(),
            midi: Midi::default(),
            mic,
            takes: AtomicU32::new(0),
            midi_channel: Arc::new(AtomicU32::new(0)),
            audition: AtomicU64::new(0),
            heard: Mutex::new(Vec::new()),
            tell: tell.clone(),
            quit: Arc::new(AtomicBool::new(false)),
            events: Arc::new(AtomicU64::new(0)),
        });
        let (to_page, count, meter) = (tell, session.events.clone(), session.sound.meter.clone());
        crate::pump::run(studio, session.quit.clone(), move |state| {
            count.fetch_add(1, Relaxed);
            // As the screens read it: the lateness in seconds, the rest as the engine says it. The lateness is
            // what we add ourselves: effects that look ahead, and the filter in front of a faster sound card.
            let rate = f64::from(meter.rate.load(Relaxed).max(1));
            let late = f64::from(state.latency) / rate + f64::from(meter.filter_us.load(Relaxed)) / 1e6;
            to_page.tell("engine", json!({ "at": state.at, "playing": state.playing, "load": state.load, "voices": state.voices, "strips": state.strips, "channels": state.channels, "count": state.count, "latency": late }));
        });
        // A take that ends by itself comes into the song as one that was stopped by hand.
        let to_song = Arc::downgrade(&session);
        session.mic.when_ended(Arc::new(move |take, why| {
            if let Some(session) = to_song.upgrade() {
                session.take_ended(take, why);
            }
        }));
        let keeper = session.clone();
        std::thread::Builder::new().name("vodkadaw-keeper".into()).spawn(move || keeper.keep(keyboard, start.copy_every))?;
        Ok(session)
    }

    /// The slow chores, on one thread: the keyboard of last time, a copy of unsaved work a minute, a keyboard pulled out.
    fn keep(&self, keyboard: Option<String>, every: Duration) {
        if let Some(name) = keyboard.filter(|name| midi::inputs().contains(name)) {
            let _ = self.open_keyboard(Some(name));
        }
        let mut ticks = 0u32;
        while !self.quit.load(Relaxed) {
            std::thread::sleep(Duration::from_millis(250));
            ticks += 1;
            let (stale, due) = {
                let work = hold(&self.work);
                (work.stale(), work.copy_due(every))
            };
            if stale {
                self.forget_copies();
            } else if due {
                self.copy_now();
            }
            if ticks % 12 == 0 && self.midi.lost() {
                self.tell.tell("midi", json!({ "lost": true }));
            }
        }
    }

    /// Writes a recovery copy of the project that plays. True when it is on the disk.
    pub fn copy_now(&self) -> bool {
        let Some(project) = self.studio.latest().and_then(|p| serde_json::to_value(&*p).ok()) else { return false };
        let path = hold(&self.work).path.clone();
        let done = hold(&self.recovery).keep(&project, path.as_deref(), &hold(&self.studio.store));
        hold(&self.work).copied();
        if done {
            // The takes whose sounds the copy holds need their own files no longer.
            let recovery = hold(&self.recovery);
            let store = hold(&self.studio.store);
            self.mic.safe(&|id| recovery.holds(id, &store));
        }
        done
    }

    /// Another project comes in, with sounds of its own. A take that still runs is not part of it, the takes of
    /// the old project that are safe nowhere else wait in the list again, and what the copies knew about the old
    /// sounds is void: the new ones have the same numbers.
    pub(crate) fn replace_sounds(&self, fresh: crate::files::store::Store) {
        self.mic.shelve();
        self.mic.let_go_of_placed();
        let mut recovery = hold(&self.recovery);
        *hold(&self.studio.store) = fresh;
        recovery.replaced();
        drop(recovery);
        hold(&self.work).forgot();
    }

    /// The work is on the disk, or the person left it behind: copies of it must not be offered after a crash,
    /// where taking them back and saving would put old work over the newer file.
    fn forget_copies(&self) {
        hold(&self.recovery).forget();
        hold(&self.work).forgot();
    }

    /// The sitting ends in order: the sound card closes, and the copies go, because there is nothing to offer next time.
    pub fn close(&self) {
        self.quit.store(true, Relaxed);
        self.exports.stop();
        self.singer.stop();
        self.singer.stop_fetch();
        self.midi.close();
        self.mic.close();
        self.sound.stop();
        self.studio.quit();
        // A window closed while it still asks about the work of a crash has not answered: it asks again next time.
        if !hold(&self.work).offer_open {
            hold(&self.recovery).end();
            // The same for the takes that are in this song: saved, or left behind on purpose.
            self.mic.safe(&|_| true);
        }
    }

    pub fn settings(&self) -> Settings {
        hold(&self.settings).clone()
    }
    fn change_settings(&self, change: impl FnOnce(&mut Settings)) {
        let mut settings = hold(&self.settings);
        let before = settings.clone();
        change(&mut settings);
        if *settings != before {
            settings.write(&self.home);
        }
    }

    /// True when work would be lost by closing now. The page's own word counts when it gave one.
    pub fn unsaved(&self) -> bool {
        let work = hold(&self.work);
        work.page_says_unsaved.unwrap_or_else(|| work.unsaved())
    }

    // ---- what sounds now ----

    /// The first call of the page: language in, everything it needs to draw out.
    pub fn start(&self, language: &str) -> Value {
        crate::say::set_language(language);
        // A page that was loaded again counts its revisions from the start.
        self.studio.forget();
        hold(&self.work).page_says_unsaved = None;
        let mut answer = json!({ "catalog": catalog(), "settings": self.settings(), "devices": Sound::devices() });
        if let Some(copy) = hold(&self.offered).take() {
            hold(&self.work).nothing_saved(copy.path.clone());
            if let Some(path) = &copy.path {
                self.grants.write(Path::new(path));
            }
            answer["recovered"] = json!({ "project": copy.project, "path": copy.path, "at": copy.at });
        }
        if let Some(path) = hold(&self.to_open).take() {
            answer["open"] = json!(path);
        }
        answer
    }

    pub fn sound_settings(&self, device: Option<String>, buffer: Option<u32>) -> Now {
        let wish = Wish { device: device.filter(|d| !d.is_empty()), buffer: buffer.filter(|b| (16..=16_384).contains(b)) };
        self.change_settings(|s| (s.device, s.buffer) = (wish.device.clone(), wish.buffer));
        self.sound.set(wish)
    }

    /// Waits until this project, or a newer one, plays.
    pub fn set_project(&self, project: Value, rev: u64) -> Said<Value> {
        let mark = fingerprint(&project);
        let (rev, notes) = self.studio.set_project(project_of(project)?, rev);
        hold(&self.work).changed_to(mark);
        Ok(json!({ "rev": rev, "notes": notes }))
    }

    pub fn set_param(&self, target: &Target, value: f32) {
        if value.is_finite() {
            self.studio.desk().remote.param(target, value);
        }
    }

    /// A hand takes a knob or lets it go: see `Remote::hold`.
    pub fn hold_param(&self, target: &Target, on: bool) {
        self.studio.desk().remote.hold(target, on);
    }

    pub fn transport(&self, cmd: Cmd) {
        self.studio.desk().transport(transport_of(cmd));
    }

    pub fn note(&self, channel: u32, note: u8, velocity: f32) {
        // The keyboard plays what the person last touched.
        self.midi_channel.store(channel, Relaxed);
        self.studio.desk().remote.note(channel, note, velocity);
    }

    /// Plays a sound once, past the mixer: a file of the browser, a sound of the project, a preset. `None` stops
    /// it. Reading a long file takes a moment: call it off the thread that answers the window.
    pub fn audition(&self, what: Option<Hear>) -> Said<()> {
        self.audition_turn(self.audition.load(Relaxed) + 1, what)
    }

    /// The same for wishes that may arrive out of order: `turn` grows with each one, and only the latest counts.
    pub fn audition_turn(&self, turn: u64, what: Option<Hear>) -> Said<()> {
        if self.audition.fetch_max(turn, Relaxed) >= turn {
            return Ok(());
        }
        let Some(what) = what else {
            self.audition_send(turn, None);
            return Ok(());
        };
        let sound = match what {
            Hear::Sample { sample } => hold(&self.studio.store).get(sample).map(|kept| kept.sound.clone()).ok_or_else(|| say("Este sonido no está en el proyecto.", "This sound is not in the project."))?,
            Hear::Path { path } => {
                let path = path_from_page(&path)?;
                self.grants.may_read(&path)?;
                Arc::new(crate::files::decode::read_file(&path)?.1)
            }
            Hear::Preset { preset, note } => self.taste(("preset", preset, note.unwrap_or(60), self.studio.rate() as u32))?,
            Hear::Unit { unit, note } => self.taste(("unit", unit, note.unwrap_or(60), self.studio.rate() as u32))?,
        };
        self.audition_send(turn, Some(sound));
        Ok(())
    }

    /// Looks for a newer wish with the desk in hand, so that no sound slips in behind the silence that came after it.
    fn audition_send(&self, turn: u64, sound: Option<Arc<vodkadaw_engine::Sound>>) {
        let mut desk = self.studio.desk();
        if self.audition.load(Relaxed) == turn {
            desk.remote.audition(sound);
        }
    }

    /// One key of a preset or of a plain instrument. The last few stay, so that pointing at one again sounds at once.
    fn taste(&self, key: Taste) -> Said<Arc<vodkadaw_engine::Sound>> {
        if let Some((_, sound)) = hold(&self.heard).iter().find(|(k, _)| *k == key) {
            return Ok(sound.clone());
        }
        let make = if key.0 == "unit" { hear_unit } else { hear_preset };
        let sound = Arc::new(make(self.studio.rate(), &key.1, key.2)?);
        let mut heard = hold(&self.heard);
        heard.push((key, sound.clone()));
        let extra = heard.len().saturating_sub(24);
        heard.drain(..extra);
        Ok(sound)
    }

    // ---- MIDI ----

    /// A key went down or up, on a keyboard or in a test: straight to the engine and, with its place in ticks,
    /// to the screens for recording.
    pub fn key(&self, key: midi::Key) {
        key_to(&self.studio, &self.midi_channel, &*self.tell, key);
    }

    fn open_keyboard(&self, name: Option<String>) -> Said<Option<String>> {
        let (studio, channel, to_page) = (self.studio.clone(), self.midi_channel.clone(), self.tell.clone());
        self.midi.open(name.as_deref(), move |key| key_to(&studio, &channel, &*to_page, key))
    }

    pub fn midi_inputs(&self) -> Vec<String> {
        midi::inputs()
    }

    /// Opens a keyboard by its name, or closes the open one with `None`. Answers with the name that is open.
    pub fn midi_open(&self, name: Option<String>) -> Said<Option<String>> {
        let opened = self.open_keyboard(name);
        // Remembered only when it worked or was closed by the person, so a keyboard left at home is not asked for at every start.
        if let Ok(open) = &opened {
            self.change_settings(|s| s.midi = open.clone());
        }
        opened
    }

    pub fn midi_target(&self, channel: u32) {
        self.midi_channel.store(channel, Relaxed);
    }

    // ---- export ----

    /// Starts an export and comes back at once. How far it is, and how it ended, comes as `export` events.
    pub fn export(&self, project: Value, job: Job) -> Said<()> {
        // Only to a place the person chose in a question of the system.
        self.grants.may_write(&path_from_page(&job.path)?)?;
        let project = project_of(project)?;
        let to_page = self.tell.clone();
        self.exports.start(self.studio.clone(), project, job, move |news| to_page.tell("export", serde_json::to_value(news).unwrap_or_default()))
    }

    pub fn stop_export(&self) {
        self.exports.stop();
    }

    pub fn export_is_stems(kind: Kind) -> bool {
        kind == Kind::Stems
    }
}

fn key_to(studio: &Studio, channel: &AtomicU32, tell: &dyn Tell, key: midi::Key) {
    let channel = channel.load(Relaxed);
    let at = {
        let mut desk = studio.desk();
        desk.remote.note(channel, key.note, key.velocity);
        desk.place_now()
    };
    tell.tell("midi", json!({ "note": key.note, "velocity": key.velocity, "at": at, "channel": channel }));
}
