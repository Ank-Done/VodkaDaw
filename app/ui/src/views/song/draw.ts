// Draws the song view: ruler with bars, markers and the loop, the lanes, and every clip with a small picture of what
// is in it: the notes of a pattern, the line of an automation, the wave of a sound.
import { type Clip, PPQ, type Project, type Ticks, barTicks, patternOf, songEnd } from '../../model'
import { dbToGain } from '../../model/music'
import { fitText, roundRect } from '../../look/canvas'
import { alpha, canvasFont, inkOn, shade, tokens } from '../../look/tokens'
import { type SongView, TITLE, bendShare, bendXY, laneHeight, laneToY, lineBox, pointXY, tickToX, xToTick, yToLane } from './geo'

export interface SongData {
  project: Project
  sel: ReadonlySet<number>
  playhead: Ticks | null
  loop: [Ticks, Ticks] | null
  band: { x: number; y: number; w: number; h: number } | null
  /** Peaks of the sounds that have arrived, by sample id: low and high for each bucket. */
  peaks: ReadonlyMap<number, Float32Array>
  words: { lane: (n: number) => string; empty: string; automation: string; sound: string; fitted: (bars: number) => string; pitched: (semitones: number) => string; line: string; lineOff: string }
  /** A clip and a point of it under the mouse, to light it up. */
  hot: { clip: number; point: number } | null
  /** The lanes that are the line of one knob, and what stands at their head. */
  lines: ReadonlyMap<number, LineHead>
  /** The lane under the mouse: a line shows there where it can be bent. */
  overLane: number | null
  /** The stretch of a line whose bend is in the hand or under the mouse: its clip and its first point. */
  hotBend: { clip: number; index: number } | null
  /** The value in the hand, in the knob's own units, written beside the point. */
  tip: { x: number; y: number; text: string } | null
  /** A lane that lights up for a moment: the line somebody asked to see. */
  flash: number | null
}
export interface LineHead { auto: number; name: string; color: string; folded: boolean }

interface Span { lo: number; hi: number }
const spans = new WeakMap<object, Span>()
/** The lowest and highest note of a pattern, for fitting its picture into a clip. */
function spanOf(pat: { parts: Record<string, { n: number }[]> }): Span {
  let s = spans.get(pat.parts)
  if (!s) {
    s = { lo: 127, hi: 0 }
    for (const part of Object.values(pat.parts)) for (const n of part) { s.lo = Math.min(s.lo, n.n); s.hi = Math.max(s.hi, n.n) }
    if (s.lo > s.hi) s = { lo: 60, hi: 60 }
    spans.set(pat.parts, s)
  }
  return s
}

