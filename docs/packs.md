# Packs of recordings

A pack is one real instrument made of recordings: a violin, a tenor saxophone, a nylon guitar. The instrument
`multi` ("Recorded instrument") plays it: every key and every strength gets the recording made for it, a held
note repeats its loop, and the knobs do what a player still does with the sound (attack, release, vibrato,
brightness, legato).

A pack that the program finds is a sound of the catalog like any other: it stands on its shelf in the sound
browser and in "+ Add instrument", marked "recorded", and Claude's tools list it. A pack that is not there is not
listed. A song that uses a missing pack still opens; the channel stays silent and the bar at the bottom says
which pack is missing.

## Where the program looks

In this order; a later pack with the same id takes the place of an earlier one, so a person's own folder wins.

1. `packs/` beside `demos/` (in the installed program, and in the repository). The installer carries the packs
   there; `node tools/packs.mjs` lays them into the repository's `packs/`, which git leaves out but for its note.
2. `packs/` and `resources/packs/` beside the program's own file.
3. `packs/` in the program's data folder (`app.vodkadaw.studio` under the system's folder for program data).
   Claude's tools look there too.
4. The folder named by the environment variable `VODKADAW_PACKS`.

Under each of these a pack may lie up to three folders deep, so packs can be sorted by family:
`packs/strings/violin/pack.json`.

Only `pack.json` is read at the start (48 packs: about 20 ms). The recordings are decoded the first time a song
or a listener asks for the pack, off the sound thread and on several threads at once: 2 to 35 ms for the packs
that come with the program. A pack that no song plays and nobody tried for a minute and a half gives its memory
back, and is read again when needed.

## Ready-made sounds: presets.json

A packs folder may hold a `presets.json` beside its packs: a list of further sounds that play a pack with other
starts of the knobs ("Violin, slow and soft"). Each is listed only while its pack is there, with the pack's credit.

```json
[
  { "id": "pack.violin-solo.soft", "kind": "multi", "pack": "violin-solo", "group": "strings",
    "name": { "es": "Violín, lento y suave", "en": "Violin, slow and soft" },
    "tags": ["soft"], "params": { "attack": 0.18, "release": 0.7, "bright": 0.75 } }
]
```

The pack's own sound has the id `pack.<id of the pack>`; an entry of `presets.json` with that id takes its place.
As everywhere in the catalog, an id never changes its meaning once it is out.

## What a pack is

Either a folder:

```
violin/
  pack.json
  g3.flac
  d4.flac
  a4.flac
```

or the same files zipped into one file ending in `.vodkapack`, with `pack.json` at the top of the zip.

Recordings are FLAC, 16 or 24 bit, mono or stereo, at any sample rate (each file may have its own). WAV is read
too. `pack.json` may be 1 MB at most, one recording 64 MB as it lies on the disk, a pack 1 GB on the disk and
768 MB once decoded, and a pack names at most 2048 zones. The sizes are counted as the bytes are read: what a
zip says about itself is not believed.

A pack that cannot be read (a file is missing or broken) stays silent and the bar at the bottom says why. It is
tried again a few seconds later, so a folder that was still being copied plays without a restart.

## pack.json

```json
{
  "format": 1,
  "id": "violin-solo",
  "name": { "es": "Violín", "en": "Violin" },
  "group": "strings",
  "tags": ["strings", "warm", "orchestral"],
  "by": "Who recorded it",
  "licence": "CC0-1.0",
  "source": "https://where.it.comes.from",
  "params": { "attack": 0.03, "release": 0.3, "vibrato": 12 },
  "zones": [
    { "file": "g3.flac", "root": 55, "loopStart": 61200, "loopEnd": 139800 },
    { "file": "d4.flac", "root": 62, "fine": -8, "loopStart": 58000, "loopEnd": 141000, "loopFade": 2000 },
    { "file": "a4.flac", "root": 69 }
  ]
}
```

