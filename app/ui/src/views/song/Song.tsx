// The song view: lanes with clips of patterns, sounds and automations. Left paints the open pattern, right deletes,
// a drag moves, the edges stretch (a pattern repeats), Shift copies, Ctrl selects, Ctrl+B repeats the selection.
import { type JSX, type PointerEvent, useEffect, useRef, useState } from 'react'
import { useT } from '../../i18n'
import { at, useCanvas } from '../../look/canvas'
import { setHint } from '../../look/hint'
import { openMenu } from '../../look/Menu'
import { type Clip, PPQ, type Point, type Project, type Ticks, barTicks, songEnd } from '../../model'
import { setPoints } from '../../store/actions/automation'
import { addMarker, copyClips, cutClips, moveClips, muteClips, newIds, placePattern, removeClips, removeMarker, resizeClips, setLane, trimClipStart } from '../../store/actions/playlist'
import { setPreviewBar } from '../../store/actions/project'
import { CLIP_GAINS, PITCHES, fadeChoices, fadeClip, fitChoices, fitClip, gainClip, pitchClip } from '../../store/actions/samples'
import { begin, cancel, during, edit, end, gestureBase, inGesture, useDoc } from '../../store/doc'
import { live } from '../../store/live'
import { peaksFor } from '../../store/peaks'
import { openPattern, seek, setLoop, setMode } from '../../store/transport'
import { setUi, showView, useUi } from '../../store/ui'
import { tuneClip } from '../voice/state'
import { drawSong } from './draw'
import { type SongView, type Tap, secondTap, clipsInRect, fitSong, grabPoint, hitClip, laneToY, pointAt, regionAt, tickToX, xToTick, yToLane, zoomSong } from './geo'
import { songGrid } from './ops'

const saved = { x0: 0, ppt: 0, y0: 0, laneH: 46 }
/** "+3", "−6", "0", with a real minus sign. */
const signed = (n: number): string => (n > 0 ? `+${n}` : n < 0 ? `−${-n}` : '0')
const HEAD = 124, RULER = 26
const snapDown = (t: Ticks, g: Ticks) => Math.floor(t / g) * g
const snapNear = (t: Ticks, g: Ticks) => Math.round(t / g) * g

type Drag =
  | { kind: 'paint'; placed: { lane: number; at: Ticks }[] }
  | { kind: 'move'; tick: Ticks; lane: number; ids: ReadonlySet<number>; grab: Clip; copy: boolean }
  | { kind: 'size'; tick: Ticks; ids: ReadonlySet<number>; grab: Clip }
  | { kind: 'trim'; tick: Ticks; grab: Clip }
  | { kind: 'erase'; gone: Set<number> }
  | { kind: 'band'; x: number; y: number; keep: ReadonlySet<number> }
  | { kind: 'pan'; x: number; y: number; x0: number; y0: number }
  | { kind: 'ruler'; tick: Ticks; x: number; loop: boolean }
  | { kind: 'point'; clip: Clip; auto: number; index: number; points: Point[] }
type Typing = { kind: 'marker'; at: Ticks; x: number; text: string } | { kind: 'lane'; lane: number; y: number; text: string }

