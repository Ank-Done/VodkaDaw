---
description: Mix the song that is open in VodkaDaw: levels, room for kick and bass, loudness, no clipping
argument-hint: [what to pay attention to]
---

Mix the person's song in VodkaDaw. What they asked for in particular: **$ARGUMENTS** (nothing: a full mix pass).

Follow the mixing part of the `vodkadaw` skill:

1. `vodka_session` (action `live`; a project file with `open` if the program is not running), then `vodka_look`
   with what `song` and what `mixer`.
2. `vodka_listen` on the whole song. Write down its numbers: these are "before".
3. Fix in this order, one thing at a time, and listen again after each: clipping and levels; kick against bass;
   mud (250 to 500 Hz) and harshness (2 to 6 kHz); space (one shared reverb strip with sends, not a reverb on
   every channel); width; and last the loudness, with a limiter at the end of the Master.
4. Do not change notes, sounds or the arrangement: a mix pass leaves the music as the person wrote it. If something
   cannot be fixed in the mixer, say so and say what would fix it.
5. Report before and after in a small table (LUFS, true peak, the six bands, kick and bass), and what you did in a
   few lines. Each order is one Ctrl+Z for the person.
