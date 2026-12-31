import { describe, expect, it } from 'vitest'
import { en } from './en'
import { es } from './es'
import { type Key, tr } from './index'

describe('the words', () => {
  it('count in singular and plural, in both languages', () => {
    expect(tr('en', 'steps.bars', { n: 1 })).toBe('1 bar')
    expect(tr('en', 'steps.bars', { n: 2 })).toBe('2 bars')
    expect(tr('es', 'steps.bars', { n: 1 })).toBe('1 compás')
    expect(tr('es', 'steps.bars', { n: 4 })).toBe('4 compases')
    expect(tr('es', 'status.voices', { n: 0 })).toBe('0 voces')
  })
  it('have the same values to fill in, in both languages', () => {
    const holes = (s: string) => [...new Set(s.match(/\{\w+\}/g) ?? [])].sort().join()
    const odd = (Object.keys(en) as Key[]).filter(k => holes(en[k]) !== holes(es[k]) || en[k].includes(' | ') !== es[k].includes(' | '))
    expect(odd).toEqual([])
  })
  it('leave no Spanish word empty or simply English where the English is a sentence', () => {
    const same = (Object.keys(en) as Key[]).filter(k => !es[k].trim() || (es[k] === en[k] && en[k].split(' ').length > 3))
    expect(same).toEqual([])
  })
})
