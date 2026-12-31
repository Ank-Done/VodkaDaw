// Draws a voice over the rows of a piano: the line of its pitch, and for a recording the sung notes as blocks that
// a hand can take. The rows are the piano roll's rows, with the notes of the song's key lit, so that "in tune" is
// something to see: the line lies in the middle of a lit row.
import type { Key, TuneNote } from '../../model'
import { inKey, isBlack, noteName } from '../../model/music'
import { fitText, roundRect } from '../../look/canvas'
import { alpha, canvasFont, tokens } from '../../look/tokens'
import { midiOf, placed, shown, untouched } from './ops'
import { TRAIL_HZ, TRAIL_SECONDS, trailAt } from './state'

export const KEYS_W = 56
export const RULER_H = 22
/** The colour of a voice on screen: the one colour of this view. */
export const VOICE = '#6fc3d6'

/** What is on screen: `x0` the second at the left edge of the grid, `pps` pixels a second, `top` the note whose row touches the ruler. */
export interface VoiceView { w: number; h: number; x0: number; pps: number; top: number; rowH: number }
export const yOf = (v: VoiceView, midi: number): number => RULER_H + (v.top + 0.5 - midi) * v.rowH
export const midiAt = (v: VoiceView, y: number): number => v.top + 0.5 - (y - RULER_H) / v.rowH
export const xOf = (v: VoiceView, seconds: number): number => KEYS_W + (seconds - v.x0) * v.pps
export const secondsAt = (v: VoiceView, x: number): number => v.x0 + (x - KEYS_W) / v.pps

/** The rows, the lit key, the lines of the octaves, and the keys at the left with the names of the Cs. */
function rows(ctx: CanvasRenderingContext2D, v: VoiceView, key: Key | null, lit: number | null): void {
  const { w, h, rowH } = v
  ctx.fillStyle = tokens.rowDark
  ctx.fillRect(0, 0, w, h)
  const hi = Math.min(127, Math.ceil(midiAt(v, RULER_H))), lo = Math.max(0, Math.floor(midiAt(v, h)))
  for (let n = lo; n <= hi; n++) {
    const y = Math.round(yOf(v, n) - rowH / 2), next = Math.round(yOf(v, n - 1) - rowH / 2)
    ctx.fillStyle = key ? (inKey(n, key) ? tokens.rowKey : tokens.rowDark) : isBlack(n) ? tokens.rowDark : tokens.rowLight
    ctx.fillRect(KEYS_W, y, w - KEYS_W, next - y)
    if (n % 12 === 0) { ctx.fillStyle = tokens.gridBeat; ctx.fillRect(KEYS_W, next - 1, w - KEYS_W, 1) }
    // The middle of a row is where a note is in tune: a hair of a line when the rows are tall enough to aim at it.
    if (rowH >= 16 && (!key || inKey(n, key))) { ctx.fillStyle = alpha(tokens.text3, 0.16); ctx.fillRect(KEYS_W, Math.round(yOf(v, n)), w - KEYS_W, 1) }
  }
  for (let n = lo; n <= hi; n++) {
    const y = Math.round(yOf(v, n) - rowH / 2), next = Math.round(yOf(v, n - 1) - rowH / 2)
    ctx.fillStyle = n === lit ? VOICE : isBlack(n) ? tokens.keyBlack : tokens.keyWhite
    ctx.fillRect(0, y, isBlack(n) && n !== lit ? KEYS_W * 0.62 : KEYS_W - 1, next - y - 1)
    if (isBlack(n) && n !== lit) { ctx.fillStyle = tokens.keyWhite; ctx.fillRect(KEYS_W * 0.62, y, KEYS_W * 0.38 - 1, next - y) }
    if ((n % 12 === 0 || n === lit) && rowH >= 9) {
      ctx.fillStyle = tokens.bg0
      ctx.font = canvasFont(Math.min(10, rowH - 2), n === lit ? 600 : 400)
      ctx.textBaseline = 'middle'
      ctx.textAlign = 'right'
      ctx.fillText(noteName(n), KEYS_W - 5, yOf(v, n) + 0.5)
    }
  }
  ctx.textAlign = 'left'
}

function ruler(ctx: CanvasRenderingContext2D, v: VoiceView, words: (seconds: number) => string, live: boolean): void {
  ctx.fillStyle = tokens.bg2
  ctx.fillRect(0, 0, v.w, RULER_H)
  ctx.fillStyle = tokens.line
  ctx.fillRect(0, RULER_H - 1, v.w, 1)
  const steps = [0.1, 0.25, 0.5, 1, 2, 5, 10, 30, 60]
  const unit = steps.find(s => s * v.pps >= 64) ?? 120
  ctx.font = canvasFont(10)
  ctx.textBaseline = 'middle'
  const from = Math.floor(secondsAt(v, KEYS_W) / unit) * unit
  for (let s = from; xOf(v, s) < v.w; s += unit) {
    const x = Math.round(xOf(v, s))
    if (x < KEYS_W) continue
    ctx.fillStyle = tokens.gridBar
    ctx.fillRect(x, RULER_H - 6, 1, 6)
    ctx.fillStyle = alpha(tokens.gridBeat, 0.7)
    ctx.fillRect(x, RULER_H, 1, v.h - RULER_H)
    // The live picture counts back from now; its newest second needs no number.
    if (live && Math.abs(s) < unit / 2) continue
    ctx.fillStyle = tokens.text3
    ctx.fillText(words(s), x + 4, RULER_H / 2)
  }
  ctx.fillStyle = tokens.bg2
  ctx.fillRect(0, 0, KEYS_W, RULER_H)
}

