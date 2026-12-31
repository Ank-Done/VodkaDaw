// A MIDI file becomes instruments and patterns of this program. The file only names its instruments by number, from a
// list that every program knows (General MIDI); here stands which of our presets comes nearest to each.
import type { Catalog, Lang, PresetInfo } from '../catalog'
import { type Note, type Pattern, type Project, type Ticks, PPQ, STEP, barTicks, newPattern, newStrip, nextId } from '../model'
import { LIMITS } from '../model/check'
import { addChannel } from '../store/actions/channels'
import { addClip, freeLane } from '../store/actions/playlist'
import { NAMED_SOUNDS, byName } from './names'
import { DRUMS, type MidiLine, type MidiSong } from './read'

/** From this number on, this preset. Eight numbers make a family: pianos, bells, organs, guitars, basses, strings, ... */
const SOUNDS: readonly (readonly [number, string])[] = [
  [0, 'keys.piano-sintetico'], [2, 'keys.piano-house'], [3, 'keys.gastadas'], [4, 'keys.piano-electrico'], [5, 'keys.digital'], [6, 'keys.clavecin'], [7, 'keys.clavinet'],
  [8, 'bell.caja-de-musica'], [9, 'bell.glockenspiel'], [10, 'bell.caja-de-musica'], [11, 'bell.vibrafono'], [12, 'bell.marimba'], [13, 'bell.xilofono'], [14, 'bell.tubulares'], [15, 'pluck.cuerda'],
  [16, 'organ.jazz'], [17, 'organ.percusivo'], [18, 'organ.rock'], [19, 'organ.iglesia'], [20, 'organ.suave'], [21, 'keys.lenguetas'], [22, 'lead.pulso'], [23, 'keys.lenguetas'],
  [24, 'pluck.nailon'], [25, 'pluck.cuerda'], [28, 'pluck.corto'], [29, 'lead.sierra'], [30, 'lead.chillon'], [31, 'bell.cristal'],
  [32, 'bass.dedos'], [34, 'bass.punteado'], [35, 'bass.redondo'], [36, 'bass.goma'], [38, 'bass.sierra'], [39, 'bass.fm'],
  [40, 'strings.chelo'], [44, 'strings.tremolo'], [45, 'strings.pizzicato'], [46, 'pluck.arpa'], [47, 'bass.808-largo'],
  [48, 'strings.conjunto'], [49, 'strings.lentas'], [50, 'pad.calido'], [51, 'pad.cinta'], [52, 'choir.ah'], [53, 'choir.oh'], [54, 'choir.aire'], [55, 'stab.orquesta'],
  [56, 'brass.suave'], [57, 'brass.grave'], [59, 'brass.suave'], [61, 'brass.seccion'], [63, 'brass.fm'],
  [64, 'lead.pulso'], [71, 'lead.cuadrado'], [72, 'lead.flauta'], [78, 'lead.silbido'],
  [80, 'lead.cuadrado'], [81, 'lead.sierra'], [82, 'lead.flauta'], [83, 'lead.pulso'], [84, 'lead.chillon'], [85, 'choir.sola'], [86, 'lead.super'],
  [88, 'pad.cristal'], [89, 'pad.calido'], [90, 'pad.pulsante'], [91, 'choir.aire'], [92, 'pad.cinta'], [93, 'pad.fm'], [94, 'pad.cielo'], [95, 'pad.que-se-abre'],
  [96, 'pad.cristal'], [97, 'pad.oscuro'], [98, 'bell.cristal'], [99, 'pad.aire'], [100, 'pluck.brillante'], [101, 'pad.noche'], [102, 'pad.aire'], [103, 'pad.fm'],
  [104, 'pluck.koto'], [105, 'pluck.cuerda'], [106, 'pluck.koto'], [108, 'bell.kalimba'], [109, 'organ.suave'], [110, 'strings.chelo'], [111, 'lead.pulso'],
  [112, 'bell.glockenspiel'], [113, 'kit.latin.cencerro'], [114, 'bell.marimba'], [115, 'kit.latin.clave'], [116, 'kit.latin.conga-baja'], [117, 'drum.tom'], [119, 'fx.subida-de-ruido'], [120, 'fx.viento'], [127, 'fx.impacto'],
]
export const soundOf = (program: number): string => SOUNDS.findLast(([from]) => program >= from)![1]

