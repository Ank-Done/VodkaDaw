// The arrangement: clips on lanes, and the markers above them.
import { type Clip, type ClipWhat, type Lane, type Marker, type Project, type Ticks, barTicks, nextId, patternOf } from '../../model'
import { mapWhere, patch } from './util'

const lanesFor = (lanes: Lane[], lane: number): Lane[] => (lane < lanes.length ? lanes : [...lanes, ...Array.from({ length: lane + 1 - lanes.length }, () => ({ name: '', mute: false }))])
const withClips = (p: Project, clips: Clip[], lanes = p.playlist.lanes): Project => (clips === p.playlist.clips && lanes === p.playlist.lanes ? p : { ...p, playlist: { lanes, clips } })

export const clipAt = (p: Project, lane: number, at: Ticks): Clip | undefined => p.playlist.clips.findLast(c => c.lane === lane && at >= c.at && at < c.at + c.len)
const overlaps = (p: Project, lane: number, at: Ticks, len: Ticks): boolean => p.playlist.clips.some(c => c.lane === lane && c.at < at + len && at < c.at + c.len)

export function addClip(p: Project, clip: Omit<Clip, 'id' | 'from' | 'mute'> & Partial<Pick<Clip, 'from' | 'mute'>>): Project {
  const full: Clip = { from: 0, mute: false, ...clip, id: nextId(p.playlist.clips) }
  return withClips(p, [...p.playlist.clips, full], lanesFor(p.playlist.lanes, clip.lane))
}

/** Puts a pattern on a lane, as long as the pattern is. Where something already lies nothing is put: painting across never stacks clips. */
export function placePattern(p: Project, pattern: number, lane: number, at: Ticks): Project {
  const pat = patternOf(p, pattern)
  if (!pat || lane < 0 || at < 0 || overlaps(p, lane, at, pat.len)) return p
  return addClip(p, { lane, at, len: pat.len, what: { kind: 'pattern', pattern } })
}

export function removeClips(p: Project, ids: ReadonlySet<number>): Project {
  const clips = p.playlist.clips.filter(c => !ids.has(c.id))
  if (clips.length === p.playlist.clips.length) return p
  // A lane that was switched off and loses the last clip of its line is an empty lane again. It is switched on,
  // or the next line that lands there would do nothing and nobody would see why.
  const left = new Set(clips.map(c => c.lane))
  const freed = new Set(p.playlist.clips.filter(c => ids.has(c.id) && c.what.kind === 'automation' && !left.has(c.lane)).map(c => c.lane))
  const lanes = p.playlist.lanes.some((l, i) => l.mute && freed.has(i)) ? p.playlist.lanes.map((l, i) => (l.mute && freed.has(i) ? { ...l, mute: false } : l)) : p.playlist.lanes
  return withClips(p, clips, lanes)
}

/** Moves clips in time and across lanes. The whole group stops together at the left and top edge. */
export function moveClips(p: Project, ids: ReadonlySet<number>, dt: Ticks, dlane: number): Project {
  const sel = p.playlist.clips.filter(c => ids.has(c.id))
  if (!sel.length) return p
  const t = Math.max(dt, -Math.min(...sel.map(c => c.at)))
  const l = Math.max(dlane, -Math.min(...sel.map(c => c.lane)))
  if (t === 0 && l === 0) return p
  const clips = mapWhere(p.playlist.clips, c => ids.has(c.id), c => ({ ...c, at: c.at + t, lane: c.lane + l }))
  return withClips(p, clips, lanesFor(p.playlist.lanes, Math.max(...clips.map(c => c.lane))))
}

/** Copies of clips, moved by so much. Their ids are the new ones: see newIds. */
export function copyClips(p: Project, ids: ReadonlySet<number>, dt: Ticks, dlane: number): Project {
  const sel = p.playlist.clips.filter(c => ids.has(c.id))
  if (!sel.length) return p
  let id = nextId(p.playlist.clips)
  const copies = sel.map(c => ({ ...c, id: id++, at: Math.max(0, c.at + dt), lane: Math.max(0, c.lane + dlane) }))
  return withClips(p, [...p.playlist.clips, ...copies], lanesFor(p.playlist.lanes, Math.max(...copies.map(c => c.lane))))
}
/** The ids that a change added, so that the copies can be selected. */
export const newIds = (before: Project, after: Project): Set<number> => {
  const old = new Set(before.playlist.clips.map(c => c.id))
  return new Set(after.playlist.clips.filter(c => !old.has(c.id)).map(c => c.id))
}

