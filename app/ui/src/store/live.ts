// What the engine tells 60 times a second: where the play line is and how loud everything is. It is kept outside
// React, because a meter must not make a panel think. Canvases read it when they draw; the few words that show it
// (bar and beat, load) ask a few times a second.
import { useEffect, useRef, useState } from 'react'
import type { EngineState } from '../bridge'

export const live: EngineState & { stamp: number } = { at: 0, playing: false, load: 0, voices: 0, strips: [], channels: [], count: 0, stamp: 0 }

export function takeEngineState(e: EngineState): void {
  live.at = e.at
  live.playing = e.playing
  live.load = e.load
  live.voices = e.voices
  live.strips = e.strips
  live.channels = e.channels
  live.count = e.count ?? 0
  live.stamp++
}

/** A value read from the live state, looked at again `hz` times a second. React only hears of it when it changed. */
export function useLive<T>(read: (s: EngineState) => T, hz = 12): T {
  const [value, setValue] = useState(() => read(live))
  const reader = useRef(read)
  reader.current = read
  useEffect(() => {
    const id = setInterval(() => setValue(prev => { const next = reader.current(live); return Object.is(prev, next) ? prev : next }), 1000 / hz)
    return () => clearInterval(id)
  }, [hz])
  return value
}

type Frame = (time: number) => void
const frames = new Set<Frame>()
let running = false
function loop(time: number): void {
  if (!frames.size) { running = false; return }
  for (const f of frames) f(time)
  requestAnimationFrame(loop)
}
/** One animation loop for the whole window. Every canvas joins it and decides for itself whether it has to draw. */
export function onFrame(f: Frame): () => void {
  frames.add(f)
  if (!running) { running = true; requestAnimationFrame(loop) }
  return () => { frames.delete(f) }
}
