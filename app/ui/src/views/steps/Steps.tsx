// The step view: a row for each channel, a cell for each sixteenth. Left paints, right clears, the wheel over a set
// cell changes how hard it hits. A row whose notes are more than steps shows them small and opens the piano roll.
import { type JSX, type PointerEvent, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { addMenu, channelMenu } from '../../app/commands'
import type { ParamInfo } from '../../catalog'
import { t, useT } from '../../i18n'
import { at, roundRect, useCanvas } from '../../look/canvas'
import { setHint } from '../../look/hint'
import { openMenu } from '../../look/Menu'
import { ParamKnob } from '../../look/ParamKnob'
import { ProjectKnob } from '../../look/ProjectKnob'
import { IconBtn, Pick, Rename } from '../../look/parts'
import { alpha, shade, tokens } from '../../look/tokens'
import { type Channel, STEP, barTicks, partOf, patternOf } from '../../model'
import { audible, setChannel, soloChannel } from '../../store/actions/channels'
import { isStepPart, setStepVelocity } from '../../store/actions/notes'
import { growPattern } from '../../store/actions/patterns'
import { setSwing } from '../../store/actions/project'
import { begin, cancel, during, edit, end, useDoc } from '../../store/doc'
import { live } from '../../store/live'
import { patternPlayhead, ping } from '../../store/play'
import { focusChannel, showView, toast, ui, useUi } from '../../store/ui'
import { type Grid, type Stroke, applyStroke, extendStroke, fitGrid, gridWidth, rowAt, startStroke, stepAt, stepX, stepsOf } from './grid'

/** The pattern gets `bars` long. New bars repeat what was there, in one step of undo, and a line says so. */
export function setPatternBars(pattern: number, bars: number): void {
  const before = useDoc.getState().project
  const was = patternOf(before, pattern)
  if (!was || !edit(t('undo.patternLen'), p => growPattern(p, pattern, bars * barTicks(p)))) return
  const now = patternOf(useDoc.getState().project, pattern)
  if (now && now.len > was.len && now.parts !== was.parts) toast(t('steps.grown'))
}
/** Ctrl+B in the step view: the whole pattern once more right after itself, up to sixteen bars. */
export function stepsKey(e: KeyboardEvent): boolean {
  if (!(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey || (e.key.toLowerCase() !== 'b' && e.key.toLowerCase() !== 'd')) return false
  const s = useDoc.getState().project
  const pattern = ui().pattern
  const bars = Math.max(1, Math.round((patternOf(s, pattern)?.len ?? 0) / barTicks(s)))
  if (bars * 2 <= 16) setPatternBars(pattern, bars * 2)
  return true
}

const SWING: ParamInfo = { id: 'swing', name: { es: 'Swing', en: 'Swing' }, group: 'main', min: 0, max: 1, default: 0, unit: '', curve: 'lin' }
const HEAD = 296 // width of the part of a row that is not steps

export function StepsTools(): JSX.Element {
  const t = useT()
  const pattern = useUi(s => s.pattern)
  const bars = useDoc(s => Math.max(1, Math.round((patternOf(s.project, pattern)?.len ?? 0) / barTicks(s.project))))
  const swing = useDoc(s => s.project.swing)
  const setBars = (n: number) => setPatternBars(pattern, n)
  return (
    <>
      <Pick className="quiet" hint={t('steps.barsHint')} label={t('steps.bars', { n: bars })}
        items={() => [1, 2, 4, 8, 16].map(n => ({ label: t('steps.bars', { n }), checked: n === bars, run: () => setBars(n) }))} />
      <span className="label">{t('steps.swing')}</span>
      <ProjectKnob info={SWING} value={swing} change={setSwing} label={false} size={22} mergeKey="swing" hint={t('steps.swingHint')} />
      <span className="grow" />
      <button className="btn quiet" data-hint={t('add.hint')} onClick={e => openMenu(e.currentTarget, addMenu())}>+ {t('add.button')}</button>
    </>
  )
}

function Row({ c, on, active, open }: { c: Channel; on: boolean; active: boolean; open: boolean }): JSX.Element {
  const t = useT()
  const [naming, setNaming] = useState(false)
  const menu = (e: React.MouseEvent) => { e.preventDefault(); focusChannel(c.id); openMenu({ x: e.clientX, y: e.clientY }, channelMenu(c.id, () => setNaming(true))) }
  return (
    <div className={`step-row${active ? ' active' : ''}${on ? '' : ' off'}`} data-channel={c.id} onPointerDown={() => focusChannel(c.id)} onContextMenu={menu}>
      <button className={`dot${c.mute ? '' : ' on'}`} style={{ ['--c' as string]: c.color }} data-hint={t('ch.muteHint')} aria-label={t('ch.muteHint')} aria-pressed={!c.mute}
        onClick={e => { if (e.ctrlKey || e.shiftKey) edit(t('undo.solo'), p => soloChannel(p, c.id, e.shiftKey)); else edit(t('undo.mute'), p => setChannel(p, c.id, { mute: !c.mute })) }} />
      <button className={`btn small quiet solo${c.solo ? ' on' : ''}`} data-hint={t('ch.soloHint')} aria-pressed={c.solo} onClick={e => edit(t('undo.solo'), p => soloChannel(p, c.id, e.shiftKey))}>S</button>
      <ParamKnob target={{ of: 'channel', id: c.id, param: 'volumeDb' }} label={false} size={22} color={c.color} owner={c.name} />
      <ParamKnob target={{ of: 'channel', id: c.id, param: 'pan' }} label={false} size={22} color={c.color} owner={c.name} />
      <div className="name" data-hint={t('ch.nameHint')}>
        <Rename value={c.name} editing={naming || undefined} onClose={() => setNaming(false)} onDone={name => edit(t('undo.rename'), p => setChannel(p, c.id, { name }))} />
      </div>
      {open && <span className="open" style={{ background: c.color }} />}
      <IconBtn icon="more" small hint={t('ch.menuHint')} onClick={e => { focusChannel(c.id); openMenu(e.currentTarget, channelMenu(c.id, () => setNaming(true))) }} />
    </div>
  )
}

function StepsBody(): JSX.Element {
  const t = useT()
  const project = useDoc(s => s.project)
  const pattern = useUi(s => s.pattern)
  const channel = useUi(s => s.channel)
  const focus = useUi(s => s.focus)
  const mode = useUi(s => s.mode)
  const pat = patternOf(project, pattern)
  // The cells grow with the pane: the room is what is left beside the names of the channels.
  const [room, setRoom] = useState(0)
  const steps = stepsOf(project, pattern)
  const grid: Grid = useMemo(() => fitGrid(steps, project.beatsPerBar, room - HEAD - 34), [steps, project.beatsPerBar, room])
  const rows = project.channels
  const stroke = useRef<Stroke | null>(null)
  const wrap = useRef<HTMLDivElement>(null)

  const draw = (ctx: CanvasRenderingContext2D, w: number, h: number) => {
    ctx.fillStyle = tokens.bg1
    ctx.fillRect(0, 0, w, h)
    const head = patternPlayhead(project, pattern, mode, pattern, live.at)
    const now = live.playing && head !== null ? Math.floor(head / STEP) : -1
    rows.forEach((c, r) => {
      const y = r * grid.rowH + 4
      const ch = grid.rowH - 8
      const notes = partOf(pat, c.id)
      const sounding = audible(project, c)
      if (!isStepPart(notes, c.root)) {
        // More than steps: the notes themselves, small. One click opens them in the piano roll.
        const width = gridWidth(grid) - grid.gap
        roundRect(ctx, 0, y, width, ch, 3)
        ctx.fillStyle = tokens.bg2
        ctx.fill()
        let lo = 127, hi = 0
        for (const n of notes) { lo = Math.min(lo, n.n); hi = Math.max(hi, n.n) }
        const span = Math.max(6, hi - lo)
        ctx.fillStyle = sounding ? c.color : alpha(c.color, 0.35)
        const total = grid.steps * STEP
        for (const n of notes) {
          if (n.t >= total) break
          const x0 = stepX(grid, Math.floor(n.t / STEP)) + ((n.t % STEP) / STEP) * grid.cell
          const end = Math.min(total - 1, n.t + n.d)
          const x1 = stepX(grid, Math.floor(end / STEP)) + ((end % STEP) / STEP) * grid.cell
          ctx.fillRect(x0, y + 2 + (1 - (n.n - lo + 0.5) / (span + 1)) * (ch - 6), Math.max(2, x1 - x0 - 1), 2.5)
        }
        return
      }
      const set = new Map<number, number>()
      for (const n of notes) set.set(n.t / STEP, n.v)
      for (let s = 0; s < grid.steps; s++) {
        const x = stepX(grid, s)
        const v = set.get(s)
        roundRect(ctx, x, y, grid.cell, ch, 3)
        if (v === undefined) {
          // Every other beat a shade lighter: the eye finds "the three" without counting.
          ctx.fillStyle = Math.floor(s / 4) % 2 === 0 ? tokens.bg3 : tokens.bg2
          ctx.fill()
        } else {
          ctx.fillStyle = sounding ? shade(c.color, -0.55 * (1 - v)) : alpha(c.color, 0.3)
          ctx.fill()
        }
        if (s === now) { ctx.fillStyle = alpha(tokens.focus, v === undefined ? 0.14 : 0.45); ctx.fill() }
      }
    })
  }
  const canvas = useCanvas(draw, [project, pattern, grid, mode], () => live.playing)

  const cellAt = (e: { clientX: number; clientY: number }, loose = false) => {
    const el = canvas.ref.current
    if (!el) return null
    const { x, y } = at(e, el)
    const r = rowAt(grid, y, rows.length)
    const s = stepAt(grid, x, loose)
    const c = rows[r]
    return c && s >= 0 ? { channel: c.id, step: s, row: c } : null
  }
  const isSteps = (c: Channel) => isStepPart(partOf(pat, c.id), c.root)

  const down = (e: PointerEvent) => {
    if (e.button !== 0 && e.button !== 2) return
    const cell = cellAt(e)
    const el = canvas.ref.current
    const row = el ? rows[rowAt(grid, at(e, el).y, rows.length)] : undefined
    if (row) focusChannel(row.id)
    if (row && !isSteps(row)) { if (e.button === 0) showView('piano'); return }
    if (!cell) return
    e.currentTarget.setPointerCapture(e.pointerId)
    begin()
    const base = useDoc.getState().project
    const s = startStroke(base, pattern, cell, e.button === 2)
    stroke.current = s
    during(p => applyStroke(p, pattern, s))
    if (s.on) ping(cell.channel, cell.row.root)
  }
  const move = (e: PointerEvent) => {
    const s = stroke.current
    const cell = cellAt(e, !!s)
    if (!s) {
      const row = cell?.row
      setHint(row ? (isSteps(row) ? t('steps.cellHint') : t('steps.notesHint')) : '')
      return
    }
    if (!cell || !isSteps(cell.row)) return
    const next = extendStroke(s, cell)
    if (next === s) return
    stroke.current = next
    during(p => applyStroke(p, pattern, next))
  }
  const up = () => {
    const s = stroke.current
    if (!s) return
    stroke.current = null
    end(s.on ? t('undo.stepsOn') : t('undo.stepsOff'))
  }

  // The wheel over a set cell changes its velocity; anywhere else it scrolls the list as always.
  useEffect(() => {
    const el = canvas.ref.current
    if (!el) return
    const wheel = (e: WheelEvent) => {
      if (e.ctrlKey) return
      const cell = cellAt(e)
      if (!cell || !isSteps(cell.row)) return
      const note = partOf(pat, cell.channel).find(n => n.t === cell.step * STEP && n.n === cell.row.root)
      if (!note) return
      e.preventDefault()
      const v = Math.round((note.v + (e.deltaY < 0 ? 0.1 : -0.1)) * 10) / 10
      edit(t('undo.velocity'), p => setStepVelocity(p, pattern, cell.channel, cell.step, v), `stepv:${pattern}:${cell.channel}:${cell.step}`)
      setHint(t('steps.velocity', { n: Math.round(Math.min(1, Math.max(0.05, v)) * 100) }))
    }
    el.addEventListener('wheel', wheel, { passive: false })
    return () => el.removeEventListener('wheel', wheel)
  })
  useEffect(() => {
    const esc = (e: KeyboardEvent) => { if (e.key === 'Escape' && stroke.current) { stroke.current = null; cancel() } }
    window.addEventListener('keydown', esc)
    return () => window.removeEventListener('keydown', esc)
  }, [])

  const meters = useCanvas((ctx, w, h) => {
    ctx.fillStyle = tokens.bg2
    ctx.fillRect(0, 0, w, h)
    rows.forEach((c, r) => {
      const level = Math.min(1, live.channels[r] ?? 0)
      const y = r * grid.rowH + 5, hh = grid.rowH - 10
      ctx.fillStyle = tokens.bg0
      ctx.fillRect(0, y, w, hh)
      if (level > 0.005) { ctx.fillStyle = c.color; ctx.fillRect(0, y + hh * (1 - Math.sqrt(level)), w, hh * Math.sqrt(level)) }
    })
  }, [rows, grid], () => true)

  useLayoutEffect(() => {
    const el = wrap.current
    if (!el) return
    setRoom(el.clientWidth)
    const seen = new ResizeObserver(() => setRoom(el.clientWidth))
    seen.observe(el)
    return () => seen.disconnect()
  }, [])
  const height = rows.length * grid.rowH
  return (
    <div className="steps" ref={wrap}>
      <div className="steps-in" style={{ height: height + 44, ['--row-h' as string]: `${grid.rowH}px` }}>
        <div className="steps-head" style={{ width: HEAD }}>
          {rows.map(c => <Row key={c.id} c={c} on={audible(project, c)} active={c.id === channel} open={focus?.kind === 'channel' && focus.id === c.id} />)}
          <canvas className="row-meters" ref={meters.ref} style={{ height }} />
          <button className="btn quiet add" data-hint={t('add.hint')} onClick={e => openMenu(e.currentTarget, addMenu())}>+ {t('add.button')}</button>
        </div>
        <canvas ref={canvas.ref} className="steps-grid" data-grid={JSON.stringify(grid)} style={{ width: gridWidth(grid), height }} onPointerDown={down} onPointerMove={move} onPointerUp={up} onPointerCancel={up}
          onPointerLeave={() => setHint('')} onContextMenu={e => e.preventDefault()} />
      </div>
    </div>
  )
}

/** With no channel there is no grid, only the one thing to do next. */
export function Steps(): JSX.Element {
  const t = useT()
  const any = useDoc(s => s.project.channels.length > 0)
  if (any) return <StepsBody />
  return (
    <div className="empty">
      <p>{t('steps.empty')}</p>
      <button className="btn main" onClick={e => openMenu(e.currentTarget, addMenu())}>{t('add.button')}</button>
    </div>
  )
}
