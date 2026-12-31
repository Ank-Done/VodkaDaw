// The line of a knob: where it is put, what it is worth at a place of the song, ready shapes, and a take by hand.
import { describe, expect, it } from 'vitest'
import { readCatalog } from '../../catalog'
import { PPQ, type Project } from '../../model'
import { starterProject } from '../../model/starter'
import { automate, automateUnder, bendFor, insertLane, lineAt, lineLanes, lineName, recordTake, removeAutomation, setPoints, shapeLine, thin, valueAt } from './automation'
import { addClip, removeClips } from './playlist'

const BAR = 4 * PPQ
const catalog = readCatalog({ effects: [{ kind: 'reverb', name: { en: 'Reverb', es: 'Reverb' }, params: [{ id: 'size', name: { en: 'Size', es: 'Tamaño' }, min: 0, max: 1 }] }] })
const lanesOf = (p: Project, lane: number) => p.playlist.clips.filter(c => c.lane === lane)
/** The first channel that has notes in a pattern that lies in the song, and the lowest lane where it plays. */
function playing(p: Project): { channel: number; lane: number } {
  for (const ch of p.channels) {
    const lanes = p.playlist.clips.filter(c => c.what.kind === 'pattern' && (p.patterns.find(x => x.id === (c.what as { pattern: number }).pattern)?.parts[String(ch.id)]?.length ?? 0) > 0).map(c => c.lane)
    if (lanes.length) return { channel: ch.id, lane: Math.max(...lanes) }
  }
  throw new Error('the starter song plays nothing')
}

describe('where a line is put', () => {
  it('gets a lane of its own right under the music of its instrument, and what lay below moves down', () => {
    const p = starterProject('en')
    const { channel, lane } = playing(p)
    const below = lanesOf(p, lane + 1).map(c => c.id)
    const q = automateUnder(p, { of: 'channel', id: channel, param: 'volumeDb' }, 'x', 0.5)
    const clip = q.playlist.clips.at(-1)!
    expect(clip).toMatchObject({ lane: lane + 1, at: 0, what: { kind: 'automation' } })
    expect(lanesOf(q, lane + 1).map(c => c.id)).toEqual([clip.id])
    expect(lanesOf(q, lane + 2).map(c => c.id)).toEqual(below)
    expect(lineLanes(q).get(lane + 1)).toBe(q.automations[0]!.id)
  })
  it('a second line of the same thing goes under the first, and asking twice changes nothing', () => {
    const p = starterProject('en')
    const { channel, lane } = playing(p)
    const one = automateUnder(p, { of: 'channel', id: channel, param: 'volumeDb' }, 'a', 0.5)
    const two = automateUnder(one, { of: 'channel', id: channel, param: 'pan' }, 'b', 0.5)
    expect(two.playlist.clips.at(-1)!.lane).toBe(lane + 2)
    expect(automateUnder(two, { of: 'channel', id: channel, param: 'pan' }, 'b', 0.1)).toBe(two)
  })
  it('a lane with a line and something else on it is not a line lane', () => {
    const p = automate(starterProject('en'), { of: 'channel', id: 1, param: 'pan' }, 'x', 0.5)
    const lane = p.playlist.clips.at(-1)!.lane
    expect(lineLanes(p).has(lane)).toBe(true)
    expect(lineLanes(addClip(p, { lane, at: 64 * BAR, len: BAR, what: { kind: 'pattern', pattern: 1 } })).has(lane)).toBe(false)
  })
  it('making room keeps the names of the lanes with their clips', () => {
    const p = starterProject('en')
    const named = { ...p, playlist: { ...p.playlist, lanes: p.playlist.lanes.map((l, i) => ({ ...l, name: `L${i}` })) } }
    const q = insertLane(named, 1)
    expect(q.playlist.lanes.map(l => l.name).slice(0, 3)).toEqual(['L0', '', 'L1'])
    expect(q.playlist.clips.filter(c => c.lane === 1)).toHaveLength(0)
  })
  it('is named after the effect and the knob', () => {
    const p = starterProject('en')
    const strip = p.mixer[1]!
    const q = { ...p, mixer: p.mixer.map(s => (s.id === strip.id ? { ...s, slots: [{ kind: 'reverb', on: true, mix: 0.3, params: {} }] } : s)) } as Project
    expect(lineName(q, { of: 'slot', strip: strip.id, slot: 0, param: 'mix' }, catalog, 'en')).toBe('Reverb: Mix')
    expect(lineName(q, { of: 'slot', strip: strip.id, slot: 0, param: 'size' }, catalog, 'es')).toBe('Reverb: Tamaño')
    expect(lineName(q, { of: 'strip', id: strip.id, param: 'volumeDb' }, catalog, 'en')).toBe(`${strip.name}: Volume`)
  })
})

