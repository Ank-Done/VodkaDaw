// The catalog describes every instrument and effect of the engine. The screens draw each knob from it and know no
// parameter by heart. It comes from the engine at start; in a plain browser from dev/catalog.json.
import { clamp } from './model'

export type Lang = 'es' | 'en'
export type Words = Record<Lang, string>

export interface ParamInfo {
  id: string
  name: Words
  group: string
  min: number
  max: number
  default: number
  unit: string
  curve: 'lin' | 'log'
  /** A list to choose from: the value is the index. */
  choices?: Words[]
  /** Whole numbers only: a number of voices, an octave. Choices are always whole. */
  whole?: boolean
}
export interface UnitInfo {
  kind: string
  name: Words
  what: Words
  /** "instrument" or "effect". */
  group: string
  /** For effects: how much of it a new slot mixes in. A reverb at 1 would drown its strip. */
  mix?: number
  params: ParamInfo[]
}
export interface PresetInfo {
  id: string
  kind: string
  name: Words
  tags: string[]
  params: Record<string, number>
}
/** Whether an instrument is set to one note at a time. Only the synth has that choice. */
export const oneNote = (i: { kind: string; params: Record<string, number> }): boolean => i.kind === 'synth' && Math.round(i.params.mode ?? 0) > 0
/** The key on which a sound is judged and starts: middle C, and for a bass the C two octaves below. */
export const homeNote = (p: PresetInfo): number => (p.tags.includes('bass') ? 36 : 60)
export interface Catalog {
  units: UnitInfo[]
  presets: PresetInfo[]
}

type Obj = Record<string, unknown>
const isObj = (v: unknown): v is Obj => typeof v === 'object' && v !== null && !Array.isArray(v)
const words = (v: unknown, fallback: string): Words => {
  if (typeof v === 'string') return { es: v, en: v }
  if (isObj(v)) {
    const en = typeof v.en === 'string' ? v.en : typeof v.es === 'string' ? v.es : fallback
    return { es: typeof v.es === 'string' ? v.es : en, en }
  }
  return { es: fallback, en: fallback }
}
const fin = (v: unknown, def: number): number => (typeof v === 'number' && Number.isFinite(v) ? v : def)

// The engine's catalog is written by another hand and may arrive as { units } or as { instruments, effects }.
// Both are read, and anything odd in it costs one knob, never the whole screen.
const INSTRUMENTS = ['drum', 'synth', 'fm', 'pluck', 'organ', 'choir', 'sampler']
export function readCatalog(raw: unknown): Catalog {
  const src = isObj(raw) ? raw : {}
  const rows: [unknown, string | null][] = [
    ...(Array.isArray(src.units) ? src.units : []).map((u): [unknown, null] => [u, null]),
    ...(Array.isArray(src.instruments) ? src.instruments : []).map((u): [unknown, string] => [u, 'instrument']),
    ...(Array.isArray(src.effects) ? src.effects : []).map((u): [unknown, string] => [u, 'effect']),
  ]
  const units: UnitInfo[] = []
  for (const [u, forced] of rows) {
    if (!isObj(u) || typeof u.kind !== 'string') continue
    const params: ParamInfo[] = []
    for (const p of Array.isArray(u.params) ? u.params : []) {
      if (!isObj(p) || typeof p.id !== 'string') continue
      const min = fin(p.min, 0)
      const max = Math.max(min, fin(p.max, 1))
      const info: ParamInfo = {
        id: p.id, name: words(p.name, p.id), group: typeof p.group === 'string' ? p.group : 'main', min, max,
        default: clamp(fin(p.default, min), min, max), unit: typeof p.unit === 'string' ? p.unit : '',
        // A logarithmic knob cannot start at zero or below.
        curve: p.curve === 'log' && min > 0 ? 'log' : 'lin',
      }
      if (Array.isArray(p.choices) && p.choices.length) info.choices = p.choices.map((c, i) => words(isObj(c) && 'name' in c ? c.name : c, String(i)))
      if (p.whole === true || info.choices) info.whole = true
      params.push(info)
    }
    const given = typeof u.group === 'string' ? u.group : ''
    const group = forced ?? (given === 'instrument' || given === 'effect' ? given : INSTRUMENTS.includes(u.kind) ? 'instrument' : 'effect')
    const mix = typeof u.mix === 'number' && Number.isFinite(u.mix) ? { mix: clamp(u.mix, 0, 1) } : {}
    units.push({ kind: u.kind, name: words(u.name, u.kind), what: words(u.what, ''), group, ...mix, params })
  }
  const presets: PresetInfo[] = []
  for (const p of Array.isArray(src.presets) ? src.presets : []) {
    if (!isObj(p) || typeof p.id !== 'string' || typeof p.kind !== 'string') continue
    const params: Record<string, number> = {}
    if (isObj(p.params)) for (const [k, v] of Object.entries(p.params)) if (typeof v === 'number' && Number.isFinite(v)) params[k] = v
    presets.push({ id: p.id, kind: p.kind, name: words(p.name, p.id), tags: Array.isArray(p.tags) ? p.tags.filter((t): t is string => typeof t === 'string') : [], params })
  }
  return { units, presets }
}

export const EMPTY_CATALOG: Catalog = { units: [], presets: [] }
export const unitOf = (c: Catalog, kind: string): UnitInfo | undefined => c.units.find(u => u.kind === kind)
export const instrumentsOf = (c: Catalog): UnitInfo[] => c.units.filter(u => u.group === 'instrument')
export const effectsOf = (c: Catalog): UnitInfo[] => c.units.filter(u => u.group === 'effect')

