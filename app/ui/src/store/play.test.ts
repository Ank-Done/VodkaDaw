import { describe, expect, it } from 'vitest'
import { EARLY, recordFrom } from './play'

describe('where a played note is recorded', () => {
  it('is the play line while the music plays', () => {
    expect(recordFrom(true, 0, 1200)).toBe(1200)
  })
  it('is nowhere while nothing plays and nothing counts', () => {
    expect(recordFrom(false, 0, 0)).toBeNull()
  })
  it('is beat one for a note a little early, in the last eighth of the count', () => {
    expect(recordFrom(false, EARLY, 0)).toBe(0)
    expect(recordFrom(false, 30, 0)).toBe(0)
  })
  it('is nowhere for a note earlier in the count: that was practice', () => {
    expect(recordFrom(false, EARLY + 1, 0)).toBeNull()
    expect(recordFrom(false, 3840, 0)).toBeNull()
  })
  it('is nowhere when no pattern sounds at that place of the song', () => {
    expect(recordFrom(false, 100, null)).toBeNull()
  })
})