/** A line through points, broken where the voice was silent. Points are given as x, note number (0: nothing). */
function line(ctx: CanvasRenderingContext2D, v: VoiceView, count: number, point: (i: number) => [number, number], color: string, width: number): void {
  ctx.strokeStyle = color
  ctx.lineWidth = width
  ctx.lineJoin = 'round'
  ctx.lineCap = 'round'
  ctx.beginPath()
  let pen = false, last = 0
  for (let i = 0; i < count; i++) {
    const [x, midi] = point(i)
    // A leap of more than five semitones between two measurements is two notes, not a slide.
    if (!(midi > 0) || (pen && Math.abs(midi - last) > 5)) { pen = false; if (!(midi > 0)) continue }
    const y = yOf(v, midi)
    if (pen) ctx.lineTo(x, y); else ctx.moveTo(x, y)
    pen = true
    last = midi
  }
  ctx.stroke()
}

/** The microphone: the tone of the last seconds, the newest at the right, and the key of the piano it is on. */
export function drawLive(ctx: CanvasRenderingContext2D, v: VoiceView, d: { key: Key | null; open: boolean; now: number; seconds: (s: number) => string; idle: string }): void {
  rows(ctx, v, d.key, d.open && d.now > 0 ? Math.round(d.now) : null)
  ruler(ctx, v, d.seconds, true)
  if (!d.open) {
    ctx.fillStyle = alpha(tokens.bg0, 0.55)
    ctx.fillRect(KEYS_W, RULER_H, v.w - KEYS_W, v.h - RULER_H)
    ctx.fillStyle = tokens.text3
    ctx.font = canvasFont(13)
    ctx.textAlign = 'center'
    ctx.textBaseline = 'middle'
    ctx.fillText(fitText(ctx, d.idle, v.w - KEYS_W - 40), KEYS_W + (v.w - KEYS_W) / 2, RULER_H + (v.h - RULER_H) / 2)
    ctx.textAlign = 'left'
    return
  }
  ctx.save()
  ctx.beginPath()
  ctx.rect(KEYS_W, RULER_H, v.w - KEYS_W, v.h - RULER_H)
  ctx.clip()
  const count = TRAIL_SECONDS * TRAIL_HZ
  const right = v.w - 28
  // Oldest first, so that the line is drawn in the direction it was sung.
  const at = (i: number): [number, number] => { const back = count - 1 - i; return [right - (back / TRAIL_HZ) * v.pps, trailAt(back)] }
  line(ctx, v, count, at, alpha(VOICE, 0.25), 6)
  line(ctx, v, count, at, VOICE, 2)
  if (d.now > 0) {
    ctx.fillStyle = tokens.focus
    ctx.beginPath()
    ctx.arc(right, yOf(v, d.now), 4.5, 0, Math.PI * 2)
    ctx.fill()
  }
  ctx.restore()
}

export interface ClipData {
  key: Key | null
  rate: number
  hop: number
  /** The pitch of the recording, every `hop` frames, in Hz. */
  hz: ArrayLike<number>
  notes: readonly TuneNote[]
  sel: ReadonlySet<number>
  /** The note under the mouse. */
  over: number | null
  /** Where the song is in the recording, in seconds, or null when it is elsewhere. */
  playhead: number | null
  band: { x: number; y: number; w: number; h: number } | null
  seconds: (s: number) => string
  /** The words on a block: how far it was moved. */
  moved: (semitones: number) => string
}

