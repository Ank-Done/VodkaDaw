// A file from somebody else is data. Nothing in it is trusted: every number is brought into its range, every list is
// cut to a size that this program can show, and what points at nothing is dropped. A file of an older version has
// fields missing; they get their defaults here, the same ones that model.rs names.
import {
  type Automation, type Channel, type Clip, type ClipWhat, type Key, type Note, type Pattern, type Project, type Sample,
  type Slot, type Strip, type Sung, type SungNote, type Target, type TuneNote, SCALES, SUNG_LANGS, PPQ, clamp, colorAt,
} from '../model'

export const LIMITS = {
  channels: 256, patterns: 999, notesInPart: 20_000, notes: 400_000, lanes: 200, clips: 20_000, strips: 100, slots: 16,
  sends: 16, automations: 500, points: 4_000, markers: 500, samples: 2_000, text: 120, ticks: 960 * 4 * 4000,
} as const

export type Checked = { ok: true; project: Project; fixed: number } | { ok: false; why: 'notAProject' | 'newerFormat' | 'tooBig' }

type Obj = Record<string, unknown>
const isObj = (v: unknown): v is Obj => typeof v === 'object' && v !== null && !Array.isArray(v)
const list = (v: unknown): unknown[] => (Array.isArray(v) ? v : [])

