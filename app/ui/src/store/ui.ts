// What is open, chosen and shown: everything of the window that is not the project. None of it is undone by Ctrl+Z,
// and a few choices (language, layout) are remembered for the next start.
import { create } from 'zustand'
import { type Catalog, type Lang, EMPTY_CATALOG } from '../catalog'
import type { SoundNow } from '../bridge'
import { type Project, type Ticks, PPQ, STEP, barTicks } from '../model'
import type { Chord } from '../model/music'

export type View = 'steps' | 'piano' | 'song' | 'mixer' | 'voice' | 'singer'
export const VIEWS: readonly View[] = ['steps', 'piano', 'song', 'mixer', 'voice', 'singer']
export type Focus = { kind: 'channel'; id: number } | { kind: 'strip'; id: number } | { kind: 'slot'; strip: number; slot: number } | null
export const SNAPS = ['bar', 'beat', 'half', 'third', 'step', 'sixth', 'halfStep', 'off'] as const
export type Snap = (typeof SNAPS)[number]
/** A chord to put down with one click: a fixed shape, or the one that belongs on that note in the key. */
export type ChordPick = Chord | 'keyTriad' | 'keySeventh'
export type Dialog = null | 'sound' | 'export' | 'keys' | 'about' | 'project' | 'start' | 'help'
export interface Toast { text: string; kind: 'info' | 'error'; id: number }
export interface Ask { title: string; text: string; yes: string; no?: string; other?: string; done: (answer: 'yes' | 'no' | 'other' | 'cancel') => void }

export interface Ui {
  lang: Lang
  catalog: Catalog
  ready: boolean
  panes: [View, View]
  /** Share of the middle that the upper pane takes. 1 hides the lower pane. */
  split: number
  active: 0 | 1
  browser: boolean
  inspector: boolean
  pattern: number
  channel: number
  focus: Focus
  snap: Snap
  mode: 'pattern' | 'song'
  metronome: boolean
  /** Bars of metronome before a recording starts. */
  countIn: 0 | 1 | 2
  recording: boolean
  loop: [Ticks, Ticks] | null
  pianoSel: ReadonlySet<number>
  songSel: ReadonlySet<number>
  chord: ChordPick
  songTool: 'draw' | 'cut' | 'mute'
  ghosts: boolean
  dialog: Dialog
  ask: Ask | null
  toast: Toast | null
  /** Which of the three first hints is showing; 3 and more means they are gone for good. */
  hint: number
  /** What the engine could not play of the project, in words. */
  notes: string[]
  sound: SoundNow | null
  devices: string[]
  exporting: { share: number; path: string } | null
  /** Folders of sounds for the browser: those the program knows, and those added here. */
  folders: string[]
}

const PREFS = 'vodkadaw.ui'
/** The key of the time when the program was called Redoble: read once, when today's key holds nothing. */
const OLD_PREFS = 'redoble.ui'
/** Below this width the panel on the right would leave the middle too little room: it starts closed there. */
export const NARROW = 1100
/** Whether the right panel is open at the start: as it was left, but never in a window that is too small for it. */
export const inspectorAtStart = (width: number, kept: boolean | undefined): boolean => width >= NARROW && (kept ?? true)
const startWidth = (): number => (typeof window !== 'undefined' && window.innerWidth) || NARROW
let keptInspector: boolean | undefined
let inspectorTouched = false
type Prefs = Pick<Ui, 'lang' | 'panes' | 'split' | 'browser' | 'inspector' | 'snap' | 'hint' | 'ghosts' | 'folders' | 'countIn'>
function readPrefs(): Partial<Prefs> {
  try {
    const raw = JSON.parse(globalThis.localStorage?.getItem(PREFS) ?? globalThis.localStorage?.getItem(OLD_PREFS) ?? '{}') as Partial<Prefs>
    const view = (v: unknown): v is View => VIEWS.includes(v as View)
    return {
      ...(raw.lang === 'es' || raw.lang === 'en' ? { lang: raw.lang } : {}),
      ...(Array.isArray(raw.panes) && view(raw.panes[0]) && view(raw.panes[1]) ? { panes: [raw.panes[0], raw.panes[1]] } : {}),
      ...(typeof raw.split === 'number' && raw.split > 0.1 && raw.split <= 1 ? { split: raw.split } : {}),
      ...(typeof raw.browser === 'boolean' ? { browser: raw.browser } : {}),
      ...(typeof raw.inspector === 'boolean' ? { inspector: (keptInspector = raw.inspector, inspectorAtStart(startWidth(), raw.inspector)) } : {}),
      ...(SNAPS.includes(raw.snap as Snap) ? { snap: raw.snap } : {}),
      ...(typeof raw.hint === 'number' ? { hint: raw.hint } : {}),
      ...(typeof raw.ghosts === 'boolean' ? { ghosts: raw.ghosts } : {}),
      ...(raw.countIn === 0 || raw.countIn === 1 || raw.countIn === 2 ? { countIn: raw.countIn } : {}),
      ...(Array.isArray(raw.folders) ? { folders: raw.folders.filter((f): f is string => typeof f === 'string').slice(0, 40) } : {}),
    }
  } catch { return {} }
}
/** Spanish for everybody whose system speaks it, English for the rest. */
const systemLang = (): Lang => (typeof navigator !== 'undefined' && navigator.language?.toLowerCase().startsWith('es') ? 'es' : 'en')

