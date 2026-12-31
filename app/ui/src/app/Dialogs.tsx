// The few things that ask for the whole attention: a question about unsaved work, the sound, the export, the keys.
import { type JSX, type ReactNode, useEffect, useState } from 'react'
import { type ExportKind, type FileEntry, bridge } from '../bridge'
import { useT } from '../i18n'
import { Icon } from '../look/icons'
import { Pick } from '../look/parts'
import { barTicks, songEnd } from '../model'
import { setBeatsPerBar, setBy, setName, setPreviewBar } from '../store/actions/project'
import { edit, nameOf, namedFor, project, useDoc } from '../store/doc'
import { newProject, openProject } from '../store/files'
import { flush } from '../store/sync'
import { play, setMode } from '../store/transport'
import { setUi, toast, ui, useUi } from '../store/ui'
import { KEY_LIST } from './keys'
import { chooseMidi } from './midi'

function Frame({ title, children, foot, wide }: { title: string; children: ReactNode; foot: ReactNode; wide?: boolean }): JSX.Element {
  return (
    <div className="veil" onPointerDown={e => { if (e.target === e.currentTarget) setUi({ dialog: null }) }}>
      <div className="dialog" role="dialog" aria-label={title} style={wide ? { width: 'min(760px, calc(100vw - 32px))' } : undefined}>
        <h2>{title}</h2>
        <div className="body">{children}</div>
        <div className="foot">{foot}</div>
      </div>
    </div>
  )
}
const close = () => setUi({ dialog: null })

function Ask(): JSX.Element | null {
  const q = useUi(s => s.ask)
  useEffect(() => {
    if (!q) return
    const key = (e: KeyboardEvent) => { if (e.key === 'Escape') q.done('cancel'); else if (e.key === 'Enter') q.done('yes') }
    window.addEventListener('keydown', key)
    return () => window.removeEventListener('keydown', key)
  }, [q])
  if (!q) return null
  return (
    <div className="veil">
      <div className="dialog" role="alertdialog" aria-label={q.title}>
        <h2>{q.title}</h2>
        <div className="body">{q.text}</div>
        <div className="foot">
          {q.other && <button className="btn quiet" onClick={() => q.done('other')}>{q.other}</button>}
          <span className="grow" />
          {q.no && <button className="btn" onClick={() => q.done('no')}>{q.no}</button>}
          <button className="btn main" autoFocus onClick={() => q.done('yes')}>{q.yes}</button>
        </div>
      </div>
    </div>
  )
}

function Sound(): JSX.Element {
  const t = useT()
  const devices = useUi(s => s.devices)
  const now = useUi(s => s.sound)
  const [device, setDevice] = useState(now?.device ?? devices[0] ?? '')
  const [buffer, setBuffer] = useState(now?.buffer ?? 256)
  const [midi, setMidi] = useState<string[]>([])
  const [input, setInput] = useState<string | null>(null)
  useEffect(() => { void bridge().midiInputs().then(setMidi, () => setMidi([])) }, [])
  const apply = async () => {
    try { setUi({ sound: await bridge().soundSettings({ device: device || undefined, buffer }) }); await bridge().midiOpen(input); close() }
    catch (e) { toast(String(e instanceof Error ? e.message : e), 'error') }
  }
  return (
    <Frame title={t('sound.title')} foot={<><button className="btn" onClick={close}>{t('ask.cancel')}</button><button className="btn main" onClick={() => void apply()}>{t('sound.apply')}</button></>}>
      {!bridge().real && <p className="note">{t('sound.browser')}</p>}
      <div className="form">
        <span>{t('sound.device')}</span>
        <Pick label={device || t('sound.default')} hint={t('sound.deviceHint')} items={() => devices.map(d => ({ label: d, checked: d === device, run: () => setDevice(d) }))} />
        <span>{t('sound.buffer')}</span>
        <Pick label={t('sound.frames', { n: buffer })} hint={t('sound.bufferHint')} items={() => [64, 128, 256, 512, 1024, 2048].map(n => ({ label: t('sound.frames', { n }), checked: n === buffer, run: () => setBuffer(n) }))} />
        <span>{t('sound.latency')}</span>
        <span className="value">{now ? `${now.latencyMs.toFixed(1)} ms · ${(now.rate / 1000).toFixed(1)} kHz` : '—'}</span>
        <span>{t('sound.midi')}</span>
        <Pick label={input ?? t('sound.midiNone')} hint={t('sound.midiHint')} items={() => [{ label: t('sound.midiNone'), checked: input === null, run: () => setInput(null) }, ...midi.map(m => ({ label: m, checked: m === input, run: () => setInput(m) }))]} />
      </div>
      <p className="dim">{t('sound.bufferHelp')}</p>
    </Frame>
  )
}

