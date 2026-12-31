//! The sounds of the open project, in memory: each as the file that goes into the project and as samples to play.
use super::decode;
use crate::say::{Said, say};
use vodkadaw_engine::export::flac_exact;
use vodkadaw_engine::model::Sample;
use vodkadaw_engine::{Bank, Sound};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

#[derive(Clone)]
pub struct Kept {
    pub sample: Sample,
    /// The file as it is stored in the project: FLAC for what came as WAV, else the bytes as they came.
    pub bytes: Arc<Vec<u8>>,
    pub sound: Arc<Sound>,
}

#[derive(Default)]
pub struct Store {
    by_id: BTreeMap<u32, Kept>,
    /// Ids are never given twice in one sitting, so an undo can bring a sound back under its number.
    next: u32,
}

/// How many bits each sample of a WAV file has, when they are plain whole numbers (PCM): 8, 16 or 24.
fn pcm_bits(wav: &[u8]) -> Option<u32> {
    if wav.len() < 12 || &wav[..4] != b"RIFF" || &wav[8..12] != b"WAVE" {
        return None;
    }
    let mut at = 12;
    while at + 8 <= wav.len() {
        let size = u32::from_le_bytes(wav[at + 4..at + 8].try_into().ok()?) as usize;
        if &wav[at..at + 4] == b"fmt " {
            let body = wav.get(at + 8..at + 8 + size.min(40))?;
            let tag = u16::from_le_bytes(body.get(..2)?.try_into().ok()?);
            let bits = u32::from(u16::from_le_bytes(body.get(14..16)?.try_into().ok()?));
            // 0xFFFE: the long form of the header, whose real kind stands further back (1 is PCM there too).
            let plain = tag == 1 || (tag == 0xFFFE && body.get(24..26) == Some(&[1, 0]));
            return (plain && [8, 16, 24].contains(&bits)).then_some(bits);
        }
        at += 8 + size + (size & 1);
    }
    None
}

/// The file to keep for a sound that came as `bytes`. A WAV of whole numbers becomes FLAC with exactly its own
/// numbers, when reading that FLAC gives back the same sound; everything else stays as it came, so nothing is
/// ever lost by converting.
fn to_keep(bytes: Vec<u8>, ending: &str, sound: &Sound) -> (Vec<u8>, String) {
    let Some(bits) = pcm_bits(&bytes).filter(|_| ending == "wav") else { return (bytes, ending.to_string()) };
    let scale = (1u32 << (bits - 1)) as f32;
    let whole: Vec<i32> = sound.data.iter().map(|x| (x * scale).round() as i32).collect();
    let mut packed = Vec::new();
    let same = flac_exact(&whole, sound.channels, sound.rate, bits, &mut packed).is_ok()
        && decode::decode_bytes(packed.clone(), Some("flac")).is_ok_and(|back| back.rate == sound.rate && back.channels == sound.channels && back.data.len() == sound.data.len() && back.data.iter().zip(&sound.data).all(|(a, b)| a == b));
    if same && packed.len() < bytes.len() { (packed, "flac".to_string()) } else { (bytes, "wav".to_string()) }
}

/// The ending of a file's name, when it is a kind of sound we read.
fn sound_ending(path: &Path) -> Said<String> {
    decode::ending(path).filter(|e| decode::KINDS.contains(&e.as_str())).ok_or_else(|| say("Este archivo no es un sonido que podamos leer (WAV, MP3, FLAC, OGG, M4A).", "This is not a sound file we can read (WAV, MP3, FLAC, OGG, M4A)."))
}

impl Store {
    pub fn clear(&mut self) {
        self.by_id.clear();
    }

    /// Takes a sound file from the disk into the project.
    pub fn add_file(&mut self, path: &Path) -> Said<Kept> {
        let ending = sound_ending(path)?;
        let (bytes, sound) = decode::read_file(path)?;
        Ok(self.keep(path, bytes, &ending, sound))
    }

    /// Takes a sound that came as bytes, as a file dropped on the window does. `name` is the file's name: its
    /// ending says what kind of sound it is, the rest becomes the sound's name. No folder is read.
    pub fn add_bytes(&mut self, name: &str, bytes: Vec<u8>) -> Said<Kept> {
        let name = Path::new(name);
        let ending = sound_ending(name)?;
        let sound = decode::decode_bytes(bytes.clone(), Some(&ending))?;
        Ok(self.keep(name, bytes, &ending, sound))
    }

