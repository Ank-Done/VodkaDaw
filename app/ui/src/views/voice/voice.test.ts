// The arithmetic of tuning by hand. The engine gives back a note that is "as sung" sample for sample, so every
// operation here must leave alone what it was not asked to change, and must say "nothing" when nothing was done.
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import type { Key, TuneNote } from '../../model'
import { typedNumber } from '../../look/typed'
import { checkTune } from '../../model/check'
import { type Found, asSung, centreOf, centsOff, fixAll, join, midiOf, moveTime, moveTone, nearest, notesOf, placed, reset, setEnd, setGain, setKeep, setStart, shown, split, toKeep, toKey, untouched } from './ops'

const RATE = 48_000
const found: Found[] = [{ s: 0, e: 24_000, midi: 56.7 }, { s: 24_000, e: 48_000, midi: 60.2 }, { s: 60_000, e: 96_000, midi: 62.5 }]
const cMajor: Key = { root: 0, scale: 'major' }
const all = new Set([0, 1, 2])

describe('the notes of a recording', () => {
  it('a clip that was only looked at keeps nothing', () => {
    const notes = notesOf(undefined, found)
    expect(notes.every(untouched)).toBe(true)
    expect(toKeep(notes, found)).toBeUndefined()
  })
  it('one moved note makes the whole list be kept, the others as sung', () => {
    const kept = toKeep(moveTone(notesOf(undefined, found), new Set([1]), 2), found)!
    expect(kept).toHaveLength(3)
    expect(kept.map(untouched)).toEqual([true, false, true])
    expect(kept[1]).toEqual({ s: 24_000, e: 48_000, at: 24_000, len: 24_000, was: 60.2, pitch: 62.2 })
    // What is kept is read back by the check of a project file without a change
    expect(checkTune(JSON.parse(JSON.stringify(kept)))).toEqual(kept)
  })
  it('moving a note back by hand leaves nothing behind', () => {
    const there = moveTone(notesOf(undefined, found), new Set([1]), 2)
    expect(toKeep(moveTone(there, new Set([1]), -2), found)).toBeUndefined()
  })
  it('a note is never moved further than an octave from where it was sung', () => {
    expect(moveTone(notesOf(undefined, found), new Set([0]), 30)[0]!.pitch).toBeCloseTo(68.7)
  })
})

describe('onto the key', () => {
  it('finds the nearest note of the key, the lower one of two that are equally near', () => {
    expect(nearest(60.2, cMajor)).toBe(60)
    expect(nearest(61.4, cMajor)).toBe(62) // C sharp is not in C major: D is nearer than C
    expect(nearest(61, cMajor)).toBe(60)
    expect(nearest(56.7, cMajor)).toBe(57)
    expect(nearest(56.7, null)).toBe(57)
    expect(nearest(58.2, { root: 9, scale: 'pentatonicMinor' })).toBe(57)
  })
  it('puts the chosen notes on it and leaves the others', () => {
    const notes = toKey(notesOf(undefined, found), new Set([0, 2]), cMajor)
    expect(notes.map(n => n.pitch)).toEqual([57, 60.2, 62])
  })
  it('fix all moves every note by one share of its way, and 0 gives the recording back', () => {
    const half = fixAll(notesOf(undefined, found), cMajor, 0.5)
    expect(half.map(n => +n.pitch.toFixed(2))).toEqual([56.85, 60.1, 62.25])
    expect(toKeep(fixAll(half, cMajor, 0), found)).toBeUndefined()
    const flat = fixAll(notesOf(undefined, found), cMajor, 1, 1)
    expect(flat.map(n => [n.pitch, n.keep])).toEqual([[57, 0], [60, 0], [62, 0]])
  })
})

