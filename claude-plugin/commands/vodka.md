---
description: Give VodkaDaw an order in your own words, like "make a dark 140 garage beat"
argument-hint: <what to make or change>
---

The person wants this done in VodkaDaw, their music studio: **$ARGUMENTS**

Follow the `vodkadaw` skill. In short:

1. Call `vodka_session` with action `live`. If VodkaDaw is open, work on the song in its window: the person watches
   and can undo each of your orders with Ctrl+Z. If it is not open, say so in one line and work on a project file
   instead (action `new`, and `save` at the end to a path in their Music folder that you tell them).
2. Call `vodka_look` (what: `song`) before changing anything. If the song already has music in it, the order is
   about that music: add to it or change it, never start over unless the order says so.
3. Do the order with the tools. Write short patterns, arrange them into a form that changes every 4 or 8 bars,
   route channels to strips.
4. Call `vodka_listen` and act on what it says, until loudness, peaks, balance and the kick and bass are healthy.
5. Tell the person in a few plain sentences what you made and what they will hear. You cannot play it: they press
   play. Do not paste the notation back at them.

If the order is empty, ask what they would like to make.
