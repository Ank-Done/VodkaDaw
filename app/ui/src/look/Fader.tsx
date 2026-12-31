// The fader of a mixer strip, with its meter beside it. It is a knob laid out straight: drag, wheel, double click
// for 0 dB, right click to type or automate. Most of its length is for the levels a mix is made of.
import { type JSX, type PointerEvent, useEffect, useRef, useState } from 'react'
import { VOLUME, readValue, showValue } from '../catalog'
import { useT } from '../i18n'
import type { Target } from '../model'
import { removeAutomation } from '../store/actions/automation'
import { sameTarget } from '../store/actions/target'
import { edit, useDoc } from '../store/doc'
import { live } from '../store/live'
import { setParam, turn, turnBegin, turnEnd } from '../store/sync'
import { goToLine, openLine, useLineValue } from '../store/lines'
import { useUi } from '../store/ui'
import { useCanvas } from './canvas'
import { openMenu } from './Menu'
import { knobValue } from './Knob'
import { tokens } from './tokens'

/** Where a level stands on the fader, 0 at the bottom. The lowest quarter holds -60 to -24 dB, the rest -24 to +12. */
export const dbToPos = (db: number): number => (db <= -24 ? Math.max(0, (db + 60) / 36) * 0.25 : 0.25 + (Math.min(12, db) + 24) / 36 * 0.75)
export const posToDb = (pos: number): number => { const p = Math.min(1, Math.max(0, pos)); return p <= 0.25 ? -60 + (p / 0.25) * 36 : -24 + ((p - 0.25) / 0.75) * 36 }

export function Fader({ target, value: kept, color, name, strip }: { target: Target; value: number; color: string; name: string; strip: number }): JSX.Element {
  const t = useT()
  const lang = useUi(s => s.lang)
  const auto = useDoc(s => s.project.automations.find(a => sameTarget(a.target, target))?.id)
  const moving = useLineValue(target, VOLUME)
  const [typing, setTyping] = useState<string | null>(null)
  // In the hand the hand's value, with a line where the line has it, else the value kept: everything starts from here.
  const [hand, setHand] = useState<number | null>(null)
  const value = knobValue(kept, moving, hand)
  const drag = useRef<{ y: number; pos: number } | null>(null)
  const box = useRef<HTMLDivElement>(null)
  const latest = useRef(value)
  latest.current = value
  const peak = useRef([0, 0])
  const label = t('undo.turn', { name: VOLUME.name[lang] })

  const meter = useCanvas((ctx, w, h) => {
    ctx.fillStyle = tokens.bg2
    ctx.fillRect(0, 0, w, h)
    const lr = live.strips[strip] ?? [0, 0]
    const half = (w - 2) / 2
    for (let i = 0; i < 2; i++) {
      const gain = lr[i] ?? 0
      const pos = gain <= 0.001 ? 0 : dbToPos(20 * Math.log10(gain))
      peak.current[i] = Math.max(pos, (peak.current[i] ?? 0) - 0.01)
      const x = i * (half + 2)
      ctx.fillStyle = tokens.bg0
      ctx.fillRect(x, 0, half, h)
      ctx.fillStyle = gain > 1 ? tokens.rec : color
      ctx.fillRect(x, h * (1 - pos), half, h * pos)
      ctx.fillStyle = tokens.text
      ctx.fillRect(x, Math.max(0, h * (1 - peak.current[i]!) - 1), half, 1)
    }
    // The line of 0 dB: above it the strip is louder than it came in.
    ctx.fillStyle = tokens.line2
    ctx.fillRect(0, Math.round(h * (1 - dbToPos(0))), w, 1)
  }, [color, strip], () => true)

  const height = () => Math.max(40, (box.current?.clientHeight ?? 100) - 14)
  const down = (e: PointerEvent) => {
    if (e.button !== 0 || typing !== null) return
    e.currentTarget.setPointerCapture(e.pointerId)
    if (!turnBegin(target)) return
    drag.current = { y: e.clientY, pos: dbToPos(value) }
    setHand(value)
  }
  const move = (e: PointerEvent) => {
    const d = drag.current
    if (!d) return
    // A short fader in a small pane would jump many dB for a few pixels: the hand always has at least 220 px of travel.
    d.pos = Math.min(1, Math.max(0, d.pos + ((d.y - e.clientY) / Math.max(220, height())) * (e.shiftKey ? 0.15 : 1)))
    d.y = e.clientY
    const db = Math.round(posToDb(d.pos) * 10) / 10
    if (db !== latest.current) { setHand(db); turn(db, target) }
  }
  const up = () => { if (drag.current) { drag.current = null; setHand(null); turnEnd(label, target) } }
  const shown = value
  // A fader that goes away in the hand lets go first.
  useEffect(() => () => { if (drag.current) { drag.current = null; turnEnd(label, target) } }, [])
  useEffect(() => {
    const el = box.current
    if (!el) return
    const wheel = (e: WheelEvent) => { e.preventDefault(); setParam(target, Math.min(12, Math.max(-60, Math.round((latest.current + (e.deltaY < 0 ? 1 : -1) * (e.shiftKey ? 0.1 : 0.5)) * 10) / 10)), label) }
    el.addEventListener('wheel', wheel, { passive: false })
    return () => el.removeEventListener('wheel', wheel)
  })
  const commit = () => { const v = typing === null ? null : readValue(VOLUME, typing, lang); setTyping(null); if (v !== null) setParam(target, v, label) }
  const menu = (e: React.MouseEvent) => {
    e.preventDefault()
    openMenu({ x: e.clientX, y: e.clientY }, [
      { title: `${name}: ${showValue(VOLUME, value, lang)}` },
      { label: t('knob.type'), run: () => setTyping(value.toFixed(1)) },
      { label: t('knob.reset'), disabled: value === 0, run: () => setParam(target, 0, label) },
      'sep',
      ...(auto === undefined
        ? [{ label: t('knob.automate'), run: () => openLine(target) }]
        : [{ label: t('lines.show'), run: () => { goToLine(target) } }, { label: t('knob.unautomate'), danger: true, run: () => { edit(t('undo.unautomate'), p => removeAutomation(p, auto)) } }]),
    ])
  }
  return (
    <div className="fader" ref={box} data-hint={`${VOLUME.name[lang]}: ${showValue(VOLUME, value, lang)}`} onPointerDown={down} onPointerMove={move} onPointerUp={up} onPointerCancel={up} onLostPointerCapture={up}
      onDoubleClick={() => setParam(target, 0, label)} onContextMenu={menu} role="slider" aria-label={`${name} ${VOLUME.name[lang]}`} aria-valuemin={-60} aria-valuemax={12} aria-valuenow={value}>
      <div className="track"><div className="cap" style={{ bottom: `calc(${dbToPos(shown) * 100}% - ${dbToPos(shown) * 14}px)`, ['--c' as string]: color }} /></div>
      <canvas ref={meter.ref} className="meter" />
      {auto !== undefined && <button className="auto" data-hint={t('lines.markHint')} aria-label={t('lines.markHint')} onPointerDown={e => e.stopPropagation()} onDoubleClick={e => e.stopPropagation()} onClick={e => { e.stopPropagation(); goToLine(target) }} />}
      {typing !== null && <input className="field" autoFocus value={typing} onChange={e => setTyping(e.target.value)} onFocus={e => e.target.select()} onBlur={commit} onPointerDown={e => e.stopPropagation()}
        onKeyDown={e => { e.stopPropagation(); if (e.key === 'Enter') commit(); else if (e.key === 'Escape') setTyping(null) }} />}
    </div>
  )
}
