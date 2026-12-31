// The bar on top: the menu, undo, the transport, tempo, where the music is, which pattern is open, the grid.
import { type JSX, useRef, useState } from 'react'
import { bridge } from '../bridge'
import { useT } from '../i18n'
import { useCanvas } from '../look/canvas'
import { openMenu } from '../look/Menu'
import { IconBtn, NumberDrag, Pick, Rename } from '../look/parts'
import { tokens } from '../look/tokens'
import { PPQ, STEP, barTicks, patternOf } from '../model'
import { setPattern } from '../store/actions/patterns'
import { setBpm } from '../store/actions/project'
import { begin, during, edit, end, redo, undo, useDoc } from '../store/doc'
import { newProject, openProject, save } from '../store/files'
import { live, useLive } from '../store/live'
import { pause, play, setMetronome, setMode, stop, toggleRecord } from '../store/transport'
import { SNAPS, setUi, toast, useUi } from '../store/ui'
import { patternMenu } from './commands'
import { chooseMidi } from './midi'
import { MicBadge } from '../views/voice/Voice'

/** Taps on the tempo button: the last few gaps between them are the tempo. */
const taps: number[] = []
function tap(label: string): void {
  const now = performance.now()
  if (taps.length && now - taps[taps.length - 1]! > 2000) taps.length = 0
  taps.push(now)
  if (taps.length > 5) taps.shift()
  if (taps.length < 2) return
  const gap = (taps[taps.length - 1]! - taps[0]!) / (taps.length - 1)
  edit(label, p => setBpm(p, Math.round(60_000 / gap)), 'tap')
}

function MasterMeter(): JSX.Element {
  const t = useT()
  const peak = useRef([0, 0])
  const canvas = useCanvas((ctx, w, h) => {
    ctx.fillStyle = tokens.bg2
    ctx.fillRect(0, 0, w, h)
    const lr = live.strips[0] ?? [0, 0]
    for (let i = 0; i < 2; i++) {
      const level = Math.sqrt(Math.min(1.2, lr[i] ?? 0) / 1.2)
      peak.current[i] = Math.max(level, (peak.current[i] ?? 0) - 0.012)
      const y = i * (h / 2) + 1, hh = h / 2 - 2
      ctx.fillStyle = tokens.bg0
      ctx.fillRect(0, y, w, hh)
      ctx.fillStyle = (lr[i] ?? 0) > 1 ? tokens.rec : tokens.text2
      ctx.fillRect(0, y, w * level, hh)
      ctx.fillStyle = tokens.text
      ctx.fillRect(Math.min(w - 1, w * peak.current[i]!), y, 1, hh)
    }
  }, [], () => true)
  return <canvas ref={canvas.ref} className="master-meter" data-hint={t('top.masterHint')} />
}

