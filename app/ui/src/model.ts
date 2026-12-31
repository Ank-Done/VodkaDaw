// The project, field by field as in engine/src/model.rs. That file is the contract: a change there is a change here.
// The screens hold one of these as a plain object, never change it in place, and send it whole to the engine.

/** Ticks in a quarter note. A step, which is a sixteenth, has 240. */
export const PPQ = 960
export const STEP = PPQ / 4
export type Ticks = number
/** Values by the id of the parameter. What is missing has the default of the catalog. */
export type Params = Record<string, number>

export interface Project {
  /** Always 1 today. */
  format: number
  name: string
  by: string
  /** 40 to 300. One tempo for the whole project. */
  bpm: number
  /** Quarter notes in a bar, 2 to 7. */
  beatsPerBar: number
  /** 0 to 1: how late every second step comes. */
  swing: number
  /** Only a help for the piano roll. */
  key: Key | null
  channels: Channel[]
  patterns: Pattern[]
  playlist: Playlist
  automations: Automation[]
  /** The first strip is the master. It always exists and has id 0. */
  mixer: Strip[]
  markers: Marker[]
  samples: Sample[]
  game: GameInfo
  /** Lines for the singing voice. Left out when there are none. The engine plays the clip a line was sung into. */
  sung?: Sung[]
}

/** A line to be sung: notes with words on them. A singing program outside turns it into a sound (docs/singer.md). */
export interface Sung {
  id: number
  name: string
  lang: SungLang
  /** The name of the voice's folder in the singing program. Empty: the first one found. */
  voice: string
  /** Where in the song the line starts. */
  at: Ticks
  /** The words as they were typed, before they were spread over the notes. */
  words: string
  /** One voice: sorted by t, never two at once. */
  notes: SungNote[]
  /** -1 to 1 each; 0 is the voice as it is. */
  breath: number
  power: number
  vibrato: number
  /** The clip of the playlist this line was last sung into. It counts only while it plays `sample`: numbers of clips are given out again. */
  clip?: number
  /** The sound of the last take, among `samples`. Every clip that plays it is this line's voice. */
  sample?: number
  /** The tempo of the song when that was done. The clip is a recording: at another tempo it no longer fits. */
  sungBpm?: number
  /** Where the line started then, to tell the clip that still lies as it was put from one the person arranged. */
  sungAt?: Ticks
}
/** "es" is Spanish as it is sung in Latin America ("c" and "z" like "s"), "es-ES" as in Spain. */
export const SUNG_LANGS = ['es', 'es-ES', 'en', 'ja'] as const
export type SungLang = (typeof SUNG_LANGS)[number]
export interface SungNote {
  t: Ticks
  d: Ticks
  n: number
  /** The syllable. It ends in "-" when its word goes on with the next note; "-" alone holds the syllable before it; empty is sung as "la". */
  w: string
}

export const SCALES = [
  'major', 'minor', 'harmonicMinor', 'dorian', 'phrygian', 'lydian', 'mixolydian', 'pentatonicMajor', 'pentatonicMinor', 'blues',
] as const
export type Scale = (typeof SCALES)[number]
export interface Key {
  /** 0 is C, 11 is B. */
  root: number
  scale: Scale
}

/** One instrument with its place in the mixer. In the step view it is a row. */
export interface Channel {
  id: number
  name: string
  /** "#rrggbb" */
  color: string
  instrument: Instrument
  volumeDb: number
  /** -1 left, 1 right. */
  pan: number
  mute: boolean
  solo: boolean
  /** The id of the mixer strip it plays into. 0 is the master itself. */
  strip: number
  /** The note that a step plays. 60 is C5 here. */
  root: number
  /** Channels of one group (not 0) cut each other off. */
  choke: number
  /** The line that is left out of the recording for the games. */
  hole: boolean
}

export interface Instrument {
  /** The id of an instrument of the catalog. */
  kind: string
  params: Params
  /** The sampler's sound. */
  sample?: number
  /** Which preset it started from, for the display. */
  preset?: string
  /** The pack of recordings a "multi" instrument plays, by its id. */
  pack?: string
}

/** A piece of music for any number of channels. It is as long as `len`, whatever stands in it. */
export interface Pattern {
  id: number
  name: string
  color: string
  len: Ticks
  /** Notes by the id of the channel, sorted by t. JSON keys are text, so the id stands as text. */
  parts: Record<string, Note[]>
}

/** Steps and piano roll show the same notes: a step is a note of one step's length on the channel's root. */
export interface Note {
  t: Ticks
  d: Ticks
  /** MIDI number, 0 to 127. */
  n: number
  /** Velocity, 0 to 1. */
  v: number
  /** Pan, -1 to 1. Left out when 0. */
  p?: number
  /** Glides from the note before it. Left out when false. */
  glide?: boolean
}

export interface Playlist {
  lanes: Lane[]
  clips: Clip[]
}
export interface Lane {
  name: string
  mute: boolean
}
export interface Clip {
  id: number
  /** Index into `lanes`. */
  lane: number
  at: Ticks
  len: Ticks
  /** Where in its content the clip starts. A pattern that is shorter than its clip repeats. */
  from: Ticks
  mute: boolean
  what: ClipWhat
}
export type ClipWhat =
  | { kind: 'pattern'; pattern: number }
  /** Sound from a file. `fit`: the whole sound, once through, is this many ticks long and keeps its pitch, so it
   *  follows the tempo (left out: the file's own length). `semitones`: the pitch, -24 to 24, at the same length
   *  (left out: none). With `fit`, the clip's `from` and `len` are measured in the fitted sound. `tune`: the sung
   *  notes that were moved by hand (left out: none). */
  | { kind: 'audio'; sample: number; gainDb: number; strip: number; fadeIn: Ticks; fadeOut: Ticks; fit?: Ticks; semitones?: number; tune?: TuneNote[] }
  | { kind: 'automation'; automation: number }

