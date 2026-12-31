//! The program's half of the engine: the remote, what was last asked of it, and the worker that turns a project
//! into a plan. Compiling takes milliseconds to seconds and must hold up neither the window nor the sound, so it
//! has a thread of its own; of several projects that arrive while it works only the newest is compiled.
use crate::files::store::Store;
use vodkadaw_engine::model::{Project, Ticks};
use vodkadaw_engine::{Engine, Mode, Remote, State, Transport, compile, engine};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

/// The remote and the choices that have to be made again when a device with another rate brings a new engine.
pub struct Desk {
    pub remote: Remote,
    mode: Mode,
    looped: Option<(Ticks, Ticks)>,
    metronome: bool,
    /// The last state that was read, for whoever needs the place without taking the levels away from the meters.
    pub seen: State,
    pub seen_at: std::time::Instant,
    /// Where the music was when a new rate brought a new engine, and whether it played: taken up again when
    /// the project has been compiled for that engine. A place means nothing to an engine without a plan.
    resume: Option<(Ticks, bool)>,
}

impl Desk {
    /// The song, or one pattern round and round.
    pub fn mode(&self) -> Mode {
        self.mode
    }
    /// The stretch of the song that goes round, when one is set. As the engine reads it: an empty one is none.
    pub fn looped(&self) -> Option<(Ticks, Ticks)> {
        self.looped.filter(|(start, end)| end > start)
    }
    pub fn transport(&mut self, t: Transport) {
        match t {
            Transport::Mode(mode) => self.mode = mode,
            Transport::Loop(range) => self.looped = range,
            Transport::Metronome(on) => self.metronome = on,
            _ => {}
        }
        self.remote.transport(t);
    }

    pub fn look(&mut self) -> State {
        self.seen = self.remote.state();
        self.seen_at = std::time::Instant::now();
        self.seen.clone()
    }

    /// The place in ticks now, reckoned on from the last look: for a key of a keyboard that goes down between two looks.
    pub fn place_now(&self) -> f64 {
        if !self.seen.playing {
            return self.seen.at;
        }
        let plan = self.remote.current();
        let ticks_a_second = plan.bpm / 60.0 * f64::from(vodkadaw_engine::model::PPQ);
        self.seen.at + self.seen_at.elapsed().as_secs_f64().min(0.25) * ticks_a_second
    }
}

struct Slot {
    /// The project to compile next, its revision as the screens count it, and its place in our own count.
    wanted: Option<(Arc<Project>, u64, u64)>,
    /// The project that plays, for a new rate, an export of what is heard, a recovery copy.
    latest: Option<(Arc<Project>, u64)>,
    /// Our own count of the projects that were taken, and how far the worker has come.
    asked: u64,
    done: u64,
    /// The highest revision the screens sent so far.
    newest: u64,
    notes: Vec<String>,
    again: bool,
    quit: bool,
}

pub struct Studio {
    pub engine: Arc<Mutex<Engine>>,
    desk: Mutex<Desk>,
    pub store: Mutex<Store>,
    slot: Mutex<Slot>,
    wake: Condvar,
    finished: Condvar,
}

