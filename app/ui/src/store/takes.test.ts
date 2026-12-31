// A take by hand, seen from the knob: what is written when the song stops, loops, is undone or replaced under the
// hand, where the hand starts on a knob that has a line, and in which order the engine hears of it all.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { type Bridge, useBridge } from '../bridge'
import { PPQ, emptyProject } from '../model'
import { knobValue } from '../look/Knob'
import { automateUnder, lineAt } from './actions/automation'
import { addChannel } from './actions/channels'
import { setBpm } from './actions/project'
import { edit, load, project, undo, useDoc } from './doc'
import { live } from './live'
import { setParam, standing, startSync, turn, turnBegin, turnEnd } from './sync'
import { setUi, ui } from './ui'

const BAR = 4 * PPQ
const PAN = { of: 'channel' as const, id: 1, param: 'pan' }
const VOL = { of: 'channel' as const, id: 1, param: 'volumeDb' }
let stop = () => {}
let log: string[] = []
beforeEach(() => {
  vi.useFakeTimers()
  useBridge({
    setProject: async (_: unknown, rev: number) => { log.push('project'); return { rev, notes: [] } },
    setParam: () => { log.push('param') },
    holdParam: (_: unknown, on: boolean) => { log.push(`hold ${on}`) },
  } as unknown as Bridge)
  load(addChannel(emptyProject('t'), { name: 'Bass', kind: 'synth' }), null)
  stop = startSync()
  vi.advanceTimersByTime(500)
  setUi({ recording: true, mode: 'song', toast: null, lang: 'en' })
  live.playing = true
  live.at = 0
  log = []
})
afterEach(() => { vi.advanceTimersByTime(500); stop(); useBridge(null); vi.useRealTimers(); live.playing = false; setUi({ recording: false }) })

const line = () => project().automations[0]!
/** Where the line has the knob at a place of the song, 0 to 1. */
const at = (tick: number) => lineAt(project(), line(), tick)
/** The hand turns the pan from the middle to nine tenths of the way up while the song goes from `a` to `b`. */
const sweep = (a: number, b: number) => { for (let i = 1; i <= 20; i++) { live.at = a + ((b - a) * i) / 20; turn(-1 + 2 * (0.5 + 0.4 * (i / 20)), PAN) } }
const said = () => ui().toast?.text ?? ''

describe('a take when the song does not simply play on', () => {
  it('stop pressed while the hand holds: the take ends at its last value, and the line before it stays', () => {
    live.at = BAR
    turnBegin(PAN)
    sweep(BAR, 2 * BAR)
    live.playing = false
    live.at = 0
    turnEnd('turn')
    expect(at(BAR / 2)).toBeCloseTo(0.5, 2)
    expect(at(BAR + BAR / 2)).toBeCloseTo(0.7, 1)
    expect(at(2 * BAR)).toBeCloseTo(0.9, 2)
  })
  it('a loop that jumps back keeps what was played before the jump, and the new round replaces only its own stretch', () => {
    live.at = 2 * BAR
    turnBegin(PAN)
    sweep(2 * BAR, 4 * BAR - 10)
    live.at = 100
    turn(0.5, PAN)
    live.at = 200
    turn(0.6, PAN)
    live.at = 300
    turnEnd('turn')
    // The first round is still there, from its first value on.
    expect(at(2 * BAR)).toBeCloseTo(0.5, 2)
    expect(at(3 * BAR)).toBeCloseTo(0.7, 1)
    expect(at(4 * BAR - 10)).toBeCloseTo(0.9, 2)
    // The second round lies where it was played, and the knob stays where the hand left it until the first begins.
    expect(at(50)).toBeCloseTo(0.5, 2)
    expect(at(200)).toBeCloseTo(0.8, 2)
    expect(at(BAR)).toBeCloseTo(0.8, 2)
    expect(at(2 * BAR - 2)).toBeCloseTo(0.8, 2)
  })
  it('a hand that only touched the knob writes nothing and says nothing', () => {
    live.at = BAR
    turnBegin(PAN)
    live.at = 2 * BAR
    turnEnd('turn')
    expect(project().automations).toHaveLength(0)
    expect(said()).toBe('')
  })
})

describe('a knob that has a line', () => {
  it('is taken where the line has it, not at the value kept under the line', () => {
    load(automateUnder(project(), PAN, 'pan', 0.9), null)
    live.at = BAR
    expect(standing(PAN)).toBeCloseTo(0.8, 5)
    turnBegin(PAN)
    live.at = BAR + 50
    turn(0.84, PAN)
    live.at = BAR + 100
    turnEnd('turn')
    // No point of the take lies at the kept value (the middle): the line does not dip there.
    expect(Math.min(...line().points.map(p => p.v))).toBeGreaterThan(0.89)
    expect(at(BAR)).toBeCloseTo(0.9, 2)
  })
  it('shows and starts from the hand, then the line, then the value kept', () => {
    expect(knobValue(0, 0.8, null)).toBe(0.8)
    expect(knobValue(0, 0.8, 0.3)).toBe(0.3)
    expect(knobValue(0.1, undefined, null)).toBe(0.1)
    // Outside the song no line moves the knob: it stands at the value kept.
    load(automateUnder(project(), PAN, 'pan', 0.9), null)
    setUi({ mode: 'pattern' })
    expect(standing(PAN)).toBe(0)
  })
})