    /// A sound that was made here and never was a file: a take of the microphone. It is kept as FLAC with 24
    /// bits, and what plays is exactly what that file holds. It does not go through the reader of files, whose
    /// limits are for what comes from outside: our own recorder keeps its takes short enough for a project.
    pub fn add_sound(&mut self, name: &str, sound: &Sound) -> Said<Kept> {
        const SCALE: f32 = (1u32 << 23) as f32;
        let whole: Vec<i32> = sound.data.iter().map(|x| if x.is_finite() { (x * SCALE).round().clamp(-SCALE, SCALE - 1.0) as i32 } else { 0 }).collect();
        let mut packed = Vec::new();
        flac_exact(&whole, sound.channels, sound.rate, 24, &mut packed).map_err(|e| crate::say::say_with("No se pudo guardar la grabación.", "The recording could not be kept.", e))?;
        let exact = Sound::new(sound.rate, sound.channels, whole.iter().map(|v| *v as f32 / SCALE).collect());
        Ok(self.keep(Path::new(&format!("{name}.flac")), packed, "flac", exact))
    }

    fn keep(&mut self, named: &Path, bytes: Vec<u8>, ending: &str, sound: Sound) -> Kept {
        let (bytes, ending) = to_keep(bytes, ending, &sound);
        let id = self.next.max(self.by_id.keys().next_back().map_or(0, |id| id + 1)).max(1);
        self.next = id + 1;
        let name = named.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| format!("{id}"));
        let sample = Sample { id, name, file: format!("samples/{id}.{ending}"), rate: sound.rate, channels: u32::from(sound.channels), frames: sound.frames() as u64 };
        let kept = Kept { sample, bytes: Arc::new(bytes), sound: Arc::new(sound) };
        self.by_id.insert(id, kept.clone());
        kept
    }

    /// Takes a sound out of a project file or a recovery copy, under the number it has there.
    pub fn put(&mut self, id: u32, name: &str, file: &str, bytes: Vec<u8>) -> Said<()> {
        let ending = Path::new(file).extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
        let sound = decode::decode_bytes(bytes.clone(), ending.as_deref())?;
        let sample = Sample { id, name: name.to_string(), file: file.to_string(), rate: sound.rate, channels: u32::from(sound.channels), frames: sound.frames() as u64 };
        self.by_id.insert(id, Kept { sample, bytes: Arc::new(bytes), sound: Arc::new(sound) });
        self.next = self.next.max(id + 1);
        Ok(())
    }

    pub fn get(&self, id: u32) -> Option<&Kept> {
        self.by_id.get(&id)
    }

    /// What the engine plays from. The sounds are shared, not copied.
    pub fn bank(&self) -> Bank {
        let mut bank = Bank::new();
        for (id, kept) in &self.by_id {
            bank.put(*id, kept.sound.clone());
        }
        bank
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dropped_sound_comes_in_from_its_bytes() {
        let mut store = Store::default();
        let kept = store.add_bytes("Golpe ñ.wav", decode::tests::tone_wav(44_100, 1, 0.5)).expect("a sound");
        assert_eq!(kept.sample.name, "Golpe ñ");
        assert_eq!(kept.sample.frames, 22_050);
        assert!(store.get(kept.sample.id).is_some());
        // What is no sound gets a sentence, and nothing is kept.
        assert!(store.add_bytes("notes.txt", b"hello".to_vec()).is_err());
        assert!(store.add_bytes("broken.wav", b"hello".to_vec()).is_err());
        assert_eq!(store.by_id.len(), 1);
    }

    #[test]
    fn a_wave_file_is_kept_as_flac_and_sounds_the_same() {
        let folder = std::env::temp_dir().join(format!("vodkadaw-store-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("folder");
        let file = folder.join("Tone One.wav");
        let wave = decode::tests::tone_wav(44_100, 2, 1.0);
        std::fs::write(&file, &wave).expect("file");
        let mut store = Store::default();
        let kept = store.add_file(&file).expect("a sound");
        assert_eq!((kept.sample.id, kept.sample.name.as_str(), kept.sample.file.as_str()), (1, "Tone One", "samples/1.flac"));
        assert!(kept.bytes.len() < wave.len() / 2, "{} of {}", kept.bytes.len(), wave.len());
        assert_eq!(pcm_bits(&wave), Some(16));
        assert_eq!(pcm_bits(b"RIFF....WAVEfmt "), None);
        let direct = decode::decode_bytes(wave, Some("wav")).expect("wave");
        assert_eq!(kept.sound.data.len(), direct.data.len());
        assert!(kept.sound.data.iter().zip(&direct.data).all(|(a, b)| a == b), "the engine plays the samples of the file itself");
        let second = store.add_file(&file).expect("a sound");
        assert_eq!(second.sample.id, 2);
        assert_eq!(store.bank().len(), 2);
        assert!(store.add_file(&folder.join("none.txt")).is_err());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
