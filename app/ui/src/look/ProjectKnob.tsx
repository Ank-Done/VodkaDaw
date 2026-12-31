// A knob for a value of the project that no automation can reach and the engine needs no short way for: swing, a
// send's level. One drag is one step of undo, like every other knob.
import type { JSX } from 'react'
import type { ParamInfo } from '../catalog'
import type { Project } from '../model'
import { useT } from '../i18n'
import { begin, during, edit, end } from '../store/doc'
import { useUi } from '../store/ui'
import { Knob } from './Knob'

interface Props { info: ParamInfo; value: number; change: (p: Project, v: number) => Project; label?: string | false; size?: number; color?: string; hint?: string; mergeKey: string }

export function ProjectKnob({ info, value, change, label, size, color, hint, mergeKey }: Props): JSX.Element {
  const t = useT()
  const lang = useUi(s => s.lang)
  const name = info.name[lang]
  const undo = t('undo.turn', { name })
  return (
    <Knob info={info} value={value} lang={lang} label={label === false ? undefined : label ?? name} size={size} color={color} hint={hint} words={{ type: t('knob.type'), reset: t('knob.reset') }}
      onBegin={begin} onTurn={v => during(p => change(p, v))} onEnd={() => end(undo)} onSet={v => edit(undo, p => change(p, v), mergeKey)} />
  )
}
