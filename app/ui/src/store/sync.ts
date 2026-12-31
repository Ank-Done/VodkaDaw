// Keeps the engine in step with the screens. The project goes whole, after every change, at most 20 times a second.
// A knob that is being turned goes the short way (`set_param`), and the project follows when the hand lets go.
import { bridge } from '../bridge'
import type { Target } from '../model'
import { begin, during, edit, end, useDoc } from './doc'
import { setTarget, targetKey } from './actions/target'
import { setUi, toast } from './ui'

const GAP_MS = 50
let timer: ReturnType<typeof setTimeout> | null = null
let lastSent = -1e9
let sentRev = -1
let held = false
const clock = () => (typeof performance !== 'undefined' ? performance.now() : Date.now())

function send(): void {
  timer = null
  const { project, rev } = useDoc.getState()
  if (rev === sentRev) return
  sentRev = rev
  lastSent = clock()
  bridge().setProject(project, rev).then(r => { if (r.rev === useDoc.getState().rev) setUi(s => (same(s.notes, r.notes) ? s : { notes: r.notes })) }, e => toast(String(e), 'error'))
}
const same = (a: string[], b: string[]) => a.length === b.length && a.every((x, i) => x === b[i])

function schedule(): void {
  if (held || timer) return
  // Never longer than one gap, whatever the clock says: a clock that jumps must not hold the project back.
  timer = setTimeout(send, Math.min(GAP_MS, Math.max(0, GAP_MS - (clock() - lastSent))))
}

/** From now on every change of the project reaches the engine. Called once, when the bridge is open. */
export function startSync(): () => void {
  sentRev = -1
  schedule()
  return useDoc.subscribe((s, old) => { if (s.project !== old.project) schedule() })
}
/** Sends what is waiting right now: before play, before export, before a save. */
export function flush(): void {
  if (timer) { clearTimeout(timer); timer = null }
  if (!held) send()
}

// ---- knobs ----

let turning: Target | null = null
/** The hand takes a knob. */
export function turnBegin(target: Target): void {
  begin()
  held = true
  turning = target
}
/** The knob moves: the screens see the new project, the engine hears only the one value. */
export function turn(value: number): void {
  const t = turning
  if (!t) return
  during(p => setTarget(p, t, value))
  bridge().setParam(t, value)
}
/** The hand lets go: one step of undo, and the project follows to the engine. */
export function turnEnd(label: string): void {
  turning = null
  held = false
  end(label)
  schedule()
}
/** A value set in one go: the wheel, a double click, a typed number. Quick repeats on one knob are one step of undo. */
export function setParam(target: Target, value: number, label: string): void {
  if (edit(label, p => setTarget(p, target, value), `param:${targetKey(target)}`)) bridge().setParam(target, value)
}
