// Sung voice: notes with words on them, which a singing program outside turns into a sound in the song.
// Left the notes, as in the piano roll but for one voice, each with its syllable; right the words and the few
// things that can be said about how they are sung.
import { type JSX, type PointerEvent as ReactPointerEvent, useEffect, useRef, useState } from 'react'
import { bridge } from '../../bridge'
import { t as say, useT } from '../../i18n'
import type { Key as I18nKey } from '../../i18n'
import type { MenuItem } from '../../look/Menu'
import { Pick, Rename } from '../../look/parts'
import { type Sung, type SungNote, PPQ, SUNG_LANGS, partOf } from '../../model'
import { isBlack, noteName } from '../../model/music'
import { begin, during, edit, end, useDoc } from '../../store/doc'
import { snapTicks, toast, ui } from '../../store/ui'
import { BEST, fromPattern, lineEnd, linesOf, offTempo, putNote, removeLine, setLine } from './ops'
import { change, lineNow, listen, newLine, readInfo, setSing, sing, singNow, useSing } from './state'
import { HOLD, isHold, spread, syllables } from './words'
import './singer.css'

const KEYS = 46, ROW = 15, RULER = 18, PPT = 0.09

const useLine = (): Sung | undefined => {
  const lines = useDoc(s => s.project.sung)
  const id = useSing(s => s.line)
  return lines?.find(l => l.id === id) ?? lines?.[0]
}
const megabytes = (bytes: number): number => Math.round(bytes / 1e6)

export function SingerTools(): JSX.Element {
  const t = useT()
  const line = useLine()
  const project = useDoc(s => s.project)
  const info = useSing(s => s.info)
  const run = useSing(s => s.run)
  const lines = linesOf(project)
  const lineItems = (): MenuItem[] => [
    ...lines.map((l): MenuItem => ({ label: l.name || t('sing.lineName', { n: l.id }), checked: l === line, run: () => setSing({ line: l.id, note: -1, typing: false }) })),
    ...(lines.length ? ['sep' as const] : []),
    { label: t('sing.newLine'), run: newLine },
    ...(line ? [{ label: t('sing.removeLine'), run: () => { setSing({ note: -1, typing: false }); edit(t('undo.singRemove'), p => removeLine(p, line.id)) } }] : []),
  ]
  const patterns = (): MenuItem[] => {
    const rows = project.patterns.flatMap((pat): MenuItem[] => {
      const with_ = project.channels.filter(c => partOf(pat, c.id).length)
      return with_.length ? [{ label: pat.name, sub: with_.map(c => ({ label: c.name, color: c.color, run: () => take(pat.id, c.id) })) }] : []
    })
    return rows.length ? rows : [{ label: t('sing.noPatterns'), disabled: true, run: () => {} }]
  }
  const take = (pattern: number, channel: number) => {
    if (!line) return
    const got = fromPattern(project, pattern, channel, line.notes)
    if (change(t('undo.singTake'), l => ({ ...l, notes: got.notes }))) setSing({ note: -1, typing: false })
    if (got.shift) toast(t(got.shift > 0 ? 'sing.movedUp' : 'sing.movedDown', { n: Math.abs(got.shift) }))
  }
  const voices = info?.voices ?? []
  const voice = voices.find(v => v.id === line?.voice) ?? voices[0]
  if (!line) return <span className="grow" />
  return (
    <>
      <Pick className="quiet" width={140} hint={t('sing.lineHint')} label={line.name || t('sing.lineName', { n: line.id })} items={lineItems} />
      <Pick className="quiet" hint={t('sing.langHint')} label={t(`sing.lang.${line.lang}` as I18nKey)} items={() => SUNG_LANGS.map(l => ({ label: t(`sing.lang.${l}` as I18nKey), checked: l === line.lang, run: () => change(t('undo.singLang'), x => ({ ...x, lang: l })) }))} />
      {voices.length > 1 && <Pick className="quiet" hint={t('sing.voiceHint')} label={voice?.name ?? ''} items={() => voices.map(v => ({ label: v.name, checked: v === voice, run: () => change(t('undo.singVoice'), x => ({ ...x, voice: v.id })) }))} />}
      <Pick className="quiet" hint={t('sing.takeHint')} label={t('sing.take')} items={patterns} />
      <span className="grow" />
      {run
        ? <><span className="sing-run"><span className="sing-bar"><i style={{ width: `${Math.round(run.share * 100)}%` }} /></span>{t(`sing.step.${run.step}` as I18nKey)}</span><button className="btn" data-hint={t('sing.stopHint')} onClick={() => bridge().singer.stop()}>{t('sing.stop')}</button></>
        : <button className="btn main sing-go" data-hint={t(info?.found ? 'sing.goHint' : 'sing.goMissing')} disabled={!info?.found || !line.notes.length} onClick={() => void singNow()}>{t(line.clip ? 'sing.goAgain' : 'sing.go')}</button>}
    </>
  )
}

