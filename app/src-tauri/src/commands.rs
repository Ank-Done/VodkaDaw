//! What the screens may ask of the program: the commands of docs/plan.md, with the argument names of
//! `app/ui/src/bridge.ts`. Each is one call into the sitting (`vodkadaw_desk::Session`), which checks what it is
//! given; only the questions of the system for a place on the disk are made here, because they need the window.
use crate::program::Program;
use vodkadaw_desk::ask::{Cmd, Hear};
use vodkadaw_desk::export::{Job, Kind};
use vodkadaw_desk::files::{browse, recent::Entry};
use vodkadaw_desk::home::{OLD_PROJECT_ENDING, PROJECT_ENDING, file_name};
use vodkadaw_desk::say::{Said, say};
use vodkadaw_desk::sound::Now;
use vodkadaw_engine::model::Target;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::atomic::Ordering::Relaxed;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder};

type P<'a> = State<'a, Program>;

/// The page's answer to a request of Claude's link (`link.rs`): what it gives back, or the sentence why not.
#[tauri::command]
pub fn link_answer(p: P<'_>, id: u64, ok: Option<Value>, error: Option<String>) {
    p.page.answered(id, match error {
        Some(why) => Err(why),
        None => Ok(ok.unwrap_or(Value::Null)),
    });
}

/// The switch in the window. True when there is a link to switch.
#[tauri::command]
pub fn link_switch(p: P<'_>, on: bool) -> bool {
    if let Some(link) = &p.link {
        link.switch(on);
    }
    p.link.is_some()
}

/// Work that takes long goes off the threads that answer the window.
async fn aside<T: Send + 'static>(work: impl FnOnce() -> Said<T> + Send + 'static) -> Said<T> {
    tauri::async_runtime::spawn_blocking(work).await.unwrap_or_else(|_| Err(say("El programa tuvo un error en esta acción. Tu proyecto no cambió.", "The program hit a fault in this action. Your project is unchanged.")))
}