describe('earlier, later, longer, shorter', () => {
  const notes = notesOf(undefined, found)
  it('a note moves only as far as its neighbours leave room', () => {
    expect(moveTime(notes, 2, 50_000, 120_000)[2]!.at).toBe(50_000)
    expect(moveTime(notes, 2, 10_000, 120_000)[2]!.at).toBe(48_000)
    expect(moveTime(notes, 2, 500_000, 120_000)[2]!.at).toBe(84_000)
    // No room at all: it stays
    expect(moveTime(notes, 0, 9_000, 120_000)[0]!.at).toBe(0)
  })
  it('the start moves and the end stays; the end moves and the start stays', () => {
    const early = setStart(notes, 2, 54_000, 120_000)[2]!
    expect([early.at, early.at + early.len]).toEqual([54_000, 96_000])
    const long = setEnd(notes, 2, 110_000, 120_000)[2]!
    expect([long.at, long.len]).toEqual([60_000, 50_000])
  })
  it('never more than twice as long, never less than half, never into a neighbour', () => {
    expect(setEnd(notes, 2, 900_000, 400_000)[2]!.len).toBe(72_000)
    expect(setEnd(notes, 2, 61_000, 120_000)[2]!.len).toBe(18_000)
    expect(setStart(notes, 2, 0, 120_000)[2]!.at).toBe(48_000)
    expect(setEnd(notes, 0, 40_000, 120_000)[0]!.len).toBe(24_000)
  })
})

describe('vibrato and level', () => {
  it('a straightened note draws its line in around its centre', () => {
    const [n] = setKeep(notesOf(undefined, found), new Set([0]), 0.25) as [TuneNote]
    expect(shown(n, 57.5)).toBeCloseTo(56.7 + 0.25 * 0.8)
    expect(shown({ ...n, pitch: 57 }, 57.5)).toBeCloseTo(57.2)
  })
  it('level is kept within what a voice bears, and 0 dB is not written', () => {
    expect(toKeep(setGain(notesOf(undefined, found), all, -90), found)![0]!.gainDb).toBe(-24)
    expect(toKeep(setGain(setGain(notesOf(undefined, found), all, -6), all, 0), found)).toBeUndefined()
  })
  it('as sung again takes everything back but the cuts', () => {
    const cut = split(setGain(moveTone(notesOf(undefined, found), all, 1), all, 3), 2, 78_000, RATE)!
    const back = reset(cut, new Set([0, 1, 2, 3]))
    expect(back.every(untouched)).toBe(true)
    expect(toKeep(back, found)).toHaveLength(4)
  })
})

describe('cut in two, made one', () => {
  const hz = new Float32Array(200)
  // The recording's pitch, a hundred times a second: the third note is sung at 62.5 and slides up to 64.5 half way
  for (let k = 125; k < 200; k++) hz[k] = 440 * 2 ** (((k < 162 ? 62.5 : 64.5) - 69) / 12)
  const centre = (s: number, e: number) => centreOf(hz, 480, s, e)
  it('a cut changes nothing that is heard, and gives each half the tone it was sung at', () => {
    const moved = moveTone(notesOf(undefined, found), new Set([2]), 1)
    const two = split(moved, 2, 78_000, RATE, centre)!
    expect(two).toHaveLength(4)
    const [a, b] = [two[2]!, two[3]!]
    expect([a.s, a.e, a.at, a.len, b.s, b.e, b.at, b.len]).toEqual([60_000, 78_000, 60_000, 18_000, 78_000, 96_000, 78_000, 18_000])
    expect([a.was, b.was].map(v => +v.toFixed(2))).toEqual([62.5, 64.5])
    // Both keep the semitone the whole was moved by: the same sound as before the cut
    expect([a.pitch - a.was, b.pitch - b.was].map(v => +v.toFixed(3))).toEqual([1, 1])
  })
  it('a cut of a stretched note falls on the same place of the recording as on the screen', () => {
    const long = setEnd(notesOf(undefined, found), 2, 132_000, 200_000)
    const two = split(long, 2, 96_000, RATE)!
    expect([two[2]!.e, two[2]!.len, two[3]!.len]).toEqual([78_000, 36_000, 36_000])
    expect(placed(long[2]!, 78_000)).toBe(96_000)
  })
  it('no cut leaves a piece too short to be a note', () => {
    expect(split(notesOf(undefined, found), 2, 60_500, RATE)).toBeNull()
    expect(split(notesOf(undefined, found), 2, 95_900, RATE)).toBeNull()
    expect(split(notesOf(undefined, found), 9, 0, RATE)).toBeNull()
  })
  it('two notes made one take what lies between them along, and the average of their moves', () => {
    const moved = moveTone(notesOf(undefined, found), new Set([1]), 3)
    const one = join(moved, 1)!
    expect(one).toHaveLength(2)
    const n = one[1]!
    expect([n.s, n.e, n.at, n.len]).toEqual([24_000, 96_000, 24_000, 72_000])
    // 24000 frames moved by 3 and 36000 by 0: by 1.2 on average
    expect(n.pitch - n.was).toBeCloseTo(1.2)
    expect(join(moved, 2)).toBeNull()
  })
  it('cut and joined again is the note as it was', () => {
    const two = split(notesOf(undefined, found), 0, 10_000, RATE)!
    expect(toKeep(join(two, 0)!, found)).toBeUndefined()
  })
})

