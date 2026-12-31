//! The microphone: listening, and recording a take into the song.
//!
//! Three threads share the work. The sound card's own thread only copies what it hears into a ring and says when
//! it was heard (`Feed::give`): it never waits and asks for no memory. A listener of our own empties the ring a
//! hundred times a second: it measures the level and the pitch for the screens, and while a take is recorded it
//! keeps the samples in memory and on the disk, so that a crash does not lose the take. The third is whoever
//! calls `Mic`: the commands of the screens.
//!
//! Nothing here opens a microphone by itself. `Mic::open` is called when the person presses the button that says
//! so, `Mic::close` when they leave, and every state goes to the screens, which show it for as long as it is open.
//!
//! Where a take lands in the song: a singer sings to what they hear. What they hear left the engine a moment
//! ago (the output's lateness), and what the microphone took arrives a moment later (the input's lateness). So
//! each sample of a take belongs to the place of the song that was audible when it was captured, and the take
//! starts there. A correction in milliseconds that the person sets is added, for what no program can measure.
use crate::say::{Said, say, say_with};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde::Serialize;
use serde_json::json;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};
use vodkadaw_engine::Sound;
use vodkadaw_engine::dsp::pitch::Tracker;

/// The first bytes of a take on the disk, then its rate, then its samples as they come: readable up to the last
/// one written, however the program ended.
const MARK: &[u8; 8] = b"VDKTAKE1";
/// A take is ended when it is as long as a sound of a project may be: a minute less than what opening a project
/// accepts (`files::decode`), and never more samples than fit a sound file of that reader at 24 bits. So whatever
/// was recorded can be saved, opened again and brought back after a crash. 14 minutes at 48 kHz, about 10 at 96.
pub fn longest(rate: u32) -> usize {
    let seconds = (crate::files::decode::MAX_SECONDS - 60.0).min(crate::files::decode::MAX_FILE_BYTES as f64 * 0.9 / 3.0 / f64::from(rate.max(1)));
    (seconds * f64::from(rate)) as usize
}
/// A page that says nothing for this long is gone: the microphone must not stay open behind a dead window.
const SILENT: Duration = Duration::from_secs(3);

/// Numbers that one thread writes and another reads, without either waiting.
pub struct Ring {
    cells: Vec<AtomicU32>,
    put: AtomicUsize,
    got: AtomicUsize,
}
impl Ring {
    pub fn new(len: usize) -> Ring {
        Ring { cells: (0..len.next_power_of_two()).map(|_| AtomicU32::new(0)).collect(), put: AtomicUsize::new(0), got: AtomicUsize::new(0) }
    }
    pub fn held(&self) -> usize {
        self.put.load(Relaxed).wrapping_sub(self.got.load(Relaxed))
    }
    /// Writes what fits and says how many did not.
    pub fn give(&self, block: &[f32]) -> usize {
        let put = self.put.load(Relaxed);
        let room = self.cells.len() - put.wrapping_sub(self.got.load(Relaxed));
        let take = block.len().min(room);
        for (i, v) in block[..take].iter().enumerate() {
            self.cells[(put.wrapping_add(i)) & (self.cells.len() - 1)].store(v.to_bits(), Relaxed);
        }
        self.put.store(put.wrapping_add(take), std::sync::atomic::Ordering::Release);
        block.len() - take
    }
    pub fn take(&self) -> Option<f32> {
        let got = self.got.load(Relaxed);
        if got == self.put.load(std::sync::atomic::Ordering::Acquire) {
            return None;
        }
        let v = f32::from_bits(self.cells[got & (self.cells.len() - 1)].load(Relaxed));
        self.got.store(got.wrapping_add(1), Relaxed);
        Some(v)
    }
    pub fn skip(&self, n: usize) {
        self.got.store(self.got.load(Relaxed).wrapping_add(n.min(self.held())), Relaxed);
    }
}

/// Hearing oneself: what the microphone takes, played back with the song. Off unless the person asks for it,
/// because a microphone that hears the speakers it plays through howls.
pub struct Monitor {
    on: AtomicBool,
    ring: Ring,
    rate: AtomicU32,
    /// The reader's own: where it stands between two samples, the last two samples, and whether it is running.
    part: AtomicU32,
    a: AtomicU32,
    b: AtomicU32,
    running: AtomicBool,
}
impl Monitor {
    fn new() -> Monitor {
        Monitor { on: AtomicBool::new(false), ring: Ring::new(1 << 15), rate: AtomicU32::new(48_000), part: AtomicU32::new(0), a: AtomicU32::new(0), b: AtomicU32::new(0), running: AtomicBool::new(false) }
    }
    pub fn on(&self) -> bool {
        self.on.load(Relaxed)
    }
    /// Called by the output's thread: adds the microphone to both sides of `out` (left, right, left ...), which
    /// plays at `rate`. The microphone has a clock of its own, so a little is kept in hand, and when the two
    /// drift apart a few milliseconds are dropped or waited for.
    pub fn mix(&self, out: &mut [f32], rate: u32) {
        if !self.on.load(Relaxed) {
            self.ring.skip(usize::MAX);
            self.running.store(false, Relaxed);
            return;
        }
        let from = self.rate.load(Relaxed).max(8000);
        let step = from as f32 / rate.max(8000) as f32;
        let (low, high) = (from as usize / 100, from as usize / 12);
        let held = self.ring.held();
        if !self.running.load(Relaxed) {
            if held < low * 2 {
                return;
            }
            self.running.store(true, Relaxed);
        }
        if held > high {
            self.ring.skip(held - low * 2);
        }
        let (mut part, mut a, mut b) = (f32::from_bits(self.part.load(Relaxed)), f32::from_bits(self.a.load(Relaxed)), f32::from_bits(self.b.load(Relaxed)));
        for frame in out.chunks_exact_mut(2) {
            part += step;
            while part >= 1.0 {
                let Some(next) = self.ring.take() else {
                    // Ran dry: silence until there is something in hand again.
                    self.running.store(false, Relaxed);
                    (a, b, part) = (0.0, 0.0, 0.0);
                    break;
                };
                (a, b) = (b, next);
                part -= 1.0;
            }
            let v = a + (b - a) * part.min(1.0);
            frame[0] += v;
            frame[1] += v;
        }
        self.part.store(part.to_bits(), Relaxed);
        self.a.store(a.to_bits(), Relaxed);
        self.b.store(b.to_bits(), Relaxed);
    }
}
static MONITOR: std::sync::OnceLock<Monitor> = std::sync::OnceLock::new();
/// The one way from the microphone to the speakers.
pub fn monitor() -> &'static Monitor {
    MONITOR.get_or_init(Monitor::new)
}

struct Shared {
    ring: Ring,
    rate: AtomicU32,
    /// Samples given since the microphone was opened, and those that found no room.
    given: AtomicU64,
    lost: AtomicU32,
    /// When the first sample since opening was captured, as the newest block tells it: nanoseconds since `base`.
    origin: AtomicI64,
    base: Instant,
    broken: AtomicBool,
    denied: AtomicBool,
    /// The listener let the microphone go by itself: it broke, or the page fell silent.
    over: AtomicBool,
    /// When the page last said it is there, in milliseconds since `base`, and how long it may stay silent (0: it
    /// is not asked, for the tests' made feeds).
    beat: AtomicU64,
    patience: AtomicU64,
    /// The most samples a take may have: `longest`, unless a test asked for less.
    limit: AtomicUsize,
    /// For the tests: from now on the disk takes nothing more, as a full one does.
    spoiled: AtomicBool,
}
impl Shared {
    fn new(rate: u32, patience: Duration) -> Arc<Shared> {
        Arc::new(Shared {
            ring: Ring::new(1 << 18), rate: AtomicU32::new(rate), given: AtomicU64::new(0), lost: AtomicU32::new(0), origin: AtomicI64::new(0), base: Instant::now(),
            broken: AtomicBool::new(false), denied: AtomicBool::new(false), over: AtomicBool::new(false), beat: AtomicU64::new(0), patience: AtomicU64::new(patience.as_millis() as u64), limit: AtomicUsize::new(usize::MAX), spoiled: AtomicBool::new(false),
        })
    }
}

/// The sound card's half: it gives what it heard.
#[derive(Clone)]
pub struct Feed(Arc<Shared>);
impl Feed {
    /// One block of one channel, and when its first sample was captured.
    pub fn give(&self, block: &[f32], captured: Instant) {
        let s = &self.0;
        let before = s.given.fetch_add(block.len() as u64, Relaxed);
        let rate = s.rate.load(Relaxed).max(1) as f64;
        let at = captured.saturating_duration_since(s.base).as_nanos() as i64;
        s.origin.store(at - (before as f64 / rate * 1e9) as i64, Relaxed);
        let lost = s.ring.give(block);
        if lost > 0 {
            s.lost.fetch_add(lost as u32, Relaxed);
        }
        let hear = monitor();
        if hear.on() {
            hear.ring.give(block);
        }
    }
    /// Takes through this feed end after so many samples: for the tests, which cannot sing for a quarter of an hour.
    pub fn limit(&self, samples: usize) {
        self.0.limit.store(samples, Relaxed);
    }
    /// From now on nothing more of a take can be written, as on a disk that is full: for the tests.
    pub fn spoil(&self) {
        self.0.spoiled.store(true, Relaxed);
    }
}

/// Where the song is, as the listener sees it when it looks.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub playing: bool,
    /// The place the engine has made sound up to, in ticks, and when that was read.
    pub at: f64,
    pub seen: Instant,
    pub ticks_a_second: f64,
    /// Seconds between the engine making a sample and a person hearing it.
    pub late: f64,
    /// A count-in runs: the metronome ticks and the music stands.
    pub counting: bool,
    /// `at` is a place of the song. False while one pattern goes round and round: its place says nothing about
    /// where a take belongs.
    pub in_song: bool,
    /// Where play begins when it starts over: the start of the loop, or of the song. The engine starts over
    /// when play is pressed with the play line at or behind the end of what it plays.
    pub from: f64,
}

