// What a hand can do to the sung notes of a recording: higher, lower, onto the key, earlier, later, longer, shorter,
// straighter, louder, cut in two, made one. All of it is arithmetic on a list; the recording is never touched, and
// the engine works the list into the sound.
import type { Key, TuneNote } from '../../model'
import { inKey } from '../../model/music'

/** A note as the program found it in a recording: its first frame, the one after its last, and its tone. */
export interface Found { s: number; e: number; midi: number }

/** The furthest a note may be moved from where it was sung, in semitones: beyond an octave a voice is no voice. */
export const FAR = 12
/** A note may become half as long or twice as long as it was sung. */
export const STRETCH = 2
/** The shortest piece a note may be cut into, in seconds. */
export const SHORTEST = 0.04

export const asSung = (f: Found): TuneNote => ({ s: f.s, e: f.e, at: f.s, len: f.e - f.s, was: f.midi, pitch: f.midi })
const keepOf = (n: TuneNote): number => n.keep ?? 1
const gainOf = (n: TuneNote): number => n.gainDb ?? 0
/** Whether a note plays exactly as it was recorded. */
export const untouched = (n: TuneNote): boolean => n.at === n.s && n.len === n.e - n.s && Math.abs(n.pitch - n.was) < 1e-4 && keepOf(n) >= 0.9999 && Math.abs(gainOf(n)) < 1e-4

/** The notes the editor shows: those kept with the clip, or, while nothing was done yet, those the program found. */
export const notesOf = (tune: readonly TuneNote[] | undefined, found: readonly Found[]): TuneNote[] => (tune?.length ? [...tune] : found.map(asSung))

/**
 * One note, tidy: whole frames, and nothing written that says "as sung". A tone that is where it was sung is
 * written as exactly that number: the engine gives such a note back sample for sample, and a rounded one not.
 */
function tidy(n: TuneNote): TuneNote {
  const keep = Math.min(1, Math.max(0, keepOf(n))), gainDb = Math.round(Math.min(12, Math.max(-24, gainOf(n))) * 10) / 10
  return { s: Math.round(n.s), e: Math.round(n.e), at: Math.round(n.at), len: Math.max(1, Math.round(n.len)), was: n.was, pitch: Math.abs(n.pitch - n.was) < 1e-4 ? n.was : Math.round(n.pitch * 1000) / 1000, ...(keep < 0.9999 ? { keep: Math.round(keep * 100) / 100 } : {}), ...(gainDb !== 0 ? { gainDb } : {}) }
}
/**
 * What is kept with the clip. Nothing at all when every note is as sung and cut as the program cut it: a clip that
 * was looked at and left alone is the same clip as before.
 */
export function toKeep(notes: readonly TuneNote[], found: readonly Found[]): TuneNote[] | undefined {
  const all = notes.map(tidy)
  const same = all.length === found.length && all.every((n, i) => untouched(n) && n.s === found[i]!.s && n.e === found[i]!.e)
  return same ? undefined : all
}

/** The nearest note of the key (every note when there is none), the lower one when two are equally near. */
export function nearest(midi: number, key: Key | null): number {
  const base = Math.round(midi)
  let best = base, far = Infinity
  for (let d = -7; d <= 7; d++) {
    const n = base + d
    if (!inKey(n, key)) continue
    const dist = Math.abs(n - midi)
    if (dist < far - 1e-9) { best = n; far = dist }
  }
  return best
}

const each = (notes: readonly TuneNote[], sel: ReadonlySet<number>, change: (n: TuneNote, i: number) => TuneNote): TuneNote[] => notes.map((n, i) => (sel.has(i) ? change(n, i) : n))
const near = (n: TuneNote, pitch: number): TuneNote => ({ ...n, pitch: Math.min(127, Math.max(0, Math.min(n.was + FAR, Math.max(n.was - FAR, pitch)))) })

/** Higher or lower by so many semitones. */
export const moveTone = (notes: readonly TuneNote[], sel: ReadonlySet<number>, by: number): TuneNote[] => each(notes, sel, n => near(n, n.pitch + by))
/**
 * Towards the nearest note of the key. `amount` 1 puts the note on it, 0.5 half way. Each note goes to the key note
 * nearest to where it is now, so one that was moved by hand stays near where the hand put it.
 */
export const toKey = (notes: readonly TuneNote[], sel: ReadonlySet<number>, key: Key | null, amount = 1): TuneNote[] => each(notes, sel, n => near(n, n.pitch + amount * (nearest(n.pitch, key) - n.pitch)))
/**
 * "Fix all": every note goes from where it was sung towards the key note nearest to that, by one amount for all,
 * and loses the same share of its wavering. 0 gives the recording back as it was sung.
 */
export function fixAll(notes: readonly TuneNote[], key: Key | null, amount: number, straighten = 0): TuneNote[] {
  const a = Math.min(1, Math.max(0, amount))
  return notes.map(n => ({ ...near(n, n.was + a * (nearest(n.was, key) - n.was)), keep: 1 - Math.min(1, Math.max(0, straighten)) }))
}
/** How much of its own movement a note keeps: 1 all of its vibrato, 0 a straight line. */
export const setKeep = (notes: readonly TuneNote[], sel: ReadonlySet<number>, keep: number): TuneNote[] => each(notes, sel, n => ({ ...n, keep: Math.min(1, Math.max(0, keep)) }))
export const setGain = (notes: readonly TuneNote[], sel: ReadonlySet<number>, gainDb: number): TuneNote[] => each(notes, sel, n => ({ ...n, gainDb: Math.min(12, Math.max(-24, gainDb)) }))
/** As it was sung: place, length, tone, vibrato and level. The cuts stay. */
export const reset = (notes: readonly TuneNote[], sel: ReadonlySet<number>): TuneNote[] => each(notes, sel, n => ({ s: n.s, e: n.e, at: n.s, len: n.e - n.s, was: n.was, pitch: n.was }))

