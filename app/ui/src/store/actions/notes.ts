// Notes of one channel in one pattern. Steps and piano roll both write through here.
import { type Note, type Project, type Ticks, STEP, barTicks, clamp, partOf, patternOf } from '../../model'
import { byTime, sameNotes, withPattern } from './util'

/** The length a pattern needs for these notes, in whole bars. */
export function lenFor(p: Project, notes: readonly Note[], atLeast: Ticks): Ticks {
  const bar = barTicks(p)
  const end = notes.reduce((m, n) => Math.max(m, n.t + Math.min(n.d, bar)), 0)
  return Math.max(atLeast, Math.ceil(end / bar) * bar)
}

/** Puts these notes in place of the channel's notes. The pattern grows by whole bars when a note reaches past its end. */
export function setPart(p: Project, pattern: number, channel: number, notes: readonly Note[]): Project {
  const pat = patternOf(p, pattern)
  if (!pat) return p
  const sorted = notes.slice().sort(byTime)
  if (sameNotes(sorted, partOf(pat, channel))) return p
  return withPattern(p, pattern, x => {
    const parts = { ...x.parts }
    if (sorted.length) parts[String(channel)] = sorted
    else delete parts[String(channel)]
    return { ...x, parts, len: lenFor(p, sorted, x.len) }
  })
}

export const clearPart = (p: Project, pattern: number, channel: number): Project => setPart(p, pattern, channel, [])

// ---- steps: a step is a note of one step's length on the channel's root ----

/** True when every note of the part is a plain step, so the step view can show cells for it. */
export const isStepPart = (notes: readonly Note[], root: number): boolean => notes.every(n => n.n === root && n.t % STEP === 0 && n.d <= STEP)
export const stepIndex = (notes: readonly Note[], root: number, step: number): number => notes.findIndex(n => n.t === step * STEP && n.n === root)

export interface Cell { channel: number; step: number }
/** Switches cells on or off in one go: one drag across the grid is one call, and so one undo step. */
export function setSteps(p: Project, pattern: number, cells: readonly Cell[], on: boolean, v = 0.8): Project {
  const pat = patternOf(p, pattern)
  if (!pat) return p
  let out = p
  for (const channel of new Set(cells.map(c => c.channel))) {
    const root = p.channels.find(c => c.id === channel)?.root ?? 60
    const steps = new Set(cells.filter(c => c.channel === channel).map(c => c.step))
    const notes = partOf(pat, channel).filter(n => !(n.n === root && n.t % STEP === 0 && steps.has(n.t / STEP) && (!on || n.d <= STEP)))
    if (on) for (const s of steps) {
      const old = partOf(pat, channel).find(n => n.n === root && n.t === s * STEP)
      notes.push(old ?? { t: s * STEP, d: STEP, n: root, v })
    }
    out = setPart(out, pattern, channel, notes)
  }
  return out
}

export function setStepVelocity(p: Project, pattern: number, channel: number, step: number, v: number): Project {
  const pat = patternOf(p, pattern)
  const root = p.channels.find(c => c.id === channel)?.root ?? 60
  const notes = partOf(pat, channel)
  const i = stepIndex(notes, root, step)
  if (i < 0) return p
  return setPart(p, pattern, channel, notes.map((n, k) => (k === i ? { ...n, v: clamp(v, 0.05, 1) } : n)))
}

/** A step on every 2nd, 4th or 8th place, from `offset` on. What stood in the row before is replaced. */
export function fillSteps(p: Project, pattern: number, channel: number, every: number, offset = 0): Project {
  const pat = patternOf(p, pattern)
  if (!pat || every < 1) return p
  const root = p.channels.find(c => c.id === channel)?.root ?? 60
  const notes: Note[] = []
  for (let s = offset; s * STEP < pat.len; s += every) notes.push({ t: s * STEP, d: STEP, n: root, v: 0.8 })
  return setPart(p, pattern, channel, notes)
}

/** Moves all notes of the row a step to the left or right, around the ends of the pattern. */
export function shiftPart(p: Project, pattern: number, channel: number, steps: number): Project {
  const pat = patternOf(p, pattern)
  if (!pat) return p
  return setPart(p, pattern, channel, partOf(pat, channel).map(n => ({ ...n, t: (((n.t + steps * STEP) % pat.len) + pat.len) % pat.len })))
}
