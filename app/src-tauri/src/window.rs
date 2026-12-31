//! The one window. It is made hidden, in the colour of the page, and shown when the page is drawn: dark from the
//! first frame, no white flash. It opens where it was closed and asks before it closes with unsaved work.
use crate::program::Program;
use vodkadaw_desk::desk::hold;
use vodkadaw_desk::say::say;
use serde::{Deserialize, Serialize};
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;
use tauri::webview::PageLoadEvent;
use tauri::window::Color;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

pub const NAME: &str = env!("VODKADAW_NAME");
/// The ground of the screens (`bg0` in app/ui/src/look/tokens.ts), so the first frame already has it.
const GROUND: Color = Color(0x0e, 0x10, 0x13, 255);

/// Where the window was when it was closed.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}

impl Place {
    fn read(file: &std::path::Path) -> Option<Place> {
        serde_json::from_slice(&std::fs::read(file).ok()?).ok()
    }
    /// True when a good part of the window would be on one of the screens (x, y, width, height each).
    /// A place on a monitor that is gone would open the window where nobody can reach it.
    pub fn visible_on(&self, screens: &[(i32, i32, u32, u32)]) -> bool {
        screens.iter().any(|&(x, y, w, h)| {
            let (left, top) = (self.x.max(x), self.y.max(y));
            let (right, bottom) = ((self.x + self.width as i32).min(x + w as i32), (self.y + self.height as i32).min(y + h as i32));
            right - left >= 200 && bottom - top >= 120
        })
    }
}

/// Only our own pages. A link to anywhere else does nothing: this window never shows a remote page.
fn inside(url: &tauri::Url) -> bool {
    matches!(url.scheme(), "tauri" | "about") || url.host_str() == Some("tauri.localhost")
}

pub fn raise(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// A rehearsal of Claude's link runs for minutes while somebody works or plays at this computer: its window lies
/// far outside every screen and has no button in the task bar. It is drawn all the same, so a picture of it can
/// be taken. A place outside every screen cannot be asked for when a window is made (the system then picks a place
/// on the screen), so the window is made unseen, moved, and shown only once it is known to be far away.
/// Where a window nobody may see lies, and whether one is there: left of and above every screen.
#[cfg(feature = "rehearse")]
const FAR: i32 = -30_000;
#[cfg(feature = "rehearse")]
pub fn far_away(window: &WebviewWindow) -> bool {
    window.outer_position().is_ok_and(|at| at.x < FAR / 2 && at.y < FAR / 2)
}

fn out_of_sight(stay_back: bool) -> bool {
    stay_back && cfg!(feature = "rehearse") && std::env::var("VODKADAW_REHEARSE").is_ok_and(|v| v == "link")
}

/// `stay_back`: a rehearsal on a computer somebody is working at. The window comes up without taking the keyboard.
pub fn open(app: &AppHandle, stay_back: bool, web_data: Option<std::path::PathBuf>) -> tauri::Result<WebviewWindow> {
    let mut builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title(NAME)
        .inner_size(1360.0, 820.0)
        .min_inner_size(960.0, 600.0)
        .visible(stay_back && !out_of_sight(stay_back))
        .focused(!stay_back)
        .background_color(GROUND)
        // Without this Tauri takes every drag for itself on Windows, and no sound could be dragged from the browser
        // onto the rows. A file dropped from outside would then be opened as a page: `inside` does not let it.
        .disable_drag_drop_handler()
        .on_navigation(inside)
        .on_document_title_changed(|window, title| {
            // The page names the project in its title and marks unsaved work with a dot.
            let program = window.state::<Program>();
            hold(&program.session.work).page_says_unsaved = Some(title.contains('\u{2022}'));
            let _ = window.set_title(&title);
        })
        .on_page_load(move |window, payload| {
            if payload.event() == PageLoadEvent::Finished && !stay_back {
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(120)); // one moment for the first drawing
                    let _ = window.show();
                    let _ = window.set_focus();
                });
            }
        });
    if let Some(folder) = web_data {
        builder = builder.data_directory(folder);
    }
    let hidden = out_of_sight(stay_back);
    if hidden {
        builder = builder.skip_taskbar(true);
    }
    let window = builder.build()?;
    #[cfg(feature = "rehearse")]
    if hidden {
        let _ = window.set_position(PhysicalPosition::new(FAR, FAR));
        if far_away(&window) && let Ok(hwnd) = window.hwnd() {
            crate::rehearse::show_behind(hwnd.0 as isize);
        }
    }

    let memory = app.state::<Program>().session.home.file("window.json");
    let screens: Vec<(i32, i32, u32, u32)> = app.available_monitors().unwrap_or_default().iter().map(|m| (m.position().x, m.position().y, m.size().width, m.size().height)).collect();
    match Place::read(&memory).filter(|place| place.visible_on(&screens) && !hidden) {
        Some(_) if hidden => {}
        Some(place) => {
            let _ = window.set_position(PhysicalPosition::new(place.x, place.y));
            let _ = window.set_size(PhysicalSize::new(place.width, place.height));
            if place.maximized && !stay_back {
                let _ = window.maximize();
            }
        }
        None if hidden => {}
        None => {
            let _ = window.center();
        }
    }
    // A page that never finishes loading must not leave the person without a window.
    let late = window.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(5));
        if !hidden && !late.is_visible().unwrap_or(true) {
            let _ = late.show();
        }
    });

    let watched = window.clone();
    window.on_window_event(move |event| {
        let WindowEvent::CloseRequested { api, .. } = event else { return };
        let app = watched.app_handle();
        let program = app.state::<Program>();
        remember(&watched, &memory);
        // A take that is being recorded comes into its song before anything else: after that the song has
        // unsaved work in it whatever the page has said so far, and the question below is asked about it.
        let took = !program.leaving.load(Relaxed) && program.session.take_before_leaving();
        if program.leaving.load(Relaxed) || (!took && !program.session.unsaved()) {
            return;
        }
        api.prevent_close();
        if program.close_by_page.load(Relaxed) {
            // The page asks in its own words and can save first. It answers with the command `quit`.
            let _ = app.emit("close", serde_json::json!({}));
            return;
        }
        if program.session.home.contained {
            return;
        }
        let leave = watched.clone();
        app.dialog()
            .message(say("Hay cambios que todavía no se guardan. Si sales ahora, se pierden.", "There are changes that are not saved yet. If you leave now, they are lost."))
            .title(say("¿Salir sin guardar?", "Leave without saving?"))
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::OkCancelCustom(say("Salir sin guardar", "Leave without saving"), say("Seguir aquí", "Stay")))
            .parent(&watched)
            .show(move |yes| {
                if yes {
                    leave.app_handle().state::<Program>().leaving.store(true, Relaxed);
                    let _ = leave.close();
                }
            });
    });
    Ok(window)
}

