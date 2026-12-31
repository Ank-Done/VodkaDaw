// The lines of knobs as the screens share them: which are folded away, how to get to one, how one is made, and
// where a line has its knob right now. "Line" is the word on screen for what the project calls an automation.
import { create } from 'zustand'
import { type ParamInfo, fromUnit, toUnit } from '../catalog'
import { t } from '../i18n'
import type { Target } from '../model'
import { automateUnder, lineAt, lineName } from './actions/automation'
import { getTarget, sameTarget, targetInfo } from './actions/target'
import { edit, project, useDoc } from './doc'
import { useLive } from './live'
import { showView, toast, ui, useUi } from './ui'

interface Lines {
  /** The automations whose line is folded away in the Song view. Not a part of the song: only of how it is looked at. */
  folded: ReadonlySet<number>
  /** The line the Song view is asked to bring into sight and light up; `n` counts the askings. */
  show: { auto: number; n: number } | null
}
export const useLines = create<Lines>(() => ({ folded: new Set(), show: null }))

// Another project takes the window (a load moves the saved mark together with the project; an edit never does):
// its lines are other lines, and what was folded in the song before means nothing here.
useDoc.subscribe((s, old) => { if (s.project !== old.project && s.savedRev !== old.savedRev) useLines.setState({ folded: new Set(), show: null }) })

export function foldLine(auto: number, fold: boolean): void {
  const folded = new Set(useLines.getState().folded)
  if (fold === folded.has(auto)) return
  if (fold) folded.add(auto); else folded.delete(auto)
  useLines.setState({ folded })
}
/** One button for all lines: away when any is open, back when all are away. */
export function foldAll(): void {
  const all = project().automations.map(a => a.id)
  const { folded } = useLines.getState()
  useLines.setState({ folded: all.every(id => folded.has(id)) ? new Set() : new Set(all) })
}

/** Shows the line of a knob: the Song view comes to the front, the line unfolds, scrolls into sight and lights up. */
export function goToLine(target: Target): boolean {
  const a = project().automations.find(x => sameTarget(x.target, target))
  if (!a) return false
  foldLine(a.id, false)
  showView('song')
  useLines.setState(s => ({ show: { auto: a.id, n: (s.show?.n ?? 0) + 1 } }))
  return true
}

/** The way in from every button and menu: the line of this knob is made if it has none, and shown. */
export function openLine(target: Target): void {
  const s = ui()
  if (!project().automations.some(a => sameTarget(a.target, target))) {
    const info = targetInfo(project(), target, s.catalog)
    if (!info) return
    const name = lineName(project(), target, s.catalog, s.lang) ?? info.name[s.lang]
    if (!edit(t('undo.automate'), p => automateUnder(p, target, name, toUnit(info, getTarget(p, target, s.catalog))))) return
    toast(t('lines.made', { name }))
  }
  goToLine(target)
}

/**
 * Where the line of a knob has it at the play line, as a value of the knob, or undefined when no line moves it
 * now. Lines act in the song only, and there also while it stands: the engine puts the knob where the line says.
 */
export function useLineValue(target: Target, info: ParamInfo | undefined): number | undefined {
  const a = useDoc(s => s.project.automations.find(x => sameTarget(x.target, target)))
  const song = useUi(s => s.mode === 'song')
  const unit = useLive(l => (a && song ? lineAt(useDoc.getState().project, a, l.at) : null), 20)
  return unit === null || !info ? undefined : fromUnit(info, unit)
}
