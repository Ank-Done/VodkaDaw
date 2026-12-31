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
/// A take longer than this (20 minutes) is ended: memory is not endless.
const LONGEST: f64 = 1200.0;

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
}

/// A finished take.
pub struct Take {
    pub sound: Sound,
    /// Where it starts in the song, in ticks.
    pub at: f64,
    /// Its copy on the disk, to remove once the take is safe in the project.
    pub file: Option<PathBuf>,
}

/// What a take was recorded to, worked out from when its first sample was captured. `drop`: samples at its start
/// that lie before the place the music began (a count-in), to leave out.
pub fn landing(first_captured: f64, rate: u32, playing: Option<(f64, f64)>, resting: f64, ticks_a_second: f64, late: f64, correction: f64) -> (f64, usize) {
    // `playing`: the largest of (place - ticks_a_second * time) that was seen, which is the look that came
    // soonest after the engine made a buffer, and the first place that was seen to play.
    let Some((offset, began)) = playing else { return (resting.max(0.0), 0) };
    let at = offset + ticks_a_second * (first_captured - late + correction);
    if at >= began {
        return (at, 0);
    }
    let drop = ((began - at) / ticks_a_second * rate as f64).round() as usize;
    (began, drop)
}

enum Cmd {
    Record { correction: f64 },
    Stop(mpsc::Sender<Option<Take>>),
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

struct Open {
    feed: Feed,
    cmds: mpsc::Sender<Cmd>,
    listener: Option<std::thread::JoinHandle<()>>,
    /// Dropping this ends the thread that holds the stream.
    hold: Option<mpsc::Sender<()>>,
    keeper: Option<std::thread::JoinHandle<()>>,
    opened: Opened,
}

pub struct Mic {
    folder: PathBuf,
    tell: Arc<dyn crate::Tell>,
    place: Arc<dyn Fn() -> Place + Send + Sync>,
    open: Mutex<Option<Open>>,
}

impl Mic {
    /// `folder`: where takes are kept while they are recorded. `place`: where the song is.
    pub fn new(folder: PathBuf, tell: Arc<dyn crate::Tell>, place: Arc<dyn Fn() -> Place + Send + Sync>) -> Mic {
        Mic { folder, tell, place, open: Mutex::new(None) }
    }

    /// The names of the microphones. Looking at the list opens none of them.
    pub fn inputs() -> Vec<String> {
        let mut all: Vec<String> = cpal::default_host().input_devices().map(|list| list.map(|d| name_of(&d)).collect()).unwrap_or_default();
        all.dedup();
        all
    }

    pub fn is_open(&self) -> bool {
        crate::desk::hold(&self.open).is_some()
    }

    /// Opens a microphone: the named one, or the system's own. Only ever called because the person asked.
    pub fn open(&self, name: Option<String>) -> Said<Opened> {
        self.close();
        let (ready, wait) = mpsc::channel();
        let (hold, held) = mpsc::channel::<()>();
        let shared = Arc::new(Shared {
            ring: Ring::new(1 << 18), rate: AtomicU32::new(48_000), given: AtomicU64::new(0), lost: AtomicU32::new(0), origin: AtomicI64::new(0), base: Instant::now(),
            broken: AtomicBool::new(false), denied: AtomicBool::new(false),
        });
        let feed = Feed(shared.clone());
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
        let open = self.listen(feed, opened.clone(), Some(hold), keeper.ok());
        *crate::desk::hold(&self.open) = Some(open);
        Ok(opened)
    }

    /// Listens to a feed that something else fills: the tests, which have no microphone and must not open one.
    pub fn open_made(&self, rate: u32) -> Feed {
        self.close();
        let shared = Arc::new(Shared {
            ring: Ring::new(1 << 18), rate: AtomicU32::new(rate), given: AtomicU64::new(0), lost: AtomicU32::new(0), origin: AtomicI64::new(0), base: Instant::now(), broken: AtomicBool::new(false), denied: AtomicBool::new(false),
        });
        let feed = Feed(shared);
        let open = self.listen(feed.clone(), Opened { device: "made".into(), rate, latency_ms: 0.0 }, None, None);
        *crate::desk::hold(&self.open) = Some(open);
        feed
    }