| Field | Meaning |
|---|---|
| `format` | Always `1`. A program that meets another number says so and leaves the pack out. |
| `id` | Small letters, digits and dashes, at most 64. Songs name the pack by it: once a pack is out, its id never changes. |
| `name` | The name in Spanish and in English. |
| `group` | The shelf it stands on: an id from `presets/groups.json`, like `strings`, `winds.sax`, `winds.flutes`, `brass`, `guitar`, `bass.plucked`. |
| `tags` | Optional. Moods and styles to find it by (`warm`, `soft`, `orchestral` ...). A tag `bass` makes it start two octaves lower. |
| `by`, `licence`, `source` | Who made the recordings, the licence, and where they come from. `licence` is required. The three are shown with the sound in the browser and in Claude's lists, which is what licences that ask for attribution need. |
| `params` | Optional. Where the knobs of `multi` start for this instrument (see below). |
| `zones` | The recordings, 1 to 2048. |

### A zone

| Field | Meaning |
|---|---|
| `file` | A plain file name inside the pack. No `..`, no `\`, no `:`, no leading `/`. |
| `root` | The key the recording sounds on: 60 is middle C. |
| `fine` | Optional. How many cents the recording is above `root` (negative: below). The player corrects it. |
| `low`, `high` | Optional. The keys it plays. Left out, the zones of one strength share the keyboard at the middle between their roots, and the lowest and highest reach the ends. |
| `velLow`, `velHigh` | Optional, 1 to 127 (default 1 and 127). The strengths it plays. |
| `loopStart`, `loopEnd` | Optional, in frames of the file, both or neither. The part that repeats while the key is held. Without them the recording plays once. |
| `loopFade` | Optional, frames. The player fades the audio before `loopStart` in over the last frames before `loopEnd`, so the jump back is not heard. Leave it out (0) when the loop is already made seamless in the file. |
| `gainDb` | Optional. Makes this recording louder or quieter, to even out a set. |

How zones are chosen:

- A note takes the zone whose keys and strengths hold it. If none does (a key that has only a loud recording,
  played softly), it takes the nearest one, the right key before the right strength: never silence.
- Several zones for the very same keys and strengths are takes of one note. They are played in turn
  (round robin), per key; the knob "Takes in turn" switches that off.
- Between two recorded keys of the same strength the player can mix both ("Blend between recordings"), so the
  step from one recording to the next is not heard. Strengths switch; they are not mixed.

### The knobs (`params`)

`attack` (s), `release` (s), `bright` (0 to 1, a low pass; 1 is open), `velBright` (how much softer notes are
duller), `blend` (0 to 1), `vibrato` (cents), `vibRate` (Hz), `vibDelay` (s), `legato` (0 or 1: a note played
while another is held grows out of it, one voice), `glide` (s, how long that change takes), `robin` (0 or 1),
`pitch` (semitones), `fine` (cents), `velocity` (how much the strength changes the level), `level` (dB).

## Trying a pack

`cargo run -p vodkadaw-engine --example testpack -- <folder>` writes a small pack of generated tones (three keys,
two strengths, two takes, loops) as FLAC with its `pack.json`: a pattern to start from, and what the tests use.
Start the program with `VODKADAW_PACKS=<folder>` and the pack "Test tones" stands under Strings.

`cargo run --release -p vodkadaw-desk --example packcheck -- <packs folder> [out.jsonl] [part of an id]` plays every
pack through the real player and measures it: cents of every note of a scale at two strengths, loudness and peak
as the synth sounds are measured, sharp corners and dips in a note held for eight seconds, the step in level from
one note to the next, memory, time to load, the time until a note speaks, and each recording against the root
and cents its pack states.

## Licences

Only recordings whose licence allows giving them on in a public repository under MIT go into `packs/` of the
repository, each written in `docs/licences.md`. A pack a person makes for themselves needs no entry there.
