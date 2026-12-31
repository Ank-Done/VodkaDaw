//! The program without its window, doing what a person does, and writing down the numbers: open a project, play,
//! change notes while it plays, record from keys, load each kind of sound file, export every form, die and come
//! back with the recovery copy. Always silent: the sound card runs and gets zeros.
//!
//! cargo run -p vodkadaw-desk --example desk -- <folder> [all|crash|after] [--seconds 60] [--sounds <folder of mp3/ogg/m4a>]
use vodkadaw_desk::ask::{Cmd, Hear, Which};
use vodkadaw_desk::desk::hold;
use vodkadaw_desk::export::{Job, Kind};
use vodkadaw_desk::home::Home;
use vodkadaw_desk::midi::Key;
use vodkadaw_desk::sound::{Wish, rank};
use vodkadaw_desk::{Session, Start, big};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Events = Arc<Mutex<Vec<(String, Value)>>>;

fn round(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

fn wait(most: Duration, mut done: impl FnMut() -> bool) -> bool {
    let until = Instant::now() + most;
    while Instant::now() < until && !done() {
        std::thread::sleep(Duration::from_millis(10));
    }
    done()
}

/// Plays for `time` and says what the sound card and the engine did meanwhile.
fn listen(s: &Session, time: Duration) -> Value {
    let meter = &s.sound.meter;
    let (drops, calls, events) = (meter.dropouts.load(Relaxed), meter.callbacks.load(Relaxed), s.events.load(Relaxed));
    let from = s.studio.desk().seen.at;
    meter.worst_gap_us.store(0, Relaxed);
    let (mut loads, mut voices, started) = (Vec::new(), 0u32, Instant::now());
    while started.elapsed() < time {
        std::thread::sleep(Duration::from_millis(25));
        let seen = s.studio.desk().seen.clone();
        loads.push(seen.load);
        voices = voices.max(seen.voices);
    }
    let seconds = started.elapsed().as_secs_f64();
    loads.sort_by(f32::total_cmp);
    let at = |share: f64| f64::from(loads.get(((loads.len() as f64 - 1.0) * share) as usize).copied().unwrap_or(0.0));
    json!({
        "seconds": round(seconds), "ticks": (s.studio.desk().seen.at - from).round(),
        "dropouts": meter.dropouts.load(Relaxed) - drops, "callbacks": meter.callbacks.load(Relaxed) - calls,
        "worstGapMs": f64::from(meter.worst_gap_us.load(Relaxed)) / 1000.0,
        "loadMean": round(loads.iter().map(|l| f64::from(*l)).sum::<f64>() / loads.len().max(1) as f64), "loadMedian": round(at(0.5)), "load99": round(at(0.99)), "loadMax": round(at(1.0)),
        "voicesMax": voices, "eventsASecond": ((s.events.load(Relaxed) - events) as f64 / seconds).round(),
    })
}

fn export(s: &Session, events: &Events, project: &Value, kind: Kind, path: &Path) -> (bool, Value) {
    s.chosen_to_save(kind == Kind::Stems, path);
    hold(events).clear();
    let started = Instant::now();
    if let Err(why) = s.export(project.clone(), Job { kind, path: path.to_string_lossy().into_owned(), range: None }) {
        return (false, json!(why));
    }
    let ended = wait(Duration::from_secs(600), || hold(events).iter().any(|(e, w)| e == "export" && (w["done"] == true || w["error"].is_string())));
    let steps = hold(events).iter().filter(|(e, _)| e == "export").count();
    let last = hold(events).iter().rev().find(|(e, _)| e == "export").map(|(_, w)| w.clone()).unwrap_or_default();
    let written = hold(&s.exports.written).clone();
    let files: Vec<Value> = written.iter().take(3).map(|f| json!({ "name": f.file_name().map(|n| n.to_string_lossy().into_owned()), "bytes": std::fs::metadata(f).map(|m| m.len()).unwrap_or(0) })).collect();
    // What was written is read back with our own reader: a file nobody can open is no export.
    let heard = written.first().filter(|_| kind != Kind::Game).and_then(|f| vodkadaw_desk::files::decode::read_file(f).ok()).map(|(_, sound)| json!({ "seconds": round(sound.seconds()), "peak": sound.peak(), "rate": sound.rate }));
    (ended && last["done"] == true, json!({ "seconds": round(started.elapsed().as_secs_f64()), "progressEvents": steps, "error": last["error"], "files": written.len(), "first": files, "heard": heard }))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(folder) = args.first().map(PathBuf::from) else { return eprintln!("usage: desk <folder> [all|crash|after] [--seconds N] [--sounds <folder>]") };
    let script = args.get(1).filter(|a| !a.starts_with("--")).cloned().unwrap_or_else(|| "all".into());
    let after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    let seconds: u64 = after("--seconds").and_then(|v| v.parse().ok()).unwrap_or(60);
    let folder = std::path::absolute(&folder).unwrap_or(folder);
    let (music, documents) = (folder.join("music"), folder.join("documents"));
    for f in [&music, &documents] {
        std::fs::create_dir_all(f).expect("the folder of the try can be made");
    }
    let home = Home { data: folder.join("data"), music: Some(music.clone()), documents: Some(documents.clone()), demos: None, games: Vec::new(), contained: true };
    let events: Events = Default::default();
    let seen = events.clone();
    let tell = move |event: &str, what: Value| {
        if event != "engine" {
            hold(&seen).push((event.to_string(), what));
        }
    };
    let s = Session::open(Start { home, silent: true, copy_every: Duration::from_millis(1500), started_with: None }, Arc::new(tell)).expect("the sitting opens");
    let started = s.start("en");
    let mut report = serde_json::Map::new();
    let mut failed = Vec::new();
    let mut step = |name: &str, ok: bool, what: Value| {
        eprintln!("{} {name} {what}", if ok { "ok  " } else { "FAIL" });
        if !ok {
            failed.push(name.to_string());
        }
        report.insert(name.to_string(), json!({ "ok": ok, "what": what }));
    };

    if script == "after" {
        let offered = started["recovered"]["project"]["name"].as_str().map(str::to_string);
        let sound_back = started["recovered"]["project"]["samples"][0]["id"].as_u64().is_some_and(|id| hold(&s.studio.store).get(id as u32).is_some());
        step("the work of the crashed sitting is offered, with its sound", offered.as_deref() == Some("Trabajo sin guardar") && sound_back, json!({ "offered": offered, "soundCameBack": sound_back, "at": started["recovered"]["at"] }));
        s.close();
        let again = Session::open(Start { home: Home { data: folder.join("data"), music: None, documents: None, demos: None, games: Vec::new(), contained: true }, silent: true, copy_every: Duration::from_secs(60), started_with: None }, Arc::new(|_: &str, _: Value| {})).expect("opens");
        step("after an orderly end nothing is offered", again.start("en").get("recovered").is_none(), json!(null));
        again.close();
        std::fs::write(folder.join("report-after.json"), serde_json::to_vec_pretty(&report).unwrap_or_default()).expect("report");
        std::process::exit(i32::from(!failed.is_empty()));
    }

    // The sound card.
    let open = wait(Duration::from_secs(8), || !s.sound.now().device.is_empty() && s.sound.meter.callbacks.load(Relaxed) > 20);
    step("the sound card runs, silent", open, json!({ "now": s.sound.now(), "threadPriority": rank::sound_thread_priority(), "engineRate": s.studio.rate(), "midiInputs": s.midi_inputs().len() }));

    // Each kind of sound file.
    let tone: Vec<f32> = (0..48_000).flat_map(|i| [(i as f32 * 0.03).sin() * (1.0 - i as f32 / 48_000.0) * 0.7; 2]).collect();
    let tone = vodkadaw_engine::Sound::new(48_000, 2, tone);
    let (mut wav16, mut wav24, mut flac) = (Vec::new(), Vec::new(), Vec::new());
    let _ = vodkadaw_engine::export::wav(&tone, vodkadaw_engine::export::Bits::I16, &mut wav16);
    let _ = vodkadaw_engine::export::wav(&tone, vodkadaw_engine::export::Bits::I24, &mut wav24);
    let _ = vodkadaw_engine::export::flac(&tone, vodkadaw_engine::export::Bits::I24, &mut flac);
    for (name, bytes) in [("golpe 16.wav", wav16), ("golpe 24.wav", wav24), ("golpe.flac", flac)] {
        std::fs::write(music.join(name), bytes).expect("a sound file");
    }
    if let Some(from) = after("--sounds").map(PathBuf::from) {
        for entry in std::fs::read_dir(from).into_iter().flatten().flatten() {
            let _ = std::fs::copy(entry.path(), music.join(entry.file_name()));
        }
    }
    let listed = s.browse(&music.to_string_lossy()).unwrap_or_default();
    let mut kinds = serde_json::Map::new();
    let mut first = None;
    for entry in listed.iter().filter(|e| !e.dir) {
        let began = Instant::now();
        let got = s.add_sample(&entry.path);
        let ending = Path::new(&entry.name).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        kinds.insert(entry.name.clone(), match &got {
            Ok(v) => json!({ "ms": began.elapsed().as_millis() as u64, "keptAs": v["sample"]["file"], "rate": v["sample"]["rate"], "frames": v["sample"]["frames"], "peaksChars": v["peaks"].as_str().map(str::len) }),
            Err(why) => json!({ "error": why }),
        });
        if ending == "wav" && first.is_none() {
            first = got.ok().map(|v| v["sample"].clone());
        }
    }
    let endings: std::collections::BTreeSet<String> = kinds.iter().filter(|(_, v)| v.get("error").is_none()).filter_map(|(n, _)| Some(Path::new(n).extension()?.to_str()?.to_lowercase())).collect();
    let refused = s.add_sample(&folder.join("data").join("settings.json").to_string_lossy()).is_err() && s.browse(&folder.to_string_lossy()).is_err();
    step("each kind of sound file loads, and only from opened folders", kinds.values().all(|v| v.get("error").is_none()) && endings.contains("wav") && endings.contains("flac") && refused, json!({ "kinds": endings, "files": kinds, "otherFoldersRefused": refused }));
    let heard_file = s.audition(Some(Hear::Path { path: music.join("golpe.flac").to_string_lossy().into_owned() })).is_ok() && s.audition(None).is_ok();

    // The big project.
    let project = big::project(first.as_ref());
    let began = Instant::now();
    let set = s.set_project(project.clone(), 1);
    let compile_ms = began.elapsed().as_secs_f64() * 1000.0;
    step("the big project plays", set.as_ref().is_ok_and(|a| a["notes"].as_array().is_some_and(Vec::is_empty)), json!({ "answer": set, "compileAndHandOverMs": round(compile_ms), "channels": big::CHANNELS, "strips": big::STRIPS, "effects": 20, "bytesOfJson": project.to_string().len() }));

    // Save and open again.
    let file = documents.join("Ensayo grande.vodka");
    s.chosen_to_save(false, &file);
    let began = Instant::now();
    let saved = s.save_project(project.clone(), &file.to_string_lossy());
    let save_ms = began.elapsed().as_secs_f64() * 1000.0;
    let began = Instant::now();
    let opened = s.open_project(&file.to_string_lossy());
    let open_ms = began.elapsed().as_secs_f64() * 1000.0;
    let same = opened.as_ref().is_ok_and(|o| vodkadaw_desk::project_of(o["project"].clone()).ok() == vodkadaw_desk::project_of(project.clone()).ok() && o["missing"].as_array().is_some_and(Vec::is_empty));
    let sound_back = first.as_ref().and_then(|v| v["id"].as_u64()).is_none_or(|id| hold(&s.studio.store).get(id as u32).is_some());
    step("save and open again", saved.is_ok() && same && sound_back && s.recent().first().map(|e| e.name.as_str()) == Some("Ensayo grande"), json!({ "saveMs": round(save_ms), "openMs": round(open_ms), "bytes": std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0), "sameProject": same, "soundCameBack": sound_back }));
    let _ = s.set_project(project.clone(), 2);

    // Play, at the buffer the device gives by itself.
    s.transport(Cmd::Mode(Which::Song));
    s.transport(Cmd::Loop(Some((0.0, 3840.0 * 8.0))));
    s.transport(Cmd::Seek(0.0));
    s.transport(Cmd::Play);
    std::thread::sleep(Duration::from_millis(400));
    let heard = listen(&s, Duration::from_secs(8));
    step("it plays without a dropout, under a third of a core", heard["dropouts"] == 0 && heard["loadMean"].as_f64().unwrap_or(1.0) < 1.0 / 3.0 && heard["eventsASecond"].as_f64().unwrap_or(0.0) > 45.0, json!({ "now": s.sound.now(), "heard": heard }));

    // Notes change while it plays: how long from the changed note to the plan that plays it.
    let mut changed = project.clone();
    let mut times = Vec::new();
    let drops = s.sound.meter.dropouts.load(Relaxed);
    for i in 0..40u64 {
        changed["patterns"][0]["parts"]["1"][(i % 8) as usize]["n"] = json!(40 + i % 24);
        let began = Instant::now();
        let _ = s.set_project(changed.clone(), 10 + i);
        times.push(began.elapsed().as_secs_f64() * 1000.0);
        std::thread::sleep(Duration::from_millis(60));
    }
    times.sort_by(f64::total_cmp);
    let now = s.sound.now();
    let buffer_ms = f64::from(now.buffer) * 1000.0 / f64::from(now.rate.max(1));
    step("notes change while it plays", s.sound.meter.dropouts.load(Relaxed) == drops, json!({ "changes": times.len(), "toPlanMsMedian": round(times[times.len() / 2]), "toPlanMsWorst": round(times[times.len() - 1]), "toSoundMsMedian": round(times[times.len() / 2] + f64::from(now.latency_ms)), "ofWhichBufferMs": round(buffer_ms), "dropouts": s.sound.meter.dropouts.load(Relaxed) - drops }));

    // Recording from keys: each key is pressed at a known moment, and its event must name that place.
    hold(&events).clear();
    s.midi_target(2);
    let mut expected = Vec::new();
    for i in 0..24u8 {
        std::thread::sleep(Duration::from_millis(137));
        let before = s.studio.desk().place_now();
        s.key(Key { note: 48 + i, velocity: 0.8 });
        expected.push((before, s.studio.desk().place_now()));
        std::thread::sleep(Duration::from_millis(40));
        s.key(Key { note: 48 + i, velocity: 0.0 });
    }
    let downs: Vec<Value> = hold(&events).iter().filter(|(e, w)| e == "midi" && w["velocity"].as_f64().unwrap_or(0.0) > 0.0).map(|(_, w)| w.clone()).collect();
    let ticks_a_ms = 128.0 / 60.0 * 960.0 / 1000.0;
    // Around the end of the loop the place jumps back; those keys are not compared.
    let errors: Vec<f64> = downs.iter().zip(&expected).filter(|(_, (a, b))| b >= a).map(|(w, (a, b))| (w["at"].as_f64().unwrap_or(-1.0) - (a + b) / 2.0).abs() / ticks_a_ms).collect();
    let worst = errors.iter().copied().fold(0.0, f64::max);
    step("keys are recorded at the right time", downs.len() == 24 && downs.iter().all(|w| w["channel"] == 2) && errors.len() >= 20 && worst < 20.0, json!({ "keys": downs.len(), "compared": errors.len(), "worstErrorMs": round(worst), "meanErrorMs": round(errors.iter().sum::<f64>() / errors.len().max(1) as f64), "clockStepMs": 16.7 }));
    let heard_preset = vodkadaw_engine::catalog().presets.first().map(|p| {
        let began = Instant::now();
        let first = s.audition(Some(Hear::Preset { preset: p.id.clone(), note: None })).is_ok();
        let cold = began.elapsed().as_secs_f64() * 1000.0;
        let began = Instant::now();
        let second = s.audition(Some(Hear::Preset { preset: p.id.clone(), note: None })).is_ok();
        json!({ "preset": p.id, "ok": first && second, "firstMs": round(cold), "secondMs": round(began.elapsed().as_secs_f64() * 1000.0) })
    });
    step("a file and a preset can be heard once", heard_file && heard_preset.as_ref().is_none_or(|h| h["ok"] == true), json!({ "file": heard_file, "preset": heard_preset }));

    // The long run.
    let _ = s.set_project(project.clone(), 100);
    let long = listen(&s, Duration::from_secs(seconds));
    step("the long run", long["dropouts"] == 0 && long["loadMean"].as_f64().unwrap_or(1.0) < 1.0 / 3.0, long);

    // Smaller buffers, ten seconds each.
    let mut buffers = Vec::new();
    for wish in [512u32, 256, 128, 64] {
        let got = s.sound.set(Wish { device: None, buffer: Some(wish) });
        std::thread::sleep(Duration::from_millis(500));
        let heard = listen(&s, Duration::from_secs(10));
        buffers.push(json!({ "asked": wish, "got": got, "dropouts": heard["dropouts"], "worstGapMs": heard["worstGapMs"], "loadMean": heard["loadMean"], "loadMax": heard["loadMax"] }));
    }
    step("smaller buffers", true, json!({ "tried": buffers, "backTo": s.sound.set(Wish::default()) }));

    // Stop: one last state, then nothing.
    s.transport(Cmd::Stop);
    std::thread::sleep(Duration::from_millis(3000));
    let quiet = s.events.load(Relaxed);
    std::thread::sleep(Duration::from_millis(1500));
    step("silence sends nothing", s.events.load(Relaxed) - quiet <= 2, json!({ "eventsIn1500Ms": s.events.load(Relaxed) - quiet }));

    if script == "crash" {
        let mut unsaved = project.clone();
        unsaved["name"] = json!("Trabajo sin guardar");
        // Copies of the work before are there already: the one that counts is the next one, of this change.
        let before = hold(&s.recovery).count();
        let _ = s.set_project(unsaved, 200);
        let copied = wait(Duration::from_secs(10), || hold(&s.recovery).count() > before);
        if !copied {
            // Ten copies are kept and no more: the count stands still then, and two turns of the keeper are enough.
            std::thread::sleep(Duration::from_secs(4));
        }
        let copied = copied || before >= 10;
        step("a copy exists before the crash", copied, json!({ "copies": hold(&s.recovery).count() }));
        std::fs::write(folder.join("report-crash.json"), serde_json::to_vec_pretty(&report).unwrap_or_default()).expect("report");
        // As in a power cut: nothing is closed, nothing is cleaned up.
        std::process::exit(86);
    }

    // Export, every form.
    for (kind, name) in [(Kind::Wav16, "ensayo-16"), (Kind::Wav24, "ensayo-24"), (Kind::Wav32, "ensayo-32"), (Kind::Flac, "ensayo"), (Kind::Stems, "ensayo pistas"), (Kind::Game, "ensayo")] {
        let (ok, what) = export(&s, &events, &project, kind, &music.join(name));
        step(&format!("export {kind:?}"), ok, what);
    }
    let not_chosen = s.export(project.clone(), Job { kind: Kind::Wav16, path: folder.join("elsewhere.wav").to_string_lossy().into_owned(), range: None }).is_err();
    step("no export to a place nobody chose", not_chosen, json!(null));

    // Unsaved work is copied, ten at most, and an orderly end removes the copies.
    for i in 0..3u64 {
        let mut unsaved = project.clone();
        unsaved["bpm"] = json!(129.0 + i as f64);
        let _ = s.set_project(unsaved, 300 + i);
        std::thread::sleep(Duration::from_millis(2200));
    }
    let copies = hold(&s.recovery).count();
    s.close();
    step("unsaved work is copied, and an orderly end takes the copies away", (2..=10).contains(&copies) && !folder.join("data").join("recovery").exists(), json!({ "copies": copies }));
    report.insert("failed".into(), json!(failed));
    std::fs::write(folder.join("report-all.json"), serde_json::to_vec_pretty(&report).unwrap_or_default()).expect("report");
    eprintln!("done, {} failed", failed.len());
    std::process::exit(i32::from(!failed.is_empty()));
}
