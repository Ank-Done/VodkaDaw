// Small parts that many panels use: a button with a picture, a name that can be typed over, a number that can be
// dragged, a button that opens a list.
import { type JSX, type ReactNode, useEffect, useRef, useState } from 'react'
import { Icon, type IconName } from './icons'
import { type MenuItem, openMenu } from './Menu'
import { typedNumber } from './typed'

export function IconBtn(p: { icon: IconName; hint: string; on?: boolean; onClick: (e: React.MouseEvent) => void; small?: boolean; quiet?: boolean; className?: string; disabled?: boolean }): JSX.Element {
  return (
    <button className={`btn icon${p.small ? ' small' : ''}${p.quiet === false ? '' : ' quiet'}${p.on ? ' on' : ''}${p.className ? ` ${p.className}` : ''}`} data-hint={p.hint} aria-label={p.hint} aria-pressed={p.on} disabled={p.disabled}
      onClick={p.onClick} onPointerDown={e => e.stopPropagation()}>
      <Icon name={p.icon} size={p.small ? 12 : 16} />
    </button>
  )
}

/** A button that shows what is chosen and opens the list to choose from. */
export function Pick(p: { label: ReactNode; hint: string; items: () => MenuItem[]; className?: string; width?: number }): JSX.Element {
  return (
    <button className={`btn ${p.className ?? ''}`} style={p.width ? { width: p.width, justifyContent: 'space-between' } : undefined} data-hint={p.hint} onClick={e => openMenu(e.currentTarget, p.items())}>
      <span className="cut row">{p.label}</span>
      <Icon name="down" size={10} />
    </button>
  )
}

/** Words that become a field on a double click (or at once with `editing`). Enter keeps, Escape leaves. */
export function Rename(p: { value: string; placeholder?: string; onDone: (v: string) => void; editing?: boolean; onClose?: () => void; className?: string; hint?: string }): JSX.Element {
  const [open, setOpen] = useState(false)
  const [text, setText] = useState(p.value)
  const editing = p.editing ?? open
  useEffect(() => { if (editing) setText(p.value) }, [editing, p.value])
  const close = (keep: boolean) => {
    if (keep && text.trim() !== p.value) p.onDone(text.trim())
    setOpen(false)
    p.onClose?.()
  }
  if (!editing) return <span className={`cut ${p.className ?? ''}`} data-hint={p.hint} onDoubleClick={() => setOpen(true)}>{p.value || <span className="dim">{p.placeholder}</span>}</span>
  return (
    <input className={`field ${p.className ?? ''}`} autoFocus value={text} maxLength={60} onChange={e => setText(e.target.value)} onFocus={e => e.target.select()} onBlur={() => close(true)}
      onPointerDown={e => e.stopPropagation()} onDoubleClick={e => e.stopPropagation()}
      onKeyDown={e => { e.stopPropagation(); if (e.key === 'Enter') close(true); else if (e.key === 'Escape') close(false) }} />
  )
}

/** A number to drag up and down, to roll with the wheel, or to type after a double click. The tempo is one. */
export function NumberDrag(p: { value: number; min: number; max: number; step?: number; digits?: number; hint: string; width?: number; onBegin: () => void; onMove: (v: number) => void; onEnd: () => void; onSet: (v: number) => void }): JSX.Element {
  const [typing, setTyping] = useState<string | null>(null)
  const drag = useRef<{ y: number; v: number; moved: boolean } | null>(null)
  const el = useRef<HTMLDivElement>(null)
  const latest = useRef(p)
  latest.current = p
  const step = p.step ?? 1
  const fit = (v: number) => Math.min(p.max, Math.max(p.min, v))
  useEffect(() => {
    const node = el.current
    if (!node) return
    const wheel = (e: WheelEvent) => { e.preventDefault(); const q = latest.current; q.onSet(Math.min(q.max, Math.max(q.min, Math.round(q.value) + (e.deltaY < 0 ? 1 : -1) * (q.step ?? 1)))) }
    node.addEventListener('wheel', wheel, { passive: false })
    return () => node.removeEventListener('wheel', wheel)
  }, [])
  const commit = () => { const v = typedNumber(typing ?? '', p.min, p.max); setTyping(null); if (v !== null) p.onSet(v) }
  if (typing !== null) return (
    <input className="field" style={{ width: p.width ?? 64, textAlign: 'center' }} autoFocus value={typing} onChange={e => setTyping(e.target.value)} onFocus={e => e.target.select()} onBlur={commit}
      onKeyDown={e => { e.stopPropagation(); if (e.key === 'Enter') commit(); else if (e.key === 'Escape') setTyping(null) }} />
  )
  return (
    <div ref={el} className="btn numdrag" style={{ width: p.width ?? 64, cursor: 'ns-resize' }} data-hint={p.hint} role="spinbutton" aria-valuenow={p.value} aria-label={p.hint}
      onPointerDown={e => { if (e.button !== 0) return; e.currentTarget.setPointerCapture(e.pointerId); drag.current = { y: e.clientY, v: p.value, moved: false } }}
      onPointerMove={e => {
        const d = drag.current
        if (!d) return
        const dy = d.y - e.clientY
        if (!d.moved && Math.abs(dy) < 3) return
        if (!d.moved) { d.moved = true; p.onBegin() }
        p.onMove(fit(Math.round((d.v + (dy / 3) * step * (e.shiftKey ? 0.1 : 1)) / (e.shiftKey ? step / 10 : step)) * (e.shiftKey ? step / 10 : step)))
      }}
      onPointerUp={() => { const d = drag.current; drag.current = null; if (d?.moved) p.onEnd() }}
      onDoubleClick={() => setTyping(p.value.toFixed(p.digits ?? 0))}>
      {p.value.toFixed(p.digits ?? 0)}
    </div>
  )
}
