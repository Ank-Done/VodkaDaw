// A row of bars for values that belong together in time, like the sixteen steps of a gate. One drag across them
// draws the whole shape, and is one step of undo.
import { type JSX, type PointerEvent, useRef } from 'react'
import type { ParamInfo } from '../../catalog'
import { useT } from '../../i18n'
import { tokens } from '../../look/tokens'
import type { Target } from '../../model'
import { setTarget } from '../../store/actions/target'
import { begin, during, end } from '../../store/doc'

const H = 64

export function StepBars({ params, make, get, color }: { params: ParamInfo[]; make: (param: string) => Target; get: (id: string) => number; color: string }): JSX.Element {
  const t = useT()
  const drawn = useRef<Map<string, number> | null>(null)
  const last = useRef(-1)
  const lastV = useRef(0)
  const draw = (e: PointerEvent<HTMLDivElement>) => {
    const set = drawn.current
    if (!set) return
    const box = e.currentTarget.getBoundingClientRect()
    const i = Math.max(0, Math.min(params.length - 1, Math.floor(((e.clientX - box.left) / box.width) * params.length)))
    // The right button, like in the step view, takes a step away.
    const v = e.buttons & 2 ? 0 : Math.max(0, Math.min(1, 1 - (e.clientY - box.top - 2) / (box.height - 4)))
    // A fast hand skips bars; those between the last one and this one go on the line from there to here.
    const was = last.current, wasV = lastV.current
    if (was < 0 || was === i) set.set(params[i]!.id, params[i]!.min + (params[i]!.max - params[i]!.min) * v)
    else for (let k = was + Math.sign(i - was); k !== i + Math.sign(i - was); k += Math.sign(i - was)) {
      const p = params[k]!
      set.set(p.id, p.min + (p.max - p.min) * (wasV + ((v - wasV) * (k - was)) / (i - was)))
    }
    lastV.current = v
    last.current = i
    during(start => { let p = start; for (const [id, value] of set) p = setTarget(p, make(id), value); return p })
  }
  return (
    <div className="bars" style={{ height: H }} data-hint={t('ins.barsHint')} onContextMenu={e => e.preventDefault()}
      onPointerDown={e => { if (e.button === 1) return; e.currentTarget.setPointerCapture(e.pointerId); begin(); drawn.current = new Map(); last.current = -1; draw(e) }}
      onPointerMove={draw}
      onPointerUp={() => { if (drawn.current) { drawn.current = null; end(t('undo.bars')) } }}
      onPointerCancel={() => { if (drawn.current) { drawn.current = null; end(t('undo.bars')) } }}>
      {params.map((p, i) => {
        const v = p.max === p.min ? 0 : (get(p.id) - p.min) / (p.max - p.min)
        return <i key={p.id} className={i % 4 === 0 ? 'beat' : ''}><b style={{ height: `${Math.max(0, Math.min(1, v)) * 100}%`, background: v > 0 ? color : tokens.line2 }} /></i>
      })}
    </div>
  )
}
