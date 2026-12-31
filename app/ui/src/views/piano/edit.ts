// What can be done to the notes of a part. Every function takes the notes and gives back new ones, sorted, together
// with where the chosen notes are now. No screen and no store in here.
import { type Note, type Ticks, clamp } from '../../model'
import { byTime } from '../../store/actions/util'

export interface Edit { notes: Note[]; sel: Set<number> }

function tidy(notes: Note[], picked: ReadonlySet<Note>): Edit {
  const sorted = notes.slice().sort(byTime)
  const sel = new Set<number>()
  sorted.forEach((n, i) => { if (picked.has(n)) sel.add(i) })
  return { notes: sorted, sel }
}
const pick = (notes: readonly Note[], sel: ReadonlySet<number>): Note[] => notes.filter((_, i) => sel.has(i))

export const snapDown = (t: Ticks, grid: Ticks): Ticks => Math.floor(t / grid) * grid
export const snapNear = (t: Ticks, grid: Ticks): Ticks => Math.round(t / grid) * grid

/** Puts notes in. They are the chosen ones afterwards. */
export function addNotes(notes: readonly Note[], add: readonly Note[]): Edit {
  const fresh = add.filter(n => n.n >= 0 && n.n <= 127).map(n => ({ ...n, t: Math.max(0, Math.round(n.t)), d: Math.max(1, Math.round(n.d)) }))
  return tidy([...notes, ...fresh], new Set(fresh))
}
export function removeNotes(notes: readonly Note[], gone: ReadonlySet<number>): Edit {
  return { notes: notes.filter((_, i) => !gone.has(i)), sel: new Set() }
}

/** Moves the chosen notes in time and pitch. The group stops as one at the edges, so a chord keeps its shape. */
export function moveNotes(notes: readonly Note[], sel: ReadonlySet<number>, dt: Ticks, dn: number): Edit {
  const chosen = pick(notes, sel)
  if (!chosen.length) return { notes: notes as Note[], sel: new Set(sel) }
  const t = Math.max(Math.round(dt), -Math.min(...chosen.map(n => n.t)))
  const n = clamp(Math.round(dn), -Math.min(...chosen.map(x => x.n)), 127 - Math.max(...chosen.map(x => x.n)))
  if (t === 0 && n === 0) return { notes: notes as Note[], sel: new Set(sel) }
  const moved = new Set<Note>()
  return tidy(notes.map((x, i) => { if (!sel.has(i)) return x; const y = { ...x, t: x.t + t, n: x.n + n }; moved.add(y); return y }), moved)
}

/** Makes the chosen notes longer or shorter by the same amount. None gets shorter than `min`. */
export function resizeNotes(notes: readonly Note[], sel: ReadonlySet<number>, dd: Ticks, min: Ticks): Edit {
  const out = notes.map((x, i) => (sel.has(i) ? { ...x, d: Math.max(min, Math.round(x.d + dd)) } : x))
  return { notes: out, sel: new Set(sel) }
}

/** A second set of the chosen notes, lying on the first. The copies are the chosen ones: the drag that follows moves them. */
export function copyNotes(notes: readonly Note[], sel: ReadonlySet<number>): Edit {
  const copies = pick(notes, sel).map(n => ({ ...n }))
  return tidy([...notes, ...copies], new Set(copies))
}

/** The chosen notes once more, right after themselves: after their span, rounded up to the grid. */
export function repeatNotes(notes: readonly Note[], sel: ReadonlySet<number>, grid: Ticks): Edit {
  const chosen = pick(notes, sel)
  if (!chosen.length) return { notes: notes as Note[], sel: new Set() }
  const from = Math.min(...chosen.map(n => n.t))
  const to = Math.max(...chosen.map(n => n.t + n.d))
  const span = Math.max(grid, Math.ceil((to - snapDown(from, grid)) / grid) * grid)
  const copies = chosen.map(n => ({ ...n, t: n.t + span }))
  return tidy([...notes, ...copies], new Set(copies))
}

/** Pulls the starts of the chosen notes onto the grid. Lengths stay. */
export function quantize(notes: readonly Note[], sel: ReadonlySet<number>, grid: Ticks): Edit {
  const moved = new Set<Note>()
  let changed = false
  const out = notes.map((x, i) => {
    if (!sel.has(i)) return x
    const t = snapNear(x.t, grid)
    if (t === x.t) { moved.add(x); return x }
    changed = true
    const y = { ...x, t }
    moved.add(y)
    return y
  })
  return changed ? tidy(out, moved) : { notes: notes as Note[], sel: new Set(sel) }
}

/** The chosen notes as they go to the clipboard: counted from the start of the first one's grid cell. */
export function liftNotes(notes: readonly Note[], sel: ReadonlySet<number>, grid: Ticks): Note[] {
  const chosen = pick(notes, sel)
  if (!chosen.length) return []
  const from = snapDown(Math.min(...chosen.map(n => n.t)), grid)
  return chosen.map(n => ({ ...n, t: n.t - from }))
}
export const dropNotes = (notes: readonly Note[], clip: readonly Note[], at: Ticks): Edit => addNotes(notes, clip.map(n => ({ ...n, t: n.t + at })))

/**
 * Draws velocities as a line from one place to another: every note that starts between the two times gets the height
 * of the line there. `only` limits it to chosen notes.
 */
export function drawVelocities(notes: readonly Note[], only: ReadonlySet<number> | null, t0: Ticks, v0: number, t1: Ticks, v1: number): Note[] {
  const [a, va, b, vb] = t0 <= t1 ? [t0, v0, t1, v1] : [t1, v1, t0, v0]
  let changed = false
  const out = notes.map((n, i) => {
    if (n.t < a || n.t > b || (only && !only.has(i))) return n
    const v = clamp(b === a ? vb : va + ((vb - va) * (n.t - a)) / (b - a), 0.02, 1)
    if (Math.abs(v - n.v) < 0.001) return n
    changed = true
    return { ...n, v: Math.round(v * 1000) / 1000 }
  })
  return changed ? out : (notes as Note[])
}

/** The longest note, for finding what reaches into view. Remembered for each list, as lists never change in place. */
const longestOf = new WeakMap<readonly Note[], Ticks>()
export function longest(notes: readonly Note[]): Ticks {
  let d = longestOf.get(notes)
  if (d === undefined) { d = notes.reduce((m, n) => Math.max(m, n.d), 0); longestOf.set(notes, d) }
  return d
}
