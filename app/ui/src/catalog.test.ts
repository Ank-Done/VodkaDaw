import { readFileSync, readdirSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { kitOf, readCatalog, shelvesOf, soundFits, soundsLike, soundsOf } from './catalog'
import raw from './dev/catalog.json'
import { en } from './i18n/en'
import { es } from './i18n/es'

// The catalog of the stand-in is written by the engine. These say when it is behind the preset files, and when a
// preset wears a tag the browser has no words for.
describe('the catalog the screens are built against', () => {
  const catalog = readCatalog(raw)
  const files = readdirSync('../../presets').filter(f => f.endsWith('.json') && f !== 'groups.json')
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
  it('puts every sound on a shelf, and no list of a menu is longer than a window shows', () => {
    const shelves = shelvesOf(catalog)
    expect(shelves.length).toBeGreaterThanOrEqual(12)
    const ids = new Set(catalog.groups.map(g => g.id))
    expect(catalog.presets.filter(p => !ids.has(p.group)).map(p => p.id)).toEqual([])
    const lists = shelves.flatMap(s => [s.group, ...s.inside]).map(g => [g.id, soundsOf(catalog, g.id).filter(p => !kitOf(p)).length] as const)
    expect(lists.filter(([, n]) => n > 22)).toEqual([])
    expect(soundsOf(catalog, 'drums.kicks').filter(p => !kitOf(p)).length).toBeGreaterThanOrEqual(20)
  })
  it('finds sounds by their shelf and their name in both languages', () => {
    const found = (word: string) => catalog.presets.filter(p => soundFits(catalog, p, word))
    expect(found('bombo').length).toBe(found('kick').length)
    expect(found('bombo').every(p => p.group === 'drums.kicks' || /kick|bombo/i.test(`${p.name.es} ${p.name.en} ${p.tags.join(' ')}`))).toBe(true)
    expect(found('tarola').length).toBeGreaterThanOrEqual(18)
    expect(found('batería').length).toBeGreaterThan(100)
    expect(found('zzqx')).toEqual([])
    expect(found('bajo 808').every(p => p.group.startsWith('bass'))).toBe(true)
  })
  it('offers a channel the sounds of its shelf, whatever instrument makes them', () => {
    const kick = catalog.presets.find(p => p.group === 'drums.kicks' && !kitOf(p))!
    const like = soundsLike(catalog, { kind: kick.kind, preset: kick.id })
    expect(like.every(p => p.group === 'drums.kicks' && !kitOf(p))).toBe(true)
    const bass = soundsLike(catalog, { kind: 'synth', preset: 'bass.sub-calido' })
    expect(new Set(bass.map(p => p.kind)).size).toBeGreaterThan(1)
    // A piece of a kit keeps the pieces of its own kit and not those of the others.
    const piece = catalog.presets.find(p => kitOf(p) === 'kit:rock' && p.group === 'drums.kicks')!
    const beside = soundsLike(catalog, { kind: piece.kind, preset: piece.id })
    expect(beside.some(p => p.id === piece.id)).toBe(true)
    expect(beside.some(p => kitOf(p) && kitOf(p) !== 'kit:rock')).toBe(false)
    // A sound that is not in the catalog any more falls back to its instrument.
    expect(soundsLike(catalog, { kind: 'organ', preset: 'gone' }).every(p => p.kind === 'organ')).toBe(true)
  })
  it('reads a recorded instrument with its pack and its credit', () => {
    const withPack = readCatalog({ ...raw, presets: [...raw.presets, { id: 'pack.violin', kind: 'multi', name: { es: 'Violín', en: 'Violin' }, tags: ['violin'], params: {}, group: 'strings', pack: 'violin', credit: 'Somebody · CC0-1.0' }] })
    const violin = withPack.presets.find(p => p.id === 'pack.violin')!
    expect([violin.pack, violin.credit, violin.group]).toEqual(['violin', 'Somebody · CC0-1.0', 'strings'])
    expect(soundFits(withPack, violin, 'cuerdas violin')).toBe(true)
    expect(soundsLike(withPack, { kind: 'multi', preset: 'pack.violin' }).some(p => p.kind !== 'multi')).toBe(true)
  })
})
