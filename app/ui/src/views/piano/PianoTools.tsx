// The bar above the piano roll: which channel is written, the chord a click puts down, the key, the shadows.
import type { JSX } from 'react'
import { useT } from '../../i18n'
import type { Key as I18nKey } from '../../i18n'
import type { MenuItem } from '../../look/Menu'
import { IconBtn, Pick } from '../../look/parts'
import { SCALES } from '../../model'
import { CHORD_IDS, pitchName } from '../../model/music'
import { fitPatternLen } from '../../store/actions/patterns'
import { setKey } from '../../store/actions/project'
import { edit, useDoc } from '../../store/doc'
import { type ChordPick, focusChannel, setUi, useUi } from '../../store/ui'
import { quantizeSel, selectAll, transposeAll } from './ops'

export function PianoTools(): JSX.Element {
  const t = useT()
  const channels = useDoc(s => s.project.channels)
  const key = useDoc(s => s.project.key)
  const channel = useUi(s => s.channel)
  const chord = useUi(s => s.chord)
  const ghosts = useUi(s => s.ghosts)
  const pattern = useUi(s => s.pattern)
  const now = channels.find(c => c.id === channel)
  const chordName = (c: ChordPick) => t(`chord.${c}` as I18nKey)
  const chords = (): MenuItem[] => [
    ...CHORD_IDS.map((c): MenuItem => ({ label: chordName(c), checked: chord === c, run: () => setUi({ chord: c }) })),
    'sep',
    { title: t('chord.inKey') },
    ...(['keyTriad', 'keySeventh'] as const).map((c): MenuItem => ({ label: chordName(c), checked: chord === c, disabled: !key, run: () => setUi({ chord: c }) })),
  ]
  const keys = (): MenuItem[] => [
    { label: t('key.none'), checked: !key, run: () => edit(t('undo.key'), p => setKey(p, null)) },
    'sep',
    { label: t('key.root'), sub: Array.from({ length: 12 }, (_, root) => ({ label: pitchName(root), checked: key?.root === root, run: () => edit(t('undo.key'), p => setKey(p, { root, scale: p.key?.scale ?? 'minor' })) })) },
    { label: t('key.scale'), sub: SCALES.map(scale => ({ label: t(`scale.${scale}` as I18nKey), checked: key?.scale === scale, run: () => edit(t('undo.key'), p => setKey(p, { root: p.key?.root ?? 0, scale })) })) },
  ]
  return (
    <>
      <Pick className="quiet" width={150} hint={t('piano.channelHint')} label={now ? <><span className="chip" style={{ background: now.color }} /><span className="cut">{now.name}</span></> : t('piano.noChannel')}
        items={() => channels.map(c => ({ label: c.name, color: c.color, checked: c.id === channel, run: () => focusChannel(c.id) }))} />
      <Pick className="quiet" hint={t('chord.hint')} label={chord === 'none' ? t('chord.label') : chordName(chord)} items={chords} />
      <Pick className="quiet" hint={t('key.hint')} label={key ? `${pitchName(key.root)} ${t(`scale.${key.scale}` as I18nKey)}` : t('key.label')} items={keys} />
      <span className="grow" />
      <button className="btn quiet" data-hint={t('piano.quantizeHint')} onClick={quantizeSel}>{t('piano.quantize')}</button>
      <IconBtn icon="ghost" hint={t('piano.ghostsHint')} on={ghosts} onClick={() => setUi({ ghosts: !ghosts })} />
      <Pick className="quiet icon-only" hint={t('piano.moreHint')} label="" items={() => [
        { label: t('piano.selectAll'), keys: 'Ctrl+A', run: selectAll },
        { label: t('piano.octaveUp'), keys: 'Shift+↑', run: () => transposeAll(12) },
        { label: t('piano.octaveDown'), keys: 'Shift+↓', run: () => transposeAll(-12) },
        'sep',
        { label: t('piano.fitLength'), run: () => edit(t('undo.patternLen'), p => fitPatternLen(p, pattern)) },
      ]} />
    </>
  )
}
