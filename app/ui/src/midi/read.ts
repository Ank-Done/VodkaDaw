// Reads a standard MIDI file (.mid): the way a song comes over from another program, which nearly all of them can write.
// A file from outside is data: every length is held against what is really there, and a file that breaks off in the
// middle gives what it had until then.

export interface MidiNote {
  /** Start and length in ticks of the file. */
  t: number
  d: number
  /** 0 to 127. */
  n: number
  /** 0 to 1. */
  v: number
}
/** The notes of one track on one of the sixteen channels: one instrument. */
export interface MidiLine {
  name: string
  /** 0 to 15. 9 is the drums, whatever the instrument says. */
  channel: number
  /** The number of the instrument in the list of General MIDI, 0 to 127. Null when the file does not say. */
  program: number | null
  /** 0 to 127; 100 is what a file means that says nothing. */
  volume: number
  /** 0 left, 64 middle, 127 right. */
  pan: number
  notes: MidiNote[]
}
export interface MidiSong {
  /** Ticks in a quarter note. */
  ppq: number
  /** The tempo that most of the song has. */
  bpm: number
  /** How many clearly different tempos it has. This program knows one for a song. */
  tempos: number
  /** Quarter notes in a bar, 2 to 7. */
  beatsPerBar: number
  lines: MidiLine[]
}
export type MidiFault = 'notMidi' | 'clock' | 'noNotes'
export class MidiError extends Error {
  constructor(readonly code: MidiFault) { super(code) }
}

/** More notes than this are no song that a person wrote. The rest is left out. */
const MOST_NOTES = 200_000
export const DRUMS = 9

const word = (b: Uint8Array, at: number): string => String.fromCharCode(b[at] ?? 0, b[at + 1] ?? 0, b[at + 2] ?? 0, b[at + 3] ?? 0)

/** The name of a track. Old files write it in the letters of Windows, newer ones in UTF-8. */
function nameOf(data: Uint8Array): string {
  let text: string
  try { text = new TextDecoder('utf-8', { fatal: true }).decode(data) } catch { text = new TextDecoder('windows-1252').decode(data) }
  return text.replace(/[\u0000-\u001f\u007f]+/g, ' ').trim().slice(0, 40)
}

/** Some files wear a coat (`RIFF....RMID`). Where the real one starts inside. */
function start(b: Uint8Array): number {
  if (word(b, 0) !== 'RIFF' || word(b, 8) !== 'RMID') return 0
  const view = new DataView(b.buffer, b.byteOffset, b.byteLength)
  for (let at = 12; at + 8 <= b.length;) {
    if (word(b, at) === 'data') return at + 8
    const size = view.getUint32(at + 4, true)
    at += 8 + size + (size & 1)
  }
  return 0
}