export function Song(): JSX.Element {
  const t = useT()
  const project = useDoc(s => s.project)
  const sel = useUi(s => s.songSel)
  const mode = useUi(s => s.mode)
  const loop = useUi(s => s.loop)
  const tool = useUi(s => s.songTool)
  const pattern = useUi(s => s.pattern)
  const drag = useRef<Drag | null>(null)
  const size = useRef({ w: 0, h: 0 })
  const lastTap = useRef<Tap | null>(null)
  const over = useRef<{ band: { x: number; y: number; w: number; h: number } | null; hot: { clip: number; point: number } | null }>({ band: null, hot: null })
  const [typing, setTyping] = useState<Typing | null>(null)
  const clips = project.playlist.clips
  const bar = barTicks(project)

  const view = (): SongView => {
    const v = fitSong({ w: size.current.w, h: size.current.h, headW: HEAD, rulerH: RULER, x0: saved.x0, ppt: saved.ppt || 0.02, y0: saved.y0, laneH: saved.laneH }, songEnd(project) + 16 * bar, project.playlist.lanes.length + 2)
    saved.x0 = v.x0; saved.y0 = v.y0
    return v
  }
  const canvas = useCanvas((ctx, w, h) => {
    size.current = { w, h }
    if (!saved.ppt && w > HEAD) saved.ppt = (w - HEAD - 16) / Math.max(songEnd(project) + 4 * bar, 12 * bar)
    let v = view()
    const head = mode === 'song' && (live.playing || live.at > 0) ? live.at : null
    if (head !== null && live.playing && !drag.current) {
      const x = tickToX(v, head)
      if (x > w - 8 || x < HEAD) { saved.x0 = Math.max(0, head - 24 / v.ppt); v = view() }
    }
    const sounds = clips.flatMap(c => (c.what.kind === 'audio' ? [c.what.sample] : []))
    drawSong(ctx, v, { project, sel, playhead: head, loop, ...over.current, peaks: peaksFor(sounds, () => canvas.invalidate()),
      words: { lane: n => t('song.lane', { n }), empty: t('song.empty'), automation: t('song.automation'), sound: t('song.sound'), fitted: bars => t('song.fitted', { n: bars }), pitched: n => t('song.pitched', { n: signed(n) }) } })
  }, [project, sel, mode, loop, t], () => live.playing)

  const clipOf = (id: number) => clips.find(c => c.id === id)
  const autoOf = (c: Clip | undefined) => (c?.what.kind === 'automation' ? project.automations.find(a => a.id === (c.what as { automation: number }).automation) : undefined)

  /** The length of a fade as a person counts it: in bars when it is whole bars, else in beats. */
  const fadeName = (length: Ticks) => (length === 0 ? t('song.fadeNone') : length % bar === 0 ? t('song.fitted', { n: length / bar }) : t('song.beats', { n: Math.round((length / PPQ) * 100) / 100 }))
  /** What a sound clip can do that a pattern cannot: be as long as a number of bars whatever the tempo, and have a pitch, a volume and fades of its own. */
  const soundMenu = (e: PointerEvent<HTMLCanvasElement>, clip: Clip) => {
    if (clip.what.kind !== 'audio') return
    const { sample: id, fit, semitones = 0, gainDb } = clip.what
    const sample = project.samples.find(s => s.id === id)
    if (!sample) return
    openMenu({ x: e.clientX, y: e.clientY }, [
      { label: `${sample.name} · ${(sample.frames / Math.max(1, sample.rate)).toFixed(2)} s`, disabled: true },
      ...fitChoices(project, sample).map(n => ({ label: t('song.fitBars', { n }), checked: fit === n * bar, run: () => { edit(t('undo.fit'), p => fitClip(p, clip.id, n)) } })),
      { label: t('song.fitNone'), checked: fit === undefined, run: () => { edit(t('undo.fit'), p => fitClip(p, clip.id, null)) } },
      'sep',
      { label: t('song.pitch'), keys: semitones === 0 ? '' : signed(semitones), sub: PITCHES.map(n => ({ label: n === 0 ? t('song.pitchNone') : t('song.semitones', { n: Math.abs(n), sign: n > 0 ? '+' : '−' }), checked: semitones === n, run: () => { edit(t('undo.pitch'), p => pitchClip(p, clip.id, n)) } })) },
      { label: t('song.volume'), keys: `${signed(gainDb)} dB`, sub: CLIP_GAINS.map(n => ({ label: `${signed(n)} dB`, checked: gainDb === n, run: () => { edit(t('undo.clipVolume'), p => gainClip(p, clip.id, n)) } })) },
      ...(['fadeIn', 'fadeOut'] as const).map(edge => {
        const now = clip.what.kind === 'audio' ? clip.what[edge] : 0
        return { label: t(`song.${edge}`), keys: now === 0 ? '' : fadeName(now), sub: fadeChoices(project, clip).map(n => ({ label: fadeName(n), checked: now === n, run: () => { edit(t('undo.fade'), p => fadeClip(p, clip.id, edge, n)) } })) }
      }),
      'sep',
      // A sung recording opens in the voice view, where its notes can be moved.
      { label: t('voice.tuneClip'), keys: clip.what.tune?.length ? t('voice.tuned') : '', run: () => { tuneClip(clip.id); showView('voice') } },
    ])
  }

  const down = (e: PointerEvent<HTMLCanvasElement>) => {
    if (drag.current) return
    const el = e.currentTarget
    const { x, y } = at(e, el)
    const v = view()
    const where = regionAt(v, x, y)
    const tick = Math.max(0, xToTick(v, x))
    const tap = { time: e.timeStamp, x, y, button: e.button }
    const twice = secondTap(lastTap.current, tap)
    lastTap.current = twice ? null : tap
    el.setPointerCapture(e.pointerId)
    if (e.button === 1) { e.preventDefault(); drag.current = { kind: 'pan', x, y, x0: v.x0, y0: v.y0 }; return }
    if (where === 'ruler') {
      if (e.button === 2) { rulerMenu(e, tick, x); return }
      drag.current = { kind: 'ruler', tick, x, loop: false }
      return
    }
    if (where === 'heads') {
      const lane = yToLane(v, y)
      if (lane < 0) return
      if (e.button === 2 || x > 22) { if (e.button === 2 || twice) {
          const name = { kind: 'lane' as const, lane, y: laneToY(v, lane), text: project.playlist.lanes[lane]?.name ?? '' }
          // After a left press the browser gives the focus to what was pressed: the field comes when that is over, or it would close at once.
          if (twice) setTimeout(() => setTyping(name), 0); else setTyping(name)
        }
        return
      }
      edit(t('undo.muteLane'), p => setLane(p, lane, { mute: !p.playlist.lanes[lane]?.mute }))
      return
    }
    if (where !== 'lanes') return
    const hit = hitClip(clips, v, x, y)
    const clip = hit ? clipOf(hit.id) : undefined
    const auto = autoOf(clip)
    if (e.button === 2) {
      // On the line of an automation the right button takes a point away; everywhere else it takes the clip.
      if (clip && auto && (hit!.part === 'body' || grabPoint(auto.points, v, clip, hit!.part, x, y) >= 0)) {
        const i = grabPoint(auto.points, v, clip, hit!.part, x, y)
        if (i >= 0 && auto.points.length > 1) edit(t('undo.point'), p => setPoints(p, auto.id, auto.points.filter((_, k) => k !== i)))
        return
      }
      begin()
      const gone = new Set<number>(hit ? [hit.id] : [])
      drag.current = { kind: 'erase', gone }
      setUi({ songSel: new Set() })
      if (hit) during(p => removeClips(p, gone))
      return
    }
    if (e.button !== 0) return
    if (e.ctrlKey || e.metaKey) { drag.current = { kind: 'band', x, y, keep: e.shiftKey ? sel : new Set() }; if (!e.shiftKey) setUi({ songSel: new Set() }); return }
    const grid = songGrid(e.altKey)
    if (!hit || !clip) {
      if (tool !== 'draw') { setUi({ songSel: new Set() }); return }
      const lane = yToLane(v, y)
      const placed = [{ lane, at: snapDown(tick, grid) }]
      begin()
      drag.current = { kind: 'paint', placed }
      during(p => placed.reduce((q, c) => placePattern(q, pattern, c.lane, c.at), p))
      setUi({ songSel: new Set() })
      return
    }
    if (tool === 'cut') { edit(t('undo.cut'), p => cutClips(p, new Set([clip.id]), snapNear(tick, grid))); return }
    if (tool === 'mute') { edit(t('undo.muteClips'), p => muteClips(p, new Set([clip.id]))); return }
    const chosen = sel.has(clip.id) ? sel : new Set([clip.id])
    if (clip.what.kind === 'audio' && twice) { soundMenu(e, clip); return }
    if (clip.what.kind === 'pattern') { if (clip.what.pattern !== pattern) openPattern(clip.what.pattern); if (twice) { showView('piano'); return } }
    if (auto && (hit.part === 'body' || grabPoint(auto.points, v, clip, hit.part, x, y) >= 0)) {
      // The line itself: a point is taken, or a new one made where the hand is.
      let index = grabPoint(auto.points, v, clip, hit.part, x, y)
      let points = auto.points.slice()
      begin()
      if (index < 0) {
        const fresh = { ...pointAt(v, clip, x, y), bend: 0 }
        points = [...points, fresh].sort((a, b) => a.t - b.t)
        index = points.indexOf(fresh)
        during(p => setPoints(p, auto.id, points))
      }
      drag.current = { kind: 'point', clip, auto: auto.id, index, points }
      setUi({ songSel: new Set([clip.id]) })
      return
    }
    begin()
    setUi({ songSel: chosen })
    if (hit.part === 'end') drag.current = { kind: 'size', tick, ids: chosen, grab: clip }
    else if (hit.part === 'start') drag.current = { kind: 'trim', tick, grab: clip }
    else drag.current = { kind: 'move', tick, lane: yToLane(v, y), ids: chosen, grab: clip, copy: e.shiftKey }
  }

  /** Shift and a drag: the copies are made first, then they are what moves. Worked out anew from the start each time. */
  const moved = (p: Project, d: Extract<Drag, { kind: 'move' }>, dt: Ticks, dl: number): Project => {
    if (!d.copy) return moveClips(p, d.ids, dt, dl)
    if (dt === 0 && dl === 0) return p
    const copied = copyClips(p, d.ids, 0, 0)
    return moveClips(copied, newIds(p, copied), dt, dl)
  }

  const move = (e: PointerEvent<HTMLCanvasElement>) => {
    const el = e.currentTarget
    const { x, y } = at(e, el)
    const v = view()
    const d = drag.current
    const tick = Math.max(0, xToTick(v, x))
    if (!d) { hover(el, v, x, y); return }
    const grid = songGrid(e.altKey)
    switch (d.kind) {
      case 'pan': saved.x0 = d.x0 - (x - d.x) / v.ppt; saved.y0 = d.y0 - (y - d.y); canvas.invalidate(); break
      case 'ruler': if (d.loop || Math.abs(x - d.x) > 5) { d.loop = true; const a = snapNear(Math.min(d.tick, tick), bar), b = snapNear(Math.max(d.tick, tick), bar); setLoop(b > a ? [a, b] : null) } break
      case 'band': {
        over.current.band = { x: Math.min(d.x, x), y: Math.min(d.y, y), w: Math.abs(x - d.x), h: Math.abs(y - d.y) }
        const inside = clipsInRect(clips, v, d.x, d.y, x, y)
        for (const id of d.keep) inside.add(id)
        setUi({ songSel: inside })
        canvas.invalidate()
        break
      }
      case 'erase': { const hit = hitClip(clips, v, x, y); if (hit && !d.gone.has(hit.id)) { d.gone.add(hit.id); during(p => removeClips(p, d.gone)) } break }
      case 'paint': {
        const spot = { lane: yToLane(v, y), at: snapDown(tick, grid) }
        if (spot.lane < 0 || d.placed.some(c => c.lane === spot.lane && c.at === spot.at)) break
        d.placed.push(spot)
        during(p => d.placed.reduce((q, c) => placePattern(q, pattern, c.lane, c.at), p))
        break
      }
      case 'move': {
        const dt = snapNear(d.grab.at + (tick - d.tick), grid) - d.grab.at
        const dl = yToLane(v, y) - d.lane
        const base = gestureBase()
        during(p => moved(p, d, dt, dl))
        if (d.copy) { const fresh = newIds(base, useDoc.getState().project); setUi({ songSel: fresh.size ? fresh : d.ids }) }
        setHint(t('song.at', { bar: Math.floor((d.grab.at + dt) / bar) + 1 }))
        break
      }
      case 'size': { const endAt = d.grab.at + d.grab.len; during(p => resizeClips(p, d.ids, snapNear(endAt + (tick - d.tick), grid) - endAt, grid === 1 ? 60 : Math.min(grid, bar))); break }
      case 'trim': during(p => trimClipStart(p, d.grab.id, snapNear(d.grab.at + (tick - d.tick), grid) - d.grab.at, grid === 1 ? 60 : Math.min(grid, bar))); break
      case 'point': {
        const to = pointAt(v, d.clip, x, y)
        const g = e.altKey ? 1 : 240
        // A point stays between its neighbours: lines of an automation never run backwards.
        const lo = d.points[d.index - 1]?.t ?? 0, hi = d.points[d.index + 1]?.t ?? Infinity
        const next = d.points.map((pt, i) => (i === d.index ? { ...pt, t: Math.min(hi, Math.max(lo, snapNear(to.t, g))), v: e.shiftKey ? pt.v : to.v } : pt))
        during(p => setPoints(p, d.auto, next))
        over.current.hot = { clip: d.clip.id, point: d.index }
        setHint(`${Math.round(to.v * 100)} %`)
        break
      }
    }
  }
  const hover = (el: HTMLCanvasElement, v: SongView, x: number, y: number) => {
    const where = regionAt(v, x, y)
    const hit = where === 'lanes' ? hitClip(clips, v, x, y) : null
    const clip = hit ? clipOf(hit.id) : undefined
    const auto = autoOf(clip)
    const point = auto && clip && hit ? grabPoint(auto.points, v, clip, hit.part, x, y) : -1
    const hot = point >= 0 && clip ? { clip: clip.id, point } : null
    // A point on one of the two ends of its clip is taken before the end is: the mouse shows which it will be.
    const line = !!auto && !!hit && (hit.part === 'body' || point >= 0)
    if (hot?.clip !== over.current.hot?.clip || hot?.point !== over.current.hot?.point) { over.current.hot = hot; canvas.invalidate() }
    el.style.cursor = line ? 'crosshair' : hit?.part === 'end' || hit?.part === 'start' ? 'ew-resize' : where === 'ruler' ? 'pointer' : 'default'
    setHint(where === 'ruler' ? t('song.rulerHint') : where === 'heads' ? t('song.headHint')
      : !hit ? (tool === 'draw' ? t('song.emptyHint') : '') : tool === 'cut' ? t('song.cutHere') : tool === 'mute' ? t('song.muteHere')
        : line ? t('song.lineHint') : hit.part === 'end' ? t(clip?.what.kind === 'audio' ? 'song.soundEndHint' : auto ? 'song.lineEndHint' : 'song.endHint') : hit.part === 'start' ? t('song.startHint') : t(clip?.what.kind === 'audio' ? 'song.soundHint' : auto ? 'song.lineClipHint' : 'song.clipHint'))
  }

  const up = (e: PointerEvent<HTMLCanvasElement>) => {
    const d = drag.current
    if (!d) return
    drag.current = null
    over.current.band = null
    canvas.invalidate()
    if (d.kind === 'ruler' && !d.loop) { if (mode !== 'song') setMode('song'); seek(snapNear(d.tick, e.altKey ? 1 : bar / project.beatsPerBar)) }
    else if (d.kind === 'paint') end(t('undo.paint'))
    else if (d.kind === 'move') {
      const base = gestureBase()
      if (end(d.copy ? t('undo.copyClips') : t('undo.moveClips')) && d.copy) setUi({ songSel: newIds(base, useDoc.getState().project) })
    }
    else if (d.kind === 'size' || d.kind === 'trim') end(t('undo.resizeClip'))
    else if (d.kind === 'erase') end(t('undo.deleteClips'))
    else if (d.kind === 'point') end(t('undo.point'))
    else if (inGesture()) end('')
  }

  const rulerMenu = (e: PointerEvent, tick: Ticks, x: number) => {
    const at = snapNear(tick, bar)
    const near = project.markers.find(m => Math.abs(tickToX(view(), m.at) - x) < 40 && m.at <= tick)
    openMenu({ x: e.clientX, y: e.clientY }, [
      { label: t('song.addMarker'), run: () => setTyping({ kind: 'marker', at, x: tickToX(view(), at), text: '' }) },
      { label: t('song.removeMarker', { name: near?.name ?? '' }), disabled: !near, run: () => near && edit(t('undo.marker'), p => removeMarker(p, near.at)) },
      'sep',
      { label: t('song.previewHere', { bar: at / bar + 1 }), run: () => { edit(t('undo.preview'), p => setPreviewBar(p, at / bar)) } },
      { label: t('song.loopOff'), disabled: !loop, run: () => setLoop(null) },
    ])
  }

  useEffect(() => {
    const el = canvas.ref.current
    if (!el) return
    const wheel = (e: WheelEvent) => {
      e.preventDefault()
      const v = view()
      const dir = e.deltaY < 0 ? 1 : -1
      if (e.ctrlKey || e.metaKey) { const z = zoomSong(v, Math.max(HEAD, at(e, el).x), dir > 0 ? 1.25 : 0.8); saved.ppt = z.ppt; saved.x0 = z.x0 }
      else if (e.altKey) saved.laneH = Math.min(96, Math.max(26, v.laneH + dir * 6))
      else if (e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY)) saved.x0 = v.x0 + ((e.deltaX || e.deltaY) > 0 ? 1 : -1) * (90 / v.ppt)
      else saved.y0 = v.y0 - dir * v.laneH
      canvas.invalidate()
    }
    const key = (e: KeyboardEvent) => { if (e.key === 'Escape' && drag.current) { drag.current = null; over.current.band = null; cancel(); canvas.invalidate() } }
    el.addEventListener('wheel', wheel, { passive: false })
    window.addEventListener('keydown', key, true)
    return () => { el.removeEventListener('wheel', wheel); window.removeEventListener('keydown', key, true) }
  })

  const typed = (keep: boolean) => {
    const now = typing
    setTyping(null)
    if (!now || !keep) return
    const text = now.text.trim()
    if (now.kind === 'marker') { if (text) edit(t('undo.marker'), p => addMarker(p, now.at, text)) }
    else edit(t('undo.rename'), p => setLane(p, now.lane, { name: text }))
  }
  return (
    <>
      <canvas ref={canvas.ref} className="fill" data-view="song" onPointerDown={down} onPointerMove={move} onPointerUp={up} onPointerCancel={up} onPointerLeave={() => setHint('')}
        onContextMenu={e => e.preventDefault()} onAuxClick={e => e.preventDefault()} />
      {typing && (
        <input className="field over" autoFocus value={typing.text} maxLength={40} placeholder={typing.kind === 'marker' ? t('song.markerName') : t('song.laneName')}
          style={typing.kind === 'marker' ? { left: Math.max(HEAD, typing.x), top: 2, width: 150 } : { left: 22, top: typing.y + 10, width: HEAD - 28 }}
          onChange={e => setTyping({ ...typing, text: e.target.value })} onBlur={() => typed(true)}
          onKeyDown={e => { e.stopPropagation(); if (e.key === 'Enter') typed(true); else if (e.key === 'Escape') typed(false) }} />
      )}
    </>
  )
}
/** The lane and the time under a point of the song's canvas, for something dropped there. Nothing on the ruler or on the names. */
export const songSpot = (x: number, y: number): { lane: number; tick: Ticks } | null =>
  x < HEAD || y < RULER || !saved.ppt ? null : { lane: Math.floor((y - RULER + saved.y0) / saved.laneH), tick: saved.x0 + (x - HEAD) / saved.ppt }
export const songView = { get: () => ({ ...saved }), set: (v: Partial<typeof saved>) => { Object.assign(saved, v) } }