describe('reading a tone', () => {
  it('names how far a tone is from its note', () => {
    expect(centsOff(midiOf(440))).toBe(0)
    expect(centsOff(midiOf(446))).toBe(23)
    expect(centsOff(59.7)).toBe(-30)
  })
  it('the tone of a stretch is the middle of what was sung there, and nothing where nothing was', () => {
    const hz = new Float32Array([0, 0, 220, 220, 233, 220, 0])
    expect(centreOf(hz, 480, 0, 3360)).toBeCloseTo(57)
    expect(centreOf(hz, 480, 0, 900)).toBeNull()
  })
  it('a list from a file is read with care: a broken note is dropped, the rest stays', () => {
    const read = checkTune([asSung(found[0]!), { s: 5, e: 5, at: 0, len: 10, was: 60, pitch: 60 }, { s: 0, e: 10, at: 0, len: 10, was: 'x', pitch: 60 }, { s: 10.4, e: 99.6, at: 3, len: 80, was: 60, pitch: 300 }, { s: 30_000, e: 30_010, at: 30_000, len: 10, was: 60, pitch: 61, keep: 7, gainDb: -99 }])
    expect(read).toEqual([asSung(found[0]!), { s: 30_000, e: 30_010, at: 30_000, len: 10, was: 60, pitch: 61, gainDb: -24 }])
    expect(checkTune('no list')).toEqual([])
  })
})

describe('notes from a file that make no sense', () => {
  const good: TuneNote = { s: 48_000, e: 96_000, at: 48_000, len: 48_000, was: 57, pitch: 58 }
  it('one that would cost the engine hours is dropped, the good one beside it stays', () => {
    const bad = [
      // Ten minutes long, a whole day long: more than twice what was sung
      { s: 0, e: 24_000, at: 0, len: 28_800_000, was: 57, pitch: 58 },
      { s: 0, e: 24_000, at: 0, len: 4_000_000_000, was: 57, pitch: 58 },
      // Less than half
      { s: 0, e: 24_000, at: 0, len: 6000, was: 57, pitch: 58 },
      // More than two octaves away
      { s: 0, e: 24_000, at: 0, len: 24_000, was: 40, pitch: 90 },
    ]
    for (const one of bad) expect(checkTune([one, good], 192_000)).toEqual([good])
  })
  it('one outside the recording is dropped when the length of the recording is known', () => {
    const past = { s: 100_000, e: 400_000, at: 100_000, len: 300_000, was: 57, pitch: 58 }
    const moved = { s: 120_000, e: 144_000, at: 190_000, len: 24_000, was: 57, pitch: 58 }
    expect(checkTune([past, good, moved], 192_000)).toEqual([good])
    expect(checkTune([good, moved])).toEqual([good, moved])
  })
  it('of two that share a place in the song or a piece of the recording the first stays', () => {
    const over = { s: 100_000, e: 130_000, at: 70_000, len: 30_000, was: 57, pitch: 58 }
    const same = { s: 60_000, e: 120_000, at: 100_000, len: 60_000, was: 57, pitch: 58 }
    expect(checkTune([good, over, same], 192_000)).toEqual([good])
    expect(checkTune(Array.from({ length: 1000 }, () => good), 192_000)).toEqual([good])
    // What the editor makes is never touched: notes side by side, cut and stretched within its own limits
    const made = toKeep(setEnd(moveTone(notesOf(undefined, found), new Set([1]), 2), 2, 150_000, 200_000), found)!
    expect(checkTune(JSON.parse(JSON.stringify(made)), 200_000)).toEqual(made)
  })
})

