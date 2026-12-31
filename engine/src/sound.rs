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
        let from = self.sounds.get(&id)?;
        let mut kept = self.fitted.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = kept.iter().position(|f| Arc::ptr_eq(&f.from, from) && f.frames == frames && f.semitones == semitones.to_bits()) {
            // The one just used goes to the end: the front is what is dropped first.
            let found = kept.remove(i);
            let sound = found.sound.clone();
            kept.push(found);
            return Some(sound);
        }
        let sound = Arc::new(crate::dsp::stretch::fit(from, frames, semitones));
        kept.push(Fitted { from: from.clone(), frames, semitones: semitones.to_bits(), sound: sound.clone() });
        let mut size: usize = kept.iter().map(|f| f.sound.data.len()).sum();
        while size > KEPT && kept.len() > 1 {
            size -= kept.remove(0).sound.data.len();
        }
        Some(sound)
    }
}
