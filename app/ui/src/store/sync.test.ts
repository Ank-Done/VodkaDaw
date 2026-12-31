import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { type Bridge, useBridge } from '../bridge'
import { emptyProject } from '../model'
import { addChannel } from './actions/channels'
import { setBpm } from './actions/project'
import { edit, load, useDoc } from './doc'
import { flush, setParam, startSync, turn, turnBegin, turnEnd } from './sync'

let sent: number[] = []
let params: [unknown, number][] = []
let stop = () => {}
beforeEach(() => {
  vi.useFakeTimers()
  sent = []; params = []
  useBridge({ setProject: async (p: { bpm: number }, rev: number) => { sent.push(p.bpm); return { rev, notes: [] } }, setParam: (t: unknown, v: number) => { params.push([t, v]) } } as unknown as Bridge)
  load(addChannel(emptyProject('t'), { name: 'Bass', kind: 'synth' }), null)
  stop = startSync()
  vi.advanceTimersByTime(1000)
  sent = []
})
afterEach(() => { stop(); useBridge(null); vi.useRealTimers() })

describe('sending to the engine', () => {
  it('sends the project at most 20 times a second, and always the newest', () => {
    for (let ms = 0; ms < 1000; ms += 5) { edit('tempo', p => setBpm(p, 60 + ms / 5), 'bpm'); vi.advanceTimersByTime(5) }
    vi.advanceTimersByTime(100)
    expect(sent.length).toBeGreaterThan(10)
    expect(sent.length).toBeLessThanOrEqual(21)
    expect(sent.at(-1)).toBe(useDoc.getState().project.bpm)
  })
  it('sends a knob that is being turned the short way, and the project once the hand lets go', () => {
    const target = { of: 'channel' as const, id: 1, param: 'cutoff' }
    turnBegin(target)
    for (let v = 100; v <= 2000; v += 100) { turn(v); vi.advanceTimersByTime(10) }
    expect(params).toHaveLength(20)
    expect(sent).toHaveLength(0)
    turnEnd('turn')
    vi.advanceTimersByTime(60)
    expect(sent).toHaveLength(1)
    expect(useDoc.getState().past).toHaveLength(1)
    expect(useDoc.getState().project.channels[0]!.instrument.params.cutoff).toBe(2000)
  })
  it('sends a typed value both ways at once', () => {
    setParam({ of: 'channel', id: 1, param: 'volumeDb' }, -6, 'turn')
    expect(params).toEqual([[{ of: 'channel', id: 1, param: 'volumeDb' }, -6]])
    flush()
    expect(sent).toHaveLength(1)
  })
})
