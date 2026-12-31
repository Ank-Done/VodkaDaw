//! Packs: an instrument made of recordings. A pack is a small description (`pack.json`) and the sounds it names;
//! `multi` plays it. The engine never opens a file: whoever starts the program reads the packs it finds, builds
//! them here and hands them over with `install`. `docs/packs.md` describes the format for people who make packs.
use crate::sound::Sound;
use crate::units::spec::{Preset, TextIn};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::{Duration, Instant};

/// The version of the description this program writes and reads.
pub const FORMAT: u32 = 1;
/// The most recordings one pack may name: 88 keys in a few strengths with a few takes of each.
pub const MAX_ZONES: usize = 2048;

/// `pack.json`, as it stands in the file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackInfo {
    pub format: u32,
    /// Small letters, digits and dashes. Projects name the pack by it, so it never changes once a pack is out.
    pub id: String,
    pub name: TextIn,
    /// The shelf of the sound browser it stands on, like "strings" or "winds.sax".
    pub group: String,
    #[serde(default)]
    pub tags: Vec<String>,
    /// Who made the recordings, and the licence they gave them under: kept with the pack, so that anybody can check.
    #[serde(default)]
    pub by: String,
    pub licence: String,
    #[serde(default)]
    pub source: String,
    /// Where the knobs of `multi` start for this instrument.
    #[serde(default)]
    pub params: BTreeMap<String, f32>,
    pub zones: Vec<ZoneInfo>,
}

/// One recording and the keys and strengths it is for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZoneInfo {
    /// The sound's file, beside `pack.json`. FLAC is the format packs are given in; WAV is read too.
    pub file: String,
    /// The key the recording sounds on (60 is middle C), and how many cents it is off.
    pub root: u8,
    #[serde(default)]
    pub fine: f32,
    /// The keys it plays. Left out: from halfway to the recording below to halfway to the one above.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub low: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub high: Option<u8>,
    /// The strengths it plays, 1 to 127 as on a keyboard.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub vel_low: u8,
    #[serde(default = "full", skip_serializing_if = "is_full")]
    pub vel_high: u8,
    /// The part that repeats while the key is held, in frames of the file. Left out: the recording plays once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loop_start: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loop_end: Option<u32>,
    /// Frames before the loop's end in which its start is faded in, so that the jump back is not heard.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub loop_fade: u32,
    #[serde(default, skip_serializing_if = "is_flat")]
    pub gain_db: f32,
}
fn one() -> u8 {
    1
}
fn full() -> u8 {
    127
}
fn is_one(v: &u8) -> bool {
    *v == 1
}
fn is_full(v: &u8) -> bool {
    *v == 127
}
fn is_zero(v: &u32) -> bool {
    *v == 0
}
fn is_flat(v: &f32) -> bool {
    *v == 0.0
}

/// A recording ready to play.
#[derive(Debug, Clone)]
pub struct Zone {
    pub sound: Arc<Sound>,
    /// The key it sounds on, with its cents.
    pub root: f32,
    pub low: u8,
    pub high: u8,
    /// 0 to 1, both ends included.
    pub vel_low: f32,
    pub vel_high: f32,
    /// (start, end, fade) in frames.
    pub looped: Option<(f64, f64, f64)>,
    pub gain: f32,
    /// Which take this is among the zones for the same keys and strengths, and how many there are.
    pub take: u16,
    pub takes: u16,
}

/// A pack with its sounds in memory. Shared, never changed: the sound thread reads it without a lock.
#[derive(Debug, Clone)]
pub struct Pack {
    pub info: PackInfo,
    pub zones: Vec<Zone>,
}

