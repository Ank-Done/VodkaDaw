// The knob. Every value in the program is turned with it, and always in the same way: drag up and down (Shift for
// fine), the wheel, a double click for the default, a right click to type a number or to automate.
import { type JSX, type PointerEvent, useEffect, useRef, useState } from 'react'
import { type Lang, type ParamInfo, fromUnit, readValue, showValue, toUnit } from '../catalog'
import { tokens } from './tokens'
import { type MenuItem, openMenu } from './Menu'

export interface KnobProps {
  info: ParamInfo
  value: number
  lang: Lang
  /** The words under the knob. Without them the knob stands bare, for tight rows. */
  label?: string
  size?: number
  color?: string
  /** A mark that says: a line moves this knob while the song plays. */
  automated?: boolean
  /** Where the line has the knob right now. Shown while no hand holds it. */
  moving?: number
  /** A click on the mark: to the line. */
  onMark?: () => void
  markHint?: string
  hint?: string
  /** The hand goes down. False: the knob is refused, another one is being turned. */
  onBegin: () => boolean | void
  onTurn: (value: number) => void
  onEnd: () => void
  /** One value in one go: wheel, double click, typed. */
  onSet: (value: number) => void
  /** More lines for the right-click menu, such as "automate this". */
  menu?: () => MenuItem[]
  words: { type: string; reset: string }
}

const START = (-135 * Math.PI) / 180
const SWEEP = (270 * Math.PI) / 180
const arc = (r: number, c: number, from: number, to: number): string => {
  const p = (a: number) => `${(c + r * Math.sin(a)).toFixed(2)} ${(c - r * Math.cos(a)).toFixed(2)}`
  return `M${p(from)}A${r} ${r} 0 ${Math.abs(to - from) > Math.PI ? 1 : 0} ${to > from ? 1 : 0} ${p(to)}`
}

/** The value a knob shows and starts from: the hand's while it turns, the line's where a line moves it, else the one kept. */
export const knobValue = (kept: number, moving: number | undefined, hand: number | null): number => hand ?? moving ?? kept