/// A finished take.
pub struct Take {
    pub sound: Sound,
    /// Where it starts in the song, in ticks. `None` when the song did not play and nobody knows where its play
    /// line stood (a pattern went round): the screens put it where their own play line is.
    pub at: Option<f64>,
    /// Its copy on the disk, to remove once the take is safe in the project.
    pub file: Option<PathBuf>,
}

/// What ties the microphone's clock to the song's: taken in the first second in which the song played during the
/// take, and not touched after. A tempo that changes later, a jump to another place and two clocks that drift
/// apart over minutes then cannot move the start of the take.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    /// The place the engine had made at the feed's second 0, had it played all along at this tempo.
    pub offset: f64,
    pub ticks_a_second: f64,
    pub late: f64,
    /// The feed's second at which the song was first seen playing, and whether the anchor still takes looks.
    since: f64,
    open: bool,
}
impl Anchor {
    pub fn new(place: f64, seen: f64, ticks_a_second: f64, late: f64) -> Anchor {
        Anchor { offset: place - ticks_a_second * seen, ticks_a_second, late, since: seen, open: true }
    }
    /// Another look at the song, `seen` seconds into the feed.
    fn look(&mut self, p: &Place, seen: f64) {
        if !self.open {
            return;
        }
        let expected = self.offset + self.ticks_a_second * seen;
        // The largest offset is the look that came soonest after the engine made a buffer. Anything else than
        // steady play ends the looking: a stop, another tempo, a jump of more than a fifth of a second.
        let steady = p.playing && p.in_song && p.ticks_a_second == self.ticks_a_second && (p.at - expected).abs() < self.ticks_a_second * 0.2;
        if !steady || seen - self.since > 1.0 {
            self.open = false;
            return;
        }
        self.offset = self.offset.max(p.at - self.ticks_a_second * seen);
        self.late = p.late;
    }
}

/// How the music stood when the take began.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Before {
    /// The song played already: the take is a piece out of the middle and nothing of it is cut.
    Playing,
    /// The music stood, with its play line here (if that is known), and maybe a count-in ran.
    Standing { line: Option<f64>, counted: bool },
}

impl Before {
    /// How the music stands at the moment a take begins.
    fn of(p: &Place) -> Before {
        if p.playing && p.in_song { Before::Playing } else { Before::Standing { line: (!p.playing && p.in_song).then_some(p.at), counted: p.counting } }
    }
}

/// Where a take lands, from when its first sample was captured (in seconds of the feed): the place in ticks
/// (`None`: unknown, see `Take::at`) and how many samples at its start to leave out. `None` in all: there is no
/// take, only a count-in was recorded.
pub fn landing(first_captured: f64, rate: u32, anchor: Option<Anchor>, before: Before, correction: f64) -> Option<(Option<f64>, usize)> {
    let Some(a) = anchor else {
        return match before {
            // The music never began. After a count-in there is nothing but the metronome's ticks in it.
            Before::Standing { counted: true, .. } => None,
            Before::Standing { line, .. } => Some((line.map(|l| l.max(0.0)), 0)),
            Before::Playing => Some((None, 0)),
        };
    };
    let at = a.offset + a.ticks_a_second * (first_captured - a.late + correction);
    // The music began during the take, at the play line: what was sung before that (through a count-in) has no
    // place in the song. The real start is the line, not the first place the listener happened to see playing,
    // which lies some milliseconds later and would cut the attack of the first note.
    let from = match before {
        Before::Standing { line: Some(line), .. } => line.max(0.0),
        _ => 0.0,
    };
    if at >= from {
        return Some((Some(at), 0));
    }
    let drop = ((from - at) / a.ticks_a_second * f64::from(rate)).round() as usize;
    Some((Some(from), drop))
}

/// Why a take ended by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// It reached the longest a take may be.
    Limit,
    /// The microphone was pulled out or failed.
    Gone,
    /// The system took the permission away.
    Denied,
}
impl Why {
    pub fn sentence(self) -> String {
        match self {
            Why::Limit => say("La toma llegó a la duración máxima y se detuvo sola. Está en la canción; graba otra para seguir.", "The take reached the longest a take can be and stopped by itself. It is in the song; record another one to go on."),
            Why::Gone => gone(),
            Why::Denied => sentence(&cpal::Error::new(cpal::ErrorKind::PermissionDenied)),
        }
    }
}
/// Gets a take that ended by itself, to put it into the song as a stop by hand does.
pub type Ended = Arc<dyn Fn(Take, Why) + Send + Sync>;

enum Cmd {
    Record { correction: f64 },
    Stop(mpsc::Sender<Option<Take>>),
    /// The take ends and stays on the disk, for the list of takes that were not finished.
    Shelve(mpsc::Sender<()>),
    Quit,
}

/// The takes a crash left on the disk.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Left {
    pub name: String,
    pub seconds: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    pub device: String,
    pub rate: u32,
    /// What the system says the microphone is late by, in milliseconds. Often it does not know and says 0.
    pub latency_ms: f32,
}

/// Dropping what is in it ends the thread that holds the stream. The listener does so too when it lets go.
type Hold = Arc<Mutex<Option<mpsc::Sender<()>>>>;

struct Open {
    feed: Feed,
    cmds: mpsc::Sender<Cmd>,
    listener: Option<std::thread::JoinHandle<()>>,
    hold: Hold,
    keeper: Option<std::thread::JoinHandle<()>>,
    opened: Opened,
}

pub struct Mic {
    folder: PathBuf,
    tell: Arc<dyn crate::Tell>,
    place: Arc<dyn Fn() -> Place + Send + Sync>,
    open: Mutex<Option<Open>>,
    ended: Arc<Mutex<Option<Ended>>>,
    /// The file of the take that is being recorded now.
    running: Arc<Mutex<Option<PathBuf>>>,
    /// A take is being recorded. Not the same as "has a file": on a full disk a take lives in memory only, and it
    /// still has to be stopped and placed before a window closes or another project comes in.
    taking: Arc<AtomicBool>,
    /// Counts the times the microphone was told to close. One that was still opening when that was said (a page
    /// that was loaded again while Windows asked for permission) must not come up afterwards with nobody there.
    closes: AtomicU64,
    /// Takes that are in the project already, with the sounds they became. Their files stay until a save or a
    /// recovery copy holds those sounds: until then the file is the only copy on the disk.
    placed: Mutex<Vec<(Vec<u32>, PathBuf)>>,
}

impl Mic {
    /// `folder`: where takes are kept while they are recorded. `place`: where the song is.
    pub fn new(folder: PathBuf, tell: Arc<dyn crate::Tell>, place: Arc<dyn Fn() -> Place + Send + Sync>) -> Mic {
        Mic { folder, tell, place, open: Mutex::new(None), ended: Arc::new(Mutex::new(None)), running: Arc::new(Mutex::new(None)), taking: Arc::new(AtomicBool::new(false)), closes: AtomicU64::new(0), placed: Mutex::new(Vec::new()) }
    }

    /// Who gets a take that ended by itself: at the limit, or because the microphone went away.
    pub fn when_ended(&self, ended: Ended) {
        *crate::desk::hold(&self.ended) = Some(ended);
    }

    /// The names of the microphones. Looking at the list opens none of them.
    pub fn inputs() -> Vec<String> {
        let mut all: Vec<String> = cpal::default_host().input_devices().map(|list| list.map(|d| name_of(&d)).collect()).unwrap_or_default();
        all.dedup();
        all
    }

    pub fn is_open(&self) -> bool {
        self.tidy();
        crate::desk::hold(&self.open).is_some()
    }

    /// A microphone that the listener let go by itself is put away: its threads have ended or are about to.
    fn tidy(&self) {
        let mut open = crate::desk::hold(&self.open);
        if open.as_ref().is_some_and(|o| o.feed.0.over.load(Relaxed)) {
            if let Some(o) = open.take() {
                put_away(o);
            }
        }
    }

    /// The page says it is there. While a microphone is open it has to, every second: see `SILENT`.
    pub fn beat(&self) {
        if let Some(open) = crate::desk::hold(&self.open).as_ref() {
            let s = &open.feed.0;
            s.beat.store(s.base.elapsed().as_millis() as u64, Relaxed);
        }
    }

    /// Ends a running take without putting it anywhere: another project is coming in, and the take does not
    /// belong to it. It waits in the list of takes that were not finished. The screens stop and place a take
    /// before they open another project; this is for whatever gets past them.
    pub fn shelve(&self) {
        self.tidy();
        let (answer, wait) = mpsc::channel();
        let sent = crate::desk::hold(&self.open).as_ref().is_some_and(|open| self.recording() && open.cmds.send(Cmd::Shelve(answer)).is_ok());
        if sent {
            let _ = wait.recv_timeout(Duration::from_secs(5));
        }
    }

    pub fn recording(&self) -> bool {
        self.taking.load(Relaxed)
    }

    /// Opens a microphone: the named one, or the system's own. Only ever called because the person asked.
    pub fn open(&self, name: Option<String>) -> Said<Opened> {
        self.close();
        let turn = self.closes.load(Relaxed);
        let (ready, wait) = mpsc::channel();
        let (hold, held) = mpsc::channel::<()>();
        let feed = Feed(Shared::new(48_000, SILENT));
        let for_stream = feed.clone();
        // The stream lives and dies on one thread: some systems do not let it move.
        let keeper = std::thread::Builder::new().name("vodkadaw-mic".into()).spawn(move || match stream(name.as_deref(), for_stream) {
            Ok((stream, opened)) => {
                let _ = ready.send(Ok(opened));
                let _ = held.recv();
                drop(stream);
            }
            Err(e) => {
                let _ = ready.send(Err(e));
            }
        });
        let opened = match wait.recv_timeout(Duration::from_secs(8)) {
            Ok(Ok(opened)) => opened,
            Ok(Err(e)) => return Err(sentence(&e)),
            Err(_) => return Err(say("El micrófono no contestó. Prueba de nuevo, o con otro micrófono.", "The microphone did not answer. Try again, or try another one.")),
        };
        monitor().rate.store(opened.rate, Relaxed);
        if self.settle(turn, feed, opened.clone(), Some(hold), keeper.ok()) { Ok(opened) } else { Err(say("El micrófono se apagó mientras se encendía.", "The microphone was turned off while it was turning on.")) }
    }

