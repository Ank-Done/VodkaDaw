// A target is anything that can be turned: by hand, or by an automation. These two functions are the only places
// that know where each kind of value lives in the project.
import type { Project, Target } from '../../model'
import { type Catalog, type ParamInfo, MIX, PAN, VOLUME, WIDTH, unitOf } from '../../catalog'
import { mapWhere, patch, withChannel, withStrip } from './util'

export function setTarget(p: Project, t: Target, value: number): Project {
  switch (t.of) {
    case 'channel':
      return withChannel(p, t.id, c => {
        if (t.param === 'volumeDb' || t.param === 'pan') return patch(c, { [t.param]: value })
        if (c.instrument.params[t.param] === value) return c
        return { ...c, instrument: { ...c.instrument, params: { ...c.instrument.params, [t.param]: value } } }
      })
    case 'strip':
      return withStrip(p, t.id, s => (t.param === 'volumeDb' || t.param === 'pan' || t.param === 'width' ? patch(s, { [t.param]: value }) : s))
    case 'slot':
      return withStrip(p, t.strip, s => {
        const slots = mapWhere(s.slots, x => x === s.slots[t.slot], x => {
          if (t.param === 'mix') return patch(x, { mix: value })
          return x.params[t.param] === value ? x : { ...x, params: { ...x.params, [t.param]: value } }
        })
        return slots === s.slots ? s : { ...s, slots }
      })
  }
}

/** What the knob is like: its range, curve and name. Undefined when the catalog does not know it. */
export function targetInfo(p: Project, t: Target, catalog: Catalog): ParamInfo | undefined {
  if (t.param === 'volumeDb') return VOLUME
  if (t.param === 'pan') return PAN
  if (t.of === 'strip') return t.param === 'width' ? WIDTH : undefined
  if (t.of === 'slot' && t.param === 'mix') return MIX
  const kind = t.of === 'channel' ? p.channels.find(c => c.id === t.id)?.instrument.kind : p.mixer.find(s => s.id === t.strip)?.slots[t.slot]?.kind
  return kind ? unitOf(catalog, kind)?.params.find(x => x.id === t.param) : undefined
}

/** The value as it stands now. What the project does not name has the default of the catalog. */
export function getTarget(p: Project, t: Target, catalog: Catalog): number {
  const def = () => targetInfo(p, t, catalog)?.default ?? 0
  switch (t.of) {
    case 'channel': {
      const c = p.channels.find(x => x.id === t.id)
      if (!c) return def()
      return t.param === 'volumeDb' ? c.volumeDb : t.param === 'pan' ? c.pan : c.instrument.params[t.param] ?? def()
    }
    case 'strip': {
      const s = p.mixer.find(x => x.id === t.id)
      if (!s) return def()
      return t.param === 'volumeDb' ? s.volumeDb : t.param === 'pan' ? s.pan : t.param === 'width' ? s.width : def()
    }
    case 'slot': {
      const x = p.mixer.find(s => s.id === t.strip)?.slots[t.slot]
      if (!x) return def()
      return t.param === 'mix' ? x.mix : x.params[t.param] ?? def()
    }
  }
}

export const sameTarget = (a: Target, b: Target): boolean =>
  a.of === b.of && a.param === b.param && (a.of === 'slot' ? b.of === 'slot' && a.strip === b.strip && a.slot === b.slot : b.of !== 'slot' && a.id === b.id)
export const targetKey = (t: Target): string => (t.of === 'slot' ? `slot:${t.strip}:${t.slot}:${t.param}` : `${t.of}:${t.id}:${t.param}`)