const KINDS: ExportKind[] = ['wav24', 'wav16', 'wav32', 'flac', 'stems', 'game']
function Export(): JSX.Element {
  const t = useT()
  const [kind, setKind] = useState<ExportKind>('wav24')
  const [loopOnly, setLoopOnly] = useState(false)
  const busy = useUi(s => s.exporting)
  const loop = useUi(s => s.loop)
  const p = useDoc(s => s.project)
  const hole = p.channels.find(c => c.hole)
  const empty = songEnd(p) === 0
  const go = async () => {
    try {
      const path = await bridge().askSave(kind, nameOf(useDoc.getState()) || t('file.untitled'))
      if (!path) return
      flush()
      setUi({ exporting: { share: 0, path } })
      // A song that was never given a name goes out under the name of its file: a game lists it by that.
      const song = project()
      await bridge().export(namedFor(song, path), { kind, path, ...(loopOnly && loop ? { range: loop } : {}) })
    } catch (e) { setUi({ exporting: null }); toast(String(e instanceof Error ? e.message : e), 'error') }
  }
  return (
    <Frame title={t('export.title')} foot={busy
      ? <><div className="bar grow"><i style={{ width: `${Math.round(busy.share * 100)}%` }} /></div><button className="btn" onClick={() => bridge().stopExport()}>{t('export.stop')}</button></>
      : <><button className="btn" onClick={close}>{t('ask.cancel')}</button><button className="btn main" disabled={empty} onClick={() => void go()}>{t('export.go')}</button></>}>
      <div className="choices">
        {KINDS.map(k => (
          <button key={k} className={`choice${k === kind ? ' on' : ''}`} aria-pressed={k === kind} disabled={!!busy} onClick={() => setKind(k)}>
            <b>{t(`export.${k}`)}</b><span>{t(`export.${k}What`)}</span>
          </button>
        ))}
      </div>
      {kind === 'game' && <p className="note">{hole ? t('export.gameHole', { name: hole.name, bar: p.game.previewBar + 1 }) : t('export.gameNoHole')}</p>}
      {/* Something to tick only when there is a choice: a loop set in the song. Otherwise one line says what will be written. */}
      {empty ? <p className="note">{t('export.empty')}</p> : (
        loop
          ? <label className="row check"><input type="checkbox" checked={loopOnly} disabled={!!busy} onChange={e => setLoopOnly(e.target.checked)} />{t('export.loopOnly', { from: Math.floor(loop[0] / barTicks(p)) + 1, to: Math.ceil(loop[1] / barTicks(p)) })}</label>
          : <p className="what">{t('export.whole', { bars: Math.ceil(songEnd(p) / barTicks(p)) })}</p>
      )}
    </Frame>
  )
}

function Keys(): JSX.Element {
  const t = useT()
  const groups = ['play', 'views', 'edit', 'mouse', 'file'] as const
  return (
    <Frame wide title={t('keys.title')} foot={<button className="btn main" autoFocus onClick={close}>{t('keys.close')}</button>}>
      <div className="keys">
        {groups.map(g => (
          <section key={g}>
            <h3>{t(`keys.group.${g}`)}</h3>
            {KEY_LIST.filter(k => k.group === g).map(k => <div key={k.what} className="key-row"><kbd>{k.keys || t(`keys.k.${k.what}` as never)}</kbd><span>{t(`keys.${k.what}`)}</span></div>)}
          </section>
        ))}
      </div>
    </Frame>
  )
}

function ProjectInfo(): JSX.Element {
  const t = useT()
  const p = useDoc(s => s.project)
  return (
    <Frame title={t('project.title')} foot={<button className="btn main" onClick={close}>{t('keys.close')}</button>}>
      <div className="form">
        <span>{t('project.name')}</span>
        <input className="field" defaultValue={p.name} maxLength={120} onBlur={e => edit(t('undo.rename'), q => setName(q, e.target.value.trim()))} />
        <span>{t('project.by')}</span>
        <input className="field" defaultValue={p.by} maxLength={120} onBlur={e => edit(t('undo.rename'), q => setBy(q, e.target.value.trim()))} />
        <span>{t('project.beats')}</span>
        <Pick label={`${p.beatsPerBar} / 4`} hint={t('project.beatsHint')} items={() => [2, 3, 4, 5, 6, 7].map(n => ({ label: `${n} / 4`, checked: n === p.beatsPerBar, run: () => { edit(t('undo.beats'), q => setBeatsPerBar(q, n)) } }))} />
        <span>{t('project.preview')}</span>
        <Pick label={t('project.bar', { n: p.game.previewBar + 1 })} hint={t('project.previewHint')} items={() => Array.from({ length: Math.max(1, Math.min(64, Math.ceil(songEnd(p) / barTicks(p)))) }, (_, n) => ({ label: t('project.bar', { n: n + 1 }), checked: n === p.game.previewBar, run: () => { edit(t('undo.preview'), q => setPreviewBar(q, n)) } }))} />
      </div>
    </Frame>
  )
}

