// The voice view. With the microphone: what it hears as a line over the rows of a piano, the note and how far off
// it is, and the button that records a take into the song. With a recording: its sung notes as blocks to move.
// The microphone is opened by one button that says so, and closed when this view goes away.
import { type JSX, type PointerEvent, useEffect, useRef, useState } from 'react'
import { bridge } from '../../bridge'
import { useT } from '../../i18n'
import { at as pointIn, useCanvas } from '../../look/canvas'
import { Icon } from '../../look/icons'
import { openMenu } from '../../look/Menu'
import { NumberDrag, Pick } from '../../look/parts'
import { PPQ, type Project, type Sample, type TuneNote } from '../../model'
import { noteName } from '../../model/music'
import { begin, cancel, during, edit, end, useDoc } from '../../store/doc'
import { live, onFrame } from '../../store/live'
import { seek, setMode } from '../../store/transport'
import { useUi } from '../../store/ui'
import { type ClipData, KEYS_W, RULER_H, type VoiceView, drawClip, drawLive, drawWords, hit, secondsAt, xOf, yOf } from './draw'
import { centreOf, centsOff, join, midiOf, moveTime, moveTone, notesOf, reset, setEnd, setGain, setKeep, setStart, split, toKey } from './ops'
import { type SoundClip, TRAIL_SECONDS, closeMic, dropLeft, heard, lookAround, notesFor, openMic, setHear, setVoice, startTake, startVoice, stopTake, takeBack, takeVoice, useVoice, voice, withTune } from './state'
import './voice.css'

