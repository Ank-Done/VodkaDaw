# The engine

Everything in VodkaDaw that makes sound lives in `engine/` (the crate `vodkadaw-engine`). It needs no window and no sound card: give it a project and it gives samples. The program plays these samples live, the export writes them to a file, and both are the same samples.

This page says how the engine thinks, what each rule is, and how each claim was checked. The interface itself is in `docs/plan.md` ("The engine's promise").

## Two halves

```text
Project ──compile──▶ Plan ──Remote::plan──▶ Engine::fill ──▶ samples
(what the person made)  (everything worked out for one sample rate)   (the sound thread)
```

- **`compile(project, bank, rate)`** never fails. What cannot be played is left out and named in `Plan.notes` in plain English: an instrument or effect the catalog does not know, a missing sample, a pattern id taken twice, a way through the mixer that would close a loop. A plan is fixed once made; a change in the project means a new plan.
- **`Remote`** belongs to the program's own thread. `Remote::plan` builds every instrument and effect the plan needs there, where waiting is allowed, and hands the finished set to the sound thread.
- **`Engine::fill`** belongs to the sound thread. It asks for no memory, gives none back and takes no lock. Both halves talk over two rings that never wait. What the sound thread no longer needs travels back through the second ring and is freed by the next call of `Remote`.

A plan has to be compiled for the engine's own rate (`Remote::rate`).

## Time

- A tick is 1/960 of a quarter note. A frame is one sample of each side. `Plan::frame_of(tick)` is the only place where one becomes the other; clips, loops and seeks all use it, so they meet exactly.
- **Blocks.** The engine works in blocks of at most 64 frames, cut on its own clock and at every note's frame, never at the end of the caller's buffer. A block that does not fit into the buffer is finished anyway and its rest waits for the next call. This is why the same commands give the same samples for any buffer size, and why an export is the live sound.
- **Notes start on their exact frame**, not on the next block.
- **Swing** (0 to 1): of every two steps of a sixteenth, the second comes late by `swing × a third of a step`; at 1 that is a triplet feel. Time is stretched in the first step and squeezed in the second, so notes keep their order and a note that ends on a step still ends on it. Sound files in the playlist are not swung.

## The playlist