/** Ctrl+B: the selection once more, right after itself, on the next whole bar. */
export function repeatClips(p: Project, ids: ReadonlySet<number>): Project {
  const sel = p.playlist.clips.filter(c => ids.has(c.id))
  if (!sel.length) return p
  const bar = barTicks(p)
  const from = Math.min(...sel.map(c => c.at))
  const to = Math.max(...sel.map(c => c.at + c.len))
  return copyClips(p, ids, Math.max(bar, Math.ceil((to - from) / bar) * bar), 0)
}

/** Stretches the right edge. A pattern that is shorter than its clip repeats, so this is how a loop is drawn out. */
export function resizeClips(p: Project, ids: ReadonlySet<number>, dlen: Ticks, min: Ticks): Project {
  return withClips(p, mapWhere(p.playlist.clips, c => ids.has(c.id), c => patch(c, { len: Math.max(min, c.len + dlen) })))
}

/** Pulls the left edge: the clip starts later in its content and is shorter by as much. */
export function trimClipStart(p: Project, id: number, dt: Ticks, min: Ticks): Project {
  return withClips(p, mapWhere(p.playlist.clips, c => c.id === id, c => {
    const d = Math.max(-Math.min(c.at, c.from), Math.min(dt, c.len - min))
    return d === 0 ? c : { ...c, at: c.at + d, len: c.len - d, from: c.from + d }
  }))
}

/** One half of a cut clip. A sound that faded in still does, and one that faded out still does, but not at the cut. */
const half = (what: ClipWhat, atCut: 'fadeIn' | 'fadeOut'): ClipWhat => (what.kind === 'audio' && what[atCut] > 0 ? { ...what, [atCut]: 0 } : what)
/** Cuts clips in two at a time of the song. Both halves play on as before. */
export function cutClips(p: Project, ids: ReadonlySet<number>, at: Ticks): Project {
  let id = nextId(p.playlist.clips)
  const out: Clip[] = []
  let cut = false
  for (const c of p.playlist.clips) {
    if (!ids.has(c.id) || at <= c.at || at >= c.at + c.len) { out.push(c); continue }
    cut = true
    out.push({ ...c, len: at - c.at, what: half(c.what, 'fadeOut') }, { ...c, id: id++, at, len: c.at + c.len - at, from: c.from + (at - c.at), what: half(c.what, 'fadeIn') })
  }
  return cut ? withClips(p, out) : p
}

/** Mutes the clips, or lets them sound again when all of them were muted. */
export function muteClips(p: Project, ids: ReadonlySet<number>): Project {
  const sel = p.playlist.clips.filter(c => ids.has(c.id))
  const mute = sel.some(c => !c.mute)
  return withClips(p, mapWhere(p.playlist.clips, c => ids.has(c.id), c => patch(c, { mute })))
}

export const setClipWhat = (p: Project, id: number, what: ClipWhat): Project => withClips(p, mapWhere(p.playlist.clips, c => c.id === id, c => ({ ...c, what })))

export function setLane(p: Project, lane: number, fields: Partial<Lane>): Project {
  const lanes = lanesFor(p.playlist.lanes, lane)
  const next = lanes.map((l, i) => (i === lane ? patch(l, fields) : l))
  return next.every((l, i) => l === p.playlist.lanes[i]) && next.length === p.playlist.lanes.length ? p : withClips(p, p.playlist.clips, next)
}
export const addLane = (p: Project): Project => withClips(p, p.playlist.clips, [...p.playlist.lanes, { name: '', mute: false }])
/** The first lane on which nothing lies in this stretch of time. */
export function freeLane(p: Project, at: Ticks, len: Ticks, from = 0): number {
  for (let lane = from; ; lane++) if (!overlaps(p, lane, at, len)) return lane
}

const sortedMarkers = (m: Marker[]): Marker[] => m.slice().sort((a, b) => a.at - b.at)
export const addMarker = (p: Project, at: Ticks, name: string): Project => ({ ...p, markers: sortedMarkers([...p.markers.filter(m => m.at !== at), { at, name }]) })
export const removeMarker = (p: Project, at: Ticks): Project => (p.markers.some(m => m.at === at) ? { ...p, markers: p.markers.filter(m => m.at !== at) } : p)
export const setMarker = (p: Project, at: Ticks, fields: Partial<Marker>): Project => ({ ...p, markers: sortedMarkers(mapWhere(p.markers, m => m.at === at, m => patch(m, fields))) })
