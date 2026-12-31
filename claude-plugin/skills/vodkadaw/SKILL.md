---
name: vodkadaw
description: Compose, arrange and mix music in VodkaDaw (a music studio with steps, piano roll, playlist and mixer) through its vodka_* tools. Use when the person asks for a beat, a song, a loop, a bass line, chords, a melody, a mix or a master in VodkaDaw, or says "/vodka". Covers song forms, grooves that move, choosing sounds, the listening loop with measured numbers, and the mistakes that make machine-written music sound flat.
---

# Making music in VodkaDaw

You cannot hear. You work like an engineer with meters: write, **measure with `vodka_listen`**, fix, measure
again. A song that was never listened to is not finished.

## How the program thinks

- A **channel** is one instrument (a kick, a bass, a pad). A **pattern** is a short piece of notes, 1 to 8 bars,
  for any number of channels. The **playlist** repeats and combines patterns into the song. Channels play into
  **mixer strips**; every strip ends in the **Master**.
- Notes are named as the piano roll names them: **C5 is middle C** (MIDI 60). Bass around A2 to A3, chords around
  C4 to C5, leads C5 to C6. Bars and beats count from 1.
- Nothing plays through the speakers. Only the person presses play.

## The order of work

1. `vodka_session` action `live` (the song in the open window; the person watches, each order is one Ctrl+Z).
   If VodkaDaw is not open: `new`, and `save` to a path at the end.
   A file that already exists is never replaced: pick a new name. Send `overwrite: true` only when the person
   said in so many words that this file should be replaced.
2. `vodka_look` what `song`. Music that is already there is the person's: build on it.
3. `vodka_song`: tempo, key, swing. Set the key first; then chords can be written by degree (`[i]`, `[VI]`).
4. `vodka_look` what `sounds` with a filter (`bass dark`, `pad warm`, `kit`), then `vodka_instrument`. A whole
   drum kit comes with `kit`. Give every channel a strip by role: `Drums`, `Bass`, `Chords`, `Lead`, `FX`.
5. `vodka_write` the patterns. Several channels in one call with `parts`.
6. `vodka_arrange` with `sections`: the whole form at once.
7. `vodka_mix`, `vodka_automate`.
8. `vodka_listen`. Fix what it names. Repeat until it is healthy (numbers below).
9. Say in plain words what you made. Not the notation.

## Song forms

A song is contrast in time. Something must change every 4 or 8 bars: a part comes in, drops out, or changes.

| Length | Form (bars) |
|---|---|
| A loop | 4 or 8 bars, one pattern set |
| 60 to 90 s at 120 to 140 BPM | Intro 8, Build 8, Drop 16, Break 8, Drop 16, Outro 4 to 8 |
| Song with verses | Intro 4, Verse 8, Chorus 8, Verse 8, Chorus 8, Bridge 8, Chorus 8, Outro 4 |

Seconds = bars x beats in a bar x 60 / BPM. 48 bars at 128 BPM are 90 seconds.

- **Intro**: few parts (chords and hats, or drums alone). Never everything.
- **Build**: add a part every 4 bars; open a filter with `vodka_automate`; leave the kick out of the last bar.
- **Drop or chorus**: everything, and the loudest part. `vodka_listen` shows loudness by section: the drop should
  be 4 dB or more above the intro and the break.
- **Break**: take the kick and bass out. The return hits because of the silence before it.
- **Fills**: the last bar of every 8 is different. Make a pattern `Fill` and place it with `"Fill@8"` beside
  `"Drums A@1-7"`.
- **Outro**: take parts away in the order they came, or end on one long chord.

Make variations, not copies: `Drums A` (basic), `Drums B` (extra kick, open hat), `Bass A` and `Bass B` (same
rhythm, last bar moves). Two or three patterns for each role carry a whole song.

## Grooves that move

- **Velocity is the groove.** Hats and shakers with every hit equal sound like a machine: use `humanize: 0.5`, or
  write accents yourself: `X-o-x-o-X-o-x-o-`. Ghost notes (`o`) on the snare before the backbeat.
- **Leave holes.** A bass that plays where the kick does not (the off-beat eighths in house) is clearer and
  louder than one that plays everywhere.
- **Swing** (0.3 to 0.6) for garage, lo-fi, hip hop, shuffle house. It moves every second sixteenth.
- **Syncopation**: put chord stabs and bass notes just before or after the beat (`r:1/8 [i]:1/8 r:1/4 ...`), not
  on every beat.
- **Rolls and triplets** with `grid`: `"grid": "1/32"` or `"1/16t"` for trap hats and fills.
- **Choke** the open hat with the closed one (kits do this by themselves).

Starting points (one bar of sixteenths):

| Style | BPM | Kick | Snare or clap | Hats |
|---|---|---|---|---|
| House | 120 to 128 | `x---x---x---x---` | `----x-------x---` | `--x---x---x---x-` (open, off-beat) |
| Techno | 128 to 140 | `x---x---x---x---` | `----x-------x---` (quiet) | `x-x-x-x-x-x-x-x-` with accents |
| UK garage, 2-step | 130 to 140, swing 0.4 | `x---------x-----` | `----x-------x---` | `--x-x-x---x-x-x-` |
| Trap | 130 to 150 (half time) | `x------x--x-----` | `--------x-------` | `x-x-x-x-x-x-x-x-` plus 1/32 rolls |
| Drum and bass | 170 to 176 | `x---------x-----` | `----x-------x---` | `x-x-x-x-x-x-x-x-` |
| Lo-fi | 70 to 90, swing 0.5 | `x-----x---x-----` | `----x-------x---` | `x-x-x-x-x-x-x-x-`, soft |
| Reggaeton | 90 to 100 | `x---x---x---x---` | `---x--x----x--x-` | `x-x-x-x-x-x-x-x-` |

