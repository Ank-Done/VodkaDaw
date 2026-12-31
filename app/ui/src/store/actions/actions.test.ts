import { describe, expect, it } from 'vitest'
import { PPQ, STEP, emptyProject, newStrip, partOf, patternOf } from '../../model'
import { starterProject } from '../../model/starter'
import { EMPTY_CATALOG } from '../../catalog'
import { automate, valueAt } from './automation'
import { addChannel, duplicateChannel, removeChannel, soloChannel } from './channels'
import { addSlot, addSend, moveSlot, reaches, removeSlot, removeStrip, stripForChannel } from './mixer'
import { fillSteps, isStepPart, setPart, setStepVelocity, setSteps, shiftPart } from './notes'
import { duplicatePattern, growPattern, removePattern, setPatternLen } from './patterns'
import { cutClips, moveClips, newIds, placePattern, removeClips, repeatClips, resizeClips, trimClipStart } from './playlist'
import { setBpm } from './project'
import { PITCHES, addAudioClip, fadeChoices, fadeClip, fitChoices, fitClip, gainClip, pitchClip } from './samples'
import { getTarget, setTarget } from './target'

const withDrum = () => addChannel(emptyProject('t'), { name: 'Kick', kind: 'drum' })

describe('steps', () => {
  it('sets and clears cells, and a step is a note on the root', () => {
    const p = setSteps(withDrum(), 1, [{ channel: 1, step: 0 }, { channel: 1, step: 4 }], true)
    expect(partOf(patternOf(p, 1), 1).map(n => [n.t, n.d, n.n])).toEqual([[0, STEP, 60], [4 * STEP, STEP, 60]])
    const q = setSteps(p, 1, [{ channel: 1, step: 0 }], false)
    expect(partOf(patternOf(q, 1), 1).map(n => n.t)).toEqual([4 * STEP])
  })
  it('gives back the same project when nothing changed, so undo gets no empty step', () => {
    const p = setSteps(withDrum(), 1, [{ channel: 1, step: 2 }], true)
    expect(setSteps(p, 1, [{ channel: 1, step: 2 }], true)).toBe(p)
    expect(setSteps(p, 1, [{ channel: 1, step: 9 }], false)).toBe(p)
  })
  it('keeps the velocity of a step that is painted over', () => {
    let p = setSteps(withDrum(), 1, [{ channel: 1, step: 2 }], true)
    p = setStepVelocity(p, 1, 1, 2, 0.3)
    p = setSteps(p, 1, [{ channel: 1, step: 2 }, { channel: 1, step: 3 }], true)
    expect(partOf(patternOf(p, 1), 1).map(n => n.v)).toEqual([0.3, 0.8])
  })
  it('fills every 4th step of the whole pattern and shifts around its end', () => {
    const p = fillSteps(withDrum(), 1, 1, 4)
    expect(partOf(patternOf(p, 1), 1).map(n => n.t / STEP)).toEqual([0, 4, 8, 12])
    const q = shiftPart(p, 1, 1, -1)
    expect(partOf(patternOf(q, 1), 1).map(n => n.t / STEP)).toEqual([3, 7, 11, 15])
  })
  it('knows a part that is more than steps', () => {
    const p = setPart(withDrum(), 1, 1, [{ t: 0, d: PPQ, n: 64, v: 0.8 }])
    expect(isStepPart(partOf(patternOf(p, 1), 1), 60)).toBe(false)
  })
  it('grows the pattern by whole bars when a note reaches past its end', () => {
    const p = setPart(withDrum(), 1, 1, [{ t: 4 * PPQ, d: STEP, n: 60, v: 0.8 }])
    expect(patternOf(p, 1)!.len).toBe(8 * PPQ)
  })
})

describe('channels and patterns', () => {
  it('takes the notes, the automation and its clip along when a channel goes', () => {
    let p = setSteps(withDrum(), 1, [{ channel: 1, step: 0 }], true)
    p = automate(p, { of: 'channel', id: 1, param: 'volumeDb' }, 'Volume', 0.5)
    expect(p.playlist.clips).toHaveLength(1)
    const q = removeChannel(p, 1)
    expect(q.channels).toHaveLength(0)
    expect(patternOf(q, 1)!.parts).toEqual({})
    expect(q.automations).toHaveLength(0)
    expect(q.playlist.clips).toHaveLength(0)
  })
  it('copies the notes of a duplicated channel in every pattern', () => {
    const p = duplicateChannel(setSteps(withDrum(), 1, [{ channel: 1, step: 3 }], true), 1)
    expect(p.channels.map(c => c.id)).toEqual([1, 2])
    expect(partOf(patternOf(p, 1), 2).map(n => n.t)).toEqual([3 * STEP])
  })
  it('solo is one at a time unless added', () => {
    let p = addChannel(withDrum(), { name: 'Snare', kind: 'drum' })
    p = soloChannel(p, 1)
    p = soloChannel(p, 2)
    expect(p.channels.map(c => c.solo)).toEqual([false, true])
    p = soloChannel(p, 1, true)
    expect(p.channels.map(c => c.solo)).toEqual([true, true])
  })
  it('never removes the last pattern, and a removed one takes its clips', () => {
    const one = emptyProject()
    expect(removePattern(one, 1)).toBe(one)
    let p = duplicatePattern(one, 1)
    p = placePattern(p, 2, 0, 0)
    p = removePattern(p, 2)
    expect(p.patterns.map(x => x.id)).toEqual([1])
    expect(p.playlist.clips).toHaveLength(0)
  })
})