/** What a note shows: its syllable, a long dash for a hold, a pale "la" when it has no word. */
const shown = (w: string): string => (isHold(w) ? '—' : w || 'la')

type Drag = { mode: 'move' | 'size'; index: number; note: SungNote; x: number; y: number; fresh: boolean; moved: boolean }

function Roll({ line }: { line: Sung }): JSX.Element {
  const t = useT()
  const beats = useDoc(s => s.project.beatsPerBar)
  const picked = useSing(s => s.note)
  const typing = useSing(s => s.typing)
  const grid = useRef<HTMLDivElement>(null)
  const roll = useRef<HTMLDivElement>(null)
  const drag = useRef<Drag | null>(null)
  // While the pointer is held by the grid, the browser sends its double clicks to the grid too: two clicks on one
  // note are counted here.
  const clicked = useRef({ index: -1, at: 0 })
  const bar = beats * PPQ
  const pitches = line.notes.map(n => n.n)
  const hi = Math.max(BEST[1], ...pitches.map(n => n + 2))
  const lo = Math.min(BEST[0], ...pitches.map(n => n - 2))
  const rows = Array.from({ length: hi - lo + 1 }, (_, i) => hi - i)
  const long = Math.max(4 * bar, Math.ceil((lineEnd(line) + 2 * bar) / bar) * bar)
  // A line that comes on screen shows its notes, not the top of the range: the pane may be low.
  const middle = pitches.length ? (Math.max(...pitches) + Math.min(...pitches)) / 2 : (BEST[0] + BEST[1]) / 2
  useEffect(() => {
    const el = roll.current
    if (!el) return
    const show = () => { el.scrollTop = Math.max(0, RULER + (hi - middle) * ROW - el.clientHeight / 2) }
    show()
    // And when the pane is made lower or higher, so that the notes do not slip out of sight.
    const watch = new ResizeObserver(show)
    watch.observe(el)
    return () => watch.disconnect()
    // Only when another line is shown or the first notes arrive: never while the person is drawing.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [line.id, pitches.length === 0])
  const snap = () => { const s = snapTicks(ui().snap, { beatsPerBar: beats }); return s > 1 ? s : 1 }

  const spot = (e: { clientX: number; clientY: number }) => {
    const box = grid.current!.getBoundingClientRect()
    return { tick: Math.max(0, (e.clientX - box.left) / PPT), pitch: hi - Math.floor((e.clientY - box.top) / ROW) }
  }
  const down = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (e.button !== 0 || (e.target as HTMLElement).tagName === 'INPUT') return
    const el = (e.target as HTMLElement).closest<HTMLElement>('.sing-note')
    e.currentTarget.setPointerCapture(e.pointerId)
    begin()
    if (el) {
      const index = Number(el.dataset.i)
      const note = line.notes[index]!
      const edge = el.getBoundingClientRect().right - e.clientX < 7
      drag.current = { mode: edge ? 'size' : 'move', index, note, x: e.clientX, y: e.clientY, fresh: false, moved: false }
      setSing({ note: index, typing: false })
      return
    }
    const at = spot(e)
    const note: SungNote = { t: Math.floor(at.tick / snap()) * snap(), d: sing().len, n: at.pitch, w: '' }
    drag.current = { mode: 'size', index: -1, note, x: e.clientX, y: e.clientY, fresh: true, moved: false }
    during(p => setLine(p, line.id, l => ({ ...l, notes: putNote(l.notes, note).notes })))
    setSing({ note: putNote(line.notes, note).index, typing: false })
  }
  const move = (e: ReactPointerEvent<HTMLDivElement>) => {
    const d = drag.current
    if (!d) return
    const [dx, dy] = [e.clientX - d.x, e.clientY - d.y]
    if (!d.moved && Math.abs(dx) < 3 && Math.abs(dy) < 3) return
    d.moved = true
    const s = snap()
    const dt = Math.round(dx / PPT / s) * s
    const next: SungNote = d.mode === 'size' ? { ...d.note, d: Math.max(s > 1 ? s : 60, d.note.d + dt) } : { ...d.note, t: Math.max(0, d.note.t + dt), n: d.note.n - Math.round(dy / ROW) }
    let index = -1
    during(p => setLine(p, line.id, l => { const put = putNote(l.notes, next, d.index); index = put.index; return { ...l, notes: put.notes } }))
    if (index >= 0 && index !== sing().note) setSing({ note: index })
  }
  const up = () => {
    const d = drag.current
    drag.current = null
    if (!d) return
    if (end(t(d.fresh ? 'undo.singNote' : d.mode === 'size' ? 'undo.singLen' : 'undo.singMove')) || d.fresh) {
      const now = lineNow()?.notes[sing().note]
      if (now) setSing({ len: now.d })
    }
    const index = sing().note
    const twice = !d.fresh && !d.moved && clicked.current.index === index && performance.now() - clicked.current.at < 450
    clicked.current = { index: d.moved && !d.fresh ? -1 : index, at: performance.now() }
    if (twice) setSing({ typing: true })
  }
  const remove = (index: number) => { if (change(t('undo.singDelete'), l => ({ ...l, notes: l.notes.filter((_, i) => i !== index) }))) setSing({ note: -1, typing: false }) }

  return (
    <div className="sing-roll" data-view="singer" ref={roll}>
      <div className="sing-sheet" style={{ width: KEYS + long * PPT, height: RULER + rows.length * ROW }}>
        <div className="sing-ruler">
          {Array.from({ length: long / bar }, (_, i) => <span key={i} style={{ left: KEYS + i * bar * PPT }}>{i + 1}</span>)}
          <i style={{ width: KEYS }} />
        </div>
        {rows.map((n, i) => (
          <div key={n} className={`sing-row${isBlack(n) ? ' black' : ''}${n < BEST[0] || n > BEST[1] ? ' far' : ''}`} style={{ top: RULER + i * ROW, height: ROW }}>
            <span className="sing-key" style={{ width: KEYS }}>{n % 12 === 0 || i === 0 ? noteName(n) : ''}</span>
          </div>
        ))}
        <div ref={grid} className="sing-grid" data-hint={t('sing.rollHint')} style={{ left: KEYS, top: RULER, width: long * PPT, height: rows.length * ROW, ['--beat' as string]: `${PPQ * PPT}px`, ['--bar' as string]: `${bar * PPT}px` }}
          onPointerDown={down} onPointerMove={move} onPointerUp={up} onPointerCancel={up}
          onContextMenu={e => { e.preventDefault(); const el = (e.target as HTMLElement).closest<HTMLElement>('.sing-note'); if (el) remove(Number(el.dataset.i)) }}>
          {line.notes.map((n, i) => (
            <div key={i} data-i={i} className={`sing-note${i === picked ? ' on' : ''}${isHold(n.w) ? ' hold' : n.w ? '' : ' none'}`} style={{ left: n.t * PPT, width: Math.max(6, n.d * PPT - 1), top: (hi - n.n) * ROW, height: ROW - 1 }}>
              {i === picked && typing ? <Word line={line} index={i} /> : <span>{shown(n.w)}</span>}
            </div>
          ))}
        </div>
      </div>
    </div>
  )
}

/** The word of one note, being typed. Space, Enter and Tab keep it and go to the next note, so a line is typed through. */
function Word({ line, index }: { line: Sung; index: number }): JSX.Element {
  const t = useT()
  const [text, setText] = useState(line.notes[index]?.w ?? '')
  const left = useRef(false)
  const keep = () => {
    const w = text.trim().slice(0, 40)
    if (w !== line.notes[index]?.w) change(t('undo.singWord'), l => ({ ...l, notes: l.notes.map((n, i) => (i === index ? { ...n, w } : n)) }))
  }
  const go = (to: number) => { keep(); left.current = true; setSing(to >= 0 && to < line.notes.length ? { note: to, typing: true } : { typing: false }) }
  return (
    <input className="sing-word" autoFocus value={text} spellCheck={false} aria-label={t('sing.wordHint')} onChange={e => setText(e.target.value)} onFocus={e => e.target.select()}
      onPointerDown={e => e.stopPropagation()} onDoubleClick={e => e.stopPropagation()}
      onBlur={() => { if (!left.current) { keep(); setSing({ typing: false }) } }}
      onKeyDown={e => {
        e.stopPropagation()
        if (e.key === 'Enter' || e.key === ' ' || (e.key === 'Tab' && !e.shiftKey)) { e.preventDefault(); go(index + 1) }
        else if (e.key === 'Tab') { e.preventDefault(); go(index - 1) }
        else if (e.key === 'Escape') { left.current = true; setSing({ typing: false }) }
      }} />
  )
}

/** The program is missing: what that means, in two sentences, and the two ways to get it. */
function Setup(): JSX.Element | null {
  const t = useT()
  const info = useSing(s => s.info)
  const asking = useSing(s => s.asking)
  const fetch = useSing(s => s.fetch)
  if (!info || info.found) return null
  const pack = info.package
  const choose = async () => { try { const got = await bridge().singer.choose(); if (got) setSing({ info: got }) } catch (e) { toast(String(e instanceof Error ? e.message : e), 'error') } }
  const start = async () => { setSing({ fetch: { step: 'download', share: 0 } }); try { await bridge().singer.fetch() } catch (e) { setSing({ fetch: null }); toast(String(e instanceof Error ? e.message : e), 'error') } }
  return (
    <div className="sing-setup">
      <p>{t('sing.missing')}</p>
      {fetch ? (
        <div className="sing-fetch"><span className="sing-bar wide"><i style={{ width: `${Math.round(fetch.share * 100)}%` }} /></span><span>{t(`sing.fetch.${fetch.step}` as I18nKey)} {Math.round(fetch.share * 100)}%</span>
          <button className="btn" onClick={() => bridge().singer.stopFetch()}>{t('sing.stop')}</button></div>
      ) : asking ? (
        <div className="sing-ask">
          <h3>{t('sing.askTitle')}</h3>
          <dl>
            <dt>{t('sing.askWhat')}</dt><dd>{t('sing.askWhatText', { mb: megabytes(pack.bytes), disk: megabytes(pack.unpacked) })}</dd>
            <dt>{t('sing.askFrom')}</dt><dd><span className="sing-copy">{pack.url}</span><br />{t('sing.askChecked')}</dd>
            <dt>{t('sing.askTerms')}</dt><dd>{t('sing.askTermsText')}<br /><span className="sing-copy">{pack.terms}</span></dd>
          </dl>
          <div className="row"><button className="btn main" onClick={() => void start()}>{t('sing.askYes', { mb: megabytes(pack.bytes) })}</button><button className="btn" onClick={() => setSing({ asking: false })}>{t('sing.askNo')}</button></div>
        </div>
      ) : (
        <div className="row">
          {pack.here && <button className="btn main" onClick={() => setSing({ asking: true })}>{t('sing.download', { mb: megabytes(pack.bytes) })}</button>}
          <button className="btn" data-hint={t('sing.chooseHint')} onClick={() => void choose()}>{t('sing.choose')}</button>
        </div>
      )}
    </div>
  )
}

function Slider({ name, hint, value, set }: { name: string; hint: string; value: number; set: (v: number) => void }): JSX.Element {
  return (
    <label className="sing-slider" data-hint={hint}>
      <span>{name}</span>
      <input type="range" min={-100} max={100} step={5} value={Math.round(value * 100)} onChange={e => set(Number(e.target.value) / 100)} onDoubleClick={() => set(0)} />
      <b>{value > 0 ? '+' : ''}{Math.round(value * 100)}</b>
    </label>
  )
}

function Side({ line }: { line: Sung }): JSX.Element {
  const t = useT()
  const info = useSing(s => s.info)
  const terms = useSing(s => s.terms)
  const beats = useDoc(s => s.project.beatsPerBar)
  const bar = beats * PPQ
  const count = syllables(line.words, line.lang).length
  const voice = info?.voices.find(v => v.id === line.voice) ?? info?.voices[0]
  const bare = line.notes.filter(n => !n.w).length
  const stale = useDoc(s => offTempo(s.project, line))
  const bpm = useDoc(s => s.project.bpm)
  const busy = useSing(s => s.run !== null)
  const copy = () => { if (voice) void navigator.clipboard?.writeText(`${voice.credit}${voice.web ? ` ${voice.web}` : ''}`).then(() => toast(t('sing.copied')), () => toast(t('sing.copyFailed'), 'error')) }
  return (
    <div className="sing-side">
      <div className="sing-name"><Rename value={line.name} placeholder={t('sing.lineName', { n: line.id })} hint={t('sing.nameHint')} onDone={name => change(t('undo.singName'), l => ({ ...l, name: name.trim().slice(0, 60) }))} />
        <label data-hint={t('sing.atHint')}>{t('sing.at')}<input className="field" type="number" min={1} max={4000} value={Math.floor(line.at / bar) + 1}
          onChange={e => { const n = Math.round(Number(e.target.value)); if (n >= 1 && n <= 4000) change(t('undo.singAt'), l => ({ ...l, at: (n - 1) * bar }), 'sing-at') }} /></label></div>
      {stale && (
        <div className="sing-stale">
          <p>{t('sing.stale', { was: Math.round((line.sungBpm ?? 0) * 100) / 100, now: Math.round(bpm * 100) / 100 })}</p>
          <button className="btn main" disabled={busy || !info?.found} onClick={() => void singNow()}>{t('sing.goAgain')}</button>
        </div>
      )}
      <h3>{t('sing.words')}</h3>
      <textarea className="field sing-text" rows={4} spellCheck={false} placeholder={t(`sing.wordsHere.${line.lang === 'es-ES' ? 'es' : line.lang}` as I18nKey)} value={line.words}
        onChange={e => change(t('undo.singText'), l => ({ ...l, words: e.target.value.slice(0, 20_000) }), 'sing-text')} onKeyDown={e => e.stopPropagation()} />
      <div className="row sing-put">
        <button className="btn" disabled={!count || !line.notes.length} data-hint={t('sing.putHint')} onClick={() => change(t('undo.singPut'), l => ({ ...l, notes: spread(l.notes, l.words, l.lang) }))}>{t('sing.put')}</button>
        <span className={count > line.notes.length ? 'warn' : ''}>{t('sing.count', { n: count, notes: line.notes.length })}</span>
      </div>
      <p className="sing-help">{t('sing.signs', { hold: HOLD })}{bare > 0 && line.notes.length > 0 ? ` ${t('sing.bare', { n: bare })}` : ''}</p>
      <h3>{t('sing.how')}</h3>
      <Slider name={t('sing.breath')} hint={t('sing.breathHint')} value={line.breath} set={v => change(t('undo.singHow'), l => ({ ...l, breath: v }), 'sing-breath')} />
      <Slider name={t('sing.power')} hint={t('sing.powerHint')} value={line.power} set={v => change(t('undo.singHow'), l => ({ ...l, power: v }), 'sing-power')} />
      <Slider name={t('sing.vibrato')} hint={t('sing.vibratoHint')} value={line.vibrato} set={v => change(t('undo.singHow'), l => ({ ...l, vibrato: v }), 'sing-vibrato')} />
      {voice && (
        <div className="sing-credit">
          <h3>{t('sing.credit')}</h3>
          <p>{t('sing.creditWhy', { name: voice.name, version: voice.version })}</p>
          <div className="row"><span className="sing-copy grow">{voice.credit}</span><button className="btn small" onClick={copy}>{t('sing.copy')}</button></div>
          <button className="btn small quiet" onClick={() => setSing({ terms: !terms })}>{t(terms ? 'sing.termsHide' : 'sing.termsShow')}</button>
          {terms && <pre className="sing-terms">{voice.web ? `${voice.web}\n\n` : ''}{voice.terms || t('sing.termsNone')}</pre>}
        </div>
      )}
    </div>
  )
}

export function Singer(): JSX.Element {
  const t = useT()
  const line = useLine()
  useEffect(() => { listen(); void readInfo() }, [])
  return (
    <div className="singer">
      <Setup />
      {line
        ? <div className="sing-body"><Roll line={line} /><Side line={line} /></div>
        : <div className="empty rel"><p>{t('sing.empty')}</p><button className="btn main" onClick={newLine}>{t('sing.newLine')}</button></div>}
    </div>
  )
}

/** The keys of this view, when no word is being typed: arrows walk and move the note in hand, Enter types its word. */
export function singerKey(e: KeyboardEvent): boolean {
  const line = lineNow()
  const { note, typing } = sing()
  if (!line || typing || note < 0 || note >= line.notes.length || e.ctrlKey || e.metaKey || e.altKey) return false
  if (e.key === 'Delete' || e.key === 'Backspace') { if (change(say('undo.singDelete'), l => ({ ...l, notes: l.notes.filter((_, i) => i !== note) }))) setSing({ note: -1 }); return true }
  if (e.key === 'Enter' || e.key === 'F2') { setSing({ typing: true }); return true }
  if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') { setSing({ note: Math.min(line.notes.length - 1, Math.max(0, note + (e.key === 'ArrowLeft' ? -1 : 1))) }); return true }
  if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
    const by = (e.key === 'ArrowUp' ? 1 : -1) * (e.shiftKey ? 12 : 1)
    change(say('undo.singMove'), l => ({ ...l, notes: l.notes.map((n, i) => (i === note ? { ...n, n: Math.min(108, Math.max(24, n.n + by)) } : n)) }), 'sing-key-move')
    return true
  }
  return false
}