pub fn hold<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // A thread that panicked while holding a lock must not take the whole program with it.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Studio {
    pub fn new(rate: u32) -> Arc<Studio> {
        let (engine, remote) = engine(rate as f32);
        let desk = Desk { remote, mode: Mode::Song, looped: None, metronome: false, seen: State::default(), seen_at: std::time::Instant::now(), resume: None };
        let studio = Arc::new(Studio {
            engine: Arc::new(Mutex::new(engine)),
            desk: Mutex::new(desk),
            store: Mutex::new(Store::default()),
            slot: Mutex::new(Slot { wanted: None, latest: None, asked: 0, done: 0, newest: 0, notes: Vec::new(), again: false, quit: false }),
            wake: Condvar::new(),
            finished: Condvar::new(),
        });
        let worker = studio.clone();
        let _ = std::thread::Builder::new().name("vodkadaw-compile".into()).spawn(move || worker.work());
        studio
    }

    pub fn desk(&self) -> MutexGuard<'_, Desk> {
        hold(&self.desk)
    }

    pub fn rate(&self) -> f32 {
        self.desk().remote.rate()
    }

    /// The sound card runs at another rate now. Gives back the engine for it; the remote is swapped here, the
    /// place and the choices are carried over, and the project is compiled again for the new rate.
    pub fn new_rate(&self, rate: u32) -> Engine {
        let (engine, remote) = engine(rate as f32);
        let mut desk = self.desk();
        let before = desk.remote.state();
        desk.remote = remote;
        let (mode, looped, metronome) = (desk.mode, desk.looped, desk.metronome);
        desk.remote.transport(Transport::Mode(mode));
        desk.remote.transport(Transport::Loop(looped));
        desk.remote.transport(Transport::Metronome(metronome));
        desk.resume = Some((before.at.max(0.0) as Ticks, before.playing));
        drop(desk);
        hold(&self.slot).again = true;
        self.wake.notify_all();
        engine
    }

    /// Hands a project to the worker and waits until it, or a newer one, plays. Gives back the revision that
    /// plays and what the engine had to leave out.
    pub fn set_project(&self, project: Project, rev: u64) -> (u64, Vec<String>) {
        let mut slot = hold(&self.slot);
        // An older one that arrives late (two calls may overtake each other) never replaces a newer one; its
        // caller waits for the newer one and gets that answer.
        if rev >= slot.newest {
            slot.newest = rev;
            slot.asked += 1;
            slot.wanted = Some((Arc::new(project), rev, slot.asked));
            self.wake.notify_all();
        }
        let mine = slot.asked;
        while slot.done < mine && !slot.quit {
            slot = self.finished.wait_timeout(slot, std::time::Duration::from_secs(30)).map(|(guard, _)| guard).unwrap_or_else(|e| e.into_inner().0);
        }
        (slot.latest.as_ref().map_or(rev, |(_, played)| *played), slot.notes.clone())
    }

    /// The project that plays.
    pub fn latest(&self) -> Option<Arc<Project>> {
        hold(&self.slot).latest.as_ref().map(|(p, _)| p.clone())
    }

    /// A new sitting (a project was opened): revisions count from the start again.
    pub fn forget(&self) {
        let mut slot = hold(&self.slot);
        (slot.wanted, slot.latest, slot.newest, slot.notes) = (None, None, 0, Vec::new());
        slot.done = slot.asked;
        self.finished.notify_all();
    }

    pub fn quit(&self) {
        hold(&self.slot).quit = true;
        self.wake.notify_all();
        self.finished.notify_all();
    }

    fn work(&self) {
        loop {
            let (project, rev, count) = {
                let mut slot = hold(&self.slot);
                loop {
                    if slot.quit {
                        return;
                    }
                    if let Some(next) = slot.wanted.take() {
                        slot.again = false;
                        break next;
                    }
                    if slot.again {
                        slot.again = false;
                        if let Some((same, rev)) = slot.latest.clone() {
                            break (same, rev, slot.done);
                        }
                    }
                    slot = self.wake.wait(slot).unwrap_or_else(|e| e.into_inner());
                }
            };
            let bank = hold(&self.store).bank();
            let notes = loop {
                let rate = self.rate();
                let plan = compile(&project, &bank, rate);
                let mut desk = self.desk();
                // The device changed its rate while we compiled: this plan is for an engine that is gone.
                if desk.remote.rate() != rate {
                    continue;
                }
                let notes = plan.notes.clone();
                desk.remote.plan(Arc::new(plan));
                if let Some((at, playing)) = desk.resume.take() {
                    desk.remote.transport(Transport::Seek(at));
                    if playing {
                        desk.remote.transport(Transport::Play);
                    }
                }
                break notes;
            };
            let mut slot = hold(&self.slot);
            slot.latest = Some((project, rev));
            slot.done = slot.done.max(count);
            slot.notes = notes;
            self.finished.notify_all();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::project::tests::small_project;

    #[test]
    fn of_several_projects_the_newest_plays_and_a_new_rate_keeps_the_place() {
        let studio = Studio::new(48_000);
        let mut hands = Vec::new();
        for rev in 1..=8u64 {
            let studio = studio.clone();
            hands.push(std::thread::spawn(move || {
                let mut project = small_project();
                project.bpm = 100.0 + rev as f64;
                studio.set_project(project, rev)
            }));
        }
        let answers: Vec<(u64, Vec<String>)> = hands.into_iter().map(|h| h.join().expect("no panic")).collect();
        assert!(answers.iter().enumerate().all(|(i, (done, _))| *done >= i as u64 + 1), "{answers:?}");
        assert_eq!(studio.latest().expect("a project plays").bpm, 108.0);
        assert_eq!(studio.desk().remote.current().bpm, 108.0);
        // An old one that comes late changes nothing.
        let mut old = small_project();
        old.bpm = 60.0;
        assert_eq!(studio.set_project(old, 3).0, 8);
        assert_eq!(studio.desk().remote.current().bpm, 108.0);

        // Play a little, then the device changes to 44.1 kHz.
        studio.desk().transport(Transport::Seek(1920));
        studio.desk().transport(Transport::Play);
        let mut out = vec![0.0f32; 4800 * 2];
        hold(&studio.engine).fill(&mut out);
        let before = studio.desk().look();
        assert!(before.playing && before.at > 1920.0, "{before:?}");
        let fresh = studio.new_rate(44_100);
        *hold(&studio.engine) = fresh;
        assert_eq!(studio.rate(), 44_100.0);
        let mut waited = 0;
        while studio.desk().remote.current().rate != 44_100.0 || studio.desk().remote.current().bpm != 108.0 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            waited += 1;
            assert!(waited < 2000, "the project was not compiled again for the new rate");
        }
        hold(&studio.engine).fill(&mut out);
        let after = studio.desk().look();
        assert!(after.playing && after.at >= before.at - 1.0, "before {before:?} after {after:?}");
        studio.quit();
    }

    fn loudness(data: &[f32]) -> (f32, f32) {
        let peak = data.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        (peak, (data.iter().map(|x| x * x).sum::<f32>() / data.len().max(1) as f32).sqrt())
    }

    /// The other tests only ask the engine where it is. This one listens: what comes out of the desk while it
    /// plays must be as long and as loud as the engine's own export of the same bars, and must stay under full
    /// scale, or a change in the engine (its ceiling, a gain) passes every test and reaches the speakers.
    #[test]
    fn what_plays_through_the_desk_sounds_like_the_export_of_the_engine() {
        const RATE: u32 = 48_000;
        const BARS: Ticks = 2 * 3840;
        // Every channel 14 dB up: together they would go far over full scale, so the ceiling has to work.
        let mut loud = crate::big::project(None);
        for channel in loud["channels"].as_array_mut().expect("channels") {
            channel["volumeDb"] = serde_json::json!(0.0);
        }
        let project = crate::project_of(loud).expect("the big project");
        let seconds = BARS as f64 / 960.0 * 60.0 / project.bpm;
        let frames = (seconds * RATE as f64) as usize;
        let studio = Studio::new(RATE);
        studio.set_project(project.clone(), 1);
        studio.desk().transport(Transport::Seek(0));
        studio.desk().transport(Transport::Play);
        // In pieces of ten milliseconds, as the sound card asks for them.
        let mut played = vec![0.0f32; frames * 2];
        for piece in played.chunks_mut(960) {
            hold(&studio.engine).fill(piece);
        }
        let at = studio.desk().look().at;
        assert!((at - BARS as f64).abs() < 40.0, "after {seconds} s the place is {at}, not {BARS}");

        let bank = vodkadaw_engine::Bank::new();
        let export = vodkadaw_engine::render(&project, &bank, RATE as f32, Some((0, BARS)), None, &mut |_| true);
        assert_eq!((export.rate, export.channels), (RATE, 2));
        assert!(export.frames() >= frames && export.seconds() < seconds + 12.0, "{} s for {seconds} s of song", export.seconds());

        let (peak, rms) = loudness(&played);
        let (export_peak, export_rms) = loudness(&export.data[..frames * 2]);
        assert!(played.iter().all(|x| x.is_finite()), "the desk gave something that is not a number");
        // Twenty-four loud channels reach the ceiling of the engine (0.9886): loud, and never over it.
        assert!(peak > 0.5 && peak <= 0.992 && export_peak <= 0.992, "peak played {peak}, exported {export_peak}");
        let apart = 20.0 * (rms / export_rms).log10();
        assert!(apart.abs() < 1.5, "played {rms} and exported {export_rms} are {apart} dB apart");
        assert!((peak / export_peak - 1.0).abs() < 0.25, "peak played {peak}, exported {export_peak}");
        studio.quit();
    }
}