describe('playlist', () => {
  const base = () => placePattern(emptyProject(), 1, 0, 0)
  it('paints a clip as long as the pattern and never stacks two', () => {
    const p = base()
    expect(p.playlist.clips[0]).toMatchObject({ lane: 0, at: 0, len: 4 * PPQ, what: { kind: 'pattern', pattern: 1 } })
    expect(placePattern(p, 1, 0, 2 * PPQ)).toBe(p)
    expect(placePattern(p, 1, 0, 4 * PPQ).playlist.clips).toHaveLength(2)
  })
  it('Ctrl+B puts the selection once more on the next bar', () => {
    const p = base()
    const q = repeatClips(p, new Set([1]))
    expect(q.playlist.clips.map(c => c.at)).toEqual([0, 4 * PPQ])
    const copies = newIds(p, q)
    expect([...copies]).toEqual([2])
    expect(repeatClips(q, new Set([1, 2])).playlist.clips.map(c => c.at)).toEqual([0, 4 * PPQ, 8 * PPQ, 12 * PPQ])
  })
  it('cuts a clip in two halves that play on as before', () => {
    const p = cutClips(resizeClips(base(), new Set([1]), 4 * PPQ, PPQ), new Set([1]), 3 * PPQ)
    expect(p.playlist.clips.map(c => [c.at, c.len, c.from])).toEqual([[0, 3 * PPQ, 0], [3 * PPQ, 5 * PPQ, 3 * PPQ]])
  })
  it('moves a group as one and stops it at the left and top edge', () => {
    let p = placePattern(base(), 1, 1, 4 * PPQ)
    p = moveClips(p, new Set([1, 2]), -8 * PPQ, -3)
    expect(p.playlist.clips.map(c => [c.lane, c.at])).toEqual([[0, 0], [1, 4 * PPQ]])
  })
  it('trims the start and keeps the music where it was', () => {
    const p = trimClipStart(base(), 1, PPQ, STEP)
    expect(p.playlist.clips[0]).toMatchObject({ at: PPQ, len: 3 * PPQ, from: PPQ })
  })
  it('removes clips and says nothing changed when none matched', () => {
    const p = base()
    expect(removeClips(p, new Set([9]))).toBe(p)
    expect(removeClips(p, new Set([1])).playlist.clips).toHaveLength(0)
  })
})

describe('mixer', () => {
  const two = () => { const p = emptyProject(); return { ...p, mixer: [...p.mixer, newStrip(1, 'A', '#111111'), newStrip(2, 'B', '#222222')] } }
  it('keeps automations on their effect when slots move or go', () => {
    let p = addSlot(addSlot(addSlot(two(), 1, 'eq'), 1, 'reverb'), 1, 'delay')
    p = automate(p, { of: 'slot', strip: 1, slot: 2, param: 'time' }, 'Time', 0.5)
    p = removeSlot(p, 1, 0)
    expect(p.automations[0]!.target).toMatchObject({ slot: 1 })
    p = moveSlot(p, 1, 1, 0)
    expect(p.automations[0]!.target).toMatchObject({ slot: 0 })
    p = removeSlot(p, 1, 0)
    expect(p.automations).toHaveLength(0)
    expect(p.playlist.clips).toHaveLength(0)
  })
  it('sends what played into a removed strip to the master', () => {
    let p = stripForChannel(withDrum(), 1)
    expect(p.channels[0]!.strip).toBe(1)
    p = removeStrip(p, 1)
    expect(p.channels[0]!.strip).toBe(0)
    expect(removeStrip(p, 0)).toBe(p)
  })
  it('refuses a send to itself and sees a ring coming', () => {
    const p = addSend(addSend(two(), 1, 1), 1, 2)
    expect(p.mixer[1]!.sends).toEqual([{ to: 2, db: -12 }])
    expect(reaches(p, 1, 2)).toBe(true)
    expect(reaches(p, 2, 1)).toBe(false)
  })
})

