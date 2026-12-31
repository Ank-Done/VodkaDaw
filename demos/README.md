# The demo projects

Ten new songs and the songs of the games as VodkaDaw projects. Open one with File, Open, or from the browser's Projects tab. Every project has its
parts as markers, one lane for each instrument, short patterns that repeat, a mixer strip for each group, automation
on lanes of its own, and one channel marked as the missing line: the line a player plays in the games.

All are built by code in `tools/songs/` and can be built again: `python tools/songs/build.py` for the ten new ones,
`python tools/songs/import_games.py` for the eight from the games. None has an author set (`by` is empty).

## Ten new songs

| File | Title (English / Spanish) | Style, tempo, key | What it shows |
|---|---|---|---|
| `neon-ink` | Neon Ink / Tinta de neón | Synthwave, 100, A minor | A filter that opens over eight bars, an arp with delay, pads ducked by the kick, a counter line in the climax. The missing line is the bright pluck. |
| `night-press` | Night Press / Prensa de noche | Techno, 132, D phrygian | Automation on an instrument's own knobs (the acid bass's cutoff and resonance), a kick that begins alone, a break without kick or bass. The missing line is the stab. |
| `hot-ink` | Hot Ink / Tinta caliente | Reggaetón, 94, E harmonic minor | The Latin kit, a bass that moves with the drums' 3+3+2, a quiet part with voices and clave only. The missing line is the marimba. |
| `proof-sheet` | Proof Sheet / Pliego de prueba | Lo-fi, 82, E-flat major | Swing on the whole project, phrases of six bars, drive and a closed equaliser for the worn sound, a bass that plays alone. The missing line is the vibraphone. |
| `copper-rush` | Copper Rush / Fiebre de cobre | Jungle, 164, F-sharp minor | A breakbeat cut into patterns, sub and reese together, half time and back. The missing line is the snare: here one plays the drums. |
| `iron-parade` | Iron Parade / Desfile de hierro | Orchestral march, 144, C minor | Brass, strings, voices, kettledrums from one tom, a snare drum with rolls in thirty-seconds, a trio in the major and an ending in C major. The missing line is the brass. |
| `clay-cumbia` | Clay Cumbia / Cumbia de barro | Cumbia, 102, G major | The Latin kit played by hand: güiro, congas, bell, timbales; a finger bass on 1, 3 and 4; an organ on every off-beat; a part with only the rhythm. The missing line is the accordion. |
| `loose-type` | Loose Type / Tipos sueltos | UK garage (two-step), 134, F minor, swung | A kick that leaves out the second and fourth beat, shuffled hats, a sub bass that answers late and a rubber bass that takes over, chords that never land on a beat. The missing line is a voice cut short, sung like a pluck. |
| `black-plate` | Black Plate / Plancha negra | Phonk, 145 in half time, B minor with a lowered second | An 808 with its root key set so that written notes are heard notes, slides between its notes, hat rolls in threes and thirty-seconds, drive on the strips. The missing line is a tuned cowbell. |
| `spot-gloss` | Spot Gloss / Barniz brillante | Bright fast house, 154, A major | Four on the floor with the bass between the beats, a piano in 3+3+2, wide chords that the kick pushes down hard, chords that climb into the chorus. The missing line is a chip lead that never runs. |

Each has a clear form (a beginning, two parts that differ, a quiet part that ends in half a bar of nothing, a climax,
an end), is mastered to -14 LUFS with true peaks under -1 dB, and has its preview point on the first bar of the
climax. The head of each file in `tools/songs/new/` says the tune in one line.

## Eight songs from the games

`python tools/songs/import_games.py <id>` builds one again; `--levels <id>` first when presets have changed since.

Read from the games' own notation and written as projects: the same notes at the same times, each track on the
nearest preset, with an equaliser on every strip that brings its colour towards the original, the faders set to
the loudness the games ask for, the moving filters and volumes as automation, and the band's stops as an
automation of the `Band` strip.

| File | Title | Tempo, metre | Good for |
|---|---|---|---|
| `first-light` | First Light | 100, 4/4 | Long lead notes over a pad whose filter moves: the simplest one to read. |
| `halftone-rain` | Halftone Rain | 172, 4/4 | Drum and bass: the missing line is snare and toms. |
| `paper-cut` | Paper Cut | 126, 4/4, swung | House with swing and a clavinet riff. |
| `rooftop-press` | Rooftop Press | 140, 4/4, light swing | Breaks with brass stabs as chords. |
| `copper-wire` | Copper Wire | 112, 4/4, swung | Hand drums, a harp and a music box; a stop of two beats before the last part. |
| `foundry-dance` | Foundry Dance | 124, 4/4 | Two missing lines at once (anvil and pipe), a long riser, moving volume. |
| `glaze` | Glaze | 92, 3/4 | The only one in three: a harp over voices and keys. |
| `kiln-song` | Kiln Song | 138, 4/4 | Marimba in threes against a four-beat kick, two choirs. |

## To learn from

- **How a song is laid out:** `first-light`, then `neon-ink`.
- **Automation:** `night-press` (instrument knobs), `neon-ink` (an effect on a strip), `foundry-dance` (volume).
- **Drums with ghost notes and fills:** `proof-sheet`, `copper-rush`, `iron-parade`.
- **Swing:** `proof-sheet` (strong), `paper-cut` (light).
- **The mixer:** every new song sends its strips through one `Band` strip; the pads duck under the kick with a
  ducker that listens to the kick's strip.
