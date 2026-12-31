// Patterns: pieces of music that the arrangement repeats.
import { type Pattern, type Project, type Ticks, STEP, barTicks, colorAt, newPattern, nextId } from '../../model'
import { patch, withPattern } from './util'
import { lenFor, setPart } from './notes'

export function addPattern(p: Project, name?: string): Project {
  const id = nextId(p.patterns)
  return { ...p, patterns: [...p.patterns, newPattern(id, name ?? String(id), colorAt(id + 5), barTicks(p))] }
}

export function duplicatePattern(p: Project, id: number, name?: string): Project {
  const src = p.patterns.find(x => x.id === id)
  if (!src) return p
  const copyId = nextId(p.patterns)
  const i = p.patterns.indexOf(src)
  const patterns = p.patterns.slice()
  patterns.splice(i + 1, 0, { ...src, id: copyId, name: name ?? `${src.name} 2`, color: colorAt(copyId + 5), parts: { ...src.parts } })
  return { ...p, patterns }
}

/** The last pattern cannot be taken away: there is always one to write into. Its clips go with it. */
export function removePattern(p: Project, id: number): Project {
  if (p.patterns.length <= 1 || !p.patterns.some(x => x.id === id)) return p
  return {
    ...p,
    patterns: p.patterns.filter(x => x.id !== id),
    playlist: { ...p.playlist, clips: p.playlist.clips.filter(c => !(c.what.kind === 'pattern' && c.what.pattern === id)) },
  }
}

export const setPattern = (p: Project, id: number, fields: Partial<Pick<Pattern, 'name' | 'color'>>): Project => withPattern(p, id, x => patch(x, fields))

/** Sets the length, in whole steps. Notes beyond the end stay where they are: they are silent, not lost. */
export function setPatternLen(p: Project, id: number, len: Ticks): Project {
  const whole = Math.max(STEP, Math.round(len / STEP) * STEP)
  return withPattern(p, id, x => patch(x, { len: whole }))
}

/** The shortest whole number of bars that holds every note of the pattern. */
export function fitPatternLen(p: Project, id: number): Project {
  return withPattern(p, id, x => patch(x, { len: lenFor(p, Object.values(x.parts).flat(), barTicks(p)) }))
}

/**
 * Makes a pattern longer and fills the new bars with what was there: a beat of one bar that becomes two plays twice,
 * instead of once and then nothing. A row that already has notes in the new part keeps them untouched: those are the
 * notes that stayed, silent, when the pattern was made shorter, and they come back as they were.
 */
export function growPattern(p: Project, id: number, len: Ticks): Project {
  const pat = p.patterns.find(x => x.id === id)
  if (!pat || len <= pat.len || pat.len <= 0) return setPatternLen(p, id, len)
  const old = pat.len
  let next = setPatternLen(p, id, len)
  for (const [channel, notes] of Object.entries(pat.parts)) {
    if (notes.some(n => n.t >= old && n.t < len)) continue
    const first = notes.filter(n => n.t < old)
    const more = []
    for (let at = old; at < len; at += old) for (const n of first) if (n.t + at < len) more.push({ ...n, t: n.t + at })
    if (more.length) next = setPart(next, id, Number(channel), [...notes, ...more])
  }
  return next
}
