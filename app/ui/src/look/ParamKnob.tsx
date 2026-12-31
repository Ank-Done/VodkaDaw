// A knob tied to a value of the project. It knows the short way to the engine while it is turned, makes one step of
// undo of every gesture, and offers "automate this".
import type { JSX } from 'react'
import type { Target } from '../model'
import type { ParamInfo } from '../catalog'
import { useT } from '../i18n'
import { removeAutomation } from '../store/actions/automation'
import { getTarget, sameTarget, targetInfo } from '../store/actions/target'
import { edit, useDoc } from '../store/doc'
import { goToLine, openLine, useLineValue } from '../store/lines'
import { setParam, turn, turnBegin, turnEnd } from '../store/sync'
import { useUi } from '../store/ui'
import { Knob, type KnobProps } from './Knob'
import type { MenuItem } from './Menu'

interface Props { target: Target; label?: string | false; size?: number; color?: string; info?: ParamInfo; owner?: string; hint?: string }

/** The knob of a value that has a line: it stands where the line has it at the play line, and its mark leads to the line. */
function LineKnob({ target, ...knob }: KnobProps & { target: Target }): JSX.Element {
  const t = useT()
  const moving = useLineValue(target, knob.info)
  return <Knob {...knob} automated moving={moving} markHint={t('lines.markHint')} onMark={() => goToLine(target)} />
}

export function ParamKnob({ target, label, size, color, info: given, hint }: Props): JSX.Element | null {
  const t = useT()
  const lang = useUi(s => s.lang)
  const catalog = useUi(s => s.catalog)
  const found = useDoc(s => targetInfo(s.project, target, catalog))
  const info = given ?? found
  const value = useDoc(s => getTarget(s.project, target, catalog))
  const auto = useDoc(s => s.project.automations.find(a => sameTarget(a.target, target))?.id)
  if (!info) return null
  const name = info.name[lang]
  const menu = (): MenuItem[] => auto === undefined
    ? [{ label: t('knob.automate'), run: () => openLine(target) }]
    : [{ label: t('lines.show'), run: () => { goToLine(target) } }, { label: t('knob.unautomate'), danger: true, run: () => edit(t('undo.unautomate'), p => removeAutomation(p, auto)) }]
  const knob: KnobProps = {
    info, value, lang, label: label === false ? undefined : label ?? name, size, color, hint, words: { type: t('knob.type'), reset: t('knob.reset') }, menu,
    onBegin: () => turnBegin(target), onTurn: v => turn(v, target), onEnd: () => turnEnd(t('undo.turn', { name }), target), onSet: v => setParam(target, v, t('undo.turn', { name })),
  }
  // Only a knob with a line asks the play line where it is; the many without one stay still.
  return auto === undefined ? <Knob {...knob} /> : <LineKnob {...knob} target={target} />
}
