# VodkaDaw for Claude Code

Make music in [VodkaDaw](../README.md) by talking to Claude.

```
/vodka make a dark 140 garage beat, 90 seconds, with a break in the middle
/vodka add a counter melody in the second drop
/vodka-mix the kick has no punch
```

## What it needs

VodkaDaw, installed (`VodkaDaw-Setup.exe` from the [releases page](https://github.com/Ank-Done/VodkaDaw/releases)). The plugin starts the program's own tool server
(`VodkaDaw.exe --mcp`), so the tools always fit the version you have. Node 18 or newer runs the small launcher;
Claude Code brings it.

## Install

```
/plugin marketplace add Ank-Done/VodkaDaw
/plugin install vodkadaw@vodkadaw
```

Built VodkaDaw from source instead of installing it? Set the environment variable `VODKADAW_PROGRAM` to the full
path of your `VodkaDaw.exe` (for example `app/src-tauri/target/release/VodkaDaw.exe`), and the plugin starts that one.

## How it works

- With VodkaDaw **open**, Claude works on the song in the window. You see each change as it is made, each order is
  one step of undo (Ctrl+Z), and nothing plays until you press play. The button "Claude" at the bottom of the
  window switches the link off and on.
- With VodkaDaw **closed**, Claude works on a `.vodka` project file and tells you where it saved it.

Claude cannot hear. It measures instead (`vodka_listen`): loudness, peaks, the balance of lows and highs, whether
kick and bass get in each other's way, where the hits fall. The skill in `skills/vodkadaw` teaches it to work in
rounds: write, measure, fix.

## What is in the folder

- `.mcp.json` and `server/launch.mjs`: find VodkaDaw and start its server. If VodkaDaw is in an unusual place, set
  the environment variable `VODKADAW_PROGRAM` to the full path of `VodkaDaw.exe`.
- `skills/vodkadaw/SKILL.md`: how to compose and mix in VodkaDaw.
- `commands/vodka.md`, `commands/vodka-mix.md`: the two commands.

MIT licence.
