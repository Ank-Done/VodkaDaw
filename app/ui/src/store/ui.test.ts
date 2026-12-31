import { describe, expect, it } from 'vitest'
import { NARROW, inspectorAtStart } from './ui'

describe('the panel on the right at the start', () => {
  it('is open in a window with room, unless the person closed it', () => {
    expect(inspectorAtStart(1366, undefined)).toBe(true)
    expect(inspectorAtStart(1366, true)).toBe(true)
    expect(inspectorAtStart(1366, false)).toBe(false)
  })
  it('is closed in a small window, whatever was kept', () => {
    expect(inspectorAtStart(960, true)).toBe(false)
    expect(inspectorAtStart(NARROW - 1, undefined)).toBe(false)
    expect(inspectorAtStart(NARROW, undefined)).toBe(true)
  })
})
