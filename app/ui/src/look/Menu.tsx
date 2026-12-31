// Menus of our own: one list that opens at the mouse or under a button, with lists inside lists. A list inside
// opens beside its row, on the side its parent opened on, so that three lists stand in a row and none covers another.
// A row with `hear` is a sound: resting on it plays it before it is chosen, and leaving it is silence.
// Any part of the program opens one with `openMenu`; the host at the root of the window draws it.
import { type JSX, useEffect, useLayoutEffect, useRef, useState } from 'react'
import { create } from 'zustand'
import { Icon } from './icons'

export type MenuItem =
  | 'sep'
  | { title: string }
  | { label: string; keys?: string; checked?: boolean; disabled?: boolean; danger?: boolean; color?: string; run?: () => void; sub?: MenuItem[]; hear?: () => () => void }
type Row = Exclude<MenuItem, 'sep' | { title: string }>
const isRow = (m: MenuItem | undefined): m is Row => typeof m === 'object' && 'label' in m

interface Open { x: number; y: number; items: MenuItem[]; minWidth?: number; /** The row a list inside opened from, and the side its parent went to. */ from?: { left: number; right: number }; dir?: 1 | -1 }
const useMenu = create<{ open: Open | null }>(() => ({ open: null }))

/** Opens a menu at a point, or under an element (as wide as it at least). */
export function openMenu(at: { x: number; y: number } | Element, items: MenuItem[]): void {
  const list = items.filter((m, i) => !(m === 'sep' && (i === 0 || i === items.length - 1 || items[i - 1] === 'sep')))
  if (!list.length) return
  if (at instanceof Element) {
    const r = at.getBoundingClientRect()
    useMenu.setState({ open: { x: r.left, y: r.bottom + 2, items: list, minWidth: r.width } })
  } else useMenu.setState({ open: { x: at.x, y: at.y, items: list } })
}
export const closeMenu = (): void => useMenu.setState({ open: null })
export const menuIsOpen = (): boolean => useMenu.getState().open !== null

/** How long the mouse rests on a sound before it plays. */
const REST_MS = 130