    fn listen(&self, feed: Feed, opened: Opened, hold: Option<mpsc::Sender<()>>, keeper: Option<std::thread::JoinHandle<()>>) -> Open {
        let (cmds, inbox) = mpsc::channel();
        let (shared, folder, tell, place, device) = (feed.0.clone(), self.folder.clone(), self.tell.clone(), self.place.clone(), opened.device.clone());
        let listener = std::thread::Builder::new().name("vodkadaw-listen".into()).spawn(move || listen(shared, inbox, folder, tell, place, device)).ok();
        self.tell.tell("voice", json!({ "open": true, "device": opened.device, "rate": opened.rate }));
        Open { feed, cmds, listener, hold, keeper, opened }
    }

    /// Lets the microphone go. A take that is being recorded ends and is lost to the song, but stays on the disk.
    pub fn close(&self) {
        let Some(mut open) = crate::desk::hold(&self.open).take() else { return };
        monitor().on.store(false, Relaxed);
        drop(open.hold.take());
        if let Some(t) = open.keeper.take() {
            let _ = t.join();
        }
        let _ = open.cmds.send(Cmd::Quit);
        if let Some(t) = open.listener.take() {
            let _ = t.join();
        }
        self.tell.tell("voice", json!({ "open": false }));
    }

    pub fn opened(&self) -> Option<Opened> {
        crate::desk::hold(&self.open).as_ref().map(|o| o.opened.clone())
    }

    /// Hearing oneself through the program, or not. Only while a microphone is open.
    pub fn hear(&self, on: bool) {
        monitor().on.store(on && self.is_open(), Relaxed);
    }

    /// Starts a take. `correction_ms`: later (above 0) or earlier than the program reckons.
    pub fn record(&self, correction_ms: f64) -> Said<()> {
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
        {
            let open = crate::desk::hold(&self.open);
            let Some(open) = open.as_ref() else { return Err(not_open()) };
            open.cmds.send(Cmd::Stop(answer)).map_err(|_| gone())?;
        }
        wait.recv_timeout(Duration::from_secs(10)).map_err(|_| gone())
    }