describe('what a line is worth at a place of the song', () => {
  const base = automate({ ...starterProject('en'), playlist: { lanes: [], clips: [] } }, { of: 'channel', id: 1, param: 'pan' }, 'x', 0.5)
  const a = { ...base.automations[0]!, points: [{ t: 0, v: 0, bend: 0 }, { t: 4 * BAR, v: 1, bend: 0 }] }
  const clip = base.playlist.clips[0]!
  const at = (p: Project, tick: number) => lineAt(p, a, tick)
  const moved = (patch: object): Project => ({ ...base, playlist: { ...base.playlist, clips: [{ ...clip, ...patch }] } })
  it('follows the curve inside its clip, and holds the last value after it', () => {
    const p = moved({ at: 2 * BAR, len: 2 * BAR })
    expect(at(p, 3 * BAR)).toBeCloseTo(0.25)
    expect(at(p, 9 * BAR)).toBeCloseTo(0.5)
  })
  it('leaves the knob alone before its first clip, and when it is switched off', () => {
    expect(at(moved({ at: 2 * BAR }), BAR)).toBeNull()
    expect(at(moved({ mute: true }), BAR)).toBeNull()
    expect(at({ ...base, playlist: { lanes: base.playlist.lanes.map(l => ({ ...l, mute: true })), clips: [clip] } }, BAR)).toBeNull()
  })
  it('a clip that starts later in its line plays from there', () => {
    expect(at(moved({ from: 2 * BAR, len: 2 * BAR }), BAR)).toBeCloseTo(0.75)
  })
})

describe('a bend', () => {
  it('puts the middle of the way where the hand pulled it', () => {
    for (const k of [0.1, 0.3, 0.7, 0.9]) {
      const bend = bendFor(k)
      expect(valueAt([{ t: 0, v: 0, bend }, { t: 100, v: 1, bend: 0 }], 50)).toBeCloseTo(k, 2)
    }
    expect(bendFor(0.5)).toBe(0)
    expect(Math.abs(bendFor(0.0001))).toBeLessThanOrEqual(1)
  })
})

describe('ready shapes', () => {
  const p0 = automate({ ...starterProject('en'), playlist: { lanes: [], clips: [] } }, { of: 'channel', id: 1, param: 'pan' }, 'x', 0.4)
  const id = p0.automations[0]!.id
  const pts = (p: Project) => p.automations[0]!.points
  it('a rise goes from where the line stands to the top, and only inside the stretch', () => {
    const p = shapeLine(p0, id, 'rise', BAR, 2 * BAR)
    expect(valueAt(pts(p), BAR / 2)).toBeCloseTo(0.4)
    expect(valueAt(pts(p), BAR)).toBeCloseTo(0.4)
    expect(valueAt(pts(p), 1.5 * BAR)).toBeCloseTo(0.7)
    expect(valueAt(pts(p), 2 * BAR)).toBeCloseTo(1)
    expect(valueAt(pts(p), 3 * BAR)).toBeCloseTo(0.4)
  })
  it('a fall ends at the bottom, a swell comes back to where it began', () => {
    expect(valueAt(pts(shapeLine(p0, id, 'fall', 0, BAR)), BAR)).toBeCloseTo(0)
    const swell = pts(shapeLine(p0, id, 'swell', 0, 2 * BAR))
    expect(valueAt(swell, BAR)).toBeCloseTo(1)
    expect(valueAt(swell, 2 * BAR)).toBeCloseTo(0.4)
  })
  it('a wobble swings around the line once every note value', () => {
    const w = pts(shapeLine(p0, id, 'wobble', 0, BAR, PPQ))
    for (let beat = 0; beat < 4; beat++) {
      expect(valueAt(w, beat * PPQ)).toBeCloseTo(0.4)
      expect(valueAt(w, beat * PPQ + PPQ / 4)).toBeCloseTo(0.65)
      expect(valueAt(w, beat * PPQ + (3 * PPQ) / 4)).toBeCloseTo(0.15)
    }
  })
  it('on and off jumps between the value and nothing', () => {
    const o = pts(shapeLine(p0, id, 'onOff', 0, BAR, PPQ))
    expect(valueAt(o, PPQ / 4)).toBeCloseTo(0.4)
    expect(valueAt(o, (3 * PPQ) / 4)).toBeCloseTo(0)
    expect(valueAt(o, PPQ + PPQ / 4)).toBeCloseTo(0.4)
  })
  it('refuses a wobble of thousands of turns', () => {
    expect(shapeLine(p0, id, 'wobble', 0, 400 * BAR, PPQ / 4)).toBe(p0)
  })
})

