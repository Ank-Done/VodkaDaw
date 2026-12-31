// Automations: values that move by themselves while the song plays.
import { type Point, type Project, type Target, type Ticks, barTicks, clamp, nextId, songEnd } from '../../model'
import { mapWhere } from './util'
import { addClip, freeLane } from './playlist'
import { sameTarget } from './target'

/**
 * "Automate this": a line for the knob, lying flat at the value the knob has now, with a clip of it in the playlist
 * over the whole song (or four bars of an empty one). A target has one automation; asking again changes nothing.
 */
export function automate(p: Project, target: Target, name: string, value01: number): Project {
  if (p.automations.some(a => sameTarget(a.target, target))) return p
  const id = nextId(p.automations)
  const len = Math.max(songEnd(p), 4 * barTicks(p))
  const v = clamp(value01, 0, 1)
  const next: Project = { ...p, automations: [...p.automations, { id, name, target, points: [{ t: 0, v, bend: 0 }, { t: len, v, bend: 0 }] }] }
  return addClip(next, { lane: freeLane(p, 0, len), at: 0, len, what: { kind: 'automation', automation: id } })
}

export function removeAutomation(p: Project, id: number): Project {
  if (!p.automations.some(a => a.id === id)) return p
  return { ...p, automations: p.automations.filter(a => a.id !== id), playlist: { ...p.playlist, clips: p.playlist.clips.filter(c => !(c.what.kind === 'automation' && c.what.automation === id)) } }
}

export function setPoints(p: Project, id: number, points: readonly Point[]): Project {
  const sorted = points.map(x => ({ t: Math.max(0, Math.round(x.t)), v: clamp(x.v, 0, 1), bend: clamp(x.bend, -1, 1) })).sort((a, b) => a.t - b.t)
  return { ...p, automations: mapWhere(p.automations, a => a.id === id, a => ({ ...a, points: sorted })) }
}

/** The value of the line at a time, 0 to 1. Before the first point and after the last it stays level. */
export function valueAt(points: readonly Point[], t: Ticks): number {
  if (!points.length) return 0
  const first = points[0]!
  if (t <= first.t) return first.v
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1]!, b = points[i]!
    if (t <= b.t) {
      const x = b.t === a.t ? 1 : (t - a.t) / (b.t - a.t)
      // A bend pushes the way towards one of its ends: the same curve that the engine walks.
      const k = a.bend === 0 ? x : a.bend > 0 ? x ** (1 + 3 * a.bend) : 1 - (1 - x) ** (1 - 3 * a.bend)
      return a.v + (b.v - a.v) * k
    }
  }
  return points[points.length - 1]!.v
}
