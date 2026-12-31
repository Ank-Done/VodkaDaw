// Automations: values that move by themselves while the song plays.
import type { Catalog, Lang } from '../../catalog'
import { type Automation, type Clip, PPQ, type Point, type Project, type Target, type Ticks, barTicks, clamp, nextId, patternOf, songEnd } from '../../model'
import { mapWhere } from './util'
import { addClip, freeLane, removeClips } from './playlist'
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
  const gone = new Set(p.playlist.clips.filter(c => c.what.kind === 'automation' && c.what.automation === id).map(c => c.id))
  return { ...removeClips(p, gone), automations: p.automations.filter(a => a.id !== id) }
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
  const [q, lane] = homeLane(p, target)
  const id = nextId(q.automations)
  const len = Math.max(songEnd(p), 4 * barTicks(p))
  const v = clamp(value01, 0, 1)
  const next: Project = { ...q, automations: [...q.automations, { id, name, target, points: [{ t: 0, v, bend: 0 }, { t: len, v, bend: 0 }] }] }
  return addClip(next, { lane, at: 0, len, what: { kind: 'automation', automation: id } })
}

/** A lane of its own for the line of a knob, right under the music the knob belongs to: the project with room made, and the lane. */
function homeLane(p: Project, target: Target): [Project, number] {
  const clips = p.playlist.clips
  const homes = clips.filter(c => belongs(p, c, target)).map(c => c.lane)
  const lane = (homes.length ? Math.max(...homes) : Math.max(-1, ...clips.map(c => c.lane))) + 1
  // A lane that holds something, that a person gave a name, or that is switched off, is not free: a line put on a
  // lane that is off would do nothing, and nobody would see why. The others move down instead.
  const l = p.playlist.lanes[lane]
  const taken = clips.some(c => c.lane === lane) || !!l?.name || !!l?.mute
  return [taken ? insertLane(p, lane) : p, lane]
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
  const pre = valueAt(a.points, from)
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
  return setPoints(p, id, splice(a.points, from, to, mid))
}

/** A stretch of the old line as straight pieces, from `a` to `b`: what is left of a bent way when a part of it is cut out. */
function trace(points: readonly Point[], a: Ticks, b: Ticks): Point[] {
  const all: Sample[] = []
  for (let k = 0; k <= 32; k++) {
    const t = Math.round(a + ((b - a) * k) / 32)
    if (!all.length || all[all.length - 1]!.t < t) all.push({ t, v: valueAt(points, t) })
  }
  return thin(all, 0.004, 16).map(x => ({ t: x.t, v: x.v, bend: 0 }))
}

/**
 * New points for a stretch of a line. Outside the stretch the line stays as it was: where the cut goes through a
 * bent way, what is left of the bend is drawn again with points of the old curve, because half a bend with the
 * same number is another curve. `level` is for a hand that let go at the end of the stretch: as far as the old
 * line was level from there on it takes the hand's last value, so the knob stays put, but never from `fence` on.
 */