/** Brings a project from outside into a state that every view can draw. `fixed` counts what had to be changed. */
export function checkProject(raw: unknown): Checked {
  if (!isObj(raw) || !Array.isArray(raw.channels) || !Array.isArray(raw.patterns) || !Array.isArray(raw.mixer)) return { ok: false, why: 'notAProject' }
  if (typeof raw.format === 'number' && raw.format > 1) return { ok: false, why: 'newerFormat' }
  let fixed = 0
  const num = (v: unknown, lo: number, hi: number, def: number): number => {
    if (typeof v !== 'number' || !Number.isFinite(v)) { if (v !== undefined) fixed++; return def }
    const c = clamp(v, lo, hi)
    if (c !== v) fixed++
    return c
  }
  const int = (v: unknown, lo: number, hi: number, def: number): number => Math.round(num(v, lo, hi, def))
  const text = (v: unknown, def = ''): string => {
    if (typeof v !== 'string') return def
    // Control characters would break rows and names of files.
    const clean = v.replace(/[\u0000-\u001f\u007f]/g, ' ').slice(0, LIMITS.text)
    if (clean !== v) fixed++
    return clean
  }
  const bool = (v: unknown, def = false): boolean => (typeof v === 'boolean' ? v : def)
  const color = (v: unknown, i: number): string => (typeof v === 'string' && /^#[0-9a-fA-F]{6}$/.test(v) ? v.toLowerCase() : colorAt(i))
  const cut = <T>(items: T[], max: number): T[] => { if (items.length > max) { fixed += items.length - max; return items.slice(0, max) } return items }
  const params = (v: unknown): Record<string, number> => {
    const out: Record<string, number> = {}
    if (!isObj(v)) return out
    for (const [k, x] of Object.entries(v).slice(0, 400)) if (typeof x === 'number' && Number.isFinite(x)) out[k.slice(0, 60)] = x; else fixed++
    return out
  }
  /** Ids are kept when they are whole, positive and new; else the row is dropped, as nothing could point at it safely. */
  const seen = (ids: Set<number>, v: unknown, zeroAllowed = false): number | null => {
    if (typeof v !== 'number' || !Number.isInteger(v) || v < (zeroAllowed ? 0 : 1) || v > 0x7fffffff || ids.has(v)) { fixed++; return null }
    ids.add(v)
    return v
  }

  const samples: Sample[] = []
  const sampleIds = new Set<number>()
  const sampleFrames = new Map<number, number>()
  for (const s of cut(list(raw.samples), LIMITS.samples)) {
    if (!isObj(s)) { fixed++; continue }
    const id = seen(sampleIds, s.id)
    const file = text(s.file)
    // Paths inside the file never leave it.
    if (id === null || !/^samples\/[^/\\:]+$/.test(file) || file.includes('..')) { fixed++; continue }
    samples.push({ id, name: text(s.name), file, rate: int(s.rate, 8000, 384_000, 44_100), channels: int(s.channels, 1, 2, 1), frames: int(s.frames, 0, 2 ** 40, 0) })
    sampleFrames.set(id, samples[samples.length - 1]!.frames)
  }

  const mixer: Strip[] = []
  const stripIds = new Set<number>()
  for (const [i, s] of cut(list(raw.mixer), LIMITS.strips).entries()) {
    if (!isObj(s)) { fixed++; continue }
    const id = seen(stripIds, s.id, true)
    if (id === null) continue
    const slots: Slot[] = cut(list(s.slots), LIMITS.slots).filter(isObj).map(x => {
      const slot: Slot = { kind: text(x.kind), params: params(x.params), on: bool(x.on, true), mix: num(x.mix, 0, 1, 1) }
      if (typeof x.listens === 'number') slot.listens = x.listens
      return slot
    }).filter(x => x.kind !== '')
    const sends = cut(list(s.sends), LIMITS.sends).filter(isObj).map(x => ({ to: int(x.to, 0, 0x7fffffff, 0), db: num(x.db, -60, 12, 0) }))
    mixer.push({
      id, name: text(s.name), color: color(s.color, i), volumeDb: num(s.volumeDb, -60, 12, 0), pan: num(s.pan, -1, 1, 0),
      width: num(s.width, 0, 2, 1), mute: bool(s.mute), solo: bool(s.solo), slots, sends, out: int(s.out, 0, 0x7fffffff, 0),
    })
  }
  // The master always exists, has id 0 and stands first.
  const master = mixer.findIndex(s => s.id === 0)
  if (master < 0) { fixed++; mixer.unshift({ id: 0, name: 'Master', color: '#aab2c0', volumeDb: 0, pan: 0, width: 1, mute: false, solo: false, slots: [], sends: [], out: 0 }); stripIds.add(0) }
  else if (master > 0) { fixed++; mixer.unshift(...mixer.splice(master, 1)) }
  for (const s of mixer) {
    if (!stripIds.has(s.out) || s.out === s.id) { if (s.id !== 0 && s.out !== 0) fixed++; s.out = 0 }
    s.sends = s.sends.filter(x => stripIds.has(x.to) && x.to !== s.id)
    for (const slot of s.slots) if (slot.listens !== undefined && !stripIds.has(slot.listens)) delete slot.listens
  }

  const channels: Channel[] = []
  const channelIds = new Set<number>()
  for (const [i, c] of cut(list(raw.channels), LIMITS.channels).entries()) {
    if (!isObj(c) || !isObj(c.instrument)) { fixed++; continue }
    const id = seen(channelIds, c.id)
    if (id === null) continue
    const ins = c.instrument
    const instrument: Channel['instrument'] = { kind: text(ins.kind, 'synth') || 'synth', params: params(ins.params) }
    if (typeof ins.sample === 'number' && sampleIds.has(ins.sample)) instrument.sample = ins.sample
    if (typeof ins.preset === 'string') instrument.preset = text(ins.preset)
    if (typeof ins.pack === 'string' && ins.pack) instrument.pack = text(ins.pack)
    const strip = int(c.strip, 0, 0x7fffffff, 0)
    channels.push({
      id, name: text(c.name), color: color(c.color, i), instrument, volumeDb: num(c.volumeDb, -60, 12, 0), pan: num(c.pan, -1, 1, 0),
      mute: bool(c.mute), solo: bool(c.solo), strip: stripIds.has(strip) ? strip : 0, root: int(c.root, 0, 127, 60),
      choke: int(c.choke, 0, 64, 0), hole: bool(c.hole),
    })
  }

  let noteCount = 0
  const patterns: Pattern[] = []
  const patternIds = new Set<number>()
  for (const [i, p] of cut(list(raw.patterns), LIMITS.patterns).entries()) {
    if (!isObj(p)) { fixed++; continue }
    const id = seen(patternIds, p.id)
    if (id === null) continue
    const parts: Pattern['parts'] = {}
    if (isObj(p.parts)) for (const [k, v] of Object.entries(p.parts)) {
      if (!channelIds.has(Number(k))) { fixed++; continue }
      const notes: Note[] = []
      for (const n of cut(list(v), LIMITS.notesInPart)) {
        if (!isObj(n)) { fixed++; continue }
        const note: Note = { t: int(n.t, 0, LIMITS.ticks, 0), d: int(n.d, 1, LIMITS.ticks, 240), n: int(n.n, 0, 127, 60), v: num(n.v, 0, 1, 0.8) }
        const pan = num(n.p, -1, 1, 0)
        if (pan !== 0) note.p = pan
        if (n.glide === true) note.glide = true
        notes.push(note)
      }
      noteCount += notes.length
      if (notes.length) parts[String(Number(k))] = notes.sort((a, b) => a.t - b.t || a.n - b.n)
    }
    patterns.push({ id, name: text(p.name), color: color(p.color, i + 6), len: int(p.len, 240, LIMITS.ticks, 4 * PPQ), parts })
  }
  if (noteCount > LIMITS.notes) return { ok: false, why: 'tooBig' }
  if (patterns.length === 0) { fixed++; patterns.push({ id: 1, name: '1', color: colorAt(6), len: 4 * PPQ, parts: {} }) }

  const automations: Automation[] = []
  const autoIds = new Set<number>()
  for (const a of cut(list(raw.automations), LIMITS.automations)) {
    if (!isObj(a)) { fixed++; continue }
    const target = checkTarget(a.target)
    const id = target ? seen(autoIds, a.id) : null
    if (id === null || !target) { fixed++; continue }
    const points = cut(list(a.points), LIMITS.points).filter(isObj)
      .map(x => ({ t: int(x.t, 0, LIMITS.ticks, 0), v: num(x.v, 0, 1, 0), bend: num(x.bend, -1, 1, 0) })).sort((x, y) => x.t - y.t)
    automations.push({ id, name: text(a.name), target, points })
  }

  const pl = isObj(raw.playlist) ? raw.playlist : {}
  const lanes = cut(list(pl.lanes), LIMITS.lanes).map(l => (isObj(l) ? { name: text(l.name), mute: bool(l.mute) } : { name: '', mute: false }))
  const clips: Clip[] = []
  const clipIds = new Set<number>()
  for (const c of cut(list(pl.clips), LIMITS.clips)) {
    if (!isObj(c)) { fixed++; continue }
    const what = checkWhat(c.what, patternIds, sampleFrames, autoIds, stripIds)
    const id = what ? seen(clipIds, c.id) : null
    if (id === null || !what) { fixed++; continue }
    const lane = int(c.lane, 0, LIMITS.lanes - 1, 0)
    while (lanes.length <= lane) lanes.push({ name: '', mute: false })
    clips.push({ id, lane, at: int(c.at, 0, LIMITS.ticks, 0), len: int(c.len, 1, LIMITS.ticks, 4 * PPQ), from: int(c.from, 0, LIMITS.ticks, 0), mute: bool(c.mute), what })
  }
  while (lanes.length < 8) lanes.push({ name: '', mute: false })

  const key = checkKey(raw.key)
  const project: Project = {
    format: 1,
    name: text(raw.name),
    by: text(raw.by),
    bpm: num(raw.bpm, 40, 300, 120),
    beatsPerBar: int(raw.beatsPerBar, 2, 7, 4),
    swing: num(raw.swing, 0, 1, 0),
    key,
    channels, patterns,
    playlist: { lanes, clips },
    automations, mixer,
    markers: cut(list(raw.markers), LIMITS.markers).filter(isObj).map(m => ({ at: int(m.at, 0, LIMITS.ticks, 0), name: text(m.name) })).sort((a, b) => a.at - b.at),
    samples,
    game: { previewBar: int(isObj(raw.game) ? raw.game.previewBar : 0, 0, 100_000, 0) },
  }
  // Lines for the singing voice: words are short, a line is one voice, and its take must be a sound that is there.
  const sungIds = new Set<number>()
  const sung: Sung[] = []
  for (const s of cut(list(raw.sung), 200)) {
    if (!isObj(s)) { fixed++; continue }
    const id = seen(sungIds, s.id)
    if (id === null) continue
    const notes: SungNote[] = []
    for (const n of cut(list(s.notes), 2000)) {
      if (!isObj(n)) { fixed++; continue }
      const note = { t: int(n.t, 0, LIMITS.ticks, 0), d: int(n.d, 1, LIMITS.ticks, PPQ), n: int(n.n, 0, 127, 60), w: text(n.w).trim().slice(0, 40) }
      if (notes.length && note.t < notes[notes.length - 1]!.t + notes[notes.length - 1]!.d) { fixed++; continue }
      notes.push(note)
    }
    // The take is a sound of this file, and the line's clip counts only while it plays that take: a clip's number
    // alone may by now belong to something else.
    const take = samples.find(x => x.id === s.sample)?.id
    const clip = take === undefined ? undefined : clips.find(c => c.id === s.clip && c.what.kind === 'audio' && c.what.sample === take)?.id
    sung.push({
      id, name: text(s.name), lang: SUNG_LANGS.find(l => l === s.lang) ?? 'es', voice: text(s.voice), at: int(s.at, 0, LIMITS.ticks, 0),
      words: typeof s.words === 'string' ? s.words.replace(/[\u0000-\u0008\u000b-\u001f\u007f]/g, ' ').slice(0, 20_000) : '',
      notes, breath: num(s.breath, -1, 1, 0), power: num(s.power, -1, 1, 0), vibrato: num(s.vibrato, -1, 1, 0), ...(clip !== undefined ? { clip } : {}),
      ...(take !== undefined ? { sample: take, sungAt: int(s.sungAt, 0, LIMITS.ticks, 0) } : {}), ...(take !== undefined && typeof s.sungBpm === 'number' && s.sungBpm >= 20 && s.sungBpm <= 400 ? { sungBpm: s.sungBpm } : {}),
    })
  }
  if (sung.length) project.sung = sung
  return { ok: true, project, fixed }
}

function checkKey(v: unknown): Key | null {
  if (!isObj(v) || typeof v.root !== 'number' || !Number.isInteger(v.root) || v.root < 0 || v.root > 11) return null
  const scale = SCALES.find(s => s === v.scale)
  return scale ? { root: v.root, scale } : null
}

function checkTarget(v: unknown): Target | null {
  if (!isObj(v) || typeof v.param !== 'string' || v.param.length > 60) return null
  const whole = (x: unknown): x is number => typeof x === 'number' && Number.isInteger(x) && x >= 0
  if (v.of === 'channel' && whole(v.id)) return { of: 'channel', id: v.id, param: v.param }
  if (v.of === 'strip' && whole(v.id)) return { of: 'strip', id: v.id, param: v.param }
  if (v.of === 'slot' && whole(v.strip) && whole(v.slot)) return { of: 'slot', strip: v.strip, slot: v.slot, param: v.param }
  return null
}

function checkWhat(v: unknown, patterns: Set<number>, samples: Map<number, number>, autos: Set<number>, strips: Set<number>): ClipWhat | null {
  if (!isObj(v)) return null
  const fin = (x: unknown, lo: number, hi: number, def: number) => (typeof x === 'number' && Number.isFinite(x) ? clamp(x, lo, hi) : def)
  if (v.kind === 'pattern' && typeof v.pattern === 'number' && patterns.has(v.pattern)) return { kind: 'pattern', pattern: v.pattern }
  if (v.kind === 'automation' && typeof v.automation === 'number' && autos.has(v.automation)) return { kind: 'automation', automation: v.automation }
  if (v.kind === 'audio' && typeof v.sample === 'number' && samples.has(v.sample)) {
    const strip = typeof v.strip === 'number' && strips.has(v.strip) ? v.strip : 0
    // Both are left out when they say nothing: the engine reads a missing key, and writes none for "as the file is".
    const fit = Math.round(fin(v.fit, 0, LIMITS.ticks, 0)), semitones = fin(v.semitones, -24, 24, 0)
    // A sound whose length the file does not say (0) is not measured against it: the engine does that again.
    const tune = checkTune(v.tune, samples.get(v.sample) || undefined)
    return { kind: 'audio', sample: v.sample, gainDb: fin(v.gainDb, -60, 12, 0), strip, fadeIn: Math.round(fin(v.fadeIn, 0, LIMITS.ticks, 0)), fadeOut: Math.round(fin(v.fadeOut, 0, LIMITS.ticks, 0)), ...(fit > 0 ? { fit } : {}), ...(semitones !== 0 ? { semitones } : {}), ...(tune.length ? { tune } : {}) }
  }
  return null
}

/** The most sung notes one recording may carry: twenty minutes of very quick singing. */
export const TUNE_NOTES = 8000
/** A day of sound at 192 kHz: no recording has a frame beyond it, and the engine counts frames in 32 bits. */
const FRAMES = 4_000_000_000
/**
 * The hand-tuned notes of a sound clip. One that makes no sense is dropped and the others stay: no length, a
 * number that is none, a place outside the recording (`frames`, when its length is known), less than half or more
 * than twice as long as it was sung, more than two octaves away, or lying over a note before it. The engine
 * leaves out the same ones (`psola::sane`); a file from anywhere must not make it work for hours. The recording
 * itself is untouched whatever is written here.
 */
export function checkTune(v: unknown, frames?: number): TuneNote[] {
  if (!Array.isArray(v)) return []
  const out: TuneNote[] = []
  const whole = (x: unknown) => (typeof x === 'number' && Number.isFinite(x) && x >= 0 && x <= FRAMES ? Math.round(x) : null)
  const tone = (x: unknown) => (typeof x === 'number' && Number.isFinite(x) && x >= 0 && x <= 127 ? x : null)
  for (const n of v.slice(0, TUNE_NOTES)) {
    if (!isObj(n)) continue
    const s = whole(n.s), e = whole(n.e), at = whole(n.at), len = whole(n.len), was = tone(n.was), pitch = tone(n.pitch)
    if (s === null || e === null || at === null || len === null || was === null || pitch === null || e <= s || len < 1) continue
    const own = e - s
    if (frames !== undefined && (e > frames || at + len > frames)) continue
    if (len * 2 + 2 < own || len > own * 2 + 2 || Math.abs(pitch - was) > 24) continue
    const keep = typeof n.keep === 'number' && Number.isFinite(n.keep) ? clamp(n.keep, 0, 1) : 1
    const gainDb = typeof n.gainDb === 'number' && Number.isFinite(n.gainDb) ? clamp(n.gainDb, -24, 12) : 0
    out.push({ s, e, at, len, was, pitch, ...(keep !== 1 ? { keep } : {}), ...(gainDb !== 0 ? { gainDb } : {}) })
  }
  // Two notes share neither a place in the song nor a piece of the recording: of those that do, the first stays.
  const stays = new Set<TuneNote>()
  let end = 0, sung = 0
  for (const n of [...out].sort((a, b) => a.at - b.at || a.s - b.s)) {
    if (n.at < end || (stays.size > 0 && n.s < sung)) continue
    end = n.at + n.len
    sung = n.e
    stays.add(n)
  }
  return out.filter(n => stays.has(n))
}
