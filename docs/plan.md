# VodkaDaw: plan and contracts

A music studio for the computer, for people who know FL Studio or have never opened one. Its first task: the person who owns it makes the music of their own games with it, SpikeBeats and Arcana Tempo. It was first called Redoble (Spanish for a drum roll); files of that time, `.redoble`, still open. The name stands in one place (`app/brand.json`) and can change any day.

It is a project of its own: nothing here needs anything outside this repository to build or to run.

Claude can play it: the program carries a tool server and a link to its open window. `docs/claude.md` says how.

## Finished means

1. Somebody who never saw it makes a loop of drums, bass and chords in ten minutes, without a manual.
2. Somebody who knows FL Studio finds steps, piano roll, playlist and mixer under the keys they know.
3. A song of three minutes with 24 channels, 12 mixer strips and 20 effects plays on an ordinary desktop computer without a dropout and takes less than a third of one core.
4. It never loses work: undo for everything, a copy every minute, and after a crash it offers the last state.
5. The eight songs of the games lie in it as projects and sound like the originals.
6. One button brings a song into the games, with the line that the player's hits fill in.
7. Spanish and English, complete.

Not in this version: plug-ins of other makers (VST), tempo changes, more than one window.

## The shape

```
app (Tauri 2)                     engine (Rust library, no window, no sound card)
  ui/   screens, TypeScript         model    the project, as in the file
        React for panels,           plan     project -> what plays when (worked out off the sound thread)
        canvas for the big views    play     Engine::fill, called by the sound card
  src-tauri/  window, sound card,   units    instruments and effects, and the catalog that describes them
        files, MIDI, commands       export   wav, flac, stems, the games' format
```

**The screens own the project.** They hold it as one plain object, change it, keep the undo history, and send it whole to the engine after every finished change (at most 20 times a second). A knob that is being turned goes the short way, `set_param`, and the project follows when the hand lets go. The engine never changes a project.

**The sound thread never waits.** `Engine::fill` allocates nothing, locks nothing, reads no file, writes no log. New plans arrive through a lock-free slot, old ones go back through another and are freed elsewhere. Live rendering and export run the same code: what you hear is what you get.

## The engine's promise

```rust
pub fn catalog() -> Catalog;                                        // units/catalog.rs
pub fn compile(p: &Project, bank: &Bank, rate: f32) -> Plan;        // plan.rs. Never fails: what cannot be played is left out and listed in Plan.notes
pub fn engine(rate: f32) -> (Engine, Remote);
impl Engine { pub fn fill(&mut self, out: &mut [f32]); }            // stereo, interleaved, any length
impl Remote {
    pub fn plan(&mut self, plan: Arc<Plan>);                        // takes over without a click, also while playing
    pub fn param(&mut self, target: &Target, value: f32);           // the real value, not 0 to 1; glides over 20 ms
    pub fn transport(&mut self, t: Transport);                      // Play, Pause, Stop, Seek(Ticks), Mode(Song | Pattern(id)), Loop(Option<(Ticks, Ticks)>), Metronome(bool)
    pub fn note(&mut self, channel: u32, note: u8, velocity: f32);  // velocity 0 ends it: for the mouse on the keys and a MIDI keyboard
    pub fn audition(&mut self, sound: Option<Arc<Sound>>);          // plays a file once, beside everything
    pub fn state(&mut self) -> State;                               // position in ticks, playing, load, voices, peaks of every strip and channel since the last call
}
pub fn render(p: &Project, bank: &Bank, rate: f32, range: Option<(Ticks, Ticks)>, only: Option<&[u32]>, tell: &mut dyn FnMut(f32) -> bool) -> Sound;
pub mod export { pub fn wav(..); pub fn flac(..); pub fn game(p, bank, tell) -> Result<GameSong, String>; }
```

`Bank` holds the decoded samples by id. Everything is `f32`, 44.1 to 192 kHz, worked in blocks of 64 frames, with events placed on their exact frame. A new project always holds: no NaN, no level above 0 dBFS out of the master with its limiter, silence after Stop within 50 ms.

**The catalog** describes every instrument and effect: `{ kind, name: {es,en}, what: {es,en}, group, params: [{ id, name: {es,en}, group, min, max, default, unit, curve: "lin"|"log", choices? }] }`, then `presets: [{ id, kind, name: {es,en}, tags, params }]`. The screens draw every knob from it and know no parameter by heart. An id never changes its meaning once a version is out.