const signed = (n: number, digits = 0): string => `${n > 0 ? '+' : n < 0 ? '−' : ''}${Math.abs(n).toFixed(digits)}`
const clock = (s: number): string => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`

/** A value of what the microphone hears, looked at a few times a second. */
function useHeard<T>(read: () => T, hz = 10): T {
  const [value, setValue] = useState(read)
  const reader = useRef(read)
  reader.current = read
  useEffect(() => {
    const id = setInterval(() => setValue(prev => { const next = reader.current(); return Object.is(prev, next) ? prev : next }), 1000 / hz)
    return () => clearInterval(id)
  }, [hz])
  return value
}

/** Where a recording's seconds lie in the song, and back. A fitted clip plays its whole sound in `fit` ticks. */
function clipClock(clip: SoundClip, sample: Sample, bpm: number): { toSeconds: (tick: number) => number; toTick: (seconds: number) => number } {
  const whole = sample.frames / Math.max(1, sample.rate)
  const perTick = clip.what.fit ? whole / clip.what.fit : 60 / bpm / PPQ
  return { toSeconds: tick => (tick - clip.at + clip.from) * perTick, toTick: seconds => clip.at - clip.from + seconds / perTick }
}

// ---- the microphone ----

/** How loud the microphone is, and its loudest moment of the last seconds. Moved by the frame loop, not by React. */
function Level(): JSX.Element {
  const bar = useRef<HTMLDivElement>(null), top = useRef<HTMLDivElement>(null)
  useEffect(() => onFrame(() => {
    // Decibels, so that a soft voice is seen too: -60 dB is the left end, 0 dB the right.
    const share = (v: number) => Math.min(1, Math.max(0, 1 + (20 * Math.log10(Math.max(v, 1e-5))) / 60))
    if (bar.current) bar.current.style.width = `${share(heard.level * 1.41) * 100}%`
    if (top.current) { top.current.style.left = `${share(heard.hold) * 100}%`; top.current.className = `voice-peak${heard.hold > 0.98 ? ' over' : ''}` }
  }), [])
  return <div className="voice-level"><div ref={bar} className="voice-level-bar" /><div ref={top} className="voice-peak" /></div>
}

/** The note that is sung, and a needle for how far off it is: the middle is in tune. */
function Tone(): JSX.Element {
  const t = useT()
  const midi = useHeard(() => (heard.hz > 0 ? Math.round(midiOf(heard.hz) * 20) / 20 : 0))
  const cents = midi ? centsOff(midi) : 0
  const good = Math.abs(cents) <= 10
  return (
    <div className="voice-tone">
      <div className="voice-note">{midi ? noteName(Math.round(midi)) : '–'}</div>
      <div className="voice-cents" data-hint={t('voice.centsHint')}>
        <div className="voice-cents-mid" />
        {midi > 0 && <div className={`voice-needle${good ? ' good' : ''}`} style={{ left: `${50 + cents}%` }} />}
      </div>
      <div className="label">{!midi ? t('voice.silent') : good ? t('voice.inTune') : t(cents > 0 ? 'voice.sharp' : 'voice.flat', { n: Math.abs(cents) })}</div>
    </div>
  )
}

function MicSide(): JSX.Element {
  const t = useT()
  const s = useVoice()
  const strips = useDoc(d => d.project.mixer)
  const strip = strips.find(m => m.id === s.strip) ?? strips[0]
  const seconds = useHeard(() => Math.floor(heard.seconds), 4)
  useEffect(() => { void lookAround() }, [])
  return (
    <aside className="voice-side">
      {!s.open ? (
        <>
          <button className="btn main voice-wide" disabled={s.opening} data-hint={t('voice.onHint')} onClick={() => { void openMic() }}>{t(s.opening ? 'voice.opening' : 'voice.on')}</button>
          <p className="voice-text">{t('voice.onText')}</p>
          {s.why && <p className="voice-text warn" role="alert">{s.why}</p>}
        </>
      ) : (
        <>
          <Tone />
          <Level />
          <button className={`btn rec voice-wide${s.recording ? ' on' : ''}`} data-hint={t(s.recording ? 'voice.stopHint' : 'voice.recordHint')} onClick={() => { void (s.recording ? stopTake() : startTake()) }}>
            {s.recording ? t('voice.stop', { time: clock(seconds) }) : t('voice.record')}
          </button>
          <button className="btn voice-wide" disabled={s.recording} data-hint={t('voice.offHint')} onClick={() => { void closeMic() }}>{t('voice.off')}</button>
        </>
      )}
      <div className="voice-field">
        <span className="label">{t('voice.device')}</span>
        <Pick hint={t('voice.deviceHint')} label={s.open ? s.device : s.wanted || t('voice.deviceSystem')} items={() => [
          { label: t('voice.deviceSystem'), checked: !s.wanted, disabled: s.open, run: () => setVoice({ wanted: '', why: '' }) },
          ...(s.inputs.length ? ['sep' as const] : []),
          ...s.inputs.map(name => ({ label: name, checked: s.wanted === name, disabled: s.open, run: () => setVoice({ wanted: name, why: '' }) })),
        ]} />
      </div>
      <div className="voice-field">
        <span className="label">{t('voice.strip')}</span>
        <Pick hint={t('voice.stripHint')} label={<><span className="chip" style={{ background: strip?.color }} /><span className="cut">{strip?.name || t('voice.master')}</span></>}
          items={() => strips.map(m => ({ label: m.name || t('voice.master'), color: m.color, checked: m.id === (strip?.id ?? 0), run: () => setVoice({ strip: m.id }) }))} />
      </div>
      <div className="voice-field">
        <span className="label">{t('voice.correction')}</span>
        <span className="row">
          <NumberDrag value={s.correction} min={-300} max={300} step={5} hint={t('voice.correctionHint')} width={56} onBegin={() => {}} onMove={v => setVoice({ correction: v })} onEnd={() => {}} onSet={v => setVoice({ correction: v })} />
          <span className="label">ms</span>
          {s.correction !== 0 && <button className="btn quiet small" onClick={() => setVoice({ correction: 0 })}>0</button>}
        </span>
      </div>
      <label className={`voice-check${s.open ? '' : ' off'}`} data-hint={t('voice.hearHint')}>
        <input type="checkbox" checked={s.hear} disabled={!s.open} onChange={e => setHear(e.target.checked)} />
        <span>{t('voice.hear')}</span>
      </label>
      {s.hear && <p className="voice-text warn" role="alert">{t('voice.hearWarn')}</p>}
      {s.left.length > 0 && (
        <div className="voice-left">
          <span className="label">{t('voice.left')}</span>
          {s.left.map(l => (
            <div key={l.name} className="row">
              <span className="cut voice-grow">{t('voice.leftOne', { time: clock(l.seconds) })}</span>
              <button className="btn small" data-hint={t('voice.leftBackHint')} onClick={() => { void takeBack(l.name) }}>{t('voice.leftBack')}</button>
              <button className="btn quiet small" data-hint={t('voice.leftDropHint')} onClick={() => dropLeft(l.name)}>{t('voice.leftDrop')}</button>
            </div>
          ))}
        </div>
      )}
      <p className="voice-text dim">{t('voice.leftText')}</p>
    </aside>
  )
}

function MicBody(): JSX.Element {
  const t = useT()
  const key = useDoc(s => s.project.key)
  const open = useVoice(s => s.open)
  const look = useRef({ top: 72, rowH: 18 })
  const canvas = useCanvas((ctx, w, h) => {
    const l = look.current
    const now = heard.hz > 0 ? midiOf(heard.hz) : 0
    // The rows follow the voice: when it leaves what is shown, the picture glides after it.
    const rowsShown = (h - RULER_H) / l.rowH
    if (now > 0) {
      const want = now > l.top - 2 ? now + 4 : now < l.top - rowsShown + 3 ? now + rowsShown - 5 : l.top
      l.top += (Math.min(127, Math.max(rowsShown - 1, want)) - l.top) * 0.12
    }
    const pps = Math.max(20, (w - KEYS_W - 28) / TRAIL_SECONDS)
    const v: VoiceView = { w, h, pps, x0: -(w - KEYS_W - 28) / pps, top: l.top, rowH: l.rowH }
    drawLive(ctx, v, { key, open, now, seconds: s => `${Math.round(s)} s`, idle: t('voice.idle') })
  }, [key, open, t], () => voice().open)
  useEffect(() => {
    const el = canvas.ref.current
    if (!el) return
    const wheel = (e: WheelEvent) => { e.preventDefault(); look.current.top = Math.min(127, Math.max(12, look.current.top - Math.sign(e.deltaY) * 2)); canvas.invalidate() }
    el.addEventListener('wheel', wheel, { passive: false })
    return () => el.removeEventListener('wheel', wheel)
  }, [canvas])
  return <canvas ref={canvas.ref} className="voice-canvas" data-view="voice" data-hint={open ? t('voice.liveHint') : undefined} />
}

// ---- a recording ----

type Drag =
  | { kind: 'tone'; i: number; y: number; x: number; from: TuneNote[]; axis: 'none' | 'tone' | 'time'; moved: boolean }
  | { kind: 'start' | 'end'; i: number; x: number; from: TuneNote[]; moved: boolean }
  | { kind: 'band'; x: number; y: number; add: ReadonlySet<number> }

/** What the keyboard does in the editor: arrows move the chosen notes, Delete gives them back as they were sung. */
export function voiceKey(e: KeyboardEvent): boolean {
  const table = onTable
  if (voice().mode !== 'clip' || !table) return false
  const sel = voice().sel
  const ctrl = e.ctrlKey || e.metaKey
  if (ctrl && e.key.toLowerCase() === 'a') { setVoice({ sel: new Set(table.notes().map((_, i) => i)) }); return true }
  if (e.key === 'Escape' && sel.size) { setVoice({ sel: new Set() }); return true }
  if (!sel.size || ctrl || e.altKey) return false
  if (e.key === 'ArrowUp' || e.key === 'ArrowDown') { const by = (e.key === 'ArrowUp' ? 1 : -1) * (e.shiftKey ? 0.1 : 1); table.apply('undo.voiceTone', moveTone(table.notes(), sel, by), 'voice-tone'); return true }
  if (e.key === 'Delete' || e.key === 'Backspace') { table.apply('undo.voiceReset', reset(table.notes(), sel)); return true }
  return false
}
/** The editor that is on screen, for the keys and for the bar above it. */
export interface Table { clip: SoundClip; notes: () => TuneNote[]; apply: (label: 'undo.voiceTone' | 'undo.voiceKey' | 'undo.voiceReset' | 'undo.voiceKeep' | 'undo.voiceLevel' | 'undo.voiceSplit' | 'undo.voiceJoin' | 'undo.voiceFix', next: TuneNote[] | null, merge?: string) => void; centre: (s: number, e: number) => number | null; rate: number }
let onTable: Table | null = null
export const table = (): Table | null => (voice().mode === 'clip' ? onTable : null)

const views = new Map<number, { x0: number; pps: number; top: number; rowH: number }>()

function ClipBody({ clip, sample }: { clip: SoundClip; sample: Sample }): JSX.Element {
  const t = useT()
  const key = useDoc(s => s.project.key)
  const bpm = useDoc(s => s.project.bpm)
  const sel = useVoice(s => s.sel)
  useVoice(s => s.stamp)
  const found = notesFor(sample)
  const ready = typeof found === 'object'
  const notes = ready ? notesOf(clip.what.tune, found.notes) : []
  const drag = useRef<Drag | null>(null)
  const over = useRef<{ i: number | null; band: ClipData['band'] }>({ i: null, band: null })
  const size = useRef({ w: 0, h: 0 })
  const time = clipClock(clip, sample, bpm)

  const view = (): VoiceView => {
    const { w, h } = size.current
    let s = views.get(clip.id)
    if (!s && ready && w > 0) {
      // The whole recording across the window, and its notes in the middle of the rows.
      const tones = found.notes.map(n => n.midi).sort((a, b) => a - b)
      const mid = tones.length ? tones[tones.length >> 1]! : 62
      const rowH = 16
      s = { x0: -0.15, pps: Math.max(30, (w - KEYS_W - 16) / Math.max(1, found.frames / found.rate + 0.3)), top: Math.min(127, Math.round(mid + (h - RULER_H) / rowH / 2)), rowH }
      views.set(clip.id, s)
    }
    return { w, h, ...(s ?? { x0: 0, pps: 80, top: 72, rowH: 16 }) }
  }

  const canvas = useCanvas((ctx, w, h) => {
    size.current = { w, h }
    const v = view()
    if (!ready) { drawWords(ctx, v, key, t(found === 'failed' ? 'voice.failed' : 'voice.listening')); return }
    const at = time.toSeconds(live.at)
    drawClip(ctx, v, {
      key, rate: found.rate, hop: found.hop, hz: found.hz, notes, sel, over: over.current.i, band: over.current.band,
      playhead: at >= 0 && at <= found.frames / found.rate ? at : null,
      seconds: s => (s < 60 ? `${Math.round(s * 100) / 100} s` : clock(s)), moved: by => t('voice.moved', { n: signed(by, Math.abs(by % 1) < 0.005 ? 0 : 2) }),
    })
    if (canvas.ref.current) canvas.ref.current.dataset.geo = JSON.stringify({ x0: v.x0, pps: v.pps, top: v.top, rowH: v.rowH, rate: found.rate, keysW: KEYS_W, rulerH: RULER_H })
  }, [key, ready, found, clip, sel, bpm, t], () => live.playing)

  const sung = ready ? found.notes : []
  const write = (next: TuneNote[]) => (p: Project): Project => withTune(p, clip.id, next, sung)
  const centre = (s: number, e: number) => (ready ? centreOf(found.hz, found.hop, s, e) : null)
  // The bar above and the keyboard act on what is here.
  useEffect(() => {
    if (!ready) return
    onTable = { clip, rate: found.rate, centre, notes: () => notesOf(clipNow(clip.id)?.what.tune, found.notes), apply: (label, next, merge) => { if (next) edit(t(label), write(next), merge) } }
    return () => { onTable = null }
  })

  useEffect(() => {
    const el = canvas.ref.current
    if (!el) return
    const wheel = (e: WheelEvent) => {
      e.preventDefault()
      const v = view(), s = views.get(clip.id)
      if (!s) return
      if (e.ctrlKey || e.metaKey) {
        const x = e.clientX - el.getBoundingClientRect().left
        const here = secondsAt(v, x)
        s.pps = Math.min(2000, Math.max(8, s.pps * (e.deltaY < 0 ? 1.25 : 0.8)))
        s.x0 = here - (x - KEYS_W) / s.pps
      } else if (e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY)) s.x0 += ((e.deltaX || e.deltaY) / s.pps) * 0.6
      else s.top = Math.min(127, Math.max(8, s.top - Math.sign(e.deltaY) * 2))
      canvas.invalidate()
    }
    el.addEventListener('wheel', wheel, { passive: false })
    return () => el.removeEventListener('wheel', wheel)
  })

  const frames = ready ? found.frames : 0, rate = ready ? found.rate : 48_000
  const down = (e: PointerEvent<HTMLCanvasElement>) => {
    if (!ready || e.button !== 0) return
    const el = e.currentTarget
    const { x, y } = pointIn(e, el)
    const v = view()
    if (y < RULER_H) { if (x >= KEYS_W) { setMode('song'); seek(Math.max(0, time.toTick(Math.max(0, secondsAt(v, x))))) } return }
    el.setPointerCapture(e.pointerId)
    const h = hit(v, notes, rate, x, y)
    if (!h) { drag.current = { kind: 'band', x, y, add: e.ctrlKey || e.shiftKey ? sel : new Set() }; if (!(e.ctrlKey || e.shiftKey) && sel.size) setVoice({ sel: new Set() }); return }
    const chosen = e.ctrlKey || e.shiftKey ? new Set(sel.has(h.i) ? [...sel].filter(i => i !== h.i) : [...sel, h.i]) : sel.has(h.i) ? sel : new Set([h.i])
    if (chosen !== sel) setVoice({ sel: chosen })
    drag.current = h.part === 'body' ? { kind: 'tone', i: h.i, x, y, from: notes, axis: 'none', moved: false } : { kind: h.part, i: h.i, x, from: notes, moved: false }
  }
  const move = (e: PointerEvent<HTMLCanvasElement>) => {
    if (!ready) return
    const el = e.currentTarget
    const { x, y } = pointIn(e, el)
    const v = view()
    const d = drag.current
    if (!d) {
      const h = hit(v, notes, rate, x, y)
      el.style.cursor = !h ? (y < RULER_H ? 'pointer' : 'default') : h.part === 'body' ? 'grab' : 'ew-resize'
      if (over.current.i !== (h?.i ?? null)) { over.current.i = h?.i ?? null; canvas.invalidate() }
      return
    }
    if (d.kind === 'band') {
      const band = { x: Math.min(d.x, x), y: Math.min(d.y, y), w: Math.abs(x - d.x), h: Math.abs(y - d.y) }
      over.current.band = band
      const inside = notes.flatMap((n, i) => {
        const left = xOf(v, n.at / rate), right = xOf(v, (n.at + n.len) / rate), mid = yOf(v, n.pitch)
        return right >= band.x && left <= band.x + band.w && mid + v.rowH / 2 >= band.y && mid - v.rowH / 2 <= band.y + band.h ? [i] : []
      })
      setVoice({ sel: new Set([...d.add, ...inside]) })
      canvas.invalidate()
      return
    }
    if (d.kind === 'tone') {
      const dx = x - d.x, dy = y - d.y
      if (d.axis === 'none') {
        if (Math.abs(dx) < 4 && Math.abs(dy) < 4) return
        d.axis = Math.abs(dy) >= Math.abs(dx) ? 'tone' : 'time'
        d.moved = true
        begin()
      }
      const now = voice().sel
      if (d.axis === 'tone') {
        const from = d.from[d.i]!
        const free = from.pitch - dy / v.rowH
        // The hand lands on whole notes; with Alt it is free, for the last few hundredths.
        const to = e.altKey ? free : Math.round(free)
        during(write(moveTone(d.from, now.has(d.i) ? now : new Set([d.i]), to - from.pitch)))
      } else during(write(moveTime(d.from, d.i, d.from[d.i]!.at + (dx / v.pps) * rate, frames)))
      return
    }
    const dx = x - d.x
    if (!d.moved) { if (Math.abs(dx) < 3) return; d.moved = true; begin() }
    const from = d.from[d.i]!
    during(write(d.kind === 'start' ? setStart(d.from, d.i, from.at + (dx / v.pps) * rate, frames) : setEnd(d.from, d.i, from.at + from.len + (dx / v.pps) * rate, frames)))
  }
  const up = () => {
    const d = drag.current
    drag.current = null
    if (!d) return
    if (d.kind === 'band') { over.current.band = null; canvas.invalidate(); return }
    if (d.moved) end(t(d.kind === 'tone' ? (d.axis === 'tone' ? 'undo.voiceTone' : 'undo.voiceTime') : 'undo.voiceLength'))
  }
  const menu = (e: React.MouseEvent<HTMLCanvasElement>) => {
    e.preventDefault()
    if (!ready) return
    const { x, y } = pointIn(e, e.currentTarget)
    const v = view()
    const h = hit(v, notes, rate, x, y)
    if (!h) return
    const chosen = sel.has(h.i) ? sel : new Set([h.i])
    if (chosen !== sel) setVoice({ sel: chosen })
    const n = notes[h.i]!
    const act = (label: Parameters<Table['apply']>[0], next: TuneNote[] | null) => { if (next) edit(t(label), write(next)) }
    openMenu({ x: e.clientX, y: e.clientY }, [
      { label: t('voice.sungAt', { note: noteName(Math.round(n.was)), n: signed(centsOff(n.was)) }), disabled: true },
      { label: t('voice.toKey'), keys: noteName(Math.round(toKey([n], new Set([0]), key)[0]!.pitch)), run: () => act('undo.voiceKey', toKey(notes, chosen, key)) },
      { label: t('voice.asSung'), keys: 'Del', run: () => act('undo.voiceReset', reset(notes, chosen)) },
      'sep',
      { label: t('voice.vibrato'), keys: `${Math.round((n.keep ?? 1) * 100)} %`, sub: KEEPS.map(k => ({ label: k === 1 ? t('voice.vibratoAll') : k === 0 ? t('voice.vibratoNone') : `${k * 100} %`, checked: (n.keep ?? 1) === k, run: () => act('undo.voiceKeep', setKeep(notes, chosen, k)) })) },
      { label: t('voice.level'), keys: `${signed(n.gainDb ?? 0)} dB`, sub: GAINS.map(g => ({ label: `${signed(g)} dB`, checked: (n.gainDb ?? 0) === g, run: () => act('undo.voiceLevel', setGain(notes, chosen, g)) })) },
      'sep',
      { label: t('voice.splitHere'), run: () => { const two = split(notes, h.i, secondsAt(v, x) * rate, rate, centre); if (two) { act('undo.voiceSplit', two); setVoice({ sel: new Set([h.i, h.i + 1]) }) } } },
      { label: t('voice.joinNext'), disabled: h.i + 1 >= notes.length, run: () => { act('undo.voiceJoin', join(notes, h.i)); setVoice({ sel: new Set([h.i]) }) } },
    ])
  }
  return (
    <canvas ref={canvas.ref} className="voice-canvas" data-view="voice" data-hint={ready ? t('voice.editHint') : undefined}
      onPointerDown={down} onPointerMove={move} onPointerUp={up} onPointerCancel={() => { if (drag.current && drag.current.kind !== 'band') cancel(); drag.current = null; over.current.band = null }}
      onDoubleClick={e => { if (!ready) return; const p = pointIn(e, e.currentTarget); const h = hit(view(), notes, rate, p.x, p.y); if (h) edit(t('undo.voiceKey'), write(toKey(notes, sel.has(h.i) ? sel : new Set([h.i]), key))) }}
      onContextMenu={menu} />
  )
}
export const KEEPS: readonly number[] = [1, 0.75, 0.5, 0.25, 0]
export const GAINS: readonly number[] = [6, 3, 0, -3, -6, -12]
const clipNow = (id: number): SoundClip | undefined => useDoc.getState().project.playlist.clips.find((c): c is SoundClip => c.id === id && c.what.kind === 'audio')

/** What is chosen, in words: the note it was sung at, where it is now, its vibrato and its level. */
function ClipSide({ clip, sample }: { clip: SoundClip | undefined; sample: Sample | undefined }): JSX.Element {
  const t = useT()
  const sel = useVoice(s => s.sel)
  useVoice(s => s.stamp)
  const found = sample ? notesFor(sample) : 'asked'
  const notes = clip && typeof found === 'object' ? notesOf(clip.what.tune, found.notes) : []
  const chosen = [...sel].filter(i => notes[i]).sort((a, b) => a - b)
  const one = chosen.length ? notes[chosen[0]!]! : null
  const apply = (label: 'undo.voiceKeep' | 'undo.voiceLevel', next: TuneNote[]) => { if (clip && typeof found === 'object') edit(t(label), p => withTune(p, clip.id, next, found.notes), label) }
  return (
    <aside className="voice-side">
      {!clip || !sample ? <p className="voice-text">{t('voice.pickText')}</p> : (
        <>
          <div className="voice-field"><span className="label">{t('voice.recording')}</span><span className="cut">{sample.name}</span><span className="label">{clock(sample.frames / Math.max(1, sample.rate))} · {t('voice.notes', { n: notes.length })}</span></div>
          {one ? (
            <>
              <div className="voice-field">
                <span className="label">{chosen.length > 1 ? t('voice.chosen', { n: chosen.length }) : t('voice.oneNote')}</span>
                <span className="voice-pair"><span className="label">{t('voice.was')}</span><span>{noteName(Math.round(one.was))} <span className="dim">{signed(centsOff(one.was))}</span></span></span>
                <span className="voice-pair"><span className="label">{t('voice.now')}</span><span>{noteName(Math.round(one.pitch))} <span className="dim">{signed(centsOff(one.pitch))}</span></span></span>
              </div>
              <div className="voice-field">
                <span className="label">{t('voice.vibrato')}</span>
                <span className="row"><NumberDrag value={Math.round((one.keep ?? 1) * 100)} min={0} max={100} step={5} width={56} hint={t('voice.vibratoHint')} onBegin={begin} onMove={v => { if (clip && typeof found === 'object') during(p => withTune(p, clip.id, setKeep(notes, sel, v / 100), found.notes)) }} onEnd={() => end(t('undo.voiceKeep'))} onSet={v => apply('undo.voiceKeep', setKeep(notes, sel, v / 100))} /><span className="label">%</span></span>
              </div>
              <div className="voice-field">
                <span className="label">{t('voice.level')}</span>
                <span className="row"><NumberDrag value={one.gainDb ?? 0} min={-24} max={12} step={1} width={56} hint={t('voice.levelHint')} onBegin={begin} onMove={v => { if (clip && typeof found === 'object') during(p => withTune(p, clip.id, setGain(notes, sel, v), found.notes)) }} onEnd={() => end(t('undo.voiceLevel'))} onSet={v => apply('undo.voiceLevel', setGain(notes, sel, v))} /><span className="label">dB</span></span>
              </div>
            </>
          ) : <p className="voice-text">{t('voice.editText')}</p>}
        </>
      )}
    </aside>
  )
}

export function Voice(): JSX.Element {
  const t = useT()
  const mode = useVoice(s => s.mode)
  const id = useVoice(s => s.clip)
  const clip = useDoc(s => s.project.playlist.clips.find((c): c is SoundClip => c.id === id && c.what.kind === 'audio'))
  const sample = useDoc(s => (clip ? s.project.samples.find(x => x.id === clip.what.sample) : undefined))
  const key = useDoc(s => s.project.key)
  // Leaving the view lets the microphone go. A take that runs is brought into the song first.
  useEffect(() => () => { void closeMic() }, [])
  const empty = useCanvas((ctx, w, h) => drawWords(ctx, { w, h, x0: 0, pps: 80, top: 72, rowH: 16 }, key, t('voice.pick')), [key, t])
  return (
    <div className="voice">
      {mode === 'mic' ? <MicSide /> : <ClipSide clip={clip} sample={sample} />}
      {mode === 'mic' ? <MicBody /> : clip && sample ? <ClipBody key={clip.id} clip={clip} sample={sample} /> : <canvas ref={empty.ref} className="voice-canvas" data-view="voice" />}
    </div>
  )
}

/** Shown in the top bar for as long as the microphone is open, in whatever view: nobody is listened to unseen. */
export function MicBadge(): JSX.Element | null {
  const t = useT()
  const open = useVoice(s => s.open)
  const recording = useVoice(s => s.recording)
  const panes = useUi(s => s.panes)
  useEffect(() => {
    const off = bridge().on('voice', takeVoice)
    startVoice()
    return off
  }, [])
  // The microphone belongs to the voice view: when that view is on neither pane, it is closed.
  useEffect(() => { if (open && !panes.includes('voice')) void closeMic() }, [open, panes])
  if (!open) return null
  // In the bar itself, between its parts: it takes its own room and never lies over a button. Where the bar is
  // too narrow for the words, the dot and the microphone stay and the words are in the hint.
  const words = t(recording ? 'voice.badgeRec' : 'voice.badge')
  return <div className={`mic-badge${recording ? ' rec' : ''}`} role="status" aria-label={words} data-hint={`${words}. ${t('voice.badgeHint')}`}><span className="mic-dot" /><Icon name="mic" size={13} /><span className="mic-words">{words}</span></div>
}
