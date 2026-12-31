import { describe, expect, it } from 'vitest'
import { dropTick, kindOf, planDrop } from './drops'

describe('files dropped on the window', () => {
  it('knows a sound and a project by the ending of the name, in any case', () => {
    expect(kindOf('Bombo 1.WAV')).toBe('sound')
    expect(kindOf('C:\\música\\güiro.ogg')).toBe('sound')
    expect(kindOf('canción.vodka')).toBe('project')
    expect(kindOf('Melodía.MID')).toBe('midi')
    expect(kindOf('notes.txt')).toBe('other')
    expect(kindOf('wav')).toBe('other')
  })
  it('puts sounds where they were dropped and counts what is no sound', () => {
    expect(planDrop(['a.wav', 'b.txt', 'c.mp3'], true)).toEqual({ do: 'take', sounds: [0, 2], midis: [], skipped: 1 })
  })
  it('says where to drop sounds when they land somewhere else', () => {
    expect(planDrop(['a.wav'], false)).toEqual({ do: 'say', what: 'drop.where' })
    expect(planDrop(['a.wav', 'song.mid'], false)).toEqual({ do: 'say', what: 'drop.where' })
  })
  it('takes a song in notes wherever it lands: it needs no place', () => {
    expect(planDrop(['song.mid'], false)).toEqual({ do: 'take', sounds: [], midis: [0], skipped: 0 })
    expect(planDrop(['a.wav', 'song.mid', 'b.txt'], true)).toEqual({ do: 'take', sounds: [0], midis: [1], skipped: 1 })
  })
  it('has one clear sentence for a file that is no sound', () => {
    expect(planDrop(['letter.pdf'], true)).toEqual({ do: 'say', what: 'drop.notSound' })
    expect(planDrop([], true)).toEqual({ do: 'say', what: 'drop.notSound' })
  })
  it('opens one project wherever it lands, and never one among other files', () => {
    expect(planDrop(['song.vodka'], false)).toEqual({ do: 'open', file: 0 })
    expect(planDrop(['song.vodka', 'a.wav'], true)).toEqual({ do: 'say', what: 'drop.oneProject' })
    expect(planDrop(['a.vodka', 'b.vodka'], false)).toEqual({ do: 'say', what: 'drop.oneProject' })
  })
  it('starts a dropped sound on the nearest beat, never before the song', () => {
    expect(dropTick(3840 + 500, 3840)).toBe(3840 + 960)
    expect(dropTick(400, 3840)).toBe(0)
    expect(dropTick(-900, 3840)).toBe(0)
  })
})