fn id_is_plain(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

impl PackInfo {
    /// Reads `pack.json` and says in a sentence what is wrong with it.
    pub fn read(json: &str) -> Result<PackInfo, String> {
        let info: PackInfo = serde_json::from_str(json).map_err(|e| format!("pack.json cannot be read: {e}"))?;
        if info.format != FORMAT {
            return Err(format!("pack.json is of format {}; this program reads format {FORMAT}", info.format));
        }
        if !id_is_plain(&info.id) {
            return Err(format!("the pack's id \"{}\" must be small letters, digits and dashes", info.id));
        }
        if info.licence.trim().is_empty() {
            return Err("pack.json names no licence".to_string());
        }
        if info.zones.is_empty() || info.zones.len() > MAX_ZONES {
            return Err(format!("a pack has 1 to {MAX_ZONES} zones; this one has {}", info.zones.len()));
        }
        for z in &info.zones {
            // A pack comes from a stranger: its files are plain names beside it, never a way out of its folder.
            let plain = !z.file.is_empty() && !z.file.contains("..") && !z.file.contains('\\') && !z.file.contains(':') && !z.file.starts_with('/');
            if !plain {
                return Err(format!("the file name \"{}\" must be a plain name inside the pack", z.file));
            }
            if z.root > 127 || z.vel_low == 0 || z.vel_low > z.vel_high || z.vel_high > 127 {
                return Err(format!("{}: root 0 to 127, strengths 1 to 127 with velLow not above velHigh", z.file));
            }
            if let (Some(a), Some(b)) = (z.low, z.high) {
                if a > b {
                    return Err(format!("{}: low {a} is above high {b}", z.file));
                }
            }
        }
        Ok(info)
    }

    /// The files it needs, each once, in the order of the zones.
    pub fn files(&self) -> Vec<&str> {
        let mut files: Vec<&str> = Vec::new();
        for z in &self.zones {
            if !files.contains(&z.file.as_str()) {
                files.push(&z.file);
            }
        }
        files
    }

    /// The preset the catalog lists for this pack.
    pub fn preset(&self) -> Preset {
        // Who recorded it and under which licence goes with the sound wherever it is shown: some licences ask for it.
        let credit = [self.by.trim(), self.licence.trim(), self.source.trim()].iter().filter(|part| !part.is_empty()).cloned().collect::<Vec<_>>().join(" · ");
        Preset { id: format!("pack.{}", self.id), kind: "multi".to_string(), name: self.name.clone(), tags: self.tags.clone(), params: self.params.clone(), group: self.group.clone(), pack: Some(self.id.clone()), credit: Some(credit) }
    }
}

impl Pack {
    /// Puts the description and its sounds together. `sound` gives the decoded file of a name, or says why not.
    pub fn build(info: PackInfo, sound: &mut dyn FnMut(&str) -> Result<Arc<Sound>, String>) -> Result<Pack, String> {
        let mut loaded: Vec<(String, Arc<Sound>)> = Vec::new();
        for file in info.files() {
            let s = sound(file)?;
            if s.frames() < 16 {
                return Err(format!("{file} holds no sound"));
            }
            loaded.push((file.to_string(), s));
        }
        let mut zones: Vec<Zone> = Vec::with_capacity(info.zones.len());
        for z in &info.zones {
            let sound = loaded.iter().find(|(name, _)| name == &z.file).map(|(_, s)| s.clone()).ok_or_else(|| format!("{} is missing", z.file))?;
            let last = (sound.frames() - 2) as f64;
            let looped = match (z.loop_start, z.loop_end) {
                (Some(a), Some(b)) if (a as f64) < last && b > a + 8 => {
                    let (a, b) = (a.max(1) as f64, (b as f64).min(last));
                    Some((a, b, (z.loop_fade as f64).min(a - 1.0).min(b - a).max(0.0)))
                }
                (None, None) => None,
                _ => return Err(format!("{}: a loop needs loopStart and loopEnd inside the file, at least 8 frames apart", z.file)),
            };
            zones.push(Zone {
                sound,
                root: z.root as f32 + z.fine / 100.0,
                low: z.low.unwrap_or(0),
                high: z.high.unwrap_or(127),
                vel_low: (z.vel_low as f32 - 1.0) / 126.0,
                vel_high: (z.vel_high as f32 - 1.0) / 126.0,
                looped,
                gain: crate::dsp::db_gain(z.gain_db.clamp(-48.0, 24.0)),
                take: 0,
                takes: 1,
            });
        }
        // Keys that were not written: each strength's recordings share the keyboard at the middle between their roots.
        let mut layers: Vec<(u8, u8)> = info.zones.iter().map(|z| (z.vel_low, z.vel_high)).collect();
        layers.sort_unstable();
        layers.dedup();
        for layer in layers {
            let mut roots: Vec<u8> = info.zones.iter().filter(|z| (z.vel_low, z.vel_high) == layer).map(|z| z.root).collect();
            roots.sort_unstable();
            roots.dedup();
            for (i, z) in info.zones.iter().enumerate().filter(|(_, z)| (z.vel_low, z.vel_high) == layer) {
                let at = roots.iter().position(|r| *r == z.root).unwrap_or(0);
                if z.low.is_none() {
                    zones[i].low = if at == 0 { 0 } else { (roots[at - 1] + z.root) / 2 + 1 };
                }
                if z.high.is_none() {
                    zones[i].high = if at + 1 == roots.len() { 127 } else { (z.root + roots[at + 1]) / 2 };
                }
            }
        }
        // Zones for the very same keys and strengths are takes of one note: they are played in turn.
        for i in 0..zones.len() {
            let same = |z: &Zone| z.low == zones[i].low && z.high == zones[i].high && z.vel_low == zones[i].vel_low && z.vel_high == zones[i].vel_high;
            let (before, all) = (zones[..i].iter().filter(|z| same(z)).count(), zones.iter().filter(|z| same(z)).count());
            (zones[i].take, zones[i].takes) = (before as u16, all as u16);
        }
        Ok(Pack { info, zones })
    }

    /// The memory its sounds take, in bytes, each file counted once.
    pub fn bytes(&self) -> usize {
        let mut seen: Vec<*const Sound> = Vec::new();
        let mut bytes = 0;
        for z in &self.zones {
            let at = Arc::as_ptr(&z.sound);
            if !seen.contains(&at) {
                seen.push(at);
                bytes += z.sound.data.len() * std::mem::size_of::<f32>();
            }
        }
        bytes
    }

    /// Frames of sound it holds, counted once per file.
    pub fn frames(&self) -> usize {
        let mut seen: Vec<*const Sound> = Vec::new();
        let mut frames = 0;
        for z in &self.zones {
            let at = Arc::as_ptr(&z.sound);
            if !seen.contains(&at) {
                seen.push(at);
                frames += z.sound.frames();
            }
        }
        frames
    }
}

/// A pack the program knows of. Its sounds are read when a song or a listener first asks for them: fifty
/// instruments of recordings would otherwise fill the memory before a note is played.
struct Shelved {
    info: PackInfo,
    read: Option<Reader>,
    pack: Option<Arc<Pack>>,
    /// Why it could not be read, and when that was: it is tried again a little later, since a folder that was
    /// still being copied or a drive that was not there yet is no reason to stay silent until the next start.
    failed: Option<(String, u64)>,
    /// When it was last asked for, in milliseconds since the program began.
    used: AtomicU64,
}
/// A pack nobody plays is let go this long after it was last asked for: long enough to try a few sounds in turn
/// without reading the same files again, short enough that trying fifty instruments does not keep fifty in memory.
pub const IDLE: Duration = Duration::from_secs(90);
/// How long a pack that could not be read is left alone before it is tried again.
pub const RETRY: Duration = Duration::from_secs(5);

fn now() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    // Counted from an hour before the start, so that "a while ago" can be said of the very first moments too.
    3_600_000 + START.get_or_init(Instant::now).elapsed().as_millis() as u64
}
/// Reads a pack's sounds from wherever they lie. Never called on the sound thread.
pub type Reader = Box<dyn Fn() -> Result<Pack, String> + Send + Sync>;