/** On the drum channel the key says which drum it is. `up`: so many semitones above the drum's own pitch. */
const DRUM_KEYS: readonly (readonly [preset: string, keys: readonly number[], up?: readonly number[]])[] = [
  ['drum.kick', [35, 36]],
  ['drum.snare', [38, 40]],
  ['drum.rim', [37]],
  ['drum.clap', [39]],
  ['drum.closed-hat', [42, 44]],
  ['drum.open-hat', [46]],
  ['drum.tom', [41, 43, 45, 47, 48, 50], [-7, -5, -2, 0, 3, 5]],
  ['drum.crash', [49, 52, 55, 57]],
  ['kit.techno.ride', [51, 53, 59]],
  ['kit.house.shaker', [54]],
  ['drum.cencerro', [56]],
  ['drum.guiro', [58, 73, 74]],
  ['kit.latin.conga-alta', [60, 62, 63, 78, 79]],
  ['kit.latin.conga-baja', [61, 64]],
  ['kit.latin.timbal', [65, 66], [3, 0]],
  ['kit.latin.cencerro', [67, 68], [5, 0]],
  ['kit.latin.maraca', [69, 70]],
  ['kit.latin.clave', [71, 72, 75, 76, 77], [5, 5, 3, 1, 0]],
  ['kit.techno.tick', [80, 81]],
]
/** The drum of a key, and how far above its own pitch. What stands in no list is a rim shot. */
export function drumOf(key: number): { preset: string; up: number } {
  for (const [preset, keys, up] of DRUM_KEYS) { const i = keys.indexOf(key); if (i >= 0) return { preset, up: up?.[i] ?? 0 } }
  return { preset: 'drum.rim', up: 0 }
}
export const EVERY_SOUND: readonly string[] = [...new Set([...SOUNDS.map(s => s[1]), ...DRUM_KEYS.map(d => d[0]), ...NAMED_SOUNDS])]
/** A drum that is played as a bass counts its pitch from the root: on this key it is in tune with everybody else. */
const ROOTS: Record<string, number> = { 'bass.808-largo': 36 }
/** The two hats cut each other off. */
const HATS = ['drum.closed-hat', 'drum.open-hat']

/** Nothing is written in it yet: such a project takes the tempo and the name of what comes in. */
export const isBlank = (p: Project): boolean => !p.playlist.clips.some(c => c.what.kind !== 'pattern') && p.patterns.every(x => Object.values(x.parts).every(n => !n.length))

/** Where the notes go: a pattern that is there already, or patterns of their own on the lanes of the song. */
export type MidiPlace = { on: 'rows'; pattern: number } | { on: 'song'; at: Ticks; lane?: number }
export interface Arranged {
  project: Project
  /** The first new channel, and the pattern to look at. */
  channel: number
  pattern: number
  instruments: number
  bars: number
  /** Notes that found no place: more than this program holds. */
  left: number
}

interface Part { name: string; preset: string; notes: Note[]; volumeDb: number; pan: number; choke: number; root: number }

