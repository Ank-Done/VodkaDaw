# The sung voice

VodkaDaw does not sing itself. A line of notes with words is handed to a program of somebody else, which writes a
sound file; that file becomes an ordinary audio clip of the song. This page says which program, what was checked
before it was used, what its voice asks for, and how the pieces fit.

## What is used

- **The program**: OpenUtau, in the build of chiakich (`https://github.com/chiakich/OpenUtau-chiaki`), version 1.4.0,
  MIT licence. Unlike the stock program it has `OpenUtau.Cli.exe`, which makes a score and renders it without a window.
- **The voice**: CHiAKi v1.8.3 (DiffSinger), which comes inside that build. It sings Japanese, English, Chinese and,
  as a language it is still "practising" in its maker's words, Spanish.
- **Neither is in our installer or our repository.** The person brings them: with one button in the view, or by
  pointing at a folder where they already have them. The voice's terms forbid passing the voice files on alone, and
  they are 0.6 GB.

## What the voice asks (its terms, 28 December 2026)

The terms are in the voice's folder (`terms.txt`) and at `https://chiaki.ch/en/character/chiaki#chiaki-terms`; by
downloading or using the voice a person accepts them. In short:

- Allowed: songs and other works, also sold ones, on any subject; building the voice into games and programs.
- Asked: a credit in any wording, for example `Vocal: CHiAKi (DiffSinger)`. A work that builds the voice in shows the
  credit and the voice's version and links to the terms. The view shows that line with a Copy button and the terms.
- Not allowed: passing the voice off as oneself or as a real person, harming people with it, changing its model files,
  moving it to other engines, giving or selling the voice files on their own, claiming it.
- Its picture is by another artist and is not used by us.
- Its vocoder is Apache-2.0; the files `dsvocoder/LICENSE` and `dsvocoder/NOTICE.txt` stay beside it, untouched.

## What was checked before building on it (31 December 2026)

- The release was made by the repository's own build workflow; the archive's SHA-256 is the one in
  `app/desk/src/sing/fetch.rs`. Windows Defender found nothing in the unpacked folder.
- The source of the command line program at the tag was read: a one-shot `ustx` or `render` opens no network
  connection, starts no updater, sends nothing. It writes its cache where it is told (`--cache-dir`), and an empty data
  folder beside itself. Its other modes (`serve`, `send`, `mcp`) open sockets; we never use them. Its window program and
  `Update.exe` are never started by us.
- Three lines of about ten seconds (Spanish, English, Japanese; 16 notes each, at 100) were rendered on an ordinary
  desktop: 15 to 17 seconds each, 1.7 GB of memory at the peak, on the processor alone. Measured on the sound: every
  note within 36 cents of the written one (11 on average); vowels with the resonances of their kind; hissing consonants
  where they belong; no clipping; silence before the first note. **Nobody has listened to it**: whether it sounds
  good, and whether the Spanish is easy to understand, a person has to judge.
- The upstream project tests its Windows build only as far as starting up, and is developed on a Mac.

## How it works

- `app/desk/src/sing/`: `mod.rs` finds the program (the folder the person chose, our own download, the usual places),
  lists its voices with credit and terms, and runs it: straight as a program, never through a shell, without a window,
  with arguments fixed in the code, in a work folder under our data folder that is removed afterwards. `score.rs`
  turns notes and syllables into the program's score. `fetch.rs` downloads (with the `curl.exe` of Windows, https
  only), checks the sum, unpacks into `<data>/singer/app`. `sha.rs` is SHA-256.
- Commands: `singer_status`, `singer_choose`, `sing`, `sing_stop`, `singer_fetch`, `singer_fetch_stop`; one event,
  `singer`, with the step and the share of a run or of a download.
- The project keeps the lines in `sung` (model.rs, model.ts): notes with a syllable each, the words as typed, language,
  voice, three controls, where the line starts, and the clip it was last sung into. A file without lines has no `sung`.
- The score has one bar of lead-in, since a voice breathes and starts consonants before the beat. The clip is put so
  that the line's first note lands on its place; it starts that bar earlier when there is room.
- Spanish has two entries in the list. "Latin America" (`es`, the default) respells words on their way to the
  program, never on screen: `c` before e and i, and `z`, become `s`, and `ll` becomes `y`, because the program reads
  the sounds off the spelling in the way of Spain. "Spain" (`es-ES`) sends them as written. Checked by the sounds
  that come out: "canción luz calle" gives `k a n s y o n · l u s · k a y e` against `k a n T y o n · l u T · k a jh e`.
- A line remembers the tempo it was sung at (`sungBpm`). When the song's tempo is another and the clip is still
  there, the view says so at the line and offers "Sing again".
- A syllable that ends in `-` means its word goes on with the next note; `-` alone holds the syllable before; an
  empty note is sung as "la". Spanish is split by its spelling rules, English by a guess from the spelling, Japanese
  one kana a note (`app/ui/src/views/singer/words.ts`).

## What it does not do

- One voice, three languages. Other voices that lie in the program's `Singers` folder are listed, but only this one
  was tried.
- The clip is a recording at the tempo it was sung at. After a tempo change the line has to be sung again; the view says so.
- No pitch curves by hand, no phoneme editing, no graphics card: the same line always gives the same sound on one
  computer, which is what a project file needs.