describe('targets and automation', () => {
  it('reads and writes a knob wherever it lives', () => {
    let p = addSlot(starterProject('en'), 1, 'delay')
    p = setTarget(p, { of: 'channel', id: 5, param: 'cutoff' }, 900)
    p = setTarget(p, { of: 'strip', id: 1, param: 'pan' }, -0.5)
    p = setTarget(p, { of: 'slot', strip: 1, slot: 0, param: 'mix' }, 0.4)
    expect(getTarget(p, { of: 'channel', id: 5, param: 'cutoff' }, EMPTY_CATALOG)).toBe(900)
    expect(getTarget(p, { of: 'strip', id: 1, param: 'pan' }, EMPTY_CATALOG)).toBe(-0.5)
    expect(getTarget(p, { of: 'slot', strip: 1, slot: 0, param: 'mix' }, EMPTY_CATALOG)).toBe(0.4)
    expect(setTarget(p, { of: 'strip', id: 1, param: 'pan' }, -0.5)).toBe(p)
  })
  it('automates a knob once, flat at its value, over the song', () => {
    const p = automate(starterProject('en'), { of: 'channel', id: 5, param: 'cutoff' }, 'Cutoff', 0.4)
    expect(p.automations[0]!.points.map(x => x.v)).toEqual([0.4, 0.4])
    expect(p.playlist.clips.at(-1)).toMatchObject({ at: 0, len: 32 * PPQ, what: { kind: 'automation', automation: 1 } })
    expect(automate(p, { of: 'channel', id: 5, param: 'cutoff' }, 'Cutoff', 0.9)).toBe(p)
  })
  it('reads a line between its points', () => {
    const pts = [{ t: 0, v: 0, bend: 0 }, { t: 100, v: 1, bend: 0 }]
    expect(valueAt(pts, 50)).toBeCloseTo(0.5)
    expect(valueAt(pts, 500)).toBe(1)
    expect(valueAt(pts, -5)).toBe(0)
  })
  it('keeps the tempo inside what the engine plays', () => {
    expect(setBpm(emptyProject(), 999).bpm).toBe(300)
    expect(setBpm(emptyProject(), 128.456).bpm).toBe(128.46)
  })
})

describe('a pattern that is made longer', () => {
  const BAR = 4 * PPQ
  const one = () => {
    let p = withDrum()
    const ch = p.channels[0]!.id
    p = setSteps(p, 1, [{ channel: ch, step: 0 }, { channel: ch, step: 6 }], true)
    return { p, ch }
  }
  const starts = (p: ReturnType<typeof emptyProject>, ch: number) => partOf(patternOf(p, 1), ch).map(n => n.t / STEP)
  it('plays in its new bars what it played before', () => {
    const { p, ch } = one()
    const two = growPattern(p, 1, 2 * BAR)
    expect(patternOf(two, 1)?.len).toBe(2 * BAR)
    expect(starts(two, ch)).toEqual([0, 6, 16, 22])
    expect(starts(growPattern(two, 1, 4 * BAR), ch)).toEqual([0, 6, 16, 22, 32, 38, 48, 54])
    expect(starts(growPattern(p, 1, 4 * BAR), ch)).toEqual([0, 6, 16, 22, 32, 38, 48, 54])
  })
  it('made shorter and longer again, has what it had', () => {
    const { p, ch } = one()
    let two = growPattern(p, 1, 2 * BAR)
    two = setSteps(two, 1, [{ channel: ch, step: 16 }], false)
    two = setSteps(two, 1, [{ channel: ch, step: 30 }], true)
    const back = growPattern(setPatternLen(two, 1, BAR), 1, 2 * BAR)
    expect(starts(back, ch)).toEqual([0, 6, 22, 30])
  })
  it('getting shorter changes no note', () => {
    const { p, ch } = one()
    const two = growPattern(p, 1, 2 * BAR)
    expect(starts(growPattern(two, 1, BAR), ch)).toEqual([0, 6, 16, 22])
  })
})

