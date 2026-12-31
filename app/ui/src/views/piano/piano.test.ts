import { describe, expect, it } from 'vitest'
import { type Note, PPQ, STEP } from '../../model'
import { addNotes, copyNotes, drawVelocities, dropNotes, liftNotes, moveNotes, quantize, removeNotes, repeatNotes, resizeNotes } from './edit'
import { type PianoView, firstVisible, fit, hitNote, noteToY, notesInRect, regionAt, tickToX, velAt, velToY, xToTick, yToNote, zoomAt } from './hit'

const view: PianoView = { w: 1000, h: 600, keysW: 56, rulerH: 22, velH: 76, x0: 0, ppt: 0.1, top: 72, rowH: 16 }
const note = (t: number, n: number, d = STEP, v = 0.8): Note => ({ t, d, n, v })

describe('where things are', () => {
  it('turns ticks into pixels and back', () => {
    expect(tickToX(view, 0)).toBe(56)
    expect(tickToX(view, PPQ)).toBeCloseTo(152)
    expect(xToTick(view, tickToX(view, 1234))).toBeCloseTo(1234)
  })
  it('gives each note its row, also while a row is half scrolled away', () => {
    expect(noteToY(view, 72)).toBe(22)
    expect(yToNote(view, 22)).toBe(72)
    expect(yToNote(view, 37.9)).toBe(72)
    expect(yToNote(view, 38)).toBe(71)
    const half = { ...view, top: 72.5 }
    expect(yToNote(half, 22)).toBe(73)
    expect(yToNote(half, 31)).toBe(72)
  })
  it('knows ruler, keys, grid and velocities apart', () => {
    expect(regionAt(view, 300, 5)).toBe('ruler')
    expect(regionAt(view, 10, 100)).toBe('keys')
    expect(regionAt(view, 300, 100)).toBe('grid')
    expect(regionAt(view, 300, 560)).toBe('vel')
  })
  it('zooms around the mouse: the tick under it stays under it', () => {
    const z = zoomAt(view, 400, 1.25)
    expect(xToTick(z, 400)).toBeCloseTo(xToTick(view, 400))
    expect(z.ppt).toBeCloseTo(0.125)
  })
  it('never scrolls before the start or above the highest note', () => {
    expect(fit({ ...view, x0: -50, top: 300 }, 4 * PPQ)).toMatchObject({ x0: 0, top: 127 })
  })
  it('reads velocities off the lane and puts them back', () => {
    expect(velAt(view, velToY(view, 0.6))).toBeCloseTo(0.6)
    expect(velAt(view, 0)).toBe(1)
  })
})

describe('what is under the mouse', () => {
  const notes = [note(0, 72, PPQ), note(PPQ, 70, PPQ), note(PPQ, 70, STEP)]
  it('finds the body and the end of a note', () => {
    expect(hitNote(notes, view, 60, 30)).toEqual({ index: 0, part: 'body' })
    expect(hitNote(notes, view, 56 + 96 - 3, 30)).toEqual({ index: 0, part: 'end' })
    expect(hitNote(notes, view, 56 + 97, 30)).toBeNull()
    expect(hitNote(notes, view, 60, 46)).toBeNull()
  })
  it('takes the note that lies on top', () => {
    expect(hitNote(notes, view, tickToX(view, PPQ) + 4, noteToY(view, 70) + 3)?.index).toBe(2)
    expect(hitNote(notes, view, tickToX(view, PPQ) + 60, noteToY(view, 70) + 3)?.index).toBe(1)
  })
  it('lets a very short note still be caught', () => {
    expect(hitNote([note(0, 72, 5)], view, 58, 30)?.index).toBe(0)
  })
  it('selects what a frame touches', () => {
    const got = notesInRect(notes, view, 50, 20, 100, 40)
    expect([...got]).toEqual([0])
    expect([...notesInRect(notes, view, 56, 22, 400, 100)]).toEqual([0, 1, 2])
  })
  it('skips straight to the notes in view, however many there are', () => {
    const many = Array.from({ length: 5000 }, (_, i) => note(i * STEP, 60))
    const first = firstVisible(many, 2000 * STEP, STEP)
    expect(first).toBe(1999)
    expect(firstVisible(many, 0, STEP)).toBe(0)
  })
})

describe('editing notes', () => {
  const base = [note(0, 60), note(STEP, 64), note(2 * STEP, 67)]
  it('adds notes sorted and has them selected', () => {
    const e = addNotes(base, [note(STEP, 62)])
    expect(e.notes.map(n => n.n)).toEqual([60, 62, 64, 67])
    expect([...e.sel]).toEqual([1])
  })
  it('moves the chosen notes and follows them through the sorting', () => {
    const e = moveNotes(base, new Set([0]), 3 * STEP, 2)
    expect(e.notes.map(n => [n.t / STEP, n.n])).toEqual([[1, 64], [2, 67], [3, 62]])
    expect([...e.sel]).toEqual([2])
  })
  it('stops a group as one at the edges, so a chord keeps its shape', () => {
    const e = moveNotes(base, new Set([0, 1, 2]), -5 * STEP, 100)
    expect(e.notes.map(n => [n.t / STEP, n.n])).toEqual([[0, 120], [1, 124], [2, 127]])
  })
  it('copies under Shift: the originals stay, the copies are in hand', () => {
    const c = copyNotes(base, new Set([0, 1]))
    expect(c.notes).toHaveLength(5)
    const moved = moveNotes(c.notes, c.sel, 4 * STEP, 0)
    expect(moved.notes.map(n => n.t / STEP)).toEqual([0, 1, 2, 4, 5])
    expect([...moved.sel]).toEqual([3, 4])
  })
  it('repeats the selection right after itself, on the grid', () => {
    const e = repeatNotes(base, new Set([0, 1, 2]), 4 * STEP)
    expect(e.notes.map(n => n.t / STEP)).toEqual([0, 1, 2, 4, 5, 6])
    expect([...e.sel]).toEqual([3, 4, 5])
  })
  it('lengthens by the same amount and never below the smallest', () => {
    const e = resizeNotes(base, new Set([0, 1]), -1000, 60)
    expect(e.notes.map(n => n.d)).toEqual([60, 60, STEP])
  })
  it('quantises the starts and leaves the lengths', () => {
    const e = quantize([note(10, 60, 100), note(STEP - 20, 62, 100)], new Set([0, 1]), STEP)
    expect(e.notes.map(n => [n.t, n.d])).toEqual([[0, 100], [STEP, 100]])
  })
  it('copies and pastes at another place', () => {
    const clip = liftNotes(base, new Set([1, 2]), 4 * STEP)
    expect(clip.map(n => n.t / STEP)).toEqual([1, 2])
    const e = dropNotes(base, clip, 8 * STEP)
    expect(e.notes.map(n => n.t / STEP)).toEqual([0, 1, 2, 9, 10])
    expect(removeNotes(e.notes, e.sel).notes).toEqual(base)
  })
  it('draws velocities as a line across the notes it passes', () => {
    const out = drawVelocities(base, null, 0, 0.2, 2 * STEP, 1)
    expect(out.map(n => n.v)).toEqual([0.2, 0.6, 1])
    const only = drawVelocities(base, new Set([1]), 2 * STEP, 0.5, 0, 0.5)
    expect(only.map(n => n.v)).toEqual([0.8, 0.5, 0.8])
    expect(drawVelocities(base, null, 0, 0.8, 2 * STEP, 0.8)).toBe(base)
  })
})