export function drawSong(ctx: CanvasRenderingContext2D, v: SongView, d: SongData): void {
  const { w, h, headW, rulerH } = v
  const p = d.project
  const bar = p.beatsPerBar * PPQ
  const t0 = Math.max(0, xToTick(v, headW)), t1 = xToTick(v, w)
  const lanes = Math.max(p.playlist.lanes.length, yToLane(v, h) + 1)
  ctx.fillStyle = tokens.bg1
  ctx.fillRect(0, 0, w, h)

  ctx.save()
  ctx.beginPath()
  ctx.rect(headW, rulerH, w - headW, h - rulerH)
  ctx.clip()
  for (let l = Math.max(0, yToLane(v, rulerH)); l < lanes; l++) {
    const y = laneToY(v, l)
    if (y > h) break
    const laneH = laneHeight(v, l)
    const line = d.lines.get(l)
    ctx.fillStyle = l % 2 ? tokens.rowDark : tokens.rowLight
    ctx.fillRect(headW, y, w - headW, laneH - 1)
    if (line) {
      // The lane of a line is a sheet for a curve: a tint of what it moves, and faint rules at the quarters of the knob's way.
      ctx.fillStyle = alpha(line.color, 0.05)
      ctx.fillRect(headW, y, w - headW, laneH - 1)
      if (!line.folded) {
        const top = y + TITLE + 4, tall = Math.max(4, laneH - TITLE - 9)
        ctx.fillStyle = alpha(tokens.text, 0.045)
        for (const q of [0, 0.25, 0.5, 0.75, 1]) ctx.fillRect(headW, Math.round(top + q * tall), w - headW, 1)
      }
    }
    if (d.flash === l) { ctx.fillStyle = alpha(tokens.focus, 0.14); ctx.fillRect(headW, y, w - headW, laneH - 1) }
  }
  const unit = PPQ * v.ppt >= 9 ? PPQ : bar * v.ppt >= 9 ? bar : bar * 4
  for (let t = Math.floor(t0 / unit) * unit; t <= t1; t += unit) {
    ctx.fillStyle = t % (bar * 4) === 0 ? tokens.gridBar : t % bar === 0 ? tokens.gridBeat : tokens.gridStep
    ctx.fillRect(Math.round(tickToX(v, t)), rulerH, 1, h - rulerH)
  }
  if (!p.playlist.clips.length) {
    ctx.fillStyle = tokens.text3
    ctx.font = canvasFont(13)
    ctx.textAlign = 'center'
    ctx.textBaseline = 'middle'
    ctx.fillText(d.words.empty, headW + (w - headW) / 2, rulerH + Math.min(h - rulerH, v.laneH * 4) / 2)
    ctx.textAlign = 'left'
  }
  for (const c of p.playlist.clips) {
    if (c.at > t1 || c.at + c.len < t0) continue
    const y = laneToY(v, c.lane)
    if (y > h || y + laneHeight(v, c.lane) < rulerH) continue
    drawClip(ctx, v, d, c, y)
  }
  if (d.tip) {
    // What the point in the hand means for the knob: "-6.0 dB", "1.2 kHz".
    ctx.font = canvasFont(11, 600)
    ctx.textBaseline = 'middle'
    const wide = ctx.measureText(d.tip.text).width + 12
    const x = Math.min(w - wide - 4, Math.max(headW + 4, d.tip.x + 10)), y = Math.max(rulerH + 2, d.tip.y - 24)
    ctx.fillStyle = tokens.text
    roundRect(ctx, x, y, wide, 18, 3)
    ctx.fill()
    ctx.fillStyle = tokens.bg0
    ctx.fillText(d.tip.text, x + 6, y + 9.5)
  }
  if (d.band) {
    ctx.fillStyle = alpha(tokens.focus, 0.08)
    ctx.fillRect(d.band.x, d.band.y, d.band.w, d.band.h)
    ctx.strokeStyle = alpha(tokens.focus, 0.7)
    ctx.lineWidth = 1
    ctx.strokeRect(d.band.x + 0.5, d.band.y + 0.5, d.band.w, d.band.h)
  }
  ctx.restore()

  // ---- lane names ----
  ctx.fillStyle = tokens.bg2
  ctx.fillRect(0, 0, headW, h)
  ctx.font = canvasFont(11)
  ctx.textBaseline = 'middle'
  for (let l = Math.max(0, yToLane(v, rulerH)); l < lanes; l++) {
    const y = laneToY(v, l)
    if (y > h) break
    const lane = p.playlist.lanes[l]
    const laneH = laneHeight(v, l)
    const line = d.lines.get(l)
    if (d.flash === l) { ctx.fillStyle = alpha(tokens.focus, 0.2); ctx.fillRect(0, y, headW, laneH - 1) }
    ctx.fillStyle = tokens.line
    ctx.fillRect(0, y + laneH - 1, headW, 1)
    if (line) {
      // The head of a line: a triangle that folds it away, its name ("Reverb: Mix"), and a mark that a menu is behind the name.
      const mid = y + Math.min(laneH, 26) / 2
      ctx.fillStyle = lane?.mute ? tokens.text3 : line.color
      ctx.beginPath()
      if (line.folded) { ctx.moveTo(10, mid - 4.5); ctx.lineTo(16, mid); ctx.lineTo(10, mid + 4.5) } else { ctx.moveTo(8.5, mid - 3); ctx.lineTo(17.5, mid - 3); ctx.lineTo(13, mid + 3.5) }
      ctx.fill()
      ctx.fillStyle = lane?.mute ? tokens.text3 : tokens.text
      ctx.fillText(fitText(ctx, line.name, headW - 25 - 20), 25, mid + 0.5)
      ctx.strokeStyle = tokens.text3
      ctx.lineWidth = 1.3
      ctx.beginPath(); ctx.moveTo(headW - 16, mid - 1.5); ctx.lineTo(headW - 12.5, mid + 2); ctx.lineTo(headW - 9, mid - 1.5); ctx.stroke()
      if (!line.folded && laneH >= 48) { ctx.fillStyle = tokens.text3; ctx.font = canvasFont(10); ctx.fillText(lane?.mute ? d.words.lineOff : d.words.line, 25, mid + 15); ctx.font = canvasFont(11) }
      continue
    }
    ctx.beginPath()
    ctx.arc(13, y + laneH / 2, 4.5, 0, 7)
    if (lane?.mute) { ctx.strokeStyle = tokens.text3; ctx.lineWidth = 1.5; ctx.stroke() } else { ctx.fillStyle = tokens.text2; ctx.fill() }
    ctx.fillStyle = lane?.name ? (lane.mute ? tokens.text3 : tokens.text) : tokens.text3
    ctx.fillText(fitText(ctx, lane?.name || d.words.lane(l + 1), headW - 32), 25, y + laneH / 2 + 0.5)
  }

  // ---- ruler: bars, loop, markers ----
  ctx.fillStyle = tokens.bg2
  ctx.fillRect(0, 0, w, rulerH)
  ctx.save()
  ctx.beginPath()
  ctx.rect(headW, 0, w - headW, h)
  ctx.clip()
  if (d.loop) {
    const a = tickToX(v, d.loop[0]), b = tickToX(v, d.loop[1])
    ctx.fillStyle = alpha(tokens.focus, 0.16)
    ctx.fillRect(a, 0, b - a, rulerH)
    ctx.fillStyle = alpha(tokens.focus, 0.03)
    ctx.fillRect(a, rulerH, b - a, h - rulerH)
    ctx.fillStyle = tokens.focus
    ctx.fillRect(a, rulerH - 2, b - a, 2)
  }
  ctx.font = canvasFont(10)
  const every = bar * v.ppt >= 30 ? 1 : bar * v.ppt >= 15 ? 2 : bar * v.ppt >= 7.5 ? 4 : bar * v.ppt >= 3.5 ? 8 : 16
  for (let b = Math.floor(t0 / bar); b * bar <= t1; b++) {
    if (b % every) continue
    const x = Math.round(tickToX(v, b * bar))
    ctx.fillStyle = tokens.line2
    ctx.fillRect(x, rulerH - 6, 1, 6)
    ctx.fillStyle = tokens.text2
    ctx.fillText(String(b + 1), x + 4, rulerH - 8)
  }
  ctx.font = canvasFont(10, 600)
  for (const m of p.markers) {
    const x = Math.round(tickToX(v, m.at))
    if (x < headW - 80 || x > w) continue
    const label = fitText(ctx, m.name, 120)
    const wide = ctx.measureText(label).width + 10
    ctx.fillStyle = tokens.text
    roundRect(ctx, x, 1, wide, 11, 2)
    ctx.fill()
    ctx.fillRect(x, 1, 1, rulerH - 1)
    ctx.fillStyle = tokens.bg0
    ctx.fillText(label, x + 5, 7)
  }
  const end = songEnd(p)
  if (end > 0) { ctx.fillStyle = tokens.line2; ctx.fillRect(Math.round(tickToX(v, end)), rulerH, 1, h - rulerH) }
  if (d.playhead !== null) {
    const x = Math.round(tickToX(v, d.playhead))
    ctx.fillStyle = tokens.focus
    ctx.fillRect(x, 0, 1, h)
    ctx.beginPath(); ctx.moveTo(x - 4, 0); ctx.lineTo(x + 5, 0); ctx.lineTo(x + 0.5, 6); ctx.fill()
  }
  ctx.restore()
  ctx.fillStyle = tokens.line
  ctx.fillRect(0, rulerH - 1, w, 1)
  ctx.fillRect(headW - 1, 0, 1, h)
}

