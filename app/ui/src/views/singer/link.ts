// The screens' side of the singing voice: what the program is asked and what it answers (app/desk/src/sing).
// In a plain browser a stand-in answers, so the view can be built and photographed without the singing program.
import type { Sample, SungLang, SungNote } from '../../model'

export interface Voice { id: string; name: string; version: string; credit: string; terms: string; web: string }
export interface SingerInfo {
  found: boolean
  folder?: string | null
  /** The copy VodkaDaw downloaded itself. */
  ours: boolean
  voices: Voice[]
  busy: boolean
  fetching: boolean
  /** What a download would bring: from where, how large, and where the terms of its voice stand. `here`: it runs on this system. */
  package: { url: string; bytes: number; unpacked: number; sha256: string; terms: string; here: boolean }
}
export interface SingJob { name: string; bpm: number; lang: SungLang; voice: string; notes: SungNote[]; breath: number; power: number; vibrato: number }
/** `leadMs`: how much of the sound comes before the line's own start. */
export interface SungSound { sample: Sample; peaks: number[]; leadMs: number; ms: number }
export type SingStep = 'words' | 'sing' | 'take'
export type FetchStep = 'download' | 'check' | 'unpack'
export interface SingerNews { step?: SingStep; share?: number; fetch?: { step: FetchStep; share: number; done?: boolean; error?: string } }

export interface SingerLink {
  info(): Promise<SingerInfo>
  /** Asks the person for the folder of the singing program. Null when they close the question. */
  choose(): Promise<SingerInfo | null>
  sing(job: SingJob): Promise<SungSound>
  stop(): void
  fetch(): Promise<void>
  stopFetch(): void
  on(fn: (news: SingerNews) => void): () => void
}

type Invoke = <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>
type Listen = (event: string, fn: (e: { payload: unknown }) => void) => Promise<() => void>
const f32 = (text: string): number[] => { const bin = atob(text); const bytes = new Uint8Array(bin.length - (bin.length % 4)); for (let i = 0; i < bytes.length; i++) bytes[i] = bin.charCodeAt(i); return Array.from(new Float32Array(bytes.buffer)) }

export function realSinger(invoke: Invoke, listen: Listen): SingerLink {
  return {
    info: () => invoke('singer_status'),
    choose: () => invoke('singer_choose'),
    sing: async job => { const r = await invoke<Omit<SungSound, 'peaks'> & { peaks: string }>('sing', { job }); return { ...r, peaks: f32(r.peaks) } },
    stop: () => { void invoke('sing_stop').catch(() => {}) },
    fetch: () => invoke('singer_fetch'),
    stopFetch: () => { void invoke('singer_fetch_stop').catch(() => {}) },
    on: fn => {
      let off: (() => void) | null = null
      let closed = false
      void listen('singer', e => fn(e.payload as SingerNews)).then(un => { if (closed) un(); else off = un })
      return () => { closed = true; off?.() }
    },
  }
}

/** What the stand-in pretends. A scene sets `found` and reads `sung`. */
export const pretend = { found: false, sung: [] as SingJob[], ms: 900 }
const VOICE: Voice = { id: 'Chiaki', name: 'CHiAKi', version: 'v1.8.3', credit: 'Vocal: CHiAKi (DiffSinger)', terms: 'Credit the voice in any wording, for example "Vocal: CHiAKi (DiffSinger)".\nDo not pass the voice off as your own or as a real person.\nDo not share the voice files; share a link to the official page.', web: 'https://chiaki.ch/en/character/chiaki#chiaki-terms' }

export function devSinger(): SingerLink {
  // A scripted session reaches the stand-in here.
  (globalThis as { __vodkadawSinger?: typeof pretend }).__vodkadawSinger = pretend
  const heard = new Set<(n: SingerNews) => void>()
  const tell = (n: SingerNews) => { for (const fn of heard) fn(n) }
  let stopped = false
  let next = 9000
  const info = (): SingerInfo => ({
    found: pretend.found, folder: pretend.found ? 'C:\\Users\\you\\AppData\\Roaming\\VodkaDaw\\singer\\app' : null, ours: pretend.found, voices: pretend.found ? [VOICE] : [], busy: false, fetching: false,
    package: { url: 'https://github.com/chiakich/OpenUtau-chiaki/releases/download/v1.4.0/OpenUtau-Chiaki-win-x64-Portable.zip', bytes: 622_303_203, unpacked: 859_174_922, sha256: 'e8599a54a44076b5ed879c0a8c410739bd8d69477363a2ffa3d5bb3c3a791c03', terms: VOICE.web, here: true },
  })
  const wait = (ms: number) => new Promise(done => setTimeout(done, ms))
  return {
    info: async () => info(),
    choose: async () => null,
    async sing(job) {
      stopped = false
      pretend.sung.push(job)
      for (let i = 1; i <= 6; i++) { await wait(pretend.ms / 6); if (stopped) throw new Error('stopped'); tell({ step: i < 2 ? 'words' : 'sing', share: i / 7 }) }
      const end = job.notes.reduce((m, n) => Math.max(m, n.t + n.d), 0)
      const lead = 240_000 / job.bpm
      const ms = lead + (end / 960) * (60_000 / job.bpm) + 100
      const id = next++
      return { sample: { id, name: job.name, file: `samples/${id}.flac`, rate: 44_100, channels: 1, frames: Math.round(ms * 44.1) }, peaks: Array.from({ length: 512 }, (_, i) => (i % 2 ? 1 : -1) * (i < 512 * (lead / ms) ? 0 : 0.2 + 0.5 * Math.abs(Math.sin(i / 9)))), leadMs: lead, ms }
    },
    stop: () => { stopped = true },
    async fetch() {
      stopped = false
      void (async () => {
        for (let i = 0; i <= 20; i++) { await wait(120); if (stopped) { tell({ fetch: { step: 'download', share: 0, error: 'stopped' } }); return } tell({ fetch: { step: i < 16 ? 'download' : i < 18 ? 'check' : 'unpack', share: i / 20 } }) }
        pretend.found = true
        tell({ fetch: { step: 'unpack', share: 1, done: true } })
      })()
    },
    stopFetch: () => { stopped = true },
    on: fn => { heard.add(fn); return () => { heard.delete(fn) } },
  }
}
