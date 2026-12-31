// Where things are in the song view and what lies under the mouse. Plain arithmetic, so it is tested.
import type { Clip, Point, Ticks } from '../../model'

export interface SongView {
  w: number
  h: number
  /** The names of the lanes on the left, the ruler with bars and markers on top. */
  headW: number
  rulerH: number
  x0: Ticks
  ppt: number
  /** Pixels scrolled down. */
  y0: number
  laneH: number
}
export type SongRegion = 'ruler' | 'heads' | 'lanes' | 'corner'
/** The strip on top of every clip that carries its name; on an automation clip it is the handle to move it by. */
export const TITLE = 13

export const tickToX = (v: SongView, t: Ticks): number => v.headW + (t - v.x0) * v.ppt
export const xToTick = (v: SongView, x: number): Ticks => v.x0 + (x - v.headW) / v.ppt
export const laneToY = (v: SongView, lane: number): number => v.rulerH + lane * v.laneH - v.y0
export const yToLane = (v: SongView, y: number): number => Math.floor((y - v.rulerH + v.y0) / v.laneH)
export function regionAt(v: SongView, x: number, y: number): SongRegion {
  if (y < v.rulerH) return x < v.headW ? 'corner' : 'ruler'
  return x < v.headW ? 'heads' : 'lanes'
}
export function fitSong(v: SongView, length: Ticks, lanes: number): SongView {
  const x0 = Math.max(0, Math.min(v.x0, Math.max(0, length - ((v.w - v.headW) / v.ppt) * 0.25)))
  const y0 = Math.max(0, Math.min(v.y0, Math.max(0, lanes * v.laneH - (v.h - v.rulerH) + 24)))
  return x0 === v.x0 && y0 === v.y0 ? v : { ...v, x0, y0 }
}
export function zoomSong(v: SongView, x: number, factor: number): SongView {
  const ppt = Math.min(0.4, Math.max(0.0015, v.ppt * factor))
  const tick = xToTick(v, x)
  return { ...v, ppt, x0: tick - (x - v.headW) / ppt }
}

export interface ClipHit { id: number; part: 'body' | 'start' | 'end' | 'title' }
/** The clip under a place. The one drawn last lies on top. Its two ends are handles when it is wide enough. */
export function hitClip(clips: readonly Clip[], v: SongView, x: number, y: number): ClipHit | null {
  if (regionAt(v, x, y) !== 'lanes') return null
  const lane = yToLane(v, y)
  for (let i = clips.length - 1; i >= 0; i--) {
    const c = clips[i]!
    if (c.lane !== lane) continue
    const left = tickToX(v, c.at), width = Math.max(4, c.len * v.ppt)
    if (x < left || x >= left + width) continue
    const edge = width >= 18 ? 6 : 0
    const part = x >= left + width - edge ? 'end' : x < left + edge ? 'start' : y - laneToY(v, lane) < TITLE + 2 ? 'title' : 'body'
    return { id: c.id, part }
  }
  return null
}
export function clipsInRect(clips: readonly Clip[], v: SongView, xa: number, ya: number, xb: number, yb: number): Set<number> {
  const t0 = xToTick(v, Math.min(xa, xb)), t1 = xToTick(v, Math.max(xa, xb))
  const l0 = yToLane(v, Math.min(ya, yb)), l1 = yToLane(v, Math.max(ya, yb))
  return new Set(clips.filter(c => c.lane >= l0 && c.lane <= l1 && c.at < t1 && c.at + c.len > t0).map(c => c.id))
}

/** The part of an automation clip where its line is drawn: below the title, with a little air. */
export function lineBox(v: SongView, c: Clip): { top: number; height: number } {
  return { top: laneToY(v, c.lane) + TITLE + 4, height: Math.max(4, v.laneH - TITLE - 9) }
}
export function pointXY(v: SongView, c: Clip, p: Point): { x: number; y: number } {
  const box = lineBox(v, c)
  return { x: tickToX(v, c.at + p.t - c.from), y: box.top + (1 - p.v) * box.height }
}
/** A place on screen as a point of the automation: its time counted like the points are, its value 0 to 1. */
export function pointAt(v: SongView, c: Clip, x: number, y: number): { t: Ticks; v: number } {
  const box = lineBox(v, c)
  return { t: Math.max(0, Math.round(xToTick(v, x) - c.at + c.from)), v: Math.min(1, Math.max(0, 1 - (y - box.top) / box.height)) }
}
export function hitPoint(points: readonly Point[], v: SongView, c: Clip, x: number, y: number): number {
  let best = -1, near = 8
  points.forEach((p, i) => { const at = pointXY(v, c, p); const d = Math.hypot(at.x - x, at.y - y); if (d < near) { near = d; best = i } })
  return best
}
/**
 * The point of an automation line that a hand at this place means, or -1. `part` is the part of the clip that lies
 * there. The first and the last point sit on the two ends of the clip, where the handles for its length are: a hand
 * on such a point means the point. The title is never a point: it is what the clip is moved by.
 */
export function grabPoint(points: readonly Point[], v: SongView, c: Clip, part: ClipHit['part'], x: number, y: number): number {
  return part === 'title' ? -1 : hitPoint(points, v, c, x, y)
}

/** A pointer that goes down, as far as counting clicks needs it. */
export interface Tap { time: number; x: number; y: number; button: number }
/**
 * Whether this is the second of two quick presses in one place. A pointer going down carries no count of clicks
 * (the browser gives that number only with the click that follows), so it is counted here.
 */
export function secondTap(last: Tap | null, now: Tap): boolean {
  return !!last && now.button === last.button && now.time - last.time <= 450 && Math.abs(now.x - last.x) <= 4 && Math.abs(now.y - last.y) <= 4
}
