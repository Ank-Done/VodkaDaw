# Claude's tools

VodkaDaw can be played by Claude. This says how the parts fit, what the link allows, and how to try it.

## The parts

- **`app/mcp`** (`vodkadaw-mcp`): a server for the Model Context Protocol over standard input and output. Its tools
  are functions on a `Project` of the real model (`engine/src/model.rs`); it renders with the real engine and reads
  and writes project files with the program's own code. There is no second copy of the rules.
- **The window program carries the same server**: `VodkaDaw.exe --mcp` opens no window and no sound card and
  serves the tools. So the tools always fit the installed version.
- **`app/desk/src/link.rs`**: the door through which the server reaches the open program.
- **`app/src-tauri/src/link.rs`** and **`app/ui/src/store/claude.ts`**: what a request means. The song lives in the
  screens (plan.md, "The screens own the project"), so the page answers: it gives its project, and it takes a
  changed one as one step of its own undo.
- **`claude-plugin/`**: the plugin for Claude Code. `server/launch.mjs` finds the installed program (or one built
  from this source) and starts it with `--mcp`; when there is none, it answers with one tool that says so.

## Two places to work

| | On a file | Live |
|---|---|---|
| Start | `vodka_session` `new` or `open` | `vodka_session` `live` |
| The song is | in the server's memory; `save` writes the `.vodka` file | in the window; the person sees each change |
| Undo | `vodka_session` `undo`, the server's own steps | one step of the window's undo for each order, labelled "Claude: ..."; Ctrl+Z for the person. Claude's `undo` takes back only a step of its own |
| Sound | rendered by the server | rendered by the server from a copy the program writes (`<data>/link/heard.vodka`); the speakers stay silent |

Nothing plays through the speakers in either: only the person presses play.

A change in live mode goes: the server asks for the project and its revision, makes the change, hands the whole
project back with the revision it read. If the person changed something in between (or has a knob in hand), the
page refuses with `changed` and the server does its order again on what is there now. Nothing of the person's is
written over.

## What the link may do, and who may use it

- It listens on `127.0.0.1` only, on a port the system picks at each start.
- Whoever connects must send, as the first line, a secret of 256 random bits that the program wrote to
  `link.json` in its data folder (`%APPDATA%\app.vodkadaw.studio`). Other users of the computer cannot read that
  folder; on macOS and Linux the file itself is readable by its owner only. A web page cannot read files, and a
  browser that is sent to the port speaks HTTP, which is no greeting: it is hung up on without an answer. There is
  no HTTP, so no origin is ever accepted.
- The whole greeting has three seconds. At most eight connections that have not said the secret wait at once;
  more are hung up on. A line of more than 32 MB ends the talk.
- The file goes when the program closes.
- A request can: read the project, replace it (one undo step), take back Claude's last step, start a new song or
  open a project file (refused while the open song has unsaved changes), save the project (only ever to a file
  with the project ending), and ask for a copy of the song to listen to. It cannot play sound, export, change
  settings, read other files, or run anything.
- **The switch**: the button "Claude" in the status bar. On by default. Off: every request is refused with a
  sentence that says so; Claude is told not to look for another way. The program starts with the link shut and
  opens it only when its window has said that the switch is on, so a link that was switched off is never on. The button shows "Claude is working" while
  requests arrive.

## Files

One set of rules for both ways (`app/desk/src/files/target.rs`), applied to every path a tool is given: for
saving and opening a project, for sound files, stems, the file for the games and the picture.

- A path is a full path on a disk of this computer. Other computers and devices (`\\server\share`, `//server`,
  `\\?\`, `\\.\`), `..`, the names of Windows devices (`NUL`, `CON`, `COM1` ...), a colon after the drive and
  names that end in a dot or a space are refused.
- A file that is already there is not replaced. The exceptions: the session's own project file, a file the
  session wrote itself, and `overwrite: true`, which Claude sends only when the person asked for it.
- In the window, the page may touch a file that Claude named only for that one request.

## The tools

Eleven, at the level of a musician. Each failure is a sentence that says what to do instead.

`vodka_session`, `vodka_look`, `vodka_song`, `vodka_instrument`, `vodka_write`, `vodka_theory`, `vodka_arrange`,
`vodka_mix`, `vodka_automate`, `vodka_listen`, `vodka_render`. Their descriptions are in `app/mcp/src/tools.rs` and
are what Claude reads.

Notes are written as text (`app/mcp/src/notation.rs`): steps for drums (`x---x---x---x---`), tokens for melody
(`C5:1/4 E5 G5 | [Am7]:1`). What `vodka_look` shows of a pattern is the same text, so it can be changed and
written back. C5 is middle C, as in the piano roll.

`vodka_listen` measures instead of hearing (`app/mcp/src/listen/`): loudness after ITU-R BS.1770 (integrated,
loudest three seconds, range), sample and true peak, clipped samples, stereo correlation, the share of six
frequency bands, hits against the swung sixteenth grid, loudness by section, and how much the bass covers the
kick below 120 Hz (the kick alone against kick and bass together, through the real mixer, so a ducker counts).
`picture` writes a spectrogram as a PNG.

## Trying it

```
node tools/cargo.mjs me test -p vodkadaw-mcp                 # the tools on a file, a song from nothing
node tools/claude/song.mjs file out/proof                    # a 90 second song through the real protocol
node tools/cargo.mjs me --in app/src-tauri build --features rehearse
node tools/claude/song.mjs live out/proof-live               # the same against the window, out of sight and silent
```

The live run starts the rehearsal build with `VODKADAW_REHEARSE=link` (release.md): the window lies outside every
screen, the program is silent and keeps everything in the folder given. It writes the song, measures it, takes a
picture of the window, undoes a step, and closes the program in order.