function List({ at, onLeft }: { at: Open; onLeft?: () => void }): JSX.Element {
  const ref = useRef<HTMLDivElement>(null)
  const [pos, setPos] = useState({ x: at.x, y: at.y })
  const [hot, setHot] = useState(-1)
  const [sub, setSub] = useState<{ i: number; x: number; y: number; from: { left: number; right: number } } | null>(null)
  // The side this list went to: the lists inside it go the same way.
  const [dir, setDir] = useState<1 | -1>(at.dir ?? 1)
  const [placed, setPlaced] = useState(false)
  const rows = at.items
  const [heard, setHeard] = useState(-1)
  const quiet = useRef<(() => void) | null>(null)
  const wait = useRef(0)

  const hush = () => { clearTimeout(wait.current); quiet.current?.(); quiet.current = null; setHeard(-1) }
  /** Lets the sound of a row be heard, after a moment of rest so that a quick way down the list is no noise. */
  const taste = (i: number, after = REST_MS) => {
    clearTimeout(wait.current)
    const item = rows[i]
    if (!isRow(item) || !item.hear || item.disabled) { hush(); return }
    wait.current = window.setTimeout(() => { quiet.current = item.hear!(); setHeard(i) }, after)
  }
  useEffect(() => () => { clearTimeout(wait.current); quiet.current?.(); quiet.current = null }, [])

  // Keeps the list inside the window, whatever opened it and where.
  useLayoutEffect(() => {
    const el = ref.current
    if (!el) return
    const r = el.getBoundingClientRect()
    let x = at.x
    if (at.from) {
      // Beside the row it came from, as wide as it really is: on the side of its parent if it fits there, else on
      // the other, else where there is more room.
      const right = at.from.right - 2
      const left = at.from.left - r.width + 2
      const fits = { 1: right + r.width <= window.innerWidth - 4, [-1]: left >= 4 }
      const want = at.dir ?? 1
      const side: 1 | -1 = fits[want] ? want : fits[-want as 1 | -1] ? (-want as 1 | -1) : window.innerWidth - at.from.right >= at.from.left ? 1 : -1
      x = side === 1 ? right : left
      setDir(side)
    }
    setPos({ x: Math.max(4, Math.min(x, window.innerWidth - r.width - 4)), y: Math.max(4, Math.min(at.y, window.innerHeight - r.height - 4)) })
    setPlaced(true)
    // A list of choices opens at the one that is chosen, in sight.
    const chosen = rows.findIndex(m => isRow(m) && m.checked === true)
    if (chosen >= 0) { setHot(chosen); el.children[chosen]?.scrollIntoView({ block: 'center' }) }
  }, [at])
  /** A row reached with the keys is brought into sight. */
  const reach = (i: number) => { setHot(i); ref.current?.children[i]?.scrollIntoView({ block: 'nearest' }) }

  const openSub = (i: number) => {
    const el = ref.current?.children[i]
    const item = rows[i]
    if (!el || !isRow(item) || !item.sub || item.disabled) { setSub(null); return }
    const r = el.getBoundingClientRect()
    setSub({ i, x: r.right - 2, y: r.top - 4, from: { left: r.left, right: r.right } })
  }
  const run = (item: Row) => {
    if (item.disabled) return
    if (item.sub) return
    hush()
    closeMenu()
    item.run?.()
  }

  useEffect(() => {
    if (sub) return // the list inside has the keys now
    const step = (from: number, dir: number) => { for (let k = 1; k <= rows.length; k++) { const i = (from + dir * k + rows.length * 2) % rows.length; const r = rows[i]; if (isRow(r) && !r.disabled) return i } return from }
    const onKey = (e: KeyboardEvent) => {
      const item = rows[hot]
      if (e.key === 'ArrowDown') { const i = step(hot, 1); reach(i); taste(i) }
      else if (e.key === 'ArrowUp') { const i = step(hot < 0 ? 0 : hot, -1); reach(i); taste(i) }
      else if (e.key === 'Enter' || e.key === ' ') { if (isRow(item)) { if (item.sub) openSub(hot); else run(item) } }
      else if (e.key === 'ArrowRight') { if (isRow(item) && item.sub) openSub(hot) }
      else if (e.key === 'ArrowLeft') { if (onLeft) onLeft() }
      else if (e.key === 'Escape') { if (onLeft) onLeft(); else closeMenu() }
      else return
      e.preventDefault()
      e.stopPropagation()
    }
    window.addEventListener('keydown', onKey, true)
    return () => window.removeEventListener('keydown', onKey, true)
  })

  const subItem = sub ? rows[sub.i] : undefined
  return (
    <>
      <div ref={ref} className="menu" role="menu" style={{ left: pos.x, top: pos.y, minWidth: at.minWidth, visibility: placed ? undefined : 'hidden' }} onPointerLeave={hush} onContextMenu={e => e.preventDefault()}>
        {rows.map((m, i) => {
          if (m === 'sep') return <div key={i} className="menu-sep" />
          if (!isRow(m)) return <div key={i} className="menu-title">{m.title}</div>
          return (
            <button key={i} role="menuitem" disabled={m.disabled} className={`menu-item${hot === i || sub?.i === i ? ' hot' : ''}${m.danger ? ' danger' : ''}`}
              onPointerEnter={() => { setHot(i); taste(i); if (m.sub) openSub(i); else setSub(null) }} onClick={() => (m.sub ? openSub(i) : run(m))}>
              {m.checked !== undefined && <span className="tick">{m.checked ? '✓' : ''}</span>}
              {m.color && <span className="chip" style={{ background: m.color }} />}
              <span className="cut grow" title={m.label}>{m.label}</span>
              {m.keys && <span className="keys">{m.keys}</span>}
              {m.hear && <span className={`ear${heard === i ? ' on' : ''}`} onClick={e => { e.stopPropagation(); taste(i, 0) }}><Icon name="wave" size={12} /></span>}
              {m.sub && <span className="keys">›</span>}
            </button>
          )
        })}
      </div>
      {sub && isRow(subItem) && subItem.sub && <List key={sub.i} at={{ x: sub.x, y: sub.y, items: subItem.sub, from: sub.from, dir }} onLeft={() => setSub(null)} />}
    </>
  )
}

export function MenuHost(): JSX.Element | null {
  const open = useMenu(s => s.open)
  if (!open) return null
  return (
    <>
      {/* Pressing any button beside the menu closes it. The system's own "context menu" event does not: a menu opened
          as the right button went down gets that event when the button comes up again, and would close at once. */}
      <div className="menu-veil" onPointerDown={e => { e.preventDefault(); closeMenu() }} onContextMenu={e => e.preventDefault()} />
      <List at={open} />
    </>
  )
}