/** The start page: a new song, one of yours, or one that comes with the program, playing after one click. */
function Start(): JSX.Element {
  const t = useT()
  const [recent, setRecent] = useState<FileEntry[]>([])
  const [demos, setDemos] = useState<FileEntry[]>([])
  useEffect(() => {
    void bridge().recent().then(setRecent, () => {})
    // "Neon Ink" was written to show the program off: it stands first.
    void bridge().demos().then(list => setDemos([...list].sort((a, b) => Number(/neon.ink/i.test(b.path + b.name)) - Number(/neon.ink/i.test(a.path + a.name)))), () => {})
  }, [])
  const listen = async (f: FileEntry) => {
    close()
    await openProject(f.path)
    // A song to listen to opens as a song: the arrangement in front, the mixer below, and it plays.
    setUi({ panes: ['song', 'mixer'], active: 0, hint: Math.max(ui().hint, 3) })
    setMode('song')
    play()
  }
  return (
    <Frame wide title={t('start.title')} foot={<><span className="dim grow">{t('start.foot')}</span><button className="btn" onClick={close}>{t('start.loop')}</button></>}>
      <div className="start">
        <section>
          <h3>{t('start.make')}</h3>
          <button className="btn main big" onClick={() => { close(); void newProject() }}>{t('start.new')}</button>
          <button className="btn big" onClick={() => { close(); void openProject() }}>{t('start.open')}</button>
          <button className="btn big" data-hint={t('start.midiHint')} onClick={() => { close(); chooseMidi('new') }}>{t('start.midi')}</button>
          {recent.length > 0 && <h3>{t('browser.recent')}</h3>}
          {recent.slice(0, 5).map(f => <button key={f.path} className="list-row" data-hint={f.path} onClick={() => { close(); void openProject(f.path) }}><span className="cut grow">{f.name || f.path}</span>{f.bpm ? <span className="dim">{Math.round(f.bpm)}</span> : null}</button>)}
        </section>
        <section>
          <h3>{t('start.listen')}</h3>
          {demos.length === 0 && <p className="what">{t('start.noDemos')}</p>}
          <div className="start-list">
            {demos.map((f, i) => <button key={f.path} className={`list-row${i === 0 ? ' first' : ''}`} data-hint={t('start.listenHint')} onClick={() => void listen(f)}><Icon name="play" size={12} /><span className="cut grow">{f.name || f.path}</span>{f.bpm ? <span className="dim">{Math.round(f.bpm)}</span> : null}</button>)}
          </div>
        </section>
      </div>
    </Frame>
  )
}

/** First steps: a few lines and the ten keys one needs. */
function Help(): JSX.Element {
  const t = useT()
  const lines = ['1', '2', '3', '4', '5', '6', '7', '8', 'lines', '9', '10', '11'] as const
  const keys = [['Space', 'space'], ['F5', 'f5'], ['F6', 'f6'], ['F7', 'f7'], ['F9', 'f9'], ['Ctrl+Z', 'undo'], ['Ctrl+B', 'repeat'], ['Ctrl+P', 'newPattern'], ['Ctrl+S', 'save'], ['Ctrl+E', 'export']] as const
  return (
    <Frame wide title={t('help.title')} foot={<><button className="btn" onClick={() => setUi({ dialog: 'keys' })}>{t('file.keys')}</button><button className="btn main" autoFocus onClick={close}>{t('keys.close')}</button></>}>
      <div className="help">
        <ol>{lines.map(n => <li key={n}>{t(`help.${n}`)}</li>)}</ol>
        <section>
          <h3>{t('help.keys')}</h3>
          {keys.map(([k, what]) => <div key={k} className="key-row"><kbd>{k}</kbd><span>{t(`keys.${what}`)}</span></div>)}
        </section>
      </div>
    </Frame>
  )
}

export function Dialogs(): JSX.Element {
  const dialog = useUi(s => s.dialog)
  return (
    <>
      {dialog === 'sound' && <Sound />}
      {dialog === 'export' && <Export />}
      {dialog === 'keys' && <Keys />}
      {dialog === 'project' && <ProjectInfo />}
      {dialog === 'start' && <Start />}
      {dialog === 'help' && <Help />}
      <Ask />
    </>
  )
}
