//! VodkaDaw, the window program: one window with the screens of `app/ui` (compiled in). Everything that needs no
//! window (sound card, files, export, MIDI) is the crate `vodkadaw-desk`; this program hands the commands of the
//! screens to it and its events to the screens. What the screens may ask is the list of commands below and
//! nothing else: no shell, no free access to files, no page from the network.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod link;
mod patience;
mod program;
#[cfg(feature = "rehearse")]
mod rehearse;
mod window;

use program::Program;
use vodkadaw_desk::home::Home;
use vodkadaw_desk::{Session, Start};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, RunEvent};

/// The identifiers of the games whose songs are made here. A game keeps the player's songs in `<its data>/songs`.
const GAMES: [&str; 2] = ["app.rhythmtrainers.spikebeats", "app.rhythmtrainers.arcanatempo"];

/// A run in a folder of its own, for a rehearsal: settings, copies, the browser's own data and "Music" all lie
/// in it, and nothing of the person's is read or written. A release cannot be sent there.
fn contained_home() -> Option<PathBuf> {
    if cfg!(feature = "rehearse") { std::env::var_os("VODKADAW_HOME").map(PathBuf::from) } else { None }
}

/// The sound card runs and gets zeros: for a rehearsal on a computer where somebody works or sleeps. A rehearsal
/// build is silent unless it is told otherwise; a release always sounds.
fn silent() -> bool {
    cfg!(feature = "rehearse") && std::env::var("VODKADAW_SILENT").map_or(true, |v| v != "0")
}

/// The folder as it is called today. What the program kept under its old name is brought along first, once.
fn today(folder: PathBuf) -> PathBuf {
    if let Some(parent) = folder.parent() {
        vodkadaw_desk::home::take_over(&folder, &parent.join(vodkadaw_desk::home::OLD_ID));
    }
    folder
}

fn demos_folder(app: &AppHandle) -> Option<PathBuf> {
    let packed = app.path().resource_dir().ok().map(|folder| folder.join("demos")).filter(|p| p.is_dir());
    #[cfg(debug_assertions)]
    let packed = packed.or_else(|| Some(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../demos"))).filter(|p| p.is_dir()));
    packed
}

fn set_up(app: &AppHandle, started_with: Option<String>) -> Result<(), Box<dyn std::error::Error>> {
    let contained = contained_home();
    let paths = app.path();
    let home = match &contained {
        Some(folder) => {
            let (music, documents) = (folder.join("music"), folder.join("documents"));
            std::fs::create_dir_all(&music)?;
            std::fs::create_dir_all(&documents)?;
            Home { data: folder.join("data"), music: Some(music), documents: Some(documents), demos: demos_folder(app), games: Vec::new(), contained: true }
        }
        None => Home {
            data: today(paths.app_data_dir()?),
            music: paths.audio_dir().ok().filter(|p| p.is_dir()),
            documents: paths.document_dir().ok().filter(|p| p.is_dir()),
            demos: demos_folder(app),
            games: paths.data_dir().map(|data| GAMES.iter().map(|id| data.join(id)).collect()).unwrap_or_default(),
            contained: false,
        },
    };
    if contained.is_none() {
        // The browser part's own data (what the screens remember) lies in another folder; it comes along too.
        let _ = paths.app_local_data_dir().map(today);
    }
    let to_page = app.clone();
    let tell = move |event: &str, what: serde_json::Value| {
        let _ = to_page.emit(event, what);
    };
    let session = Session::open(Start { home, silent: silent(), copy_every: Duration::from_secs(60), started_with }, Arc::new(tell))?;
    let page = Arc::new(link::Page::new(app.clone()));
    // Without the link the program is whole; only Claude cannot reach the open song.
    let door = vodkadaw_desk::link::Link::open(&session.home.data, page.clone()).inspect_err(|why| eprintln!("no link for Claude: {why}")).ok();
    app.manage(Program { session, close_by_page: Default::default(), leaving: Default::default(), page_starts: Default::default(), page_projects: Default::default(), link: door, page });
    // The browser part refuses now and then for a moment, for example right after the program was closed.
    let opened = patience::patiently(patience::FIRST_WINDOW, patience::PAUSE, || window::open(app, contained.is_some(), contained.as_ref().map(|folder| folder.join("webview"))));
    if let Err(why) = opened {
        give_up(app, &patience::no_window(window::NAME, &why.to_string()), contained.is_some());
    }
    #[cfg(feature = "rehearse")]
    rehearse::run(app);
    Ok(())
}

/// No window came: the person is told, and the program ends in order. A box would stop a rehearsal for ever, so there
/// the words go to its log only.
fn give_up(app: &AppHandle, text: &str, contained: bool) -> ! {
    eprintln!("{text}");
    if !contained {
        rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title(window::NAME).set_description(text).show();
    }
    app.state::<Program>().session.close();
    std::process::exit(1)
}

fn main() {
    // `VodkaDaw.exe --mcp`: no window, no sound card. The program is Claude's tool server on its standard input
    // and output, on a project file or on the VodkaDaw that is open (docs/claude.md).
    if std::env::args().nth(1).as_deref() == Some("--mcp") {
        std::process::exit(vodkadaw_mcp::run());
    }
    let started_with = window::project_in(&std::env::args().collect::<Vec<_>>());
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _folder| window::second_start(app, &args)))
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::start,
            commands::sound_settings,
            commands::set_project,
            commands::set_param,
            commands::hold_param,
            commands::transport,
            commands::note,
            commands::audition,
            commands::midi_inputs,
            commands::midi_open,
            commands::midi_target,
            commands::add_sample,
            commands::add_sample_bytes,
            commands::peaks,
            commands::open_project,
            commands::open_project_bytes,
            commands::save_project,
            commands::ask_open,
            commands::ask_save,
            commands::recent,
            commands::demos,
            commands::browse,
            commands::forget_folder,
            commands::export,
            commands::stop_export,
            commands::close_by_page,
            commands::quit,
            commands::link_answer,
            commands::link_switch,
            commands::voice_inputs,
            commands::voice_open,
            commands::voice_close,
            commands::voice_beat,
            commands::voice_hear,
            commands::voice_record,
            commands::voice_stop,
            commands::voice_left,
            commands::voice_take_back,
            commands::voice_drop,
            commands::voice_notes,
            commands::singer_status,
            commands::singer_choose,
            commands::sing,
            commands::sing_stop,
            commands::singer_fetch,
            commands::singer_fetch_stop,
        ])
        .setup(move |app| set_up(app.handle(), started_with.clone()))
        .build(tauri::generate_context!())
        .expect("the window program starts");
    app.run(|app, event| {
        if let RunEvent::Exit = event {
            // In order: the sound card closes, and the recovery copies go, because a sitting that ends here has
            // nothing to offer the next one.
            let program = app.state::<Program>();
            program.leaving.store(true, Relaxed);
            if let Some(link) = &program.link {
                link.close();
            }
            program.session.close();
        }
    });
}
