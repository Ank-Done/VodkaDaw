// Every action is a plain function: it takes a project and gives back a new one, and the same one when nothing changed.
// That one rule gives undo for everything, and tests without a screen.
import type { Channel, Note, Pattern, Project, Strip } from '../../model'

/** Changes the items that match. Gives back the same list when none did, so no undo step is made of nothing. */
export function mapWhere<T>(list: readonly T[], match: (x: T) => boolean, change: (x: T) => T): T[] {
  let changed = false
  const out = list.map(x => {
    if (!match(x)) return x
    const y = change(x)
    if (y !== x) changed = true
    return y
  })
  return changed ? out : (list as T[])
}

/** A copy with these fields set, or the same object when they already had these values. */
export function patch<T extends object>(obj: T, fields: Partial<NoInfer<T>>): T {
  const f: Partial<T> = fields
  for (const k in f) if (obj[k] !== f[k]) return { ...obj, ...f }
  return obj
}

export function withChannel(p: Project, id: number, change: (c: Channel) => Channel): Project {
  const channels = mapWhere(p.channels, c => c.id === id, change)
  return channels === p.channels ? p : { ...p, channels }
}
export function withPattern(p: Project, id: number, change: (x: Pattern) => Pattern): Project {
  const patterns = mapWhere(p.patterns, x => x.id === id, change)
  return patterns === p.patterns ? p : { ...p, patterns }
}
export function withStrip(p: Project, id: number, change: (s: Strip) => Strip): Project {
  const mixer = mapWhere(p.mixer, s => s.id === id, change)
  return mixer === p.mixer ? p : { ...p, mixer }
}

/** Notes are kept sorted by time, then by pitch: the engine and the drawing both count on it. */
export const byTime = (a: Note, b: Note): number => a.t - b.t || a.n - b.n
export const sameNotes = (a: readonly Note[], b: readonly Note[]): boolean =>
  a.length === b.length && a.every((x, i) => { const y = b[i]!; return x === y || (x.t === y.t && x.d === y.d && x.n === y.n && x.v === y.v && (x.p ?? 0) === (y.p ?? 0) && !!x.glide === !!y.glide) })

/** Moves one item of a list to another place. */
export function moved<T>(list: readonly T[], from: number, to: number): T[] {
  if (from === to || from < 0 || from >= list.length) return list as T[]
  const out = list.slice()
  const [item] = out.splice(from, 1)
  out.splice(Math.max(0, Math.min(out.length, to)), 0, item!)
  return out
}
