# Libraries

Few, well known, at least two weeks old when they were taken, with free licences. One line each: what it is for.
The exact versions stand in the lock files (`Cargo.lock`, `app/src-tauri/Cargo.lock`, `app/ui/package-lock.json`).

## The program: its window (`app/src-tauri`) and everything without a window (`app/desk`)

cpal, symphonia, zip, midir and windows-sys belong to `app/desk`; the tauri libraries to `app/src-tauri`.

| Library | Version | Licence | What for |
|---|---|---|---|
| tauri | 2.13.1 | MIT or Apache-2.0 | The window with the system's own browser part (WebView2), the bridge of commands and events to the screens |
| tauri-build | 2.8.1 | MIT or Apache-2.0 | Build step of Tauri: compiles the list of allowed commands and the Windows resources (icon, version) into the program |
| tauri-plugin-single-instance | 2.5.5 | MIT or Apache-2.0 | One copy of the program: a second start, or a double-clicked project, goes to the one that runs |
| tauri-plugin-dialog | 2.9.0 | MIT or Apache-2.0 | The system's own questions for a file or a folder, and the question before closing with unsaved work |
| cpal | 0.18.2 | Apache-2.0 | The sound card: WASAPI on Windows, CoreAudio on a Mac, ALSA on Linux |
| symphonia | 0.6.1 | MPL-2.0 | Reading WAV, MP3, FLAC, OGG Vorbis and M4A (AAC) files, in Rust, without the system's codecs |
| zip | 2.6.1 | MIT | The project file: a zip without compression |
| midir | 0.11.2 | MIT | MIDI keyboards |
| serde, serde_json | 1.0 | MIT or Apache-2.0 | JSON to and from the types of the project (the engine uses them too) |
| windows-sys | 0.52.0 | MIT or Apache-2.0 | Two calls of Windows: the "Pro Audio" priority for the sound's thread, and (rehearsal builds only) a picture of our own window |

Not libraries of the program, only tools to make the installer: Tauri's command line tool (`@tauri-apps/cli` 2.x,
MIT or Apache-2.0) and NSIS 3 (zlib licence), which that tool downloads. See `docs/release.md`.

Base64 for the pictures of sounds, the PNG and ICO writer for the icon, and the BMP writer of the rehearsal are a
few lines of our own instead of a library each.
