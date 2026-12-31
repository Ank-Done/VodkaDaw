// Automations: values that move by themselves while the song plays.
import type { Catalog, Lang } from '../../catalog'
import { type Automation, type Clip, PPQ, type Point, type Project, type Target, type Ticks, barTicks, clamp, nextId, patternOf, songEnd } from '../../model'
import { mapWhere } from './util'
import { addClip, freeLane } from './playlist'
import { sameTarget, targetInfo } from './target'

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

// ---- lines where the music is ----
// To a person an automation is "the line of a knob". These are the things the screens need to show it as one:
// its name, the lane that is its own, its value at a place in the song, shapes, and a take played by hand.

/** The name a line wears: "Reverb: Mix", "Bass: Cutoff", "Drums: Volume". Undefined when the knob is not known. */
export function lineName(p: Project, target: Target, catalog: Catalog, lang: Lang): string | undefined {
  const info = targetInfo(p, target, catalog)
  if (!info) return undefined
  const owner = target.of === 'channel' ? p.channels.find(c => c.id === target.id)?.name
    : target.of === 'strip' ? p.mixer.find(s => s.id === target.id)?.name
      : (() => { const kind = p.mixer.find(s => s.id === target.strip)?.slots[target.slot]?.kind; return kind ? catalog.units.find(u => u.kind === kind)?.name[lang] ?? kind : undefined })()
  return owner ? `${owner}: ${info.name[lang]}` : info.name[lang]
}

/** A strip and its effects are one thing to a person, and so is an instrument. */
const ownerKey = (t: Target): string => (t.of === 'channel' ? `channel:${t.id}` : `strip:${t.of === 'slot' ? t.strip : t.id}`)

/** Whether a clip is music of the thing a knob belongs to: its notes, its sounds, or another line of it. */
function belongs(p: Project, c: Clip, target: Target): boolean {
  if (c.what.kind === 'automation') {
    const id = c.what.automation
    const a = p.automations.find(x => x.id === id)
    return !!a && ownerKey(a.target) === ownerKey(target)
  }
  const strip = target.of === 'channel' ? null : target.of === 'slot' ? target.strip : target.id
  if (c.what.kind === 'audio') return c.what.strip === strip
  const parts = patternOf(p, c.what.pattern)?.parts
  if (!parts) return false
  const ids = target.of === 'channel' ? [target.id] : p.channels.filter(ch => ch.strip === strip).map(ch => ch.id)
  return ids.some(id => (parts[String(id)]?.length ?? 0) > 0)
}

/** Makes room for one lane at a place: everything from there on moves one lane down. */
export function insertLane(p: Project, at: number): Project {
  const lanes = at < p.playlist.lanes.length ? [...p.playlist.lanes.slice(0, at), { name: '', mute: false }, ...p.playlist.lanes.slice(at)] : p.playlist.lanes
  return { ...p, playlist: { lanes, clips: p.playlist.clips.map(c => (c.lane >= at ? { ...c, lane: c.lane + 1 } : c)) } }
}

/**
 * A line for a knob, on a lane of its own right under the music it belongs to: under the lowest lane that plays the
 * instrument (or anything of the strip), and under the lines that thing already has. What has no music in the song
 * yet gets its line below everything. Flat at the value the knob has now; asking again changes nothing.
 */
export function automateUnder(p: Project, target: Target, name: string, value01: number): Project {
  if (p.automations.some(a => sameTarget(a.target, target))) return p
  const clips = p.playlist.clips
  const homes = clips.filter(c => belongs(p, c, target)).map(c => c.lane)
  const lane = (homes.length ? Math.max(...homes) : Math.max(-1, ...clips.map(c => c.lane))) + 1
  // A lane that holds something, or that a person gave a name, is not free: the others move down instead.
  const taken = clips.some(c => c.lane === lane) || !!p.playlist.lanes[lane]?.name
  const q = taken ? insertLane(p, lane) : p
  const id = nextId(q.automations)
  const len = Math.max(songEnd(p), 4 * barTicks(p))
  const v = clamp(value01, 0, 1)
  const next: Project = { ...q, automations: [...q.automations, { id, name, target, points: [{ t: 0, v, bend: 0 }, { t: len, v, bend: 0 }] }] }
  return addClip(next, { lane, at: 0, len, what: { kind: 'automation', automation: id } })
}

/** The lanes that are the home of one line and of nothing else: lane to automation. These are shown as lines, not as clips among clips. */
export function lineLanes(p: Project): Map<number, number> {
  const seen = new Map<number, number | null>()
  for (const c of p.playlist.clips) {
    const id = c.what.kind === 'automation' ? c.what.automation : null
    seen.set(c.lane, seen.has(c.lane) && seen.get(c.lane) !== id ? null : id)
  }
  const out = new Map<number, number>()
  for (const [lane, id] of seen) if (id !== null) out.set(lane, id)
  return out
}

/**
 * Where a line has its knob at a place in the song, 0 to 1, or null where it leaves the knob alone. The engine's
 * rule: inside a clip the curve, after a clip the value it ended on, before the first clip nothing. Muted clips and
 * lanes do not count.
 */