fn remember(window: &WebviewWindow, memory: &std::path::Path) {
    let maximized = window.is_maximized().unwrap_or(false);
    let before = Place::read(memory);
    let now = match (window.outer_position(), window.inner_size()) {
        // Maximised: keep the place it had before, so "restore" still has somewhere to go.
        _ if maximized && before.is_some() => before.map(|p| Place { maximized: true, ..p }),
        (Ok(at), Ok(size)) if size.width > 0 => Some(Place { x: at.x, y: at.y, width: size.width, height: size.height, maximized }),
        _ => None,
    };
    if let Some(place) = now {
        vodkadaw_desk::home::write_whole(memory, &serde_json::to_vec(&place).unwrap_or_default());
    }
}

/// The path of a project among the words the program was started with (a file that was double-clicked).
pub fn project_in(args: &[String]) -> Option<String> {
    args.iter().skip(1).find(|a| !a.starts_with('-') && vodkadaw_desk::home::is_project(std::path::Path::new(a))).cloned()
}

/// The program was started while it runs: no second copy. The running one comes to the front and, when a
/// project was double-clicked, is told to open it.
pub fn second_start(app: &AppHandle, args: &[String]) {
    raise(app);
    if let Some(path) = project_in(args) {
        // One that is gone is passed on all the same, to be read only: the screens then say that it is gone.
        let (grants, file) = (&app.state::<Program>().session.grants, std::path::Path::new(&path));
        if file.is_file() { grants.write(file) } else { grants.read(file) }
        let _ = app.emit("open", serde_json::json!({ "path": path }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_does_not_open_on_a_monitor_that_is_gone() {
        let place = Place { x: 2200, y: 100, width: 1180, height: 740, maximized: false };
        let two = [(0, 0, 1920, 1080), (1920, 0, 1920, 1080)];
        assert!(place.visible_on(&two));
        assert!(!place.visible_on(&two[..1]), "the second monitor was unplugged");
        assert!(!Place { x: 1800, y: 1000, ..place }.visible_on(&two[..1]), "a sliver in the corner cannot be grabbed");
    }

    /// Whether a drag arrives in the page can only be seen with a real mouse on a real window. What can be held
    /// here is that nobody takes the line out of the builder again without meeting this test.
    #[test]
    fn the_window_leaves_drags_to_the_page() {
        let source = include_str!("window.rs");
        let builder = source.split("#[cfg(test)]").next().unwrap_or_default();
        assert!(builder.contains(concat!(".disable_drag", "_drop_handler()")), "the page's own drag and drop needs it on Windows");
    }

    #[test]
    fn a_double_clicked_project_is_found_among_the_words() {
        let words = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(project_in(&words(&["VodkaDaw.exe", "C:\\Música\\Mi canción.VODKA"])).as_deref(), Some("C:\\Música\\Mi canción.VODKA"));
        assert_eq!(project_in(&words(&["VodkaDaw.exe", "old.redoble"])).as_deref(), Some("old.redoble"), "projects of the old name still open");
        assert_eq!(project_in(&words(&["VodkaDaw.exe", "--flag", "song.wav"])), None);
        assert_eq!(project_in(&words(&["song.vodka"])), None, "the first word is the program itself");
        // Only our own pages are ever shown.
        assert!(inside(&"tauri://localhost/index.html".parse().expect("url")));
        assert!(inside(&"http://tauri.localhost/index.html".parse().expect("url")));
        assert!(!inside(&"https://example.com/".parse().expect("url")));
        assert!(!inside(&"file:///C:/Windows/win.ini".parse().expect("url")));
    }
}
