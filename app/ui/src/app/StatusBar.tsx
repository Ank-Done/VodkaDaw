// The line at the bottom: what the thing under the mouse does, and how the sound stands.
import type { JSX } from 'react'
import { bridge } from '../bridge'
import { useT } from '../i18n'
import { useHint } from '../look/hint'
import { openMenu } from '../look/Menu'
import { claudeWord, switchClaude, useClaude } from '../store/claude'
import { isDirty, nameOf, useDoc } from '../store/doc'
import { useLive } from '../store/live'
import { setUi, useUi } from '../store/ui'

export function StatusBar(): JSX.Element {
  const t = useT()
  const hint = useHint(s => s.text)
  const notes = useUi(s => s.notes)
  const sound = useUi(s => s.sound)
  const lang = useUi(s => s.lang)
  const name = useDoc(nameOf)
  const dirty = useDoc(s => isDirty(s))
  const voices = useLive(s => s.voices, 4)
  const claude = useClaude()
  return (
    <footer className="status">
      <span className="hint cut grow">{hint || t('status.idle')}</span>
      {notes.length > 0 && <button className="btn small quiet warn" data-hint={t('status.notesHint')} onClick={e => openMenu(e.currentTarget, notes.map(n => ({ label: n, disabled: true })))}>{t('status.notes', { n: notes.length })}</button>}
      <span className="dim">{t('status.voices', { n: voices })}</span>
      <button className="btn small quiet" data-hint={t('status.soundHint')} onClick={() => setUi({ dialog: 'sound' })}>
        {bridge().real ? (sound ? `${sound.device} · ${sound.latencyMs.toFixed(0)} ms` : t('status.noDevice')) : t('status.browser')}
      </button>
      {bridge().real && <button className={`btn small quiet claude${claude.on && claude.working ? ' working' : ''}${claude.on ? '' : ' off'}`} aria-pressed={claude.on} data-hint={t(claude.on ? 'claude.hintOn' : 'claude.hintOff')} onClick={() => switchClaude(!claude.on)}>{claudeWord(claude)}</button>}
      <span className="cut file" data-hint={dirty ? t('status.unsaved') : t('status.saved')}>{name || t('file.untitled')}{dirty ? ' •' : ''}</span>
      <button className="btn small quiet" data-hint={t('status.langHint')} onClick={() => setUi({ lang: lang === 'es' ? 'en' : 'es' })}>{lang === 'es' ? 'ES' : 'EN'}</button>
    </footer>
  )
}