/** The room a note has: from the end of the note before it to the start of the one after it. */
function room(notes: readonly TuneNote[], i: number, frames: number): [number, number] {
  const before = notes[i - 1], after = notes[i + 1]
  return [before ? before.at + before.len : 0, after ? after.at : frames]
}
/** Earlier or later, as far as its neighbours leave room. */
export function moveTime(notes: readonly TuneNote[], i: number, at: number, frames: number): TuneNote[] {
  const n = notes[i]
  if (!n) return [...notes]
  const [lo, hi] = room(notes, i, frames)
  const to = Math.round(Math.min(Math.max(lo, hi - n.len), Math.max(lo, at)))
  return notes.map((x, k) => (k === i ? { ...x, at: to } : x))
}
/** Its start moves and its end stays: the note begins earlier and lasts longer, or later and shorter. */
export function setStart(notes: readonly TuneNote[], i: number, at: number, frames: number): TuneNote[] {
  const n = notes[i]
  if (!n) return [...notes]
  const end = n.at + n.len, own = n.e - n.s
  const [lo] = room(notes, i, frames)
  const to = Math.round(Math.min(end - Math.ceil(own / STRETCH), Math.max(lo, end - own * STRETCH, at)))
  return notes.map((x, k) => (k === i ? { ...x, at: to, len: end - to } : x))
}
/** Its end moves and its start stays. */
export function setEnd(notes: readonly TuneNote[], i: number, end: number, frames: number): TuneNote[] {
  const n = notes[i]
  if (!n) return [...notes]
  const own = n.e - n.s
  const [, hi] = room(notes, i, frames)
  const to = Math.round(Math.max(n.at + Math.ceil(own / STRETCH), Math.min(hi, n.at + own * STRETCH, end)))
  return notes.map((x, k) => (k === i ? { ...x, len: to - n.at } : x))
}

/**
 * Cuts a note in two at a place of the song as it lies now. Nothing sounds different afterwards: both halves keep
 * the move the whole had. `centre` gives the tone each half was sung at, when the pitch of the recording is known,
 * so that each can then be put on its own note. Null when a half would be too short to be a note.
 */
export function split(notes: readonly TuneNote[], i: number, at: number, rate: number, centre?: (s: number, e: number) => number | null): TuneNote[] | null {
  const n = notes[i]
  if (!n) return null
  const share = (at - n.at) / n.len
  const cut = Math.round(n.s + share * (n.e - n.s)), here = Math.round(at)
  const least = Math.max(2, Math.round(SHORTEST * rate))
  if (cut - n.s < least || n.e - cut < least || here - n.at < 1 || n.at + n.len - here < 1) return null
  const by = n.pitch - n.was
  const half = (s: number, e: number, from: number, len: number): TuneNote => {
    const was = centre?.(s, e) ?? n.was
    return { ...n, s, e, at: from, len, was, pitch: was + by }
  }
  return [...notes.slice(0, i), half(n.s, cut, n.at, here - n.at), half(cut, n.e, here, n.at + n.len - here), ...notes.slice(i + 1)]
}
/**
 * Makes one note of a note and the one after it, with what lies between them. It is moved by what the two were
 * moved on average, each counted by its length. Null when there is no next note.
 */
export function join(notes: readonly TuneNote[], i: number): TuneNote[] | null {
  const a = notes[i], b = notes[i + 1]
  if (!a || !b) return null
  const la = a.e - a.s, lb = b.e - b.s, w = la / (la + lb)
  const was = a.was * w + b.was * (1 - w)
  const one: TuneNote = { s: a.s, e: b.e, at: a.at, len: b.at + b.len - a.at, was, pitch: was + (a.pitch - a.was) * w + (b.pitch - b.was) * (1 - w), keep: keepOf(a) * w + keepOf(b) * (1 - w), gainDb: gainOf(a) * w + gainOf(b) * (1 - w) }
  return [...notes.slice(0, i), one, ...notes.slice(i + 2)]
}

/** The tone a stretch of a recording was sung at: the middle value of its pitch, in note numbers. Null where nothing is sung. */
export function centreOf(hz: ArrayLike<number>, hop: number, s: number, e: number): number | null {
  const vals: number[] = []
  for (let k = Math.ceil(s / hop); k * hop < e && k < hz.length; k++) if (hz[k]! > 0) vals.push(midiOf(hz[k]!))
  if (!vals.length) return null
  vals.sort((a, b) => a - b)
  return vals[vals.length >> 1]!
}
export const midiOf = (hz: number): number => 69 + 12 * Math.log2(hz / 440)
/** How far a tone is from the nearest note, in hundredths of a semitone: -50 to 50. */
export const centsOff = (midi: number): number => Math.round((midi - Math.round(midi)) * 100)

/**
 * The tone a moved note has at a frame of the recording: its own line, drawn in around its centre by what it keeps
 * of its movement, and set on its new tone.
 */
export const shown = (n: TuneNote, sung: number): number => n.pitch + keepOf(n) * (sung - n.was)
/** Where a frame of the recording inside a note lies now. */
export const placed = (n: TuneNote, frame: number): number => n.at + ((frame - n.s) / (n.e - n.s)) * n.len
