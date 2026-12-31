// The one project of this window, and its history. Every change comes through `edit` (one finished change) or through
// a gesture (`begin`, `during`, `end`: a drag that is one step of undo however far the mouse went).
import { create } from 'zustand'
import { type Project, emptyProject } from '../model'

export interface Step { project: Project; label: string }
export interface Doc {
  project: Project
  past: Step[]
  future: Step[]
  /** Counts every change, for the engine and for "saved or not". */
  rev: number
  savedRev: number
  path: string | null
}

const KEEP = 400 // steps of undo. A step holds only what changed, so this costs little.
export const useDoc = create<Doc>(() => ({ project: emptyProject(), past: [], future: [], rev: 0, savedRev: 0, path: null }))
const get = useDoc.getState
const set = useDoc.setState

let base: Project | null = null // the project as it was when the hand went down
let merge: { key: string; at: number } | null = null
const now = () => (typeof performance !== 'undefined' ? performance.now() : Date.now())

/**
 * One finished change. `mergeKey` lets quick repeats of the same thing (the wheel on one knob, arrow keys on one
 * note) count as a single step of undo while they follow each other within a second.
 */
export function edit(label: string, change: (p: Project) => Project, mergeKey?: string): boolean {
  if (base) end(label)
  const s = get()
  const next = change(s.project)
  if (next === s.project) return false
  const merged = mergeKey !== undefined && merge?.key === mergeKey && now() - merge.at < 1000 && s.past.length > 0
  merge = mergeKey !== undefined ? { key: mergeKey, at: now() } : null
  set({ project: next, past: merged ? s.past : [...s.past, { project: s.project, label }].slice(-KEEP), future: [], rev: s.rev + 1 })
  return true
}

/** The hand goes down. Until `end`, every `during` starts again from the project as it is now. */
export function begin(): void {
  if (base) end('')
  base = get().project
  merge = null
}
/** While the hand moves: the change is worked out from where it started, so nothing adds up on the way. */
export function during(change: (start: Project) => Project): void {
  if (!base) begin()
  const next = change(base!)
  if (next !== get().project) set(s => ({ project: next, rev: s.rev + 1 }))
}
/** The hand lets go: the whole gesture becomes one step. */
export function end(label: string): boolean {
  const start = base
  base = null
  if (!start) return false
  const s = get()
  if (s.project === start) return false
  set({ past: [...s.past, { project: start, label }].slice(-KEEP), future: [] })
  return true
}
/** Escape in the middle of a drag: as if it never began. */
export function cancel(): void {
  const start = base
  base = null
  if (start && start !== get().project) set(s => ({ project: start, rev: s.rev + 1 }))
}
export const inGesture = (): boolean => base !== null
/** The project as it was when the gesture began, for views that measure the drag against it. */
export const gestureBase = (): Project => base ?? get().project

export function undo(): string | null {
  if (base) { cancel(); return '' }
  const s = get()
  const step = s.past[s.past.length - 1]
  if (!step) return null
  merge = null
  set({ project: step.project, past: s.past.slice(0, -1), future: [...s.future, { project: s.project, label: step.label }], rev: s.rev + 1 })
  return step.label
}
export function redo(): string | null {
  if (base) return null
  const s = get()
  const step = s.future[s.future.length - 1]
  if (!step) return null
  merge = null
  set({ project: step.project, future: s.future.slice(0, -1), past: [...s.past, { project: s.project, label: step.label }], rev: s.rev + 1 })
  return step.label
}

let loads = 0
/** Counts the projects this window has held. Work that waits for an answer compares it, so that an answer for one song never lands in the next. */
export const loadCount = (): number => loads

/** Another project takes the window: a new one, an opened one, a recovered one. History starts again. */
export function load(project: Project, path: string | null, saved = true): void {
  base = null
  merge = null
  loads++
  const rev = get().rev + 1
  set({ project, past: [], future: [], rev, savedRev: saved ? rev : -1, path })
}
export const markSaved = (path: string): void => set(s => ({ savedRev: s.rev, path }))
export const isDirty = (s: Doc = get()): boolean => s.rev !== s.savedRev
export const project = (): Project => get().project

/**
 * What the song is called on screen. A song that was saved but never given a name is called as its file is: the
 * person typed that name a moment ago and looks for it in the title of the window. Empty when there is neither.
 */
export function nameOf(s: Pick<Doc, 'project' | 'path'>): string {
  if (s.project.name || !s.path) return s.project.name
  const file = s.path.slice(Math.max(s.path.lastIndexOf('/'), s.path.lastIndexOf('\\')) + 1)
  return file.replace(/\.[^.]+$/, '')
}

/** The project as it is exported: one that was never given a name goes out under the name of the file it is written to. */
export const namedFor = (project: Project, path: string): Project => (project.name ? project : { ...project, name: nameOf({ project, path }) })

/** Whether nothing would sound: no pattern has a note. The first hint says "this loop is finished" only of a loop. */
export const isSilent = (project: Project): boolean => !project.patterns.some(p => Object.values(p.parts).some(notes => notes.length > 0))