    /// A stream that is ready becomes the open microphone, unless `close` was called since `turn` was read: then
    /// it is let go at once and nobody hears of it. False in that case.
    fn settle(&self, turn: u64, feed: Feed, opened: Opened, hold: Option<mpsc::Sender<()>>, keeper: Option<std::thread::JoinHandle<()>>) -> bool {
        let mut open = crate::desk::hold(&self.open);
        if self.closes.load(Relaxed) != turn {
            drop(open);
            drop(hold);
            if let Some(t) = keeper {
                let _ = t.join();
            }
            return false;
        }
        *open = Some(self.listen(feed, opened, hold, keeper));
        true
    }

    /// A made microphone that the system takes `slow` to open: its feed exists that long before anybody listens.
    #[cfg(test)]
    fn open_made_slowly(&self, rate: u32, patience: Duration, slow: Duration) -> Feed {
        self.close();
        let turn = self.closes.load(Relaxed);
        let feed = Feed(Shared::new(rate, patience));
        std::thread::sleep(slow);
        self.settle(turn, feed.clone(), Opened { device: "made".into(), rate, latency_ms: 0.0 }, None, None);
        feed
    }

    /// Listens to a feed that something else fills: the tests, which have no microphone and must not open one.
    pub fn open_made(&self, rate: u32) -> Feed {
        self.close();
        self.open_made_for(rate, Duration::ZERO)
    }
    /// The same, with a page that has to say it is there at least every `patience`.
    pub fn open_made_for(&self, rate: u32, patience: Duration) -> Feed {
        self.close();
        let feed = Feed(Shared::new(rate, patience));
        self.settle(self.closes.load(Relaxed), feed.clone(), Opened { device: "made".into(), rate, latency_ms: 0.0 }, None, None);
        feed
    }

    fn listen(&self, feed: Feed, opened: Opened, hold: Option<mpsc::Sender<()>>, keeper: Option<std::thread::JoinHandle<()>>) -> Open {
        let (cmds, inbox) = mpsc::channel();
        let hold: Hold = Arc::new(Mutex::new(hold));
        // The page's patience runs from now, when listening begins: not from the moment the system was asked for
        // the microphone, which can take longer than that patience (a question about permission, a slow driver).
        feed.0.beat.store(feed.0.base.elapsed().as_millis() as u64, Relaxed);
        let ears = Ears {
            shared: feed.0.clone(), folder: self.folder.clone(), tell: self.tell.clone(), place: self.place.clone(), device: opened.device.clone(),
            ended: self.ended.clone(), running: self.running.clone(), taking: self.taking.clone(), hold: hold.clone(),
        };
        let listener = std::thread::Builder::new().name("vodkadaw-listen".into()).spawn(move || listen(ears, inbox)).ok();
        self.tell.tell("voice", json!({ "open": true, "device": opened.device, "rate": opened.rate, "hear": false }));
        Open { feed, cmds, listener, hold, keeper, opened }
    }

    /// Lets the microphone go. A take that is being recorded ends and is lost to the song, but stays on the disk.
    pub fn close(&self) {
        self.closes.fetch_add(1, Relaxed);
        self.tidy();
        let Some(open) = crate::desk::hold(&self.open).take() else { return };
        monitor().on.store(false, Relaxed);
        put_away(open);
        self.tell.tell("voice", json!({ "open": false, "hear": false }));
    }

    pub fn opened(&self) -> Option<Opened> {
        self.tidy();
        crate::desk::hold(&self.open).as_ref().map(|o| o.opened.clone())
    }

    /// Hearing oneself through the program, or not. Only while a microphone is open.
    pub fn hear(&self, on: bool) {
        monitor().on.store(on && self.is_open(), Relaxed);
    }

    /// Starts a take. `correction_ms`: later (above 0) or earlier than the program reckons.
    pub fn record(&self, correction_ms: f64) -> Said<()> {
        self.tidy();
        let open = crate::desk::hold(&self.open);
        let Some(open) = open.as_ref() else { return Err(not_open()) };
        if open.feed.0.broken.load(Relaxed) {
            return Err(gone());
        }
        let correction = if correction_ms.is_finite() { correction_ms.clamp(-500.0, 500.0) / 1000.0 } else { 0.0 };
        open.cmds.send(Cmd::Record { correction }).map_err(|_| gone())
    }

    /// Ends the take and gives it back. `None` when none was being recorded or nothing was heard.
    pub fn stop(&self) -> Said<Option<Take>> {
        let (answer, wait) = mpsc::channel();
        self.tidy();
        {
            let open = crate::desk::hold(&self.open);
            let Some(open) = open.as_ref() else { return Err(not_open()) };
            open.cmds.send(Cmd::Stop(answer)).map_err(|_| gone())?;
        }
        wait.recv_timeout(Duration::from_secs(10)).map_err(|_| gone())
    }

    /// Takes that did not come into a song: the program ended while they were recorded, or the window was gone.
    /// Not the take that is being recorded now, and not those that are in the project already and only wait for
    /// a save (`keep_until_safe`).
    pub fn left(&self) -> Vec<Left> {
        let running = crate::desk::hold(&self.running).clone();
        let placed: Vec<PathBuf> = crate::desk::hold(&self.placed).iter().map(|(_, path)| path.clone()).collect();
        let mut all: Vec<Left> = std::fs::read_dir(&self.folder)
            .map(|list| {
                list.flatten()
                    .filter(|e| running.as_ref() != Some(&e.path()) && !placed.contains(&e.path()))
                    .filter_map(|e| {
                        let (rate, bytes) = header(&e.path())?;
                        Some(Left { name: e.file_name().to_string_lossy().into_owned(), seconds: bytes as f64 / 4.0 / rate as f64 })
                    })
                    .collect()
            })
            .unwrap_or_default();
        all.sort_by(|a, b| a.name.cmp(&b.name));
        all
    }
    /// The take in this file became these sounds of the project. The file stays, unseen, until `safe` says so.
    pub fn keep_until_safe(&self, samples: Vec<u32>, file: PathBuf) {
        crate::desk::hold(&self.placed).push((samples, file));
    }
    /// The project these takes are in is gone from the window, and they were safe nowhere else: they wait in the
    /// list of takes again. Their numbers mean other sounds in the project that comes.
    pub fn let_go_of_placed(&self) {
        crate::desk::hold(&self.placed).clear();
    }
    /// Removes the files of takes whose sounds are all safe elsewhere on the disk.
    pub fn safe(&self, is: &dyn Fn(u32) -> bool) {
        crate::desk::hold(&self.placed).retain(|(samples, file)| {
            let all = samples.iter().all(|id| is(*id));
            if all {
                let _ = std::fs::remove_file(file);
            }
            !all
        });
    }
    /// The file of a take that waits in the list.
    pub fn path_left(&self, name: &str) -> Said<PathBuf> {
        self.left_path(name)
    }
    pub fn read_left(&self, name: &str) -> Said<Sound> {
        read_take(&self.left_path(name)?).ok_or_else(|| say("Esa grabación ya no se puede leer.", "That recording can no longer be read."))
    }
    pub fn drop_left(&self, name: &str) {
        if let Ok(path) = self.left_path(name) {
            let _ = std::fs::remove_file(path);
        }
    }
    fn left_path(&self, name: &str) -> Said<PathBuf> {
        // Only a plain name of a take in our own folder: never a way out of it.
        let plain = Path::new(name).file_name().is_some_and(|n| n == name) && name.ends_with(".take");
        let path = self.folder.join(name);
        // Nor the take that is growing right now, or one that is in the project already.
        let busy = crate::desk::hold(&self.running).as_ref() == Some(&path) || crate::desk::hold(&self.placed).iter().any(|(_, p)| *p == path);
        if plain && !busy { Ok(path) } else { Err(say("Esa grabación no existe.", "There is no such recording.")) }
    }
}

impl Drop for Mic {
    fn drop(&mut self) {
        self.close();
    }
}

/// Ends the threads of a microphone: the one that holds the stream first, so the system shows it as free.
fn put_away(mut open: Open) {
    drop(crate::desk::hold(&open.hold).take());
    if let Some(t) = open.keeper.take() {
        let _ = t.join();
    }
    let _ = open.cmds.send(Cmd::Quit);
    if let Some(t) = open.listener.take() {
        let _ = t.join();
    }
}

fn unwritten() -> String {
    say(
        "La toma no se puede escribir en el disco (¿está lleno?). Sigue en la memoria: detenla para ponerla en la canción.",
        "The take cannot be written to the disk (is it full?). It goes on in memory: stop it to put it into the song.",
    )
}

fn not_open() -> String {
    say("El micrófono está apagado. Enciéndelo primero.", "The microphone is off. Turn it on first.")
}
fn gone() -> String {
    say("El micrófono se desconectó y se apagó. Lo grabado hasta ahí está guardado.", "The microphone was disconnected and is off now. What was recorded until then is kept.")
}

/// A failure of the system, as a sentence that says what to do.
fn sentence(e: &cpal::Error) -> String {
    match e.kind() {
        cpal::ErrorKind::PermissionDenied => say(
            "Windows no deja que este programa use el micrófono. Abre Configuración › Privacidad y seguridad › Micrófono y permite el acceso a las aplicaciones de escritorio.",
            "Windows does not let this program use the microphone. Open Settings › Privacy & security › Microphone and allow access for desktop apps.",
        ),
        cpal::ErrorKind::DeviceNotAvailable | cpal::ErrorKind::HostUnavailable => say("No hay ningún micrófono conectado, o el que elegiste ya no está.", "No microphone is connected, or the one you chose is gone."),
        cpal::ErrorKind::DeviceBusy => say("Otro programa tiene ocupado el micrófono. Ciérralo y prueba de nuevo.", "Another program is using the microphone. Close it and try again."),
        _ => say_with("No se pudo abrir el micrófono.", "The microphone could not be opened.", e),
    }
}

