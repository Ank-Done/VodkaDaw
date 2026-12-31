# What comes from the games

The first users of VodkaDaw are two games by the same person. Their eight songs were written in code, long before this program, in the games' own source (folder `ui/src/music/` there). That source is not part of this repository, and nothing in VodkaDaw needs it to build or run.

| File there | What it holds |
|---|---|
| `score.ts` | The notation: tracks with 16-step patterns (`X` 1, `x` 0.8, `o` 0.6, `g` 0.32), notes, levels |
| `songs/*.ts` | First Light, Halftone Rain, Paper Cut, Rooftop Press (SpikeBeats); Copper Wire, Foundry Dance, Glaze, Kiln Song (Arcana Tempo) |
| `drums.ts`, `voices.ts`, `presets.ts` | The voices as pure functions of rate, pitch, length and velocity |
| `fx.ts`, `loudness.ts`, `master.ts`, `render.ts` | Reverb, ping-pong delay, chorus, levels measured in LUFS, ducking, the master at -14 LUFS |

Track `level` there is a loudness in LUFS that the mixer measures and matches. A project here has faders in dB. The import measures each track once and sets the fader, so that the result is the same.

## The file the games play: `.rtsong`

Written by VodkaDaw (and by the games' own song tool), read by the games:

```text
"RTSONG1\n"                8 bytes
length of the header       4 bytes, little-endian
header                     JSON: id, rate, frames, soundFrames, cues, musicBytes, soundBytes
the recording              FLAC, stereo, 16 bit: the song with the hole in it
the missing sounds         FLAC, mono, 16 bit: all of them one after the other, soundFrames long each
```

`cues` holds for each event of the missing line `[sound, gain, pan]`. The games' own songs keep the times of these events, tempo, parts and preview in code. A song from VodkaDaw has no code, so its header carries one more field, which older readers ignore:

```jsonc
"song": { "title": "...", "artist": "...", "bpm": 128, "beatsPerBar": 4, "durationMs": 171000, "previewMs": 30000, "firstBeatMs": 0,
          "sections": [ { "name": "Drop", "fromBar": 16 } ],
          "events": [ { "t": 1875, "d": 234, "note": 60, "vel": 0.8, "accent": true } ] }   // one for each cue, in the same order
```

## How VodkaDaw writes that file

`vodkadaw_engine::export::game(project, bank, tell)` (source: `engine/src/export/game.rs`) gives the bytes and the header. The rules:

- **The hole** is every channel with `hole: true`. Without one there is no game file, and the error says so. The recording is the song without these channels, at 48 kHz, 16 bit with dither, FLAC.
- **The missing sounds.** Each note of the hole is rendered alone: only its channel, with the pan in the middle, through its own strip and the master, until it has rung out. So a sound carries its strip's effects and its tail. It is stored in mono, as the mean of its two sides; the game places it with the cue.
- **Notes that are alike share a sound.** Alike means: same channel, same key, same length in ticks, and the same strength when rounded to 64 steps. A drum line of 400 hits is a handful of sounds. The limits of the games' reader hold: 8192 sounds, 100000 notes, 20 minutes; more is an error in words, not a broken file.
- **Cues** are `[sound, gain, pan]`. The strength of the note is already in the sound. The gain only makes up for how the games place it: at equal power, so in the middle each side gets 0.707 of a mono sound, while a channel in the middle leaves both sides whole here. So gain and pan are the ones at which the games' law makes the same two sides as the channel's pan plus the note's do here: `[sound, 1.4142, 0]` in the middle. A wide sound (chorus, echo to both sides) loses strength when its sides become one; the gain gives it back, up to 1.4142 times. So a gain lies between 1 and 2; the games take up to 4.
- **`song`**: `title` and `artist` are the project's `name` and `by`; `id` is the name in small letters with `-` for everything that is not a letter or a digit of the English alphabet ("Señal de prueba" becomes `se-al-de-prueba`). `previewMs` is the start of bar `game.preview_bar`, `firstBeatMs` is 0, `sections` are the project's markers with the bar they stand in, `accent` is true for a strength of 0.9 and above. Times are in milliseconds from the start of the recording, swing included.
- A voice with noise in it (a snare, a hat) is not the same sample for sample each time it is made. The sound in the file is one such hit; in the full song each hit had its own noise. Nobody can hear that, but a comparison by numbers shows it.

**Checked how:** a test (`engine/tests/export.rs`) reads the file back with a FLAC reader written from the format's description, puts every missing sound back at its cue by the games' law and compares with the full song (a pure tone as the hole: off by less than 0.01). `out/game_voices.py` reads a file of VodkaDaw and the games' own files with the same code and ffmpeg's FLAC reader. The games' own reader (`crates/sound/src/builtin.rs`, which uses symphonia) has not been run on a VodkaDaw file yet: that needs the games' build.