/// The packs this program found when it started. `compile` and the catalog read it; the sound thread never does:
/// it gets its pack inside the plan.
static SHELF: RwLock<Vec<Shelved>> = RwLock::new(Vec::new());

fn put(entry: Shelved) {
    let mut shelf = SHELF.write().unwrap_or_else(|e| e.into_inner());
    shelf.retain(|p| p.info.id != entry.info.id);
    shelf.push(entry);
    shelf.sort_by(|a, b| a.info.id.cmp(&b.info.id));
}
/// Puts a pack on the shelf with its sounds. One with the same id takes the place of the older one.
pub fn install(pack: Pack) -> Arc<Pack> {
    let pack = Arc::new(pack);
    put(Shelved { info: pack.info.clone(), read: None, pack: Some(pack.clone()), failed: None, used: AtomicU64::new(now()) });
    pack
}
/// Puts a pack on the shelf by its description alone; `read` brings its sounds when they are first needed.
pub fn offer(info: PackInfo, read: Reader) {
    put(Shelved { info, read: Some(read), pack: None, failed: None, used: AtomicU64::new(now()) });
}
pub fn remove(id: &str) {
    SHELF.write().unwrap_or_else(|e| e.into_inner()).retain(|p| p.info.id != id);
}
/// The pack with its sounds, read now if nobody asked before. `Err` says why it cannot be played: it is not on
/// the shelf, or its files are broken. Slow the first time: never call it on the sound thread.
pub fn fetch(id: &str) -> Result<Arc<Pack>, String> {
    {
        let shelf = SHELF.read().unwrap_or_else(|e| e.into_inner());
        match shelf.iter().find(|p| p.info.id == id) {
            None => return Err("is not installed".to_string()),
            Some(Shelved { pack: Some(pack), used, .. }) => {
                used.store(now(), Ordering::Relaxed);
                return Ok(pack.clone());
            }
            Some(Shelved { failed: Some((why, when)), .. }) if now().saturating_sub(*when) < RETRY.as_millis() as u64 => return Err(why.clone()),
            Some(_) => {}
        }
    }
    let mut shelf = SHELF.write().unwrap_or_else(|e| e.into_inner());
    // Room for the new one first: what nobody plays any more goes.
    let _ = let_go(&mut shelf, IDLE);
    let entry = shelf.iter_mut().find(|p| p.info.id == id).ok_or("is not installed")?;
    entry.used.store(now(), Ordering::Relaxed);
    if let Some(pack) = &entry.pack {
        return Ok(pack.clone());
    }
    match entry.read.as_ref().map(|read| read()) {
        Some(Ok(pack)) => {
            let pack = Arc::new(pack);
            entry.pack = Some(pack.clone());
            entry.failed = None;
            Ok(pack)
        }
        Some(Err(why)) => {
            let why = format!("cannot be read: {why}");
            entry.failed = Some((why.clone(), now()));
            Err(why)
        }
        None => Err("is not installed".to_string()),
    }
}
fn let_go(shelf: &mut [Shelved], idle: Duration) -> usize {
    let before = now().saturating_sub(idle.as_millis() as u64);
    let mut gone = 0;
    for p in shelf.iter_mut() {
        // Only the shelf holds it (no plan, no instrument), it can be read again, and nobody asked for a while.
        if p.read.is_some() && p.pack.as_ref().is_some_and(|pack| Arc::strong_count(pack) == 1) && p.used.load(Ordering::Relaxed) <= before {
            p.pack = None;
            gone += 1;
        }
    }
    gone
}
/// Frees the sounds of the packs that no song and no listener uses and that were not asked for in `idle`. They
/// are read again when needed. Says how many were let go. Never on the sound thread.
pub fn release_unused(idle: Duration) -> usize {
    let_go(&mut SHELF.write().unwrap_or_else(|e| e.into_inner()), idle)
}
/// The packs whose sounds are in memory now, each with the bytes its sounds take.
pub fn in_memory() -> Vec<(String, usize)> {
    SHELF.read().unwrap_or_else(|e| e.into_inner()).iter().filter_map(|p| p.pack.as_ref().map(|pack| (p.info.id.clone(), pack.bytes()))).collect()
}

