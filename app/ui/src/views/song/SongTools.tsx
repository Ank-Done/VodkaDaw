// The bar above the song view: the three hands (draw, cut, mute) and what to do with the selection.
import type { JSX } from 'react'
import { useT } from '../../i18n'
import { Icon } from '../../look/icons'
import { allLineRows } from '../../look/lineMenu'
import { openMenu } from '../../look/Menu'
import { IconBtn } from '../../look/parts'
import { addLane } from '../../store/actions/playlist'
import { edit, useDoc } from '../../store/doc'
import { foldAll, useLines } from '../../store/lines'
import { setLoop } from '../../store/transport'
import { setUi, useUi } from '../../store/ui'
import { repeatSel } from './ops'

export function SongTools(): JSX.Element {
  const t = useT()
  const tool = useUi(s => s.songTool)
  const loop = useUi(s => s.loop)
  const pattern = useUi(s => s.pattern)
  const name = useDoc(s => s.project.patterns.find(x => x.id === pattern))
  const autos = useDoc(s => s.project.automations)
  const folded = useLines(s => s.folded)
  const allAway = autos.length > 0 && autos.every(a => folded.has(a.id))
  return (
    <>
      <IconBtn icon="draw" hint={t('song.drawHint')} on={tool === 'draw'} onClick={() => setUi({ songTool: 'draw' })} />
      <IconBtn icon="cut" hint={t('song.cutHint')} on={tool === 'cut'} onClick={() => setUi({ songTool: 'cut' })} />
      <IconBtn icon="mute" hint={t('song.muteHint')} on={tool === 'mute'} onClick={() => setUi({ songTool: 'mute' })} />
      <span className="sep" />
      <span className="label row cut" data-hint={t('song.paintsHint')}>{t('song.paints')} <span className="chip" style={{ background: name?.color }} /> <span className="cut" style={{ color: 'var(--text)' }}>{name?.name || t('pattern.unnamed', { n: pattern })}</span></span>
      <span className="grow" />
      <button className="btn quiet" data-tour="line" data-hint={t('lines.addHint')} onClick={e => openMenu(e.currentTarget, [{ title: t('lines.addTitle') }, { label: t('lines.what'), disabled: true }, ...allLineRows()])}><Icon name="line" size={12} />{t('lines.add')}</button>
      {autos.length > 0 && <button className="btn quiet" data-hint={t(allAway ? 'lines.showAllHint' : 'lines.hideAllHint')} onClick={foldAll}>{t(allAway ? 'lines.showAll' : 'lines.hideAll')}</button>}
      <button className="btn quiet" data-hint={t('song.repeatHint')} onClick={repeatSel}>{t('song.repeat')}</button>
      {loop && <button className="btn quiet" data-hint={t('song.loopOffHint')} onClick={() => setLoop(null)}>{t('song.loopOff')}</button>}
      <IconBtn icon="plus" hint={t('song.addLane')} onClick={() => edit(t('undo.addLane'), addLane)} />
    </>
  )
}