/**
 * One sung note of a recording and what was done to it by hand. The recording itself is never changed: the
 * engine works these into the sound when it plays or exports. `s`, `e`: where the note lies in the recording, its
 * first frame and the one after its last. `at`, `len`: where it starts now and how long it is now, in the same
 * frames. `was`, `pitch`: the tone it was sung at and the tone it is to have, as note numbers with a fraction.
 * `keep`: how much of its own movement (vibrato) it keeps, 1 all (left out), 0 a straight line. `gainDb`: louder or
 * softer (left out: as sung).
 */
export interface TuneNote { s: number; e: number; at: number; len: number; was: number; pitch: number; keep?: number; gainDb?: number }

/** A value that moves. It acts where a clip of it lies in the playlist. */
export interface Automation {
  id: number
  name: string
  target: Target
  /** Sorted by t, counted from the start of the clip. */
  points: Point[]
}
export interface Point {
  t: Ticks
  /** 0 to 1 across the range of the parameter, along its curve. */
  v: number
  /** -1 to 1: how the way to the next point is bent. */
  bend: number
}

/** Something that can be turned while the music plays: by hand or by an automation. */
export type Target =
  | { of: 'channel'; id: number; param: string }
  | { of: 'strip'; id: number; param: string }
  | { of: 'slot'; strip: number; slot: number; param: string }

export interface Strip {
  id: number
  name: string
  color: string
  volumeDb: number
  pan: number
  /** 0 is mono, 1 as it is, 2 as wide as it goes. */
  width: number
  mute: boolean
  solo: boolean
  slots: Slot[]
  sends: Send[]
  /** The strip it plays into. The master's own value means nothing. */
  out: number
}
export interface Slot {
  /** The id of an effect of the catalog. */
  kind: string
  params: Params
  on: boolean
  mix: number
  /** The strip that a compressor or a ducker listens to instead of its own sound. */
  listens?: number
}
export interface Send {
  to: number
  db: number
}
export interface Marker {
  at: Ticks
  name: string
}
export interface Sample {
  id: number
  name: string
  /** Path inside the project's file, like "samples/3.flac". */
  file: string
  rate: number
  channels: number
  frames: number
}
export interface GameInfo {
  /** The bar from which the map list plays the song. */
  previewBar: number
}

// ---------------------------------------------------------------------------------------------------------------
// Small things that every view needs.

/** Colours that channels, patterns and strips are given in turn. Equal in weight, so no row shouts. */
export const PALETTE = [
  '#e5736b', '#e59a52', '#d9c24e', '#9fca5a', '#5cc48d', '#4fc3c0', '#58a9e6', '#7b8ff0', '#a882ec', '#d47fd8', '#e77aa8', '#aab2c0',
] as const
export const colorAt = (i: number): string => PALETTE[((i % PALETTE.length) + PALETTE.length) % PALETTE.length]!

export const barTicks = (p: Pick<Project, 'beatsPerBar'>): Ticks => p.beatsPerBar * PPQ
export const clamp = (v: number, lo: number, hi: number): number => (v < lo ? lo : v > hi ? hi : v)
/** One more than the largest id in a list, so ids are never used twice in a project. */
export const nextId = (list: readonly { id: number }[]): number => list.reduce((m, x) => Math.max(m, x.id), 0) + 1

export const channelOf = (p: Project, id: number): Channel | undefined => p.channels.find(c => c.id === id)
export const patternOf = (p: Project, id: number): Pattern | undefined => p.patterns.find(x => x.id === id)
export const stripOf = (p: Project, id: number): Strip | undefined => p.mixer.find(s => s.id === id)
const NONE: readonly Note[] = Object.freeze([])
/** The notes of one channel in one pattern. Never undefined, and the same empty list every time, so React can compare. */
export const partOf = (pat: Pattern | undefined, channel: number): readonly Note[] => pat?.parts[String(channel)] ?? NONE

/** Where the arrangement ends: the end of its last clip. */
export const songEnd = (p: Project): Ticks => p.playlist.clips.reduce((m, c) => Math.max(m, c.at + c.len), 0)

export function newStrip(id: number, name: string, color: string): Strip {
  return { id, name, color, volumeDb: 0, pan: 0, width: 1, mute: false, solo: false, slots: [], sends: [], out: 0 }
}
export function newChannel(id: number, name: string, color: string, kind: string, params: Params = {}): Channel {
  return { id, name, color, instrument: { kind, params }, volumeDb: 0, pan: 0, mute: false, solo: false, strip: 0, root: 60, choke: 0, hole: false }
}
export function newPattern(id: number, name: string, color: string, len: Ticks): Pattern {
  return { id, name, color, len, parts: {} }
}

/** A project with nothing in it but what must always be there: the master and one pattern to write into. */
export function emptyProject(name = ''): Project {
  return {
    format: 1,
    name,
    by: '',
    bpm: 120,
    beatsPerBar: 4,
    swing: 0,
    key: null,
    channels: [],
    patterns: [newPattern(1, '1', colorAt(6), 4 * PPQ)],
    playlist: { lanes: Array.from({ length: 8 }, () => ({ name: '', mute: false })), clips: [] },
    automations: [],
    mixer: [newStrip(0, 'Master', '#aab2c0')],
    markers: [],
    samples: [],
    game: { previewBar: 0 },
  }
}