/** Where a value stands on its knob, 0 to 1, along the curve of the parameter. */
export function toUnit(p: Pick<ParamInfo, 'min' | 'max' | 'curve'>, value: number): number {
  const v = clamp(value, p.min, p.max)
  if (p.max === p.min) return 0
  if (p.curve === 'log') return Math.log(v / p.min) / Math.log(p.max / p.min)
  return (v - p.min) / (p.max - p.min)
}
/** The value at a place of the knob. Choices land on whole numbers. */
export function fromUnit(p: Pick<ParamInfo, 'min' | 'max' | 'curve' | 'choices' | 'whole'>, unit: number): number {
  const u = clamp(unit, 0, 1)
  const v = p.curve === 'log' ? p.min * (p.max / p.min) ** u : p.min + (p.max - p.min) * u
  return p.choices || p.whole ? Math.round(v) : v
}

/** A value as a person reads it: "440 Hz", "1.2 kHz", "-6.0 dB", "25 ms", or the name of the choice. */
export function showValue(p: Pick<ParamInfo, 'unit' | 'choices' | 'min' | 'max' | 'whole'>, value: number, lang: Lang): string {
  if (p.choices) return p.choices[clamp(Math.round(value), 0, p.choices.length - 1)]?.[lang] ?? String(Math.round(value))
  if (p.whole) return `${Math.round(value)}${p.unit ? ` ${p.unit}` : ''}`
  const digits = (v: number) => { const a = Math.abs(v); return a >= 100 ? 0 : a >= 10 ? 1 : 2 }
  switch (p.unit) {
    case 'Hz': return value >= 1000 ? `${(value / 1000).toFixed(value >= 10_000 ? 1 : 2)} kHz` : `${value.toFixed(value >= 100 ? 0 : 1)} Hz`
    case 's': return value < 1 ? `${(value * 1000).toFixed(value < 0.01 ? 1 : 0)} ms` : `${value.toFixed(2)} s`
    case 'dB': return value <= -60 ? '-∞ dB' : `${value > 0 ? '+' : ''}${value.toFixed(1)} dB`
    case 'st': return `${value > 0 ? '+' : ''}${value.toFixed(Number.isInteger(value) ? 0 : 1)} st`
    case 'ct': return `${value > 0 ? '+' : ''}${Math.round(value)} ct`
    case 'oct': return `${value > 0 ? '+' : ''}${value.toFixed(2)} oct`
    case ':1': return `${value.toFixed(value >= 10 ? 0 : 1)}:1`
    case 'pan': return showPan(value, lang)
    case '%': return `${Math.round(value)} %`
    case '': return p.max - p.min <= 2 ? `${Math.round(value * 100)} %` : value.toFixed(Number.isInteger(value) ? 0 : digits(value))
    default: return `${value.toFixed(digits(value))} ${p.unit}`
  }
}

/** What a person typed into a knob, as a value. "1.2k", "-6", "250 ms", "50%" are all understood. */
export function readValue(p: Pick<ParamInfo, 'unit' | 'min' | 'max' | 'choices' | 'whole'>, typed: string, lang: Lang): number | null {
  const s = typed.trim().toLowerCase().replace(',', '.')
  if (p.choices) {
    const i = p.choices.findIndex(c => c[lang].toLowerCase() === s || c.en.toLowerCase() === s)
    if (i >= 0) return i
  }
  const m = s.match(/^([+-]?\d*\.?\d+)\s*(k|khz|hz|ms|s|db|st|ct|oct|%)?/)
  if (!m) return null
  let v = Number(m[1])
  const unit = m[2]
  if (unit === 'k' || unit === 'khz') v *= 1000
  // Milliseconds are typed into knobs that count seconds; a bare number on such a knob below one second reads as it shows.
  else if (unit === 'ms') v /= 1000
  else if (unit === '%' && p.unit !== '%') v = p.min + (p.max - p.min) * (v / 100)
  // "50" on a knob that runs from 0 to 1 means 50 %.
  else if (!unit && (p.unit === '' || p.unit === 'pan') && !p.choices && p.max - p.min <= 2 && Math.abs(v) > p.max) v = v / 100
  if (!Number.isFinite(v)) return null
  return clamp(p.whole ? Math.round(v) : v, p.min, p.max)
}

// The few things that every channel and strip can do, whatever its instrument. They are no part of the catalog.
export const VOLUME: ParamInfo = { id: 'volumeDb', name: { es: 'Volumen', en: 'Volume' }, group: 'mix', min: -60, max: 12, default: 0, unit: 'dB', curve: 'lin' }
export const PAN: ParamInfo = { id: 'pan', name: { es: 'Paneo', en: 'Pan' }, group: 'mix', min: -1, max: 1, default: 0, unit: 'pan', curve: 'lin' }
export const WIDTH: ParamInfo = { id: 'width', name: { es: 'Anchura', en: 'Width' }, group: 'mix', min: 0, max: 2, default: 1, unit: '', curve: 'lin' }
export const MIX: ParamInfo = { id: 'mix', name: { es: 'Mezcla', en: 'Mix' }, group: 'mix', min: 0, max: 1, default: 1, unit: '', curve: 'lin' }
export const SEND: ParamInfo = { id: 'db', name: { es: 'Envío', en: 'Send' }, group: 'mix', min: -60, max: 6, default: -12, unit: 'dB', curve: 'lin' }
export function showPan(v: number, lang: Lang): string {
  if (Math.abs(v) < 0.005) return lang === 'es' ? 'Centro' : 'Centre'
  const side = v < 0 ? (lang === 'es' ? 'izq' : 'L') : lang === 'es' ? 'der' : 'R'
  return `${Math.round(Math.abs(v) * 100)} ${side}`
}
