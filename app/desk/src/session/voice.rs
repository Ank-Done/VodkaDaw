//! The commands of a sitting for a voice: the microphone, takes, and the notes of a recording.
use super::*;
use crate::files::store::Kept;
use crate::mic::{Left, Mic, Opened, Place};
use vodkadaw_engine::dsp::pitch;
use vodkadaw_engine::export::{Bits, wav};

/// Where the song is and how late it is heard, for the microphone's listener.
pub(super) fn place_of(studio: Arc<Studio>, meter: Arc<crate::sound::Meter>) -> Arc<dyn Fn() -> Place + Send + Sync> {
    Arc::new(move || {
        let desk = studio.desk();
        let rate = f64::from(meter.rate.load(Relaxed).max(1));
        let device = f64::from(meter.device_rate.load(Relaxed).max(1));
        // From the engine to the ear: effects that look ahead, the filter before a fast sound card, the buffer
        // that is being filled, and what the system says lies behind it.
        let late = f64::from(desk.seen.latency) / rate + (f64::from(meter.ahead_us.load(Relaxed)) + f64::from(meter.filter_us.load(Relaxed))) / 1e6 + f64::from(meter.buffer.load(Relaxed)) / device;
        Place { playing: desk.seen.playing, at: desk.seen.at, seen: desk.seen_at, ticks_a_second: desk.remote.current().bpm / 60.0 * f64::from(vodkadaw_engine::model::PPQ), late }
    })
}

impl Session {
    pub fn voice_inputs(&self) -> Vec<String> {
        Mic::inputs()
    }

    /// Turns the microphone on. The screens call this when the person presses the button for it, never before.
    pub fn voice_open(&self, device: Option<String>) -> Said<Opened> {
        // A rehearsal runs with nobody at the computer: it must not listen to the room.
        if self.home.contained {
            return Err(say("Un ensayo del programa no abre el micrófono.", "A rehearsal of the program does not open the microphone."));
        }
        self.mic.open(device.filter(|d| !d.is_empty()))
    }

    pub fn voice_close(&self) {
        self.mic.close();
    }

    pub fn voice_hear(&self, on: bool) {
        self.mic.hear(on);
    }

    pub fn voice_record(&self, correction_ms: f64) -> Said<()> {
        self.mic.record(correction_ms)
    }

    /// Ends the take. It becomes a sound of the project; the screens put its clip into the song at `at`.
    /// Null when nothing was recorded.
    pub fn voice_stop(&self) -> Said<Value> {
        let Some(take) = self.mic.stop()? else { return Ok(Value::Null) };
        let number = self.takes.fetch_add(1, Relaxed) + 1;
        let kept = self.add_sound(&format!("{} {number}", say("Voz", "Voice")), &take.sound)?;
        // Now it is in the project, and the recovery copy of the project takes care of it.
        if let Some(file) = take.file {
            let _ = std::fs::remove_file(file);
        }
        Ok(json!({ "sample": kept.sample, "peaks": peaks::base64_f32(&peaks::peaks(&kept.sound, PEAKS)), "at": take.at.max(0.0).round() }))
    }

    /// A sound that was made here and not read from a file comes into the project: a take of the microphone,
    /// and whatever else sings later.
    pub fn add_sound(&self, name: &str, sound: &vodkadaw_engine::Sound) -> Said<Kept> {
        let mut bytes = Vec::new();
        wav(sound, Bits::I24, &mut bytes).map_err(|e| crate::say::say_with("No se pudo guardar la grabación.", "The recording could not be kept.", e))?;
        hold(&self.studio.store).add_bytes(&format!("{name}.wav"), bytes)
    }

    pub fn voice_left(&self) -> Vec<Left> {
        self.mic.left()
    }

    /// A take that a crash left behind comes into the project.
    pub fn voice_take_back(&self, name: &str) -> Said<Value> {
        let sound = self.mic.read_left(name)?;
        let number = self.takes.fetch_add(1, Relaxed) + 1;
        let kept = self.add_sound(&format!("{} {number}", say("Voz recuperada", "Recovered voice")), &sound)?;
        self.mic.drop_left(name);
        Ok(json!({ "sample": kept.sample, "peaks": peaks::base64_f32(&peaks::peaks(&kept.sound, PEAKS)) }))
    }

    pub fn voice_drop(&self, name: &str) {
        self.mic.drop_left(name);
    }

    /// The pitch of a sound of the project, a hundred times a second, and the notes it was cut into. Takes a
    /// moment for a long recording the first time: call it off the thread that answers the window.
    pub fn voice_notes(&self, sample: u32) -> Said<Value> {
        let sound = hold(&self.studio.store).get(sample).map(|kept| kept.sound.clone()).ok_or_else(|| say("Este sonido no está en el proyecto.", "This sound is not in the project."))?;
        let track = vodkadaw_engine::sound::pitch_of(&sound);
        let notes: Vec<Value> = pitch::notes(&track).iter().map(|n| json!({ "s": n.s, "e": n.e, "midi": n.midi })).collect();
        Ok(json!({ "rate": track.rate, "frames": track.frames, "hop": track.hop, "hz": peaks::base64_f32(&track.hz), "level": peaks::base64_f32(&track.level), "notes": notes }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_made_sound_becomes_a_sample_and_its_notes_are_found() {
        let home = crate::home::Home { data: std::env::temp_dir().join(format!("vodkadaw-voice-{}", std::process::id())), music: None, documents: None, demos: None, games: Vec::new(), contained: true };
        let folder = home.data.clone();
        let _ = std::fs::remove_dir_all(&folder);
        let session = Session::open(Start { home, silent: true, copy_every: Duration::from_secs(3600), started_with: None }, Arc::new(|_: &str, _: Value| {})).expect("a sitting");
        crate::say::set_language("en");
        // Two notes: an A of 220 Hz and the C above it, each with a few overtones.
        let tone = |hz: f32, i: usize| (1..6).map(|k| (i as f32 * hz * k as f32 * std::f32::consts::TAU / 48_000.0).sin() / k as f32).sum::<f32>() * 0.2;
        let mut data: Vec<f32> = (0..24_000).map(|i| tone(220.0, i)).collect();
        data.extend(vec![0.0; 9600]);
        data.extend((0..24_000).map(|i| tone(261.63, i)));
        let kept = session.add_sound("Voice 1", &vodkadaw_engine::Sound::new(48_000, 1, data)).expect("a sample");
        assert_eq!((kept.sample.name.as_str(), kept.sample.frames, kept.sample.file.ends_with(".flac")), ("Voice 1", 57_600, true));
        let found = session.voice_notes(kept.sample.id).expect("notes");
        let notes = found["notes"].as_array().expect("a list");
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert!((notes[0]["midi"].as_f64().expect("a tone") - 57.0).abs() < 0.05 && (notes[1]["midi"].as_f64().expect("a tone") - 60.0).abs() < 0.05, "{notes:?}");
        assert_eq!((found["hop"].as_u64(), found["frames"].as_u64()), (Some(480), Some(57_600)));
        assert!(session.voice_notes(999).is_err());
        // A rehearsal never opens the microphone, and says so; without one there is nothing to record or stop.
        assert!(session.voice_open(None).expect_err("no microphone in a rehearsal").contains("rehearsal"));
        assert!(session.voice_record(0.0).is_err() && session.voice_stop().is_err());
        assert!(session.voice_left().is_empty());
        session.close();
        let _ = std::fs::remove_dir_all(&folder);
    }
}
