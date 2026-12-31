//! Sound as plain numbers: what the bank holds, what `render` gives back and what the exporters write.
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Frames of sound, interleaved when there is more than one channel (left, right, left, right ...).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sound {
    pub rate: u32,
    pub channels: u16,
    pub data: Vec<f32>,
}

impl Sound {
    pub fn new(rate: u32, channels: u16, data: Vec<f32>) -> Sound {
        Sound { rate: rate.max(1), channels: channels.max(1), data }
    }
    pub fn frames(&self) -> usize {
        self.data.len() / self.channels.max(1) as usize
    }
    pub fn seconds(&self) -> f64 {
        self.frames() as f64 / self.rate.max(1) as f64
    }
    /// One frame as left and right. A mono sound gives the same on both sides, a missing frame silence.
    #[inline(always)]
    pub fn at(&self, frame: usize) -> (f32, f32) {
        let ch = self.channels as usize;
        let i = frame * ch;
        if i + ch > self.data.len() {
            (0.0, 0.0)
        } else if ch == 1 {
            (self.data[i], self.data[i])
        } else {
            (self.data[i], self.data[i + 1])
        }
    }
    /// The highest level of any sample.
    pub fn peak(&self) -> f32 {
        self.data.iter().fold(0.0, |m, v| m.max(v.abs()))
    }
    /// All channels mixed to one.
    pub fn mono(&self) -> Sound {
        let ch = self.channels.max(1) as usize;
        let data = self.data.chunks_exact(ch).map(|f| f.iter().sum::<f32>() / ch as f32).collect();
        Sound { rate: self.rate, channels: 1, data }
    }
}

/// The decoded samples of a project by their id. Whoever opens the project file fills it; the engine never reads
/// a file itself.
#[derive(Debug, Clone, Default)]
pub struct Bank {
    sounds: HashMap<u32, Arc<Sound>>,
    /// Sounds brought to another length or pitch, kept so that the same work is not done twice. Copies of a bank
    /// share them.
    fitted: Arc<Mutex<Vec<Fitted>>>,
}

#[derive(Debug)]
struct Fitted {
    /// The sound it was made from. A sample that was replaced under the same id is another sound.
    from: Arc<Sound>,
    frames: usize,
    semitones: u32,
    sound: Arc<Sound>,
}

/// How much fitted sound is kept, in samples (64 MB). Turning the tempo makes a new one at every stop; the oldest go.
const KEPT: usize = 16_000_000;

impl Bank {
    pub fn new() -> Bank {
        Bank::default()
    }
    pub fn insert(&mut self, id: u32, sound: Sound) {
        self.sounds.insert(id, Arc::new(sound));
    }
    pub fn put(&mut self, id: u32, sound: Arc<Sound>) {
        self.sounds.insert(id, sound);
    }
    pub fn remove(&mut self, id: u32) {
        self.sounds.remove(&id);
    }
    pub fn get(&self, id: u32) -> Option<&Arc<Sound>> {
        self.sounds.get(&id)
    }
    pub fn len(&self) -> usize {
        self.sounds.len()
    }
    pub fn is_empty(&self) -> bool {
        self.sounds.is_empty()
    }
    /// The sample `id` with exactly `frames` frames (at its own rate) and its pitch moved by `semitones`. Slow the
    /// first time, at once after that: the same sound comes back, not a copy. Never call it in the sound thread.
    pub fn fitted(&self, id: u32, frames: usize, semitones: f32) -> Option<Arc<Sound>> {
        Some(self.fitted_from(self.sounds.get(&id)?, frames, semitones))
    }
    /// The same for a sound that is not a sample itself: a recording with its notes moved by hand.
    pub fn fitted_from(&self, from: &Arc<Sound>, frames: usize, semitones: f32) -> Arc<Sound> {
        let mut kept = self.fitted.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = kept.iter().position(|f| Arc::ptr_eq(&f.from, from) && f.frames == frames && f.semitones == semitones.to_bits()) {
            // The one just used goes to the end: the front is what is dropped first.
            let found = kept.remove(i);
            let sound = found.sound.clone();
            kept.push(found);
            return sound;
        }
        let sound = Arc::new(crate::dsp::stretch::fit(from, frames, semitones));
        kept.push(Fitted { from: from.clone(), frames, semitones: semitones.to_bits(), sound: sound.clone() });
        let mut size: usize = kept.iter().map(|f| f.sound.data.len()).sum();
        while size > KEPT && kept.len() > 1 {
            size -= kept.remove(0).sound.data.len();
        }
        sound
    }
    /// The sample `id` with its sung notes moved as `notes` say (see `dsp::psola`). Slow the first time; the same
    /// sound comes back while the recording and the notes are the same. Never call it in the sound thread.
    pub fn tuned(&self, id: u32, notes: &[crate::model::TuneNote]) -> Option<Arc<Sound>> {
        let from = self.sounds.get(&id)?;
        Some(if crate::dsp::psola::changes(notes) { tuned(from, notes) } else { from.clone() })
    }
}

