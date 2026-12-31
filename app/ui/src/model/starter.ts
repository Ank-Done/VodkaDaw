// The loop that a first start opens: small, finished, and made of plain things, so that every view has something in
// it to look at, to change and to break. Two bars in A minor at 96, drums, a bass and soft chords.
import { type Note, type Project, PPQ, STEP, colorAt, emptyProject, newChannel, newPattern, newStrip } from '../model'
import type { Lang } from '../catalog'

const steps = (list: number[], root = 60, v = 0.8, accents: number[] = []): Note[] => list.map(s => ({ t: s * STEP, d: STEP, n: root, v: accents.includes(s) ? 1 : v }))
const note = (step: number, len: number, n: number, v = 0.8): Note => ({ t: step * STEP, d: len * STEP, n, v })

export function starterProject(lang: Lang): Project {
  const es = lang === 'es'
  const p = emptyProject(es ? 'Mi primera canción' : 'My first song')
  p.bpm = 96
  p.key = { root: 9, scale: 'minor' }
  // The ids of the parameters are those of the catalog; "model" picks the drum.
  const kick = newChannel(1, es ? 'Bombo' : 'Kick', colorAt(0), 'drum', { model: 0 })
  const clap = newChannel(2, es ? 'Palmada' : 'Clap', colorAt(1), 'drum', { model: 3 })
  const hat = newChannel(3, es ? 'Contratiempo cerrado' : 'Closed hat', colorAt(2), 'drum', { model: 5 })
  const open = newChannel(4, es ? 'Contratiempo abierto' : 'Open hat', colorAt(3), 'drum', { model: 6 })
  const bass = newChannel(5, es ? 'Bajo' : 'Bass', colorAt(6), 'synth', { wave1: 2, mix2: 0, sub: 0.6, subOct: 1, filterType: 1, cutoff: 500, reso: 0.2, filterEnv: 2.5, filterDecay: 0.25, decay: 0.3, sustain: 0.5, release: 0.12, mode: 2 })
  const keys = newChannel(6, es ? 'Teclas' : 'Keys', colorAt(8), 'synth', { wave1: 2, wave2: 3, mix2: 0.5, cutoff: 2600, filterEnv: 1.5, filterDecay: 0.5, decay: 0.9, sustain: 0.35, release: 0.5 })
  kick.instrument.preset = 'drum.kick'; clap.instrument.preset = 'drum.clap'; hat.instrument.preset = 'drum.closed-hat'; open.instrument.preset = 'drum.open-hat'
  hat.choke = 1; open.choke = 1
  hat.volumeDb = -6; open.volumeDb = -9; keys.volumeDb = -5; bass.volumeDb = -2
  bass.root = 45
  p.mixer.push(newStrip(1, es ? 'Batería' : 'Drums', colorAt(1)), newStrip(2, es ? 'Bajo' : 'Bass', colorAt(6)), newStrip(3, es ? 'Teclas' : 'Keys', colorAt(8)))
  for (const c of [kick, clap, hat, open]) c.strip = 1
  bass.strip = 2
  keys.strip = 3
  p.mixer[3]!.slots.push({ kind: 'reverb', params: { size: 0.6, decay: 2.2 }, on: true, mix: 0.25 })
  p.mixer[0]!.slots.push({ kind: 'limiter', params: {}, on: true, mix: 1 })
  p.channels = [kick, clap, hat, open, bass, keys]

  const loop = newPattern(1, es ? 'Ritmo' : 'Beat', colorAt(1), 8 * PPQ)
  loop.parts = {
    1: steps([0, 6, 8, 16, 22, 24, 27]),
    2: steps([4, 12, 20, 28]),
    3: steps([0, 2, 4, 6, 8, 10, 12, 16, 18, 20, 22, 24, 26, 28, 30], 60, 0.55, [0, 8, 16, 24]),
    4: steps([14, 31], 60, 0.6),
  }
  const music = newPattern(2, es ? 'Armonía' : 'Harmony', colorAt(8), 8 * PPQ)
  music.parts = {
    // A minor, then F: the bass walks under the chords.
    5: [note(0, 3, 45), note(3, 1, 45, 0.6), note(6, 2, 45), note(10, 2, 52, 0.7), note(12, 3, 48), note(16, 3, 41), note(19, 1, 41, 0.6), note(22, 2, 41), note(26, 2, 48, 0.7), note(28, 3, 43)],
    6: [note(0, 14, 57, 0.7), note(0, 14, 60, 0.65), note(0, 14, 64, 0.7), note(16, 14, 57, 0.7), note(16, 14, 60, 0.65), note(16, 14, 65, 0.7)],
  }
  p.patterns = [loop, music]
  p.playlist.lanes[0] = { name: es ? 'Ritmo' : 'Beat', mute: false }
  p.playlist.lanes[1] = { name: es ? 'Armonía' : 'Harmony', mute: false }
  p.playlist.clips = [
    { id: 1, lane: 1, at: 0, len: 32 * PPQ, from: 0, mute: false, what: { kind: 'pattern', pattern: 2 } },
    { id: 2, lane: 0, at: 8 * PPQ, len: 24 * PPQ, from: 0, mute: false, what: { kind: 'pattern', pattern: 1 } },
  ]
  p.markers = [{ at: 0, name: 'Intro' }, { at: 8 * PPQ, name: es ? 'Entra el ritmo' : 'Beat comes in' }]
  return p
}