fn name_of(device: &cpal::Device) -> String {
    device.description().map(|d| d.name().to_string()).unwrap_or_else(|_| "?".into())
}

fn stream(name: Option<&str>, feed: Feed) -> Result<(cpal::Stream, Opened), cpal::Error> {
    let host = cpal::default_host();
    let named = name.filter(|n| !n.is_empty()).and_then(|want| host.input_devices().ok()?.find(|d| name_of(d) == want));
    // A microphone that was chosen and is gone is said so: another one is not opened behind the person's back.
    let device = match (name.filter(|n| !n.is_empty()), named) {
        (Some(_), None) => return Err(cpal::Error::new(cpal::ErrorKind::DeviceNotAvailable)),
        (_, Some(d)) => d,
        (None, None) => host.default_input_device().ok_or(cpal::Error::new(cpal::ErrorKind::DeviceNotAvailable))?,
    };
    let supported = device.default_input_config()?;
    let format = supported.sample_format();
    let config = supported.config();
    feed.0.rate.store(config.sample_rate, Relaxed);
    let late = Arc::new(AtomicU32::new(0));
    let stream = match format {
        cpal::SampleFormat::F32 => input::<f32>(&device, config.clone(), feed.clone(), late.clone()),
        cpal::SampleFormat::I16 => input::<i16>(&device, config.clone(), feed.clone(), late.clone()),
        cpal::SampleFormat::U16 => input::<u16>(&device, config.clone(), feed.clone(), late.clone()),
        cpal::SampleFormat::I32 => input::<i32>(&device, config.clone(), feed.clone(), late.clone()),
        cpal::SampleFormat::U8 => input::<u8>(&device, config.clone(), feed.clone(), late.clone()),
        _ => Err(cpal::Error::new(cpal::ErrorKind::UnsupportedConfig)),
    }?;
    stream.play()?;
    Ok((stream, Opened { device: name_of(&device), rate: config.sample_rate, latency_ms: late.load(Relaxed) as f32 / 1000.0 }))
}

fn input<T: cpal::SizedSample>(device: &cpal::Device, config: cpal::StreamConfig, feed: Feed, late: Arc<AtomicU32>) -> Result<cpal::Stream, cpal::Error>
where
    f32: cpal::FromSample<T>,
{
    let channels = usize::from(config.channels).max(1);
    // Made here, before the stream runs: the callback itself never asks for memory.
    let mut mono = vec![0f32; 4096];
    let shared = feed.0.clone();
    let data = move |block: &[T], info: &cpal::InputCallbackInfo| {
        let stamp = info.timestamp();
        // How long ago the first sample of this block was captured. A device that claims more than half a second is wrong.
        let ago = stamp.callback.saturating_duration_since(stamp.capture).min(Duration::from_millis(500));
        late.store(ago.as_micros() as u32, Relaxed);
        let mut captured = Instant::now().checked_sub(ago).unwrap_or_else(Instant::now);
        for part in block.chunks(mono.len() * channels) {
            let frames = part.len() / channels;
            for (to, frame) in mono.iter_mut().zip(part.chunks_exact(channels)) {
                // All channels of the microphone as one: a voice is one voice.
                *to = frame.iter().map(|v| <f32 as cpal::FromSample<T>>::from_sample_(*v)).sum::<f32>() / channels as f32;
            }
            feed.give(&mono[..frames], captured);
            captured += Duration::from_secs_f64(frames as f64 / f64::from(config.sample_rate.max(1)));
        }
    };
    let failed = move |error: cpal::Error| match error.kind() {
        cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied | cpal::ErrorKind::DeviceChanged => {}
        kind => {
            shared.denied.store(kind == cpal::ErrorKind::PermissionDenied, Relaxed);
            shared.broken.store(true, Relaxed);
        }
    };
    device.build_input_stream(config, data, failed, Some(Duration::from_secs(3)))
}

fn header(path: &Path) -> Option<(u32, u64)> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).ok()?;
    let mut head = [0u8; 12];
    file.read_exact(&mut head).ok()?;
    let rate = u32::from_le_bytes(head[8..12].try_into().ok()?);
    (&head[..8] == MARK && (8000..=384_000).contains(&rate)).then(|| (rate, file.metadata().map_or(0, |m| m.len().saturating_sub(12))))
}

/// A take from the disk, up to its last whole sample.
pub fn read_take(path: &Path) -> Option<Sound> {
    let (rate, _) = header(path)?;
    let bytes = std::fs::read(path).ok()?;
    let data: Vec<f32> = bytes[12..].chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).map(|v| if v.is_finite() { v.clamp(-4.0, 4.0) } else { 0.0 }).collect();
    (!data.is_empty()).then(|| Sound::new(rate, 1, data))
}

/// A take that is stopped this soon (in seconds) after its count-in, without any music, was stopped during the count-in.
const CUT_SHORT: f64 = 0.3;

struct Recording {
    data: Vec<f32>,
    file: Option<(std::io::BufWriter<std::fs::File>, PathBuf)>,
    /// When its first sample was captured, in seconds since the feed's start.
    first: f64,
    correction: f64,
    before: Before,
    anchor: Option<Anchor>,
    flushed: Instant,
    /// The disk took nothing more at some point: the take goes on in memory, and the person was told.
    unwritten: bool,
    /// The file the take was to be written to, also when it could not be made.
    planned: PathBuf,
    /// When the song was last looked at, and when a count-in was last seen running, in seconds since the feed's start.
    looked: f64,
    counted: Option<f64>,
}
impl Recording {
    /// Another look at where the song is.
    fn look(&mut self, p: &Place, seen: f64) {
        self.looked = seen;
        if p.counting {
            self.counted = Some(seen);
        }
        match (&mut self.anchor, &mut self.before) {
            (Some(anchor), _) => anchor.look(p, seen),
            (None, before) if p.playing && p.in_song => {
                // Play was pressed with the play line at or behind the end of the song or of the loop: the engine
                // started over. The music began there, not at the line that stood.
                if let Before::Standing { line: Some(line), .. } = before {
                    if p.at < *line {
                        *line = p.from.min(p.at);
                    }
                }
                self.anchor = Some(Anchor::new(p.at, seen, p.ticks_a_second, p.late));
            }
            (None, Before::Standing { line, counted }) => {
                *counted |= p.counting;
                // The play line while the music stands. A pattern that goes round has none.
                if !p.playing && p.in_song {
                    *line = Some(p.at);
                }
            }
            (None, Before::Playing) => {}
        }
    }
    /// The take is on the disk whole, and stays there. One that could not be written while it was sung is written
    /// now in one piece: the disk may have room again, and otherwise nothing of it would be left.
    fn shelve(mut self, rate: u32) -> Option<PathBuf> {
        let written = self.file.take().and_then(|(mut file, path)| file.flush().ok().map(|()| path)).filter(|_| !self.unwritten);
        written.or_else(|| {
            let mut bytes = Vec::with_capacity(12 + self.data.len() * 4);
            bytes.extend_from_slice(MARK);
            bytes.extend_from_slice(&rate.to_le_bytes());
            bytes.extend(self.data.iter().flat_map(|x| x.to_le_bytes()));
            (!self.data.is_empty() && std::fs::write(&self.planned, bytes).is_ok()).then(|| self.planned.clone())
        })
    }
    /// The take as it goes into the song. `None` when nothing worth keeping was recorded: then its file goes too,
    /// a voice that nobody will ask for must not lie on the disk.
    fn finish(mut self, rate: u32) -> Option<Take> {
        // Its file is named also when the last of it could not be written: what is in it is all a crash would
        // leave of the take, and it goes when the take is safe in the project like any other.
        let path = self.file.take().map(|(mut file, path)| {
            let _ = file.flush();
            path
        });
        // After a count-in with no music there is nothing but the wait in it. Unless the count-in is over and
        // the take went on (over a pattern that goes round, say): then it is a take, without a place. The page
        // pauses the song a moment before it stops the take, so a count-in that ended just now was cut short by it.
        let waiting = self.counted.is_some_and(|at| self.looked - at < CUT_SHORT);
        let landed = landing(self.first, rate, self.anchor, self.before, self.correction).or((!waiting).then_some((None, 0)));
        let moment = rate as usize / 20;
        let kept = landed.and_then(|(at, drop)| {
            let all = std::mem::take(&mut self.data);
            if all.len() <= moment {
                return None;
            }
            // A take of more than a moment is never thrown away because the reckoning cut all of it: then the
            // reckoning is what is wrong. It comes whole, without a place, and the person puts it where it belongs.
            if all.len() - drop.min(all.len()) <= moment {
                return Some((None, all));
            }
            Some((at, all.into_iter().skip(drop).collect()))
        });
        match kept {
            Some((at, data)) => Some(Take { sound: Sound::new(rate, 1, data), at, file: path }),
            None => {
                if let Some(path) = path {
                    let _ = std::fs::remove_file(path);
                }
                None
            }
        }
    }
}

/// What the listener works with.
struct Ears {
    shared: Arc<Shared>,
    folder: PathBuf,
    tell: Arc<dyn crate::Tell>,
    place: Arc<dyn Fn() -> Place + Send + Sync>,
    device: String,
    ended: Arc<Mutex<Option<Ended>>>,
    running: Arc<Mutex<Option<PathBuf>>>,
    taking: Arc<AtomicBool>,
    hold: Hold,
}