- A **pattern clip** plays its pattern from `from` for `len` ticks. A pattern shorter than its clip repeats. A note that begins before the clip's start is not played; a note still sounding at the clip's end is let go there; a note may ring past the end of its pattern's round.
- An **audio clip** plays a sound file from `from` (in ticks at the song's tempo) for `len`, at the file's own pitch whatever its rate, and never repeats or stretches. Both ends fade for at least a millisecond.
- An **automation clip** shows a stretch of its automation. Inside the clip the knob follows the lane; after it the knob stays where the clip left it; before the first clip it has the project's own value. Between two points the way is bent by the first point's `bend` (-1 to 1), with `x` the share of the way in time:

  ```text
  bend = 0:  k = x            bend > 0:  k = x^(1 + 3·bend)            bend < 0:  k = 1 − (1−x)^(1 − 3·bend)
  value = from + (to − from) · k        (in the knob's 0..1, then through its curve: a frequency moves by octaves)
  ```

  The screens draw the same formula. Automated knobs chase the player also while the song stands, and when play starts the faders stand in their automated places at once.
- **Pattern mode** loops one pattern alone. **Loop** repeats a stretch of the song. Held notes are let go at the turn.

### A sound clip that follows the tempo

A sound clip has two optional fields, left out of the file when they are not used: `fit` (ticks) and `semitones`.
With `fit`, the whole sound, once through, is that many ticks long at whatever tempo the song has, and keeps its
pitch; `from` and `len` of the clip are measured in the fitted sound. `semitones` (-24 to 24) moves the pitch and
keeps the length. Without both, a clip plays the file as it is, as before.

The work is done in `compile`, by `dsp::stretch::fit`, and kept in the bank (`Bank::fitted`, by sound, length and
pitch; 64 MB at most, the oldest go first; copies of a bank share it). The sound thread plays the result like any
file, so live and export are the same. It works in time: hits are found first (a sudden rise of the level or of
the change between samples), each hit is copied as it is for up to 40 ms to the place where it belongs, and what
lies between two hits is laid out in overlapping pieces of 50 ms, each where it carries on best from the one
before (searched 12 ms to each side). Another pitch is the same stretch followed by reading faster or slower
through a windowed sinc. A fit beyond eight times longer or shorter is held at eight and named in the notes.

Measured (`tests/stretch.rs`): length to the sample; a drum loop from 0.5 to 2 times its length keeps all eight
hits within 3 ms of their places and within 1 dB, none doubled or lost; a held chord keeps its level within 1 dB,
flutters no more than 1.5 dB over the sound itself, has no step larger than 1.5 times its own and no false tones
above -30 dB; 12, -12, 7 and 24 semitones land within 0.3 % at the same length; a fitted clip in a song lies on
its eighths at 96, 120 and 150 beats a minute. Two seconds of stereo drums take about 3 ms.

Weak: a single voice or a bass line with no hits is cut where the pieces fit best, not at its own period, so a
long stretch of a solo voice can sound doubled. Hits closer than 60 ms count as one.

### A voice: its pitch, and notes moved by hand

`dsp::pitch` finds the pitch of one voice between 70 and 1100 Hz. A copy of the sound at about 11 kHz is compared
with itself shifted in time (512 samples, the first shift that is nearly as alike as the best one, so the octave
below is not taken for the note); a slip of an octave against the measurements around it is put right; the exact
length of a period is then read at the full rate over three periods. `track` does it for a recording, a hundred
times a second; `Tracker` while the sound arrives, every 5 ms, and says how long ago each measurement lies.
`notes` cuts a recording into its sung notes: a new note where the calm line (the middle of 200 ms) stays more
than 0.6 semitones away, pieces under 50 ms join their neighbour, and the consonant in front of a note (up to
120 ms) belongs to it.

A sound clip may carry `tune`, a list of sung notes that were moved by hand (`TuneNote`: where the note lies in
the recording, where it starts and how long it is now, the tone it was sung at and the tone it is to have, how
much of its own movement it keeps, its level). It is left out of the file when empty, so old files are as they
were. `compile` asks the bank for the recording with these notes worked in (`Bank::tuned`, by sound and notes,
the last three kept; the pitch of a recording is measured once) and plays the result like any file: live and
export are the same sound, and a fitted or pitched clip is fitted after the tuning. Notes from a project file are data from anywhere: one that lies outside the recording, is to be less than half or more than twice as long as it was sung, is more than two octaves away, has a tone that is no MIDI number (0 to 127), or lies over the note before it, is left out (`psola::sane`; the page drops the same ones in `check.ts`, and both are run over the same lists in `engine/tests/data/tune_cases.json`, which the page's test writes). Each moved note is made once and kept without its level (`psola::piece`), so a drag makes one note again and not the whole recording; the lock over what is kept is held only to look up and to put in, never while a pitch is measured or a note is made. Kept: 96 MB of notes and 96 MB of whole forms that no plan plays any more; a form that a plan plays is never dropped.

The work is `dsp::psola::retune`. Where the voice sings, each period has one burst (the loudest moment, followed
from period to period); a grain of two periods is cut around each burst and laid down again at the distance the
new tone asks for. The shape of each grain is untouched, and with it the mouth of the singer (the formants): a
note two semitones up is the same voice two semitones up, not a smaller person. Where nothing is sung (breath,
s, t, k) the recording is copied as it is. A note that is as it was sung, and everything between the notes, comes
back sample for sample; a moved note gives way to the recording over 3 ms at each end.

Measured on made voices (`tests/voice.rs`: five vowels made of a buzz through three resonances, vibrato, breath
30 to 20 dB under the voice): the pitch of a recording from 80 to 1000 Hz, 16800 measurements, none an octave
off, none missed, 1.7 cents off on average and 14.6 at worst; while it arrives, 31740 measurements, the same.
Notes moved by up to 7 semitones (110 to 830 Hz) land within 2.4 cents; the level stays within 1.3 dB for moves
of up to 4 semitones (4.5 dB at 7, where a tone passes its first resonance); no step sharper than 1.8 times the
voice's own. The mouth, read by fitting the known resonances to the overtones, moves by at most 0.7 semitones
for moves of up to a semitone and 1.25 for moves of 3 to 7, for voices up to 300 Hz. A vibrato of 50 cents made
flat keeps 2.5 cents of swing. The consonant of a moved note differs from the recording by 4e-9.

The tuner (`fx::tune`) is the same grains laid down while the sound arrives (`psola::Shifter`), led by the
`Tracker`. Measured: held notes 35 cents flat (120 to 670 Hz) come out within 0.09 cents of the key note, the
mouth within 0.3 semitones, no step sharper than the voice's own; a vibrato of 50 cents keeps 9.4 cents of swing
through the robot and all of it through the natural setting, whose note then sits 6 cents off its centre; `size`
at +4 moves the mouth by 4.05 semitones; breath and hiss come out as they went in (under 1e-5 apart), 30.8 ms
late; a click through a strip with the tuner and one through a plain strip leave on the same frame. The sound
thread asks for no memory with a tuner at work (`tests/realtime.rs`).

Weak: above 300 Hz the overtones lie too far apart to read the mouth from them, so nothing is claimed there.
The tuner makes the whole song 30.8 ms late while it is in the mixer, also for keys played by hand. It uses a
pitch measurement 16 ms before the sound it is about is laid down: held back for those 16 ms, a robot left 3.5
cents of a vibrato, not 9.4, but a held note read 1.1 semitones duller, so the colour of the voice was chosen.
Two voices at once, or a voice over music, are not one pitch: the notes found are those of the louder, or none.
A creaky or very breathy voice gives fewer notes than were sung. No real voice was measured, and none was
judged by ear.

## Changes without clicks

| What happens | What the engine does |
|---|---|
| A knob is turned (`Remote::param`) | The value glides there in 20 ms. A choice or a whole number jumps. |
| A hand holds a knob (`Remote::hold`) | Its automation does not write it: the hand is heard. Let go, the automation glides back to its line within 80 ms (a choice jumps). A hold that is not said again for two seconds ends the same way, and a new plan keeps the holds of the last two seconds: they are said again right behind it. Eight knobs can be held at once. |
| Volume, pan, mute of a channel or strip | The gain follows within about 4 ms, on a ramp. |
| A new plan while playing | What still exists (same channel id and instrument, same strip id, same effect in the same place) keeps its sound and its tails. What is gone fades for 5 ms first, then the plans are swapped. Notes that sound end when they were to end; no note is started twice. |
| Seek, loop turn, pause | Held notes are let go (they ring out as after a key is lifted), audio clips fade for 5 ms. |
| Stop | The output fades for 5 ms, then every instrument and effect is cleared: silence within 50 ms, tails included. |
| An effect is switched off, or its mix moves | Its share ramps. |

## The mixer

- Every channel plays into one strip; a strip plays into its `out` (the master, strip 0, if nothing else is said) and into its sends. Strips are worked in an order in which every strip comes after all that play into it.
- **A loop is refused**: `compile` takes away the way that would close it (a send is dropped, an output goes to the master) and names it in `Plan.notes`.
- **Solo** on a strip keeps that strip, all that play into it and all it plays into.
- **Everything arrives together.** An effect that holds the sound back (the limiter: 2.5 ms) makes its strip late. `compile` adds the same delay on every other way, so two ways never smear, and `Plan.latency` says how late the master is; `render` cuts that off. An effect that listens to another strip (`listens`) hears it in step with the sound it works on: the key waits in a line of its own for the effects before the listener (`SlotPlan::key_delay`), and when the key is the later one, everything that comes into the listening strip waits for it. A song in which no late effect lies before a listening effect or on its key (all the demos: their limiters are on the master) plays sample for sample as before.
- **Meters**: `Remote::state` gives the highest level of every channel and every strip (left and right) since its last call, in the project's order.
- **The master's guard**: after everything, a gain that falls at once and comes back in 80 ms keeps every sample at or under 0.9886 (−0.1 dB). It is a safety net, not a limiter: it reacts to samples, and it can be heard when it has to work hard. A number that is no number silences the output for that block and clears every unit. For loudness, put a `limiter` on the master.

## Instruments

All are in the catalog (`cargo run -p vodkadaw-engine --example catalog`), with every knob. How they are made:

| Kind | How |
|---|---|
| `synth` | Saws, squares and triangles read from tables that hold only the overtones a pitch has room for (three tables an octave), so high notes have no false tones. Up to seven detuned voices per oscillator, spread over the sides with fixed starting places in the wave so they never all meet and cancel. A state variable filter in the form that keeps the analogue circuit's shape: it stays calm however fast it is swept. Two envelopes, two LFOs, glide, mono and legato. |
| `drum` | Eighteen models, one voice each: kick and 808 (a sine with a falling pitch, the 808 glides between notes), snare, clap (several short bursts and a tail), rim, hats, ride, crash (six square waves at odd distances per side plus a breathing band of noise), tom, conga, shaker, cowbell, tick, struck metal, impact, riser, güiro (a row of ticks that speeds up, ringing in a hollow body). Channels with the same `choke` number silence each other. |
| `fm` | Four sine operators in eight arrangements, worked at twice the rate and brought back, so the bent sines stay clean. |
| `pluck` | A string as a loop of delay with loss (plucked at a point, with stiffness), and bars as tones that ring down. |
| `organ` | Nine drawbars, key click, percussion, a turning speaker. |
| `choir` | Several singers through vowel filters, each with its own drift. |
| `sampler` | Keys, one shot or slices on the keys; cubic reading between the samples; loop with a crossfade, back and forth, reverse; a filter. Played far above its own pitch a file's highest overtones can fold back (no filtering for that yet). |

One hard hit of any drum model peaks a few dB under full scale with the fader at 0.

## Effects

Each effect was measured (`engine/tests/effects.rs`); the numbers are in "What was measured" below. Each slot of the mixer also has its own `mix` and on/off.

| Kind | What its knobs mean |
|---|---|
| `eq` | Band 1 is a low shelf, bands 2 to 4 are bells, band 5 is a high shelf, plus a low and a high cut (12 dB an octave). The curve is that of the well-known cookbook formulas (`dsp::biquad::Coefs`, `fx::eq::response`); the screens draw from the same. Inside it runs on state variable filters with the same curve, which stay calm when knobs move under a sounding note. |
| `filter` | Low pass 12 or 24, band pass, high pass, notch; it can move in time with the song or follow the level. |
| `comp` | Threshold, ratio, knee. It follows the peaks of the wave. **Attack** is the time in which 63 % of the reduction is reached, **release** the time in which 63 % of it is given back. With `listens` it hears another strip instead of its own sound. |
| `duck` | Dips on every beat of its choice, or whenever the strip it listens to sounds. |
| `reverb` | Eight delay lines that feed each other, with slowly drifting lengths and four smearing filters in front. `decay` is the time for 60 dB. |
| `delay` | Time in note values (1/32 to a bar, triplets and dotted), exactly on the frame the beat falls on; straight or from side to side. A change of time or tempo bends the pitch for a moment, like a tape. |
| `chorus`, `phaser` | Two moving copies a side; 4 to 12 phase stages. |
| `drive` | Soft, hard and fold are bent at four times the rate, so they make overtones but no false tones. Crush is left raw on purpose. |
| `gate` | Sixteen steps (`step1`..`step16`, each 0 to 1) counted from the start of the song. Open while the song stands. |
| `width` | Widens or narrows what differs between the sides; below `bassMono` that difference is taken out, so the bass sits in the middle; the middle is never filtered. |
| `tune` | The voice tuner. `key` 0 takes the key of the song (`Ctx::key`, twelve bits), 1 to 12 a root with `scale`. `speed` from natural (the note as a whole is moved, slides and vibrato stay) to robot (every moment is held on the note). `amount` how much of the way, `transpose` in semitones, `size` makes the mouth bigger or smaller and is 0 for "as it is". It makes its strip 30.8 ms late (1478 frames at 48 kHz: two periods of the lowest voice and a little); the other strips wait for it. What is not sung passes through unchanged. |
| `limiter` | Looks 2 ms ahead and rebuilds the wave between the samples (eight points for each sample), so the ceiling holds for what a player's converter makes of the file, not only for the samples. It makes its strip 2.5 ms late (120 frames at 48 kHz). |

## Export

- `render(project, bank, rate, range, only, tell)` plays into memory with the same engine. After the last tick it goes on until everything has rung out (a quarter of a second under −94 dB, at most 20 s). `only: Some(&[ids])` plays just these channels; `AUDIO_CLIPS` in that list keeps the playlist's sound files. `tell` hears the progress and stops the work by answering `false`.
- `export::wav`: 16 bit (with dither: a quiet fade does not turn into steps), 24 bit, 32 bit float.
- `export::flac`: 16 or 24 bit, without loss. Written by the engine itself (fixed predictors, Rice codes, the better of left/right and middle/side), a few percent larger than a specialised encoder's file.
- `export::flac_exact`: whole samples of 8 to 24 bit as they are, without dither or rounding: for the samples of a project.
- `export::stems`: one sound per channel that has notes, through its strip and the master, each as long as the song. Without effects on the master and with the guard at rest, they add up to the song.
- `export::game`: the games' file with the hole. See `docs/from-the-games.md`.

## What was measured

All on the development machine, a Ryzen 5 5500, at 48 kHz. Tests: `node tools/cargo.mjs "<name>" test -p vodkadaw-engine`.

**Speed** (`cargo run --release -p vodkadaw-engine --example bench`): a song of three minutes (96 bars at 128) with 24 channels, 12 strips and 22 effects, every instrument playing chords or lines, asked for 10 ms at a time as a sound card does.

Measured with `bench` (8 bars of that song, 15 s, the busy part, three runs; the fastest time of each buffer counts, because other programs were compiling on the machine) after the speed-ups below:

| | |
|---|---|
| Share of one core | **44.4 %** (the three runs alone: 47.8, 44.9, 51.0 %). The goal was a third: **not reached.** |
| One buffer of 10 ms | middle 44.5 %, 99 of 100 under 51.8 %, worst 56.7 % of its time |
| Buffers that came late | 0 by the engine's own cost; 8, 0 and 38 in the single runs, when another program took the core |
| Voices at once | 129 |
| `compile` and building the plan | 0.4 ms and 0.7 ms |

The whole three minutes before the speed-ups, one run on a busy machine: 45.7 %, 198 of 18000 buffers late. The whole song has not been run again since (`bench 96`, about five minutes).

What the parts cost alone (`bench units`, four notes struck twice a second, share of one core): kick 0.17, snare 0.26, clap 0.44, closed hat 0.41, ride 2.4, crash 2.2, `synth` 0.5 (8 voices), `fm` 3.9 (12 voices; 6.0 before), `pluck` 0.55, `organ` 1.3, `choir` 2.7; `limiter` 1.0, `reverb` 0.5, `drive` 0.37, `chorus` 0.19, `comp` 0.11, the rest under 0.1. What was done: `floor` and `fract` are calls into a library in a plain build, so every wave now uses `dsp::frac`; FM works out its pitch only while it slides and moves its envelopes once per frame. What is left to try: the cymbals (six squares each with their own correction), FM at twice the rate, and the 64-frame blocks of 24 channels with few voices each.

**Memory in the sound thread** (`tests/realtime.rs`): a counter watches every request for memory and every return while `fill` runs: through new plans with more and fewer channels and effects, knobs, live notes, seeks, loops, pattern mode, a file to listen to, stop and start. The count is 0.

**What a musician would notice** (`tests/music.rs`, `tests/sequencer.rs`, `tests/voices.rs`):

- A note starts on its frame, for every instrument, at 44.1, 48, 88.2, 96 and 192 kHz.
- A chord stops when its notes end; no note hangs after a new plan, a seek, a loop or stop.
- No click: the largest step between two neighbouring samples stays that of the tone itself through start, stop, seek, pause, loop turn, mute, a removed effect, a moved channel, a removed strip, a tempo change and a removed channel.
- The same project gives the same samples on every run. Live (in buffers of 1 to 4096 frames, mixed) and export are equal sample for sample.
- With every fader pushed 12 dB too far, nothing is above the ceiling and nothing is not a number.
- Two ways through the mixer, one with a limiter in it, arrive on the same frame.
- A saw, a square and a triangle at 1 to 3 kHz: everything that is not an overtone of the note is more than 66 dB below it. Seven detuned voices: no stretch of 50 ms falls under 45 % of the whole level, the sides are less than 0.6 alike, mono keeps more than 60 %.
- Every knob of every instrument and effect thrown from end to end on every block: no burst, no number that is no number.

**Effects** (`tests/effects.rs`):

| Effect | Measured |
|---|---|
| `eq` | Within 0.1 dB of the curve it shows, at eight pitches from 40 Hz to 15 kHz |
| `comp` | 12 dB over the threshold at 4:1 comes out 3 dB over (within 0.3 dB); 63 % of the way after the attack time and after the release time |
| `reverb` | Lasts what the knob says within 20 % (0.6, 2.2 and 5 s); no pitch stands more than 17 dB above the middle of the tail's spectrum (noise alone would show about 11) |
| `delay` | Repeats on frame 24000 and 48000 at a quarter note and 120; a dotted eighth at 97 on the nearest frame |
| `drive` | False tones for a 4.3 kHz tone pushed 24 dB: soft −72 dB (−19 dB without the detour over four times the rate); hard and fold below −45 dB |
| `limiter` | True peak (rebuilt from 96 samples at eight points) at or under the ceiling of −1 dB within 0.05 dB, for a tone that falls between the samples and for noise bursts on a bass pushed 12 dB; below the ceiling the sound passes untouched |
| `gate`, `width`, `filter` | Steps on the beat; mono stays mono and the bass leaves the sides (−18 dB two octaves below); 24 and 48 dB two octaves above the cutoff |

**Files** (`tests/export.rs`): wave files read back within one step (16 bit: a step and a half, dither included); FLAC read back by a reader written from the format's description, and by ffmpeg, gives every sample of the wave file; a tone a third of a 16-bit step high is still in the 16-bit file at its level.

**Pictures.** `cargo run -p vodkadaw-engine --example look -- out/look` writes every voice as a wave file; `python out/pictures.py picture.png a.wav b.wav ...` draws wave and spectrum; `node out/game_render.mjs` does the same for the games' own voices. Nothing of this plays a sound.

## What is weak

- The hats are thinner than the games' own: fewer overtones in the top band. The other drums compare well in the pictures.
- The sampler does not filter before reading a file far above its pitch.
- The master's guard is not a limiter (see above). A new project should carry a `limiter` on its master.
- The organ ignores a note's own pan.
- An effect's tail is lost when its strip is removed while it rings (it fades in 5 ms).
- FLAC files are a few percent larger than from a specialised encoder.
- Speed: 44 % of one core for the song of the goal, not the third that was asked. It was measured on one machine with other work running beside it.
- A chord of plucked strings peaks much higher than one string (the pushes add up): one note at velocity 0.8 peaks at −11 dB, four at once near −1 dB.