export function lineAt(p: Project, a: Automation, tick: Ticks): number | null {
  if (!a.points.length) return null
  let last: Clip | undefined
  for (const c of p.playlist.clips) {
    if (c.what.kind !== 'automation' || c.what.automation !== a.id || c.mute || p.playlist.lanes[c.lane]?.mute) continue
    if (c.at <= tick && (!last || c.at >= last.at)) last = c
  }
  return last ? valueAt(a.points, last.from + Math.min(tick - last.at, last.len)) : null
}

/** The bend that puts the middle of the way between two points at `k` (0 to 1) of the height between them: what a hand that pulls on the middle asks for. */
export function bendFor(k: number): number {
  const x = clamp(k, 0.001, 0.999)
  // The middle of a straight way is at one half. Below it the way starts slowly (a positive bend), above it fast.
  const b = x < 0.5 ? (Math.log(x) / Math.log(0.5) - 1) / 3 : (1 - Math.log(1 - x) / Math.log(0.5)) / 3
  return Math.abs(b) < 0.03 ? 0 : clamp(b, -1, 1)
}

export type Shape = 'rise' | 'fall' | 'swell' | 'wobble' | 'onOff'
/** The lengths a wobble or an on-and-off can have, in ticks: a bar is asked of the project, the rest are notes. */
export const NOTE_VALUES = [{ id: 'bar', beats: 0 }, { id: 'half', beats: 2 }, { id: 'quarter', beats: 1 }, { id: 'eighth', beats: 0.5 }, { id: 'sixteenth', beats: 0.25 }] as const
export const noteTicks = (p: Project, beats: number): Ticks => (beats > 0 ? Math.round(beats * PPQ) : barTicks(p))

/**
 * A ready shape on a stretch of a line, from `from` to `to` in the line's own time. Outside the stretch the line
 * stays as it was. A rise starts where the line stands and goes to the top (from the bottom when it stands at the
 * top already), a fall the other way; a swell goes up and comes back; a wobble swings around where the line stood,
 * once every `period`; on and off jumps between that value and nothing.
 */
export function shapeLine(p: Project, id: number, shape: Shape, from: Ticks, to: Ticks, period: Ticks = 0): Project {
  const a = p.automations.find(x => x.id === id)
  if (!a || to - from < 2) return p
  const pre = valueAt(a.points, from), post = valueAt(a.points, to)
  const mid: Point[] = []
  if (shape === 'rise') { const lo = pre > 0.9 ? 0 : pre; mid.push({ t: from, v: lo, bend: 0 }, { t: to, v: 1, bend: 0 }) }
  else if (shape === 'fall') { const hi = pre < 0.1 ? 1 : pre; mid.push({ t: from, v: hi, bend: 0 }, { t: to, v: 0, bend: 0 }) }
  else if (shape === 'swell') { const lo = pre > 0.9 ? 0 : pre; mid.push({ t: from, v: lo, bend: 0.35 }, { t: Math.round((from + to) / 2), v: 1, bend: -0.35 }, { t: to, v: lo, bend: 0 }) }
  else {
    const n = Math.ceil((to - from) / Math.max(1, period))
    // More than a few hundred turns is a mistake of the hand, not a wish.
    if (period < 30 || n > 256) return p
    // A wobble swings a quarter of the knob's way to each side of where the line stood, and stays inside the knob.
    const centre = clamp(pre, 0.25, 0.75)
    const hi = shape === 'onOff' ? (pre < 0.1 ? 1 : pre) : centre + 0.25, lo = shape === 'onOff' ? 0 : centre - 0.25
    for (let k = 0; k < n; k++) {
      const t0 = from + k * period, t1 = Math.min(to, t0 + period)
      const at = (share: number) => Math.min(to, t0 + Math.round(period * share))
      if (shape === 'onOff') { mid.push({ t: t0, v: hi, bend: 0 }, { t: at(0.5) - 1, v: hi, bend: 0 }, { t: at(0.5), v: lo, bend: 0 }); if (t1 - 1 > at(0.5)) mid.push({ t: t1 - 1, v: lo, bend: 0 }) }
      else { mid.push({ t: t0, v: centre, bend: 0 }); if (at(0.25) < t1) mid.push({ t: at(0.25), v: hi, bend: 0 }); if (at(0.75) < t1) mid.push({ t: at(0.75), v: lo, bend: 0 }) }
    }
    if (shape === 'wobble' && (to - from) % period === 0) mid.push({ t: to, v: centre, bend: 0 })
  }
  return setPoints(p, id, splice(a.points, from, to, mid, pre, post))
}

