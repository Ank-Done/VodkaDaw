import { beforeEach, describe, expect, it } from 'vitest'
import { emptyProject } from '../model'
import { starterProject } from '../model/starter'
import { hintText } from '../app/Hints'
import { setBpm, setSwing } from './actions/project'
import { begin, cancel, during, edit, end, isDirty, isSilent, load, markSaved, nameOf, namedFor, redo, undo, useDoc } from './doc'

const bpm = () => useDoc.getState().project.bpm
beforeEach(() => load(emptyProject('t'), null))

describe('undo and redo', () => {
  it('undoes and redoes a change, and says which', () => {
    edit('tempo', p => setBpm(p, 140))
    expect(bpm()).toBe(140)
    expect(undo()).toBe('tempo')
    expect(bpm()).toBe(120)
    expect(redo()).toBe('tempo')
    expect(bpm()).toBe(140)
    expect(redo()).toBeNull()
  })
  it('makes no step of a change that changed nothing', () => {
    expect(edit('tempo', p => setBpm(p, 120))).toBe(false)
    expect(useDoc.getState().past).toHaveLength(0)
    expect(undo()).toBeNull()
  })
  it('forgets what could be redone once something new is done', () => {
    edit('a', p => setBpm(p, 100))
    undo()
    edit('b', p => setBpm(p, 90))
    expect(redo()).toBeNull()
    expect(useDoc.getState().future).toHaveLength(0)
  })
  it('makes one step of a whole drag, however far the hand went', () => {
    begin()
    for (let v = 121; v <= 180; v++) during(p => setBpm(p, v))
    expect(bpm()).toBe(180)
    expect(end('tempo')).toBe(true)
    expect(useDoc.getState().past).toHaveLength(1)
    undo()
    expect(bpm()).toBe(120)
  })
  it('works a drag out from where it began, so nothing adds up on the way', () => {
    begin()
    during(p => setBpm(p, p.bpm + 10))
    during(p => setBpm(p, p.bpm + 10))
    end('tempo')
    expect(bpm()).toBe(130)
  })
  it('leaves no trace of a drag that is cancelled or that came back to its start', () => {
    begin()
    during(p => setBpm(p, 200))
    cancel()
    expect(bpm()).toBe(120)
    begin()
    during(p => setBpm(p, 200))
    during(p => p)
    expect(end('tempo')).toBe(false)
    expect(useDoc.getState().past).toHaveLength(0)
  })
  it('merges quick repeats of the same thing, and only those', () => {
    edit('swing', p => setSwing(p, 0.1), 'swing')
    edit('swing', p => setSwing(p, 0.2), 'swing')
    edit('tempo', p => setBpm(p, 99), 'bpm')
    expect(useDoc.getState().past.map(s => s.label)).toEqual(['swing', 'tempo'])
    undo(); undo()
    expect(useDoc.getState().project.swing).toBe(0)
  })
  it('knows unsaved work', () => {
    expect(isDirty()).toBe(false)
    edit('tempo', p => setBpm(p, 77))
    expect(isDirty()).toBe(true)
    markSaved('x.vodka')
    expect(isDirty()).toBe(false)
    undo()
    expect(isDirty()).toBe(true)
  })
})

describe('what the song is called on screen', () => {
  const unnamed = { ...emptyProject('t'), name: '' }
  it('is the name it was given', () => {
    expect(nameOf({ project: { ...unnamed, name: 'Night Press' }, path: 'C:\\Music\\np-final.vodka' })).toBe('Night Press')
  })
  it('is the name of its file when it was saved without one, accents and spaces kept', () => {
    expect(nameOf({ project: unnamed, path: 'C:\\Users\\x\\Music\\Mi canción de prueba.vodka' })).toBe('Mi canción de prueba')
    expect(nameOf({ project: unnamed, path: '/home/x/music/demo.v2.vodka' })).toBe('demo.v2')
  })
  it('is empty for a song that has neither', () => {
    expect(nameOf({ project: unnamed, path: null })).toBe('')
  })
})

describe('a song that goes out to a game', () => {
  it('keeps the name it was given', () => {
    const p = { ...emptyProject('t'), name: 'Noche' }
    expect(namedFor(p, 'C:\\music\\otra cosa.rtsong')).toBe(p)
  })
  it('takes the name of its file when it has none: the game lists it by that', () => {
    const p = { ...emptyProject('t'), name: '' }
    expect(namedFor(p, 'C:\\music\\Para el juego ñ.rtsong').name).toBe('Para el juego ñ')
    expect(namedFor(p, '/home/x/loop.v2.rtsong').name).toBe('loop.v2')
  })
})

describe('the first hint', () => {
  it('praises the loop of the first start, which is one', () => {
    expect(isSilent(starterProject('es'))).toBe(false)
    expect(hintText(0, false, 'hint.steps')).toBe('hint.steps')
  })
  it('does not call a song without a note a finished loop', () => {
    expect(isSilent(emptyProject('t'))).toBe(true)
    expect(hintText(0, true, 'hint.steps')).toBe('hint.stepsEmpty')
  })
  it('leaves the later hints as they are', () => {
    expect(hintText(1, true, 'hint.steps')).toBe('hint.steps')
  })
})