fn listen(ears: Ears, inbox: mpsc::Receiver<Cmd>) {
    let Ears { shared, folder, tell, place, device, ended: to_song, running, taking, hold } = ears;
    let rate = shared.rate.load(Relaxed).max(8000);
    let mut tracker = Tracker::new(rate as f32);
    let mut taken = 0u64;
    let mut take: Option<Recording> = None;
    let (mut peak, mut power, mut count, mut hz) = (0f32, 0f64, 0usize, 0f32);
    let mut told = Instant::now();
    // The earliest any of the last looks puts the feed's first sample: a block that came late says too late.
    let mut origins = [i64::MAX; 64];
    let mut look = 0usize;
    let seconds = |at: Instant| at.saturating_duration_since(shared.base).as_secs_f64();
    let hand_over = |take: Take, why: Why| {
        // Without anybody to give it to, the take stays on the disk and is offered in the list.
        let to = crate::desk::hold(&to_song).clone();
        if let Some(to) = to {
            to(take, why);
        }
    };
    loop {
        std::thread::sleep(Duration::from_millis(10));
        if shared.given.load(Relaxed) > 0 {
            origins[look % origins.len()] = shared.origin.load(Relaxed);
            look += 1;
        }
        let limit = longest(rate).min(shared.limit.load(Relaxed));
        let mut asked: Option<mpsc::Sender<Option<Take>>> = None;
        let mut shelved: Option<mpsc::Sender<()>> = None;
        let mut quit = false;
        for cmd in inbox.try_iter() {
            match cmd {
                Cmd::Record { correction } => {
                    if take.is_some() {
                        continue;
                    }
                    let _ = std::fs::create_dir_all(&folder);
                    let path = folder.join(format!("{:020}.take", crate::files::recent::now_ms()));
                    let file = std::fs::File::create(&path).ok().map(std::io::BufWriter::new).and_then(|mut f| {
                        f.write_all(MARK).ok()?;
                        f.write_all(&rate.to_le_bytes()).ok()?;
                        Some((f, path.clone()))
                    });
                    *crate::desk::hold(&running) = file.as_ref().map(|(_, path)| path.clone());
                    let origin = origins.iter().copied().min().filter(|o| *o != i64::MAX).unwrap_or_else(|| shared.base.elapsed().as_nanos() as i64 - (taken as f64 / rate as f64 * 1e9) as i64);
                    let lost = shared.lost.load(Relaxed) as u64;
                    let first = origin as f64 / 1e9 + (taken + shared.ring.held() as u64 + lost) as f64 / rate as f64;
                    // What is still in the ring was heard before the button: it is not part of the take.
                    shared.ring.skip(usize::MAX);
                    let p = place();
                    let before = Before::of(&p);
                    let mut fresh = Recording { data: Vec::new(), file, first, correction, before, anchor: None, flushed: Instant::now(), unwritten: false, planned: path, looked: first, counted: p.counting.then_some(first) };
                    fresh.look(&p, seconds(p.seen));
                    take = Some(fresh);
                    taking.store(true, Relaxed);
                }
                Cmd::Stop(answer) => asked = Some(answer),
                Cmd::Shelve(answer) => shelved = Some(answer),
                Cmd::Quit => quit = true,
            }
        }
        if let Some(t) = take.as_mut() {
            let p = place();
            t.look(&p, seconds(p.seen));
        }
        let mut written = true;
        while let Some(x) = shared.ring.take() {
            taken += 1;
            peak = peak.max(x.abs());
            power += f64::from(x) * f64::from(x);
            count += 1;
            if let Some(heard) = tracker.push(x) {
                hz = heard.hz;
            }
            if let Some(t) = take.as_mut().filter(|t| t.data.len() < limit) {
                t.data.push(x);
                if let Some((file, _)) = t.file.as_mut().filter(|_| !t.unwritten) {
                    written &= file.write_all(&x.to_le_bytes()).is_ok();
                }
            }
        }
        if let Some(t) = take.as_mut() {
            // Once a second what was recorded goes to the disk for good.
            if t.flushed.elapsed() > Duration::from_secs(1) {
                if let Some((file, _)) = t.file.as_mut().filter(|_| !t.unwritten) {
                    written &= file.flush().is_ok();
                }
                t.flushed = Instant::now();
            }
            written &= t.file.is_some() && !shared.spoiled.load(Relaxed);
            if !written && !t.unwritten {
                // Said once, at once: until it is stopped this take is safe from nothing, and the person can
                // still stop it and have it in the song.
                t.unwritten = true;
                tell.tell("voice", json!({ "open": true, "device": device, "recording": true, "hear": monitor().on(), "trouble": unwritten() }));
            }
        }
        let broken = shared.broken.load(Relaxed);
        let patience = shared.patience.load(Relaxed);
        let silent = patience > 0 && (shared.base.elapsed().as_millis() as u64).saturating_sub(shared.beat.load(Relaxed)) > patience;
        let full = take.as_ref().is_some_and(|t| t.data.len() >= limit);
        if asked.is_some() || shelved.is_some() || quit || broken || silent || full {
            let done = take.take();
            *crate::desk::hold(&running) = None;
            taking.store(false, Relaxed);
            if let Some(answer) = asked {
                let _ = answer.send(done.and_then(|t| t.finish(rate)));
            } else if quit || silent || shelved.is_some() {
                // Nobody is there to put it into a song: it stays on the disk and is offered next time.
                done.map(|t| t.shelve(rate));
                if let Some(answer) = shelved {
                    let _ = answer.send(());
                }
            } else if let Some(t) = done.and_then(|t| t.finish(rate)) {
                hand_over(t, if !broken { Why::Limit } else if shared.denied.load(Relaxed) { Why::Denied } else { Why::Gone });
            }
        }
        if quit {
            return;
        }
        if broken || silent {
            // The microphone is let go here and now, and the screens are told: a sign that says "on" over a
            // microphone that is gone, or an open microphone behind a window that is gone, are both wrong.
            monitor().on.store(false, Relaxed);
            drop(crate::desk::hold(&hold).take());
            shared.over.store(true, Relaxed);
            let why = if silent && !broken {
                say("La ventana dejó de responder y el micrófono se apagó.", "The window stopped answering, so the microphone was turned off.")
            } else if shared.denied.load(Relaxed) {
                Why::Denied.sentence()
            } else {
                Why::Gone.sentence()
            };
            tell.tell("voice", json!({ "open": false, "hear": false, "why": why }));
            return;
        }
        if told.elapsed() >= Duration::from_millis(40) {
            told = Instant::now();
            let level = if count > 0 { (power / count as f64).sqrt() as f32 } else { 0.0 };
            tell.tell("voice", json!({ "open": true, "device": device, "level": level, "peak": peak, "hz": hz, "hear": monitor().on(), "recording": take.is_some(), "seconds": take.as_ref().map_or(0.0, |t| t.data.len() as f64 / rate as f64) }));
            (peak, power, count) = (0.0, 0.0, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quiet() -> Arc<dyn crate::Tell> {
        Arc::new(|_: &str, _: serde_json::Value| {})
    }
    fn folder(name: &str) -> PathBuf {
        let f = std::env::temp_dir().join(format!("vodkadaw-mic-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&f);
        f
    }
    /// Feeds a tone as a sound card would: blocks of 10 ms, each handed over when it is complete or later, and each
    /// saying when its first sample was captured. `clock`: when sample 0 was captured. Gives back the next sample.
    fn sing(feed: &Feed, rate: u32, seconds: f64, from: u64, clock: Instant) -> u64 {
        let block = rate as usize / 100;
        let mut n = from;
        while ((n - from) as f64) < seconds * rate as f64 {
            let data: Vec<f32> = (0..block).map(|i| ((n + i as u64) as f32 * 220.0 * std::f32::consts::TAU / rate as f32).sin() * 0.4).collect();
            let captured = clock + Duration::from_secs_f64(n as f64 / rate as f64);
            std::thread::sleep((captured + Duration::from_millis(10)).saturating_duration_since(Instant::now()));
            feed.give(&data, captured);
            n += block as u64;
        }
        n
    }

    #[test]
    fn a_ring_gives_back_what_it_got_and_never_more_than_it_holds() {
        let ring = Ring::new(8);
        assert_eq!(ring.give(&[1.0, 2.0, 3.0]), 0);
        assert_eq!((ring.take(), ring.held()), (Some(1.0), 2));
        assert_eq!(ring.give(&[4.0; 10]), 4, "six fit beside the two that wait");
        ring.skip(usize::MAX);
        assert_eq!((ring.take(), ring.held()), (None, 0));
    }

    #[test]
    fn a_take_lands_where_the_singer_heard_the_song() {
        // The song plays 1920 ticks a second (120 beats a minute). At second 10 the engine had made sound up to
        // tick 5000; the speakers are 30 ms behind the engine. A sample captured at second 10.5 was sung to
        // what was audible then: 5000 + 1920 * (0.5 - 0.03).
        let anchor = Anchor::new(5000.0, 10.0, 1920.0, 0.03);
        let heard = 5000.0 + 1920.0 * 0.47;
        // The song played already when the take began: nothing is cut, not even what lies before the first place
        // the listener saw (the engine is always a little ahead of the ear, and that was the first note's attack).
        let (at, drop) = landing(10.5, 48_000, Some(anchor), Before::Playing, 0.0).expect("a take");
        assert!((at.expect("a place") - heard).abs() < 1e-6 && drop == 0, "{at:?} {drop}");
        // The person's own correction moves it: 20 ms later.
        let later = landing(10.5, 48_000, Some(anchor), Before::Playing, 0.02).expect("a take").0.expect("a place");
        assert!((later - at.expect("a place") - 38.4).abs() < 1e-6);
        // A take that began in the count-in loses what came before the music, and starts exactly on the play
        // line: here the line stood at tick 6382.4, a quarter of a second after the take's first sample.
        let (at, drop) = landing(10.5, 48_000, Some(anchor), Before::Standing { line: Some(heard + 480.0), counted: true }, 0.0).expect("a take");
        assert_eq!((at, drop), (Some(heard + 480.0), 12_000));
        // The music began before the first sample was sung: nothing is cut.
        let (at, drop) = landing(10.5, 48_000, Some(anchor), Before::Standing { line: Some(heard - 100.0), counted: true }, 0.0).expect("a take");
        assert!((at.expect("a place") - heard).abs() < 1e-6 && drop == 0, "{at:?} {drop}");
        // Nothing played: the take lies where the play line stands.
        assert_eq!(landing(3.0, 48_000, None, Before::Standing { line: Some(7680.0), counted: false }, 0.0), Some((Some(7680.0), 0)));
        // Stopped while the count-in still ran: there is no take, only the metronome was recorded.
        assert_eq!(landing(3.0, 48_000, None, Before::Standing { line: Some(7680.0), counted: true }, 0.0), None);
        // A pattern went round, the song never played: nobody here knows where the take belongs.
        assert_eq!(landing(3.0, 48_000, None, Before::Standing { line: None, counted: false }, 0.0), Some((None, 0)));
        // A take from the very start of the song cannot begin before it.
        let (at, drop) = landing(0.01, 48_000, Some(Anchor::new(0.0, 0.0, 1920.0, 0.03)), Before::Playing, 0.0).expect("a take");
        assert_eq!((at, drop), (Some(0.0), 960));
    }

    fn at(playing: bool, place: f64, ticks_a_second: f64) -> Place {
        Place { playing, at: place, seen: Instant::now(), ticks_a_second, late: 0.03, counting: false, in_song: true, from: 0.0 }
    }

    #[test]
    fn the_anchor_is_taken_in_the_first_second_and_not_moved_by_what_comes_later() {
        let mut anchor = Anchor::new(5000.0, 10.0, 1920.0, 0.03);
        let first = anchor.offset;
        // A look that came sooner after the engine made its buffer says a later place for the same moment.
        anchor.look(&at(true, 5000.0 + 1920.0 * 0.2 + 15.0, 1920.0), 10.2);
        assert!((anchor.offset - first - 15.0).abs() < 1e-9);
        let held = anchor;
        // The tempo changes: the looking ends, and nothing after it counts, not even the old tempo again.
        anchor.look(&at(true, 5000.0 + 1920.0 * 0.3 + 40.0, 2000.0), 10.3);
        anchor.look(&at(true, 5000.0 + 1920.0 * 0.4 + 60.0, 1920.0), 10.4);
        assert_eq!(anchor.offset, held.offset);
        assert_eq!(anchor.ticks_a_second, 1920.0);
        // A jump to another place ends it as well.
        let mut anchor = held;
        anchor.open = true;
        anchor.look(&at(true, 20_000.0, 1920.0), 10.5);
        anchor.look(&at(true, 20_000.0 + 192.0 + 50.0, 1920.0), 10.6);
        assert_eq!(anchor.offset, held.offset);
        // And so does time: two clocks that drift apart over a long take do not pull its start along.
        let mut anchor = Anchor::new(5000.0, 10.0, 1920.0, 0.03);
        anchor.look(&at(true, 5000.0 + 1920.0 * 2.0 + 30.0, 1920.0), 12.0);
        anchor.look(&at(true, 5000.0 + 1920.0 * 2.1 + 30.0, 1920.0), 12.1);
        assert_eq!(anchor.offset, first);
    }

    /// A song that plays from the start of the test; `change` sets a new tempo and a jump from then on.
    fn song(started: Instant, change: Arc<Mutex<Option<(Instant, f64, f64)>>>) -> Arc<dyn Fn() -> Place + Send + Sync> {
        Arc::new(move || {
            let now = Instant::now();
            let (place, ticks_a_second) = match *change.lock().expect("the change") {
                None => ((now - started).as_secs_f64() * 1920.0, 1920.0),
                Some((when, tempo, jump)) => ((when - started).as_secs_f64() * 1920.0 + jump + (now - when).as_secs_f64() * tempo, tempo),
            };
            Place { playing: true, at: place, seen: now, ticks_a_second, late: 0.0, counting: false, in_song: true, from: 0.0 }
        })
    }

    #[test]
    fn a_tempo_change_or_a_jump_during_the_take_does_not_move_its_start() {
        for (name, tempo, jump) in [("tempo", 2400.0, 0.0), ("jump", 1920.0, 7680.0)] {
            let started = Instant::now();
            let change = Arc::new(Mutex::new(None));
            let mic = Mic::new(folder(name), quiet(), song(started, change.clone()));
            let feed = mic.open_made(8000);
            let clock = Instant::now();
            let n = sing(&feed, 8000, 0.3, 0, clock);
            mic.record(0.0).expect("recording");
            // Before the first second of the take is over, so the looking is ended by the change itself.
            let n = sing(&feed, 8000, 0.4, n, clock);
            *change.lock().expect("the change") = Some((Instant::now(), tempo, jump));
            let n = sing(&feed, 8000, 0.8, n, clock);
            let take = mic.stop().expect("open").expect("a take");
            let first = clock.duration_since(started).as_secs_f64() + n as f64 / 8000.0 - take.sound.seconds();
            let wanted = first * 1920.0;
            let landed = take.at.expect("a place");
            assert!((landed - wanted).abs() < 20.0, "{name}: the take lands at tick {landed:.0}, it was sung from tick {wanted:.0}");
            let _ = std::fs::remove_dir_all(folder(name));
        }
    }

    type Events = Arc<Mutex<Vec<(String, serde_json::Value)>>>;
    fn noting() -> (Events, Arc<dyn crate::Tell>) {
        let events: Events = Arc::new(Mutex::new(Vec::new()));
        let seen = events.clone();
        (events, Arc::new(move |name: &str, what: serde_json::Value| seen.lock().expect("events").push((name.to_string(), what))))
    }
    fn standing(line: f64) -> Arc<dyn Fn() -> Place + Send + Sync> {
        Arc::new(move || Place { playing: false, at: line, seen: Instant::now(), ticks_a_second: 1920.0, late: 0.0, counting: false, in_song: true, from: 0.0 })
    }
    fn takes_in(folder: &Path) -> usize {
        std::fs::read_dir(folder).map(|list| list.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "take")).count()).unwrap_or(0)
    }
    fn wait_for(what: impl Fn() -> bool) -> bool {
        let until = Instant::now() + Duration::from_secs(3);
        while Instant::now() < until {
            if what() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }

    #[test]
    fn a_take_that_reaches_the_limit_is_handed_over_and_the_microphone_stays_on() {
        let folder = folder("limit");
        let (events, tell) = noting();
        let mic = Mic::new(folder.clone(), tell, standing(3840.0));
        let got: Arc<Mutex<Vec<(f64, Option<f64>, Why, bool)>>> = Arc::new(Mutex::new(Vec::new()));
        let to = got.clone();
        mic.when_ended(Arc::new(move |take, why| to.lock().expect("takes").push((take.sound.seconds(), take.at, why, take.file.is_some_and(|f| f.is_file())))));
        let feed = mic.open_made(8000);
        feed.0.limit.store(4000, Relaxed);
        let clock = Instant::now();
        let n = sing(&feed, 8000, 0.05, 0, clock);
        mic.record(0.0).expect("recording");
        sing(&feed, 8000, 1.0, n, clock);
        let got = got.lock().expect("takes").clone();
        assert_eq!(got.len(), 1, "the take ended by itself once: {got:?}");
        assert_eq!((got[0].0, got[0].1, got[0].2, got[0].3), (0.5, Some(3840.0), Why::Limit, true), "half a second, at the play line, with its file");
        assert!(mic.is_open() && !mic.recording(), "the microphone stays on, the take is over");
        assert!(mic.stop().expect("open").is_none(), "nothing is left to stop");
        assert!(events.lock().expect("events").iter().all(|(_, what)| what["open"] != false), "nobody was told that the microphone went off");
        crate::say::set_language("en");
        assert!(Why::Limit.sentence().contains("longest"));
        crate::say::set_language("es");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_microphone_that_is_pulled_out_ends_the_take_and_says_that_it_is_off() {
        let folder = folder("pulled");
        let (events, tell) = noting();
        let mic = Mic::new(folder.clone(), tell, standing(0.0));
        let got: Arc<Mutex<Vec<(f64, Why)>>> = Arc::new(Mutex::new(Vec::new()));
        let to = got.clone();
        mic.when_ended(Arc::new(move |take, why| to.lock().expect("takes").push((take.sound.seconds(), why))));
        let feed = mic.open_made(8000);
        let clock = Instant::now();
        let n = sing(&feed, 8000, 0.05, 0, clock);
        mic.record(0.0).expect("recording");
        sing(&feed, 8000, 0.5, n, clock);
        mic.hear(true);
        feed.0.broken.store(true, Relaxed);
        assert!(wait_for(|| !mic.is_open()), "the microphone is let go");
        let got = got.lock().expect("takes").clone();
        assert!(got.len() == 1 && got[0].0 > 0.4 && got[0].1 == Why::Gone, "what was sung until then is handed over: {got:?}");
        let last = events.lock().expect("events").last().cloned().expect("an event");
        assert!(last.1["open"] == false && last.1["hear"] == false && last.1["why"].as_str().is_some_and(|w| !w.is_empty()), "{last:?}");
        assert!(!monitor().on() && !mic.recording() && mic.record(0.0).is_err());
        // Without a take it is the same: the sign must not say "on" over a microphone that is gone.
        let feed = mic.open_made(8000);
        feed.0.broken.store(true, Relaxed);
        assert!(wait_for(|| !mic.is_open()));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_page_that_falls_silent_loses_the_microphone_and_the_take_stays_on_the_disk() {
        let folder = folder("silent");
        let (events, tell) = noting();
        let mic = Mic::new(folder.clone(), tell, standing(0.0));
        let handed = Arc::new(AtomicBool::new(false));
        let to = handed.clone();
        mic.when_ended(Arc::new(move |_, _| to.store(true, Relaxed)));
        let feed = mic.open_made_for(8000, Duration::from_millis(300));
        let clock = Instant::now();
        let mut n = sing(&feed, 8000, 0.05, 0, clock);
        mic.record(0.0).expect("recording");
        // While the page says it is there, nothing happens.
        for _ in 0..8 {
            mic.beat();
            n = sing(&feed, 8000, 0.1, n, clock);
        }
        assert!(mic.is_open() && mic.recording());
        assert!(mic.left().is_empty(), "the take that is being recorded is not one that was left behind");
        let running = std::fs::read_dir(&folder).expect("the folder").flatten().next().expect("its file").file_name().to_string_lossy().into_owned();
        mic.drop_left(&running);
        assert!(mic.read_left(&running).is_err() && takes_in(&folder) == 1, "and it can be neither taken nor deleted from the list");
        // The page dies: no more beats.
        sing(&feed, 8000, 0.6, n, clock);
        assert!(wait_for(|| !mic.is_open()), "the microphone is let go");
        let last = events.lock().expect("events").last().cloned().expect("an event");
        assert!(last.1["open"] == false && last.1["why"].as_str().is_some_and(|w| !w.is_empty()), "{last:?}");
        assert!(!handed.load(Relaxed), "nobody is there to put the take into a song");
        let left = mic.left();
        assert!(left.len() == 1 && left[0].seconds > 0.8, "it waits in the list: {left:?}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn nothing_recorded_leaves_nothing_on_the_disk() {
        let folder = folder("nothing");
        // A count-in runs and the music never starts.
        let mic = Mic::new(folder.clone(), quiet(), Arc::new(|| Place { playing: false, at: 0.0, seen: Instant::now(), ticks_a_second: 1920.0, late: 0.0, counting: true, in_song: true, from: 0.0 }));
        let feed = mic.open_made(8000);
        let clock = Instant::now();
        let n = sing(&feed, 8000, 0.05, 0, clock);
        mic.record(0.0).expect("recording");
        let n = sing(&feed, 8000, 0.5, n, clock);
        assert_eq!(takes_in(&folder), 1);
        assert!(mic.stop().expect("open").is_none(), "stopped in the count-in: no take");
        assert_eq!(takes_in(&folder), 0, "and the ticks of the metronome do not stay on the disk");
        // Stopped at once: too short to be anything.
        mic.record(0.0).expect("recording");
        sing(&feed, 8000, 0.02, n, clock);
        let _ = mic.stop();
        assert_eq!(takes_in(&folder), 0);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_take_through_a_count_in_starts_on_the_play_line_with_its_first_note_whole() {
        let folder = folder("count");
        // One second of count-in with the play line at tick 3840, then the song plays from there, heard 50 ms late.
        let begins = Instant::now() + Duration::from_millis(600);
        let mic = Mic::new(folder.clone(), quiet(), Arc::new(move || {
            let now = Instant::now();
            let playing = now >= begins;
            Place { playing, at: 3840.0 + if playing { (now - begins).as_secs_f64() * 1920.0 } else { 0.0 }, seen: now, ticks_a_second: 1920.0, late: 0.05, counting: !playing, in_song: true, from: 0.0 }
        }));
        let feed = mic.open_made(8000);
        let clock = Instant::now();
        let n = sing(&feed, 8000, 0.05, 0, clock);
        mic.record(0.0).expect("recording");
        let n = sing(&feed, 8000, 1.2, n, clock);
        let take = mic.stop().expect("open").expect("a take");
        assert_eq!(take.at, Some(3840.0), "it starts on the play line");
        // Its first sample is the one captured when the first sound of the song reached the ear: 50 ms after the
        // engine began. Not later: the old way cut up to the first place the listener saw, and with it the attack.
        let first = n as f64 / 8000.0 - take.sound.seconds();
        let heard = (begins + Duration::from_millis(50)).duration_since(clock).as_secs_f64();
        assert!((first - heard).abs() < 0.012, "the take begins {first:.3} s into the feed, the music was heard from {heard:.3} s");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_take_is_recorded_placed_and_kept_on_the_disk_while_it_grows() {
        let folder = folder("take");
        let started = Instant::now();
        // A song that has played since the test began, at 1920 ticks a second, heard 20 ms late.
        let place: Arc<dyn Fn() -> Place + Send + Sync> = Arc::new(move || Place { playing: true, at: started.elapsed().as_secs_f64() * 1920.0, seen: Instant::now(), ticks_a_second: 1920.0, late: 0.02, counting: false, in_song: true, from: 0.0 });
        let events = Arc::new(Mutex::new(Vec::new()));
        let seen = events.clone();
        let mic = Mic::new(folder.clone(), Arc::new(move |name: &str, what: serde_json::Value| seen.lock().expect("events").push((name.to_string(), what))), place);
        assert!(mic.record(0.0).is_err() && mic.stop().is_err(), "nothing is recorded while the microphone is off");
        let feed = mic.open_made(48_000);
        let clock = Instant::now();
        let n = sing(&feed, 48_000, 0.3, 0, clock);
        mic.record(0.0).expect("recording");
        let n = sing(&feed, 48_000, 1.3, n, clock);
        // While it is recorded it is on the disk already, to within a second.
        let growing = std::fs::read_dir(&folder).expect("the folder").flatten().filter_map(|e| header(&e.path())).map(|(rate, bytes)| bytes as f64 / 4.0 / f64::from(rate)).collect::<Vec<_>>();
        assert!(growing.len() == 1 && growing[0] > 0.1 && growing[0] < 1.4, "{growing:?}");
        let n = sing(&feed, 48_000, 0.2, n, clock);
        let take = mic.stop().expect("the microphone is open").expect("a take");
        let seconds = take.sound.seconds();
        // What was sung between the press and the moment the listener heard of it (a hundredth of a second, more
        // on a busy machine) is not in the take; nothing else is missing.
        assert!(seconds > 1.2 && seconds < 1.51, "the take is {seconds} s long");
        assert_eq!((take.sound.rate, take.sound.channels), (48_000, 1));
        assert!(take.sound.data.iter().any(|v| v.abs() > 0.3));
        // It lies where the song was audible while it was sung. Its last sample is the last one the microphone
        // gave, so its first was captured `seconds` before that one; the song was 20 ms behind in the speakers.
        // 10 ticks are 5 ms.
        let first = clock.duration_since(started).as_secs_f64() + n as f64 / 48_000.0 - seconds;
        let wanted = (first - 0.02) * 1920.0;
        let landed = take.at.expect("a place");
        assert!((landed - wanted).abs() < 10.0, "the take lands at tick {landed}, it was sung from tick {wanted}");
        // On the disk is the same take; the session removes it when it is safe in the project.
        let file = take.file.expect("its file");
        let kept = read_take(&file).expect("readable");
        assert!(kept.data.len() >= take.sound.data.len() && kept.data[kept.data.len() - 1000..] == take.sound.data[take.sound.data.len() - 1000..]);
        assert!(mic.stop().expect("open").is_none(), "no second take");

        // The screens hear how loud it is and which note: an A of 220 Hz.
        let told = events.lock().expect("events").clone();
        assert!(told.iter().any(|(name, what)| name == "voice" && what["recording"] == true && (what["hz"].as_f64().unwrap_or(0.0) - 220.0).abs() < 2.0 && what["level"].as_f64().unwrap_or(0.0) > 0.2), "{:?}", told.last());

        // The program dies in the middle of a take: the next sitting finds it.
        mic.record(0.0).expect("recording");
        sing(&feed, 48_000, 1.4, n, clock);
        mic.close();
        assert!(told_closed(&events), "the screens are told that the microphone is off");
        let again = Mic::new(folder.clone(), quiet(), standing(0.0));
        let left = again.left();
        assert_eq!(left.len(), 2, "{left:?}");
        let back = again.read_left(&left[1].name).expect("the take of the crash");
        assert!(back.seconds() > 1.0 && back.data.iter().any(|v| v.abs() > 0.3));
        assert!(again.read_left("..\\settings.json").is_err() && again.read_left("nothing.take").is_err());
        again.drop_left(&left[0].name);
        again.drop_left(&left[1].name);
        assert!(again.left().is_empty());
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A take that began `first` seconds into the feed, as the listener makes it, without a file.
    fn begun(p: &Place, first: f64, seconds: f64) -> Recording {
        let mut take = Recording { data: vec![0.25; (seconds * 48_000.0) as usize], file: None, first, correction: 0.0, before: Before::of(p), anchor: None, flushed: Instant::now(), unwritten: false, planned: PathBuf::new(), looked: first, counted: p.counting.then_some(first) };
        take.look(p, first);
        take
    }
    fn place(playing: bool, at: f64, in_song: bool, from: f64) -> Place {
        Place { playing, at, seen: Instant::now(), ticks_a_second: 1920.0, late: 0.0, counting: false, in_song, from }
    }

    #[test]
    fn record_with_the_play_line_behind_the_end_lands_where_the_song_started_over() {
        // The song is 40 bars long and the play line stands at its end. Record is pressed, and half a second
        // later play: the engine starts over at 0. `from` 7680: the same with a loop that starts at bar 3.
        for from in [0.0, 7680.0] {
            let mut take = begun(&place(false, 76_800.0, true, from), 10.0, 3.0);
            take.look(&place(false, 76_800.0, true, from), 10.3);
            for k in 1..=250 {
                let t = 10.5 + f64::from(k) * 0.01;
                take.look(&place(true, from + (t - 10.5) * 1920.0, true, from), t);
            }
            let got = take.finish(48_000).expect("the take is not thrown away");
            assert_eq!(got.at, Some(from), "it lies where the music began");
            // Half a second of waiting is cut, two and a half seconds of song are kept.
            assert!((got.sound.seconds() - 2.5).abs() < 0.02, "{} s", got.sound.seconds());
        }
    }

    #[test]
    fn a_take_of_more_than_a_moment_is_never_thrown_away_by_the_reckoning() {
        let folder = folder("reckoning");
        std::fs::create_dir_all(&folder).expect("folder");
        let path = folder.join("00000000000000000001.take");
        // A reckoning gone wrong: the music is said to have begun 50 seconds after the take's first sample, and
        // the take is 3 seconds long.
        let make = |seconds: f64| {
            let file = std::io::BufWriter::new(std::fs::File::create(&path).expect("file"));
            let mut take = begun(&place(false, 96_000.0, true, 0.0), 10.0, seconds);
            take.file = Some((file, path.clone()));
            take.anchor = Some(Anchor::new(0.0, 10.0, 1920.0, 0.0));
            take
        };
        let got = make(3.0).finish(48_000).expect("three seconds of voice are a take");
        assert_eq!((got.at, got.sound.data.len()), (None, 144_000), "whole, and the person puts it where it belongs");
        assert!(got.file.is_some_and(|f| f.is_file()), "its file stays until the take is safe in the project");
        // A blink is no take, and leaves no file.
        assert!(make(0.02).finish(48_000).is_none() && !path.exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_take_that_began_over_a_pattern_lands_where_the_song_then_started() {
        // A pattern goes round when Record is pressed. The screens stop it, show the song and start that with a
        // count-in; the play line of the song stands at bar 2.
        let mut take = begun(&place(true, 300.0, false, 0.0), 10.0, 4.0);
        take.look(&place(true, 420.0, false, 0.0), 10.05);
        take.look(&place(false, 1920.0, true, 0.0), 10.1);
        take.look(&Place { counting: true, ..place(false, 1920.0, true, 0.0) }, 10.2);
        for k in 0..=200 {
            let t = 12.0 + f64::from(k) * 0.01;
            take.look(&place(true, 1920.0 + (t - 12.0) * 1920.0, true, 0.0), t);
        }
        let got = take.finish(48_000).expect("a take");
        assert_eq!(got.at, Some(1920.0));
        assert!((got.sound.seconds() - 2.0).abs() < 0.02, "the count-in is cut: {} s", got.sound.seconds());

        // The pattern is left going round and the song never plays: the take is whole and has no place, also
        // after a count-in that is over.
        let mut take = begun(&Place { counting: true, ..place(false, 0.0, false, 0.0) }, 10.0, 4.0);
        take.look(&place(true, 100.0, false, 0.0), 12.0);
        let got = take.finish(48_000).expect("a take");
        assert_eq!((got.at, got.sound.data.len()), (None, 192_000));
        // Stopped while the count-in still runs: nothing but the wait was recorded.
        let mut take = begun(&Place { counting: true, ..place(false, 0.0, true, 0.0) }, 10.0, 1.0);
        take.look(&Place { counting: true, ..place(false, 0.0, true, 0.0) }, 10.9);
        assert!(take.finish(48_000).is_none());
        // The page pauses the song first and stops the take a moment later: the count-in is over by then, and it
        // was still nothing but the wait.
        for after in [0.01, 0.05, 0.2] {
            let mut take = begun(&Place { counting: true, ..place(false, 0.0, true, 0.0) }, 10.0, 1.0);
            take.look(&Place { counting: true, ..place(false, 0.0, true, 0.0) }, 10.9);
            take.look(&place(false, 0.0, true, 0.0), 10.9 + after);
            assert!(take.finish(48_000).is_none(), "stopped {after} s after the pause");
        }
    }

    #[test]
    fn a_loop_that_wraps_a_seek_and_a_new_tempo_during_a_take_leave_it_whole_where_it_began() {
        // The song plays at bar 3 when the take begins; `then` is what the play line does from 1.5 seconds on.
        let wrap = |t: f64| (7680.0 + (t - 11.5) * 1920.0, 1920.0);
        let seek = |t: f64| (40_000.0 + (t - 11.5) * 1920.0, 1920.0);
        let tempo = |t: f64| (7680.0 + 1.5 * 1920.0 + (t - 11.5) * 3840.0, 3840.0);
        let cases: [(&str, &dyn Fn(f64) -> (f64, f64)); 3] = [("a loop that wraps", &wrap), ("a seek", &seek), ("a new tempo", &tempo)];
        for (name, then) in cases {
            let mut take = begun(&place(true, 7680.0, true, 7680.0), 10.0, 4.0);
            for k in 1..=400 {
                let t = 10.0 + f64::from(k) * 0.01;
                let (at, ticks_a_second) = if t < 11.5 { (7680.0 + (t - 10.0) * 1920.0, 1920.0) } else { then(t) };
                take.look(&Place { ticks_a_second, ..place(true, at, true, 7680.0) }, t);
            }
            let got = take.finish(48_000).expect("a take");
            assert!(got.at.is_some_and(|at| (at - 7680.0).abs() < 1e-6) && got.sound.data.len() == 192_000, "{name}: {:?}, {} samples", got.at, got.sound.data.len());
        }
    }

    #[test]
    fn a_take_that_cannot_be_written_is_a_take_all_the_same_and_the_person_is_told() {
        // The folder for takes cannot be made: a file lies where it should be.
        let base = folder("unwritable");
        std::fs::create_dir_all(&base).expect("folder");
        std::fs::write(base.join("takes"), b"in the way").expect("file");
        let (events, tell) = noting();
        let mic = Mic::new(base.join("takes"), tell, standing(1920.0));
        let feed = mic.open_made(8000);
        let clock = Instant::now();
        let n = sing(&feed, 8000, 0.1, 0, clock);
        mic.record(0.0).expect("recording");
        sing(&feed, 8000, 0.6, n, clock);
        assert!(mic.recording(), "a take runs, with or without a file: closing the window must ask about it");
        let troubles = || events.lock().expect("events").iter().filter(|(_, what)| what["trouble"].as_str().is_some_and(|w| !w.is_empty())).count();
        assert_eq!(troubles(), 1, "the person is told at once, and once");
        let take = mic.stop().expect("open").expect("a take");
        assert!(take.sound.seconds() > 0.4 && take.file.is_none() && take.at == Some(1920.0));
        assert!(!mic.recording());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn writing_that_fails_in_the_middle_of_a_take_is_told_and_costs_nothing_of_it() {
        let folder = folder("halfway");
        let (events, tell) = noting();
        let mic = Mic::new(folder.clone(), tell, standing(0.0));
        let feed = mic.open_made(8000);
        let clock = Instant::now();
        let n = sing(&feed, 8000, 0.1, 0, clock);
        mic.record(0.0).expect("recording");
        let n = sing(&feed, 8000, 0.5, n, clock);
        let troubles = || events.lock().expect("events").iter().filter(|(_, what)| what["trouble"].as_str().is_some_and(|w| !w.is_empty())).count();
        assert_eq!(troubles(), 0);
        // The disk is full from here on.
        feed.spoil();
        let n = sing(&feed, 8000, 0.7, n, clock);
        assert_eq!(troubles(), 1, "told once, when it happens");
        assert!(mic.recording());
        let take = mic.stop().expect("open").expect("a take");
        assert!(take.sound.seconds() > 1.1, "all of it is in the take: {} s", take.sound.seconds());
        assert!(take.file.is_some(), "what did reach the disk stays there until the take is safe");

        // Another project comes in during such a take: it is put on the disk in one piece then, whole.
        mic.record(0.0).expect("recording");
        let n = sing(&feed, 8000, 0.5, n, clock);
        sing(&feed, 8000, 0.7, n, clock);
        mic.shelve();
        assert!(!mic.recording());
        let whole = mic.left().iter().filter_map(|l| mic.read_left(&l.name).ok()).map(|s| s.seconds()).fold(0.0, f64::max);
        assert!(whole > 1.1, "the longest take on the disk is {whole} s long");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_microphone_that_is_slow_to_open_is_not_let_go_before_the_page_could_answer() {
        let (events, tell) = noting();
        let mic = Mic::new(folder("slow"), tell, standing(0.0));
        // The page waits 200 ms for an answer; the system took 500 ms to hand the microphone over.
        let feed = mic.open_made_slowly(8000, Duration::from_millis(200), Duration::from_millis(500));
        let clock = Instant::now();
        sing(&feed, 8000, 0.08, 0, clock);
        assert!(mic.is_open(), "it is open, and the page has its 200 ms to say so");
        assert!(!events.lock().expect("events").iter().any(|(_, what)| what["open"] == false));
        mic.beat();
        // And a page that then says nothing loses it, as before.
        assert!(wait_for(|| !mic.is_open()));
    }

    #[test]
    fn a_microphone_that_opens_after_it_was_told_to_close_is_let_go_again() {
        let (events, tell) = noting();
        let mic = Mic::new(folder("late"), tell, standing(0.0));
        // The page asks for the microphone, and Windows asks the person for permission.
        let turn = mic.closes.load(Relaxed);
        // Meanwhile the page is loaded again: the new one closes the microphone as every new page does.
        mic.close();
        // Now the stream is ready.
        let feed = Feed(Shared::new(8000, Duration::ZERO));
        assert!(!mic.settle(turn, feed, Opened { device: "made".into(), rate: 8000, latency_ms: 0.0 }, None, None));
        assert!(!mic.is_open() && mic.opened().is_none(), "nobody asked for it any more");
        assert!(!events.lock().expect("events").iter().any(|(_, what)| what["open"] == true), "and no screen is told that it is on");
        // One that is asked for after that opens as ever.
        mic.open_made(8000);
        assert!(mic.is_open());
    }

    fn told_closed(events: &Arc<Mutex<Vec<(String, serde_json::Value)>>>) -> bool {
        events.lock().expect("events").last().is_some_and(|(name, what)| name == "voice" && what["open"] == false)
    }

    #[test]
    fn hearing_oneself_is_off_until_asked_and_follows_the_microphone() {
        let hear = Monitor::new();
        let mut out = vec![0f32; 960];
        hear.ring.give(&[0.5; 4800]);
        hear.mix(&mut out, 48_000);
        assert!(out.iter().all(|v| *v == 0.0) && hear.ring.held() == 0, "off: nothing is heard and nothing piles up");
        hear.on.store(true, Relaxed);
        hear.rate.store(44_100, Relaxed);
        hear.ring.give(&[0.5; 4410]);
        hear.mix(&mut out, 48_000);
        assert!(out[100..].iter().all(|v| (*v - 0.5).abs() < 1e-6), "on: the microphone is on both sides");
        // Far more than is wanted in hand: the surplus is dropped, so the voice is never heard long after.
        hear.ring.give(&[0.5; 20_000]);
        hear.mix(&mut out, 48_000);
        assert!(hear.ring.held() < 44_100 / 12, "{} samples wait", hear.ring.held());
        // The microphone stops giving: silence, no stutter of old samples.
        let mut rest = vec![0f32; 48_000];
        hear.mix(&mut rest, 48_000);
        assert!(rest[40_000..].iter().all(|v| *v == 0.0));
    }

    #[test]
    fn failures_are_sentences() {
        crate::say::set_language("en");
        assert!(sentence(&cpal::Error::new(cpal::ErrorKind::PermissionDenied)).contains("Privacy"));
        assert!(sentence(&cpal::Error::new(cpal::ErrorKind::DeviceNotAvailable)).contains("No microphone"));
        crate::say::set_language("es");
    }
}
