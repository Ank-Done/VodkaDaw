// Sounds from files: into the project, onto the keys of a sampler, or straight into the song as a clip.
import { type Clip, type ClipWhat, type Project, type Sample, type Ticks, PPQ, STEP, barTicks, colorAt } from '../../model'
import { addChannel } from './channels'
import { mapWhere } from './util'
import { addClip, freeLane } from './playlist'

/** The sample joins the project's list. One that is already there (same id) is left alone. */
export const addSample = (p: Project, sample: Sample): Project => (p.samples.some(s => s.id === sample.id) ? p : { ...p, samples: [...p.samples, sample] })

/** A new sampler channel that plays the sound on its keys. */
export function addSamplerChannel(p: Project, sample: Sample): Project {
  return addChannel(addSample(p, sample), { name: sample.name, kind: 'sampler', sample: sample.id, color: colorAt(p.channels.length + 4) })
}

/** How long a sound lasts at the tempo of the project, in whole steps. */
export function sampleTicks(p: Project, sample: Sample): Ticks {
  const beats = (sample.frames / Math.max(1, sample.rate)) * (p.bpm / 60)
  return Math.max(STEP, Math.ceil((beats * PPQ) / STEP) * STEP)
}

/** The sound as a clip in the song: on the lane that was asked for when it has room there, else on the first that has. */
export function addAudioClip(p: Project, sample: Sample, at: Ticks, strip = 0, lane?: number): Project {
  const q = addSample(p, sample)
  const len = sampleTicks(q, sample)
  const free = lane !== undefined && lane >= 0 && freeLane(q, at, len, lane) === lane ? lane : freeLane(q, at, len)
  return addClip(q, { lane: free, at, len, what: { kind: 'audio', sample: sample.id, gainDb: 0, strip, fadeIn: 0, fadeOut: 0 } })
}

/** How far a sound may be stretched or pressed: beyond this the engine holds it, so the menu does not offer it. */
export const FIT_MOST = 8
/**
 * The numbers of bars a sound can be fitted to, the one nearest to its own length first: a loop of 1.9 bars at
 * this tempo is almost surely a loop of 2. After it its half and its double, then the usual lengths.
 */
export function fitChoices(p: Project, sample: Sample): number[] {
  const own = ((sample.frames / Math.max(1, sample.rate)) * p.bpm * PPQ) / 60
  const bar = barTicks(p)
  const near = Math.max(1, Math.round(own / bar))
  const fits = (n: number) => n >= 1 && Number.isInteger(n) && n * bar <= own * FIT_MOST && n * bar >= own / FIT_MOST
  const rest = [...new Set([near / 2, near * 2, 1, 2, 4, 8, 16])].filter(n => n !== near && fits(n)).sort((a, b) => a - b)
  return fits(near) ? [near, ...rest] : rest
}

/**
 * Fits a sound clip to a number of bars: the whole sound, once through, is that long and follows the tempo from
 * then on, and the clip shows all of it. `null` gives it back the length of its file.
 */
export function fitClip(p: Project, id: number, bars: number | null): Project {
  const clips = mapWhere(p.playlist.clips, c => c.id === id && c.what.kind === 'audio', c => {
    if (c.what.kind !== 'audio') return c
    const sample = p.samples.find(s => s.id === (c.what as { sample: number }).sample)
    if (!sample) return c
    const { fit: _, ...plain } = c.what
    if (bars === null) return c.what.fit === undefined ? c : { ...c, from: 0, len: sampleTicks(p, sample), what: plain }
    const fit = Math.round(bars * barTicks(p))
    return fit <= 0 || c.what.fit === fit ? c : { ...c, from: 0, len: fit, what: { ...plain, fit } }
  })
  return clips === p.playlist.clips ? p : { ...p, playlist: { ...p.playlist, clips } }
}

/** What the menu of a sound clip offers: the near semitones, fourth, fifth and octave; volumes in dB; fades in beats and bars. */
export const PITCHES: readonly number[] = [12, 7, 5, 4, 3, 2, 1, 0, -1, -2, -3, -4, -5, -7, -12]
export const CLIP_GAINS: readonly number[] = [6, 3, 0, -3, -6, -9, -12, -18]
/** No fade, one beat, two, a bar, two, four: as many of them as the clip is long. */
export function fadeChoices(p: Project, clip: Clip): Ticks[] {
  const bar = barTicks(p)
  return [...new Set([0, PPQ, 2 * PPQ, bar, 2 * bar, 4 * bar])].filter(n => n <= clip.len)
}

type SoundWhat = Extract<ClipWhat, { kind: 'audio' }>
/** Changes what one clip does with its sound. Where nothing changes, the same project comes back. */
function changeSound(p: Project, id: number, change: (what: SoundWhat) => SoundWhat): Project {
  const clips = mapWhere(p.playlist.clips, c => c.id === id && c.what.kind === 'audio', c => {
    if (c.what.kind !== 'audio') return c
    const what = change(c.what)
    return what === c.what ? c : { ...c, what }
  })
  return clips === p.playlist.clips ? p : { ...p, playlist: { ...p.playlist, clips } }
}
/** Higher or lower by so many semitones, just as long as before. */
export const pitchClip = (p: Project, id: number, semitones: number): Project => changeSound(p, id, what => {
  const { semitones: now = 0, ...plain } = what
  return now === semitones ? what : semitones === 0 ? plain : { ...plain, semitones }
})
export const gainClip = (p: Project, id: number, gainDb: number): Project => changeSound(p, id, what => (what.gainDb === gainDb ? what : { ...what, gainDb }))
/** `fadeIn`: from nothing to full at the clip's start. `fadeOut`: from full to nothing at its end. */
export const fadeClip = (p: Project, id: number, edge: 'fadeIn' | 'fadeOut', length: Ticks): Project => changeSound(p, id, what => (what[edge] === length ? what : { ...what, [edge]: length }))
