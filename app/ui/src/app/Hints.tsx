// The three hints of a first start. Each points at a thing on screen, says one sentence and steps aside. After the
// third they are gone for good; the menu can bring them back.
import { type JSX, useLayoutEffect, useState } from 'react'
import { type Key, useT } from '../i18n'
import { isSilent, useDoc } from '../store/doc'
import { setUi, useUi } from '../store/ui'

// What each hint points at: one step of the beat, one knob, and the word "Song".
const STEPS = [
  { at: 'canvas.steps-grid', text: 'hint.steps', part: 'step' },
  { at: '.step-row .knob', text: 'hint.play', part: 'all' },
  { at: '[data-tour="song"]', text: 'hint.tabs', part: 'all' },
] as const

/** The words of a hint. The first one praises a finished loop, so a song without a note gets other words there. */
export const hintText = (step: number, silent: boolean, text: Key): Key => (step === 0 && silent ? 'hint.stepsEmpty' : text)

export function Hints(): JSX.Element | null {
  const t = useT()
  const step = useUi(s => s.hint)
  const ready = useUi(s => s.ready)
  // The hints wait behind the start page and any other dialog.
  const free = useUi(s => s.dialog === null)
  const [box, setBox] = useState<DOMRect | null>(null)
  const now = STEPS[step]
  // A new song has no rows and no knobs to point at: the hint waits until its thing is on screen, and looks again
  // whenever rows come or go, so it never points at where something was in the song before.
  const rows = useDoc(s => s.project.channels.length)
  // "This loop is finished" is only said of a loop: a song without a note gets the sentence without it.
  const silent = useDoc(s => isSilent(s.project))
  useLayoutEffect(() => {
    if (!now || !ready) { setBox(null); return }
    const find = () => setBox(document.querySelector(now.at)?.getBoundingClientRect() ?? null)
    find()
    // The views lay themselves out a moment after the window is ready (the steps grow to their pane): look again.
    const again = [setTimeout(find, 120), setTimeout(find, 500)]
    window.addEventListener('resize', find)
    return () => { window.removeEventListener('resize', find); again.forEach(clearTimeout) }
  }, [now, ready, rows])
  if (!now || !box || !free) return null
  const width = 300
  // Of the grid of steps only the first cell gets the ring: its size is written on the canvas by the step view.
  let ring = { left: box.left, top: box.top, width: box.width, height: box.height }
  if (now.part === 'step') {
    let cell = 22, rowH = 32
    try { const g = JSON.parse(document.querySelector(now.at)?.getAttribute('data-grid') ?? '{}') as { cell?: number; rowH?: number }; cell = g.cell ?? cell; rowH = g.rowH ?? rowH } catch { /* the plain size will do */ }
    ring = { left: box.left, top: box.top + 4, width: cell, height: rowH - 8 }
  }
  const left = Math.max(12, Math.min(window.innerWidth - width - 12, ring.left))
  const top = ring.top + ring.height + 12
  return (
    <>
      <div className="tour-ring" style={{ left: ring.left - 4, top: ring.top - 4, width: ring.width + 8, height: ring.height + 8 }} />
      <div className="tour" role="dialog" style={{ left, top, width }}>
        <p>{t(hintText(step, silent, now.text))}</p>
        <div className="row">
          <span className="dim grow">{step + 1} / {STEPS.length}</span>
          <button className="btn small quiet" onClick={() => setUi({ hint: STEPS.length })}>{t('hint.skip')}</button>
          <button className="btn small main" onClick={() => setUi({ hint: step + 1 })}>{step + 1 < STEPS.length ? t('hint.next') : t('hint.done')}</button>
        </div>
      </div>
    </>
  )
}
