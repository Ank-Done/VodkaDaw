import { describe, expect, it } from 'vitest'
import { STEP, emptyProject, partOf, patternOf } from '../../model'
import { addChannel } from '../../store/actions/channels'
import { setSteps } from '../../store/actions/notes'
import { applyStroke, extendStroke, fitGrid, gridWidth, makeGrid, rowAt, startStroke, stepAt, stepX, stepsOf } from './grid'

const g = makeGrid(32, 4)
const project = () => addChannel(addChannel(emptyProject('t'), { name: 'Kick', kind: 'drum' }), { name: 'Hat', kind: 'drum' })
const steps = (p: ReturnType<typeof project>, channel: number) => partOf(patternOf(p, 1), channel).map(n => n.t / STEP)

describe('the grid', () => {
  it('finds every cell where it was drawn, across the wider gaps of beats and bars', () => {
    for (let s = 0; s < g.steps; s++) {
      expect(stepAt(g, stepX(g, s))).toBe(s)
      expect(stepAt(g, stepX(g, s) + g.cell - 1)).toBe(s)
    }
    expect(stepX(g, 16) - stepX(g, 15)).toBeGreaterThan(stepX(g, 15) - stepX(g, 14))
    expect(gridWidth(g)).toBeGreaterThan(stepX(g, 31))
  })
  it('is nobody\'s cell between two cells, unless a stroke is under way', () => {
    const between = stepX(g, 3) + g.cell + 1
    expect(stepAt(g, between)).toBe(-1)
    expect(stepAt(g, between, true)).toBe(3)
    expect(rowAt(g, 40, 2)).toBe(1)
    expect(rowAt(g, 400, 2)).toBe(-1)
  })
  it('shows whole bars', () => {
    expect(stepsOf(emptyProject(), 1)).toBe(16)
    expect(stepsOf({ ...emptyProject(), beatsPerBar: 3 }, 1)).toBe(24)
  })
})

describe('painting', () => {
  it('paints across the cells a held button passes, and fills what a fast hand jumped', () => {
    const p = project()
    let s = startStroke(p, 1, { channel: 1, step: 2 }, false)
    expect(s.on).toBe(true)
    s = extendStroke(s, { channel: 1, step: 3 })
    s = extendStroke(s, { channel: 1, step: 7 })
    expect(steps(applyStroke(p, 1, s), 1)).toEqual([2, 3, 4, 5, 6, 7])
  })
  it('clears when it starts on a set cell, and with the right button always', () => {
    const p = setSteps(project(), 1, [0, 1, 2, 3].map(step => ({ channel: 1, step })), true)
    let s = startStroke(p, 1, { channel: 1, step: 1 }, false)
    expect(s.on).toBe(false)
    s = extendStroke(s, { channel: 1, step: 2 })
    expect(steps(applyStroke(p, 1, s), 1)).toEqual([0, 3])
    const erase = startStroke(p, 1, { channel: 1, step: 9 }, true)
    expect(erase.on).toBe(false)
    expect(applyStroke(p, 1, erase)).toBe(p)
  })
  it('goes on in another row when the hand wanders there', () => {
    const p = project()
    let s = startStroke(p, 1, { channel: 1, step: 0 }, false)
    s = extendStroke(s, { channel: 2, step: 4 })
    s = extendStroke(s, { channel: 2, step: 6 })
    const q = applyStroke(p, 1, s)
    expect(steps(q, 1)).toEqual([0])
    expect(steps(q, 2)).toEqual([4, 5, 6])
  })
  it('paints backwards too and counts no cell twice', () => {
    const p = project()
    let s = startStroke(p, 1, { channel: 1, step: 5 }, false)
    s = extendStroke(s, { channel: 1, step: 3 })
    s = extendStroke(s, { channel: 1, step: 5 })
    expect(s.cells).toHaveLength(3)
    expect(extendStroke(s, { channel: 1, step: 5 })).toBe(s)
  })
})

describe('the grid in its pane', () => {
  it('fills a wide pane with one bar, the beats standing apart', () => {
    const g = fitGrid(16, 4, 1100)
    expect(g.cell).toBe(52)
    expect(g.beatGap).toBeGreaterThan(4)
    expect(g.rowH).toBe(40)
    expect(gridWidth(g)).toBeLessThanOrEqual(1100)
  })
  it('uses what room there is for two bars', () => {
    const g = fitGrid(32, 4, 1100)
    expect(g.cell).toBeGreaterThanOrEqual(28)
    expect(gridWidth(g)).toBeLessThanOrEqual(1100)
    expect(gridWidth({ ...g, cell: g.cell + 1 })).toBeGreaterThan(1100)
  })
  it('never makes a cell too small to hit: a long pattern scrolls', () => {
    expect(fitGrid(64, 4, 500).cell).toBe(22)
    expect(fitGrid(16, 4, 0).cell).toBe(22)
  })
  it('finds every step again where it was drawn, in a grown grid too', () => {
    const g = fitGrid(32, 4, 1300)
    for (let s = 0; s < 32; s++) { expect(stepAt(g, stepX(g, s))).toBe(s); expect(stepAt(g, stepX(g, s) + g.cell - 1)).toBe(s) }
  })
})