#[tauri::command(async)]
pub fn start(p: P<'_>, language: String) -> Value {
    p.page_starts.fetch_add(1, Relaxed);
    p.session.start(&language)
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct SoundWish {
    device: Option<String>,
    buffer: Option<u32>,
}

#[tauri::command(async)]
pub fn sound_settings(p: P<'_>, settings: SoundWish) -> Now {
    p.session.sound_settings(settings.device, settings.buffer)
}

#[tauri::command(async)]
pub fn set_project(p: P<'_>, project: Value, rev: u64) -> Said<Value> {
    p.page_projects.fetch_add(1, Relaxed);
    p.session.set_project(project, rev)
}

#[tauri::command]
pub fn set_param(p: P<'_>, target: Target, value: f32) {
    p.session.set_param(&target, value);
}

#[tauri::command]
pub fn hold_param(p: P<'_>, target: Target, on: bool) {
    p.session.hold_param(&target, on);
}

#[tauri::command]
pub fn transport(p: P<'_>, cmd: Cmd) {
    p.session.transport(cmd);
}

#[tauri::command]
pub fn note(p: P<'_>, channel: u32, note: u8, velocity: f32) {
    p.session.note(channel, note, velocity);
}

#[tauri::command]
pub async fn audition(app: AppHandle, turn: u64, what: Option<Hear>) -> Said<()> {
    aside(move || app.state::<Program>().session.audition_turn(turn, what)).await
}

#[tauri::command(async)]
pub fn midi_inputs(p: P<'_>) -> Vec<String> {
    p.session.midi_inputs()
}

#[tauri::command(async)]
pub fn midi_open(p: P<'_>, name: Option<String>) -> Said<Option<String>> {
    p.session.midi_open(name)
}

#[tauri::command]
pub fn midi_target(p: P<'_>, channel: u32) {
    p.session.midi_target(channel);
}

// ---- the voice: microphone, takes, the notes of a recording ----

#[tauri::command(async)]
pub fn voice_inputs(p: P<'_>) -> Vec<String> {
    p.session.voice_inputs()
}

/// Turns the microphone on. The page calls this only when the person pressed the button that says so.
#[tauri::command]
pub async fn voice_open(app: AppHandle, device: Option<String>) -> Said<vodkadaw_desk::mic::Opened> {
    aside(move || app.state::<Program>().session.voice_open(device)).await
}

#[tauri::command(async)]
pub fn voice_close(p: P<'_>) {
    p.session.voice_close();
}

/// The page is there. While the microphone is open it says so every second.
#[tauri::command]
pub fn voice_beat(p: P<'_>) {
    p.session.voice_beat();
}

#[tauri::command]
pub fn voice_hear(p: P<'_>, on: bool) {
    p.session.voice_hear(on);
}

#[tauri::command(async)]
pub fn voice_record(p: P<'_>, correction_ms: f64) -> Said<()> {
    p.session.voice_record(correction_ms)
}

#[tauri::command]
pub async fn voice_stop(app: AppHandle) -> Said<Value> {
    aside(move || app.state::<Program>().session.voice_stop()).await
}

#[tauri::command(async)]
pub fn voice_left(p: P<'_>) -> Vec<vodkadaw_desk::mic::Left> {
    p.session.voice_left()
}

#[tauri::command]
pub async fn voice_take_back(app: AppHandle, name: String) -> Said<Value> {
    aside(move || app.state::<Program>().session.voice_take_back(&name)).await
}

#[tauri::command(async)]
pub fn voice_drop(p: P<'_>, name: String) {
    p.session.voice_drop(&name);
}

#[tauri::command]
pub async fn voice_notes(app: AppHandle, sample: u32) -> Said<Value> {
    aside(move || app.state::<Program>().session.voice_notes(sample)).await
}

#[tauri::command]
pub async fn add_sample(app: AppHandle, path: String) -> Said<Value> {
    aside(move || app.state::<Program>().session.add_sample(&path)).await
}

/// What a request carries when the page sends a file itself and not a path: the bytes as the body, and the
/// file's name in a header (see `text_from_hex`).
fn sent_file(request: &tauri::ipc::Request<'_>) -> Said<(String, Vec<u8>)> {
    let wrong = || say("El programa no recibió el archivo completo.", "The program did not receive the whole file.");
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else { return Err(wrong()) };
    let name = request.headers().get("x-name").and_then(|v| v.to_str().ok()).and_then(vodkadaw_desk::ask::text_from_hex).ok_or_else(wrong)?;
    Ok((name, bytes.clone()))
}

/// A sound dropped on the window.
#[tauri::command(async)]
pub fn add_sample_bytes(p: P<'_>, request: tauri::ipc::Request<'_>) -> Said<Value> {
    let (name, bytes) = sent_file(&request)?;
    p.session.add_sample_bytes(&name, bytes)
}

/// A project dropped on the window.
#[tauri::command(async)]
pub fn open_project_bytes(p: P<'_>, request: tauri::ipc::Request<'_>) -> Said<Value> {
    let (_, bytes) = sent_file(&request)?;
    p.session.open_project_bytes(bytes)
}

#[tauri::command(async)]
pub fn peaks(p: P<'_>, sample: u32, buckets: usize) -> Said<String> {
    p.session.peaks(sample, buckets)
}

#[tauri::command]
pub async fn open_project(app: AppHandle, path: String) -> Said<Value> {
    aside(move || app.state::<Program>().session.open_project(&path)).await
}

#[tauri::command]
pub async fn save_project(app: AppHandle, project: Value, path: String) -> Said<String> {
    aside(move || app.state::<Program>().session.save_project(project, &path)).await
}

#[tauri::command(async)]
pub fn recent(p: P<'_>) -> Vec<Entry> {
    p.session.recent()
}

#[tauri::command(async)]
pub fn demos(p: P<'_>) -> Vec<Entry> {
    p.session.demos()
}

#[tauri::command(async)]
pub fn browse(p: P<'_>, folder: String) -> Said<Vec<browse::Entry>> {
    p.session.browse(&folder)
}

#[tauri::command(async)]
pub fn forget_folder(p: P<'_>, folder: String) {
    p.session.forget_folder(&folder);
}

#[tauri::command(async)]
pub fn export(p: P<'_>, project: Value, job: Job) -> Said<()> {
    p.session.export(project, job)
}

#[tauri::command]
pub fn stop_export(p: P<'_>) {
    p.session.stop_export();
}

/// The page asks about unsaved work itself from now on: when the window is to close it gets the event `close`
/// and answers with `quit`.
#[tauri::command]
pub fn close_by_page(p: P<'_>) {
    p.close_by_page.store(true, Relaxed);
}

/// Closes the window without another question. The page calls this after its own.
#[tauri::command]
pub fn quit(app: AppHandle, p: P<'_>) {
    p.leaving.store(true, Relaxed);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.close();
    }
}

