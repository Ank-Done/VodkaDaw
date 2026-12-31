// The stand-in for the program: a clock and no sound. It keeps time like the engine would, lets the meters move from
// the notes that would be playing, keeps files in the browser's own storage, and writes down every command it gets,
// so that a scripted session can check what the screens asked for.
import neonInk from './neon-ink.json'
import type { Bridge, EngineState, Events, FileEntry, TransportCmd } from '../bridge'
import { type Project, type Sample, PPQ, partOf, songEnd } from '../model'
import catalog from './catalog.json'
import { devSinger } from '../views/singer/link'

const FILE = 'vodkadaw.file:'
const RECOVER = 'vodkadaw.recover'
const RECENT = 'vodkadaw.recent'

export interface Call { cmd: string; args: unknown[]; at: number }
export interface DevBridge extends Bridge {
  /** Every command since the page opened, newest last. */
  calls: Call[]
  count(cmd: string): number
  /** Moves the clock by hand, for tests. */
  tick(ms: number): void
}

const store = (): Storage | null => { try { return globalThis.localStorage ?? null } catch { return null } }

export function devBridge(): DevBridge {
  const listeners: { [K in keyof Events]: Set<(e: Events[K]) => void> } = { engine: new Set(), export: new Set(), midi: new Set(), open: new Set(), sound: new Set(), claude: new Set() }
  const emit = <K extends keyof Events>(k: K, e: Events[K]) => { for (const fn of listeners[k]) fn(e) }
  const calls: Call[] = []
  const log = (cmd: string, ...args: unknown[]) => { calls.push({ cmd, args, at: Date.now() }); if (calls.length > 4000) calls.splice(0, 1000) }

  let project: Project | null = null
  let playing = false
  let at = 0
  let mode: { song: true } | { song: false; pattern: number } = { song: false, pattern: 1 }
  let loop: [number, number] | null = null
  const touched = new Map<number, number>() // channel -> level of a note played by hand, falling
  let exporting: ReturnType<typeof setInterval> | null = null
  let wasQuiet = false
  // The project as it is opened is no work to recover; only what comes after it is.
  let asOpened = true

  /** How loud each channel would be now: the newest note that has started, fading. */
  const levels = (p: Project): number[] => {
    const solo = p.channels.some(c => c.solo)
    const fade = PPQ * 0.75
    return p.channels.map(c => {
      let level = touched.get(c.id) ?? 0
      if (!playing || c.mute || (solo && !c.solo)) return level
      const look = (pattern: number, pos: number) => {
        const pat = p.patterns.find(x => x.id === pattern)
        if (!pat) return
        const local = ((pos % pat.len) + pat.len) % pat.len
        for (const n of partOf(pat, c.id)) {
          if (n.t > local) break
          const age = local - n.t
          if (age < n.d + fade) level = Math.max(level, n.v * (age < n.d ? 1 - 0.25 * (age / n.d) : 0.75 * (1 - (age - n.d) / fade)))
        }
      }
      if (!mode.song) look(mode.pattern, at)
      else for (const clip of p.playlist.clips) {
        if (clip.mute || p.playlist.lanes[clip.lane]?.mute || clip.what.kind !== 'pattern' || at < clip.at || at >= clip.at + clip.len) continue
        look(clip.what.pattern, at - clip.at + clip.from)
      }
      return level * 10 ** (c.volumeDb / 20)
    })
  }

  const state = (): EngineState => {
    const p = project
    if (!p) return { at, playing, load: 0, voices: 0, strips: [[0, 0]], channels: [] }
    const ch = levels(p)
    const sums = new Map<number, [number, number]>(p.mixer.map(s => [s.id, [0, 0]]))
    p.channels.forEach((c, i) => {
      const s = sums.get(c.strip) ?? sums.get(0)!
      s[0] = Math.hypot(s[0], ch[i]! * Math.min(1, 1 - c.pan))
      s[1] = Math.hypot(s[1], ch[i]! * Math.min(1, 1 + c.pan))
    })
    // Strips play into each other; the master hears them all. Rings are not followed further than the mixer is long.
    const soloed = p.mixer.some(s => s.solo && s.id !== 0)
    const out = new Map<number, [number, number]>()
    const feed = (id: number, depth: number): [number, number] => {
      const done = out.get(id)
      if (done) return done
      const s = p.mixer.find(x => x.id === id)!
      const sum: [number, number] = [...(sums.get(id) ?? [0, 0])]
      if (depth < p.mixer.length) for (const child of p.mixer) {
        if (child.id === id || child.id === 0 || child.out !== id) continue
        const c = feed(child.id, depth + 1)
        sum[0] = Math.hypot(sum[0], c[0]); sum[1] = Math.hypot(sum[1], c[1])
      }
      const g = s.mute || (soloed && id !== 0 && !s.solo) ? 0 : 10 ** (s.volumeDb / 20)
      const res: [number, number] = [Math.min(1.2, sum[0] * g * Math.min(1, 1 - s.pan)), Math.min(1.2, sum[1] * g * Math.min(1, 1 + s.pan))]
      out.set(id, res)
      return res
    }
    const strips = p.mixer.map(s => feed(s.id, 0))
    const voices = ch.filter(v => v > 0.02).length
    return { at, playing, load: playing ? 0.04 + voices * 0.012 : 0.01, voices, strips, channels: ch }
  }

  const advance = (ms: number) => {
    for (const [id, v] of touched) { const next = v * 0.5 ** (ms / 120); if (next < 0.01) touched.delete(id); else touched.set(id, next) }
    const p = project
    if (playing && p) {
      at += (ms / 60_000) * p.bpm * PPQ
      const end = mode.song ? Math.max(songEnd(p), p.beatsPerBar * PPQ) : (p.patterns.find(x => x.id === (mode as { pattern: number }).pattern)?.len ?? 4 * PPQ)
      const [from, to] = mode.song && loop ? loop : [0, end]
      if (at >= to) at = from + ((at - from) % Math.max(1, to - from))
    }
    // Like the program: 60 times a second while something moves, then one last picture of the silence.
    const quiet = !playing && touched.size === 0
    if (!quiet || !wasQuiet) emit('engine', state())
    wasQuiet = quiet
  }
  let last = typeof performance !== 'undefined' ? performance.now() : 0
  if (typeof window !== 'undefined') setInterval(() => { const now = performance.now(); advance(Math.min(100, now - last)); last = now }, 16)

  const recentList = (): FileEntry[] => { try { return JSON.parse(store()?.getItem(RECENT) ?? '[]') as FileEntry[] } catch { return [] } }

  const b: DevBridge = {
    real: false,
    calls,
    count: cmd => calls.filter(c => c.cmd === cmd).length,
    tick: advance,
    async start(lang) {
      log('start', lang)
      let recovered
      try { const raw = store()?.getItem(RECOVER); if (raw) recovered = JSON.parse(raw) } catch { /* a broken copy is no copy */ }
      return { catalog, settings: { folders: [] }, devices: ['(sin sonido / no sound)'], recovered }
    },
    async soundSettings(s) { log('sound_settings', s); return { device: s.device ?? '(sin sonido / no sound)', rate: 48_000, buffer: s.buffer ?? 256, latencyMs: ((s.buffer ?? 256) / 48_000) * 1000 + 3 } },
    async setProject(p, rev) {
      log('set_project', rev)
      project = p
      wasQuiet = false
      if (asOpened) asOpened = false
      else try { store()?.setItem(RECOVER, JSON.stringify({ project: p, at: Date.now() })) } catch { /* storage full: recovery is lost, the work is not */ }
      return { rev, notes: [] }
    },
    setParam(target, value) { log('set_param', target, value) },
    holdParam(target, on) { log('hold_param', target, on) },
    transport(cmd: TransportCmd) {
      log('transport', cmd)
      wasQuiet = false
      if (cmd === 'play') playing = true
      // The stand-in does not count: the music starts at once.
      else if (typeof cmd === 'object' && 'countIn' in cmd) playing = true
      else if (cmd === 'pause') playing = false
      else if (cmd === 'stop') { playing = false; at = mode.song && loop ? loop[0] : 0 }
      else if ('seek' in cmd) at = Math.max(0, cmd.seek)
      else if ('mode' in cmd) { mode = cmd.mode === 'song' ? { song: true } : { song: false, pattern: cmd.mode.pattern }; if (!playing) at = 0 }
      else if ('loop' in cmd) loop = cmd.loop
    },
    note(channel, note, velocity) { log('note', channel, note, velocity); if (velocity > 0) { touched.set(channel, Math.max(touched.get(channel) ?? 0, velocity)); wasQuiet = false } },
    audition(what) { log('audition', what) },
    async addSample(path) {
      log('add_sample', path)
      const id = (project?.samples.reduce((m, s) => Math.max(m, s.id), 0) ?? 0) + 1
      const name = path.split(/[\\/]/).pop()?.replace(/\.[^.]+$/, '') ?? 'sample'
      const sample: Sample = { id, name, file: `samples/${id}.flac`, rate: 44_100, channels: 2, frames: 44_100 * 2 }
      return { sample, peaks: fakePeaks(id, 256) }
    },
    async addSampleBytes(name, bytes) {
      log('add_sample_bytes', name, bytes.length)
      // The stand-in reads no sound: an empty file is its one broken one, so that the sentence for it can be seen.
      if (!bytes.length) throw new Error('The sound file is damaged.')
      return this.addSample(name)
    },
    async openProjectBytes(name, bytes) {
      log('open_project_bytes', name, bytes.length)
      asOpened = true
      return { project: JSON.parse(new TextDecoder().decode(bytes)), path: '' }
    },
    async peaks(sample, buckets) { return new Float32Array(fakePeaks(sample, buckets)) },
    async openProject(path) {
      log('open_project', path)
      if (path === 'demo:neon-ink') { asOpened = true; return { project: JSON.parse(JSON.stringify(neonInk)), path: '' } }
      const raw = store()?.getItem(FILE + path)
      if (!raw) throw new Error(`No file at ${path}`)
      asOpened = true
      store()?.removeItem(RECOVER)
      return { project: JSON.parse(raw), path }
    },
    async saveProject(p, path) {
      log('save_project', path)
      store()?.setItem(FILE + path, JSON.stringify(p))
      store()?.setItem(RECENT, JSON.stringify([{ name: p.name, path, date: Date.now(), bpm: p.bpm }, ...recentList().filter(r => r.path !== path)].slice(0, 12)))
      store()?.removeItem(RECOVER)
      return path
    },
    async askOpen(kind) { log('ask_open', kind); return kind === 'project' ? recentList()[0]?.path ?? null : null },
    async askSave(kind, name) { log('ask_save', kind, name); return `browser:/${name || 'song'}.${kind === 'project' ? 'vodka' : kind === 'game' ? 'rtsong' : kind === 'flac' ? 'flac' : kind === 'stems' ? 'stems' : 'wav'}` },
    async recent() { return recentList() },
    // One of the songs that come with the program, so the start page can be walked in a browser too.
    async demos() { return [{ name: neonInk.name, path: 'demo:neon-ink', bpm: neonInk.bpm }] },
    async browse(folder) { log('browse', folder); return [] },
    async export(_p, job) {
      log('export', job)
      let share = 0
      if (exporting) clearInterval(exporting)
      exporting = setInterval(() => {
        share = Math.min(1, share + 0.04)
        emit('export', share >= 1 ? { share: 1, done: true } : { share })
        if (share >= 1 && exporting) { clearInterval(exporting); exporting = null }
      }, 60)
    },
    stopExport() { log('stop_export'); if (exporting) { clearInterval(exporting); exporting = null; emit('export', { share: 0, done: true, error: 'stopped' }) } },
    async midiInputs() { return [] },
    async midiOpen(name) { log('midi_open', name); return name },
    midiTarget(channel) { log('midi_target', channel) },
    forgetFolder(folder) { log('forget_folder', folder) },
    linkAnswer(id, ok, error) { log('link_answer', id, ok, error) },
    linkSwitch(on) { log('link_switch', on) },
    singer: devSinger(),
    on(event, fn) { listeners[event].add(fn as never); return () => { listeners[event].delete(fn as never) } },
  }
  return b
}

/** A wave that looks like a sound: loud at the start, fading, the same every time for the same sample. */
function fakePeaks(seed: number, buckets: number): number[] {
  const out: number[] = []
  let x = seed * 9301 + 49297
  for (let i = 0; i < buckets; i++) {
    x = (x * 9301 + 49297) % 233280
    const a = (0.35 + 0.65 * (x / 233280)) * Math.exp(-3 * (i / buckets)) * (0.6 + 0.4 * Math.abs(Math.sin(i * 0.21 + seed)))
    out.push(-a, a)
  }
  return out
}