describe('the pitch, volume and fades of a sound clip', () => {
  const sound = { id: 1, name: 'loop', file: 'samples/1.flac', rate: 48_000, channels: 2, frames: 384_000 }
  // Eight seconds at 120 are four bars
  const withClip = () => addAudioClip(setBpm(emptyProject('t'), 120), sound, 0)
  const what = (p: ReturnType<typeof withClip>, i = 0) => p.playlist.clips[i]!.what as { gainDb: number; fadeIn: number; fadeOut: number; semitones?: number; fit?: number }

  it('moves the pitch and leaves the clip as long as it was', () => {
    const before = withClip(), p = pitchClip(before, 1, -3)
    expect(what(p).semitones).toBe(-3)
    expect(p.playlist.clips[0]).toMatchObject({ at: 0, from: 0, len: before.playlist.clips[0]!.len })
    // The original pitch leaves no key behind, so an old project is written as it was
    expect(Object.keys(what(pitchClip(p, 1, 0)))).not.toContain('semitones')
    expect(pitchClip(before, 1, 0)).toBe(before)
    expect(pitchClip(before, 99, 5)).toBe(before)
  })
  it('keeps the pitch when the sound is fitted, and the fit when the pitch moves', () => {
    expect(what(fitClip(pitchClip(withClip(), 1, 7), 1, 2))).toMatchObject({ semitones: 7, fit: 7680 })
    expect(what(pitchClip(fitClip(withClip(), 1, 2), 1, 7))).toMatchObject({ semitones: 7, fit: 7680 })
  })
  it('offers nothing that the check of a project would change', () => {
    for (const n of PITCHES) expect(Math.abs(n)).toBeLessThanOrEqual(24)
    expect(PITCHES).toContain(0)
  })
  it('sets volume and fades, and offers no fade longer than the clip', () => {
    const p = fadeClip(fadeClip(gainClip(withClip(), 1, -6), 1, 'fadeIn', 960), 1, 'fadeOut', 3840)
    expect(what(p)).toMatchObject({ gainDb: -6, fadeIn: 960, fadeOut: 3840 })
    expect(gainClip(p, 1, -6)).toBe(p)
    expect(fadeClip(p, 1, 'fadeIn', 960)).toBe(p)
    expect(fadeChoices(p, p.playlist.clips[0]!)).toEqual([0, 960, 1920, 3840, 7680, 15360])
    expect(fadeChoices(p, { ...p.playlist.clips[0]!, len: 2000 })).toEqual([0, 960, 1920])
  })
  it('does not fade at a cut: the two halves together sound as the whole did', () => {
    const p = cutClips(fadeClip(fadeClip(withClip(), 1, 'fadeIn', 960), 1, 'fadeOut', 1920), new Set([1]), 7680)
    expect(p.playlist.clips).toHaveLength(2)
    expect(what(p, 0)).toMatchObject({ fadeIn: 960, fadeOut: 0 })
    expect(what(p, 1)).toMatchObject({ fadeIn: 0, fadeOut: 1920 })
  })
})

describe('a sound clip fitted to bars', () => {
  // Two seconds at 96 beats a minute are 3.2 beats: nearest to one bar, though not one.
  const sound = { id: 1, name: 'loop', file: 'samples/1.flac', rate: 48_000, channels: 2, frames: 96_000 }
  const withClip = () => addAudioClip(setBpm(emptyProject('t'), 96), sound, 0)
  const what = (p: ReturnType<typeof withClip>) => p.playlist.clips[0]!.what as { fit?: number }

  it('offers the nearest number of bars first, then others in order', () => {
    expect(fitChoices(withClip(), sound)).toEqual([1, 2, 4])
    expect(fitChoices(setBpm(withClip(), 180), { ...sound, frames: 48_000 * 5 })[0]).toBe(4)
  })
  it('never offers more than the engine stretches', () => {
    const long = { ...sound, frames: 48_000 * 600 }
    for (const n of fitChoices(withClip(), long)) expect(n * 3840).toBeGreaterThanOrEqual((600 * 96 * PPQ) / 60 / 8)
  })
  it('makes the whole sound that long and shows all of it', () => {
    const p = fitClip(withClip(), 1, 2)
    expect(p.playlist.clips[0]).toMatchObject({ from: 0, len: 7680, what: { fit: 7680 } })
    // The length is in ticks now: another tempo leaves it where it is.
    expect(setBpm(p, 140).playlist.clips[0]!.len).toBe(7680)
  })
  it('gives the file its own length back without leaving a key behind', () => {
    const before = withClip()
    const back = fitClip(fitClip(before, 1, 2), 1, null)
    expect(Object.keys(what(back))).not.toContain('fit')
    expect(back.playlist.clips[0]!.len).toBe(before.playlist.clips[0]!.len)
  })
  it('changes nothing when nothing is asked', () => {
    const p = withClip()
    expect(fitClip(p, 1, null)).toBe(p)
    expect(fitClip(p, 99, 2)).toBe(p)
    const fitted = fitClip(p, 1, 2)
    expect(fitClip(fitted, 1, 2)).toBe(fitted)
  })
})
