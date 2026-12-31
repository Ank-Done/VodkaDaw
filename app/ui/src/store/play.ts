// Where the play line stands inside a pattern, and notes played by hand: the typing keys, a MIDI keyboard, a click
// on the piano's keys. While recording, what is played goes into the open pattern.
import { bridge } from '../bridge'
import { PPQ, type Project, type Ticks, patternOf, partOf } from '../model'
import { t } from '../i18n'
import { setPart } from './actions/notes'
import { edit, project } from './doc'
import { live } from './live'
import { snapTicks, ui } from './ui'

/** The place of the play line inside a pattern, or null when that pattern is not sounding now. */
export function patternPlayhead(p: Project, pattern: number, mode: 'pattern' | 'song', open: number, at: Ticks): Ticks | null {
  const pat = patternOf(p, pattern)
  if (!pat || pat.len <= 0) return null
  if (mode === 'pattern') return pattern === open ? ((at % pat.len) + pat.len) % pat.len : null
  for (const c of p.playlist.clips) {
    if (c.what.kind === 'pattern' && c.what.pattern === pattern && !c.mute && at >= c.at && at < c.at + c.len) return (at - c.at + c.from) % pat.len
  }
  return null
}

/** A note played this close before the end of a count-in was meant for beat one: half a beat. */
export const EARLY: Ticks = PPQ / 2
/**
 * Where a note that goes down now is recorded: at the play line while the music plays; at the place where the
 * music is about to start when the count-in is in its last eighth; nowhere before that.
 */
export function recordFrom(playing: boolean, count: number, head: Ticks | null): Ticks | null {
  return playing || (count > 0 && count <= EARLY) ? head : null
}

const held = new Map<string, { channel: number; note: number; from: Ticks | null; pattern: number }>()

/** A note goes down. `key` names the finger: the same key lets go of it later. */
export function noteOn(key: string, channel: number, note: number, velocity = 0.8): void {
  if (held.has(key) || note < 0 || note > 127) return
  const s = ui()
  const from = s.recording ? recordFrom(live.playing, live.count ?? 0, patternPlayhead(project(), s.pattern, s.mode, s.pattern, live.at)) : null
  held.set(key, { channel, note, from, pattern: s.pattern })
  bridge().note(channel, note, velocity)
}
export function noteOff(key: string): void {
  const h = held.get(key)
  if (!h) return
  held.delete(key)
  bridge().note(h.channel, h.note, 0)
  if (h.from === null) return
  // Recorded: the note lands on the grid where it began and lasts as long as the key was down.
  const p = project()
  const pat = patternOf(p, h.pattern)
  if (!pat) return
  const grid = snapTicks(ui().snap, p)
  const now = patternPlayhead(p, h.pattern, ui().mode, h.pattern, live.at) ?? h.from
  const start = (Math.round(h.from / grid) * grid) % pat.len
  const length = Math.max(grid, Math.round((((now - h.from) % pat.len) + pat.len) % pat.len / grid) * grid)
  edit(t('undo.record'), q => setPart(q, h.pattern, h.channel, [...partOf(patternOf(q, h.pattern), h.channel), { t: start, d: Math.min(length, pat.len - start), n: h.note, v: 0.8 }]), 'record')
}
export function allNotesOff(): void { for (const key of [...held.keys()]) noteOff(key) }

/** A short note, for a click that should be heard: a placed note, a step, a preset in the browser. */
export function ping(channel: number, note: number, velocity = 0.8, ms = 180): void {
  const key = `ping:${channel}:${note}:${Math.random()}`
  bridge().note(channel, note, velocity)
  held.set(key, { channel, note, from: null, pattern: 0 })
  setTimeout(() => noteOff(key), ms)
}