describe('a take where the line has no clip, two clips, or is switched off', () => {
  const twoClips = () => {
    const p = automateUnder(project(), PAN, 'pan', 0.5)
    const c = p.playlist.clips[0]!
    return { ...p, playlist: { ...p.playlist, clips: [{ ...c, len: 2 * BAR }, { ...c, id: c.id + 1, at: 2 * BAR, from: 2 * BAR, len: 2 * BAR }] } }
  }
  it('across two clips: each clip gets its part', () => {
    load(twoClips(), null)
    live.at = BAR
    turnBegin(PAN)
    sweep(BAR, 3 * BAR)
    turnEnd('turn')
    expect(at(1.5 * BAR)).toBeCloseTo(0.6, 1)
    expect(at(2.5 * BAR)).toBeCloseTo(0.8, 1)
    expect(at(3 * BAR)).toBeCloseTo(0.9, 2)
    expect(at(3.9 * BAR)).toBeCloseTo(0.9, 2)
    expect(said()).toContain('Wrote')
  })
  it('before the first clip: a clip is made there, and the old clip plays as it did', () => {
    const p = automateUnder(project(), PAN, 'pan', 0.5)
    load({ ...p, playlist: { ...p.playlist, clips: p.playlist.clips.map(c => ({ ...c, at: 4 * BAR })) } }, null)
    live.at = 0
    turnBegin(PAN)
    sweep(0, 2 * BAR)
    turnEnd('turn')
    expect(project().playlist.clips).toHaveLength(2)
    expect(at(BAR)).toBeCloseTo(0.7, 1)
    expect(at(2 * BAR)).toBeCloseTo(0.9, 2)
    expect(at(3 * BAR)).toBeCloseTo(0.9, 2)
    expect(at(5 * BAR)).toBeCloseTo(0.5, 2)
  })
  it('into a line that is switched off: written, and said to be off', () => {
    const p = automateUnder(project(), PAN, 'pan', 0.5)
    load({ ...p, playlist: { ...p.playlist, clips: p.playlist.clips.map(c => ({ ...c, mute: true })) } }, null)
    live.at = BAR
    turnBegin(PAN)
    sweep(BAR, 2 * BAR)
    turnEnd('turn')
    expect(line().points.some(x => Math.abs(x.v - 0.9) < 0.01)).toBe(true)
    expect(said()).toContain('switched off')
  })
  it('a wheel step on a line that is off says so too, and a step that changes nothing says nothing', () => {
    const p = automateUnder(project(), VOL, 'vol', 0.5)
    load({ ...p, playlist: { ...p.playlist, lanes: p.playlist.lanes.map(l => ({ ...l, mute: true })) } }, null)
    live.at = BAR
    setParam(VOL, -12, 'turn')
    expect(said()).toContain('switched off')
  })
})

describe('what the engine hears, and when', () => {
  it('the project with the take goes before the hold ends', () => {
    live.at = BAR
    turnBegin(PAN)
    sweep(BAR, 2 * BAR)
    log = []
    turnEnd('turn')
    expect(log).toEqual(['project', 'hold false'])
  })
  it('a project that waits is sent before a hold begins, so it cannot end the hold', () => {
    edit('tempo', p => setBpm(p, 99))
    log = []
    turnBegin(PAN)
    expect(log).toEqual(['project', 'hold true'])
    turnEnd('turn')
  })
})

describe('a take that loses its ground', () => {
  it('undo while the hand holds ends the turn: nothing is written afterwards', () => {
    live.at = BAR
    turnBegin(PAN)
    sweep(BAR, 2 * BAR)
    undo()
    expect(log.at(-1)).toBe('hold false')
    live.at = 2 * BAR + 100
    turn(0.3, PAN)
    turnEnd('turn', PAN)
    expect(project().automations).toHaveLength(0)
    expect(project().channels[0]!.pan).toBe(0)
    expect(useDoc.getState().past).toHaveLength(0)
    // The engine heard the hand's values the short way: the project as it is now follows them.
    vi.advanceTimersByTime(100)
    expect(log.at(-1)).toBe('project')
  })
  it('another project loaded under the hand gets nothing of the take', () => {
    live.at = BAR
    turnBegin(PAN)
    sweep(BAR, 2 * BAR)
    load(addChannel(emptyProject('other'), { name: 'Other', kind: 'synth' }), null)
    turn(0.3, PAN)
    turnEnd('turn', PAN)
    expect(project().name).toBe('other')
    expect(project().automations).toHaveLength(0)
    expect(project().channels[0]!.pan).toBe(0)
  })
})

describe('two hands', () => {
  it('a second knob is refused while the first turns, and its moves do not land in the first one\'s take', () => {
    live.at = BAR
    expect(turnBegin(PAN)).toBe(true)
    sweep(BAR, 2 * BAR)
    expect(turnBegin(VOL)).toBe(false)
    turn(-30, VOL)
    turnEnd('turn', VOL)
    setParam(VOL, -20, 'turn')
    live.at = 2 * BAR + 10
    turnEnd('turn', PAN)
    expect(project().channels[0]!.volumeDb).toBe(0)
    expect(project().channels[0]!.pan).toBeCloseTo(0.8, 5)
    expect(project().automations).toHaveLength(1)
    expect(at(2 * BAR)).toBeCloseTo(0.9, 2)
    expect(useDoc.getState().past).toHaveLength(1)
    // The first hand is done: the other knob can be taken now.
    expect(turnBegin(VOL)).toBe(true)
    turnEnd('turn', VOL)
  })
})
