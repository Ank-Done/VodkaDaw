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

    // The person turned the clip down and put it on another lane; the next take keeps both and drops the old sound.
    p = { ...p, playlist: { ...p.playlist, clips: [{ ...clip, lane: 3, what: { ...clip.what, gainDb: -6 } as typeof clip.what }] } }
    p = placeSung(p, 1, sound(6, 6.1), 2000)
    expect(p.playlist.clips).toHaveLength(1)
    const again = p.playlist.clips[0]!
    expect([again.id, again.lane, again.at]).toEqual([clip.id, 3, BAR])
    expect(again.what).toEqual({ kind: 'audio', sample: 6, gainDb: -6, strip: 0, fadeIn: 0, fadeOut: 0 })
    expect(again.len).toBeGreaterThan(clip.len) // the longer take is heard to its end
    expect(p.samples.map(s => s.id)).toEqual([6])

    // A line at the very start of the song has no room for the breath before it: the clip skips it.
    const first = placeSung(withLine(0), 1, sound(5, 4.1), 2000).playlist.clips[0]!
    expect([first.at, first.from]).toEqual([0, BAR])
    // A clip the person deleted is not looked for: the line gets a new one.
    const gone = placeSung({ ...p, playlist: { ...p.playlist, clips: [] } }, 1, sound(8, 4.1), 2000)
    expect(gone.playlist.clips).toHaveLength(1)
    expect(gone.samples.map(s => s.id)).toEqual([8])
  })

  it('never takes another sound for its own because the clip has the same number', () => {
    let p = placeSung(withLine(), 1, sound(5, 4.1), 2000)
    const mine = p.playlist.clips[0]!
    // The person deletes the sung clip and drops a drum loop into the song: it gets the number that is free again.
    const loop = sound(77, 8)
    p = { ...p, samples: [...p.samples, loop], playlist: { ...p.playlist, clips: [{ ...mine, lane: 1, at: 0, len: 4 * BAR, what: { kind: 'audio', sample: 77, gainDb: 0, strip: 0, fadeIn: 0, fadeOut: 0 } }] } }
    expect(p.playlist.clips[0]!.id).toBe(lineOf(p, 1)!.clip)
    expect(offTempo({ ...p, bpm: 90 }, lineOf(p, 1)!)).toBe(false) // the loop is not the take
    p = placeSung(p, 1, sound(6, 4.1), 2000)
    const [drums, voice] = p.playlist.clips
    expect([drums!.what.kind === 'audio' && drums!.what.sample, drums!.at, drums!.len]).toEqual([77, 0, 4 * BAR])
    expect([voice!.what.kind === 'audio' && voice!.what.sample, voice!.at]).toEqual([6, BAR])
    expect([lineOf(p, 1)!.clip, lineOf(p, 1)!.sample]).toEqual([voice!.id, 6])
    expect(p.samples.map(s => s.id).sort()).toEqual([6, 77])

    // A file whose line points at a clip that plays something else: the pair is not believed.
    const file = JSON.parse(JSON.stringify(placeSung(withLine(), 1, sound(5, 4.1), 2000))) as Project
    const other = { ...file, samples: [...file.samples, loop], playlist: { ...file.playlist, clips: file.playlist.clips.map(c => ({ ...c, what: { ...c.what, sample: 77 } })) } }
    const back = checkProject(other)
    expect(back.ok && [back.project.sung![0]!.clip, back.project.sung![0]!.sample]).toEqual([undefined, 5])
    // A line that names a clip and no take, or a take that is not in the file, has neither.
    const bare = checkProject({ ...file, sung: [{ ...file.sung![0]!, sample: undefined }, { ...file.sung![0]!, id: 2, sample: 404 }] })
    expect(bare.ok && back.ok && bare.project.sung!.map(l => [l.clip, l.sample, l.sungBpm, l.sungAt])).toEqual([[undefined, undefined, undefined, undefined], [undefined, undefined, undefined, undefined]])
  })

  it('is placed and remembered at the tempo it was sung at', () => {
    // The song went from 120 to 60 while the line was sung: the take is of 120, and the line says that it no longer fits.
    const p = placeSung({ ...withLine(), bpm: 60 }, 1, sound(5, 4.1), 2000, 120)
    const clip = p.playlist.clips[0]!
    expect([clip.at, clip.from, lineOf(p, 1)!.sungBpm]).toEqual([BAR, 0, 120])
    expect(offTempo(p, lineOf(p, 1)!)).toBe(true)
    expect(offTempo({ ...p, bpm: 120 }, lineOf(p, 1)!)).toBe(false)
  })

  it('keeps what the person arranged when the line is sung again', () => {
    let p = placeSung(withLine(), 1, sound(5, 4), 2000)
    const first = p.playlist.clips[0]!
    const what = first.what as Extract<typeof first.what, { kind: 'audio' }>
    // The same take three more times: a cut-out piece lower down the song and three semitones up, the whole take
    // moved to a later bar, and one that starts later but still plays to the end.
    const piece = { ...first, id: 2, lane: 2, at: 9 * BAR, from: BAR + 480, len: 960, mute: true, what: { ...what, gainDb: -6, strip: 2, fadeIn: 100, fadeOut: 200, semitones: 3 } }
    const moved = { ...first, id: 3, lane: 1, at: 20 * BAR }
    const tail = { ...first, id: 4, lane: 4, at: 30 * BAR, from: 2 * BAR, len: first.len - 2 * BAR }
    p = { ...p, playlist: { ...p.playlist, clips: [first, piece, moved, tail] } }

    // The same notes sung again (other words): the same length, so nothing moves and every clip has the new take.
    let q = placeSung(p, 1, sound(6, 4), 2000)
    expect(q.playlist.clips.map(c => ({ ...c, what: { ...c.what, sample: 5 } }))).toEqual(p.playlist.clips)
    expect(q.playlist.clips.every(c => c.what.kind === 'audio' && c.what.sample === 6)).toBe(true)
    expect([q.samples.map(s => s.id), lineOf(q, 1)!.clip]).toEqual([[6], first.id])

    // Longer notes: the clip at the line's place and the ones that played to the end play the new end; the piece is as it was.
    q = placeSung(p, 1, sound(7, 6), 2000)
    const [a, b, c, d] = q.playlist.clips
    expect([a!.at, a!.from, a!.len - first.len]).toEqual([first.at, 0, BAR])
    expect({ ...b!, what: { ...b!.what, sample: 5 } }).toEqual(piece)
    expect([c!.at, c!.lane, c!.len - first.len]).toEqual([20 * BAR, 1, BAR])
    expect([d!.at, d!.from, d!.len - tail.len]).toEqual([30 * BAR, 2 * BAR, BAR])

    // The line moves to another bar: the clip that lay untouched at its place goes with it, the others stay.
    q = placeSung(setLine(p, 1, l => ({ ...l, at: 6 * BAR })), 1, sound(8, 4), 2000)
    expect(q.playlist.clips.map(c => c.at)).toEqual([5 * BAR, 9 * BAR, 20 * BAR, 30 * BAR])
    expect([lineOf(q, 1)!.sungAt, lineOf(q, 1)!.clip]).toEqual([6 * BAR, first.id])
    // And once the person moved that clip themselves, it stays where they put it.
    const own = { ...p, playlist: { ...p.playlist, clips: [{ ...first, at: 3 * BAR }] } }
    expect(placeSung(own, 1, sound(8, 4), 2000).playlist.clips.map(c => [c.at, c.what.kind === 'audio' && c.what.sample])).toEqual([[3 * BAR, 8]])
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
