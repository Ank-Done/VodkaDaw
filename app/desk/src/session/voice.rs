//! The commands of a sitting for a voice: the microphone, takes, and the notes of a recording.
use super::*;
use crate::files::store::Kept;
use crate::mic::{Left, Mic, Opened, Place};
use vodkadaw_engine::dsp::pitch;

/// Where the song is and how late it is heard, for the microphone's listener.
pub(super) fn place_of(studio: Arc<Studio>, meter: Arc<crate::sound::Meter>) -> Arc<dyn Fn() -> Place + Send + Sync> {
    Arc::new(move || {
        let desk = studio.desk();
        let rate = f64::from(meter.rate.load(Relaxed).max(1));
        let device = f64::from(meter.device_rate.load(Relaxed).max(1));
        // From the engine to the ear: effects that look ahead, the filter before a fast sound card, the buffer
        // that is being filled, and what the system says lies behind it.
        let late = f64::from(desk.seen.latency) / rate + (f64::from(meter.ahead_us.load(Relaxed)) + f64::from(meter.filter_us.load(Relaxed))) / 1e6 + f64::from(meter.buffer.load(Relaxed)) / device;
        Place {
            playing: desk.seen.playing,
            at: desk.seen.at,
            seen: desk.seen_at,
            ticks_a_second: desk.remote.current().bpm / 60.0 * f64::from(vodkadaw_engine::model::PPQ),
            late,
            counting: desk.seen.count > 0.0,
            in_song: desk.mode() == vodkadaw_engine::Mode::Song,
            from: desk.looped().map_or(0.0, |(start, _)| start as f64),
        }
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

    /// The page says it is there: once a second while the microphone is open. When it stops, the microphone is
    /// let go (see `mic::SILENT`).
    pub fn voice_beat(&self) {
        self.mic.beat();
    }

    pub fn voice_hear(&self, on: bool) {
        self.mic.hear(on);
    }

    pub fn voice_record(&self, correction_ms: f64) -> Said<()> {
        self.mic.record(correction_ms)
    }

    /// Ends the take. It becomes a sound of the project; the screens put its clip into the song at `at` (null:
    /// at their own play line). Null in all when nothing was recorded.
    pub fn voice_stop(&self) -> Said<Value> {
        let Some(take) = self.mic.stop()? else { return Ok(Value::Null) };
        self.place(take)
    }

    /// A take becomes a sound of the project. Its own file stays on the disk until a save or a recovery copy
    /// holds that sound: until then it is the only thing a crash would leave of the take.
    fn place(&self, take: crate::mic::Take) -> Said<Value> {
        let number = self.takes.fetch_add(1, Relaxed) + 1;
        let kept = self.add_sound(&format!("{} {number}", say("Voz", "Voice")), &take.sound)?;
        if let Some(file) = take.file {
            self.mic.keep_until_safe(vec![kept.sample.id], file);
        }
        Ok(json!({ "sample": kept.sample, "peaks": peaks::base64_f32(&peaks::peaks(&kept.sound, PEAKS)), "at": take.at.map(|at| at.max(0.0).round()) }))
    }

    /// A take ended by itself: it comes into the project like one that was stopped, and the screens hear why.
    pub(super) fn take_ended(&self, take: crate::mic::Take, why: crate::mic::Why) {
        self.tell_ended(take, why.sentence());
    }
    fn tell_ended(&self, take: crate::mic::Take, why: String) {
        let mut told = match self.place(take) {
            Ok(placed) => placed,
            // It could not be kept as a sound: its file is still there and waits in the list.
            Err(e) => json!({ "failed": e }),
        };
        told["why"] = json!(why);
        self.tell.tell("voice", json!({ "ended": told }));
    }

    /// The window is asked to close while a take runs. The take is stopped and comes into the song first, as a
    /// stop by hand would do it: so it lands in the song it was sung to, and the question about unsaved work that
    /// follows is about a song that has it. True when a take came in.
    pub fn take_before_leaving(&self) -> bool {
        if !self.mic.recording() {
            return false;
        }
        let Ok(Some(take)) = self.mic.stop() else { return false };
        self.tell_ended(take, say("La toma se detuvo porque la ventana se iba a cerrar. Está en la canción.", "The take was stopped because the window was about to close. It is in the song."));
        true
    }

    /// A sound that was made here and not read from a file comes into the project: a take of the microphone,
    /// and whatever else sings later.
    pub fn add_sound(&self, name: &str, sound: &vodkadaw_engine::Sound) -> Said<Kept> {
        hold(&self.studio.store).add_sound(name, sound)
    }

    pub fn voice_left(&self) -> Vec<Left> {
        self.mic.left()
    }

    /// A take that was not finished comes into the project. One that is longer than a sound of a project may be
    /// (an older program recorded up to 20 minutes) comes as several sounds, one after the other: `more`.
    pub fn voice_take_back(&self, name: &str) -> Said<Value> {
        let path = self.mic.path_left(name)?;
        let sound = self.mic.read_left(name)?;
        let number = self.takes.fetch_add(1, Relaxed) + 1;
        let most = crate::mic::longest(sound.rate).max(1);
        let parts: Vec<&[f32]> = sound.data.chunks(most).collect();
        let mut all = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            let label = if parts.len() == 1 { format!("{} {number}", say("Voz recuperada", "Recovered voice")) } else { format!("{} {number} ({}/{})", say("Voz recuperada", "Recovered voice"), i + 1, parts.len()) };
            let kept = self.add_sound(&label, &vodkadaw_engine::Sound::new(sound.rate, 1, part.to_vec()))?;
            all.push(kept);
        }
        self.mic.keep_until_safe(all.iter().map(|k| k.sample.id).collect(), path);
        let told = |k: &Kept| json!({ "sample": k.sample, "peaks": peaks::base64_f32(&peaks::peaks(&k.sound, PEAKS)) });
        let mut first = all.first().map(told).ok_or_else(|| say("Esa grabación ya no se puede leer.", "That recording can no longer be read."))?;
        first["more"] = Value::Array(all.iter().skip(1).map(told).collect());
        Ok(first)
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
    use std::time::Instant;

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

    type Events = Arc<Mutex<Vec<(String, Value)>>>;
    fn sitting(name: &str) -> (Arc<Session>, PathBuf, Events) {
        let folder = std::env::temp_dir().join(format!("vodkadaw-voice-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let home = crate::home::Home { data: folder.clone(), music: None, documents: None, demos: None, games: Vec::new(), contained: true };
        let events: Events = Arc::new(Mutex::new(Vec::new()));
        let seen = events.clone();
        let session = Session::open(Start { home, silent: true, copy_every: Duration::from_secs(3600), started_with: None }, Arc::new(move |name: &str, what: Value| if name == "voice" { hold(&seen).push((name.to_string(), what)) })).expect("a sitting");
        crate::say::set_language("en");
        (session, folder, events)
    }
    /// A project with these sounds in it, as the screens send it.
    fn project(name: &str, samples: &[Value]) -> Value {
        use vodkadaw_engine::model::*;
        let strip = Strip { id: 0, name: "Master".into(), color: String::new(), volume_db: 0.0, pan: 0.0, width: 1.0, mute: false, solo: false, slots: Vec::new(), sends: Vec::new(), out: 0 };
        let blank = Project {
            format: 1, name: name.into(), by: String::new(), bpm: 120.0, beats_per_bar: 4, swing: 0.0, key: None, channels: Vec::new(), patterns: Vec::new(), playlist: Playlist::default(),
            automations: Vec::new(), mixer: vec![strip], markers: Vec::new(), samples: Vec::new(), sung: Vec::new(), game: GameInfo::default(),
        };
        let mut value = serde_json::to_value(blank).expect("a project");
        value["samples"] = Value::Array(samples.to_vec());
        value
    }
    fn take_files(folder: &Path) -> usize {
        std::fs::read_dir(folder.join("takes")).map(|list| list.flatten().count()).unwrap_or(0)
    }
    /// Sings into a made feed for this long.
    fn sing(feed: &crate::mic::Feed, seconds: f64) {
        let clock = Instant::now();
        let mut n = 0u64;
        while (n as f64) < seconds * 8000.0 {
            let data: Vec<f32> = (0..80).map(|i| ((n + i) as f32 * 220.0 * std::f32::consts::TAU / 8000.0).sin() * 0.4).collect();
            let captured = clock + Duration::from_secs_f64(n as f64 / 8000.0);
            std::thread::sleep((captured + Duration::from_millis(10)).saturating_duration_since(Instant::now()));
            feed.give(&data, captured);
            n += 80;
        }
    }

    #[test]
    fn a_long_take_that_was_left_behind_comes_back_in_parts_that_save_and_open() {
        let (session, folder, _) = sitting("long");
        // Sixteen minutes at 8 kHz, as an older program could leave it: longer than a sound of a project may be.
        let takes = folder.join("takes");
        std::fs::create_dir_all(&takes).expect("the folder");
        let frames = 960 * 8000usize;
        let mut bytes = Vec::with_capacity(12 + frames * 4);
        bytes.extend_from_slice(b"VDKTAKE1");
        bytes.extend_from_slice(&8000u32.to_le_bytes());
        for i in 0..frames {
            bytes.extend_from_slice(&((i as f32 * 0.1).sin() * 0.3).to_le_bytes());
        }
        std::fs::write(takes.join("old.take"), bytes).expect("the take");
        assert_eq!(session.voice_left().len(), 1);
        let back = session.voice_take_back("old.take").expect("the long take comes back");
        let mut samples = vec![back["sample"].clone()];
        samples.extend(back["more"].as_array().expect("the rest").iter().map(|m| m["sample"].clone()));
        let lengths: Vec<u64> = samples.iter().map(|s| s["frames"].as_u64().expect("frames")).collect();
        assert_eq!(lengths.iter().sum::<u64>(), frames as u64, "nothing of it is lost: {lengths:?}");
        assert!(lengths.len() == 2 && lengths.iter().all(|l| *l <= crate::mic::longest(8000) as u64), "{lengths:?}");
        assert!(session.voice_left().is_empty(), "it is in the project now, not in the list");
        // Save, and open again: every part is there.
        let file = folder.join("long.vodka");
        session.grants.write(&file);
        let saved = session.save_project(project("Long", &samples), &file.to_string_lossy()).expect("saved");
        assert_eq!(take_files(&folder), 0, "the save holds it: the take's own file is gone");
        let opened = session.open_project(&saved).expect("opens again");
        assert!(opened["missing"].as_array().is_some_and(|m| m.is_empty()), "missing: {}", opened["missing"]);
        assert_eq!(opened["project"]["samples"].as_array().map(|s| s.len()), Some(2));
        // The limit itself keeps to what the reader of files accepts, at every rate.
        for rate in [8000u32, 44_100, 48_000, 96_000, 192_000] {
            let most = crate::mic::longest(rate) as f64;
            assert!(most / f64::from(rate) <= crate::files::decode::MAX_SECONDS - 59.0 && most * 3.0 < crate::files::decode::MAX_FILE_BYTES as f64 * 0.91, "{rate}: {most}");
        }
        session.close();
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_file_of_a_take_stays_until_a_copy_or_a_save_holds_its_sound() {
        let (session, folder, _) = sitting("safe");
        let feed = session.mic.open_made(8000);
        sing(&feed, 0.05);
        session.voice_record(0.0).expect("recording");
        sing(&feed, 0.4);
        let take = session.voice_stop().expect("stopped");
        assert!(take["sample"]["frames"].as_u64().is_some_and(|f| f > 2000), "{take}");
        assert_eq!(take_files(&folder), 1, "the project is only in memory: a crash now must still find the take");
        assert!(session.voice_left().is_empty(), "but it is not offered as one that was left behind");
        // The screens send the project with the take in it, and a recovery copy is written.
        session.set_project(project("Before", &[]), 1).expect("set");
        session.set_project(project("With the take", &[take["sample"].clone()]), 2).expect("set");
        assert!(session.copy_now(), "a copy is written");
        assert_eq!(take_files(&folder), 0, "the copy holds the sound: the take's own file can go");
        session.close();
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_take_that_ends_by_itself_comes_into_the_project_and_the_screens_hear_why() {
        let (session, folder, events) = sitting("ended");
        let feed = session.mic.open_made(8000);
        feed.limit(2400);
        sing(&feed, 0.05);
        session.voice_record(0.0).expect("recording");
        sing(&feed, 0.6);
        let ended: Vec<Value> = hold(&events).iter().filter(|(_, what)| !what["ended"].is_null()).map(|(_, what)| what["ended"].clone()).collect();
        assert_eq!(ended.len(), 1, "{ended:?}");
        let id = ended[0]["sample"]["id"].as_u64().expect("a sound of the project") as u32;
        assert_eq!(ended[0]["sample"]["frames"], 2400);
        assert!(ended[0]["why"].as_str().is_some_and(|w| w.contains("longest")) && ended[0]["at"] == 0.0, "{}", ended[0]);
        assert!(hold(&session.studio.store).get(id).is_some());
        assert!(session.voice_left().is_empty(), "the list of takes that were left has nothing new in it");
        // The window is asked to close during a take: it comes into the song first.
        feed.limit(usize::MAX);
        assert!(!session.take_before_leaving(), "no take runs");
        session.voice_record(0.0).expect("recording");
        sing(&feed, 0.3);
        assert!(session.take_before_leaving());
        let ended: Vec<Value> = hold(&events).iter().filter(|(_, what)| !what["ended"].is_null()).map(|(_, what)| what["ended"].clone()).collect();
        assert!(ended.len() == 2 && ended[1]["sample"]["frames"].as_u64().is_some_and(|f| f > 1600) && ended[1]["why"].as_str().is_some_and(|w| w.contains("close")), "{ended:?}");
        assert!(!session.mic.recording() && session.voice_left().is_empty());
        session.close();
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn opening_another_project_during_a_take_does_not_put_the_take_into_it() {
        let (session, folder, _) = sitting("other");
        let file = folder.join("other.vodka");
        session.grants.write(&file);
        let saved = session.save_project(project("Other", &[]), &file.to_string_lossy()).expect("saved");
        let feed = session.mic.open_made(8000);
        sing(&feed, 0.05);
        session.voice_record(0.0).expect("recording");
        sing(&feed, 0.4);
        session.open_project(&saved).expect("opens");
        assert!(!session.mic.recording(), "the take is over");
        assert!(session.voice_stop().expect("open").is_null(), "and nothing of it comes into the project that was opened");
        let left = session.voice_left();
        assert!(left.len() == 1 && left[0].seconds > 0.3, "it waits in the list: {left:?}");
        session.close();
        let _ = std::fs::remove_dir_all(&folder);
    }
}