export function addMidi(p: Project, song: MidiSong, place: MidiPlace, o: { catalog: Catalog; lang: Lang; name: string }): Arranged {
  let q = p
  if (isBlank(p)) {
    q = { ...q, name: p.name || o.name.slice(0, LIMITS.text), bpm: song.bpm, beatsPerBar: song.beatsPerBar }
    // Many instruments at once: nothing may go over the top before anybody has touched the mixer.
    if (!q.mixer[0]!.slots.length) q = { ...q, mixer: q.mixer.map((s, i) => (i ? s : { ...s, slots: [{ kind: 'limiter', params: {}, on: true, mix: 1 }] })) }
  }
  // Outside of what this program can play a tempo is meant twice as fast or half as fast, with the notes to match.
  let scale = PPQ / song.ppq
  while (q.bpm < 40) q = { ...q, bpm: q.bpm * 2 }, scale *= 2
  while (q.bpm > 300) q = { ...q, bpm: q.bpm / 2 }, scale /= 2

  const bar = barTicks(q)
  const preset = (id: string): PresetInfo | undefined => o.catalog.presets.find(x => x.id === id)
  const groups = groupsOf(song.lines, scale, preset, o.lang)
  const bars = Math.floor(lastOf(groups.flatMap(g => g.parts.map(x => x.notes))) / bar) + 1
  // The more play together, the quieter each: the sum stays about where one alone would be.
  const trim = -1.5 * Math.log2(groups.length)

  const firstChannel = nextId(q.channels)
  let firstPattern = place.on === 'rows' ? place.pattern : 0
  let room = LIMITS.channels - q.channels.length
  let left = 0
  let instruments = 0
  let nextLane = place.on === 'song' ? (place.lane ?? 0) : 0
  for (const g of groups) {
    const parts = g.parts.filter(x => room-- > 0 || ((left += x.notes.length), false))
    if (!parts.length) continue
    const hats = parts.some(x => x.choke) ? Math.max(0, ...q.channels.map(c => c.choke)) + 1 : 0
    // On a lane the empty bars before the first note are left out: the clip begins where the music does.
    const from = place.on === 'song' ? Math.floor(Math.min(...parts.map(x => x.notes[0]!.t)) / bar) * bar : 0
    const mine: Pattern['parts'] = {}
    // A strip of the mixer for each instrument, one for all the drums together
    const strip = q.mixer.length < LIMITS.strips ? nextId(q.mixer) : 0
    for (const x of parts) {
      const sound = preset(x.preset)
      q = addChannel(q, { name: x.name, kind: sound?.kind ?? 'synth', params: { ...sound?.params }, preset: sound && x.preset, root: x.root })
      const c = q.channels.at(-1)!
      c.volumeDb = Math.round((x.volumeDb + trim) * 10) / 10
      c.pan = x.pan
      c.strip = strip
      if (x.choke) c.choke = hats
      left += Math.max(0, x.notes.length - LIMITS.notesInPart)
      mine[String(c.id)] = x.notes.slice(0, LIMITS.notesInPart).map(n => ({ ...n, t: n.t - from }))
      instruments++
    }
    if (strip) q = { ...q, mixer: [...q.mixer, newStrip(strip, g.name, q.channels.at(-1)!.color)] }
    const len = (Math.floor(lastOf(Object.values(mine)) / bar) + 1) * bar
    if (place.on === 'rows') {
      q = { ...q, patterns: q.patterns.map(x => (x.id === place.pattern ? { ...x, len: Math.max(x.len, len), parts: { ...x.parts, ...mine } } : x)) }
      continue
    }
    const id = nextId(q.patterns)
    firstPattern ||= id
    q = { ...q, patterns: [...q.patterns, { ...newPattern(id, g.name, q.channels.at(-1)!.color, len), parts: mine }] }
    // Each instrument has a lane of its own, below the one before it
    const lane = freeLane(q, place.at + from, len, nextLane)
    nextLane = lane + 1
    q = addClip(q, { lane, at: place.at + from, len, what: { kind: 'pattern', pattern: id } })
    if (!q.playlist.lanes[lane]!.name) q = { ...q, playlist: { ...q.playlist, lanes: q.playlist.lanes.map((l, k) => (k === lane ? { ...l, name: g.name } : l)) } }
  }
  return { project: q, channel: firstChannel, pattern: firstPattern, instruments, bars, left }
}

/** The number that stands there most often, in a list that is sorted. */
function commonest(sorted: readonly number[]): number {
  let best = sorted[0]!, most = 0
  for (let i = 0; i < sorted.length;) {
    const end = sorted.lastIndexOf(sorted[i]!) + 1
    if (end - i > most) { most = end - i; best = sorted[i]! }
    i = end
  }
  return best
}