    /// Takes that an earlier sitting did not bring into a song: the program ended while they were recorded.
    pub fn left(&self) -> Vec<Left> {
        let mut all: Vec<Left> = std::fs::read_dir(&self.folder)
            .map(|list| list.flatten().filter_map(|e| { let (rate, bytes) = header(&e.path())?; Some(Left { name: e.file_name().to_string_lossy().into_owned(), seconds: bytes as f64 / 4.0 / rate as f64 }) }).collect())
            .unwrap_or_default();
        all.sort_by(|a, b| a.name.cmp(&b.name));
        all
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
        if plain { Ok(self.folder.join(name)) } else { Err(say("Esa grabación no existe.", "There is no such recording.")) }
    }
}

impl Drop for Mic {
    fn drop(&mut self) {
        self.close();
    }
}

fn not_open() -> String {
    say("El micrófono está apagado. Enciéndelo primero.", "The microphone is off. Turn it on first.")
}
fn gone() -> String {
    say("El micrófono se desconectó. Lo grabado hasta ahí está guardado.", "The microphone was disconnected. What was recorded until then is kept.")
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

struct Recording {
    data: Vec<f32>,
    file: Option<(std::io::BufWriter<std::fs::File>, PathBuf)>,
    /// When its first sample was captured, in seconds since the feed's start.
    first: f64,
    correction: f64,
    /// The largest (place - ticks a second * time) seen while the song played, and the first place seen playing.
    playing: Option<(f64, f64)>,
    resting: f64,
    ticks_a_second: f64,
    late: f64,
    flushed: Instant,
}

fn listen(shared: Arc<Shared>, inbox: mpsc::Receiver<Cmd>, folder: PathBuf, tell: Arc<dyn crate::Tell>, place: Arc<dyn Fn() -> Place + Send + Sync>, device: String) {
    let rate = shared.rate.load(Relaxed).max(8000);
    let mut tracker = Tracker::new(rate as f32);
    let mut taken = 0u64;
    let mut take: Option<Recording> = None;
    let (mut peak, mut power, mut count, mut hz) = (0f32, 0f64, 0usize, 0f32);
    let mut told = Instant::now();
    let mut told_lost = false;
    // The earliest any of the last looks puts the feed's first sample: a block that came late says too late.
    let mut origins = [i64::MAX; 64];
    let mut look = 0usize;
    let seconds = |at: Instant| at.saturating_duration_since(shared.base).as_secs_f64();
    loop {
        std::thread::sleep(Duration::from_millis(10));
        if shared.given.load(Relaxed) > 0 {
            origins[look % origins.len()] = shared.origin.load(Relaxed);
            look += 1;
        }
        let mut ended: Option<mpsc::Sender<Option<Take>>> = None;
        let mut quit = false;
        for cmd in inbox.try_iter() {
            match cmd {
                Cmd::Record { correction } => {
                    let _ = std::fs::create_dir_all(&folder);
                    let path = folder.join(format!("{:020}.take", crate::files::recent::now_ms()));
                    let file = std::fs::File::create(&path).ok().map(std::io::BufWriter::new).and_then(|mut f| {
                        f.write_all(MARK).ok()?;
                        f.write_all(&rate.to_le_bytes()).ok()?;
                        Some((f, path))
                    });
                    let origin = origins.iter().copied().min().filter(|o| *o != i64::MAX).unwrap_or_else(|| shared.base.elapsed().as_nanos() as i64 - (taken as f64 / rate as f64 * 1e9) as i64);
                    let lost = shared.lost.load(Relaxed) as u64;
                    let first = origin as f64 / 1e9 + (taken + shared.ring.held() as u64 + lost) as f64 / rate as f64;
                    // What is still in the ring was heard before the button: it is not part of the take.
                    shared.ring.skip(usize::MAX);
                    let p = place();
                    take = Some(Recording { data: Vec::new(), file, first, correction, playing: None, resting: p.at, ticks_a_second: p.ticks_a_second, late: p.late, flushed: Instant::now() });
                }
                Cmd::Stop(answer) => ended = Some(answer),
                Cmd::Quit => quit = true,
            }
        }
        if let Some(t) = take.as_mut() {
            let p = place();
            (t.ticks_a_second, t.late) = (p.ticks_a_second, p.late);
            if p.playing {
                let offset = p.at - p.ticks_a_second * seconds(p.seen);
                t.playing = Some(t.playing.map_or((offset, p.at), |(most, began)| (most.max(offset), began)));
            } else if t.playing.is_none() {
                t.resting = p.at;
            }
        }
        while let Some(x) = shared.ring.take() {
            taken += 1;
            peak = peak.max(x.abs());
            power += f64::from(x) * f64::from(x);
            count += 1;
            if let Some(heard) = tracker.push(x) {
                hz = heard.hz;
            }
            if let Some(t) = take.as_mut() {
                t.data.push(x);
                if let Some((file, _)) = t.file.as_mut() {
                    let _ = file.write_all(&x.to_le_bytes());
                }
            }
        }
        let broken = shared.broken.load(Relaxed);
        let long = take.as_ref().is_some_and(|t| t.data.len() as f64 / rate as f64 > LONGEST);
        if let Some(t) = take.as_mut() {
            // Once a second what was recorded goes to the disk for good.
            if t.flushed.elapsed() > Duration::from_secs(1) {
                if let Some((file, _)) = t.file.as_mut() {
                    let _ = file.flush();
                }
                t.flushed = Instant::now();
            }
        }
        if ended.is_some() || quit || ((broken || long) && take.is_some()) {
            let done = take.take().map(|mut t| {
                let path = t.file.take().and_then(|(mut file, path)| file.flush().ok().map(|()| path));
                (t, path)
            });
            match (ended, done) {
                (Some(answer), Some((t, path))) => {
                    let (at, drop) = landing(t.first, rate, t.playing, t.resting, t.ticks_a_second, t.late, t.correction);
                    let data: Vec<f32> = t.data.into_iter().skip(drop).collect();
                    let _ = answer.send((data.len() > rate as usize / 20).then(|| Take { sound: Sound::new(rate, 1, data), at, file: path }));
                }
                (Some(answer), None) => {
                    let _ = answer.send(None);
                }
                // The microphone went away in the middle, or the program is closing: the take stays on the disk and
                // is offered again.
                (None, _) => {}
            }
        }
        if quit {
            return;
        }
        if told.elapsed() >= Duration::from_millis(40) {
            told = Instant::now();
            let level = if count > 0 { (power / count as f64).sqrt() as f32 } else { 0.0 };
            let mut what = json!({ "open": true, "device": device, "level": level, "peak": peak, "hz": hz, "recording": take.is_some(), "seconds": take.as_ref().map_or(0.0, |t| t.data.len() as f64 / rate as f64) });
            if broken && !told_lost {
                told_lost = true;
                what["lost"] = json!(true);
                what["why"] = json!(if shared.denied.load(Relaxed) { sentence(&cpal::Error::new(cpal::ErrorKind::PermissionDenied)) } else { gone() });
            }
            tell.tell("voice", what);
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
        let offset = 5000.0 - 1920.0 * 10.0;
        let (at, drop) = landing(10.5, 48_000, Some((offset, 0.0)), 0.0, 1920.0, 0.03, 0.0);
        assert!((at - (5000.0 + 1920.0 * 0.47)).abs() < 1e-6 && drop == 0, "{at} {drop}");
        // The person's own correction moves it: 20 ms later.
        assert!((landing(10.5, 48_000, Some((offset, 0.0)), 0.0, 1920.0, 0.03, 0.02).0 - at - 38.4).abs() < 1e-6);
        // A take that began during the count-in loses what came before the music: here the music began at tick
        // 5600, a quarter of a second after the take's first sample.
        let (at, drop) = landing(10.5, 48_000, Some((offset, 5902.4 + 480.0)), 0.0, 1920.0, 0.03, 0.0);
        assert_eq!((at, drop), (6382.4, 12_000));
        // Nothing played: the take lies where the play line stands.
        assert_eq!(landing(3.0, 48_000, None, 7680.0, 1920.0, 0.03, 0.0), (7680.0, 0));
    }

    #[test]
    fn a_take_is_recorded_placed_and_kept_on_the_disk_while_it_grows() {
        let folder = folder("take");
        let started = Instant::now();
        // A song that has played since the test began, at 1920 ticks a second, heard 20 ms late.
        let place: Arc<dyn Fn() -> Place + Send + Sync> = Arc::new(move || Place { playing: true, at: started.elapsed().as_secs_f64() * 1920.0, seen: Instant::now(), ticks_a_second: 1920.0, late: 0.02 });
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
        let left = mic.left();
        assert_eq!(left.len(), 1, "{left:?}");
        assert!(left[0].seconds > 0.1 && left[0].seconds < 1.4, "{left:?}");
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
        assert!((take.at - wanted).abs() < 10.0, "the take lands at tick {}, it was sung from tick {wanted}", take.at);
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
        let again = Mic::new(folder.clone(), quiet(), Arc::new(move || Place { playing: false, at: 0.0, seen: Instant::now(), ticks_a_second: 1920.0, late: 0.0 }));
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
