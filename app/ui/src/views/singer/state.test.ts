import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { type Bridge, useBridge } from '../../bridge'
import { type Project, type Sample, PPQ, emptyProject } from '../../model'
import { setBpm } from '../../store/actions/project'
import { begin, during, edit, end, load, project, undo } from '../../store/doc'
import { show } from '../../store/files'
import { setUi, ui } from '../../store/ui'
import type { SingJob, SungSound } from './link'
import { addLine, lineOf, offTempo, removeLine, setLine } from './ops'
import { setSing, sing, singNow } from './state'

const BAR = 4 * PPQ
const note = (t: number, w: string) => ({ t, d: PPQ, n: 60, w })
const sample = (id: number): Sample => ({ id, name: 'Voz', file: `samples/${id}.flac`, rate: 44_100, channels: 1, frames: 44_100 * 4 })
const song = (name: string): Project => setLine(addLine({ ...emptyProject(name), bpm: 120 }, 'Coro', 2 * BAR), 1, l => ({ ...l, notes: [note(0, 'la'), note(PPQ, 'lu-'), note(2 * PPQ, 'na')] }))

/** The singing program, held by the test: it answers when the test says so. */
let jobs: SingJob[] = []
let answer: (sound: SungSound) => void = () => {}
let fail: (why: Error) => void = () => {}
let stops = 0
const sung = (id: number): SungSound => ({ sample: sample(id), peaks: [0, 0], leadMs: 2000, ms: 4000 })
const tick = () => new Promise(done => setTimeout(done, 0))

beforeEach(() => {
  jobs = []; stops = 0
  setUi({ lang: 'en', toast: null })
  useBridge({
    transport: () => {}, setProject: async (_p: unknown, rev: number) => ({ rev, notes: [] }), setParam: () => {},
    singer: { sing: (job: SingJob) => { jobs.push(job); return new Promise<SungSound>((yes, no) => { answer = yes; fail = no }) }, stop: () => { stops++; fail(new Error('stopped')) } },
  } as unknown as Bridge)
  load(song('mine'), null)
  setSing({ line: 1, run: null })
})
afterEach(() => { useBridge(null); vi.useRealTimers() })

describe('a take that comes back from the singing program', () => {
  it('goes into the song it was sung for', async () => {
    const run = singNow()
    expect(sing().run).not.toBeNull()
    answer(sung(5))
    await run
    expect(project().playlist.clips.map(c => c.what.kind === 'audio' && c.what.sample)).toEqual([5])
    expect([sing().run, ui().toast?.text.startsWith('Sung')]).toEqual([null, true])
    undo()
    expect(project().playlist.clips).toEqual([])
  })

  it('is dropped when another song took the window meanwhile, and nothing says "Sung"', async () => {
    const run = singNow()
    // The other song has a line with the same number, sung before: its voice must stay its own.
    const theirs = { ...song('theirs'), samples: [sample(40)] }
    load(theirs, null)
    const before = project()
    const said = ui().toast
    answer(sung(5))
    await run
    expect(project()).toBe(before)
    expect([ui().toast, sing().run]).toEqual([said, null])
  })

  it('is dropped when its line is gone', async () => {
    const run = singNow()
    edit('remove', p => removeLine(p, 1))
    const before = project()
    answer(sung(5))
    await run
    expect(project()).toBe(before)
  })

  it('has the singer stopped when a project is opened or a new one begins', async () => {
    const run = singNow()
    show(emptyProject('next'), null)
    await run
    expect(stops).toBe(1)
    expect([project().name, project().playlist.clips, sing().run]).toEqual(['next', [], null])
  })

  it('waits until the hand is off the song', async () => {
    const run = singNow()
    // The person drags something while the take arrives: the drag goes on from where it began.
    begin()
    during(p => ({ ...p, name: 'dragging' }))
    answer(sung(5))
    await tick(); await tick()
    expect(project().playlist.clips).toEqual([])
    during(p => ({ ...p, name: 'dragged' }))
    end('drag')
    await run
    expect([project().name, project().playlist.clips.length]).toEqual(['dragged', 1])
    // Two steps, each undone on its own.
    undo()
    expect([project().name, project().playlist.clips.length]).toEqual(['dragged', 0])
    undo()
    expect(project().name).toBe('mine')
  })

  it('belongs to the tempo the song had when the singing began', async () => {
    const run = singNow()
    edit('tempo', p => setBpm(p, 60))
    answer(sung(5))
    await run
    const line = lineOf(project(), 1)!
    expect([jobs[0]!.bpm, line.sungBpm, offTempo(project(), line)]).toEqual([120, 120, true])
    expect(project().playlist.clips[0]!.at).toBe(BAR) // one bar of breath before the line, as counted at 120
  })

  it('sends the words as whole letters, whatever way the file wrote them', async () => {
    edit('words', p => setLine(p, 1, l => ({ ...l, notes: [note(0, 'año'.normalize('NFD'))] })))
    const run = singNow()
    answer(sung(5))
    await run
    expect(jobs[0]!.notes.map(n => n.w)).toEqual(['año'])
  })
})
