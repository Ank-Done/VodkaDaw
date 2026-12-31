// A knob tied to a value of the project. It knows the short way to the engine while it is turned, makes one step of
// undo of every gesture, and offers "automate this".
import type { JSX } from 'react'
import type { Target } from '../model'
import { type ParamInfo, toUnit } from '../catalog'
import { useT } from '../i18n'
import { automate, removeAutomation } from '../store/actions/automation'
import { getTarget, sameTarget, targetInfo } from '../store/actions/target'
import { edit, useDoc } from '../store/doc'
import { setParam, turn, turnBegin, turnEnd } from '../store/sync'
import { showView, toast, useUi } from '../store/ui'
import { Knob } from './Knob'
import type { MenuItem } from './Menu'

interface Props { target: Target; label?: string | false; size?: number; color?: string; info?: ParamInfo; owner?: string; hint?: string }

export function ParamKnob({ target, label, size, color, info: given, owner, hint }: Props): JSX.Element | null {
  const t = useT()
  const lang = useUi(s => s.lang)
  const catalog = useUi(s => s.catalog)
  const found = useDoc(s => targetInfo(s.project, target, catalog))
  const info = given ?? found
  const value = useDoc(s => getTarget(s.project, target, catalog))
  const auto = useDoc(s => s.project.automations.find(a => sameTarget(a.target, target))?.id)
  if (!info) return null
  const name = info.name[lang]
  const menu = (): MenuItem[] => [
    auto === undefined
      ? { label: t('knob.automate'), run: () => { if (edit(t('undo.automate'), p => automate(p, target, owner ? `${owner} · ${name}` : name, toUnit(info, value)))) { showView('song'); toast(t('knob.automated', { name })) } } }
      : { label: t('knob.unautomate'), danger: true, run: () => edit(t('undo.unautomate'), p => removeAutomation(p, auto)) },
  ]
  return (
    <Knob info={info} value={value} lang={lang} label={label === false ? undefined : label ?? name} size={size} color={color} automated={auto !== undefined} hint={hint}
      words={{ type: t('knob.type'), reset: t('knob.reset') }} menu={menu}
      onBegin={() => turnBegin(target)} onTurn={turn} onEnd={() => turnEnd(t('undo.turn', { name }))} onSet={v => setParam(target, v, t('undo.turn', { name }))} />
  )
}
