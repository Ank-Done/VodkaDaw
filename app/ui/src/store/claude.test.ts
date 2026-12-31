import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { type Bridge, type ClaudeAsk, useBridge } from '../bridge'
import { emptyProject } from '../model'
import { addChannel } from './actions/channels'
import { setBpm } from './actions/project'
import { MARK, answer, startClaude, switchClaude, useClaude } from './claude'
import { begin, during, edit, isDirty, load, markSaved, undo, useDoc } from './doc'
import { setUi, ui } from './ui'

let hear: (ask: ClaudeAsk) => void = () => {}
let answers: [number, unknown, string | null][] = []
let switched: boolean[] = []
let saved: string[] = []
beforeEach(() => {
  answers = []; switched = []; saved = []
  useBridge({
    real: true,
    transport: () => {},
    setProject: async (_p: unknown, rev: number) => ({ rev, notes: [] }),
    on: (_event: string, fn: (ask: ClaudeAsk) => void) => { hear = fn; return () => {} },
    linkAnswer: (id: number, ok: unknown, error: string | null) => { answers.push([id, ok, error]) },
    linkSwitch: (on: boolean) => { switched.push(on) },
    saveProject: async (_p: unknown, path: string) => { saved.push(path); return path },
    openProject: async (path: string) => ({ project: { ...emptyProject('opened'), bpm: 99 }, path }),
  } as unknown as Bridge)
  load(addChannel(emptyProject('mine'), { name: 'Bass', kind: 'synth' }), null)
  useClaude.setState({ on: true, here: false, working: false })
})
afterEach(() => useBridge(null))
const get = async () => (await answer({ do: 'get' })) as { project: ReturnType<typeof emptyProject>; rev: number; dirty: boolean; path: string }

describe("Claude's link in the page", () => {
  it('takes a changed song as one step of undo that names Claude', async () => {
    setUi({ dialog: 'start' })
    const got = await get()
    expect(got.project.name).toBe('mine')
    expect(ui().dialog).toBe('start') // reading moves nothing
    const made = (await answer({ do: 'apply', project: { ...got.project, bpm: 140 }, label: 'song settings', rev: got.rev })) as { rev: number }
    expect(useDoc.getState().project.bpm).toBe(140)
    expect(ui().dialog).toBeNull() // the start page no longer covers what Claude wrote
    expect(made.rev).toBe(got.rev + 1)
    expect(useDoc.getState().past.at(-1)?.label).toBe(`${MARK}song settings`)
    // The person's Ctrl+Z takes the whole order back in one step.
    expect(undo()).toBe(`${MARK}song settings`)
    expect(useDoc.getState().project.bpm).toBe(120)
  })

  it('never writes over what the person did in the meantime', async () => {
    const got = await get()
    edit('tempo', p => setBpm(p, 90))
    await expect(answer({ do: 'apply', project: { ...got.project, bpm: 140 }, label: 'x', rev: got.rev })).rejects.toThrow('changed')
    expect(useDoc.getState().project.bpm).toBe(90)
    // A knob in the person's hand: the song is theirs until they let go.
    const now = await get()
    begin(); during(p => setBpm(p, 91))
    await expect(answer({ do: 'apply', project: now.project, label: 'x', rev: useDoc.getState().rev })).rejects.toThrow('changed')
  })

  it('refuses what is no project, and repairs what is nearly one', async () => {
    const got = await get()
    await expect(answer({ do: 'apply', project: { nonsense: true }, rev: got.rev })).rejects.toThrow('not one it understands')
    const fixed = (await answer({ do: 'apply', project: { ...got.project, bpm: 9000 }, label: 'x', rev: got.rev })) as { fixed: number }
    expect(fixed.fixed).toBeGreaterThan(0)
    expect(useDoc.getState().project.bpm).toBeLessThanOrEqual(300)
  })

  it("takes back Claude's own step only", async () => {
    const got = await get()
    await answer({ do: 'apply', project: { ...got.project, bpm: 140 }, label: 'tempo', rev: got.rev })
    edit('tempo', p => setBpm(p, 90))
    await expect(answer({ do: 'undo' })).rejects.toThrow('made by the person')
    undo()
    expect(((await answer({ do: 'undo' })) as { label: string }).label).toBe('tempo')
    expect(useDoc.getState().project.bpm).toBe(120)
  })

  it('does not throw unsaved work away for a new or another song', async () => {
    edit('tempo', p => setBpm(p, 90))
    expect(isDirty()).toBe(true)
    await expect(answer({ do: 'new', project: emptyProject('fresh') })).rejects.toThrow('not saved')
    await expect(answer({ do: 'open', path: 'C:/x/other.vodka' })).rejects.toThrow('not saved')
    await expect(answer({ do: 'save' })).rejects.toThrow('no file yet')
    expect(((await answer({ do: 'save', path: 'C:/x/mine.vodka' })) as { path: string; dirty: boolean })).toMatchObject({ path: 'C:/x/mine.vodka', dirty: false })
    expect(saved).toEqual(['C:/x/mine.vodka'])
    await answer({ do: 'new', project: emptyProject('fresh') })
    expect(useDoc.getState().project.name).toBe('fresh')
    expect(isDirty()).toBe(true) // a new song lies in no file yet
    markSaved('C:/x/fresh.vodka')
    await answer({ do: 'open', path: 'C:/x/other.vodka' })
    expect(useDoc.getState().project.bpm).toBe(99)
  })

  it('never opens the door at the start when the person switched it off', () => {
    useClaude.setState({ on: false })
    startClaude()
    expect(switched).toEqual([false])
  })

  it('refuses an order that does not say which state of the song it was made from', async () => {
    const got = await get()
    await expect(answer({ do: 'apply', project: { ...got.project, bpm: 140 }, label: 'x' })).rejects.toThrow('changed')
    expect(useDoc.getState().project.bpm).toBe(120)
  })

  it('answers the program, shows that Claude works, and has a switch', async () => {
    startClaude()
    expect(switched).toEqual([true]) // the program keeps its door shut until the page says the switch is on
    hear({ guests: 1 })
    expect(useClaude.getState().here).toBe(true)
    hear({ id: 7, do: 'get' })
    expect(useClaude.getState().working).toBe(true)
    await Promise.resolve(); await Promise.resolve()
    expect(answers[0]?.[0]).toBe(7)
    expect(answers[0]?.[2]).toBeNull()
    hear({ id: 8, do: 'undo' })
    await Promise.resolve(); await Promise.resolve()
    expect(answers[1]?.[2]).toContain('made by the person')
    switchClaude(false)
    expect(switched).toEqual([true, false])
    expect(useClaude.getState()).toMatchObject({ on: false, working: false })
    hear({ guests: 0 })
    expect(useClaude.getState().here).toBe(false)
  })
})
