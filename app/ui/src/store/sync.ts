// Keeps the engine in step with the screens. The project goes whole, after every change, at most 20 times a second.
// A knob that is being turned goes the short way (`set_param`), and the project follows when the hand lets go.
import { bridge } from '../bridge'
import { toUnit } from '../catalog'
import { t } from '../i18n'
import type { Target } from '../model'
import { type Sample, lineName, recordTake } from './actions/automation'
import { begin, during, edit, end, project, useDoc } from './doc'
import { getTarget, setTarget, targetInfo, targetKey } from './actions/target'
import { live } from './live'
import { setUi, toast, ui } from './ui'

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

// A take: with record on and the song playing, what the hand does to a knob is written down as its line. The values
// are collected while the hand holds the knob and become points when it lets go, as part of the same step of undo.
interface Take { target: Target; name: string; before: number; unit: (value: number) => number; stepped: boolean; samples: Sample[] }
let take: Take | null = null
let toldSongOnly = false

/** A take for this knob, if one can be written now: record is on and the song itself plays. */
function newTake(target: Target): Take | null {
  const s = ui()
  if (!s.recording || !live.playing) return null
  // Lines act in the song. In "Pattern" a turn is just a turn; said once, so nobody waits for a line that will not come.
  if (s.mode !== 'song') { if (!toldSongOnly) { toldSongOnly = true; toast(t('lines.songOnly')) } return null }
  const info = targetInfo(project(), target, s.catalog)
  if (!info) return null
  const name = lineName(project(), target, s.catalog, s.lang) ?? info.name[s.lang]
  return { target, name, before: toUnit(info, getTarget(project(), target, s.catalog)), unit: v => toUnit(info, v), stepped: !!info.whole, samples: [] }
}
/** One more value of the hand, at the play line. When a loop takes the play line back, the new round is the one that counts. */
function note(k: Take, value: number): void {
  const at = Math.round(live.at)
  while (k.samples.length && k.samples[k.samples.length - 1]!.t >= at) k.samples.pop()
  k.samples.push({ t: at, v: k.unit(value) })
}

let turning: Target | null = null
let holding: ReturnType<typeof setInterval> | null = null
/** Tells the engine that a hand has the knob, and again twice a second: the engine forgets a hold nobody repeats. */
function hold(target: Target | null): void {
  if (holding) { clearInterval(holding); holding = null }
  if (turning && (!target || turning !== target)) bridge().holdParam(turning, false)
  if (!target) return
  bridge().holdParam(target, true)
  holding = setInterval(() => bridge().holdParam(target, true), 500)
}
/** The hand takes a knob. */
export function turnBegin(target: Target): void {
  begin()
  held = true
  hold(target)
  turning = target
  take = newTake(target)
  // The take begins where the hand took the knob, at the value it had: the line leaves its old way there, without a jump.
  if (take) note(take, getTarget(project(), target, ui().catalog))
}
/** The knob moves: the screens see the new project, the engine hears only the one value. */
export function turn(value: number): void {
  const k = turning
  if (!k) return
  during(p => setTarget(p, k, value))
  bridge().setParam(k, value)
  if (take) note(take, value)
}
/** The hand lets go: one step of undo, and the project follows to the engine. */
export function turnEnd(label: string): void {
  const k = take
  take = null
  if (k && turning && k.samples.length > 1) {
    // The hand held the knob until now: the line stays on its last value up to here.
    const target = turning, value = getTarget(project(), target, ui().catalog)
    note(k, value)
    during(p => recordTake(setTarget(p, target, value), target, k.name, k.before, k.samples, k.stepped))
    toast(t('lines.took', { name: k.name }))
  }
  hold(null)
  turning = null
  held = false
  end(label)
  schedule()
}
/** A value set in one go: the wheel, a double click, a typed number. Quick repeats on one knob are one step of undo. */
export function setParam(target: Target, value: number, label: string): void {
  // While a take can be written, a value set in one go is a step in the line at this place of the song.
  const k = turning ? null : newTake(target)
  if (k) note(k, value)
  if (edit(label, p => (k ? recordTake(setTarget(p, target, value), target, k.name, k.before, k.samples, true) : setTarget(p, target, value)), `param:${targetKey(target)}`)) bridge().setParam(target, value)
}
