// Keeps the engine in step with the screens. The project goes whole, after every change, at most 20 times a second.
// A knob that is being turned goes the short way (`set_param`), and the project follows when the hand lets go.
import { bridge } from '../bridge'
import { fromUnit, toUnit } from '../catalog'
import { t } from '../i18n'
import type { Target } from '../model'
import { type Sample, type Taken, lineAt, lineName, writeTake } from './actions/automation'
import { begin, during, edit, end, inGesture, project, useDoc } from './doc'
import { getTarget, sameTarget, setTarget, targetInfo, targetKey } from './actions/target'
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
  return useDoc.subscribe((s, old) => {
    // Undo, or another project, while a hand holds a knob: the turn is over, and what it took down is not written.
    if (turning && !inGesture()) drop()
    if (s.project !== old.project) schedule()
  })
}
/** Sends what is waiting right now: before play, before export, before a save. */
export function flush(): void {
  if (timer) { clearTimeout(timer); timer = null }
  if (!held) send()
}

// ---- knobs ----

// A take: with record on and the song playing, what the hand does to a knob is written down as its line. The values
// are collected while the hand holds the knob and become points when it lets go, as part of the same step of undo.
// A loop that brings the play line back starts a new round: every round is kept, none is lost to the next.
interface Take { name: string; before: number; unit: (value: number) => number; stepped: boolean; rounds: Sample[][] }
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
  return { name, before: toUnit(info, getTarget(project(), target, s.catalog)), unit: v => toUnit(info, v), stepped: !!info.whole, rounds: [] }
}
/** One more value of the hand, at the play line. A song that stands gives no place to write it at: nothing is taken. */
function note(k: Take, value: number): void {
  if (!live.playing) return
  const at = Math.round(live.at)
  let round = k.rounds[k.rounds.length - 1]
  const last = round?.[round.length - 1]
  // The play line went back: a loop began again. What was played stays, and this is a new round.
  if (!round || (last && at < last.t)) k.rounds.push((round = []))
  else if (last && at === last.t) round.pop()
  round.push({ t: at, v: k.unit(value) })
}

/**
 * Where a knob stands for the ear and the eye right now: where its line has it at the play line, or else the value
 * the project keeps. A hand that takes the knob starts from here, so nothing jumps.
 */
export function standing(target: Target): number {
  const s = ui(), p = project()
  const stored = getTarget(p, target, s.catalog)
  if (s.mode !== 'song') return stored
  const a = p.automations.find(x => sameTarget(x.target, target))
  const info = a && targetInfo(p, target, s.catalog)
  const at = a && info ? lineAt(p, a, live.at) : null
  return at === null || !info ? stored : fromUnit(info, at)
}

let turning: Target | null = null
/** Whether the hand changed the knob at all. A hand that only touched it writes nothing. */
let moved = false
let hand = 0
let holding: ReturnType<typeof setInterval> | null = null
/** Tells the engine that a hand has the knob, and again twice a second: the engine forgets a hold nobody repeats. */
function holdOn(target: Target): void {
  if (holding) clearInterval(holding)
  bridge().holdParam(target, true)
  holding = setInterval(() => bridge().holdParam(target, true), 500)
}
function holdOff(target: Target): void {
  if (holding) { clearInterval(holding); holding = null }
  bridge().holdParam(target, false)
}
/** The turn ended without the hand: an undo, another project. Nothing more of it is written. */
function drop(): void {
  const was = turning
  take = null
  turning = null
  held = false
  if (was) holdOff(was)
  schedule()
}

/**
 * The hand takes a knob. One knob at a time: a second hand on another knob is refused (false) while the first
 * still turns, because the two turns would be one step of undo and one take, mixed.
 */
export function turnBegin(target: Target): boolean {
  // A turn that something else ended (another change closed its step of undo) is over, whatever its knob believes.
  if (turning && !inGesture()) drop()
  if (turning && !sameTarget(turning, target)) return false
  // What still waits goes first. A project that arrives after the hold would end it: holds belong to the plan they were said in.
  flush()
  begin()
  held = true
  holdOn(target)
  turning = target
  moved = false
  // The hand starts where the knob stands, which with a line is where the line has it, not the value kept below it.
  hand = standing(target)
  take = newTake(target)
  if (take) note(take, hand)
  return true
}
/** The knob moves: the screens see the new project, the engine hears only the one value. Named, a knob that is not the one in the hand is ignored. */
export function turn(value: number, target?: Target): void {
  const k = turning
  if (!k || (target && !sameTarget(target, k))) return
  moved = true
  hand = value
  during(p => setTarget(p, k, value))
  bridge().setParam(k, value)
  if (take) note(take, value)
}
/** The hand lets go: one step of undo, and the project follows to the engine. */
export function turnEnd(label: string, target?: Target): void {
  const was = turning, k = take
  if (!was || (target && !sameTarget(target, was))) return
  take = null
  turning = null
  if (k && moved) {
    // The hand held the knob until now: the line stays on its last value up to here. A song that was stopped
    // meanwhile has no "here": the take ends at the last value it got.
    note(k, hand)
    if (k.rounds.reduce((n, r) => n + r.length, 0) > 1) {
      const value = hand
      let done: Taken | undefined
      during(p => (done = writeTake(setTarget(p, was, value), was, k.name, k.before, k.rounds, k.stepped)).project)
      // Said only when it is true: a take that changed nothing is not "written", and one in a line that is off will not be heard.
      if (done?.changed) toast(t(done.off ? 'lines.tookOff' : 'lines.took', { name: k.name }))
    }
  }
  held = false
  end(label)
  // The project goes before the hold ends. The other way round the old line had the knob back for a moment.
  flush()
  holdOff(was)
}
/** A value set in one go: the wheel, a double click, a typed number. Quick repeats on one knob are one step of undo. */
export function setParam(target: Target, value: number, label: string): void {
  // A knob in the hand is the hand's: a wheel or a key on any knob would end the turn in the middle.
  if (turning && !inGesture()) drop()
  if (turning) return
  // While a take can be written, a value set in one go is a step in the line at this place of the song.
  const k = newTake(target)
  if (k) note(k, value)
  let done: Taken | undefined
  if (!edit(label, p => (k ? (done = writeTake(setTarget(p, target, value), target, k.name, k.before, k.rounds, true)).project : setTarget(p, target, value)), `param:${targetKey(target)}`)) return
  bridge().setParam(target, value)
  if (k && done?.off) toast(t('lines.tookOff', { name: k.name }))
}
