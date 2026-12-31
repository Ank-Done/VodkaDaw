// The first and the last point of an automation line lie on the two ends of its clip, where the handles for the
// length are. A hand that aims at such a point means the point.
import { describe, expect, it } from 'vitest'
import type { Clip, Point } from '../../model'
import { type SongView, bendXY, grabPoint, hitBend, hitClip, laneToY, lineBox, pointXY, secondTap, yToLane } from './geo'

const view: SongView = { w: 900, h: 300, headW: 124, rulerH: 26, x0: 0, ppt: 0.02, y0: 0, laneH: 46 }
const clip = { id: 7, lane: 1, at: 0, len: 3840 * 8, from: 0, mute: false, what: { kind: 'automation', automation: 1 } } as unknown as Clip
const points: Point[] = [{ t: 0, v: 0.8, bend: 0 }, { t: 3840 * 8, v: 0.8, bend: 0 }]

describe('the points at the two ends of an automation clip', () => {
  it('the last point is taken when the hand is on it, although the end of the clip is there too', () => {
    const at = pointXY(view, clip, points[1]!)
    const hit = hitClip([clip], view, at.x - 1, at.y)
    expect(hit?.part).toBe('end')
    expect(grabPoint(points, view, clip, hit!.part, at.x - 1, at.y)).toBe(1)
  })
  it('the first point too', () => {
    const at = pointXY(view, clip, points[0]!)
    const hit = hitClip([clip], view, at.x + 1, at.y)
    expect(hit?.part).toBe('start')
    expect(grabPoint(points, view, clip, hit!.part, at.x + 1, at.y)).toBe(0)
  })
  it('the end of the clip away from the line is still the handle for its length', () => {
    const at = pointXY(view, clip, points[1]!)
    expect(grabPoint(points, view, clip, 'end', at.x - 1, at.y + 14)).toBe(-1)
  })
  it('the title is never a point: it moves the clip', () => {
    const at = pointXY(view, clip, { t: 3840, v: 1, bend: 0 })
    expect(grabPoint([{ t: 3840, v: 1, bend: 0 }], view, clip, 'title', at.x, at.y - 3)).toBe(-1)
  })
})

describe('a double click on the song', () => {
  const first = { time: 1000, x: 200, y: 80, button: 0 }
  it('is two quick presses in one place', () => {
    expect(secondTap(first, { ...first, time: 1250, x: 202 })).toBe(true)
  })
  it('is not a slow second press, one somewhere else, or one with another button', () => {
    expect(secondTap(null, first)).toBe(false)
    expect(secondTap(first, { ...first, time: 1600 })).toBe(false)
    expect(secondTap(first, { ...first, time: 1100, x: 240 })).toBe(false)
    expect(secondTap(first, { ...first, time: 1100, button: 2 })).toBe(false)
  })
})

describe('lanes with a height of their own', () => {
  // Lane 1 is a line with more room, lane 3 a line folded away.
  const v: SongView = { ...view, tall: new Map([[1, 64], [3, 20]]) }
  it('every lane starts where the one above ends', () => {
    expect([0, 1, 2, 3, 4].map(l => laneToY(v, l) - v.rulerH)).toEqual([0, 46, 110, 156, 176])
  })
  it('a place on screen is in the lane that is drawn there', () => {
    for (let lane = 0; lane < 7; lane++) {
      const top = laneToY(v, lane), next = laneToY(v, lane + 1)
      expect(yToLane(v, top)).toBe(lane)
      expect(yToLane(v, next - 1)).toBe(lane)
    }
    expect(yToLane(view, laneToY(view, 5) + 3)).toBe(5)
  })
  it('the line of a taller lane uses the room', () => {
    expect(lineBox(v, clip).height).toBe(64 - 13 - 9)
    expect(lineBox(view, clip).height).toBe(46 - 13 - 9)
  })
})

describe('the handle that bends the way between two points', () => {
  const v: SongView = { ...view, tall: new Map([[1, 64]]) }
  const slope: Point[] = [{ t: 0, v: 0, bend: 0 }, { t: 3840 * 4, v: 1, bend: 0 }, { t: 3840 * 8, v: 1, bend: 0 }]
  it('sits on the line in the middle of the way, and is hit there', () => {
    const at = bendXY(slope, v, clip, 0)!
    const a = pointXY(v, clip, slope[0]!), b = pointXY(v, clip, slope[1]!)
    expect(at.x).toBeCloseTo((a.x + b.x) / 2)
    expect(at.y).toBeCloseTo((a.y + b.y) / 2)
    expect(hitBend(slope, v, clip, at.x + 2, at.y - 2)).toBe(0)
    expect(hitBend(slope, v, clip, at.x + 20, at.y)).toBe(-1)
  })
  it('follows the bend, and a level stretch has none', () => {
    const bent = slope.map((p, i) => (i === 0 ? { ...p, bend: 1 } : p))
    expect(bendXY(bent, v, clip, 0)!.y).toBeGreaterThan(bendXY(slope, v, clip, 0)!.y + 10)
    expect(bendXY(slope, v, clip, 1)).toBeNull()
  })
})
