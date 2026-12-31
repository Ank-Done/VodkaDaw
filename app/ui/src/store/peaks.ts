// The pictures of sounds. The program works them out once; the screens keep them by the id of the sample.
import { bridge } from '../bridge'

const have = new Map<number, Float32Array>()
const asked = new Set<number>()
let changed: (() => void) | null = null

/** All peaks that have arrived. A sound that is not here yet is asked for, and the picture drawn again when it comes. */
export function peaksFor(ids: readonly number[], again: () => void): ReadonlyMap<number, Float32Array> {
  changed = again
  for (const id of ids) {
    if (have.has(id) || asked.has(id)) continue
    asked.add(id)
    bridge().peaks(id, 512).then(p => { have.set(id, p); changed?.() }, () => { asked.delete(id) })
  }
  return have
}
/** Peaks that came along with a newly added sound. */
export const keepPeaks = (id: number, peaks: readonly number[]): void => { have.set(id, new Float32Array(peaks)); asked.add(id) }