/** When the last note begins. */
const lastOf = (parts: readonly (readonly Note[])[]): Ticks => parts.reduce((m, notes) => notes.reduce((k, n) => Math.max(k, n.t), m), 0)

/** Each line is one instrument with a pattern of its own; all drums stand in one pattern, a channel for each drum. */
function groupsOf(lines: readonly MidiLine[], scale: number, preset: (id: string) => PresetInfo | undefined, lang: Lang): { name: string; parts: Part[] }[] {
  const out: { name: string; parts: Part[] }[] = []
  const place = (n: MidiLine['notes'][number], key: number): Note => ({ t: Math.round(n.t * scale), d: Math.max(1, Math.round(n.d * scale)), n: key, v: Math.round(n.v * 1000) / 1000 })
  const byTime = (a: Note, b: Note) => a.t - b.t || a.n - b.n
  // 100 is a file's usual loudness; the way from there is the square law of the MIDI standard.
  const db = (volume: number) => Math.max(-36, Math.min(4, 40 * Math.log10(Math.max(1, volume) / 100)))
  const pan = (v: number) => Math.round(Math.max(-1, Math.min(1, (v - 64) / 63)) * 100) / 100

  const drums = new Map<string, Part>()
  // Where every number is missing or the first of the list, the program that wrote the file did not care: names say more.
  const careless = lines.every(l => l.channel === DRUMS || !l.program)
  for (const [i, l] of lines.entries()) {
    const keys = l.notes.map(n => n.n).sort((a, b) => a - b)
    const middle = keys[keys.length >> 1]!
    const named = l.channel !== DRUMS && careless ? byName(l.name, new Set(keys).size) : null
    if (named?.is === 'drum') {
      // One drum on a track of its own. The key it is mostly struck on is its own pitch, whichever that is.
      const usual = commonest(keys)
      const notes = l.notes.map(n => { const note = place(n, Math.max(0, Math.min(127, 60 + n.n - usual))); return { ...note, d: Math.min(STEP, note.d) } }).sort(byTime)
      drums.set(`${named.preset} ${i}`, { name: l.name, preset: named.preset, notes, volumeDb: db(l.volume), pan: pan(l.pan), choke: HATS.includes(named.preset) ? 1 : 0, root: 60 })
      continue
    }
    if (l.channel !== DRUMS && named?.is !== 'kit') {
      // Nothing is known of it, but it is low: a bass.
      const id = named?.preset ?? (careless && middle < 48 ? 'bass.redondo' : soundOf(l.program ?? 0))
      const name = l.name || preset(id)?.name[lang] || id
      // A bass that was a recorded sound stands octaves too high in the file: there its own pitch lay on the middle key.
      const down = careless && id.startsWith('bass.') && middle > 52 ? 12 * Math.ceil((middle - 47) / 12) : 0
      out.push({ name, parts: [{ name, preset: id, notes: l.notes.map(n => place(n, Math.max(0, n.n - down))).sort(byTime), volumeDb: db(l.volume), pan: pan(l.pan), choke: 0, root: ROOTS[id] ?? middle - down }] })
      continue
    }
    for (const n of l.notes) {
      const { preset: id, up } = drumOf(n.n)
      let part = drums.get(id)
      if (!part) drums.set(id, (part = { name: preset(id)?.name[lang] ?? id, preset: id, notes: [], volumeDb: db(l.volume), pan: 0, choke: HATS.includes(id) ? 1 : 0, root: 60 }))
      // None of these drums heeds how long its note is; one of a step at most shows as a cell in the step view.
      const note = place(n, 60 + up)
      part.notes.push({ ...note, d: Math.min(STEP, note.d) })
    }
  }
  if (drums.size) {
    const order = DRUM_KEYS.map(d => d[0])
    const parts = [...drums.values()].sort((a, b) => order.indexOf(a.preset) - order.indexOf(b.preset))
    for (const x of parts) x.notes.sort(byTime)
    out.unshift({ name: lang === 'es' ? 'Batería' : 'Drums', parts })
  }
  return out
}
