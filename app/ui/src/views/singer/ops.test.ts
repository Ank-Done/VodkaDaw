import { describe, expect, it } from 'vitest'
import { type Project, type Sample, PPQ, emptyProject, newChannel } from '../../model'
import { checkProject } from '../../model/check'
import { addLine, fromPattern, lineOf, offTempo, oneVoice, placeSung, putNote, removeLine, setLine } from './ops'

const BAR = 4 * PPQ
const note = (t: number, d: number, n: number, w = '') => ({ t, d, n, w })
/** A sound of `seconds` as the singing program gives it back. */
const sound = (id: number, seconds: number): Sample => ({ id, name: 'Voz', file: `samples/${id}.flac`, rate: 44_100, channels: 1, frames: Math.round(44_100 * seconds) })

function withLine(at = 2 * BAR): Project {
  const p = setLine(addLine({ ...emptyProject('x'), bpm: 120 }, 'Coro', at), 1, l => ({ ...l, words: 'la luna', notes: [note(0, PPQ, 60, 'la'), note(PPQ, PPQ, 62, 'lu-'), note(2 * PPQ, PPQ, 64, 'na')] }))
  return p
}

describe('a sung line', () => {
  it('is one voice whatever is put on it', () => {
    // A note put into the middle of another cuts it; one put on the start of another takes its place.
    const start = [note(0, 2 * PPQ, 60, 'a'), note(2 * PPQ, PPQ, 62, 'b')]
    const put = putNote(start, note(PPQ, PPQ, 65, 'c'))
    expect(put.notes.map(n => [n.t, n.d, n.w])).toEqual([[0, PPQ, 'a'], [PPQ, PPQ, 'c'], [2 * PPQ, PPQ, 'b']])
    expect(put.index).toBe(1)
    const moved = putNote(put.notes, { ...put.notes[2]!, t: 0 }, 2)
    expect(moved.notes.map(n => n.w)).toEqual(['b', 'c'])
    expect(oneVoice([note(960, 0, 60), note(0, 5000, 60)])).toEqual([note(0, 5000, 60)])
  })

  it('takes the top line of a pattern and brings it to where the voice sounds well', () => {
    let p = emptyProject('x')
    p = { ...p, channels: [newChannel(7, 'Bajo', '#888888', 'synth')] }
    // A bass line an octave below the voice, with a chord on its first beat; the old words stay in their places.
    p = { ...p, patterns: [{ ...p.patterns[0]!, parts: { '7': [{ t: 0, d: PPQ, n: 36, v: 1 }, { t: 0, d: PPQ, n: 43, v: 1 }, { t: PPQ, d: 2 * PPQ, n: 38, v: 1 }, { t: 2 * PPQ, d: PPQ, n: 40, v: 1 }] } }] }
    const got = fromPattern(p, 1, 7, [note(0, 1, 1, 'so'), note(0, 1, 1, 'la')])
    expect(got.shift).toBe(1)
    expect(got.notes).toEqual([note(0, PPQ, 55, 'so'), note(PPQ, PPQ, 50, 'la'), note(2 * PPQ, PPQ, 52, '')])
    expect(fromPattern(p, 1, 99).notes).toEqual([])
  })

  it('goes into the song where it starts, and a second take replaces the first', () => {
    // At 120 a bar lasts two seconds: the sound has one bar of breath before the line, then two seconds of line.
    let p = placeSung(withLine(), 1, sound(5, 4.1), 2000)
    const clip = p.playlist.clips[0]!
    expect(lineOf(p, 1)!.clip).toBe(clip.id)
    expect([clip.at, clip.from, clip.what.kind]).toEqual([BAR, 0, 'audio'])
    expect(clip.at + BAR).toBe(lineOf(p, 1)!.at) // the first note sounds on the line's own start
    expect(clip.len).toBeGreaterThanOrEqual(2 * BAR)
    expect(p.samples.map(s => s.id)).toEqual([5])
    // The take remembers its tempo: when the song's tempo changes, the line says that its clip no longer fits.
    expect([lineOf(p, 1)!.sungBpm, offTempo(p, lineOf(p, 1)!)]).toEqual([120, false])
    expect(offTempo({ ...p, bpm: 90 }, lineOf(p, 1)!)).toBe(true)
    expect(offTempo({ ...p, bpm: 90, playlist: { ...p.playlist, clips: [] } }, lineOf(p, 1)!)).toBe(false)

    // The person turned the clip down and moved it to another lane; the next take keeps both and drops the old sound.
    p = { ...p, playlist: { ...p.playlist, clips: [{ ...clip, lane: 3, what: { ...clip.what, gainDb: -6, fit: 7680 } as typeof clip.what }] } }
    p = placeSung(p, 1, sound(6, 6.1), 2000)
    expect(p.playlist.clips).toHaveLength(1)
    const again = p.playlist.clips[0]!
    expect([again.id, again.lane, again.at]).toEqual([clip.id, 3, BAR])
    expect(again.what).toEqual({ kind: 'audio', sample: 6, gainDb: -6, strip: 0, fadeIn: 0, fadeOut: 0 })
    expect(p.samples.map(s => s.id)).toEqual([6])

    // A line at the very start of the song has no room for the breath before it: the clip skips it.
    const first = placeSung(withLine(0), 1, sound(5, 4.1), 2000).playlist.clips[0]!
    expect([first.at, first.from]).toEqual([0, BAR])
    // A clip the person deleted is not looked for: the line gets a new one.
    const gone = placeSung({ ...p, playlist: { ...p.playlist, clips: [] } }, 1, sound(8, 4.1), 2000)
    expect(gone.playlist.clips).toHaveLength(1)
  })

  it('survives saving and opening, and a project without lines says nothing of them', () => {
    const p = placeSung(withLine(), 1, sound(5, 4.1), 2000)
    const back = checkProject(JSON.parse(JSON.stringify(p)))
    expect(back.ok && back.fixed).toBe(0)
    expect(back.ok && back.project.sung).toEqual(p.sung)
    // What points at nothing or overlaps is dropped; a file of before this feature opens as it was.
    const odd = checkProject({ ...JSON.parse(JSON.stringify(p)), sung: [{ id: 1, lang: 'xx', clip: 999, notes: [note(0, 960, 60, 'a'), note(100, 960, 60, 'b'), 'junk'], breath: 9 }, { id: 1 }, 7] })
    expect(odd.ok && odd.project.sung).toEqual([{ id: 1, name: '', lang: 'es', voice: '', at: 0, words: '', notes: [note(0, 960, 60, 'a')], breath: 1, power: 0, vibrato: 0 }])
    const old = checkProject(JSON.parse(JSON.stringify(emptyProject('old'))))
    expect(old.ok && 'sung' in old.project).toBe(false)
    expect('sung' in removeLine(withLine(), 1)).toBe(false)
  })
})
