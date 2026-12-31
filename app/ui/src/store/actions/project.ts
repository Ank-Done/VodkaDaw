// What belongs to the whole project: name, tempo, bar, swing and key.
import { type Key, type Project, clamp } from '../../model'
import { patch } from './util'

export const setName = (p: Project, name: string): Project => patch(p, { name: name.slice(0, 120) })
export const setBy = (p: Project, by: string): Project => patch(p, { by: by.slice(0, 120) })
/** 40 to 300, kept to two decimals so that tapping and dragging never leave numbers like 119.99999. */
export const setBpm = (p: Project, bpm: number): Project => (Number.isFinite(bpm) ? patch(p, { bpm: Math.round(clamp(bpm, 40, 300) * 100) / 100 }) : p)
export const setSwing = (p: Project, swing: number): Project => patch(p, { swing: clamp(swing, 0, 1) })
export const setBeatsPerBar = (p: Project, n: number): Project => patch(p, { beatsPerBar: clamp(Math.round(n), 2, 7) })
export const setKey = (p: Project, key: Key | null): Project => (p.key?.root === key?.root && p.key?.scale === key?.scale ? p : { ...p, key })
export const setPreviewBar = (p: Project, bar: number): Project => (p.game.previewBar === bar ? p : { ...p, game: { ...p.game, previewBar: Math.max(0, Math.round(bar)) } })