export function Knob(props: KnobProps): JSX.Element {
  const { info, lang, label, size = 30, color = tokens.text, words } = props
  // The hand's own value while it turns. The project follows it, but a knob with a line starts from the line.
  const [hand, setHand] = useState<number | null>(null)
  const busy = hand !== null
  // Where the knob stands: in the hand the hand's value, with a line where the line has it, else the value kept.
  // Everything starts from here: the drag, the wheel, a typed number, and what the knob says of itself.
  const value = knobValue(props.value, props.moving, hand)
  const [over, setOver] = useState(false)
  const [typing, setTyping] = useState<string | null>(null)
  const drag = useRef<{ y: number; unit: number } | null>(null)
  const el = useRef<HTMLDivElement>(null)
  const latest = useRef(props)
  latest.current = props
  const now = useRef(value)
  now.current = value

  const unit = toUnit(info, value)
  // A value with two sides (pan, a gain around 0) is drawn from its middle, so "nothing" looks like nothing.
  const bipolar = info.min < 0 && info.max > 0 && info.curve === 'lin' && !info.choices
  const zero = bipolar ? toUnit(info, 0) : 0
  const c = size / 2
  const r = c - 3
  const a = START + SWEEP * unit
  const a0 = START + SWEEP * zero

  const down = (e: PointerEvent) => {
    if (e.button !== 0 || typing !== null) return
    e.currentTarget.setPointerCapture(e.pointerId)
    if (props.onBegin() === false) return
    drag.current = { y: e.clientY, unit: toUnit(info, value) }
    setHand(value)
  }
  const move = (e: PointerEvent) => {
    const d = drag.current
    if (!d) return
    // Choices click from one to the next; everything else runs the whole way in 180 px, or in 1,500 with Shift.
    const range = info.whole ? Math.max(60, (info.max - info.min + 1) * 22) : e.shiftKey ? 1500 : 180
    const next = Math.min(1, Math.max(0, d.unit + (d.y - e.clientY) / range))
    d.unit = next
    d.y = e.clientY
    const v = fromUnit(info, next)
    if (v !== now.current) { setHand(v); props.onTurn(v) }
  }
  const up = () => {
    if (!drag.current) return
    drag.current = null
    setHand(null)
    props.onEnd()
  }

  // The wheel must be allowed to stop the page from scrolling, which React's own wheel event cannot do.
  useEffect(() => {
    const node = el.current
    if (!node) return
    const wheel = (e: WheelEvent) => {
      e.preventDefault()
      const p = latest.current
      const dir = e.deltaY < 0 ? 1 : -1
      const from = now.current
      const u = toUnit(p.info, from)
      const v = p.info.whole ? Math.min(p.info.max, Math.max(p.info.min, Math.round(from) + dir)) : fromUnit(p.info, u + dir * (e.shiftKey ? 0.004 : 0.02))
      if (v !== from) p.onSet(v)
    }
    node.addEventListener('wheel', wheel, { passive: false })
    return () => node.removeEventListener('wheel', wheel)
  }, [])
  // A knob that goes away in the hand lets go first: no turn is left open behind it.
  useEffect(() => () => { if (drag.current) { drag.current = null; latest.current.onEnd() } }, [])

  const context = (e: React.MouseEvent) => {
    e.preventDefault()
    // A knob sits inside rows that have a menu of their own; the knob's is the one meant.
    e.stopPropagation()
    openMenu({ x: e.clientX, y: e.clientY }, [
      { title: `${label ?? info.name[lang]}: ${showValue(info, value, lang)}` },
      { label: words.type, run: () => setTyping(showValue(info, value, lang).replace(/[^\d.,+-]+$/, '')) },
      { label: words.reset, disabled: value === info.default, run: () => props.onSet(info.default) },
      ...(props.menu ? ['sep' as const, ...props.menu()] : []),
    ])
  }
  const commit = () => {
    const v = typing === null ? null : readValue(info, typing, lang)
    setTyping(null)
    if (v !== null && v !== value) props.onSet(v)
  }

  const shown = busy || over ? showValue(info, value, lang) : label
  return (
    <div ref={el} className={`knob${busy ? ' busy' : ''}${label === undefined ? ' bare' : ''}`} data-hint={props.hint ?? `${info.name[lang]}: ${showValue(info, value, lang)}`}
      onPointerDown={down} onPointerMove={move} onPointerUp={up} onPointerCancel={up} onLostPointerCapture={up} onDoubleClick={() => { if (value !== info.default) props.onSet(info.default) }}
      onContextMenu={context} onPointerEnter={() => setOver(true)} onPointerLeave={() => setOver(false)}
      role="slider" aria-label={label ?? info.name[lang]} aria-valuemin={info.min} aria-valuemax={info.max} aria-valuenow={value} aria-valuetext={showValue(info, value, lang)}>
      <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`}>
        <path d={arc(r, c, START, START + SWEEP)} fill="none" stroke={tokens.line2} strokeWidth="2.5" strokeLinecap="round" />
        {Math.abs(a - a0) > 0.01 && <path d={arc(r, c, Math.min(a, a0), Math.max(a, a0))} fill="none" stroke={color} strokeWidth="2.5" strokeLinecap="round" />}
        <circle cx={c} cy={c} r={r - 4} fill={busy ? tokens.bg4 : tokens.bg3} />
        <line x1={c + (r - 9) * Math.sin(a)} y1={c - (r - 9) * Math.cos(a)} x2={c + (r - 4.5) * Math.sin(a)} y2={c - (r - 4.5) * Math.cos(a)} stroke={tokens.text} strokeWidth="1.8" strokeLinecap="round" />
      </svg>
      {label !== undefined && <span className="name">{shown}</span>}
      {props.automated && <button className="auto" data-hint={props.markHint} aria-label={props.markHint} onPointerDown={e => e.stopPropagation()} onDoubleClick={e => e.stopPropagation()} onClick={e => { e.stopPropagation(); props.onMark?.() }} />}
      {typing !== null && (
        <input className="field" autoFocus value={typing} onChange={e => setTyping(e.target.value)} onFocus={e => e.target.select()} onBlur={commit}
          onPointerDown={e => e.stopPropagation()} onKeyDown={e => { e.stopPropagation(); if (e.key === 'Enter') commit(); else if (e.key === 'Escape') setTyping(null) }} />
      )}
    </div>
  )
}