/// What was worked out about a recording, kept for as long as the recording itself is: its pitch, the moved
/// notes that were made from it, and the last forms with moved notes. For the whole program and not for one
/// bank: every change of a project makes a new bank, and a hand that drags a note must not wait for the pitch of
/// three minutes of singing each time.
struct Heard {
    of: std::sync::Weak<Sound>,
    track: Arc<crate::dsp::pitch::Track>,
    /// Each moved note as it sounds, by the note without its level: the level is laid on afterwards.
    pieces: Vec<(crate::model::TuneNote, Arc<Vec<f32>>, u64)>,
    tuned: Vec<(Vec<crate::model::TuneNote>, Arc<Sound>, u64)>,
}
/// Held only to look something up or to put something in, never while a recording is measured or a note is made:
/// the pitch view of one recording must not wait for the retune of another.
static HEARD: Mutex<Vec<Heard>> = Mutex::new(Vec::new());
/// Counts the uses, so that what was used longest ago goes first.
static USED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
/// How many notes were made in all: for whoever checks that only what changed is made again.
pub static PIECES_MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// Samples of moved notes, and of whole forms that no plan holds any more, that are kept for all recordings
/// together (4 bytes each). A form that a plan still plays is never dropped and does not count: it is in memory
/// anyway.
const KEPT_PIECES: usize = 24_000_000;
const KEPT_TUNED: usize = 24_000_000;

fn used() -> u64 {
    USED.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// Looks at what is known about a recording, if anything is. The lock is held for `with` only.
fn known<T>(of: &Arc<Sound>, with: impl FnOnce(&mut Heard) -> T) -> Option<T> {
    let mut all = HEARD.lock().unwrap_or_else(|e| e.into_inner());
    // A recording that nobody holds any more takes what was known about it along.
    all.retain(|h| h.of.strong_count() > 0);
    all.iter_mut().find(|h| std::ptr::eq(h.of.as_ptr(), Arc::as_ptr(of))).map(with)
}

/// The pitch of a recording, measured once.
pub fn pitch_of(sound: &Arc<Sound>) -> Arc<crate::dsp::pitch::Track> {
    if let Some(track) = known(sound, |h| h.track.clone()) {
        return track;
    }
    // Measured with no lock held. Two that ask at the same moment both measure; the first to finish is kept.
    let mono = if sound.channels == 1 { None } else { Some(sound.mono()) };
    let track = Arc::new(crate::dsp::pitch::track(mono.as_ref().map_or(&sound.data, |m| &m.data), sound.rate));
    if let Some(first) = known(sound, |h| h.track.clone()) {
        return first;
    }
    let mut all = HEARD.lock().unwrap_or_else(|e| e.into_inner());
    all.push(Heard { of: Arc::downgrade(sound), track: track.clone(), pieces: Vec::new(), tuned: Vec::new() });
    track
}

/// Drops what was used longest ago until what is kept fits.
fn trim(all: &mut [Heard]) {
    loop {
        let size: usize = all.iter().flat_map(|h| &h.pieces).map(|p| p.1.len()).sum();
        let Some((h, i)) = (size > KEPT_PIECES).then(|| all.iter().enumerate().flat_map(|(h, x)| x.pieces.iter().enumerate().map(move |(i, p)| (p.2, h, i))).min()).flatten().map(|(_, h, i)| (h, i)) else { break };
        all[h].pieces.remove(i);
    }
    loop {
        // Only forms that nothing else holds: a plan that plays one keeps it alive whatever is done here.
        let free = |t: &(Vec<crate::model::TuneNote>, Arc<Sound>, u64)| Arc::strong_count(&t.1) == 1;
        let size: usize = all.iter().flat_map(|h| &h.tuned).filter(|t| free(t)).map(|t| t.1.data.len()).sum();
        let Some((h, i)) = (size > KEPT_TUNED).then(|| all.iter().enumerate().flat_map(|(h, x)| x.tuned.iter().enumerate().filter(|(_, t)| free(t)).map(move |(i, t)| (t.2, h, i))).min()).flatten().map(|(_, h, i)| (h, i)) else { break };
        all[h].tuned.remove(i);
    }
}

fn tuned(from: &Arc<Sound>, notes: &[crate::model::TuneNote]) -> Arc<Sound> {
    use crate::dsp::psola;
    let notes = psola::moved(notes, from.frames());
    if notes.is_empty() {
        return from.clone();
    }
    let track = pitch_of(from);
    if track.hop == 0 {
        return from.clone();
    }
    let found = known(from, |h| {
        h.tuned.iter_mut().find(|t| t.0 == notes).map(|t| {
            t.2 = used();
            t.1.clone()
        })
    });
    if let Some(sound) = found.flatten() {
        return sound;
    }
    // The notes that were made before come from the store; only a note that changed is made, with no lock held.
    let keys: Vec<crate::model::TuneNote> = notes.iter().map(|n| crate::model::TuneNote { gain_db: 0.0, ..*n }).collect();
    let have = known(from, |h| {
        keys.iter()
            .map(|k| {
                h.pieces.iter_mut().find(|p| p.0 == *k).map(|p| {
                    p.2 = used();
                    p.1.clone()
                })
            })
            .collect::<Vec<_>>()
    });
    let mut pieces = have.unwrap_or_else(|| vec![None; keys.len()]);
    let mut fresh = Vec::new();
    for (i, piece) in pieces.iter_mut().enumerate() {
        if piece.is_none() {
            *piece = Some(Arc::new(psola::piece(from, &track, &notes[i])));
            PIECES_MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            fresh.push(i);
        }
    }
    let pieces: Vec<Arc<Vec<f32>>> = pieces.into_iter().flatten().collect();
    let sound = Arc::new(psola::lay(from, &notes, &pieces.iter().map(|p| p.as_slice()).collect::<Vec<_>>()));
    let mut all = HEARD.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(h) = all.iter_mut().find(|h| std::ptr::eq(h.of.as_ptr(), Arc::as_ptr(from))) {
        for i in fresh {
            h.pieces.push((keys[i], pieces[i].clone(), used()));
        }
        h.tuned.push((notes, sound.clone(), used()));
    }
    trim(&mut all);
    sound
}
