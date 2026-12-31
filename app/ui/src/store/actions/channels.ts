// Channels: the instruments, one row each in the step view.
import { type Channel, type Instrument, type Project, colorAt, newChannel, nextId } from '../../model'
import { mapWhere, moved, patch, withChannel } from './util'

export interface NewChannel { name: string; kind: string; params?: Record<string, number>; preset?: string; sample?: number; root?: number; color?: string }

export function addChannel(p: Project, c: NewChannel, at = p.channels.length): Project {
  const id = nextId(p.channels)
  const ch = newChannel(id, c.name, c.color ?? colorAt(id - 1), c.kind, c.params ?? {})
  if (c.preset) ch.instrument.preset = c.preset
  if (c.sample !== undefined) ch.instrument.sample = c.sample
  if (c.root !== undefined) ch.root = c.root
  const channels = p.channels.slice()
  channels.splice(at, 0, ch)
  return { ...p, channels }
}

/** Takes the channel away with everything that only it had: its notes, and the automations of its knobs. */
export function removeChannel(p: Project, id: number): Project {
  if (!p.channels.some(c => c.id === id)) return p
  const gone = new Set(p.automations.filter(a => a.target.of === 'channel' && a.target.id === id).map(a => a.id))
  return {
    ...p,
    channels: p.channels.filter(c => c.id !== id),
    patterns: p.patterns.map(x => { if (!(String(id) in x.parts)) return x; const parts = { ...x.parts }; delete parts[String(id)]; return { ...x, parts } }),
    automations: gone.size ? p.automations.filter(a => !gone.has(a.id)) : p.automations,
    playlist: gone.size ? { ...p.playlist, clips: p.playlist.clips.filter(c => !(c.what.kind === 'automation' && gone.has(c.what.automation))) } : p.playlist,
  }
}

export const setChannel = (p: Project, id: number, fields: Partial<Omit<Channel, 'id' | 'instrument'>>): Project => withChannel(p, id, c => patch(c, fields))

/** A new sound for the channel. The notes stay; the knobs start from the preset. */
export function setInstrument(p: Project, id: number, ins: Instrument, name?: string): Project {
  return withChannel(p, id, c => ({ ...c, instrument: ins, name: name ?? c.name }))
}

export function duplicateChannel(p: Project, id: number): Project {
  const i = p.channels.findIndex(c => c.id === id)
  const src = p.channels[i]
  if (!src) return p
  const copyId = nextId(p.channels)
  const channels = p.channels.slice()
  channels.splice(i + 1, 0, { ...src, id: copyId, instrument: { ...src.instrument, params: { ...src.instrument.params } }, solo: false })
  const patterns = p.patterns.map(x => { const part = x.parts[String(id)]; return part ? { ...x, parts: { ...x.parts, [String(copyId)]: part } } : x })
  return { ...p, channels, patterns }
}

export function moveChannel(p: Project, from: number, to: number): Project {
  const channels = moved(p.channels, from, to)
  return channels === p.channels ? p : { ...p, channels }
}

/** Solo is one at a time unless it is added on purpose: a click on another solo moves it there. */
export function soloChannel(p: Project, id: number, add = false): Project {
  const was = p.channels.find(c => c.id === id)?.solo ?? false
  return { ...p, channels: mapWhere(p.channels, () => true, c => patch(c, { solo: c.id === id ? !was : add ? c.solo : false })) }
}

/** What the engine will let through: with a solo anywhere, only the soloed channels sound. */
export const audible = (p: Project, c: Channel): boolean => !c.mute && (c.solo || !p.channels.some(x => x.solo))