export function readMidi(b: Uint8Array): MidiSong {
  const view = new DataView(b.buffer, b.byteOffset, b.byteLength)
  let at = start(b)
  if (word(b, at) !== 'MThd' || at + 14 > b.length) throw new MidiError('notMidi')
  const ppq = view.getUint16(at + 12)
  // The other kind of clock counts pictures of a film. No music program writes it.
  if (ppq === 0 || ppq & 0x8000) throw new MidiError('clock')
  at += 8 + view.getUint32(at + 4)

  const lines: MidiLine[] = []
  const tempos: { t: number; us: number }[] = []
  let meter: number | null = null
  let count = 0
  /** The first instrument that was named on a channel, for tracks that leave it to another track to say. */
  const named: (number | undefined)[] = []

  for (let track = 0; at + 8 <= b.length && track < 1000; track++) {
    const from = at + 8
    const to = Math.min(b.length, from + view.getUint32(at + 4))
    const mine = word(b, at) === 'MTrk'
    at = from + view.getUint32(at + 4)
    // Pieces of other kinds are passed over, as the standard asks.
    if (mine) readTrack(from, to)
  }

  function readTrack(from: number, to: number): void {
    let p = from
    let now = 0
    let status = 0
    let name = ''
    const here = new Map<number, MidiLine>()
    const line = (channel: number) => {
      let l = here.get(channel)
      if (!l) here.set(channel, (l = { name: '', channel, program: null, volume: 100, pan: 64, notes: [] }))
      return l
    }
    /** Notes that still sound, by channel and key; `up`: the key was let go and only the pedal holds it. */
    const open = new Map<number, { note: MidiNote; up: boolean }>()
    const pedal = new Set<number>()
    const end = (key: number) => { const o = open.get(key); if (o) { o.note.d = Math.max(1, now - o.note.t); open.delete(key) } }
    const endAll = (channel: number, onlyLetGo: boolean) => { for (const [key, o] of open) if (key >> 7 === channel && (!onlyLetGo || o.up)) end(key) }
    /** A number of one to four bytes, seven bits each. -1: the track ends inside it. */
    const long = (): number => {
      let v = 0
      for (let i = 0; i < 4; i++) {
        if (p >= to) return -1
        const x = b[p++]!
        v = (v << 7) | (x & 0x7f)
        if (x < 0x80) return v
      }
      return v
    }

    while (p < to) {
      const wait = long()
      if (wait < 0 || p >= to) break
      now += wait
      let s = b[p]!
      if (s >= 0x80) p++
      else if (status) s = status // the same kind of message again, without saying so
      else break
      if (s === 0xff) {
        const type = b[p++]
        const size = long()
        if (type === undefined || size < 0) break
        const data = b.subarray(p, Math.min(to, p + size))
        p += size
        if (type === 0x2f) break
        if (type === 0x03 && !name) name = nameOf(data)
        else if (type === 0x51 && data.length >= 3) { const us = (data[0]! << 16) | (data[1]! << 8) | data[2]!; if (us > 0) tempos.push({ t: now, us }) }
        else if (type === 0x58 && data.length >= 2 && meter === null) meter = (data[0]! * 4) / 2 ** Math.min(7, data[1]!)
        continue
      }
      if (s === 0xf0 || s === 0xf7) { const size = long(); if (size < 0) break; p += size; continue }
      if (s > 0xf0) break
      status = s
      const kind = s & 0xf0
      const channel = s & 0x0f
      const two = kind !== 0xc0 && kind !== 0xd0
      if (p + (two ? 2 : 1) > to) break
      const x = b[p++]! & 0x7f
      const y = two ? b[p++]! & 0x7f : 0
      const key = (channel << 7) | x
      if (kind === 0x90 && y > 0) {
        end(key) // struck again before it was let go
        if (count++ >= MOST_NOTES) continue
        const note: MidiNote = { t: now, d: 1, n: x, v: y / 127 }
        line(channel).notes.push(note)
        open.set(key, { note, up: false })
      } else if (kind === 0x80 || kind === 0x90) {
        const o = open.get(key)
        if (o && pedal.has(channel)) o.up = true
        else end(key)
      } else if (kind === 0xb0) {
        if (x === 64) { if (y >= 64) pedal.add(channel); else if (pedal.delete(channel)) endAll(channel, true) }
        else if (x === 7 && !line(channel).notes.length) line(channel).volume = y
        else if (x === 10 && !line(channel).notes.length) line(channel).pan = y
        else if (x === 120 || x === 123) endAll(channel, false)
      } else if (kind === 0xc0) {
        named[channel] ??= x
        // A line that changes its instrument on the way keeps the one it began with.
        line(channel).program ??= x
      }
    }
    for (const key of [...open.keys()]) end(key)

    const full = [...here.values()].filter(l => l.notes.length)
    // In a file with one track all instruments share its name, which is the name of the song.
    for (const l of full) lines.push({ ...l, name: full.length === 1 ? name : '' })
  }
  for (const l of lines) l.program ??= named[l.channel] ?? null
  if (!lines.length) throw new MidiError('noNotes')

  const last = lines.reduce((m, l) => l.notes.reduce((k, n) => Math.max(k, n.t + n.d), m), 0)
  const { bpm, many } = tempoOf(tempos, last)
  return { ppq, bpm, tempos: many, beatsPerBar: meter !== null && Number.isInteger(meter) && meter >= 2 && meter <= 7 ? meter : 4, lines }
}

/** The tempo that holds the longest, and how many there are that a listener would tell apart. */
function tempoOf(tempos: { t: number; us: number }[], end: number): { bpm: number; many: number } {
  const sorted = tempos.slice().sort((a, b) => a.t - b.t)
  // Until something is said, a file means 120.
  if (!sorted.length || sorted[0]!.t > 0) sorted.unshift({ t: 0, us: 500_000 })
  const long = new Map<number, number>()
  sorted.forEach((x, i) => {
    const until = Math.min(end, sorted[i + 1]?.t ?? end)
    if (until > x.t) long.set(x.us, (long.get(x.us) ?? 0) + until - x.t)
  })
  const ranked = [...long].sort((a, b) => b[1] - a[1])
  const us = ranked[0]?.[0] ?? sorted[0]!.us
  const many = ranked.filter(([v]) => Math.abs(v / us - 1) > 0.02).length + 1
  return { bpm: Math.round((60_000_000 / us) * 100) / 100, many }
}
