// Play, stop, where and what: the words of the transport, said to the engine.
import { bridge } from '../bridge'
import { type Ticks, barTicks } from '../model'
import { project } from './doc'
import { live } from './live'
import { flush } from './sync'
import { choosePattern, setUi, ui } from './ui'

const say = (cmd: Parameters<ReturnType<typeof bridge>['transport']>[0]) => bridge().transport(cmd)

/** Tells the engine what play means now: the song, or the pattern that is open. */
export function sendMode(): void {
  const s = ui()
  say({ mode: s.mode === 'song' ? 'song' : { pattern: s.pattern } })
}
export function play(): void { flush(); sendMode(); say('play') }
export function pause(): void { say('pause') }
export function stop(): void { say('stop'); if (ui().recording) setUi({ recording: false }) }
/** Space: play, or stop and go back to the start. */
export function playOrStop(): void { if (live.playing) stop(); else play() }
export function seek(at: Ticks): void { say({ seek: Math.max(0, Math.round(at)) }) }
export function setMode(mode: 'pattern' | 'song'): void {
  if (ui().mode === mode) return
  setUi({ mode })
  sendMode()
}
export function toggleMode(): void { setMode(ui().mode === 'song' ? 'pattern' : 'song') }
/** Another pattern is opened. In pattern mode the engine follows at once, also while it plays. */
export function openPattern(id: number): void {
  choosePattern(id)
  if (ui().mode === 'pattern') sendMode()
}
export function setLoop(range: [Ticks, Ticks] | null): void {
  const r = range && range[1] - range[0] >= barTicks(project()) / 4 ? range : null
  // A drag over the ruler asks many times for the same bars; the engine hears each loop once.
  const was = ui().loop
  if (was === r || (was && r && was[0] === r[0] && was[1] === r[1])) return
  setUi({ loop: r })
  say({ loop: r })
}
export function setMetronome(on: boolean): void { setUi({ metronome: on }); say({ metronome: on }) }
/**
 * Record on: from standing still the metronome counts first, then the music starts. While it already plays,
 * recording begins at once. Record off during the count ends the count.
 */
export function toggleRecord(): void {
  const on = !ui().recording
  setUi({ recording: on })
  if (on && !live.playing) { if (ui().countIn > 0) { flush(); sendMode(); say({ countIn: ui().countIn }) } else play() }
  else if (!on && (live.count ?? 0) > 0) say('pause')
}
