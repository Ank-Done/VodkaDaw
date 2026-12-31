// What can be done to a sung line, as changes of the project: every one of them can be undone like any other.
import { type Clip, type Project, type Sample, type Sung, type SungNote, type Ticks, PPQ, STEP, nextId, partOf, patternOf } from '../../model'
import { addClip, freeLane } from '../../store/actions/playlist'
import { addSample } from '../../store/actions/samples'

/** Where the voice we offer sounds best, in MIDI numbers (C3 to G5 as most programs name them). */
export const BEST: readonly [number, number] = [48, 79]

export const linesOf = (p: Project): readonly Sung[] => p.sung ?? NONE
const NONE: readonly Sung[] = Object.freeze([])
export const lineOf = (p: Project, id: number): Sung | undefined => p.sung?.find(l => l.id === id)

export function addLine(p: Project, name: string, at: Ticks = 0): Project {
  const line: Sung = { id: nextId(linesOf(p)), name, lang: linesOf(p).at(-1)?.lang ?? 'es', voice: linesOf(p).at(-1)?.voice ?? '', at, words: '', notes: [], breath: 0, power: 0, vibrato: 0 }
  return { ...p, sung: [...linesOf(p), line] }
}

export function setLine(p: Project, id: number, change: (line: Sung) => Sung): Project {
  const line = lineOf(p, id)
  if (!line) return p
  const next = change(line)
  return next === line ? p : { ...p, sung: linesOf(p).map(l => (l === line ? next : l)) }
}

/** The line goes; the clip it was sung into stays in the song as the sound it is. */
export function removeLine(p: Project, id: number): Project {
  const rest = linesOf(p).filter(l => l.id !== id)
  if (rest.length === linesOf(p).length) return p
  const { sung: _, ...without } = p
  return rest.length ? { ...p, sung: rest } : without
}

/** One voice: in time order, and a note ends where the next one starts. `keep` wins where two start together. */
export function oneVoice(notes: readonly SungNote[], keep?: SungNote): SungNote[] {
  const sorted = notes.filter(n => n.d > 0).sort((a, b) => a.t - b.t || (a === keep ? 1 : b === keep ? -1 : 0))
  const out: SungNote[] = []
  for (const n of sorted) {
    const last = out[out.length - 1]
    if (last && last.t === n.t) { out[out.length - 1] = n; continue }
    if (last && last.t + last.d > n.t) out[out.length - 1] = { ...last, d: n.t - last.t }
    out.push(n)
  }
  return out
}

/** Puts a note down, or changes the one at `index`. Gives the notes and where the note is now. */
export function putNote(notes: readonly SungNote[], note: SungNote, index = -1): { notes: SungNote[]; index: number } {
  const fresh = { ...note, t: Math.max(0, Math.round(note.t)), d: Math.max(STEP / 4, Math.round(note.d)), n: Math.min(108, Math.max(24, Math.round(note.n))) }
  const all = oneVoice(notes.map((n, i) => (i === index ? fresh : n)).concat(index < 0 ? [fresh] : []), fresh)
  return { notes: all, index: all.indexOf(fresh) }
}

/**
 * The notes of one channel in a pattern, as a line for one voice: of a chord the top note sings. Words stay on
 * their place in the row. Notes far from where the voice sounds well are moved by whole octaves; `shift` says how many.
 */
export function fromPattern(p: Project, pattern: number, channel: number, words: readonly SungNote[] = []): { notes: SungNote[]; shift: number } {
  const part = partOf(patternOf(p, pattern), channel)
  const top = new Map<Ticks, SungNote>()
  for (const n of part) if ((top.get(n.t)?.n ?? -1) < n.n) top.set(n.t, { t: n.t, d: n.d, n: n.n, w: '' })
  const line = oneVoice([...top.values()])
  if (!line.length) return { notes: [], shift: 0 }
  const middle = line.map(n => n.n).sort((a, b) => a - b)[Math.floor(line.length / 2)]!
  const shift = middle < BEST[0] + 4 ? Math.ceil((BEST[0] + 4 - middle) / 12) : middle > BEST[1] - 4 ? -Math.ceil((middle - (BEST[1] - 4)) / 12) : 0
  return { notes: line.map((n, i) => ({ ...n, n: n.n + 12 * shift, w: words[i]?.w ?? '' })), shift }
}

const ticksOf = (ms: number, bpm: number): number => (ms / 60_000) * bpm * PPQ

