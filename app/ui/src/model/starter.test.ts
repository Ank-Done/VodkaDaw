import { describe, expect, it } from 'vitest'
import { readCatalog, unitOf } from '../catalog'
import raw from '../dev/catalog.json'
import { checkProject } from './check'
import { starterProject } from './starter'

// The loop of the first start is written by hand, the catalog by the engine. This is where a renamed parameter shows.
describe('the loop of the first start', () => {
  const catalog = readCatalog(raw)
  const p = starterProject('en')
  const used = [
    ...p.channels.map(c => ({ where: c.name, kind: c.instrument.kind, params: c.instrument.params, preset: c.instrument.preset })),
    ...p.mixer.flatMap(s => s.slots.map(x => ({ where: `${s.name} slot`, kind: x.kind, params: x.params, preset: undefined as string | undefined }))),
  ]
  it('uses only units and parameters that the engine has, inside their ranges', () => {
    const wrong: string[] = []
    for (const u of used) {
      const unit = unitOf(catalog, u.kind)
      if (!unit) { wrong.push(`${u.where}: no unit ${u.kind}`); continue }
      for (const [id, v] of Object.entries(u.params)) {
        const info = unit.params.find(x => x.id === id)
        if (!info) wrong.push(`${u.where}: ${u.kind} has no ${id}`)
        else if (v < info.min || v > info.max) wrong.push(`${u.where}: ${id} = ${v} outside ${info.min}..${info.max}`)
      }
      if (u.preset && !catalog.presets.some(x => x.id === u.preset)) wrong.push(`${u.where}: no preset ${u.preset}`)
    }
    expect(wrong).toEqual([])
  })
  it('is a project the checks let through unchanged', () => {
    const r = checkProject(JSON.parse(JSON.stringify(p)))
    expect(r.ok && r.fixed).toBe(0)
  })
})
