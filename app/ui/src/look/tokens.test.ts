import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { cssVars } from './tokens'

// A variable the styles ask for and nobody sets is no error to a browser: the thing is just drawn without its colour.
describe('the look', () => {
  it('sets every variable the styles use', () => {
    const have = new Set(Object.keys(cssVars()))
    // Set on the element itself: --c is the colour of the channel or strip at hand, --row-h the height of a step row.
    have.add('--c')
    have.add('--row-h')
    const css = ['src/look/base.css', 'src/app/app.css'].map(f => readFileSync(f, 'utf8')).join('\n')
    const used = [...new Set(css.match(/var\(--[a-zA-Z0-9-]+/g)?.map(x => x.slice(4)) ?? [])]
    expect(used.length).toBeGreaterThan(10)
    expect(used.filter(x => !have.has(x))).toEqual([])
  })
})
