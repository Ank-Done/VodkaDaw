# Making the installer

VodkaDaw for Windows is one installer, `VodkaDaw_<version>_x64-setup.exe`, made with NSIS by Tauri's bundler.
It installs for the current user only (no administrator question), in Spanish or English.

## The installer is not signed

Nobody has bought a code-signing certificate for VodkaDaw yet. So:

- Windows SmartScreen shows "Windows protected your PC" the first time. "More info", then "Run anyway" goes on.
- A browser may warn that the file is rarely downloaded.
- Nothing in the program is different because of it. To sign it later: put `certificateThumbprint`,
  `digestAlgorithm` and `timestampUrl` under `bundle.windows` in `app/src-tauri/tauri.conf.json`; the bundler then
  signs the program, the uninstaller and the installer in one go. No key and no password belongs in this folder.

## What you need

- Rust (stable, 1.85 or newer) with the target `x86_64-pc-windows-msvc`, and the Visual Studio C++ build tools.
- Node 20 or newer.
- Tauri's command line tool, version 2.13 or newer. It is a tool, not a library of the program, so it is not in
  `package.json`; `npx` fetches it on first use. It downloads NSIS itself (to `%LOCALAPPDATA%\tauri`).
- About 5 GB of free memory for the optimised build.

## Steps

From the project folder:

```
cd app/ui
npm ci
npm run build                       # the screens, into app/ui/dist
cd ../..
node app/src-tauri/icons/draw.mjs   # only when the icon changed: draws the PNGs and the .ico
node tools/cargo.mjs "release" --in app/src-tauri build --release
cd app/src-tauri
npx --yes @tauri-apps/cli@2 bundle --bundles nsis
```

The installer is then in `app/src-tauri/target/release/bundle/nsis/`.

The bundler calls `cargo` itself. When it says that it cannot find it, put its folder in front of the path first:
`PATH="$HOME/.cargo/bin:$PATH"` in Git Bash, `$env:PATH = "$HOME\.cargo\bin;$env:PATH"` in PowerShell.
Everything that lies in `demos/` goes into the installer, so only finished projects belong there.

- `cargo build --release` without `--features rehearse`: the rehearsal (below) is never in a release.
- The screens are compiled into the program (`custom-protocol`), so `app/ui/dist` must be built first.
- Name and identifier of the program stand in `app/brand.json` and reach every place from there
  (`app/src-tauri/build.rs`). After changing the name, also pass it to the bundler:
  `npx @tauri-apps/cli@2 bundle --bundles nsis --config "{\"productName\":\"New name\",\"identifier\":\"app.newname.studio\"}"`.
- `node tools/version.mjs 0.2.0` sets the version in all its places. A newer installer goes over an older program by itself;
  the person's songs and settings are never touched by it.
- `node tools/installer.mjs "<who>"` does all of the above from the last commit, in a clean copy of the project
  (`out/installer-tree`, a git worktree with a junction to `app/ui/node_modules`; remove the junction with
  `cmd /c rmdir` before you delete that folder). The installer `VodkaDaw-Setup.exe` and the program `VodkaDaw.exe`, which runs
  without installing, are then at the top of the project.
- The program was called Redoble up to 0.1.6, with another identifier. An installed Redoble is a program of its own
  to Windows: this installer does not replace it, and the person removes it in Windows' list of apps. Its songs and
  settings are taken over at the first start of VodkaDaw (`app/desk/src/home.rs`, `take_over`).

## What the installer does

- Copies `VodkaDaw.exe` and the demo projects (`demos/`) to `%LOCALAPPDATA%\VodkaDaw`, makes a Start menu entry.
- Installs Microsoft's WebView2 runtime if the computer does not have it (Windows 11 always has it).
- Makes `.vodka` files open with VodkaDaw (for this user: `HKCU\Software\Classes`), with the program's icon.
  A double click on a project starts the program with it, or hands it to the copy that already runs.