describe('a take by hand', () => {
  const empty: Project = { ...starterProject('en'), playlist: { lanes: [], clips: [] } }
  const target = { of: 'channel', id: 1, param: 'pan' } as const
  /** A hand that turns a knob evenly from 0.2 to 0.8 over one bar, sixty values a second at 120 beats a minute. */
  const sweep = Array.from({ length: 121 }, (_, i) => ({ t: 2 * BAR + Math.round((i / 120) * BAR), v: 0.2 + 0.6 * (i / 120) }))
  it('thins many values to the few that make the same line', () => {
    expect(thin(sweep).length).toBeLessThanOrEqual(3)
    const wavy = Array.from({ length: 400 }, (_, i) => ({ t: i * 10, v: 0.5 + 0.4 * Math.sin(i / 20) }))
    const few = thin(wavy)
    expect(few.length).toBeLessThan(60)
    for (const s of wavy) expect(Math.abs(valueAt(few.map(x => ({ ...x, bend: 0 })), s.t) - s.v)).toBeLessThan(0.08)
  })
  it('makes the line when there was none: flat where the knob stood, then the hand, then held', () => {
    const p = recordTake(empty, target, 'x', 0.2, sweep)
    const a = p.automations[0]!
    expect(a.points.length).toBeLessThanOrEqual(5)
    expect(valueAt(a.points, BAR)).toBeCloseTo(0.2)
    expect(valueAt(a.points, 2.5 * BAR)).toBeCloseTo(0.5, 1)
    expect(valueAt(a.points, 3.5 * BAR)).toBeCloseTo(0.8)
    expect(p.playlist.clips).toHaveLength(1)
  })
  it('writes over the stretch it covers and keeps the rest of an old line', () => {
    const old = shapeLine(automate(empty, target, 'x', 0.2), 1, 'rise', 0, BAR)
    const p = recordTake(old, target, 'x', 0.2, sweep)
    const pts = p.automations[0]!.points
    expect(valueAt(pts, BAR / 2)).toBeCloseTo(valueAt(old.automations[0]!.points, BAR / 2))
    expect(valueAt(pts, 2.5 * BAR)).toBeCloseTo(0.5, 1)
  })
  it('holds the hand\'s value as far as the old line was level, and leaves what came after alone', () => {
    const old = shapeLine(automate(empty, target, 'x', 0.2), 1, 'fall', 6 * BAR, 7 * BAR)
    const pts = recordTake(old, target, 'x', 0.2, sweep).automations[0]!.points
    expect(valueAt(pts, 5 * BAR)).toBeCloseTo(0.8)
    expect(valueAt(pts, 6.5 * BAR)).toBeCloseTo(0.4)
    expect(valueAt(pts, 7 * BAR)).toBeCloseTo(0)
    expect(valueAt(pts, 8 * BAR)).toBeCloseTo(0.2)
  })
  it('grows the clip when the take runs past its end', () => {
    const short = automate(empty, target, 'x', 0.2)
    const len = short.playlist.clips[0]!.len
    const late = sweep.map(s => ({ ...s, t: s.t + len }))
    const p = recordTake(short, target, 'x', 0.2, late)
    expect(p.playlist.clips[0]!.len).toBeGreaterThan(len + 2 * BAR)
    expect(lineAt(p, p.automations[0]!, len + 3 * BAR)).toBeCloseTo(0.8)
  })
  it('a knob that clicks from value to value jumps, and one value set in one go is a step', () => {
    const p = recordTake(empty, target, 'x', 0.2, [{ t: BAR, v: 0.6 }], true)
    const pts = p.automations[0]!.points
    expect(valueAt(pts, BAR - 2)).toBeCloseTo(0.2)
    expect(valueAt(pts, BAR)).toBeCloseTo(0.6)
    expect(valueAt(pts, 3 * BAR)).toBeCloseTo(0.6)
  })
})

