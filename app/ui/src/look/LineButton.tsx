// The button for lines on an instrument, a strip or an effect. A line moves a knob by itself while the song plays;
// the button lists the knobs of the thing, and is lit when one of them has a line.
import type { JSX } from 'react'
import { useT } from '../i18n'
import { useDoc } from '../store/doc'
import { Icon } from './icons'
import { type Owner, hasLines, lineMenu } from './lineMenu'
import { openMenu } from './Menu'

export function LineButton({ owner, words, className }: { owner: Owner; words?: boolean; className?: string }): JSX.Element {
  const t = useT()
  const lit = useDoc(s => hasLines(s.project, owner))
  return (
    <button className={`btn small quiet line-btn${words ? '' : ' icon'}${lit ? ' on' : ''}${className ? ` ${className}` : ''}`} data-hint={t(lit ? 'lines.buttonHintHas' : 'lines.buttonHint')} aria-label={t('lines.button')}
      onPointerDown={e => e.stopPropagation()} onPointerUp={e => e.stopPropagation()} onClick={e => { e.stopPropagation(); openMenu(e.currentTarget, lineMenu(owner)) }}>
      <Icon name="line" size={12} />{words && <span>{t('lines.button')}</span>}
    </button>
  )
}