/** A recording: the line as it was sung, the blocks of its notes where they are now, and the line each has now. */
export function drawClip(ctx: CanvasRenderingContext2D, v: VoiceView, d: ClipData): void {
  rows(ctx, v, d.key, d.over !== null && d.notes[d.over] ? Math.round(d.notes[d.over]!.pitch) : null)
  ruler(ctx, v, d.seconds, false)
  ctx.save()
  ctx.beginPath()
  ctx.rect(KEYS_W, RULER_H, v.w - KEYS_W, v.h - RULER_H)
  ctx.clip()
  const { rate, hop, hz } = d
  const first = Math.max(0, Math.floor((secondsAt(v, KEYS_W) * rate) / hop) - 1)
  const last = Math.min(hz.length, Math.ceil((secondsAt(v, v.w) * rate) / hop) + 1)

  // As it was sung, faint: what the hand started from.
  line(ctx, v, Math.max(0, last - first), i => { const k = first + i; return [xOf(v, (k * hop) / rate), hz[k]! > 0 ? midiOf(hz[k]!) : 0] }, alpha(tokens.text3, 0.55), 1)

  // The blocks
  d.notes.forEach((n, i) => {
    const x = xOf(v, n.at / rate), wide = (n.len / rate) * v.pps
    if (x > v.w || x + wide < KEYS_W) return
    const y = yOf(v, n.pitch) - v.rowH / 2
    const sel = d.sel.has(i), touched = !untouched(n)
    roundRect(ctx, x + 0.5, y + 1, Math.max(3, wide - 1), v.rowH - 2, 3)
    ctx.fillStyle = alpha(VOICE, sel ? 0.5 : touched ? 0.3 : 0.16)
    ctx.fill()
    ctx.strokeStyle = sel ? tokens.focus : alpha(VOICE, i === d.over ? 0.95 : touched ? 0.75 : 0.45)
    ctx.lineWidth = sel ? 1.5 : 1
    ctx.stroke()
  })
  // The line each note has now: its own movement, on its new tone, in its new place.
  d.notes.forEach((n, i) => {
    const from = Math.ceil(n.s / hop), to = Math.min(hz.length, Math.ceil(n.e / hop))
    if (to <= from || xOf(v, n.at / rate) > v.w || xOf(v, (n.at + n.len) / rate) < KEYS_W) return
    const sel = d.sel.has(i)
    line(ctx, v, to - from, k => { const f = (from + k) * hop, sung = hz[from + k]!; return [xOf(v, placed(n, f) / rate), sung > 0 ? shown(n, midiOf(sung)) : 0] }, sel ? tokens.focus : VOICE, sel ? 2 : 1.6)
  })
  // How far a moved note was moved, written in it when there is room.
  ctx.font = canvasFont(10, 600)
  ctx.textBaseline = 'middle'
  d.notes.forEach(n => {
    const by = n.pitch - n.was
    const wide = (n.len / rate) * v.pps
    if (Math.abs(by) < 0.005 || wide < 44 || v.rowH < 12) return
    ctx.fillStyle = tokens.text
    ctx.fillText(fitText(ctx, d.moved(by), wide - 8), xOf(v, n.at / rate) + 5, yOf(v, n.pitch) - v.rowH / 2 - 7)
  })

  if (d.band) {
    ctx.fillStyle = alpha(tokens.focus, 0.08)
    ctx.fillRect(d.band.x, d.band.y, d.band.w, d.band.h)
    ctx.strokeStyle = alpha(tokens.focus, 0.6)
    ctx.lineWidth = 1
    ctx.strokeRect(d.band.x + 0.5, d.band.y + 0.5, d.band.w, d.band.h)
  }
  if (d.playhead !== null) {
    const x = Math.round(xOf(v, d.playhead))
    if (x >= KEYS_W) { ctx.fillStyle = tokens.focus; ctx.fillRect(x, RULER_H, 1, v.h - RULER_H) }
  }
  ctx.restore()
}

/** Words in the middle of the grid: nothing chosen yet, or the program still listening to the recording. */
export function drawWords(ctx: CanvasRenderingContext2D, v: VoiceView, key: Key | null, text: string): void {
  rows(ctx, v, key, null)
  ctx.fillStyle = tokens.bg2
  ctx.fillRect(0, 0, v.w, RULER_H)
  ctx.fillStyle = alpha(tokens.bg0, 0.55)
  ctx.fillRect(KEYS_W, RULER_H, v.w - KEYS_W, v.h - RULER_H)
  ctx.fillStyle = tokens.text3
  ctx.font = canvasFont(13)
  ctx.textAlign = 'center'
  ctx.textBaseline = 'middle'
  ctx.fillText(fitText(ctx, text, v.w - KEYS_W - 40), KEYS_W + (v.w - KEYS_W) / 2, RULER_H + (v.h - RULER_H) / 2)
  ctx.textAlign = 'left'
}

/** Which note is at a point, and which part of it: its two ends change its start and its length. */
export function hit(v: VoiceView, notes: readonly TuneNote[], rate: number, x: number, y: number): { i: number; part: 'body' | 'start' | 'end' } | null {
  if (x < KEYS_W || y < RULER_H) return null
  for (let i = notes.length - 1; i >= 0; i--) {
    const n = notes[i]!
    const left = xOf(v, n.at / rate), right = left + Math.max(3, (n.len / rate) * v.pps)
    const mid = yOf(v, n.pitch)
    if (x < left - 2 || x > right + 2 || Math.abs(y - mid) > v.rowH / 2 + 1) continue
    const edge = Math.min(6, (right - left) / 4)
    return { i, part: x <= left + edge ? 'start' : x >= right - edge ? 'end' : 'body' }
  }
  return null
}