describe('a cut inside a bent way', () => {
  const T = { of: 'channel' as const, id: 1, param: 'pan' }
  /** One bent way over four bars, from the bottom to the top. */
  const bent = (bend: number) => setPoints(automateUnder(starterProject('en'), T, 'pan', 0), 1, [{ t: 0, v: 0, bend }, { t: 4 * BAR, v: 1, bend: 0 }])
  const outside = [0.25, 0.5, 1, 1.4, 2.1, 3, 3.5, 3.9].map(b => Math.round(b * BAR))
  const worst = (p: Project, q: Project) => Math.max(...outside.map(t => Math.abs(valueAt(p.automations[0]!.points, t) - valueAt(q.automations[0]!.points, t))))
  it('a take leaves the line outside its stretch as it was', () => {
    for (const bend of [-0.8, 0.8]) {
      const p = bent(bend)
      const samples = Array.from({ length: 21 }, (_, i) => ({ t: Math.round(1.5 * BAR + (i * BAR) / 40), v: 0.2 + i / 100 }))
      expect(worst(p, recordTake(p, T, 'pan', 0, samples))).toBeLessThan(0.01)
    }
  })
  it('a ready shape leaves the line outside its stretch as it was', () => {
    for (const bend of [-0.8, 0.8]) {
      const p = bent(bend)
      expect(worst(p, shapeLine(p, 1, 'wobble', Math.round(1.5 * BAR), 2 * BAR, PPQ / 2))).toBeLessThan(0.01)
      expect(worst(p, shapeLine(p, 1, 'fall', Math.round(1.5 * BAR), 2 * BAR))).toBeLessThan(0.01)
    }
  })
})

describe('a lane that is switched off', () => {
  const T = { of: 'channel' as const, id: 1, param: 'pan' }
  const off = (p: Project, lane: number): Project => ({ ...p, playlist: { ...p.playlist, lanes: p.playlist.lanes.map((l, i) => (i === lane ? { ...l, mute: true } : l)) } })
  it('is switched on again when the last clip of its line is removed, so the next line there is heard', () => {
    const made = automateUnder(starterProject('en'), T, 'pan', 0.9)
    const lane = made.playlist.clips.at(-1)!.lane
    const gone = removeAutomation(off(made, lane), 1)
    expect(gone.playlist.lanes[lane]!.mute).toBe(false)
    const again = automateUnder(gone, T, 'pan', 0.9)
    expect(lineAt(again, again.automations[0]!, 0)).toBeCloseTo(0.9, 5)
    // The same when the clip is deleted by hand and the line itself stays.
    const clip = made.playlist.clips.at(-1)!.id
    expect(removeClips(off(made, lane), new Set([clip])).playlist.lanes[lane]!.mute).toBe(false)
  })
  it('counts as taken: a new line does not land on it', () => {
    const made = automateUnder(starterProject('en'), T, 'pan', 0.9)
    const lane = made.playlist.clips.at(-1)!.lane
    // The lane is empty and off: the line of before was taken out without tidying, as an old project may have it.
    const empty = off({ ...made, automations: [], playlist: { ...made.playlist, clips: made.playlist.clips.filter(c => c.lane !== lane) } }, lane)
    const again = automateUnder(empty, T, 'pan', 0.9)
    expect(lineAt(again, again.automations[0]!, 0)).toBeCloseTo(0.9, 5)
    expect(again.playlist.lanes[again.playlist.clips.at(-1)!.lane]!.mute).toBe(false)
  })
})
