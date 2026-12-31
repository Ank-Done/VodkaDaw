//! The window shows itself without anybody at the computer and writes down what happened: for proving on a
//! computer somebody is working at that the screens come up in the real window and reach the program. Only in a
//! build with the feature `rehearse`, only in a folder of its own (`VODKADAW_HOME`), silent, and with a window
//! that takes no focus. Everything without a window is tried by `cargo run -p vodkadaw-desk --example desk`.
//!
//! `VODKADAW_REHEARSE=window`: waits for the page, plays the big project for some seconds, takes two pictures of
//! the window, writes `report-window.json` into the folder and closes the window in order.
//!
//! `VODKADAW_REHEARSE=link`: for trying Claude's link against the real window. The window lies outside every
//! screen. When the page is up, the file `link-ready` appears in the folder; from then on a file `shot.txt` with a
//! name in it makes a picture of the window under that name; the file `link-done` closes the window in order.
mod picture;

use crate::program::Program;
use vodkadaw_desk::ask::Cmd;
use vodkadaw_desk::big;
use vodkadaw_desk::desk::hold;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

fn wait(most: Duration, mut done: impl FnMut() -> bool) -> bool {
    let until = Instant::now() + most;
    while Instant::now() < until && !done() {
        std::thread::sleep(Duration::from_millis(20));
    }
    done()
}

fn shot(app: &AppHandle, file: &Path) -> Value {
    let Some(window) = app.get_webview_window("main") else { return json!("no window") };
    match window.hwnd().map_err(|e| e.to_string()).and_then(|hwnd| picture::take(hwnd.0 as isize, file)) {
        Ok((w, h)) => json!({ "file": file.to_string_lossy(), "width": w, "height": h }),
        Err(why) => json!(why),
    }
}

/// Shows a window without giving it the keyboard: somebody may be typing or playing at this computer.
pub fn show_behind(hwnd: isize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SW_SHOWNOACTIVATE, ShowWindow};
    // SAFETY: one call on a window of this process.
    unsafe {
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
}

/// Keeps the window up for a helper that works through Claude's link, takes the pictures it asks for, and ends
/// when it says so or after twenty minutes.
fn link(app: &AppHandle) {
    let program = app.state::<Program>();
    let session = &program.session;
    let folder = session.home.data.parent().map(Path::to_path_buf).unwrap_or_default();
    let page = wait(Duration::from_secs(60), || program.page_starts.load(Relaxed) > 0 && program.page_projects.load(Relaxed) > 0);
    std::thread::sleep(Duration::from_millis(800));
    let mut pictures = Vec::new();
    let _ = std::fs::write(folder.join("link-ready"), if page { "page" } else { "no page" });
    let until = Instant::now() + Duration::from_secs(20 * 60);
    while Instant::now() < until && !folder.join("link-done").exists() {
        if let Ok(name) = std::fs::read_to_string(folder.join("shot.txt")) {
            let name: String = name.trim().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(40).collect();
            pictures.push(shot(app, &folder.join(format!("{name}.bmp"))));
            let _ = std::fs::remove_file(folder.join("shot.txt"));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let window = app.get_webview_window("main");
    let on_a_screen = window.as_ref().is_some_and(|w| w.is_visible().unwrap_or(true) && !crate::window::far_away(w));
    let report = json!({ "page": page, "linkOpen": program.link.is_some(), "windowOnAScreen": on_a_screen, "windowShown": window.as_ref().is_some_and(|w| w.is_visible().unwrap_or(false)), "silent": crate::silent(), "pageSentProjects": program.page_projects.load(Relaxed), "pictures": pictures });
    let _ = std::fs::write(folder.join("report-link.json"), serde_json::to_vec_pretty(&report).unwrap_or_default());
    program.leaving.store(true, Relaxed);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.close();
    }
}

pub fn run(app: &AppHandle) {
    let program = app.state::<Program>();
    if std::env::var_os("VODKADAW_REHEARSE").is_none() || !program.session.home.contained {
        return;
    }
    let app = app.clone();
    if std::env::var("VODKADAW_REHEARSE").is_ok_and(|v| v == "link") {
        let _ = std::thread::Builder::new().name("vodkadaw-rehearsal".into()).spawn(move || link(&app));
        return;
    }
    let _ = std::thread::Builder::new().name("vodkadaw-rehearsal".into()).spawn(move || {
        let program = app.state::<Program>();
        let session = &program.session;
        let folder = session.home.data.parent().map(Path::to_path_buf).unwrap_or_default();
        let started = Instant::now();
        let mut steps = Vec::new();
        let mut step = |name: &str, ok: bool, what: Value| {
            eprintln!("rehearsal: {} {name} {what}", if ok { "ok  " } else { "FAIL" });
            steps.push(json!({ "step": name, "ok": ok, "atMs": started.elapsed().as_millis() as u64, "what": what }));
        };

        // The page ran, called `start`, sent its first project and named the window.
        let page = wait(Duration::from_secs(40), || program.page_starts.load(Relaxed) > 0 && program.page_projects.load(Relaxed) > 0 && hold(&session.work).page_says_unsaved.is_some());
        std::thread::sleep(Duration::from_millis(800));
        let window = app.get_webview_window("main");
        let title = window.as_ref().and_then(|w| w.title().ok()).unwrap_or_default();
        let focused = window.as_ref().and_then(|w| w.is_focused().ok());
        step("the window shows the screens", page && title.contains(crate::window::NAME) && focused == Some(false), json!({ "pageCalledStart": program.page_starts.load(Relaxed), "pageSentProjects": program.page_projects.load(Relaxed), "title": title, "tookFocus": focused, "pageSaysUnsaved": hold(&session.work).page_says_unsaved, "picture": shot(&app, &folder.join("window-start.bmp")) }));

        let open = wait(Duration::from_secs(8), || !session.sound.now().device.is_empty() && session.sound.meter.callbacks.load(Relaxed) > 20);
        step("the sound card runs, silent", open && crate::silent(), json!({ "now": session.sound.now(), "silent": crate::silent() }));

        // The big project plays; the page gets its states (the picture shows the meters and the place moving).
        let set = session.set_project(big::project(None), 1_000_000);
        session.transport(Cmd::Seek(0.0));
        session.transport(Cmd::Play);
        let (events, drops) = (session.events.load(Relaxed), session.sound.meter.dropouts.load(Relaxed));
        std::thread::sleep(Duration::from_secs(6));
        let seen = session.studio.desk().seen.clone();
        step("it plays in the window", set.is_ok() && seen.playing && session.sound.meter.dropouts.load(Relaxed) == drops, json!({ "statesASecond": (session.events.load(Relaxed) - events) / 6, "load": seen.load, "voices": seen.voices, "dropouts": session.sound.meter.dropouts.load(Relaxed) - drops, "picture": shot(&app, &folder.join("window-playing.bmp")) }));
        session.transport(Cmd::Stop);

        let failed = steps.iter().filter(|s| s["ok"] == false).count();
        let _ = std::fs::write(folder.join("report-window.json"), serde_json::to_vec_pretty(&json!({ "failed": failed, "steps": steps })).unwrap_or_default());
        eprintln!("rehearsal: done, {failed} failed");
        program.leaving.store(true, Relaxed);
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.close();
        }
    });
}
