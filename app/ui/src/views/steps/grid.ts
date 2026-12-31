// The geometry of the step grid and the logic of painting across it. No screen in here, so it can be tested.
import { type Project, STEP, partOf, patternOf } from '../../model'
import { type Cell, setSteps, stepIndex } from '../../store/actions/notes'

export interface Grid {
  /** Width of one cell and the room between two. */
  cell: number
  gap: number
  /** More room after every beat and every bar, so the eye counts without numbers. */
  beatGap: number
  barGap: number
  rowH: number
  stepsPerBar: number
  steps: number
}
export const makeGrid = (steps: number, beatsPerBar: number, cell = 22): Grid => ({ cell, gap: 2, beatGap: 4, barGap: 8, rowH: 32, stepsPerBar: beatsPerBar * 4, steps })
/**
 * The grid for a pane of a given width: the steps of the pattern fill it, as far as a cell stays between 22 and 52
 * wide. On a wide screen one bar is big and its four beats stand apart; a long pattern on a small one scrolls.
 */
export function fitGrid(steps: number, beatsPerBar: number, room: number): Grid {
  const small = makeGrid(steps, beatsPerBar)
  const fit = (g: Grid) => Math.floor((room - (gridWidth(g) - g.steps * g.cell)) / g.steps)
  const big: Grid = { ...small, beatGap: 10, barGap: 18 }
  // The wider gaps between beats only when the cells are big enough to carry them.
  const g = fit(big) >= 32 ? big : small
  const cell = Math.max(22, Math.min(52, fit(g)))
  return { ...g, cell, rowH: cell >= 40 ? 40 : cell >= 30 ? 36 : 32 }
}

/** The left edge of a step. */
export function stepX(g: Grid, step: number): number {
  return step * (g.cell + g.gap) + Math.floor(step / 4) * g.beatGap + Math.floor(step / g.stepsPerBar) * g.barGap
}
export const gridWidth = (g: Grid): number => stepX(g, g.steps - 1) + g.cell + g.gap
/** The step under a place, or -1 in the room between cells and outside. `loose` counts the gaps to the cell before. */
export function stepAt(g: Grid, x: number, loose = false): number {
  if (x < 0) return -1
  // The gaps make the columns uneven, so the nearest guess is walked to the right one: at most a few steps.
  let s = Math.min(g.steps - 1, Math.max(0, Math.floor(x / (g.cell + g.gap + g.beatGap / 4 + g.barGap / g.stepsPerBar))))
  while (s > 0 && stepX(g, s) > x) s--
  while (s < g.steps - 1 && stepX(g, s + 1) <= x) s++
  return loose || x < stepX(g, s) + g.cell ? s : -1
}
export const rowAt = (g: Grid, y: number, rows: number): number => { const r = Math.floor(y / g.rowH); return r >= 0 && r < rows ? r : -1 }

/** How many steps the grid shows for a pattern: whole bars, at least one. */
export function stepsOf(p: Project, pattern: number): number {
  const bar = p.beatsPerBar * 4
  return Math.max(bar, Math.ceil((patternOf(p, pattern)?.len ?? 0) / STEP / bar) * bar)
}

/** A stroke of the mouse: which cells it has touched, and whether it sets or clears. */
export interface Stroke { on: boolean; cells: Cell[]; last: Cell }

/** The mouse goes down on a cell. Left on an empty cell sets, left on a set one clears, right always clears. */
export function startStroke(p: Project, pattern: number, cell: Cell, erase: boolean): Stroke {
  const ch = p.channels.find(c => c.id === cell.channel)
  const has = !!ch && stepIndex(partOf(patternOf(p, pattern), cell.channel), ch.root, cell.step) >= 0
  return { on: !erase && !has, cells: [cell], last: cell }
}
/**
 * The mouse moves on with the button held. Every cell between the last one and this one is taken along, in the row
 * the mouse is in now, so a fast hand leaves no holes.
 */
export function extendStroke(s: Stroke, to: Cell): Stroke {
  if (to.channel === s.last.channel && to.step === s.last.step) return s
  const from = to.channel === s.last.channel ? s.last.step : to.step
  const cells = s.cells.slice()
  const dir = to.step >= from ? 1 : -1
  for (let step = from; step !== to.step + dir; step += dir) if (!cells.some(c => c.channel === to.channel && c.step === step)) cells.push({ channel: to.channel, step })
  return { on: s.on, cells, last: to }
}
/** The project with the stroke in it. Always worked out from the project as it was when the stroke began. */
export const applyStroke = (start: Project, pattern: number, s: Stroke, v = 0.8): Project => setSteps(start, pattern, s.cells, s.on, v)