/** New points for a stretch of a line. Just outside the stretch the line keeps the values it had, so the change stays inside. */
function splice(points: readonly Point[], from: Ticks, to: Ticks, mid: readonly Point[], pre: number, post: number): Point[] {
  const before = points.filter(x => x.t < from), after = points.filter(x => x.t > to)
  const first = mid[0], last = mid[mid.length - 1]
  return [
    ...before,
    ...(first && Math.abs(first.v - pre) > 0.004 && from > 0 ? [{ t: from - 1, v: pre, bend: 0 }] : []),
    ...mid,
    ...(last && Math.abs(last.v - post) > 0.004 ? [{ t: to + 1, v: post, bend: 0 }] : []),
    ...after,
  ]
}

/** A value of the knob at a time of the song, as the hand had it. */
export interface Sample { t: Ticks; v: number }

/**
 * Few points for many: the ones without which the line would be off by more than `eps` of the knob's way. A hand
 * gives sixty values a second; a line a person can edit afterwards has a handful.
 */
export function thin(samples: readonly Sample[], eps = 0.02, most = 48): Sample[] {
  if (samples.length <= 2) return samples.slice()
  const keep = (tol: number): Sample[] => {
    const on = new Uint8Array(samples.length)
    on[0] = on[samples.length - 1] = 1
    const stack: [number, number][] = [[0, samples.length - 1]]
    while (stack.length) {
      const [i, j] = stack.pop()!
      const a = samples[i]!, b = samples[j]!
      let worst = 0, at = -1
      for (let k = i + 1; k < j; k++) {
        const s = samples[k]!
        const d = Math.abs(s.v - (b.t === a.t ? a.v : a.v + ((b.v - a.v) * (s.t - a.t)) / (b.t - a.t)))
        if (d > worst) { worst = d; at = k }
      }
      if (at >= 0 && worst > tol) { on[at] = 1; stack.push([i, at], [at, j]) }
    }
    return samples.filter((_, k) => on[k])
  }
  let tol = eps, out = keep(tol)
  // A wild hand: the line is made coarser until it is a line again.
  while (out.length > most && tol < 0.5) { tol *= 1.6; out = keep(tol) }
  return out
}

/**
 * A take: what a hand did to a knob while the song played becomes its line. The line is made if there was none
 * (flat at `before`, where the knob stood), its clip grows to hold the take, and the points of that stretch give
 * way to the hand's. `stepped` is for knobs that click from one value to the next: they jump, they do not slide.
 */
export function recordTake(p: Project, target: Target, name: string, before: number, samples: readonly Sample[], stepped = false): Project {
  if (!samples.length) return p
  const made = automateUnder(p, target, name, before)
  const a = made.automations.find(x => sameTarget(x.target, target))
  if (!a) return p
  const t0 = samples[0]!.t, t1 = samples[samples.length - 1]!.t
  // The clip that holds the start of the take, else the last one before it, else the first after it.
  const own = made.playlist.clips.filter(c => c.what.kind === 'automation' && c.what.automation === a.id).sort((x, y) => x.at - y.at)
  const clip = own.findLast(c => c.at <= t0) ?? own[0]
  if (!clip) return p
  const next = own.find(c => c.at > clip.at)
  // The clip reaches to the end of the take, but never into the next clip of the same line.
  const end = Math.min(Math.max(clip.at + clip.len, t1 + 1), next ? next.at : Infinity)
  const q = end === clip.at + clip.len ? made : { ...made, playlist: { ...made.playlist, clips: mapWhere(made.playlist.clips, c => c.id === clip.id, c => ({ ...c, len: end - c.at })) } }
  const local = (t: Ticks) => t - clip.at + clip.from
  const inside = samples.filter(s => s.t >= clip.at && s.t <= end).map(s => ({ t: local(s.t), v: clamp(s.v, 0, 1) }))
  if (!inside.length) return p
  const from = inside[0]!.t, to = inside[inside.length - 1]!.t
  const pre = valueAt(a.points, from)
  let mid: Point[]
  if (stepped || inside.length === 1) {
    mid = []
    let now = pre
    for (const s of inside) { if (Math.abs(s.v - now) < 1e-6) continue; if (s.t > 0) mid.push({ t: s.t - 1, v: now, bend: 0 }); mid.push({ t: s.t, v: s.v, bend: 0 }); now = s.v }
    if (!mid.length) return p
  } else mid = thin(inside).map(s => ({ t: s.t, v: s.v, bend: 0 }))
  const first = mid[0]!, last = mid[mid.length - 1]!
  const stop = Math.max(to, last.t)
  const earlier = a.points.filter(x => x.t < first.t), after = a.points.filter(x => x.t > stop)
  // After the take the line stays where the hand left it: as far as the old line was level from there on, it takes
  // the hand's value, so the knob stays put. The first point that led somewhere else is kept, and what follows it.
  const post = valueAt(a.points, stop)
  const turn = after.findIndex(x => Math.abs(x.v - post) >= 0.004)
  const rest = after.map((x, i) => (turn < 0 || i < turn ? { ...x, v: last.v } : x))
  const lead = Math.abs(first.v - pre) > 0.004 && first.t > 0 ? [{ t: first.t - 1, v: pre, bend: 0 }] : []
  return setPoints(q, a.id, [...earlier, ...lead, ...mid, ...rest])
}