function drawClip(ctx: CanvasRenderingContext2D, v: SongView, d: SongData, c: Clip, y: number): void {
  const p = d.project
  const x = tickToX(v, c.at), wide = Math.max(4, c.len * v.ppt) - 1, tall = laneHeight(v, c.lane) - 3
  const on = d.sel.has(c.id)
  const quiet = c.mute || p.playlist.lanes[c.lane]?.mute
  const pat = c.what.kind === 'pattern' ? patternOf(p, c.what.pattern) : undefined
  const auto = c.what.kind === 'automation' ? p.automations.find(a => a.id === (c.what as { automation: number }).automation) : undefined
  const sample = c.what.kind === 'audio' ? p.samples.find(s => s.id === (c.what as { sample: number }).sample) : undefined
  // An automation wears the colour of what it moves, so the line of the bass filter is found beside the bass.
  const moved = auto?.target
  const owner = !moved ? undefined : moved.of === 'channel' ? p.channels.find(x => x.id === moved.id)?.color : p.mixer.find(s => s.id === (moved.of === 'slot' ? moved.strip : moved.id))?.color
  const color = pat?.color ?? owner ?? (c.what.kind === 'audio' ? p.mixer.find(s => s.id === (c.what as { strip: number }).strip)?.color ?? '#aab2c0' : '#aab2c0')
  // A fitted sound says so in its title: it is the one clip whose length in seconds changes with the tempo. So does one with another pitch.
  const what = c.what.kind === 'audio' ? c.what : undefined
  const fit = what?.fit
  const bars = fit ? fit / barTicks(p) : 0
  // On its own lane a line is called what its knob is called now, in the language of the window.
  const head = auto ? d.lines.get(c.lane) : undefined
  const name = pat ? pat.name : auto ? head?.name ?? auto.name : sample ? [sample.name, ...(fit ? [d.words.fitted(Math.round(bars * 100) / 100)] : []), ...(what?.semitones ? [d.words.pitched(what.semitones)] : [])].join(' · ') : ''

  ctx.save()
  roundRect(ctx, x, y + 1, wide, tall, 3)
  ctx.clip()
  ctx.globalAlpha = quiet ? 0.35 : 1
  ctx.fillStyle = shade(color, auto ? -0.72 : -0.55)
  ctx.fillRect(x, y + 1, wide, tall)
  ctx.fillStyle = on ? shade(color, 0.3) : color
  ctx.fillRect(x, y + 1, wide, TITLE)
  if (wide > 22) {
    ctx.font = canvasFont(10, 600)
    ctx.textBaseline = 'middle'
    ctx.fillStyle = inkOn(color)
    ctx.fillText(fitText(ctx, name, wide - 8), x + 4, y + 1 + TITLE / 2 + 0.5)
  }
  const top = y + TITLE + 3, room = tall - TITLE - 5
  if (pat && room > 4 && pat.len > 0) {
    // The pattern's notes, as often as the clip repeats it.
    const span = spanOf(pat)
    const rows = Math.max(8, span.hi - span.lo + 1)
    ctx.fillStyle = shade(color, 0.25)
    const first = Math.floor(c.from / pat.len)
    for (let k = first; k * pat.len - c.from < c.len; k++) {
      const base = c.at - c.from + k * pat.len
      if (k > first || c.from % pat.len === 0) { if (k * pat.len - c.from > 0) { ctx.fillStyle = alpha('#0e1013', 0.45); ctx.fillRect(tickToX(v, base), y + 1 + TITLE, 1, tall - TITLE); ctx.fillStyle = shade(color, 0.25) } }
      for (const part of Object.values(pat.parts)) for (const n of part) {
        if (n.t >= pat.len) break
        const nx = tickToX(v, base + n.t)
        if (nx > x + wide) break
        if (nx + n.d * v.ppt < x) continue
        ctx.fillRect(nx, top + (1 - (n.n - span.lo + 0.5) / rows) * room - 1, Math.max(1.5, Math.min(n.d, pat.len - n.t) * v.ppt - 0.5), Math.max(1.5, Math.min(3, room / rows)))
      }
    }
  } else if (auto && !head?.folded) {
    const pts = auto.points
    ctx.strokeStyle = tokens.text
    ctx.lineWidth = 1.5
    ctx.beginPath()
    const box = lineBox(v, c)
    if (pts.length) {
      const firstPt = pointXY(v, c, pts[0]!)
      ctx.moveTo(x, firstPt.y)
      for (let i = 0; i < pts.length; i++) {
        const a = pointXY(v, c, pts[i]!)
        const prev = i > 0 ? pts[i - 1]! : undefined
        if (prev && prev.bend !== 0) {
          // A bent stretch is walked in small pieces along the same curve the engine uses.
          const from = pointXY(v, c, prev)
          for (let s = 1; s <= 12; s++) { const u = s / 12; ctx.lineTo(from.x + (a.x - from.x) * u, from.y + (a.y - from.y) * bendShare(u, prev.bend)) }
        } else ctx.lineTo(a.x, a.y)
      }
      ctx.lineTo(x + wide, pointXY(v, c, pts[pts.length - 1]!).y)
    } else { ctx.moveTo(x, box.top + box.height); ctx.lineTo(x + wide, box.top + box.height) }
    ctx.stroke()
    pts.forEach((pt, i) => {
      const a = pointXY(v, c, pt)
      if (a.x < x - 4 || a.x > x + wide + 4) return
      const hot = d.hot?.clip === c.id && d.hot.point === i
      ctx.beginPath()
      ctx.arc(a.x, a.y, hot ? 4.5 : 3, 0, 7)
      ctx.fillStyle = hot ? tokens.focus : tokens.bg0
      ctx.fill()
      ctx.stroke()
    })
    // Under the mouse the line shows where its ways can be bent: a small diamond in the middle of each.
    if (d.overLane === c.lane) for (let i = 0; i + 1 < pts.length; i++) {
      const at = bendXY(pts, v, c, i)
      if (!at || at.x < x || at.x > x + wide) continue
      const hot = d.hotBend?.clip === c.id && d.hotBend.index === i
      const r = hot ? 5 : 3.5
      ctx.beginPath()
      ctx.moveTo(at.x, at.y - r); ctx.lineTo(at.x + r, at.y); ctx.lineTo(at.x, at.y + r); ctx.lineTo(at.x - r, at.y)
      ctx.closePath()
      ctx.fillStyle = hot ? tokens.focus : tokens.bg0
      ctx.fill()
      ctx.lineWidth = 1
      ctx.stroke()
      ctx.lineWidth = 1.5
    }
  } else if (sample) {
    const peaks = d.peaks.get(sample.id)
    ctx.fillStyle = shade(color, 0.25)
    const mid = top + room / 2
    if (peaks && peaks.length >= 2) {
      const buckets = peaks.length / 2
      const frames = sample.frames / sample.rate
      const secPerTick = 60 / p.bpm / PPQ
      // The wave as loud as the clip plays it: its volume, and its fades.
      const loud = dbToGain(what?.gainDb ?? 0), rise = (what?.fadeIn ?? 0) * v.ppt, fall = (what?.fadeOut ?? 0) * v.ppt
      for (let px = Math.max(0, Math.floor(-x)); px < wide; px++) {
        // How far into the sound this pixel is, 0 to 1: by the clock, or by what the sound is fitted to.
        const share = fit ? (c.from + px / v.ppt) / fit : ((c.from + px / v.ppt) * secPerTick) / frames
        if (share >= 1) break
        const b = Math.min(buckets - 1, Math.floor(share * buckets))
        const gain = loud * Math.min(1, rise > 0 ? px / rise : 1, fall > 0 ? (wide - px) / fall : 1)
        const lo = Math.max(-1, peaks[b * 2]! * gain), hi = Math.min(1, peaks[b * 2 + 1]! * gain)
        ctx.fillRect(x + px, mid - hi * room * 0.48, 1, Math.max(1, (hi - lo) * room * 0.48))
      }
    } else ctx.fillRect(x, mid, wide, 1)
  }
  ctx.restore()
  if (on) { ctx.strokeStyle = tokens.focus; ctx.lineWidth = 1; roundRect(ctx, x + 0.5, y + 1.5, wide - 1, tall - 1, 3); ctx.stroke() }
}