export const useUi = create<Ui>(() => ({
  lang: systemLang(), catalog: EMPTY_CATALOG, ready: false,
  panes: ['steps', 'piano'], split: 0.5, active: 0, browser: true, inspector: inspectorAtStart(startWidth(), undefined),
  pattern: 1, channel: 0, focus: null, snap: 'step', mode: 'pattern', metronome: false, countIn: 1, recording: false, loop: null,
  pianoSel: new Set(), songSel: new Set(), chord: 'none', songTool: 'draw', ghosts: true,
  dialog: null, ask: null, toast: null, hint: 0, notes: [], sound: null, devices: [], exporting: null, folders: [],
  ...readPrefs(),
}))
export const ui = useUi.getState
export const setUi = useUi.setState

useUi.subscribe((s, old) => {
  if (s.inspector !== old.inspector) inspectorTouched = true
  if (s.lang === old.lang && s.panes === old.panes && s.split === old.split && s.browser === old.browser && s.inspector === old.inspector && s.snap === old.snap && s.hint === old.hint && s.ghosts === old.ghosts && s.folders === old.folders && s.countIn === old.countIn) return
  const prefs: Prefs = { lang: s.lang, panes: s.panes, split: s.split, browser: s.browser, // A panel that the small window closed is remembered as the person left it, for the next big window.
    inspector: inspectorTouched ? s.inspector : (keptInspector ?? true), snap: s.snap, hint: s.hint, ghosts: s.ghosts, folders: s.folders, countIn: s.countIn }
  try { globalThis.localStorage?.setItem(PREFS, JSON.stringify(prefs)) } catch { /* private window: nothing is remembered, nothing breaks */ }
})

let toastId = 0
export function toast(text: string, kind: Toast['kind'] = 'info'): void {
  const id = ++toastId
  setUi({ toast: { text, kind, id } })
  // A long sentence stays as long as it takes to read.
  setTimeout(() => { if (ui().toast?.id === id) setUi({ toast: null }) }, Math.max(kind === 'error' ? 7000 : 2600, text.length * 60))
}

/** A question that needs an answer before anything else goes on: unsaved work, a recovered copy. */
export function ask(q: Omit<Ask, 'done'>): Promise<'yes' | 'no' | 'other' | 'cancel'> {
  return new Promise(done => setUi({ ask: { ...q, done: a => { setUi({ ask: null }); done(a) } } }))
}

/** The grid that the mouse holds on to, in ticks. 1 means free. */
export function snapTicks(snap: Snap, p: Pick<Project, 'beatsPerBar'>): Ticks {
  switch (snap) {
    case 'bar': return barTicks(p)
    case 'beat': return PPQ
    case 'half': return PPQ / 2
    case 'third': return PPQ / 3
    case 'step': return STEP
    case 'sixth': return PPQ / 6
    case 'halfStep': return STEP / 2
    case 'off': return 1
  }
}

/** Shows a view: in the pane that already has it, else in the one that was used last. */
export function showView(view: View): void {
  const s = ui()
  const at = s.panes.indexOf(view)
  if (at === 0 || (at === 1 && s.split < 0.97)) { setUi({ active: at as 0 | 1 }); return }
  const pane = s.split >= 0.97 ? 0 : s.active
  const panes: [View, View] = [...s.panes]
  panes[pane] = view
  setUi({ panes, active: pane })
}

/** Turns to a channel: the piano roll shows it, the right side shows its knobs. */
export function focusChannel(id: number): void {
  if (ui().channel === id && ui().focus?.kind === 'channel') return
  setUi(s => ({ channel: id, focus: { kind: 'channel', id }, pianoSel: s.channel === id ? s.pianoSel : new Set() }))
}
export function choosePattern(id: number): void {
  if (ui().pattern !== id) setUi({ pattern: id, pianoSel: new Set() })
}