/// Ready-made sounds for packs, as a `presets.json` beside the packs gives them: other starts of the knobs for
/// the same recordings ("Violin, slow and soft"). The catalog lists one only while its pack is on the shelf.
static EXTRA: RwLock<Vec<Preset>> = RwLock::new(Vec::new());

/// Adds ready-made sounds for packs. One with the same id takes the place of the older one; one that names no
/// pack is left out.
pub fn offer_presets(list: Vec<Preset>) {
    let mut extra = EXTRA.write().unwrap_or_else(|e| e.into_inner());
    for mut preset in list.into_iter().filter(|p| p.pack.is_some()) {
        preset.kind = "multi".to_string();
        extra.retain(|p| p.id != preset.id);
        extra.push(preset);
    }
}
/// Every sound of the catalog that plays a pack: the pack's own, then the ready-made ones for it, each with the
/// credit of its recordings.
pub fn presets() -> Vec<Preset> {
    let shelf = SHELF.read().unwrap_or_else(|e| e.into_inner());
    let extra = EXTRA.read().unwrap_or_else(|e| e.into_inner());
    let mut all = Vec::new();
    for p in shelf.iter() {
        let own = p.info.preset();
        let of_pack = |x: &&Preset| x.pack.as_deref() == Some(p.info.id.as_str());
        // A ready-made sound with the pack's own id stands in its place.
        let first = extra.iter().filter(of_pack).find(|x| x.id == own.id).cloned().unwrap_or_else(|| own.clone());
        all.push(Preset { credit: own.credit.clone(), ..first });
        all.extend(extra.iter().filter(of_pack).filter(|x| x.id != own.id).map(|x| Preset { credit: own.credit.clone(), ..x.clone() }));
    }
    all
}

