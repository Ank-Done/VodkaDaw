// Start: open the bridge, ask the program for its catalog and for a copy that a crash may have left, put a project
// in the window, and only then draw.
import { watchDrops } from './app/drops'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { App } from './app/App'
import { pianoView } from './views/piano/Piano'
import { songView } from './views/song/Song'
import { startKeys } from './app/keys'
import { type StartInfo, onFailure, openBridge } from './bridge'
import { readCatalog } from './catalog'
import { t } from './i18n'
import './look/base.css'
import './app/app.css'
import { watchHints } from './look/hint'
import { applyTokens } from './look/tokens'
import { checkProject } from './model/check'
import { starterProject } from './model/starter'
import { isDirty, nameOf, useDoc } from './store/doc'
import { openProject, show, titleOf } from './store/files'
import { takeEngineState } from './store/live'
import { startClaude } from './store/claude'
import { startSync } from './store/sync'
import { ask, setUi, toast, ui, useUi } from './store/ui'

async function start(): Promise<void> {
  applyTokens()
  const bridge = await openBridge()
  onFailure(message => toast(message, 'error'))
  // A program that cannot start its engine still gets a window: with no instruments, and a sentence saying why.
  const info: StartInfo = await bridge.start(ui().lang).catch(e => { console.error(e); return { catalog: null, settings: {}, devices: [] } })
  setUi({ catalog: readCatalog(info.catalog), devices: info.devices, folders: [...new Set([...(info.settings.folders ?? []), ...ui().folders])] })
  bridge.on('engine', takeEngineState)
  bridge.on('sound', e => { if (e.lost) toast(t('sound.lost'), 'error'); else if (e.device) toast(t('sound.back', { device: e.device })) })
  bridge.on('export', e => {
    const now = ui().exporting
    if (e.error) { setUi({ exporting: null }); if (e.error !== 'stopped') toast(e.error, 'error') }
    else if (e.done) { setUi({ exporting: null, dialog: null }); toast(t('export.done', { path: now?.path ?? '' })) }
    else if (now) setUi({ exporting: { ...now, share: e.share } })
  })

  // A first start opens a small finished loop, not an empty page.
  show(starterProject(ui().lang), null)
  startSync()
  startKeys()
  watchHints()
  watchDrops()
  startClaude()
  useDoc.subscribe(s => { document.title = `${titleOf(s)} · VodkaDaw` })
  document.title = `${titleOf()} · VodkaDaw`
  window.addEventListener('beforeunload', e => { if (bridge.real && isDirty()) e.preventDefault() })
  void bridge.soundSettings({ device: info.settings.device, buffer: info.settings.buffer }).then(sound => setUi({ sound }), () => {})
  // In a plain browser the stores stand open, so that a scripted session can check what its hands did.
  if (!bridge.real) (window as unknown as { __vodkadaw: unknown }).__vodkadaw = { doc: useDoc, ui: useUi, bridge, piano: pianoView, song: songView }
  createRoot(document.getElementById('root')!).render(<StrictMode><App /></StrictMode>)
  setUi({ ready: true })

  // A keyboard plays the channel in hand; the program is told without a sound whenever that changes.
  let target = 0
  const aim = () => { const c = ui().channel; if (c && c !== target) { target = c; bridge.midiTarget(c) } }
  aim()
  useUi.subscribe(aim)
  // A project file that was double-clicked: now, or while the program runs.
  bridge.on('open', e => { if (e.path) void openProject(e.path) })
  if (info.open) { await openProject(info.open); setUi({ hint: Math.max(ui().hint, 3) }); return }

  // Work that a crash interrupted is offered back, never forced on anybody.
  const rec = info.recovered
  const found = rec ? checkProject(rec.project) : null
  if (rec && found?.ok && found.project.channels.length) {
    const answer = await ask({ title: t('recover.title'), text: t('recover.text', { name: nameOf({ project: found.project, path: rec.path ?? null }) || t('file.untitled'), when: new Date(rec.at).toLocaleString(ui().lang === 'es' ? 'es-MX' : 'en-US') }), yes: t('recover.yes'), no: t('recover.no') })
    if (answer === 'yes') { show(found.project, rec.path ?? null, false); setUi({ hint: Math.max(ui().hint, 3) }); return }
  }
  // Otherwise the start page: a new song, one of yours, or one to listen to first.
  setUi({ dialog: 'start' })
}
void start()
