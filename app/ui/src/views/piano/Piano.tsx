// The piano roll. Left draws, right deletes, a drag moves, the right end of a note lengthens it, Ctrl and a drag
// selects, Shift and a drag copies, Alt lets go of the grid. The wheel scrolls, Ctrl and the wheel zoom at the mouse,
// the middle button drags the view. What is put down is heard.
import { type JSX, type PointerEvent, useEffect, useRef } from 'react'
import { addMenu } from '../../app/commands'
import { useT } from '../../i18n'
import { at, useCanvas } from '../../look/canvas'
import { setHint } from '../../look/hint'
import { openMenu } from '../../look/Menu'
import { type Note, type Ticks, STEP, barTicks, channelOf, partOf, patternOf } from '../../model'
import { noteName } from '../../model/music'
import { setPart } from '../../store/actions/notes'
import { begin, cancel, during, end, inGesture, useDoc } from '../../store/doc'
import { live } from '../../store/live'
import { noteOff, noteOn, patternPlayhead } from '../../store/play'
import { seek } from '../../store/transport'
import { setUi, snapTicks, ui, useUi } from '../../store/ui'
import { drawPiano } from './draw'
import { type Edit, addNotes, copyNotes, drawVelocities, moveNotes, resizeNotes, snapDown, snapNear } from './edit'
import { type PianoView, fit, gridH, hitNote, notesInRect, regionAt, velAt, xToTick, yToNote, zoomAt } from './hit'
import { chordOn, noteLen, rememberLen, rememberMouse } from './ops'

// The view outlives the component, so that going to the mixer and back finds the notes where they were.
const saved = { x0: 0, ppt: 0, top: 78, rowH: 16, shown: '' }
const KEYS = 56, RULER = 22, VEL = 76

type Drag =
  | { kind: 'move'; base: Edit; tick: Ticks; note: number; grab: Note; label: string; lastN: number }
  | { kind: 'size'; base: Edit; tick: Ticks; grab: Note; grabIndex: number }
  | { kind: 'erase'; base: readonly Note[]; gone: Set<Note> }
  | { kind: 'band'; x: number; y: number; keep: ReadonlySet<number> }
  | { kind: 'pan'; x: number; y: number; x0: number; top: number }
  | { kind: 'vel'; base: readonly Note[]; cur: readonly Note[]; only: ReadonlySet<number> | null; tick: Ticks; v: number; x: number; y: number; lastTick: Ticks; lastV: number }
  | { kind: 'keys'; note: number }
  | { kind: 'seek' }