pub fn get(id: &str) -> Option<Arc<Pack>> {
    fetch(id).ok()
}
/// The description of every pack on the shelf, by id.
pub fn known() -> Vec<PackInfo> {
    SHELF.read().unwrap_or_else(|e| e.into_inner()).iter().map(|p| p.info.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(frames: usize) -> Arc<Sound> {
        Arc::new(Sound::new(48_000, 1, (0..frames).map(|i| (i as f32 * 0.05).sin()).collect()))
    }
    fn info(zones: &str) -> String {
        format!(r#"{{"format":1,"id":"test-tones","name":{{"es":"Tonos","en":"Tones"}},"group":"strings","licence":"CC0-1.0","zones":[{zones}]}}"#)
    }

    #[test]
    fn keys_that_are_not_written_are_shared_at_the_middle() {
        let info = PackInfo::read(&info(r#"{"file":"a.flac","root":48},{"file":"b.flac","root":60},{"file":"c.flac","root":72}"#)).expect("reads");
        let pack = Pack::build(info, &mut |_| Ok(tone(4800))).expect("builds");
        let ranges: Vec<(u8, u8)> = pack.zones.iter().map(|z| (z.low, z.high)).collect();
        assert_eq!(ranges, [(0, 54), (55, 66), (67, 127)]);
    }

    #[test]
    fn takes_of_the_same_note_are_counted() {
        let info = PackInfo::read(&info(r#"{"file":"a.flac","root":60},{"file":"b.flac","root":60},{"file":"c.flac","root":72}"#)).expect("reads");
        let pack = Pack::build(info, &mut |_| Ok(tone(4800))).expect("builds");
        assert_eq!(pack.zones.iter().map(|z| (z.take, z.takes)).collect::<Vec<_>>(), [(0, 2), (1, 2), (0, 1)]);
    }

    #[test]
    fn a_pack_cannot_reach_outside_its_folder_and_must_name_a_licence() {
        assert!(PackInfo::read(&info(r#"{"file":"../secret.flac","root":60}"#)).is_err());
        assert!(PackInfo::read(&info(r#"{"file":"C:/x.flac","root":60}"#)).is_err());
        assert!(PackInfo::read(&info(r#"{"file":"a.flac","root":60}"#).replace("CC0-1.0", " ")).is_err());
        assert!(PackInfo::read(&info(r#"{"file":"a.flac","root":60}"#).replace("test-tones", "Test Tones")).is_err());
        assert!(PackInfo::read(&info(r#"{"file":"a.flac","root":60,"velLow":90,"velHigh":40}"#)).is_err());
    }

    #[test]
    fn a_missing_sound_is_said_by_name() {
        let info = PackInfo::read(&info(r#"{"file":"a.flac","root":60}"#)).expect("reads");
        let why = Pack::build(info, &mut |name| Err(format!("{name} is not there"))).expect_err("fails");
        assert!(why.contains("a.flac"), "{why}");
    }

    #[test]
    fn a_pack_that_could_not_be_read_is_tried_again_later() {
        use std::sync::atomic::AtomicBool;
        static THERE: AtomicBool = AtomicBool::new(false);
        static ASKED: AtomicU64 = AtomicU64::new(0);
        let json = r#"{"format":1,"id":"retry-test","name":{"es":"a","en":"a"},"group":"strings","licence":"CC0-1.0","zones":[{"file":"a.flac","root":60}]}"#;
        let info = PackInfo::read(json).expect("reads");
        offer(info.clone(), Box::new(move || {
            ASKED.fetch_add(1, Ordering::Relaxed);
            if !THERE.load(Ordering::Relaxed) {
                return Err("a.flac: the file is not there".to_string());
            }
            Pack::build(info.clone(), &mut |_| Ok(Arc::new(Sound::new(48_000, 1, vec![0.1; 4800]))))
        }));
        assert!(fetch("retry-test").expect_err("not there yet").contains("a.flac"));
        // Asked again at once (every edit compiles): the files are not read over and over.
        assert!(fetch("retry-test").is_err());
        assert_eq!(ASKED.load(Ordering::Relaxed), 1);
        // The files arrive. After the wait the pack plays, without a restart.
        THERE.store(true, Ordering::Relaxed);
        {
            let mut shelf = SHELF.write().unwrap();
            let entry = shelf.iter_mut().find(|p| p.info.id == "retry-test").unwrap();
            entry.failed = entry.failed.take().map(|(why, when)| (why, when.saturating_sub(RETRY.as_millis() as u64)));
        }
        assert_eq!(fetch("retry-test").expect("plays after the wait").zones.len(), 1);
        assert_eq!(ASKED.load(Ordering::Relaxed), 2);
        remove("retry-test");
    }
}