/** Where a take lies when it is put at a line's start, and how long the whole of it is. */
interface Place { at: Ticks; from: Ticks; len: Ticks; total: Ticks }

/**
 * The sound of a line goes into the song where the line starts. The sound begins before the first note (the voice
 * breathes in), so the clip starts that much earlier when there is room, and skips it when there is none.
 * `bpm` is the tempo the line was sung at: the take is a recording of that tempo, whatever the song has by now.
 *
 * A line that was sung before is known by the sound of its take, never by the number of a clip: numbers are given
 * out again. Every clip that plays that take gets the new one and stays as the person arranged it: place, cut, pitch,
 * lane, level and fades. Only the clip that still lies as we put it goes to where the line is now, and a clip that
 * played to the end of the old take plays to the end of the new one.
 */
export function placeSung(p: Project, id: number, sample: Sample, leadMs: number, bpm: number = p.bpm): Project {
  const line = lineOf(p, id)
  if (!line) return p
  // The breath before a line is one bar of the singing program's score: as long in ticks for every take.
  const lead = Math.round(ticksOf(leadMs, bpm))
  const place = (s: Sample, tempo: number, start: Ticks): Place => {
    const total = Math.ceil(ticksOf((s.frames / Math.max(1, s.rate)) * 1000, tempo))
    const before = Math.min(lead, start)
    return { at: start - before, from: lead - before, len: Math.max(STEP, total - (lead - before)), total }
  }
  const fresh = place(sample, bpm, line.at)
  const was = p.samples.find(s => s.id === line.sample)
  const old = was && place(was, line.sungBpm ?? bpm, line.sungAt ?? line.at)
  const plays = (c: Clip): boolean => !!was && c.what.kind === 'audio' && c.what.sample === was.id
  let q = addSample(p, sample)
  let clip: number | undefined
  if (old && q.playlist.clips.some(plays)) {
    const clips = q.playlist.clips.map(c => {
      if (!plays(c) || c.what.kind !== 'audio') return c
      const what = { ...c.what, sample: sample.id }
      // A sound that is fitted to the tempo is measured in its own way: such a clip is the person's.
      const plain = c.what.fit === undefined
      if (plain && c.at === old.at && c.from === old.from && c.len === old.len) {
        clip ??= c.id
        return { ...c, at: fresh.at, from: fresh.from, len: fresh.len, what }
      }
      const toEnd = plain && fresh.total !== old.total && c.from + c.len === old.total && c.from < fresh.total
      return { ...c, len: toEnd ? Math.max(STEP, fresh.total - c.from) : c.len, what }
    })
    q = { ...q, playlist: { ...q.playlist, clips } }
    clip ??= (clips.find(c => c.id === line.clip && c.what.kind === 'audio' && c.what.sample === sample.id) ?? clips.find(c => c.what.kind === 'audio' && c.what.sample === sample.id))?.id
  } else {
    clip = nextId(q.playlist.clips)
    q = addClip(q, { lane: freeLane(q, fresh.at, fresh.len), at: fresh.at, len: fresh.len, from: fresh.from, what: { kind: 'audio', sample: sample.id, gainDb: 0, strip: 0, fadeIn: 0, fadeOut: 0 } })
  }
  // The take before is of no use to anybody once nothing plays it: the file would only grow.
  if (was && was.id !== sample.id) {
    const used = q.playlist.clips.some(c => c.what.kind === 'audio' && c.what.sample === was.id) || q.channels.some(c => c.instrument.sample === was.id)
    if (!used) q = { ...q, samples: q.samples.filter(s => s.id !== was.id) }
  }
  return setLine(q, id, ({ clip: _clip, ...l }) => ({ ...l, ...(clip !== undefined ? { clip } : {}), sample: sample.id, sungBpm: bpm, sungAt: line.at }))
}

/** The clips that play the line's last take: its voice in the song. */
export const takesOf = (p: Project, line: Sung): Clip[] => (line.sample === undefined ? [] : p.playlist.clips.filter(c => c.what.kind === 'audio' && c.what.sample === line.sample))

/** The line was sung at another tempo than the song has now, and its take is still in the song: it no longer fits. */
export const offTempo = (p: Project, line: Sung): boolean => line.sungBpm !== undefined && line.sungBpm !== p.bpm && takesOf(p, line).length > 0

/** Where a line ends, in its own ticks. */
export const lineEnd = (line: Pick<Sung, 'notes'>): Ticks => line.notes.reduce((m, n) => Math.max(m, n.t + n.d), 0)
