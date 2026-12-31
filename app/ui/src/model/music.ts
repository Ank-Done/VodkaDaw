// Scales, chords and names of notes: what the piano roll needs to know about music.
import type { Key, Scale } from '../model'

export const SCALE_STEPS: Record<Scale, readonly number[]> = {
  major: [0, 2, 4, 5, 7, 9, 11],
  minor: [0, 2, 3, 5, 7, 8, 10],
  harmonicMinor: [0, 2, 3, 5, 7, 8, 11],
  dorian: [0, 2, 3, 5, 7, 9, 10],
  phrygian: [0, 1, 3, 5, 7, 8, 10],
  lydian: [0, 2, 4, 6, 7, 9, 11],
  mixolydian: [0, 2, 4, 5, 7, 9, 10],
  pentatonicMajor: [0, 2, 4, 7, 9],
  pentatonicMinor: [0, 3, 5, 7, 10],
  blues: [0, 3, 5, 6, 7, 10],
}

/** Chords that one click can place, as semitones above the note under the mouse. */
export const CHORDS = {
  none: [0],
  major: [0, 4, 7],
  minor: [0, 3, 7],
  dim: [0, 3, 6],
  aug: [0, 4, 8],
  sus2: [0, 2, 7],
  sus4: [0, 5, 7],
  seven: [0, 4, 7, 10],
  major7: [0, 4, 7, 11],
  minor7: [0, 3, 7, 10],
  add9: [0, 4, 7, 14],
  minor9: [0, 3, 7, 10, 14],
  power: [0, 7, 12],
  octave: [0, 12],
} as const satisfies Record<string, readonly number[]>
export type Chord = keyof typeof CHORDS
export const CHORD_IDS = Object.keys(CHORDS) as Chord[]

const NAMES = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'] as const
export const pitchName = (pc: number): string => NAMES[((pc % 12) + 12) % 12]!
/** 60 is C5 in this program, as in others that count octaves from 0. */
export const noteName = (n: number): string => `${pitchName(n)}${Math.floor(n / 12)}`
export const isBlack = (n: number): boolean => [1, 3, 6, 8, 10].includes(((n % 12) + 12) % 12)

export function inKey(n: number, key: Key | null): boolean {
  if (!key) return true
  return SCALE_STEPS[key.scale].includes((((n - key.root) % 12) + 12) % 12)
}

/** The nearest note of the key, the lower one when two are equally near. */
export function toKey(n: number, key: Key | null): number {
  if (!key || inKey(n, key)) return n
  for (let d = 1; d < 7; d++) {
    if (inKey(n - d, key)) return n - d
    if (inKey(n + d, key)) return n + d
  }
  return n
}

/**
 * The chord that belongs on this note in this key: thirds stacked inside the scale. Outside a seven-note scale there
 * are no such thirds, so the plain chord is given back.
 */
export function chordInKey(n: number, size: 3 | 4, key: Key | null): number[] {
  const fallback = size === 3 ? [0, 4, 7] : [0, 4, 7, 11]
  if (!key) return fallback.map(s => n + s)
  const steps = SCALE_STEPS[key.scale]
  if (steps.length !== 7) return fallback.map(s => n + s)
  const degree = steps.indexOf((((n - key.root) % 12) + 12) % 12)
  if (degree < 0) return fallback.map(s => n + s)
  const out: number[] = []
  for (let i = 0; i < size; i++) {
    const d = degree + i * 2
    out.push(n - steps[degree]! + steps[d % 7]! + 12 * Math.floor(d / 7))
  }
  return out
}

/** Decibels to a factor and back. Below -60 dB counts as silence on the screens. */
export const dbToGain = (db: number): number => (db <= -60 ? 0 : 10 ** (db / 20))
export const gainToDb = (g: number): number => (g <= 0.001 ? -60 : 20 * Math.log10(g))
