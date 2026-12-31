import { describe, expect, it } from 'vitest'
import { PPQ } from '../model'
import { checkProject } from './check'
import { starterProject } from './starter'

const copy = () => JSON.parse(JSON.stringify(starterProject('en'))) as ReturnType<typeof starterProject>

describe('a file from outside', () => {
  it('takes a good project as it is', () => {
    const r = checkProject(copy())
    expect(r.ok && r.fixed).toBe(0)
    expect(r.ok && r.project).toEqual(starterProject('en'))
  })
  it('refuses what is no project, and a project from a newer program', () => {
    expect(checkProject('hello')).toEqual({ ok: false, why: 'notAProject' })
    expect(checkProject({ format: 1 })).toMatchObject({ ok: false })
    expect(checkProject({ ...copy(), format: 99 })).toEqual({ ok: false, why: 'newerFormat' })
  })
  it('brings numbers back into range', () => {
    const p = copy()
    p.bpm = 9999
    p.channels[0]!.pan = -7
    const r = checkProject(p)
    expect(r.ok && [r.project.bpm, r.project.channels[0]!.pan]).toEqual([300, -1])
  })
  it('drops what points at nothing', () => {
    const p = copy()
    p.playlist.clips.push({ id: 9, lane: 0, at: 0, len: PPQ, from: 0, mute: false, what: { kind: 'pattern', pattern: 77 } })
    p.channels[0]!.strip = 55
    const r = checkProject(p)
    expect(r.ok && r.project.playlist.clips.some(c => c.id === 9)).toBe(false)
    expect(r.ok && r.project.channels[0]!.strip).toBe(0)
    expect(r.ok && r.fixed).toBeGreaterThan(0)
  })
  it('lets no sample path leave the archive', () => {
    const p = copy()
    p.samples = [{ id: 1, name: 'x', file: '../../secret.wav', rate: 44100, channels: 2, frames: 10 }, { id: 2, name: 'ok', file: 'samples/2.flac', rate: 44100, channels: 2, frames: 10 }]
    const r = checkProject(p)
    expect(r.ok && r.project.samples.map(s => s.id)).toEqual([2])
  })
  it('keeps what a sound clip is fitted to, and leaves out what says nothing', () => {
    const p = copy() as unknown as { samples: unknown[]; playlist: { clips: unknown[] } }
    p.samples = [{ id: 1, name: 'loop', file: 'samples/1.flac', rate: 44100, channels: 2, frames: 88200 }]
    const clip = (id: number, more: object) => ({ id, lane: 9, at: id * 10000, len: 3840, from: 0, mute: false, what: { kind: 'audio', sample: 1, gainDb: 0, strip: 0, fadeIn: 0, fadeOut: 0, ...more } })
    p.playlist.clips = [clip(1, { fit: 7680.4, semitones: -3.5 }), clip(2, { fit: 0, semitones: 0 }), clip(3, { fit: -5, semitones: 99 }), clip(4, { fit: null, semitones: 'x' })]
    const r = checkProject(p)
    expect(r.ok).toBe(true)
    if (!r.ok) return
    const whats = r.project.playlist.clips.map(c => c.what)
    expect(whats[0]).toMatchObject({ fit: 7680, semitones: -3.5 })
    expect(Object.keys(whats[1]!)).not.toContain('fit')
    expect(Object.keys(whats[1]!)).not.toContain('semitones')
    expect(Object.keys(whats[2]!)).not.toContain('fit')
    expect(whats[2]).toMatchObject({ semitones: 24 })
    expect(Object.keys(whats[3]!).sort()).toEqual(['fadeIn', 'fadeOut', 'gainDb', 'kind', 'sample', 'strip'])
  })

  it('always has a master strip first', () => {
    const p = copy()
    p.mixer = p.mixer.filter(s => s.id !== 0)
    const r = checkProject(p)
    expect(r.ok && r.project.mixer[0]!.id).toBe(0)
  })
})