Instruments: `drum` (one voice with a model: kick, 808, snare, clap, rim, closed hat, open hat, ride, crash, tom, shaker, cowbell, conga, tick, metal, impact, riser), `synth` (two oscillators with up to seven voices each, sub, noise, filter with envelope, two LFOs, glide, mono or poly), `fm` (four operators), `pluck` (strings and mallets by physical modelling), `organ`, `choir`, `sampler` (pitch, start, end, loop, reverse, envelope, filter, and slices on the keys).
Effects: `eq` (five bands), `filter`, `comp` (can listen to another strip), `duck` (pulls the level down on the beat or when another strip hits), `reverb`, `delay` (in note values, ping-pong), `chorus`, `phaser`, `drive` (soft, hard, fold, crush), `gate` (rhythm by 16 steps), `width`, `limiter`.
The voices of the games' songs (`docs/from-the-games.md`) are models or presets of these, so that the eight songs can move in.

## Commands and events

Names of the Tauri commands, all lower case with underscores. Every failure is a sentence that a person understands, in the language of the screens.

| Command | Takes | Gives |
|---|---|---|
| `start` | language | `{ catalog, settings, devices, recovered?: { project, path?, at } }` |
| `sound_settings` | `{ device?, buffer? }` | what is running now `{ device, rate, buffer, latencyMs }` |
| `set_project` | project, rev | `{ rev, notes: [..] }` |
| `set_param` | target, value | nothing |
| `transport` | `{ do: "play" \| "pause" \| "stop" \| "seek" \| "mode" \| "loop" \| "metronome", .. }` | nothing |
| `note` | channel, note, velocity | nothing |
| `audition` | `{ path }` or `{ sample }` or null | nothing |
| `add_sample` | path | Sample, and its picture `{ peaks }` |
| `peaks` | sample, buckets | `[min, max, ..]` as base64 of f32 |
| `open_project` | path | project, path |
| `save_project` | project, path | path |
| `ask_open`, `ask_save` | kind | a path from the system's own window, or null |
| `recent`, `demos` | | lists with name, path, date, bpm |
| `browse` | folder | sound files and folders in it, for the browser |
| `export` | project, `{ kind: "wav16" \| "wav24" \| "wav32" \| "flac" \| "stems" \| "game", path, range? }` | runs, tells `export` events, can be stopped with `stop_export` |
| `midi_inputs`, `midi_open` | name | list, nothing |
| `voice_inputs` | | the names of the microphones; opens none |
| `voice_open` | device or null | `{ device, rate, latencyMs }`. Only ever called from the button that says so |
| `voice_close`, `voice_hear` | nothing, on | nothing. `voice_hear`: the microphone is played back with the song (off at start) |
| `voice_beat` | | nothing. The page says it is there, every second while the microphone is open; after 3 s without it the program lets the microphone go (a take that runs stays on the disk). The page also closes the microphone when it starts |
| `voice_record` | correctionMs | nothing; the take runs until `voice_stop` |
| `voice_stop` | | `{ sample, peaks, at }`: the take as a sample of the project and the tick it belongs at (`at` null: the song did not play and its play line is not known), or null when nothing was recorded (then nothing stays on the disk) |
| `voice_left`, `voice_take_back`, `voice_drop` | name | takes that were not finished (a crash, a window that died): list them, bring one in as a sample (`more`: the rest of one that is too long for a single sample), delete one. Never the take that is being recorded, nor one that is in the project already: its file stays, unseen, until a save or a recovery copy holds its sound |
| `voice_notes` | sample | `{ rate, frames, hop, hz, level, notes: [{ s, e, midi }] }`: the pitch of a sound a hundred times a second (base64 of f32) and the sung notes found in it |

One event stream, `engine`, 60 times a second while something moves: `{ at, playing, load, voices, strips: [[l, r], ..], channels: [level, ..] }`. Others: `export { share, done?, error? }`, `midi { note, velocity }`, `sound { lost?, device? }`, `voice { open, device?, level?, peak?, hz?, hear?, recording?, seconds? }` about 25 times a second while the microphone is open; `voice { open: false, hear: false, why }` when the program lets it go by itself (pulled out, permission taken away, the page silent); `voice { ended: { sample?, peaks?, at?, why, failed? } }` when a take ended without Stop (14 minutes, or what fits a sound file at 24 bits; the microphone gone; the window closing) and is a sample of the project already.

The screens reach all of it through `app/ui/src/bridge.ts`. Beside the real bridge stands one that works in a plain browser with a clock and no sound, so that screens can be built and photographed without the program.

## The screens

One window, dark and calm, colour only where music is: every channel has its colour in all views. The look is our own. Nothing is copied from FL Studio but habits: no names, no pictures, no colours, no arrangement of its toolbar.