/// The answer to the next question of the system in a rehearsal: the first line of `answer.txt` in the rehearsal's
/// folder, taken once. It must name a place inside that folder, so a rehearsal still touches nothing of the person's.
/// Without the file the question is closed without an answer, as when a person presses Cancel.
fn rehearsal_answer(home: &vodkadaw_desk::home::Home) -> Option<std::path::PathBuf> {
    answer_in(home.data.parent()?)
}

fn answer_in(folder: &std::path::Path) -> Option<std::path::PathBuf> {
    let file = folder.join("answer.txt");
    let text = std::fs::read_to_string(&file).ok()?;
    let _ = std::fs::remove_file(&file);
    let path = std::path::PathBuf::from(text.lines().next()?.trim().trim_start_matches('\u{feff}'));
    let inside = vodkadaw_desk::home::key(&path).starts_with(&format!("{}\\", vodkadaw_desk::home::key(folder)));
    (path.is_absolute() && inside).then_some(path)
}

fn question(app: &AppHandle) -> FileDialogBuilder<tauri::Wry> {
    let dialog = app.dialog().file();
    match app.get_webview_window("main") {
        Some(window) => dialog.set_parent(&window),
        None => dialog,
    }
}

/// Asks the person for a file or a folder to open. `kind`: "project", "sound" or "folder". Null when they close the question.
#[tauri::command]
pub async fn ask_open(app: AppHandle, kind: String) -> Said<Option<String>> {
    aside(move || {
        let session = app.state::<Program>().session.clone();
        // A rehearsal never opens a question of the system: nobody is there to answer it. Whoever rehearses
        // may have left the answer in a file beforehand.
        if session.home.contained {
            let Some(path) = rehearsal_answer(&session.home) else { return Ok(None) };
            session.chosen_to_open(&kind, &path);
            return Ok(Some(path.to_string_lossy().into_owned()));
        }
        let music = session.home.music.clone().unwrap_or_default();
        let chosen = match kind.as_str() {
            "project" => question(&app).set_title(say("Abrir proyecto", "Open project")).add_filter(say("Proyecto de VodkaDaw", "VodkaDaw project"), &[PROJECT_ENDING, OLD_PROJECT_ENDING]).set_directory(session.project_folder().unwrap_or_default()).blocking_pick_file(),
            "sound" => question(&app).set_title(say("Añadir sonido", "Add sound")).add_filter(say("Sonido", "Sound"), &vodkadaw_desk::files::decode::KINDS).set_directory(music).blocking_pick_file(),
            "folder" => question(&app).set_title(say("Abrir carpeta de sonidos", "Open a folder of sounds")).set_directory(music).blocking_pick_folder(),
            _ => return Err(say("El programa no conoce esta pregunta.", "The program does not know this question.")),
        };
        let Some(path) = chosen.and_then(|c| c.into_path().ok()) else { return Ok(None) };
        session.chosen_to_open(&kind, &path);
        Ok(Some(path.to_string_lossy().into_owned()))
    })
    .await
}