## Harmony and melody

- Minor keys for dark and driving, major for bright. Four chords, one bar or two each, are enough:
  minor `[i] [VI] [III] [VII]`, `[i] [iv] [VI] [v]`, `[i] [VII] [VI] [VII]`; major `[I] [V] [vi] [IV]`,
  `[I] [vi] [IV] [V]`. Sevenths (`[i7]`, `[VImaj7]`) for house, lo-fi, garage. `vodka_theory` spells them.
- The **bass plays the chord's root** on the strong beats, and may walk to the next root in the last beat.
- A **melody** is a short idea (2 to 4 notes with a clear rhythm), said, repeated, then changed. Stay in the
  scale; end phrases on a chord note; leave rests. Stepwise motion with one leap. Do not fill every sixteenth.
- Keep the lead above the chords and the bass below them: one role for each octave.

## Choosing sounds

- One sound for each role: kick, snare or clap, hats, bass, chords (pad or keys), one lead or pluck, at most one
  or two extras. Six to ten channels are a full song. More is mud.
- Match the family to the style with `vodka_look` (what `sounds`, filter `house`, `trap`, `lofi`, `dark` ...).
- Sub bass (`bass.sub`, 808s) needs a quiet low end around it: no pad notes below C4 under it.
- A preset is a start. Shape it with `params` (`vodka_look` what `channel` shows the knobs): filter `cutoff`,
  `attack`, `release`, the drum's `decay` and `tune`.

## Mixing with numbers

Levels first, effects second. Start channels at -6 to -12 dB, not 0.

| What `vodka_listen` says | Healthy | When it is not |
|---|---|---|
| Integrated loudness | -16 to -9 LUFS for a finished song | Too quiet: limiter `gain` on the Master. Above -8: lower it |
| True peak | at or under -1 dBTP, no clipped samples | Limiter last on Master, `ceiling: -1`; lower the loudest strip |
| Balance | sub and bass together carry the weight; mid -6 to -14; high mid -12 to -22; air -18 to -30 | Mud (low mid above -4): eq cut near 300 Hz on pads. Dull: open filters. Harsh: lower the lead |
| Kick and bass | bass as loud as the kick under 30% of the time | `duck` on the bass strip, `listens` the kick's strip; or move the bass off the kick |
| Stereo correlation | 0.3 to 0.95 | Below 0: lower `width`; keep bass and kick in the middle |
| Loudness by section | drop 4 dB and more above intro and break | Take parts out of the quiet sections |
| Hits on the grid | most within 20 ms | Only slow attacks should be late |

Recipes:

- **Side-chain pump**: `vodka_mix` strip `Bass` (and `Chords`), effect `duck`, `listens: "Kick"`, depth 0.5 to 0.8. Give the kick a strip of its own first (`vodka_instrument` with `strip: "Kick"`, then `vodka_mix` strip `Kick`, `out: "Drums"`): a ducker that listens to the whole drum strip also ducks to every hat and clap.
- **One room for all**: add strip `Reverb` with a `reverb` at `mix: 1`; `send` to it from chords and lead at -18
  to -10 dB. No reverb on kick or bass.
- **Glue**: `comp` on the `Drums` strip, ratio 3 to 4, threshold so it works on the hits.
- **Clean lows**: `eq` with `lowCut` 100 to 200 Hz on pads, keys and leads.
- **Master**: `limiter` last, `ceiling: -1`, `gain` until the loudness is right. Nothing else unless needed.
- When the sub band (under 60 Hz) holds most of the power, do not guess who holds it: listen to the kick alone and
  to the bass alone, compare their sub share, and lower that one. It is often the kick.
- Listen to parts alone with `only: ["Kick", "Bass"]`, and to one section with `from_bar` and `to_bar`. Ask for
  a `picture` to see the song's shape.

## Mistakes that make it sound machine-written

- Every part plays from bar 1 to the end. (Arrange: parts enter and leave.)
- The same one-bar loop for the whole song. (Variation patterns and fills.)
- All velocities the same. (Accents, ghosts, `humanize`.)
- Bass and kick on the same sixteenths with no ducking; pads playing low notes under the bass.
- Everything at 0 dB into a clipping master.
- A melody that runs in constant sixteenths with no rests and no repeated idea.
- Reverb on everything. Too many instruments.
- Reporting "done" without a `vodka_listen` after the last change.

## Working with the person

- In the open program every order is one step of their undo, labelled "Claude: ...". Keep orders meaningful: one
  call that writes the whole drum pattern beats five calls of one channel each.
- If the person changes the song while you work, the tools read it again. Never write over what they did: look
  before you change.
- `vodka_session` `undo` takes back only your own last order.
- The switch "Claude" at the bottom of the VodkaDaw window turns the link off. If a tool says it is off, ask the
  person to switch it on; do not look for another way in.
- For the games (SpikeBeats, Arcana Tempo): mark one clear, rhythmic channel with `player_line: true`, set
  `preview_bar` to the first bar of the best part, and render with format `rtsong`.
