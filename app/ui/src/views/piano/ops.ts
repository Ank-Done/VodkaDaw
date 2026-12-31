// What the piano roll does to the project: the note edits of edit.ts, applied to the open channel of the open
// pattern, each as one step of undo. Keys and buttons call these.
import { type Note, type Ticks, STEP, barTicks, channelOf, partOf, patternOf } from '../../model'
import { CHORDS, chordInKey } from '../../model/music'
import { t } from '../../i18n'
import { setPart } from '../../store/actions/notes'
import { edit, project } from '../../store/doc'
import { type ChordPick, setUi, snapTicks, ui } from '../../store/ui'
import { type Edit, dropNotes, liftNotes, moveNotes, quantize, removeNotes, repeatNotes } from './edit'

export interface Here { pattern: number; channel: number; notes: readonly Note[]; sel: ReadonlySet<number>; grid: Ticks; root: number }
export function here(): Here | null {
  const s = ui()
  const p = project()
  const c = channelOf(p, s.channel)
  const pat = patternOf(p, s.pattern)
  if (!c || !pat) return null
  return { pattern: pat.id, channel: c.id, notes: partOf(pat, c.id), sel: s.pianoSel, grid: snapTicks(s.snap, p), root: c.root }
}
/** Writes an edit into the project and keeps the chosen notes chosen. */
export function apply(label: string, h: Here, e: Edit, mergeKey?: string): void {
  edit(label, p => setPart(p, h.pattern, h.channel, e.notes), mergeKey)
  setUi({ pianoSel: e.sel })
}
/** The chosen notes, or all of them when none is chosen: "quantise" with nothing selected means everything. */
const chosenOrAll = (h: Here): ReadonlySet<number> => (h.sel.size ? h.sel : new Set(h.notes.keys()))

/** The notes that one click puts down: one, or a chord on it. */
export function chordOn(n: number, pick: ChordPick): number[] {
  const key = project().key
  const notes = pick === 'keyTriad' ? chordInKey(n, 3, key) : pick === 'keySeventh' ? chordInKey(n, 4, key) : CHORDS[pick].map(s => n + s)
  return notes.filter(x => x >= 0 && x <= 127)
}

/** The length of the note that was drawn or stretched last. The next one starts out as long. */
let lastLen: Ticks = STEP
export const noteLen = (): Ticks => lastLen
export const rememberLen = (d: Ticks): void => { if (d > 0) lastLen = d }

let clipboard: Note[] = []
/** Where the mouse was last in the piano roll, in ticks: a paste lands on the grid line before it. */
let mouseTick: Ticks | null = null
export const rememberMouse = (tick: Ticks | null): void => { mouseTick = tick }

export function deleteSel(): void { const h = here(); if (h?.sel.size) apply(t('undo.deleteNotes'), h, removeNotes(h.notes, h.sel)) }
export function selectAll(): void { const h = here(); if (h) setUi({ pianoSel: new Set(h.notes.keys()) }) }
export function copySel(): boolean { const h = here(); if (!h?.sel.size) return false; clipboard = liftNotes(h.notes, h.sel, h.grid); return true }
export function cutSel(): void { if (copySel()) deleteSel() }
export function paste(): void {
  const h = here()
  if (!h || !clipboard.length) return
  const bar = barTicks(project())
  const at = mouseTick !== null ? Math.floor(Math.max(0, mouseTick) / h.grid) * h.grid : Math.ceil(h.notes.reduce((m, n) => Math.max(m, n.t + n.d), 0) / bar) * bar
  apply(t('undo.paste'), h, dropNotes(h.notes, clipboard, at))
}
/** Ctrl+D and Ctrl+B: the chosen notes (or all) once more, right after themselves. */
export function repeatSel(): void {
  const h = here()
  if (!h || !h.notes.length) return
  // With nothing chosen the whole part repeats, a bar at a time: that is how a one-bar idea becomes two.
  const all = !h.sel.size
  apply(t('undo.repeat'), h, repeatNotes(h.notes, chosenOrAll(h), all ? barTicks(project()) : h.grid))
}
export function quantizeSel(): void { const h = here(); if (h) apply(t('undo.quantize'), h, quantize(h.notes, chosenOrAll(h), h.grid === 1 ? STEP : h.grid)) }
/** Arrows: a grid step in time, a semitone or an octave in pitch. */
export function nudge(dt: number, dn: number): void {
  const h = here()
  if (!h?.sel.size) return
  apply(dn ? t('undo.transpose') : t('undo.moveNotes'), h, moveNotes(h.notes, h.sel, dt * (h.grid === 1 ? STEP : h.grid), dn), `nudge:${dt}:${Math.sign(dn)}`)
}
export function transposeAll(dn: number): void { const h = here(); if (h) apply(t('undo.transpose'), h, moveNotes(h.notes, chosenOrAll(h), 0, dn)) }

/** The keys of the piano roll. True when the key was one of them. */
export function pianoKey(e: KeyboardEvent): boolean {
  const ctrl = e.ctrlKey || e.metaKey
  const k = e.key.toLowerCase()
  if (ctrl) {
    if (k === 'a') selectAll()
    else if (k === 'c') copySel()
    else if (k === 'x') cutSel()
    else if (k === 'v') paste()
    else if (k === 'd' || k === 'b') repeatSel()
    else if (k === 'q') quantizeSel()
    else return false
    return true
  }
  if (e.key === 'Delete' || e.key === 'Backspace') deleteSel()
  else if (e.key === 'Escape' && ui().pianoSel.size) setUi({ pianoSel: new Set() })
  else if (e.key === 'ArrowLeft') nudge(-1, 0)
  else if (e.key === 'ArrowRight') nudge(1, 0)
  else if (e.key === 'ArrowUp') nudge(0, e.shiftKey ? 12 : 1)
  else if (e.key === 'ArrowDown') nudge(0, e.shiftKey ? -12 : -1)
  else return false
  return true
}