function splice(points: readonly Point[], from: Ticks, to: Ticks, mid: readonly Point[], level = false, fence = Infinity): Point[] {
  const first = mid[0], last = mid[mid.length - 1]
  if (!first || !last) return points.slice()
  const pre = valueAt(points, from), post = valueAt(points, to)
  const before = points.filter(x => x.t < from), after = points.filter(x => x.t > to)
  const a = before[before.length - 1], b = after[0]
  let head: Point[]
  if (a && a.bend !== 0 && points.some(x => x.t >= from)) head = [...before.slice(0, -1), { ...a, bend: 0 }, ...(from - 1 > a.t ? trace(points, a.t, from - 1).slice(1) : [])]
  else head = [...before, ...(Math.abs(first.v - pre) > 0.004 && from > 0 && (!a || a.t < from - 1) ? [{ t: from - 1, v: valueAt(points, from - 1), bend: 0 }] : [])]
  const turn = after.findIndex(x => Math.abs(x.v - post) >= 0.004)
  let tail: Point[]
  if (level && turn !== 0) {
    const n = turn < 0 ? after.length : turn
    const lev = after.filter((x, i) => i < n && x.t < fence), rest = after.slice(lev.length)
    // Up to the fence the knob stays where the hand left it; from the fence on the line is another hand's.
    const stopped = rest[0] && rest[0].t >= fence && fence - 1 > Math.max(to, lev.length ? lev[lev.length - 1]!.t : to) && Math.abs(last.v - post) > 0.004
    tail = [...lev.map(x => ({ ...x, v: last.v })), ...(stopped ? [{ t: fence - 1, v: last.v, bend: 0 }] : []), ...rest]
  } else {
    const c = points.findLast(x => x.t <= to)
    if (c && b && c.bend !== 0 && b.t > to + 1) tail = [...trace(points, to + 1, b.t).slice(0, -1), ...after]
    else tail = [...(Math.abs(last.v - post) > 0.004 && (!b || b.t > to + 1) ? [{ t: to + 1, v: valueAt(points, to + 1), bend: 0 }] : []), ...after]
  }
  return [...head, ...mid.map((x, i) => (i === mid.length - 1 ? { ...x, bend: 0 } : x)), ...tail]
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
 * (flat at `before`, where the knob stood), and the points of that stretch give way to the hand's. `stepped` is
 * for knobs that click from one value to the next: they jump, they do not slide.
 */
export function recordTake(p: Project, target: Target, name: string, before: number, samples: readonly Sample[], stepped = false): Project {
  return writeTake(p, target, name, before, [samples], stepped).project
}

/** What a take did: the project, whether anything is different now, and whether it went into a line that is switched off. */
export interface Taken { project: Project; changed: boolean; off: boolean }

/**
 * A take in rounds. A loop brings the play line back while the hand still holds: every time round is a round of
 * its own, in the order they were played, and a later round replaces only its own stretch of an earlier one.
 * Every clip of the line gets its part of the take; where the line has no clip, one is made. A clip or a lane
 * that is switched off is written all the same, and `off` says that it will not be heard.
 */
export function writeTake(p: Project, target: Target, name: string, before: number, rounds: readonly (readonly Sample[])[], stepped = false): Taken {
  const none: Taken = { project: p, changed: false, off: false }
  let q = automateUnder(p, target, name, before)
  const id = q.automations.find(x => sameTarget(x.target, target))?.id
  if (id === undefined) return none
  let off = false, wrote = false
  rounds.forEach((r, i) => {
    if (!r.length) return
    const end = r[r.length - 1]!.t
    // Where an earlier round begins later in the song, this round's hand ends.
    const fence = Math.min(Infinity, ...rounds.slice(0, i).filter(e => e.length && e[0]!.t > end).map(e => e[0]!.t))
    const done = writeRound(q, id, target, r, stepped, fence)
    if (!done) return
    q = done.project
    off ||= done.off
    wrote = true
  })
  if (!wrote) return none
  const mark = (x: Project) => JSON.stringify([x.automations.find(a => a.id === id)?.points, x.playlist.clips.filter(c => c.what.kind === 'automation' && c.what.automation === id)])
  return mark(p) === mark(q) ? none : { project: q, changed: true, off }
}

const isOff = (p: Project, c: Clip): boolean => c.mute || !!p.playlist.lanes[c.lane]?.mute
const ownClips = (p: Project, id: number): Clip[] => p.playlist.clips.filter(c => c.what.kind === 'automation' && c.what.automation === id).sort((x, y) => x.at - y.at)
/** The hand's value at a time inside a take. */
function handAt(samples: readonly Sample[], t: Ticks, stepped: boolean): number {
  const j = samples.findIndex(s => s.t >= t)
  if (j < 0) return samples[samples.length - 1]!.v
  const b = samples[j]!, a = samples[j - 1]
  if (!a || b.t === t) return b.v
  return stepped ? a.v : a.v + ((b.v - a.v) * (t - a.t)) / (b.t - a.t)
}
/** The part of a take between two times, with a value at both ends. */
function part(samples: readonly Sample[], from: Ticks, to: Ticks, stepped: boolean): Sample[] {
  const inner = samples.filter(s => s.t > from && s.t < to)
  return from === to ? [{ t: from, v: handAt(samples, from, stepped) }] : [{ t: from, v: handAt(samples, from, stepped) }, ...inner, { t: to, v: handAt(samples, to, stepped) }]
}

/** One round of a take, written into the clips it passed. Undefined when it changes nothing. */
function writeRound(p: Project, id: number, target: Target, samples: readonly Sample[], stepped: boolean, fence: Ticks): { project: Project; off: boolean } | undefined {
  const t0 = samples[0]!.t, t1 = samples[samples.length - 1]!.t
  const bar = barTicks(p)
  let q = p, off = false, wrote = false
  // What the engine does: at a time of the song the line belongs to the clip that began last. So every clip has
  // the song from its start to the start of the next one, and plays its curve for as long as it is.
  const put = (clipId: number, from: Ticks, to: Ticks, lead: number | null, last: boolean): void => {
    const c = q.playlist.clips.find(x => x.id === clipId)!, a = q.automations.find(x => x.id === id)!
    const local = (t: Ticks) => t - c.at + c.from
    const inside = part(samples, from, to, stepped).map(s => ({ t: local(s.t), v: clamp(s.v, 0, 1) }))
    // A clip that was made for the take starts before the hand did: until then the knob stands where the hand found it.
    if (lead !== null && lead < inside[0]!.t) inside.unshift({ t: lead, v: inside[0]!.v })
    let mid: Point[]
    if (stepped || inside.length === 1) {
      mid = []
      let now = valueAt(a.points, inside[0]!.t)
      for (const s of inside) { if (Math.abs(s.v - now) < 1e-6) continue; if (s.t > 0) mid.push({ t: s.t - 1, v: now, bend: 0 }); mid.push({ t: s.t, v: s.v, bend: 0 }); now = s.v }
      if (!mid.length) return
    } else mid = thin(inside).map(s => ({ t: s.t, v: s.v, bend: 0 }))
    const stop = Math.max(inside[inside.length - 1]!.t, mid[mid.length - 1]!.t)
    q = setPoints(q, id, splice(a.points, mid[0]!.t, stop, mid, last, fence === Infinity ? Infinity : local(fence)))
    off ||= isOff(q, c)
    wrote = true
  }
  /** A clip of the line where it has none, over a stretch of the song, with a stretch of the line that no other clip plays. */
  const make = (from: Ticks, to: Ticks, floor: Ticks, ceil: Ticks, last: boolean): void => {
    const a = q.automations.find(x => x.id === id)!
    const own = ownClips(q, id)
    const at = Math.max(floor, Math.floor(from / bar) * bar)
    let end = Math.ceil(to / bar) * bar
    if (end <= to || end <= at) end += bar
    end = Math.min(end, ceil)
    if (end <= at) return
    const used = Math.max(a.points.length ? a.points[a.points.length - 1]!.t : 0, ...own.map(c => c.from + c.len))
    const start = own.length ? (Math.ceil(used / bar) + 1) * bar : at
    let lane = own.length ? (own.findLast(c => c.at <= from) ?? own[0]!).lane : -1
    if (lane < 0 || q.playlist.clips.some(c => c.lane === lane && c.at < end && at < c.at + c.len)) [q, lane] = homeLane(q, target)
    const before = new Set(q.playlist.clips.map(c => c.id))
    q = addClip(q, { lane, at, len: end - at, from: start, what: { kind: 'automation', automation: id } })
    const made = q.playlist.clips.find(c => !before.has(c.id))!
    put(made.id, from, Math.min(to, end), start, last)
  }
  const own = ownClips(p, id)
  if (!own.length) { make(t0, t1, 0, Infinity, true) }
  else {
    if (t0 < own[0]!.at) make(t0, Math.min(t1, own[0]!.at), 0, own[0]!.at, t1 <= own[0]!.at)
    own.forEach((c, i) => {
      const next = own[i + 1]?.at ?? Infinity
      // A take that came from before this clip and ends on its first tick is not this clip's.
      if (t1 < c.at || t0 >= next || (t1 === c.at && t0 < c.at)) return
      const mine = t1 < next // the round ends in this clip's part of the song
      let end = c.at + c.len
      if (t1 >= end && end < next) {
        // The take runs on behind the clip. The clip grows to hold it, unless another clip plays that stretch of the line.
        const want = Math.min(t1 + 1, next)
        const free = !own.some(o => o.id !== c.id && o.from < c.from + (want - c.at) && c.from + c.len < o.from + o.len)
        if (free) { q = { ...q, playlist: { ...q.playlist, clips: mapWhere(q.playlist.clips, x => x.id === c.id, x => ({ ...x, len: want - x.at })) } }; end = want }
      }
      const to = Math.min(t1, end, next)
      if (to >= Math.max(t0, c.at) && t0 <= end) put(c.id, Math.max(t0, c.at), to, null, mine && t1 <= end)
      if (t1 > end && end < next && Math.max(t0, end) < next) make(Math.max(t0, end), Math.min(t1, next), end, next, mine)
    })
  }
  return wrote ? { project: q, off } : undefined
}