/// Asks the person where to write. `kind`: "project" or a kind of export. Null when they close the question.
#[tauri::command]
pub async fn ask_save(app: AppHandle, kind: String, name: Option<String>) -> Said<Option<String>> {
    aside(move || {
        let session = app.state::<Program>().session.clone();
        if session.home.contained {
            let Some(path) = rehearsal_answer(&session.home) else { return Ok(None) };
            let ending = if kind == "project" { Some(PROJECT_ENDING) } else { serde_json::from_value::<Kind>(json!(kind)).ok().and_then(|kind| kind.ending()) };
            let path = match ending {
                Some(ending) => vodkadaw_desk::files::project::with_ending(path, ending),
                None => path,
            };
            session.chosen_to_save(ending.is_none(), &path);
            return Ok(Some(path.to_string_lossy().into_owned()));
        }
        let name = file_name(name.as_deref().unwrap_or_default(), &say("Sin título", "Untitled"));
        let music = session.home.music.clone().unwrap_or_default();
        let (title, what, ending, folder) = if kind == "project" {
            (say("Guardar proyecto", "Save project"), say("Proyecto de VodkaDaw", "VodkaDaw project"), PROJECT_ENDING, session.project_folder().unwrap_or_default())
        } else {
            let kind: Kind = serde_json::from_value(json!(kind)).map_err(|_| say("El programa no conoce este tipo de archivo.", "The program does not know this kind of file."))?;
            match kind.ending() {
                // Stems are many files: the person chooses the folder they go into.
                None => {
                    let chosen = question(&app).set_title(say("Carpeta para las pistas", "Folder for the stems")).set_directory(music).blocking_pick_folder();
                    let Some(path) = chosen.and_then(|c| c.into_path().ok()) else { return Ok(None) };
                    session.chosen_to_save(true, &path);
                    return Ok(Some(path.to_string_lossy().into_owned()));
                }
                Some(ending) if kind == Kind::Game => (say("Exportar para los juegos", "Export for the games"), say("Canción de los juegos", "Song for the games"), ending, session.games_folder().unwrap_or(music)),
                Some(ending) => (say("Exportar sonido", "Export sound"), say("Sonido", "Sound"), ending, music),
            }
        };
        let chosen = question(&app).set_title(title).add_filter(what, &[ending]).set_directory(folder).set_file_name(format!("{name}.{ending}")).blocking_save_file();
        let Some(path) = chosen.and_then(|c| c.into_path().ok()) else { return Ok(None) };
        // The ending is ours whatever was typed.
        let path = vodkadaw_desk::files::project::with_ending(path, ending);
        session.chosen_to_save(false, &path);
        Ok(Some(path.to_string_lossy().into_owned()))
    })
    .await
}

// ---- the singing voice (vodkadaw_desk::sing) ----

#[tauri::command(async)]
pub fn singer_status(p: P<'_>) -> Value {
    p.session.singer_status()
}

/// Asks the person for the folder of the singing program. Null when they close the question; a sentence when
/// the program is not in the folder they chose.
#[tauri::command]
pub async fn singer_choose(app: AppHandle) -> Said<Option<Value>> {
    aside(move || {
        let session = app.state::<Program>().session.clone();
        let chosen = if session.home.contained {
            rehearsal_answer(&session.home)
        } else {
            question(&app).set_title(say("Carpeta del programa de canto", "Folder of the singing program")).blocking_pick_folder().and_then(|c| c.into_path().ok())
        };
        let Some(path) = chosen else { return Ok(None) };
        session.singer_chosen(&path).map(Some)
    })
    .await
}

/// Sings a line. It answers when the sound is in the project; how far it is comes as `singer` events.
#[tauri::command]
pub async fn sing(app: AppHandle, job: vodkadaw_desk::sing::score::Job) -> Said<Value> {
    aside(move || app.state::<Program>().session.sing(job)).await
}

#[tauri::command]
pub fn sing_stop(p: P<'_>) {
    p.session.sing_stop();
}

/// Starts the download of the singing program. The page calls this only from the button that names its size,
/// its source and the terms of the voice.
#[tauri::command(async)]
pub fn singer_fetch(p: P<'_>) -> Said<()> {
    p.session.singer_fetch()
}

#[tauri::command]
pub fn singer_fetch_stop(p: P<'_>) {
    p.session.singer_fetch_stop();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rehearsal_answers_a_question_once_and_only_inside_its_folder() {
        let folder = std::env::temp_dir().join(format!("vodkadaw-answer-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("folder");
        assert_eq!(answer_in(&folder), None, "no file: the question is closed without an answer");

        let inside = folder.join("music").join("Canción ñ.vodka");
        std::fs::write(folder.join("answer.txt"), format!("\u{feff}{}\nsecond line\n", inside.display())).expect("answer");
        assert_eq!(answer_in(&folder), Some(inside));
        assert_eq!(answer_in(&folder), None, "an answer is taken once");

        // Nothing of the person's is touched: a place outside the folder is no answer, nor is one that only begins like it.
        let outside = folder.with_file_name("elsewhere.vodka");
        let beside = std::path::PathBuf::from(format!("{}-other\\x.vodka", folder.display()));
        for path in [outside.display().to_string(), beside.display().to_string(), "music/relative.vodka".to_string(), String::new()] {
            std::fs::write(folder.join("answer.txt"), &path).expect("answer");
            assert_eq!(answer_in(&folder), None, "{path}");
            assert!(!folder.join("answer.txt").exists(), "a refused answer is gone too");
        }
        let _ = std::fs::remove_dir_all(&folder);
    }
}
