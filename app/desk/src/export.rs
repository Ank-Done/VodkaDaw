//! Writing the song out: one sound file, one file for each channel, or the file the games play. A song of some
//! minutes takes seconds to render, so this has a thread of its own, says how far it is, and can be stopped.
use crate::desk::{Studio, hold};
use crate::home::{file_name, write_whole};
use crate::say::{Said, say, say_with};
use vodkadaw_engine::export::{Bits, flac, game, stems, wav};
use vodkadaw_engine::model::{Project, Ticks};
use vodkadaw_engine::{Sound, render};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Wav16,
    Wav24,
    Wav32,
    Flac,
    Stems,
    Game,
}

impl Kind {
    /// The ending of the file, or none for the stems, which go into a folder.
    pub fn ending(self) -> Option<&'static str> {
        match self {
            Kind::Wav16 | Kind::Wav24 | Kind::Wav32 => Some("wav"),
            Kind::Flac => Some("flac"),
            Kind::Game => Some("rtsong"),
            Kind::Stems => None,
        }
    }
}

/// `ExportJob` of bridge.ts.
#[derive(Debug, Clone, Deserialize)]
pub struct Job {
    pub kind: Kind,
    pub path: String,
    #[serde(default)]
    pub range: Option<(f64, f64)>,
}

/// The `export` event.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct News {
    pub share: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub done: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// One export at a time.
#[derive(Default)]
pub struct Exports {
    running: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    /// What the last export wrote, for whoever checks it afterwards.
    pub written: Arc<Mutex<Vec<PathBuf>>>,
}

fn cannot_write(e: impl std::fmt::Display) -> String {
    say_with("No se pudo escribir el archivo.", "The file could not be written.", e)
}

fn write_sound(path: &Path, sound: &Sound, kind: Kind) -> Said<()> {
    let mut bytes = Vec::with_capacity(sound.data.len() * 3 + 128);
    match kind {
        Kind::Wav16 => wav(sound, Bits::I16, &mut bytes),
        Kind::Wav32 => wav(sound, Bits::F32, &mut bytes),
        Kind::Flac => flac(sound, Bits::I24, &mut bytes),
        _ => wav(sound, Bits::I24, &mut bytes),
    }
    .map_err(cannot_write)?;
    if write_whole(path, &bytes) { Ok(()) } else { Err(cannot_write(path.display())) }
}

/// The sentence for what the engine says about a song the games cannot take. Its own words stay at the end.
fn game_sentence(why: &str) -> String {
    if why.contains("playlist is empty") {
        say("La lista de reproducción está vacía: no hay canción que exportar.", "The playlist is empty: there is no song to export.")
    } else if why.contains("no channel is marked") {
        say("Ningún canal está marcado como la línea que toca la persona. Marca uno en su menú.", "No channel is marked as the line the player plays. Mark one in its menu.")
    } else {
        say_with("Esta canción no se puede exportar para los juegos.", "This song cannot be exported for the games.", why)
    }
}

/// The rate of what is written: the one the sound card runs at, which is what was heard, within what files usually have.
fn rate_for(studio: &Studio) -> f32 {
    let rate = studio.rate();
    if (44_100.0..=96_000.0).contains(&rate) { rate } else { 48_000.0 }
}

fn make(studio: &Studio, project: &Project, job: &Job, tell: &mut dyn FnMut(f32) -> bool) -> Said<Vec<PathBuf>> {
    let bank = hold(&studio.store).bank();
    let range = job.range.filter(|(a, b)| a.is_finite() && b.is_finite() && b > a).map(|(a, b)| (a.max(0.0) as Ticks, b.max(0.0) as Ticks));
    let rate = rate_for(studio);
    let stopped = || "stopped".to_string();
    let path = PathBuf::from(&job.path);
    match job.kind {
        Kind::Stems => {
            let mut go_on = true;
            let all = stems(project, &bank, rate, range, &mut |x| {
                go_on = tell(x * 0.95);
                go_on
            });
            if !go_on {
                return Err(stopped());
            }
            if all.is_empty() {
                return Err(say("No hay ningún canal que suene para exportar.", "There is no channel that sounds to export."));
            }
            std::fs::create_dir_all(&path).map_err(cannot_write)?;
            let song = file_name(&project.name, "VodkaDaw");
            let mut written = Vec::new();
            for (i, (_, name, sound)) in all.iter().enumerate() {
                let file = path.join(format!("{song} - {:02} {}.wav", i + 1, file_name(name, "canal")));
                write_sound(&file, sound, Kind::Wav24)?;
                written.push(file);
            }
            Ok(written)
        }
        Kind::Game => {
            let mut go_on = true;
            let song = game(project, &bank, &mut |x| {
                go_on = tell(x * 0.98);
                go_on
            });
            if !go_on {
                return Err(stopped());
            }
            let song = song.map_err(|why| game_sentence(&why))?;
            let file = crate::files::project::with_ending(path, "rtsong");
            if !write_whole(&file, &song.bytes) {
                return Err(cannot_write(file.display()));
            }
            Ok(vec![file])
        }
        kind => {
            if compile_length(project, &bank, rate) == 0 && range.is_none() {
                return Err(say("La lista de reproducción está vacía: no hay canción que exportar.", "The playlist is empty: there is no song to export."));
            }
            let mut go_on = true;
            let sound = render(project, &bank, rate, range, None, &mut |x| {
                go_on = tell(x * 0.9);
                go_on
            });
            if !go_on {
                return Err(stopped());
            }
            let file = crate::files::project::with_ending(path, kind.ending().unwrap_or("wav"));
            write_sound(&file, &sound, kind)?;
            Ok(vec![file])
        }
    }
}