export function TopBar(): JSX.Element {
  const t = useT()
  const bpm = useDoc(s => s.project.bpm)
  const canUndo = useDoc(s => s.past[s.past.length - 1]?.label ?? null)
  const canRedo = useDoc(s => s.future[s.future.length - 1]?.label ?? null)
  const pattern = useUi(s => s.pattern)
  const pat = useDoc(s => patternOf(s.project, pattern))
  const mode = useUi(s => s.mode)
  const snap = useUi(s => s.snap)
  const metronome = useUi(s => s.metronome)
  const recording = useUi(s => s.recording)
  const countIn = useUi(s => s.countIn)
  const browser = useUi(s => s.browser)
  const inspector = useUi(s => s.inspector)
  const lang = useUi(s => s.lang)
  const playing = useLive(s => s.playing, 20)
  const load = useLive(s => Math.round(s.load * 100), 3)
  const where = useLive(s => {
    const bar = barTicks(useDoc.getState().project)
    // While the metronome counts in, the beats that are left: -4, -3, -2, -1.
    if (!s.playing && (s.count ?? 0) > 0) return `-${Math.ceil((s.count ?? 0) / PPQ)}`
    const at = Math.max(0, s.at)
    return `${Math.floor(at / bar) + 1}.${Math.floor((at % bar) / PPQ) + 1}.${Math.floor((at % PPQ) / STEP) + 1}`
  }, 20)
  const [naming, setNaming] = useState(false)

  const fileMenu = async (el: Element) => {
    const recent = await bridge().recent().catch(() => [])
    openMenu(el, [
      { label: t('file.new'), keys: 'Ctrl+N', run: () => void newProject() },
      { label: t('file.open'), keys: 'Ctrl+O', run: () => void openProject() },
      { label: t('file.recent'), disabled: !recent.length, sub: recent.map(r => ({ label: r.name || r.path, run: () => void openProject(r.path) })) },
      { label: t('file.midi'), sub: [{ label: t('midi.new'), run: () => chooseMidi('new') }, { label: t('midi.this'), run: () => chooseMidi('this') }] },
      'sep',
      { label: t('file.save'), keys: 'Ctrl+S', run: () => void save() },
      { label: t('file.saveAs'), keys: 'Ctrl+Shift+S', run: () => void save(true) },
      { label: t('file.export'), keys: 'Ctrl+E', run: () => setUi({ dialog: 'export' }) },
      'sep',
      { label: t('file.project'), run: () => setUi({ dialog: 'project' }) },
      { label: t('file.sound'), run: () => setUi({ dialog: 'sound' }) },
      { label: t('file.language'), sub: [{ label: 'Español', checked: lang === 'es', run: () => setUi({ lang: 'es' }) }, { label: 'English', checked: lang === 'en', run: () => setUi({ lang: 'en' }) }] },
      { label: t('file.start'), run: () => setUi({ dialog: 'start' }) },
      { label: t('file.help'), keys: 'F1', run: () => setUi({ dialog: 'help' }) },
      { label: t('file.keys'), keys: '?', run: () => setUi({ dialog: 'keys' }) },
      { label: t('file.hints'), run: () => setUi({ hint: 0 }) },
    ])
  }
  const said = (label: string | null) => { if (label !== null) toast(label) }

  return (
    <header className="top">
      <button className="btn quiet brand" data-hint={t('top.menuHint')} onClick={e => void fileMenu(e.currentTarget)}>VodkaDaw</button>
      <IconBtn icon="undo" hint={canUndo !== null ? t('top.undo', { what: canUndo }) : t('top.undoNone')} disabled={canUndo === null} onClick={() => { const l = undo(); setUi({ pianoSel: new Set(), songSel: new Set() }); said(l && t('top.undone', { what: l })) }} />
      <IconBtn icon="redo" hint={canRedo !== null ? t('top.redo', { what: canRedo }) : t('top.redoNone')} disabled={canRedo === null} onClick={() => { redo(); setUi({ pianoSel: new Set(), songSel: new Set() }) }} />
      <span className="sep" />
      <div className="row transport">
        <IconBtn icon={playing ? 'pause' : 'play'} quiet={false} on={playing} hint={t('top.playHint')} onClick={() => (playing ? pause() : play())} />
        <IconBtn icon="stop" quiet={false} hint={t('top.stopHint')} onClick={stop} />
        <IconBtn icon="rec" quiet={false} className="rec" on={recording} hint={t('top.recHint')} onClick={toggleRecord} />
      </div>
      <div className="seg" role="group" data-hint={t('top.modeHint')}>
        <button className={`btn small${mode === 'pattern' ? ' on' : ' quiet'}`} aria-pressed={mode === 'pattern'} onClick={() => setMode('pattern')}>{t('top.pattern')}</button>
        <button className={`btn small${mode === 'song' ? ' on' : ' quiet'}`} aria-pressed={mode === 'song'} data-tour="song" onClick={() => setMode('song')}>{t('top.song')}</button>
      </div>
      <span className="sep" />
      <NumberDrag value={bpm} min={40} max={300} digits={bpm % 1 ? 1 : 0} width={54} hint={t('top.tempoHint')} onBegin={begin} onMove={v => during(p => setBpm(p, v))} onEnd={() => end(t('undo.tempo'))} onSet={v => edit(t('undo.tempo'), p => setBpm(p, v), 'bpm')} />
      <button className="btn small quiet" data-hint={t('top.tapHint')} onClick={() => tap(t('undo.tempo'))}>{t('top.tap')}</button>
      <span onContextMenu={e => { e.preventDefault(); openMenu({ x: e.clientX, y: e.clientY }, [
        { label: t('top.countTitle'), disabled: true },
        ...([0, 1, 2] as const).map(n => ({ label: t(`top.count${n}`), checked: countIn === n, run: () => setUi({ countIn: n }) })),
      ]) }}>
        <IconBtn icon="metro" hint={t('top.metroHint')} on={metronome} onClick={() => setMetronome(!metronome)} />
      </span>
      <div className="where" data-hint={t('top.whereHint')}>{where}</div>
      <span className="sep" />
      {naming
        ? <Rename className="pat-name" value={pat?.name ?? ''} editing onClose={() => setNaming(false)} onDone={name => edit(t('undo.rename'), p => setPattern(p, pattern, { name }))} />
        : <Pick width={150} hint={t('top.patternHint')} label={<><span className="chip" style={{ background: pat?.color }} /><span className="cut">{pat?.name || t('pattern.unnamed', { n: pattern })}</span></>} items={() => patternMenu(() => setNaming(true))} />}
      <Pick className="quiet" hint={t('top.snapHint')} label={<><span className="dim">{t('top.snap')}</span> {t(`snap.${snap}`)}</>}
        items={() => SNAPS.map(s => ({ label: t(`snap.${s}`), checked: s === snap, run: () => setUi({ snap: s }) }))} />
      <span className="grow" />
      <MicBadge />
      <span className="load" data-hint={t('top.loadHint')}>{load} %</span>
      <MasterMeter />
      {/* A panel that is closed has a button with a body: in a small window the right one starts closed, and has to be found. */}
      <IconBtn icon="panel" quiet={browser} hint={t('top.browserHint')} on={browser} onClick={() => setUi({ browser: !browser })} />
      <IconBtn icon="panelR" quiet={inspector} hint={t('top.inspectorHint')} on={inspector} onClick={() => setUi({ inspector: !inspector })} />
    </header>
  )
}
