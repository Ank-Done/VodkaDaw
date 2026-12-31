// Draws the piano roll: rows, grid, shadows of the other channels, notes, velocities, ruler, keys, play line.
// Only what is in view is touched, so 5,000 notes cost the same as 50 when 50 are on screen.
import { type Key, type Note, PPQ, STEP, type Ticks } from '../../model'
import { inKey, isBlack, noteName } from '../../model/music'
import { fitText } from '../../look/canvas'
import { alpha, canvasFont, inkOn, shade, tokens } from '../../look/tokens'
import { longest } from './edit'
import { type PianoView, MIN_W, firstVisible, gridH, noteToY, tickToX, velToY, xToTick, yToNote } from './hit'

export interface PianoData {
  notes: readonly Note[]
  sel: ReadonlySet<number>
  color: string
  ghosts: { notes: readonly Note[]; color: string }[]
  key: Key | null
  /** Where the pattern ends: beyond it the grid is dimmed. */
  length: Ticks
  beatsPerBar: number
  playhead: Ticks | null
  band: { x: number; y: number; w: number; h: number } | null
  /** A key of the piano that is held or under the mouse. */
  lit: number | null
  /** The straight line of a velocity drag, in pixels. */
  velLine: { x0: number; y0: number; x1: number; y1: number } | null
}

const shades = new Map<string, string[]>()
/** Eight steps of a channel's colour, from soft to hard hits. Worked out once for each colour. */
function ramp(color: string): string[] {
  let r = shades.get(color)
  if (!r) { r = Array.from({ length: 8 }, (_, i) => shade(color, -0.5 * (1 - i / 7))); shades.set(color, r) }
  return r
}

