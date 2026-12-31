# packs

The recorded instruments of VodkaDaw lie here: one folder for each instrument with a `pack.json` and its
recordings, sorted by family (`strings/violin/pack.json`), a `presets.json` with ready-made sounds, `CREDITS.md`
and the licence texts in `licences/`. `docs/packs.md` describes the format.

The recordings are too big for the repository (about 70 MB), so this folder holds only this note there.
`node tools/packs.mjs` fills it from `out/packs`, where the packs are made; `node tools/installer.mjs` does the
same before it builds, and stops with a clear sentence when there are none. The program runs without packs: the
recorded instruments are then simply not on their shelves.