- **Top**: menu, undo, play, pause, stop, record notes, pattern or song, tempo (drag, type, tap), bar and beat, pattern list, snap, metronome, load of the processor, master level.
- **Left**: the browser: presets by instrument and mood, drum kits, samples of your folders, projects. One click plays, a double click or a drag adds.
- **Middle**: two panes, one above the other, whose border can be moved. Each shows Steps, Piano, Song, Mixer or Voice.
  - *Steps*: a row for each channel: mute, solo, level, pan, name, 16 to 64 steps, or a small picture of its notes when they are more than steps.
  - *Piano*: draw with left, delete with right, drag to move, edge to lengthen, Ctrl and drag to select, Shift and drag to copy, velocities below, the other channels' notes as shadows, the notes of the key marked, chords from a menu, quantise, transpose.
  - *Song*: lanes with clips of patterns, sound files and automations; markers; loop; cut, copy, stretch the edge to repeat.
  - *Mixer*: strips with level, pan, mute, solo, effects in places that can be sorted, sends.
  - *Voice*: two halves. *Microphone*: choose one, turn it on with the button that says so, see the note, how many cents off it is and the line of the last eight seconds over piano rows with the key's notes lit; record a take while the song plays (count-in as for notes). The take becomes a sample and a sound clip where it was sung. The microphone closes when the view is left, and a badge in the top bar shows for as long as it is open. Hearing oneself is off until asked for and warns of howling. *Recording*: a sound clip's sung notes as blocks with their true pitch line: up and down, onto the key, start and length, vibrato, level, split, join, "fix all" by one amount. Nothing of it changes the recording: the moved notes are kept with the clip (`tune`), and the engine works them in for playing and for export alike.
  - *Sung voice* (F10, a fifth view): notes for one voice with a syllable on each, words spread by syllable in Spanish, English or Japanese, and a button that has a singing program outside sing the line into an audio clip of the song. `docs/singer.md` says which program, under which terms, and what was checked.
- **Right**: the instrument or the effect that was touched last, with its knobs, drawn from the catalog, and a picture where it helps (envelope, filter, equaliser, wave).
- **Typing keys play notes** (Z to M and Q to I), as does a MIDI keyboard. While recording they go into the pattern.
- **Songs from other programs** come as MIDI files (start page, menu, or dropped on the window). Each instrument becomes a channel with the preset of ours that is nearest to it, a strip, a pattern and a lane; the drums share one of each. What an instrument is, the file says by a number; most studio programs leave that out, then its name decides (`names.ts`: "Kick 3", "Bajo", "Lead"). An empty project takes the file's tempo, bar and name; a song that is begun keeps its own, and a sentence says so. All of it is in the page: `app/ui/src/midi/read.ts` reads the bytes, `arrange.ts` places the notes, `src/app/midi.ts` joins them to menu and drop.
- Every knob: drag, wheel, double click for the default, right click for typing a value and for "automate this".
- **Lines** (the word on screen for automations): every instrument, strip and effect has a "Line" button (mixer, right side, Song toolbar) that lists its knobs; choosing one makes its line or goes to it. A line lies on a lane of its own under the music it belongs to, with its name at the head ("Reverb: Mix"), a menu behind the name (other knobs, ready shapes, fold, switch off, remove), points to click and drag, and diamonds that bend the way between two points. With record on and "Song" playing, a knob that is turned writes its line. A knob with a line wears a mark and stands where the line has it. While a hand holds a knob the engine lets the hand win over the line (`Remote::hold`, said again twice a second, forgotten after two); on release the line glides back. The file format is unchanged: a line is an automation clip that is alone on its lane. Code: `store/actions/automation.ts`, `store/lines.ts`, `look/lineMenu.ts`, `views/song`.

Keys: Space play and stop, F5 song, F6 steps, F7 piano, F9 mixer, F4 voice, F8 browser, L pattern or song, Ctrl+Z, Ctrl+Y, Ctrl+S, Ctrl+O, Ctrl+N, Ctrl+B repeat the selection, Ctrl+Q quantise, Ctrl+C, X, V, A, D, Delete, arrows move, Shift and up or down an octave, Alt without snap, Ctrl and wheel zoom, ? shows them all.

A first start opens a small finished loop, not an empty page, and three hints that point at things and go away for good.

## The file

`name.vodka` is a zip without compression: `project.json` and `samples/`. It is written beside the old one and then takes its place, so a power cut never leaves half a file. Copies for recovery lie in the program's data folder, ten of them, never in the person's folders. A file from somebody else is data: sizes are limited, paths inside never leave the archive.

## Into the games

`export` with kind `game` writes `name.rtsong`, the format of `docs/from-the-games.md`: the recording without the channel marked `hole`, the sounds of that channel one by one, and the list of its notes with their times. Beside them stand tempo, bars, parts (markers) and the preview bar. The screens offer the folder of the installed games as the place.
