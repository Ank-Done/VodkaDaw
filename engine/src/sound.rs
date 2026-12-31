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

/// What was worked out about a recording, kept for as long as the recording itself is: its pitch, and the last
/// few forms with moved notes. For the whole program and not for one bank: every change of a project makes a
/// new bank, and a hand that drags a note must not wait for the pitch of three minutes of singing each time.
struct Heard {
    of: std::sync::Weak<Sound>,
    track: Arc<crate::dsp::pitch::Track>,
    tuned: Vec<(Vec<crate::model::TuneNote>, Arc<Sound>)>,
}
static HEARD: Mutex<Vec<Heard>> = Mutex::new(Vec::new());
/// Forms with moved notes kept for each recording: the newest, and the ones an undo goes back to.
const TUNED: usize = 3;

fn heard<T>(of: &Arc<Sound>, with: impl FnOnce(&mut Heard) -> T) -> T {
    let mut all = HEARD.lock().unwrap_or_else(|e| e.into_inner());
    // A recording that nobody holds any more takes what was known about it along.
    all.retain(|h| h.of.strong_count() > 0);
    let at = match all.iter().position(|h| std::ptr::eq(h.of.as_ptr(), Arc::as_ptr(of))) {
        Some(at) => at,
        None => {
            let mono = if of.channels == 1 { None } else { Some(of.mono()) };
            let track = crate::dsp::pitch::track(mono.as_ref().map_or(&of.data, |m| &m.data), of.rate);
            all.push(Heard { of: Arc::downgrade(of), track: Arc::new(track), tuned: Vec::new() });
            all.len() - 1
        }
    };
    with(&mut all[at])
}

/// The pitch of a recording, measured once.
pub fn pitch_of(sound: &Arc<Sound>) -> Arc<crate::dsp::pitch::Track> {
    heard(sound, |h| h.track.clone())
}

fn tuned(from: &Arc<Sound>, notes: &[crate::model::TuneNote]) -> Arc<Sound> {
    heard(from, |h| {
        if let Some(i) = h.tuned.iter().position(|(n, _)| n == notes) {
            let found = h.tuned.remove(i);
            let sound = found.1.clone();
            h.tuned.push(found);
            return sound;
        }
        let sound = Arc::new(crate::dsp::psola::retune(from, &h.track, notes));
        h.tuned.push((notes.to_vec(), sound.clone()));
        let extra = h.tuned.len().saturating_sub(TUNED);
        h.tuned.drain(..extra);
        sound
    })
}
