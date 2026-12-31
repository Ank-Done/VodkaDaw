# VodkaDaw

A music studio (DAW) for Windows with an engine written in Rust: step sequencer, piano roll, playlist, mixer, its
own synthesisers, drum machines and effects. And it comes with hands for Claude: a tool server (MCP) and a Claude
Code plugin, so you can say "make a dark 140 garage beat" and watch the song appear in the window.

VodkaDaw is only a name. It was first called Redoble; projects saved as `.redoble` still open.

## What is in it

- **Instruments**: a drum synthesiser with 47 models, a two-oscillator synth, a four-operator FM synth, plucked
  strings and mallets, an organ, a choir, a sampler. 409 sounds on shelves (kicks, snares, toms, basses, leads,
  pads...) and 14 drum kits. Rest the mouse on a sound to hear it.
- **Recorded instruments**: 47, from free recordings: violins, cellos, saxophones, flutes, clarinets, brass, guitars
  and basses. They come with the installer, not with this repository; `docs/packs.md` and `docs/licences.md` say more.
- **Effects**: equaliser, filter, compressor, ducker (side chain), reverb, delay, chorus, phaser, drive, gate,
  stereo width, limiter, voice tuner.
- **Lines**: any knob can move by itself while the song plays. Draw its line in the Song view, or record the knob.
- **Microphone**: record your voice over the song, see the note you sing and how far off it is, and move each sung
  note by hand afterwards.
- **Sung voice**: write notes and words, and a voice sings them in Spanish, English or Japanese. The singing program
  is a separate download that one button starts; `docs/singer.md` names it, its voice and their terms.
- **Export**: WAV (16, 24, 32 bit), FLAC, stems, and `.rtsong`, the song format of the rhythm games SpikeBeats
  and Arcana Tempo, where one channel is the line the player plays.
- **Import**: MIDI files; WAV, MP3, FLAC, OGG and M4A as samples.
- **Demos**: 18 finished songs in `demos/` to open, change and learn from.
- Screens in English and Spanish.

## Install

Run `VodkaDaw-Setup.exe` from the [releases page](https://github.com/Ank-Done/VodkaDaw/releases). It installs for the current user and needs no administrator.
Windows 10 or 11, 64 bit.

## Let Claude play it

VodkaDaw carries a server for the Model Context Protocol. It works in two ways with the same tools:

- **Live**: on the song that is open in the program. You see every change the moment it is made, each order of
  Claude's is one step of undo (Ctrl+Z), and you hear it when *you* press play. A switch at the bottom of the
  window ("Claude: on") turns the link off; it shows "Claude is working" while Claude changes the song.
- **On a file**: without a window, on a `.vodka` project that you open later.

With Claude Code, install the plugin from this repository:

```
/plugin marketplace add Ank-Done/VodkaDaw
/plugin install vodkadaw@vodkadaw
```

Built VodkaDaw from source instead of installing it? Set the environment variable `VODKADAW_PROGRAM` to the full
path of your `VodkaDaw.exe` (for example `app/src-tauri/target/release/VodkaDaw.exe`), and the plugin starts that one.

Then:

```
/vodka make a dark 140 garage beat, 90 seconds, with a break in the middle
/vodka-mix the kick has no punch
```

With any other MCP client, the server is the program itself: `VodkaDaw.exe --mcp` (standard input and output).

The tools: `vodka_session` (open, new, save, undo), `vodka_look`, `vodka_song` (tempo, key, swing),
`vodka_instrument`, `vodka_write` (drum steps and notes as short text), `vodka_theory`, `vodka_arrange`,
`vodka_mix`, `vodka_automate`, `vodka_render`, and `vodka_listen`, which measures the song for a model that
cannot hear: loudness (LUFS), peaks and clipping, the balance of the frequency bands, kick against bass, hits
against the grid, and a picture of the spectrum. `docs/claude.md` has the details and what the link may and may
not do.

## Build from source

You need Rust (stable), Node 22 and, for the window program, the WebView2 runtime that Windows 11 has.

```
cargo test -p vodkadaw-engine -p vodkadaw-desk -p vodkadaw-mcp
cd app/ui && npm ci && npm test && npm run build
cd ../src-tauri && cargo build --release
```

`node tools/installer.mjs me` builds the installer from the last commit.

- `engine/` everything that makes sound: a library without a window
- `app/desk/` the program without its window: sound card, files, export, MIDI
- `app/mcp/` Claude's tools
- `app/ui/` the screens (React, TypeScript)
- `app/src-tauri/` the window program (Tauri 2)
- `claude-plugin/` the plugin for Claude Code: server launcher, skill, commands
- `demos/` the demo projects, `presets/` the sounds, `docs/` how it is made and why

## Licence

MIT, see `LICENSE`. The libraries it is built with and their licences: `docs/licences.md`.

---

## En español

VodkaDaw es un estudio de música para Windows: pasos, piano roll, lista de reproducción, mezclador, sintetizadores
y efectos propios, con el motor escrito en Rust. Exporta WAV, FLAC, pistas separadas y `.rtsong`, el formato de
los juegos SpikeBeats y Arcana Tempo. La pantalla está en español y en inglés.

Trae herramientas para Claude: con el plugin de Claude Code puedes escribir `/vodka haz un beat oscuro de garage a
140` y ver cómo aparece la canción en la ventana. Cada orden de Claude es un paso de deshacer (Ctrl+Z), nada suena
hasta que tú pulsas reproducir, y el botón "Claude" abajo en la ventana apaga el enlace cuando quieras.

Instalación: ejecuta `VodkaDaw-Setup.exe` de la [página de versiones](https://github.com/Ank-Done/VodkaDaw/releases). Plugin: `/plugin marketplace add Ank-Done/VodkaDaw` y luego `/plugin install vodkadaw@vodkadaw`. Los proyectos antiguos `.redoble` se siguen abriendo.