function PianoBody(): JSX.Element {
  const t = useT()
  const project = useDoc(s => s.project)
  const pattern = useUi(s => s.pattern)
  const channel = useUi(s => s.channel)
  const sel = useUi(s => s.pianoSel)
  const ghostsOn = useUi(s => s.ghosts)
  const mode = useUi(s => s.mode)
  const snap = useUi(s => s.snap)
  const pat = patternOf(project, pattern)
  const ch = channelOf(project, channel)
  const notes = partOf(pat, channel)
  const drag = useRef<Drag | null>(null)
  const size = useRef({ w: 0, h: 0 })
  const over = useRef<{ band: { x: number; y: number; w: number; h: number } | null; lit: number | null; velLine: { x0: number; y0: number; x1: number; y1: number } | null }>({ band: null, lit: null, velLine: null })
  const sounding = useRef<string[]>([])
  const length = pat?.len ?? 0
  const bar = barTicks(project)

  const view = (): PianoView => {
    const reach = Math.max(length, notes.reduce((m, n) => Math.max(m, n.t + n.d), 0)) + 8 * bar
    const v = fit({ w: size.current.w, h: size.current.h, keysW: KEYS, rulerH: RULER, velH: VEL, x0: saved.x0, ppt: saved.ppt || 0.1, top: saved.top, rowH: saved.rowH }, reach)
    saved.x0 = v.x0
    saved.top = v.top
    return v
  }

  // A channel or pattern that was not on screen yet: its notes come to the middle, or the note its steps play.
  // Done when drawing, because only then the height is known: framed for a pane of no height, the notes sit at the edge.
  const frame = () => {
    const id = `${pattern}:${channel}`
    if (saved.shown === id || !ch || size.current.h < 80) return
    saved.shown = id
    const rows = Math.max(4, gridH(view()) / saved.rowH)
    const mid = notes.length ? (Math.min(...notes.map(n => n.n)) + Math.max(...notes.map(n => n.n))) / 2 : ch.root
    if (!notes.some(n => n.n <= saved.top && n.n > saved.top - rows) || !notes.length) saved.top = Math.round(mid + rows / 2)
  }

  const canvas = useCanvas((ctx, w, h) => {
    size.current = { w, h }
    frame()
    // The first time, the whole pattern (two bars at least) fits the width.
    if (!saved.ppt && w > KEYS) saved.ppt = (w - KEYS - 12) / Math.max(length, 2 * bar)
    const head = live.playing ? patternPlayhead(project, pattern, mode, pattern, live.at) : null
    let v = view()
    // The page turns when the play line runs out of it, unless a hand is at work.
    if (head !== null && !drag.current) {
      const x = KEYS + (head - v.x0) * v.ppt
      if (x > w - 8 || x < KEYS) { saved.x0 = Math.max(0, head - 24 / v.ppt); v = view() }
    }
    drawPiano(ctx, v, {
      notes, sel, color: ch?.color ?? '#aab2c0', key: project.key, length, beatsPerBar: project.beatsPerBar, playhead: head, ...over.current,
      ghosts: ghostsOn && pat ? project.channels.filter(c => c.id !== channel && pat.parts[String(c.id)]).map(c => ({ notes: partOf(pat, c.id), color: c.color })) : [],
    })
  }, [project, pattern, channel, sel, ghostsOn, mode], () => live.playing)

  const write = (list: readonly Note[]) => during(p => setPart(p, pattern, channel, list))
  const show = (e: Edit) => { write(e.notes); setUi({ pianoSel: e.sel }) }
  const sound = (list: number[], velocity = 0.8) => {
    for (const k of sounding.current) noteOff(k)
    sounding.current = list.map((n, i) => { const k = `piano:${i}`; noteOn(k, channel, n, velocity); return k })
  }
  const grid = (e: { altKey: boolean }): Ticks => (e.altKey ? 1 : snapTicks(snap, project))

  const down = (e: PointerEvent<HTMLCanvasElement>) => {
    if (!ch || !pat || drag.current) return
    const el = e.currentTarget
    const { x, y } = at(e, el)
    const v = view()
    const where = regionAt(v, x, y)
    el.setPointerCapture(e.pointerId)
    if (e.button === 1) { e.preventDefault(); drag.current = { kind: 'pan', x, y, x0: v.x0, top: v.top }; return }
    if (where === 'ruler') { drag.current = { kind: 'seek' }; seekTo(xToTick(v, x)); return }
    if (where === 'keys') { const n = yToNote(v, y); drag.current = { kind: 'keys', note: n }; over.current.lit = n; sound([n]); canvas.invalidate(); return }
    if (where === 'vel') {
      if (e.button !== 0) return
      const tick = xToTick(v, x), vel = velAt(v, y)
      begin()
      const only = sel.size ? sel : null
      const reach = 5 / v.ppt
      const cur = e.shiftKey ? notes : drawVelocities(notes, only, tick - reach, vel, tick + reach, vel)
      drag.current = { kind: 'vel', base: notes, cur, only, tick, v: vel, x, y, lastTick: tick, lastV: vel }
      write(cur)
      return
    }
    if (where !== 'grid') return
    const tick = Math.max(0, xToTick(v, x)), n = yToNote(v, y)
    if (e.button === 2) {
      begin()
      const hit = hitNote(notes, v, x, y)
      const gone = new Set<Note>(hit ? [notes[hit.index]!] : [])
      drag.current = { kind: 'erase', base: notes, gone }
      setUi({ pianoSel: new Set() })
      if (hit) write(notes.filter(q => !gone.has(q)))
      return
    }
    if (e.button !== 0) return
    if (e.ctrlKey || e.metaKey) { drag.current = { kind: 'band', x, y, keep: e.shiftKey ? sel : new Set() }; if (!e.shiftKey) setUi({ pianoSel: new Set() }); return }
    const hit = hitNote(notes, v, x, y)
    begin()
    if (!hit) {
      // Empty grid: a note of the remembered length, or the chord that is chosen, and the hand keeps hold of it.
      const g = grid(e)
      const start = snapDown(tick, g)
      const base = addNotes(notes, chordOn(n, ui().chord).map(k => ({ t: start, d: noteLen(), n: k, v: 0.8 })))
      const grab = base.notes[[...base.sel][0] ?? 0]!
      drag.current = { kind: 'move', base, tick, note: n, grab, label: t('undo.addNote'), lastN: n }
      show(base)
      sound([...base.sel].map(i => base.notes[i]!.n))
      return
    }
    const grab = notes[hit.index]!
    const chosen = sel.has(hit.index) ? sel : new Set([hit.index])
    if (hit.part === 'end') {
      drag.current = { kind: 'size', base: { notes: notes as Note[], sel: new Set(chosen) }, tick, grab, grabIndex: hit.index }
      setUi({ pianoSel: chosen })
      return
    }
    const base = e.shiftKey ? copyNotes(notes, chosen) : { notes: notes as Note[], sel: new Set(chosen) }
    drag.current = { kind: 'move', base, tick, note: n, grab, label: e.shiftKey ? t('undo.copyNotes') : t('undo.moveNotes'), lastN: grab.n }
    if (e.shiftKey) show(base); else setUi({ pianoSel: chosen })
    sound([grab.n], grab.v)
  }

  const seekTo = (tick: Ticks) => {
    const at = Math.max(0, snapNear(tick, STEP))
    if (mode === 'pattern') { seek(Math.min(at, Math.max(0, length - 1))); return }
    const clip = project.playlist.clips.find(c => c.what.kind === 'pattern' && c.what.pattern === pattern && at < c.len)
    if (clip) seek(clip.at + at)
  }

  const move = (e: PointerEvent<HTMLCanvasElement>) => {
    const el = e.currentTarget
    const { x, y } = at(e, el)
    const v = view()
    const d = drag.current
    const tick = xToTick(v, x)
    rememberMouse(tick)
    if (!d) { hover(el, v, x, y); return }
    switch (d.kind) {
      case 'pan': saved.x0 = d.x0 - (x - d.x) / v.ppt; saved.top = d.top + (y - d.y) / v.rowH; canvas.invalidate(); break
      case 'seek': seekTo(tick); break
      case 'keys': { const n = yToNote(v, y); if (n !== d.note && n >= 0 && n <= 127) { d.note = n; over.current.lit = n; sound([n]); canvas.invalidate() } break }
      case 'band': {
        over.current.band = { x: Math.min(d.x, x), y: Math.min(d.y, y), w: Math.abs(x - d.x), h: Math.abs(y - d.y) }
        const inside = notesInRect(notes, v, d.x, d.y, x, y)
        for (const i of d.keep) inside.add(i)
        setUi({ pianoSel: inside })
        canvas.invalidate()
        break
      }
      case 'erase': {
        const now = d.base.filter(q => !d.gone.has(q))
        const hit = hitNote(now, v, x, y)
        if (hit) { d.gone.add(now[hit.index]!); write(d.base.filter(q => !d.gone.has(q))) }
        break
      }
      case 'move': {
        const g = grid(e)
        // The note in hand lands on the grid; the others keep their distance to it.
        const dt = snapNear(d.grab.t + (tick - d.tick), g) - d.grab.t
        const dn = yToNote(v, y) - d.note
        const next = moveNotes(d.base.notes, d.base.sel, dt, dn)
        show(next)
        const first = next.notes[[...next.sel][0] ?? 0]
        if (first && d.grab.n + dn !== d.lastN) { d.lastN = d.grab.n + dn; sound([...next.sel].map(i => next.notes[i]!.n).slice(0, 6)) }
        setHint(first ? `${noteName(Math.min(127, Math.max(0, d.grab.n + dn)))} · ${place(first.t)}` : '')
        break
      }
      case 'size': {
        const g = grid(e)
        const endAt = d.grab.t + d.grab.d
        const dd = snapNear(endAt + (tick - d.tick), g) - endAt
        const next = resizeNotes(d.base.notes, d.base.sel, dd, g === 1 ? 10 : Math.min(g, STEP))
        show(next)
        const now = next.notes[d.grabIndex]
        if (now) { rememberLen(now.d); setHint(t('piano.length', { n: (now.d / STEP).toFixed(now.d % STEP ? 2 : 0) })) }
        break
      }
      case 'vel': {
        const vel = velAt(v, y)
        if (e.shiftKey) {
          // Shift draws one straight line from where the hand went down.
          // The stems at both ends count when the hand is a few pixels beside them: the first note of a bar sits at the very edge.
          const out = (tick >= d.tick ? 1 : -1) * (5 / v.ppt)
          d.cur = drawVelocities(d.base, d.only, d.tick - out, d.v, tick + out, vel)
          over.current.velLine = { x0: d.x, y0: d.y, x1: x, y1: y }
        } else {
          const reach = 5 / v.ppt
          d.cur = drawVelocities(d.cur, d.only, Math.min(d.lastTick, tick) - reach, tick >= d.lastTick ? d.lastV : vel, Math.max(d.lastTick, tick) + reach, tick >= d.lastTick ? vel : d.lastV)
          over.current.velLine = null
        }
        d.lastTick = tick; d.lastV = vel
        write(d.cur)
        setHint(t('piano.velocity', { n: Math.round(vel * 100) }))
        canvas.invalidate()
        break
      }
    }
  }
  const place = (tick: Ticks) => `${Math.floor(tick / bar) + 1}.${Math.floor((tick % bar) / 960) + 1}.${Math.floor((tick % 960) / STEP) + 1}`

  const hover = (el: HTMLCanvasElement, v: PianoView, x: number, y: number) => {
    const where = regionAt(v, x, y)
    const hit = where === 'grid' ? hitNote(notes, v, x, y) : null
    el.style.cursor = hit?.part === 'end' ? 'ew-resize' : where === 'ruler' ? 'pointer' : where === 'vel' ? 'crosshair' : 'default'
    setHint(where === 'grid' ? (hit ? (hit.part === 'end' ? t('piano.endHint') : t('piano.noteHint', { note: noteName(notes[hit.index]!.n), v: Math.round(notes[hit.index]!.v * 100) })) : t('piano.gridHint'))
      : where === 'vel' ? t('piano.velHint') : where === 'keys' ? t('piano.keysHint') : where === 'ruler' ? t('piano.rulerHint') : '')
  }

  const up = () => {
    const d = drag.current
    if (!d) return
    drag.current = null
    for (const k of sounding.current) noteOff(k)
    sounding.current = []
    over.current = { band: null, lit: null, velLine: null }
    canvas.invalidate()
    if (d.kind === 'move') end(d.label)
    else if (d.kind === 'size') end(t('undo.resizeNotes'))
    else if (d.kind === 'erase') end(t('undo.deleteNotes'))
    else if (d.kind === 'vel') end(t('undo.velocity'))
    else if (inGesture()) end('')
  }

  useEffect(() => {
    const el = canvas.ref.current
    if (!el) return
    const wheel = (e: WheelEvent) => {
      e.preventDefault()
      const { x, y } = at(e, el)
      const v = view()
      const dir = e.deltaY < 0 ? 1 : -1
      if (e.ctrlKey || e.metaKey) { const z = zoomAt(v, Math.max(KEYS, x), dir > 0 ? 1.25 : 0.8); saved.ppt = z.ppt; saved.x0 = z.x0 }
      else if (e.altKey) {
        // Alt and the wheel make the rows taller or flatter, around the note under the mouse.
        const note = v.top - (y - RULER) / v.rowH
        saved.rowH = Math.min(30, Math.max(7, v.rowH + dir * 2))
        saved.top = note + (y - RULER) / saved.rowH
      } else if (e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY)) saved.x0 = v.x0 + ((e.deltaX || e.deltaY) > 0 ? 1 : -1) * (90 / v.ppt)
      else saved.top = v.top + dir * 3
      canvas.invalidate()
    }
    const key = (e: KeyboardEvent) => { if (e.key === 'Escape' && drag.current) { drag.current = null; over.current = { band: null, lit: null, velLine: null }; for (const k of sounding.current) noteOff(k); sounding.current = []; cancel(); canvas.invalidate() } }
    el.addEventListener('wheel', wheel, { passive: false })
    window.addEventListener('keydown', key, true)
    return () => { el.removeEventListener('wheel', wheel); window.removeEventListener('keydown', key, true) }
  })

  return (
    <canvas ref={canvas.ref} className="fill" data-view="piano" onPointerDown={down} onPointerMove={move} onPointerUp={up} onPointerCancel={up}
      onPointerLeave={() => { setHint(''); rememberMouse(null) }} onContextMenu={e => e.preventDefault()} onAuxClick={e => e.preventDefault()} />
  )
}

/** The canvas is only there when there is a channel to write for; without one, the one thing to do is to add it. */
export function Piano(): JSX.Element {
  const t = useT()
  const ready = useDoc(s => !!channelOf(s.project, ui().channel) && !!patternOf(s.project, ui().pattern))
  useUi(s => `${s.channel}:${s.pattern}`)
  if (ready) return <PianoBody />
  return (
    <div className="empty">
      <p>{t('piano.empty')}</p>
      <button className="btn main" onClick={e => openMenu(e.currentTarget, addMenu())}>{t('add.button')}</button>
    </div>
  )
}

/** For tests and pictures: the view as it stands, and a way to set it. */
export const pianoView = { get: () => ({ ...saved }), set: (v: Partial<typeof saved>) => { Object.assign(saved, v) } }