describe('a number that was typed', () => {
  it('a field that goes below zero takes a negative number and zero', () => {
    expect(typedNumber('-20', -300, 300)).toBe(-20)
    expect(typedNumber(' \u221235 ', -300, 300)).toBe(-35)
    expect(typedNumber('0', -300, 300)).toBe(0)
    expect(typedNumber('-6,5', -24, 12)).toBe(-6.5)
    expect(typedNumber('-999', -24, 12)).toBe(-24)
    expect(typedNumber('99', -24, 12)).toBe(12)
  })
  it('nothing typed, or no number, changes nothing', () => {
    expect(typedNumber('', -300, 300)).toBeNull()
    expect(typedNumber('  ', -300, 300)).toBeNull()
    expect(typedNumber('fast', -300, 300)).toBeNull()
    expect(typedNumber('-', -300, 300)).toBeNull()
  })
  it('a field that has no zero in it (a tempo) still refuses zero and below', () => {
    expect(typedNumber('0', 40, 300)).toBeNull()
    expect(typedNumber('-120', 40, 300)).toBeNull()
    expect(typedNumber('128,5', 40, 300)).toBe(128.5)
    expect(typedNumber('20', 40, 300)).toBe(40)
  })
})

/** A source of chance that gives the same numbers every time: a failure can be run again. */
function chance(seed: number): () => number {
  let a = seed >>> 0
  return () => {
    a = (a + 0x6d2b79f5) >>> 0
    let t = a
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

describe('whatever a hand does, the notes stay notes', () => {
  it('joined notes that lie far apart, or close together, are still a note the engine plays', () => {
    const notes = notesOf(undefined, found)
    // The third note is pushed to the very end of a long recording: with what lies between, the two would be
    // one note of more than twice the length it was sung in.
    const apart = moveTime(notes, 2, 900_000, 1_000_000)
    for (const made of [join(apart, 1), join(setEnd(setStart(notes, 1, 36_000, 96_000), 2, 78_000, 96_000), 1)]) {
      if (made === null) continue
      expect(checkTune(toKeep(made, found), 1_000_000)).toEqual(toKeep(made, found))
    }
    // Two that can be one are made one, as before.
    expect(join(notes, 0)).not.toBeNull()
  })
  it('"as sung" does not put a note onto the place where another one lies now', () => {
    // The second note was sung from 24 000 to 48 000. It is moved later, and the first one stretched into its place.
    let notes = moveTime(notesOf(undefined, found), 1, 36_000, 96_000)
    notes = setEnd(notes, 0, 40_000, 96_000)
    const back = reset(notes, new Set([1]))
    expect(back[1]!.at).toBeGreaterThanOrEqual(back[0]!.at + back[0]!.len)
    expect(back[1]!.pitch).toBe(back[1]!.was)
    expect(checkTune(toKeep(back, found), 96_000)).toEqual(toKeep(back, found))
    // With room, it is exactly as sung again.
    const free = reset(moveTone(moveTime(notesOf(undefined, found), 2, 58_000, 96_000), new Set([2]), 3), new Set([2]))
    expect(free.every(untouched)).toBe(true)
  })
  it('thousands of editing runs: every result is read back by the check of a project file without a change', () => {
    const next = chance(20_261_231)
    const whole = (to: number) => Math.floor(next() * to)
    const keys: (Key | null)[] = [null, cMajor, { root: 9, scale: 'minor' }]
    let checked = 0
    for (let run = 0; run < 3000; run++) {
      // A recording with some sung notes in it, with and without room between them.
      const sung: Found[] = []
      let from = whole(4000)
      for (let k = 2 + whole(7); k > 0; k--) {
        const len = 1920 + whole(30_000)
        sung.push({ s: from, e: from + len, midi: 40 + next() * 45 })
        from += len + (next() < 0.4 ? 0 : whole(20_000))
      }
      const frames = from + whole(50_000)
      const centre = (s: number, e: number) => (next() < 0.3 ? null : 36 + ((s + e) % 60))
      let notes = notesOf(undefined, sung)
      for (let step = 0; step < 30; step++) {
        const i = whole(notes.length)
        const some = new Set(notes.map((_, k) => k).filter(() => next() < 0.5))
        const n = notes[i]!
        const anywhere = whole(frames + 20_000) - 10_000 + next()
        const did = [
          () => moveTone(notes, some, (next() - 0.5) * 40),
          () => toKey(notes, some, keys[whole(3)]!, next()),
          () => fixAll(notes, keys[whole(3)]!, next() * 1.4 - 0.2, next() * 1.4 - 0.2),
          () => setKeep(notes, some, next() * 1.4 - 0.2),
          () => setGain(notes, some, (next() - 0.5) * 80),
          () => moveTime(notes, i, anywhere, frames),
          () => setStart(notes, i, anywhere, frames),
          () => setEnd(notes, i, anywhere, frames),
          () => split(notes, i, n.at + next() * n.len, RATE, next() < 0.5 ? centre : undefined) ?? notes,
          () => join(notes, i) ?? notes,
          () => reset(notes, some),
        ][whole(11)]!()
        notes = did
        // Nothing is kept with the clip while every note is as sung.
        const kept = toKeep(notes, sung)
        if (!kept) continue
        const read = checkTune(kept, frames)
        if (read.length !== kept.length || JSON.stringify(read) !== JSON.stringify(kept)) {
          throw new Error(`run ${run}, step ${step}: the check of a file reads ${JSON.stringify(read)} where the editor kept ${JSON.stringify(kept)}`)
        }
        checked++
      }
    }
    expect(checked).toBeGreaterThan(80_000)
  })
})

/**
 * The engine has a check of its own (`psola::sane`), and the two must drop the same notes: one that the page keeps
 * and the engine drops is a note on the screen that is not heard. Both read the same lists from one file. This test
 * makes the lists and says which notes the page keeps; the engine's test (engine/tests/voice_review.rs) reads the
 * file and must keep the same ones. `UPDATE_TUNE_CASES=1` writes the file anew after a change that is meant.
 */
describe('the page and the engine drop the same notes', () => {
  it('on lists from anywhere, good and bad', () => {
    const next = chance(4_711)
    const whole = (to: number) => Math.floor(next() * to)
    const cases: { frames: number; notes: TuneNote[]; kept: number[] }[] = []
    for (let k = 0; k < 250; k++) {
      const frames = 1000 + whole(200_000)
      const notes: TuneNote[] = []
      let from = 0
      for (let i = whole(10); i >= 0; i--) {
        // Mostly a note as an editor leaves it, sometimes one from nowhere.
        const own = 1 + whole(20_000), wild = next() < 0.3
        const s = wild ? whole(frames + 5000) : from + whole(3000)
        const e = wild && next() < 0.2 ? s - whole(3) : s + own
        const len = next() < 0.6 ? Math.max(0, e - s) : [0, 1, own >> 1, (own >> 1) - 2, own * 2 + 2, own * 2 + 3, whole(own * 3), 3_000_000_000][whole(8)]!
        const at = next() < 0.6 ? Math.max(0, s) : whole(frames + 2000)
        // Halves are the same number in the page's arithmetic and in the engine's.
        const was = (wild ? whole(300) - 20 : 80 + whole(100)) / 2
        const pitch = was + [0, 0, 1, -3.5, 12, 24, 24.5, -24, -25, 60][whole(10)]!
        notes.push({ s: Math.max(0, s), e: Math.max(0, e), at, len, was, pitch, ...(next() < 0.2 ? { keep: whole(5) / 4 } : {}), ...(next() < 0.2 ? { gainDb: whole(40) - 26 } : {}) })
        from = Math.max(0, e)
      }
      const read = checkTune(notes, frames)
      // Which of them stayed: a note that stays is not changed in its place, its length or its tones.
      const same = (a: TuneNote, b: TuneNote) => a.s === b.s && a.e === b.e && a.at === b.at && a.len === b.len && a.was === b.was && a.pitch === b.pitch
      const kept: number[] = []
      let j = 0
      notes.forEach((n, i) => { if (j < read.length && same(n, read[j]!)) { kept.push(i); j++ } })
      expect(j).toBe(read.length)
      cases.push({ frames, notes, kept })
    }
    const dropped = cases.filter(c => c.kept.length < c.notes.length).length, several = cases.filter(c => c.kept.length > 1).length
    expect([dropped > 60, several > 60], `${dropped} lists lose a note, ${several} keep more than one`).toEqual([true, true])
    // The tests of the page run in app/ui.
    const file = '../../engine/tests/data/tune_cases.json'
    const text = `${JSON.stringify(cases)}\n`
    if (process.env.UPDATE_TUNE_CASES || !existsSync(file)) writeFileSync(file, text)
    expect(readFileSync(file, 'utf8') === text, 'engine/tests/data/tune_cases.json is not what the page checks now: run with UPDATE_TUNE_CASES=1, then the engine tests').toBe(true)
  })
})
