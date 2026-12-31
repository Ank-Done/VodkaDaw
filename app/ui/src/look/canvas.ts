// One way to own a canvas: sized to its box and to the screen's pixel density, drawn in the window's one animation
// loop, and only when something changed or while the music moves.
import { type RefObject, useEffect, useRef } from 'react'
import { onFrame } from '../store/live'

export type Draw = (ctx: CanvasRenderingContext2D, width: number, height: number, time: number) => void
export interface CanvasHandle {
  ref: RefObject<HTMLCanvasElement | null>
  /** Asks for one more drawing. Cheap to call often. */
  invalidate: () => void
}

/**
 * `draw` always is the newest one given; `deps` say when the picture is stale; `live` says whether to draw every
 * frame anyway (a play line, a meter).
 */
export function useCanvas(draw: Draw, deps: readonly unknown[], live?: () => boolean): CanvasHandle {
  const ref = useRef<HTMLCanvasElement | null>(null)
  const state = useRef({ draw, live, dirty: true, w: 0, h: 0 })
  state.current.draw = draw
  state.current.live = live

  // eslint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => { state.current.dirty = true }, deps)

  useEffect(() => {
    const canvas = ref.current
    if (!canvas) return
    const ctx = canvas.getContext('2d', { alpha: false })
    if (!ctx) return
    const s = state.current
    const fit = () => {
      const box = canvas.getBoundingClientRect()
      const dpr = Math.min(2, window.devicePixelRatio || 1)
      const w = Math.max(1, Math.round(box.width)), h = Math.max(1, Math.round(box.height))
      if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) { canvas.width = Math.round(w * dpr); canvas.height = Math.round(h * dpr) }
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
      s.w = w; s.h = h; s.dirty = true
    }
    fit()
    const watch = new ResizeObserver(fit)
    watch.observe(canvas)
    const off = onFrame(time => {
      if (!s.dirty && !s.live?.()) return
      s.dirty = false
      s.draw(ctx, s.w, s.h, time)
    })
    return () => { watch.disconnect(); off() }
  }, [])

  return { ref, invalidate: () => { state.current.dirty = true } }
}

/** Where a pointer is inside an element, in its own pixels. */
export function at(e: { clientX: number; clientY: number }, el: Element): { x: number; y: number } {
  const r = el.getBoundingClientRect()
  return { x: e.clientX - r.left, y: e.clientY - r.top }
}

/** A box with round corners, as a path. */
export function roundRect(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number): void {
  const k = Math.max(0, Math.min(r, w / 2, h / 2))
  ctx.beginPath()
  ctx.moveTo(x + k, y)
  ctx.arcTo(x + w, y, x + w, y + h, k)
  ctx.arcTo(x + w, y + h, x, y + h, k)
  ctx.arcTo(x, y + h, x, y, k)
  ctx.arcTo(x, y, x + w, y, k)
  ctx.closePath()
}

/** Text cut with an ellipsis so that it fits a width. */
export function fitText(ctx: CanvasRenderingContext2D, text: string, max: number): string {
  if (max <= 0) return ''
  if (ctx.measureText(text).width <= max) return text
  let lo = 0, hi = text.length
  while (lo < hi) { const mid = (lo + hi + 1) >> 1; if (ctx.measureText(`${text.slice(0, mid)}…`).width <= max) lo = mid; else hi = mid - 1 }
  return lo > 0 ? `${text.slice(0, lo)}…` : ''
}
