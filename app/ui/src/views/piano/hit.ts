// Where things are in the piano roll and what lies under the mouse. Plain arithmetic, no screen, so it is tested.
import type { Note, Ticks } from '../../model'

export interface PianoView {
  w: number
  h: number
  /** The piano keys on the left, the ruler on top, the velocities at the bottom. */
  keysW: number
  rulerH: number
  velH: number
  /** The tick at the left edge of the grid. */
  x0: Ticks
  /** Pixels for one tick. */
  ppt: number
  /** The note whose row starts at the top edge of the grid. May be a fraction while scrolling. */
  top: number
  rowH: number
}
export type Region = 'ruler' | 'keys' | 'grid' | 'vel' | 'corner'

export const gridH = (v: PianoView): number => Math.max(0, v.h - v.rulerH - v.velH)
export const tickToX = (v: PianoView, t: Ticks): number => v.keysW + (t - v.x0) * v.ppt
export const xToTick = (v: PianoView, x: number): Ticks => v.x0 + (x - v.keysW) / v.ppt
/** The top edge of a note's row. */
export const noteToY = (v: PianoView, n: number): number => v.rulerH + (v.top - n) * v.rowH
export const yToNote = (v: PianoView, y: number): number => Math.ceil(v.top - (y - v.rulerH) / v.rowH)

export function regionAt(v: PianoView, x: number, y: number): Region {
  if (y < v.rulerH) return x < v.keysW ? 'corner' : 'ruler'
  if (y >= v.h - v.velH) return x < v.keysW ? 'corner' : 'vel'
  return x < v.keysW ? 'keys' : 'grid'
}

/** Keeps the view inside what exists: no time before zero, no notes above 127 or below 0. */
export function fit(v: PianoView, length: Ticks): PianoView {
  const rows = gridH(v) / v.rowH
  const top = Math.min(127, Math.max(Math.min(127, rows - 1), v.top))
  const wide = (v.w - v.keysW) / v.ppt
  const x0 = Math.max(0, Math.min(v.x0, Math.max(0, length - wide * 0.25)))
  return top === v.top && x0 === v.x0 ? v : { ...v, top, x0 }
}
/** Zooms in time around a place on screen, so what is under the mouse stays under the mouse. */
export function zoomAt(v: PianoView, x: number, factor: number): PianoView {
  const ppt = Math.min(1.5, Math.max(0.004, v.ppt * factor))
  const tick = xToTick(v, x)
  return { ...v, ppt, x0: tick - (x - v.keysW) / ppt }
}

export interface Hit { index: number; part: 'body' | 'end' }
/** A note is never drawn thinner than this, so it can always be caught. */
export const MIN_W = 4

/** The note under a place of the grid. Later notes lie on top, so the search runs from the back. */
export function hitNote(notes: readonly Note[], v: PianoView, x: number, y: number): Hit | null {
  if (regionAt(v, x, y) !== 'grid') return null
  const n = yToNote(v, y)
  for (let i = notes.length - 1; i >= 0; i--) {
    const note = notes[i]!
    if (note.n !== n) continue
    const left = tickToX(v, note.t)
    const width = Math.max(MIN_W, note.d * v.ppt)
    if (x < left || x >= left + width) continue
    // The right end is the handle for the length: a third of a short note, never more than seven pixels.
    const edge = Math.min(7, width * 0.34)
    return { index: i, part: x >= left + width - edge ? 'end' : 'body' }
  }
  return null
}

/** Every note that a rubber band touches. */
export function notesInRect(notes: readonly Note[], v: PianoView, xa: number, ya: number, xb: number, yb: number): Set<number> {
  const t0 = xToTick(v, Math.min(xa, xb)), t1 = xToTick(v, Math.max(xa, xb))
  const hi = yToNote(v, Math.min(ya, yb)), lo = yToNote(v, Math.max(ya, yb))
  const out = new Set<number>()
  notes.forEach((n, i) => { if (n.n >= lo && n.n <= hi && n.t < t1 && n.t + n.d > t0) out.add(i) })
  return out
}

/** The usable height of the velocity lane, and the velocity at a height in it. */
export const velAt = (v: PianoView, y: number): number => Math.min(1, Math.max(0, (v.h - 4 - y) / Math.max(1, v.velH - 10)))
export const velToY = (v: PianoView, vel: number): number => v.h - 4 - vel * Math.max(1, v.velH - 10)

/** The first note that could reach into view. `longest` is the longest note of the list. */
export function firstVisible(notes: readonly Note[], from: Ticks, longest: Ticks): number {
  let lo = 0, hi = notes.length
  const edge = from - longest
  while (lo < hi) { const mid = (lo + hi) >> 1; if (notes[mid]!.t < edge) lo = mid + 1; else hi = mid }
  return lo
}
