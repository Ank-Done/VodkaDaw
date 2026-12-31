import { readFileSync, readdirSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { readCatalog } from './catalog'
import raw from './dev/catalog.json'
import { en } from './i18n/en'
import { es } from './i18n/es'

// The catalog of the stand-in is written by the engine. These say when it is behind the preset files, and when a
// preset wears a tag the browser has no words for.
describe('the catalog the screens are built against', () => {
  const catalog = readCatalog(raw)
  const files = readdirSync('../../presets').filter(f => f.endsWith('.json'))
  const written = files.flatMap(f => JSON.parse(readFileSync(`../../presets/${f}`, 'utf8')) as { id: string; kind: string; tags: string[] }[])
  it('has every preset of presets/*.json and no other', () => {
    expect(written.length).toBeGreaterThan(100)
    const have = new Set(catalog.presets.map(p => p.id))
    expect(written.map(p => p.id).filter(id => !have.has(id))).toEqual([])
    expect(catalog.presets.length).toBe(written.length)
  })
  it('knows the instrument of every preset, and every parameter it sets', () => {
    const odd = catalog.presets.flatMap(p => {
      const unit = catalog.units.find(u => u.kind === p.kind)
      if (!unit) return [`${p.id}: no ${p.kind}`]
      return Object.keys(p.params).filter(k => !unit.params.some(x => x.id === k)).map(k => `${p.id}: ${k}`)
    })
    expect(odd).toEqual([])
  })
  it('has words in both languages for every tag a preset carries', () => {
    const tags = [...new Set([...written, ...catalog.presets].flatMap(p => p.tags))]
    const key = (tag: string) => (tag.startsWith('kit:') ? `kit.${tag.slice(4)}` : `tag.${tag}`)
    expect(tags.filter(tag => !(key(tag) in en) || !(key(tag) in es))).toEqual([])
  })
})
