// The bar above the voice view: microphone or recording, which recording, and what to do with its notes.
import type { JSX } from 'react'
import { useT } from '../../i18n'
import type { MenuItem } from '../../look/Menu'
import { Pick } from '../../look/parts'
import { barTicks } from '../../model'
import { useDoc } from '../../store/doc'
import { GAINS, KEEPS, table } from './Voice'
import { fixAll, join, reset, setGain, setKeep, split, toKey } from './ops'
import { type SoundClip, setVoice, tuneClip, useVoice } from './state'

const signed = (n: number): string => `${n > 0 ? '+' : n < 0 ? '−' : ''}${Math.abs(n)}`
/** The shares "fix all" offers: a little, half, most, all of the way to the key. */
const AMOUNTS: readonly number[] = [0.25, 0.5, 0.75, 1]

export function VoiceTools(): JSX.Element {
  const t = useT()
  const mode = useVoice(s => s.mode)
  const id = useVoice(s => s.clip)
  const sel = useVoice(s => s.sel)
  const project = useDoc(s => s.project)
  const clips = project.playlist.clips.filter((c): c is SoundClip => c.what.kind === 'audio')
  const now = clips.find(c => c.id === id)
  const nameOf = (c: SoundClip) => `${project.samples.find(s => s.id === c.what.sample)?.name ?? '?'} · ${t('voice.atBar', { n: Math.floor(c.at / barTicks(project)) + 1 })}`
  const key = project.key
  /** Acts on the chosen notes, or on all of them when none is chosen: the bar never does nothing without saying why. */
  const act = (label: Parameters<NonNullable<ReturnType<typeof table>>['apply']>[0], change: (tb: NonNullable<ReturnType<typeof table>>, chosen: ReadonlySet<number>) => ReturnType<typeof toKey> | null) => {
    const tb = table()
    if (!tb) return
    const notes = tb.notes()
    const chosen = sel.size ? sel : new Set(notes.map((_, i) => i))
    const next = change(tb, chosen)
    tb.apply(label, next)
  }
  const one = sel.size === 1 ? [...sel][0]! : null
  const fix = (): MenuItem[] => [
    { title: t('voice.fixTitle') },
    ...AMOUNTS.map((a): MenuItem => ({ label: t('voice.fixBy', { n: a * 100 }), run: () => act('undo.voiceFix', tb => fixAll(tb.notes(), key, a)) })),
    'sep',
    { label: t('voice.fixFlat'), run: () => act('undo.voiceFix', tb => fixAll(tb.notes(), key, 1, 1)) },
    { label: t('voice.fixNone'), run: () => act('undo.voiceFix', tb => fixAll(tb.notes(), key, 0)) },
  ]
  return (
    <>
      <div className="seg" role="tablist">
        <button className={`btn quiet${mode === 'mic' ? ' on' : ''}`} role="tab" aria-selected={mode === 'mic'} data-hint={t('voice.micHint')} onClick={() => setVoice({ mode: 'mic' })}>{t('voice.mic')}</button>
        <button className={`btn quiet${mode === 'clip' ? ' on' : ''}`} role="tab" aria-selected={mode === 'clip'} data-hint={t('voice.clipHint')} onClick={() => setVoice({ mode: 'clip', clip: now?.id ?? clips.at(-1)?.id ?? null })}>{t('voice.clip')}</button>
      </div>
      {mode === 'clip' && (
        <>
          <Pick className="quiet voice-pick" width={190} hint={t('voice.pickHint')} label={now ? nameOf(now) : t('voice.pickNone')}
            items={() => (clips.length ? clips.map(c => ({ label: nameOf(c), checked: c.id === id, run: () => tuneClip(c.id) })) : [{ label: t('voice.noClips'), disabled: true }])} />
          <span className="sep" />
          <button className="btn quiet" disabled={!now} data-hint={t('voice.toKeyHint')} onClick={() => act('undo.voiceKey', (tb, chosen) => toKey(tb.notes(), chosen, key))}>{t('voice.toKey')}</button>
          <Pick className="quiet" hint={t('voice.fixHint')} label={t('voice.fix')} items={fix} />
          <Pick className="quiet" hint={t('voice.vibratoHint')} label={t('voice.vibrato')} items={() => KEEPS.map(k => ({ label: k === 1 ? t('voice.vibratoAll') : k === 0 ? t('voice.vibratoNone') : `${k * 100} %`, run: () => act('undo.voiceKeep', (tb, chosen) => setKeep(tb.notes(), chosen, k)) }))} />
          <Pick className="quiet" hint={t('voice.levelHint')} label={t('voice.level')} items={() => GAINS.map(g => ({ label: `${signed(g)} dB`, run: () => act('undo.voiceLevel', (tb, chosen) => setGain(tb.notes(), chosen, g)) }))} />
          <span className="sep" />
          <button className="btn quiet" disabled={one === null} data-hint={t('voice.splitHint')} onClick={() => act('undo.voiceSplit', tb => { const n = tb.notes()[one!]; const two = n ? split(tb.notes(), one!, n.at + n.len / 2, tb.rate, tb.centre) : null; if (two) setVoice({ sel: new Set([one!, one! + 1]) }); return two })}>{t('voice.split')}</button>
          <button className="btn quiet" disabled={one === null} data-hint={t('voice.joinHint')} onClick={() => act('undo.voiceJoin', tb => join(tb.notes(), one!))}>{t('voice.join')}</button>
          <span className="grow" />
          <button className="btn quiet" disabled={!now} data-hint={t('voice.asSungHint')} onClick={() => act('undo.voiceReset', (tb, chosen) => reset(tb.notes(), chosen))}>{t('voice.asSung')}</button>
        </>
      )}
    </>
  )
}