- Nothing starts with Windows, no service, no update check: the program never goes to the network.

## What the uninstaller does

- Removes the program, the Start menu entry and the `.vodka` file type.
- Asks, with a box that is not ticked: "Delete the application data". Ticked, it also removes
  `%APPDATA%\app.vodkadaw.studio` (settings, the list of recent files, the place of the window, recovery copies of
  unsaved work) and `%LOCALAPPDATA%\app.vodkadaw.studio` (the store of the browser part). Not ticked, they stay
  and a later install finds them.
- Never touches a project, an export or a sound: those lie where the person saved them, and the uninstaller does
  not know those places. The program keeps nothing of the person's work in its own folders except the recovery
  copies, which exist only between a crash and the next orderly end.

## Trying it without installing

A developer's build is the same program with a console:

```
node tools/cargo.mjs "me" --in app/src-tauri build
app/src-tauri/target/debug/VodkaDaw.exe
```

## Trying everything without a window

Everything that needs no window is the crate `app/desk`. Its example does what a person does and writes down the
numbers (load of the sound thread, dropouts, latency, time of saving and of every export). It is always silent:
the sound card runs and gets zeros.

```
node tools/cargo.mjs "me" build --release -p vodkadaw-desk --example desk
target/release/examples/desk.exe out/desk-try all --seconds 600 --sounds <a folder with mp3, ogg, m4a files>
target/release/examples/desk.exe out/desk-crash crash --seconds 5     # dies with unsaved work, exit code 86
target/release/examples/desk.exe out/desk-crash after                 # the next start offers it back
```

The reports are `report-all.json`, `report-crash.json` and `report-after.json` in the folder given first.

## A sound card faster than 48 kHz

The engine works at the rate of the sound card when that is 44.1 or 48 kHz. A card set to 88.2, 96, 176.4 or
192 kHz gets the engine at 44.1 or 48 kHz and a filter in front of it (`app/desk/src/sound/upsample.rs`, 32 frames
for each step): flat within 0.1 dB up to 18 kHz (16 at 44.1), the mirror images more than 80 dB down, a third of a
millisecond late, which is counted in the lateness the screens get. Without this, a card at 192 kHz costs four
times the work for sound nobody hears, and the big project does not play without dropouts. Exports never pass
through this filter.

The latency shown in the settings is an estimate and a low one: our buffer and what the sound library reckons
for the frames that wait in it. What the system's mixer and the card add after us cannot be measured from here.

## The rehearsal of the window

A build of the window program with the feature `rehearse` shows its window without anybody at the computer: the
window takes no focus, the program is silent unless `VODKADAW_SILENT=0`, it never opens a question of the system,
and it keeps everything in the folder named by `VODKADAW_HOME`. A release never has the feature.
Where a person would get a question of the system (open, save as, export, a folder of sounds), a rehearsal takes the
answer from the first line of `answer.txt` in that folder, once, and only a place inside that folder; without the
file the question counts as cancelled.

```
node tools/cargo.mjs "me" --in app/src-tauri build --features rehearse
VODKADAW_HOME=out/rehearsal VODKADAW_REHEARSE=window app/src-tauri/target/debug/VodkaDaw.exe
```

It waits until the page has called the program, plays a big project for six seconds, takes two pictures of its
own window (`window-start.bmp`, `window-playing.bmp`), writes `report-window.json` and closes in order.

`VODKADAW_REHEARSE=link` is the rehearsal of Claude's link (`docs/claude.md`), for a computer somebody is working or
playing at: the window lies far outside every screen and has no button in the task bar, and it stays up until the
file `link-done` appears in the folder (twenty minutes at most). `link-ready` appears when the page is up; a file
`shot.txt` with a name in it makes a picture of the window under that name. At the end it writes
`report-link.json`. `node tools/claude/song.mjs live <folder>` runs it and makes a whole song through the link.
