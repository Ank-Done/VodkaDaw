// The mixer: strips, the effects in their places, sends and where each strip plays into.
import { type Project, type Slot, type Strip, type Target, colorAt, newStrip, nextId } from '../../model'
import { mapWhere, moved, patch, withChannel, withStrip } from './util'

export function addStrip(p: Project, name: string, color?: string): Project {
  const id = nextId(p.mixer)
  return { ...p, mixer: [...p.mixer, newStrip(id, name, color ?? colorAt(id + 2))] }
}

/** Takes a strip away. The master stays always. What played into it plays into the master from now on. */
export function removeStrip(p: Project, id: number): Project {
  if (id === 0 || !p.mixer.some(s => s.id === id)) return p
  const gone = new Set(p.automations.filter(a => (a.target.of === 'strip' && a.target.id === id) || (a.target.of === 'slot' && a.target.strip === id)).map(a => a.id))
  return {
    ...p,
    mixer: p.mixer.filter(s => s.id !== id).map(s => ({
      ...s,
      out: s.out === id ? 0 : s.out,
      sends: s.sends.some(x => x.to === id) ? s.sends.filter(x => x.to !== id) : s.sends,
      slots: s.slots.some(x => x.listens === id) ? s.slots.map(x => { if (x.listens !== id) return x; const { listens: _gone, ...rest } = x; return rest }) : s.slots,
    })),
    channels: mapWhere(p.channels, c => c.strip === id, c => ({ ...c, strip: 0 })),
    automations: p.automations.filter(a => !gone.has(a.id)),
    playlist: { ...p.playlist, clips: p.playlist.clips.filter(c => !(c.what.kind === 'automation' && gone.has(c.what.automation)) && !(c.what.kind === 'audio' && c.what.strip === id)) },
  }
}

export const setStrip = (p: Project, id: number, fields: Partial<Omit<Strip, 'id' | 'slots' | 'sends'>>): Project => withStrip(p, id, s => patch(s, fields))

export function soloStrip(p: Project, id: number, add = false): Project {
  const was = p.mixer.find(s => s.id === id)?.solo ?? false
  return { ...p, mixer: mapWhere(p.mixer, () => true, s => patch(s, { solo: s.id === id ? !was : add ? s.solo : false })) }
}

/** A strip of its own for a channel, named and coloured like it. One click from "everything on the master" to a mix. */
export function stripForChannel(p: Project, channel: number): Project {
  const c = p.channels.find(x => x.id === channel)
  if (!c) return p
  const id = nextId(p.mixer)
  return withChannel({ ...p, mixer: [...p.mixer, newStrip(id, c.name, c.color)] }, channel, x => ({ ...x, strip: id }))
}

// Automations point at effects by their place in the strip. When places change, the pointers follow.
function remapSlots(p: Project, strip: number, where: (slot: number) => number | null): Project {
  const gone = new Set<number>()
  const automations = mapWhere(p.automations, a => a.target.of === 'slot' && a.target.strip === strip, a => {
    const t = a.target as Extract<Target, { of: 'slot' }>
    const to = where(t.slot)
    if (to === null) { gone.add(a.id); return a }
    return to === t.slot ? a : { ...a, target: { ...t, slot: to } }
  })
  if (!gone.size) return automations === p.automations ? p : { ...p, automations }
  return { ...p, automations: automations.filter(a => !gone.has(a.id)), playlist: { ...p.playlist, clips: p.playlist.clips.filter(c => !(c.what.kind === 'automation' && gone.has(c.what.automation))) } }
}

export function addSlot(p: Project, strip: number, kind: string, params: Record<string, number> = {}): Project {
  return withStrip(p, strip, s => ({ ...s, slots: [...s.slots, { kind, params, on: true, mix: 1 }] }))
}
export function removeSlot(p: Project, strip: number, slot: number): Project {
  const s = p.mixer.find(x => x.id === strip)
  if (!s || !s.slots[slot]) return p
  const next = withStrip(p, strip, x => ({ ...x, slots: x.slots.filter((_, i) => i !== slot) }))
  return remapSlots(next, strip, i => (i === slot ? null : i > slot ? i - 1 : i))
}
export function moveSlot(p: Project, strip: number, from: number, to: number): Project {
  const s = p.mixer.find(x => x.id === strip)
  if (!s || from === to || !s.slots[from] || to < 0 || to >= s.slots.length) return p
  const order = moved(s.slots.map((_, i) => i), from, to)
  return remapSlots(withStrip(p, strip, x => ({ ...x, slots: moved(x.slots, from, to) })), strip, i => order.indexOf(i))
}
export function setSlot(p: Project, strip: number, slot: number, fields: Partial<Slot>): Project {
  return withStrip(p, strip, s => { const slots = mapWhere(s.slots, x => x === s.slots[slot], x => patch(x, fields)); return slots === s.slots ? s : { ...s, slots } })
}
export function setSlotListens(p: Project, strip: number, slot: number, listens: number | null): Project {
  return withStrip(p, strip, s => ({ ...s, slots: s.slots.map((x, i) => { if (i !== slot) return x; const { listens: _old, ...rest } = x; return listens === null ? rest : { ...rest, listens } }) }))
}

/** A send to another strip. Sending to yourself or twice to the same place is refused. */
export function addSend(p: Project, strip: number, to: number, db = -12): Project {
  return withStrip(p, strip, s => (to === strip || s.sends.some(x => x.to === to) ? s : { ...s, sends: [...s.sends, { to, db }] }))
}
export const setSend = (p: Project, strip: number, to: number, db: number): Project =>
  withStrip(p, strip, s => { const sends = mapWhere(s.sends, x => x.to === to, x => patch(x, { db })); return sends === s.sends ? s : { ...s, sends } })
export const removeSend = (p: Project, strip: number, to: number): Project =>
  withStrip(p, strip, s => (s.sends.some(x => x.to === to) ? { ...s, sends: s.sends.filter(x => x.to !== to) } : s))

/** True when sound from `from` can reach `to` along outputs and sends: such a route must not be closed to a ring. */
export function reaches(p: Project, from: number, to: number, seen = new Set<number>()): boolean {
  if (from === to) return true
  if (seen.has(from)) return false
  seen.add(from)
  const s = p.mixer.find(x => x.id === from)
  if (!s || from === 0) return false
  return reaches(p, s.out, to, seen) || s.sends.some(x => reaches(p, x.to, to, seen))
}