fn compile_length(project: &Project, bank: &vodkadaw_engine::Bank, rate: f32) -> Ticks {
    vodkadaw_engine::compile(project, bank, rate).length
}

impl Exports {
    pub fn running(&self) -> bool {
        self.running.load(Relaxed)
    }

    pub fn stop(&self) {
        self.stop.store(true, Relaxed);
    }

    /// Starts the work and comes back at once. `news` gets the share that is done about ten times a second and,
    /// at the end, either `done` or `error` ("stopped" when the person stopped it).
    pub fn start(&self, studio: Arc<Studio>, project: Project, job: Job, news: impl Fn(News) + Send + 'static) -> Said<()> {
        if self.running.swap(true, Relaxed) {
            return Err(say("Ya hay una exportación en marcha.", "An export is already running."));
        }
        self.stop.store(false, Relaxed);
        let (running, stop, written) = (self.running.clone(), self.stop.clone(), self.written.clone());
        let spawned = std::thread::Builder::new().name("vodkadaw-export".into()).spawn(move || {
            let mut share = 0.0f32;
            let mut told = Instant::now();
            news(News { share: 0.0, done: None, error: None });
            // The engine's renderer is plain arithmetic. Should it ever panic on a project nobody has seen yet,
            // the person gets a sentence and can go on working.
            let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                make(&studio, &project, &job, &mut |x| {
                    share = x.clamp(0.0, 1.0);
                    if told.elapsed() >= Duration::from_millis(90) {
                        told = Instant::now();
                        news(News { share, done: None, error: None });
                    }
                    !stop.load(Relaxed)
                })
            }))
            .unwrap_or_else(|_| Err(say("La exportación falló por un error del programa. Tu proyecto no cambió.", "The export failed because of a fault in the program. Your project is unchanged.")));
            running.store(false, Relaxed);
            match made {
                Ok(files) => {
                    *hold(&written) = files;
                    news(News { share: 1.0, done: Some(true), error: None });
                }
                Err(error) => news(News { share, done: None, error: Some(error) }),
            }
        });
        if spawned.is_err() {
            self.running.store(false, Relaxed);
            return Err(say("No se pudo empezar la exportación.", "The export could not be started."));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::project::tests::small_project;
    use std::sync::mpsc;

    fn wait_end(rx: &mpsc::Receiver<News>) -> (News, usize) {
        let mut count = 0;
        loop {
            let news = rx.recv_timeout(Duration::from_secs(60)).expect("the export ends");
            count += 1;
            if news.done.is_some() || news.error.is_some() {
                return (news, count);
            }
        }
    }

    #[test]
    fn a_song_is_written_as_wave_flac_and_stems_and_can_be_stopped() {
        crate::say::set_language("en");
        let dir = std::env::temp_dir().join(format!("vodkadaw-export-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("folder");
        let studio = Studio::new(48_000);
        let exports = Exports::default();
        let (tx, rx) = mpsc::channel();
        for (kind, name) in [(Kind::Wav16, "a"), (Kind::Wav24, "b.wav"), (Kind::Wav32, "c"), (Kind::Flac, "d")] {
            let tx = tx.clone();
            exports.start(studio.clone(), small_project(), Job { kind, path: dir.join(name).to_string_lossy().into_owned(), range: None }, move |n| drop(tx.send(n))).expect("started");
            let (end, _) = wait_end(&rx);
            assert_eq!(end.done, Some(true), "{kind:?}: {end:?}");
            let file = hold(&exports.written)[0].clone();
            assert_eq!(file.extension().and_then(|e| e.to_str()), kind.ending());
            let back = crate::files::decode::decode_bytes(std::fs::read(&file).expect("file"), kind.ending()).expect("it reads back");
            // One bar at 128 is 1.875 s, and the drum on the first step dies away after it.
            assert!((1.8..3.5).contains(&back.seconds()), "{kind:?}: {} s", back.seconds());
            assert!(back.peak() > 0.05, "{kind:?}: silent");
        }
        let tx2 = tx.clone();
        exports.start(studio.clone(), small_project(), Job { kind: Kind::Stems, path: dir.join("stems").to_string_lossy().into_owned(), range: Some((0.0, 1920.0)) }, move |n| drop(tx2.send(n))).expect("started");
        assert_eq!(wait_end(&rx).0.done, Some(true));
        let names: Vec<String> = hold(&exports.written).iter().map(|p| p.file_name().expect("name").to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["Prueba ñ - 01 Bombo.wav"]);

        // The games need a line for the player; this project has none.
        let tx3 = tx.clone();
        exports.start(studio.clone(), small_project(), Job { kind: Kind::Game, path: dir.join("g").to_string_lossy().into_owned(), range: None }, move |n| drop(tx3.send(n))).expect("started");
        let error = wait_end(&rx).0.error.expect("a sentence");
        // The language is one switch for the whole program, and the test of `say` turns it while this one runs.
        assert!(error.starts_with("No channel is marked") || error.starts_with("Ningún canal está marcado"), "{error}");

        // A long song, stopped at once.
        let mut long = small_project();
        long.playlist.clips[0].len = 3840 * 400;
        exports.start(studio.clone(), long, Job { kind: Kind::Wav16, path: dir.join("long").to_string_lossy().into_owned(), range: None }, move |n| drop(tx.send(n))).expect("started");
        assert!(exports.start(studio.clone(), small_project(), Job { kind: Kind::Wav16, path: String::new(), range: None }, |_| {}).is_err(), "one at a time");
        exports.stop();
        assert_eq!(wait_end(&rx).0.error.as_deref(), Some("stopped"));
        assert!(!dir.join("long.wav").exists() && !exports.running());
        studio.quit();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
