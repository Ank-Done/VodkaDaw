// Files dragged in from outside the program: sounds onto the rows or onto a lane of the song, a project to open.
// The page gets the files' bytes from the drop itself, so no folder has to be opened to the program for them.
import { bridge } from '../bridge'
import { t } from '../i18n'
import { type Sample, type Ticks, barTicks } from '../model'
import { addAudioClip, addSamplerChannel } from '../store/actions/samples'
import { edit, project } from '../store/doc'
import { openDropped } from '../store/files'
import { keepPeaks } from '../store/peaks'
import { focusChannel, toast, ui } from '../store/ui'
import { songSpot } from '../views/song/Song'
import { midiAsNew, takeMidi } from './midi'

export type DropKind = 'sound' | 'midi' | 'project' | 'other'
const SOUNDS = ['wav', 'flac', 'mp3', 'ogg', 'm4a']
const MIDIS = ['mid', 'midi', 'kar', 'rmi']
/** Today's ending, and the one of the time when the program was called Redoble: those files still open. */
const PROJECTS = ['vodka', 'redoble']

/** What a dropped file is, by the ending of its name: that is all the page knows before the program reads it. */
export function kindOf(name: string): DropKind {
  const ending = /\.([^./\\]+)$/.exec(name)?.[1]?.toLowerCase() ?? ''
  return SOUNDS.includes(ending) ? 'sound' : MIDIS.includes(ending) ? 'midi' : PROJECTS.includes(ending) ? 'project' : 'other'
}

export type DropPlan =
  | { do: 'open'; file: number }
  /** `midis` are songs in notes. They need no place: without one they become a song of their own. */
  | { do: 'take'; sounds: number[]; midis: number[]; skipped: number }
  | { do: 'say'; what: 'drop.notSound' | 'drop.oneProject' | 'drop.where' }

/**
 * What a drop means. One project opens; several, or one among sounds, would lose work in passing and get a
 * sentence. Sounds need a place (the rows or a lane); files that are neither sounds nor MIDI are left out and counted.
 */
export function planDrop(names: readonly string[], onPlace: boolean): DropPlan {
  const kinds = names.map(kindOf)
  const projects = kinds.filter(k => k === 'project').length
  if (projects) return projects === 1 && names.length === 1 ? { do: 'open', file: 0 } : { do: 'say', what: 'drop.oneProject' }
  const all = (kind: DropKind) => kinds.flatMap((k, i) => (k === kind ? [i] : []))
  const [sounds, midis] = [all('sound'), all('midi')]
  if (!sounds.length && !midis.length) return { do: 'say', what: 'drop.notSound' }
  return onPlace || !sounds.length ? { do: 'take', sounds, midis, skipped: names.length - sounds.length - midis.length } : { do: 'say', what: 'drop.where' }
}

/** Where on a lane a dropped sound starts: on the beat under the mouse, so it sits in time without zooming in. */
export const dropTick = (tick: Ticks, bar: Ticks): Ticks => { const beat = Math.max(1, bar / 4); return Math.max(0, Math.round(tick / beat) * beat) }

type Place = { on: 'rows' } | { on: 'song'; lane: number; at: Ticks } | null
function placeOf(e: DragEvent): Place {
  const el = e.target instanceof Element ? e.target : null
  if (el?.closest('.steps')) return { on: 'rows' }
  const song = el?.closest('canvas[data-view="song"]')
  if (!song) return null
  const box = song.getBoundingClientRect()
  const spot = songSpot(e.clientX - box.left, e.clientY - box.top)
  return spot && { on: 'song', lane: spot.lane, at: dropTick(spot.tick, barTicks(project())) }
}

const carriesFiles = (e: DragEvent): boolean => !!e.dataTransfer && [...e.dataTransfer.types].includes('Files')
const sentence = (e: unknown): string => String(e instanceof Error ? e.message : e)

async function take(files: File[], place: NonNullable<Place>): Promise<void> {
  const taken: Sample[] = []
  for (const file of files) {
    try {
      const { sample, peaks } = await bridge().addSampleBytes(file.name, new Uint8Array(await file.arrayBuffer()))
      keepPeaks(sample.id, peaks)
      taken.push(sample)
    } catch (e) { toast(`${file.name}: ${sentence(e)}`, 'error') }
  }
  if (!taken.length) return
  // One step of undo for the whole drop, however many files it was.
  if (place.on === 'rows') {
    if (edit(t('undo.addChannel'), p => taken.reduce(addSamplerChannel, p))) focusChannel(project().channels.at(-1)!.id)
  } else edit(t('undo.addSound'), p => taken.reduce((q, s, i) => addAudioClip(q, s, place.at, 0, place.lane + i), p))
}
/** Sounds first, then what stands in notes, each file one after the other. */
async function takeAll(sounds: File[], midis: File[], place: Place, skipped: number): Promise<void> {
  if (sounds.length && place) await take(sounds, place)
  if (!place) await midiAsNew(midis)
  // A song in notes has bars: it starts with one, where a sound may start on any beat.
  else await takeMidi(midis, place.on === 'song' ? { ...place, at: place.at - (place.at % barTicks(project())) } : { on: 'rows', pattern: ui().pattern })
  if (skipped) toast(t('drop.skipped', { n: skipped }))
}

/** Takes over every drag of files over the window. Without this the browser part would show a dropped file as a page. */
export function watchDrops(): void {
  window.addEventListener('dragover', e => { if (carriesFiles(e)) { e.preventDefault(); if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy' } })
  window.addEventListener('drop', e => {
    if (!carriesFiles(e)) return
    e.preventDefault()
    const files = [...(e.dataTransfer?.files ?? [])]
    const place = placeOf(e)
    const plan = planDrop(files.map(f => f.name), place !== null)
    if (plan.do === 'say') toast(t(plan.what), plan.what === 'drop.where' ? 'info' : 'error')
    else if (plan.do === 'open') void openDropped(files[plan.file]!)
    else void takeAll(plan.sounds.map(i => files[i]!), plan.midis.map(i => files[i]!), place, plan.skipped)
  })
}