export function drawPiano(ctx: CanvasRenderingContext2D, v: PianoView, d: PianoData): void {
  const { w, h, keysW, rulerH, rowH } = v
  const gh = gridH(v)
  const bottom = rulerH + gh
  const t0 = Math.max(0, xToTick(v, keysW)), t1 = xToTick(v, w)
  const hi = Math.min(127, yToNote(v, rulerH)), lo = Math.max(0, yToNote(v, bottom - 1))

  ctx.fillStyle = tokens.rowDark
  ctx.fillRect(0, 0, w, h)

  // ---- rows ----
  ctx.save()
  ctx.beginPath()
  ctx.rect(keysW, rulerH, w - keysW, gh)
  ctx.clip()
  for (let n = lo; n <= hi; n++) {
    const y = noteToY(v, n)
    // With a key chosen, its notes are the light rows. Without one, the white keys are.
    ctx.fillStyle = d.key ? (inKey(n, d.key) ? tokens.rowKey : tokens.rowDark) : isBlack(n) ? tokens.rowDark : tokens.rowLight
    ctx.fillRect(keysW, y, w - keysW, rowH)
    if (n % 12 === 0) { ctx.fillStyle = tokens.gridBeat; ctx.fillRect(keysW, y + rowH - 1, w - keysW, 1) }
    else if (rowH >= 10 && n % 12 === 5) { ctx.fillStyle = tokens.gridStep; ctx.fillRect(keysW, y + rowH - 1, w - keysW, 1) }
  }

  // ---- lines in time: steps only when there is room for them ----
  const bar = d.beatsPerBar * PPQ
  const unit = STEP * v.ppt >= 7 ? STEP : PPQ * v.ppt >= 7 ? PPQ : bar * v.ppt >= 7 ? bar : bar * 4
  for (let t = Math.floor(t0 / unit) * unit; t <= t1; t += unit) {
    const x = Math.round(tickToX(v, t))
    ctx.fillStyle = t % bar === 0 ? tokens.gridBar : t % PPQ === 0 ? tokens.gridBeat : tokens.gridStep
    ctx.fillRect(x, rulerH, 1, gh)
  }
  const endX = tickToX(v, d.length)
  if (endX < w) { ctx.fillStyle = alpha(tokens.bg0, 0.55); ctx.fillRect(Math.max(keysW, endX), rulerH, w - endX, gh) }

  // ---- the other channels, as shadows ----
  for (const g of d.ghosts) {
    ctx.fillStyle = alpha(g.color, 0.2)
    const far = longest(g.notes)
    for (let i = firstVisible(g.notes, t0, far); i < g.notes.length; i++) {
      const n = g.notes[i]!
      if (n.t > t1) break
      if (n.n < lo || n.n > hi) continue
      ctx.fillRect(tickToX(v, n.t), noteToY(v, n.n) + 2, Math.max(2, n.d * v.ppt - 1), rowH - 4)
    }
  }

  // ---- notes ----
  const colors = ramp(d.color)
  const ink = inkOn(d.color)
  const far = longest(d.notes)
  const first = firstVisible(d.notes, t0, far)
  const labels = rowH >= 13
  if (labels) { ctx.font = canvasFont(10, 500); ctx.textBaseline = 'middle' }
  let style = ''
  for (let i = first; i < d.notes.length; i++) {
    const n = d.notes[i]!
    if (n.t > t1) break
    if (n.n < lo || n.n > hi || d.sel.has(i)) continue
    const c = colors[Math.min(7, Math.round(n.v * 7))]!
    if (c !== style) { ctx.fillStyle = c; style = c }
    const x = tickToX(v, n.t), wide = Math.max(MIN_W, n.d * v.ppt) - 1, y = noteToY(v, n.n)
    ctx.fillRect(x, y + 1, wide, rowH - 2)
    if (labels && wide > 17) { ctx.fillStyle = ink; style = ''; ctx.fillText(noteName(n.n), x + 4, y + rowH / 2 + 0.5) }
  }
  // The chosen notes come last, so they are never hidden under their neighbours.
  for (const i of d.sel) {
    const n = d.notes[i]
    if (!n || n.t > t1 || n.t + n.d < t0 || n.n < lo || n.n > hi) continue
    const x = tickToX(v, n.t), wide = Math.max(MIN_W, n.d * v.ppt) - 1, y = noteToY(v, n.n)
    ctx.fillStyle = shade(d.color, 0.45)
    ctx.fillRect(x, y + 1, wide, rowH - 2)
    ctx.strokeStyle = tokens.focus
    ctx.lineWidth = 1
    ctx.strokeRect(x + 0.5, y + 1.5, wide - 1, rowH - 3)
    if (labels && wide > 17) { ctx.fillStyle = '#0e1013'; ctx.fillText(noteName(n.n), x + 4, y + rowH / 2 + 0.5) }
  }
  if (d.band) {
    ctx.fillStyle = alpha(tokens.focus, 0.08)
    ctx.fillRect(d.band.x, d.band.y, d.band.w, d.band.h)
    ctx.strokeStyle = alpha(tokens.focus, 0.7)
    ctx.strokeRect(d.band.x + 0.5, d.band.y + 0.5, d.band.w, d.band.h)
  }
  ctx.restore()

  // ---- velocities ----
  ctx.fillStyle = tokens.bg1
  ctx.fillRect(0, bottom, w, v.velH)
  ctx.fillStyle = tokens.line
  ctx.fillRect(0, bottom, w, 1)
  ctx.save()
  ctx.beginPath()
  ctx.rect(keysW, bottom + 1, w - keysW, v.velH - 1)
  ctx.clip()
  ctx.fillStyle = tokens.gridStep
  ctx.fillRect(keysW, Math.round(velToY(v, 0.5)), w - keysW, 1)
  const base = v.h - 4
  for (let i = first; i < d.notes.length; i++) {
    const n = d.notes[i]!
    if (n.t > t1) break
    if (n.t < t0) continue
    const x = Math.round(tickToX(v, n.t)), y = velToY(v, n.v), on = d.sel.has(i)
    ctx.fillStyle = on ? tokens.focus : d.sel.size ? alpha(d.color, 0.45) : d.color
    ctx.fillRect(x, y, 2, base - y)
    ctx.fillRect(x - 1, y - 1, Math.min(7, Math.max(4, n.d * v.ppt - 2)), 3)
  }
  if (d.velLine) {
    ctx.strokeStyle = tokens.focus
    ctx.lineWidth = 1
    ctx.beginPath()
    ctx.moveTo(d.velLine.x0, d.velLine.y0)
    ctx.lineTo(d.velLine.x1, d.velLine.y1)
    ctx.stroke()
  }
  ctx.restore()

  // ---- ruler ----
  ctx.fillStyle = tokens.bg2
  ctx.fillRect(0, 0, w, rulerH)
  ctx.font = canvasFont(10)
  ctx.textBaseline = 'middle'
  const every = bar * v.ppt >= 34 ? 1 : bar * v.ppt >= 17 ? 2 : bar * v.ppt >= 8 ? 4 : 16
  for (let b = Math.floor(t0 / bar); b * bar <= t1; b++) {
    const x = Math.round(tickToX(v, b * bar))
    if (x < keysW) continue
    ctx.fillStyle = tokens.line2
    ctx.fillRect(x, rulerH - 7, 1, 7)
    if (b % every === 0) { ctx.fillStyle = b * bar < d.length ? tokens.text2 : tokens.text3; ctx.fillText(String(b + 1), x + 4, rulerH / 2) }
    if (PPQ * v.ppt >= 14) for (let q = 1; q < d.beatsPerBar; q++) { ctx.fillStyle = tokens.line2; ctx.fillRect(Math.round(tickToX(v, b * bar + q * PPQ)), rulerH - 3, 1, 3) }
  }
  ctx.fillStyle = tokens.line
  ctx.fillRect(0, rulerH - 1, w, 1)

  // ---- keys ----
  ctx.save()
  ctx.beginPath()
  ctx.rect(0, rulerH, keysW, gh)
  ctx.clip()
  ctx.font = canvasFont(10)
  for (let n = lo; n <= hi; n++) {
    const y = noteToY(v, n)
    const black = isBlack(n)
    ctx.fillStyle = n === d.lit ? d.color : black ? tokens.keyBlack : tokens.keyWhite
    ctx.fillRect(0, y, black ? keysW * 0.62 : keysW - 1, rowH - (black ? 0 : 1))
    if (black) { ctx.fillStyle = tokens.keyWhite; ctx.fillRect(keysW * 0.62, y, keysW * 0.38 - 1, rowH); ctx.fillStyle = tokens.keyBlack; ctx.fillRect(keysW * 0.62, y + Math.floor(rowH / 2), keysW * 0.38 - 1, 1) }
    if (d.key && inKey(n, d.key) && rowH >= 8) { ctx.fillStyle = n % 12 === d.key.root ? tokens.rec : alpha('#0e1013', 0.55); ctx.beginPath(); ctx.arc(keysW - 7, y + rowH / 2, n % 12 === d.key.root ? 2.5 : 1.5, 0, 7); ctx.fill() }
    if (n % 12 === 0 && rowH >= 9) { ctx.fillStyle = '#0e1013'; ctx.fillText(fitText(ctx, noteName(n), keysW - 14), 4, y + rowH / 2 + 0.5) }
  }
  ctx.restore()
  ctx.fillStyle = tokens.bg2
  ctx.fillRect(0, 0, keysW, rulerH)
  ctx.fillRect(0, bottom + 1, keysW, v.velH - 1)
  ctx.fillStyle = tokens.line
  ctx.fillRect(keysW - 1, 0, 1, h)

  // ---- play line ----
  if (d.playhead !== null) {
    const x = Math.round(tickToX(v, d.playhead))
    if (x >= keysW && x <= w) { ctx.fillStyle = tokens.focus; ctx.fillRect(x, 0, 1, h); ctx.beginPath(); ctx.moveTo(x - 4, 0); ctx.lineTo(x + 5, 0); ctx.lineTo(x + 0.5, 6); ctx.fill() }
  }
}
