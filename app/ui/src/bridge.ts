// The one door between the screens and the program. Every command and event of docs/plan.md goes through here and
// nowhere else. Inside the Tauri window the real program answers; in a plain browser a stand-in with a clock does
// (dev/bridge.ts), so screens can be built and photographed without the program and without a sound.
import type { Project, Sample, Target, Ticks } from './model'
import type { Lang } from './catalog'
import { type SingerLink, realSinger } from './views/singer/link'

export interface SoundNow { device: string; rate: number; buffer: number; latencyMs: number }
export interface Settings { device?: string; buffer?: number; folders?: string[]; gamesFolder?: string }
export interface Recovered { project: unknown; path?: string; at: string | number }
/** `open`: the path of a project file the program was started with (a double click on it). */
export interface StartInfo { catalog: unknown; settings: Settings; devices: string[]; recovered?: Recovered; open?: string }
export interface FileEntry { name: string; path: string; date?: string | number; bpm?: number }
export interface BrowseEntry { name: string; path: string; dir: boolean }

/** As the engine reads it: "play", {"seek": 960}, {"mode": "song"}, {"mode": {"pattern": 3}}, {"loop": [0, 3840]}, {"loop": null}, {"metronome": true}. */
export type TransportCmd =
  | 'play' | 'pause' | 'stop'
  /** Bars of metronome while the music stands still, then play. */
  | { countIn: number }
  | { seek: Ticks }
  | { mode: 'song' | { pattern: number } }
  | { loop: [Ticks, Ticks] | null }
  | { metronome: boolean }

export type ExportKind = 'wav16' | 'wav24' | 'wav32' | 'flac' | 'stems' | 'game'
export interface ExportJob { kind: ExportKind; path: string; range?: [Ticks, Ticks] }
/** What the browser asks to hear once, beside everything: a file, a sample of the project, a preset or a plain instrument on one note. */
export type Audition = { path: string } | { sample: number } | { preset: string; note?: number } | { unit: string; note?: number } | null

/** 60 times a second while something moves. One entry for each strip and each channel of the project, in the project's order. `latency` in seconds. */
export interface EngineState { at: Ticks; playing: boolean; load: number; voices: number; strips: [number, number][]; channels: number[]; latency?: number; /** Ticks left of a count-in; 0 or missing when none runs. */ count?: number }
/** What the microphone hears, about 25 times a second while it is open. `hz`: the pitch, 0 when nothing is sung. `lost`: it was pulled out or Windows took it away, with the sentence `why`. */
export interface VoiceNow {
  /** Missing only in a message that tells of a take that ended by itself (`ended`). */
  open?: boolean; device?: string; rate?: number; level?: number; peak?: number; hz?: number; recording?: boolean; seconds?: number
  /** Whether the person hears the microphone through the program: the program's own word, not the page's guess. */
  hear?: boolean
  /** With `open: false`: why the program let the microphone go by itself, in a sentence. */
  why?: string
  /** The take that runs cannot be written to the disk, in a sentence for the person. Said once, when it happens. */
  trouble?: string
  /**
   * A take ended without a press on Stop: it was as long as a take can be, the microphone was pulled out, or the
   * window is closing. It is a sound of the project already and wants its clip (`at` null: where the page's own
   * play line is). `failed`: it could not be made a sound, and waits in the list of takes that were not finished.
   */
  ended?: { sample?: Sample; peaks?: string; at?: Ticks | null; why: string; failed?: string }
}
/** A take that became a sound of the project. `at`: where in the song it belongs, in ticks. */
export interface VoiceTake { sample: Sample; peaks: number[]; at?: Ticks | null; /** The rest of a take that was too long for one sound, in order. */ more?: { sample: Sample; peaks: number[] }[] }
/** The pitch of a recording, measured every `hop` frames (`hz`, 0 where nothing is sung, and how loud it is there), and the notes it was cut into. */
export interface VoiceNotes { rate: number; frames: number; hop: number; hz: Float32Array; level: Float32Array; notes: { s: number; e: number; midi: number }[] }

export interface Events {
  voice: VoiceNow
  engine: EngineState
  export: { share: number; done?: boolean; error?: string }
  /** A key of the MIDI keyboard. velocity 0: it went up. `at`: where the song was, in ticks. `lost`: the keyboard was pulled out. */
  midi: { note?: number; velocity?: number; at?: Ticks; channel?: number; lost?: boolean }
  /** A project file was double-clicked while the program runs. */
  open: { path: string }
  sound: { lost?: boolean; device?: string }
  /** Claude's link: a request for the page to answer with `linkAnswer`, or how many helpers are connected. */
  claude: ClaudeAsk
}
/** One request of Claude's link (src-tauri/src/link.rs). `project` is data from outside: it is checked before use. */
export interface ClaudeAsk { id?: number; do?: 'get' | 'apply' | 'undo' | 'new' | 'open' | 'save'; project?: unknown; label?: string; rev?: number; path?: string; guests?: number }

export interface Bridge {
  /** True when the real program answers. */
  readonly real: boolean
  start(lang: Lang): Promise<StartInfo>
  soundSettings(s: { device?: string; buffer?: number }): Promise<SoundNow>
  setProject(project: Project, rev: number): Promise<{ rev: number; notes: string[] }>
  setParam(target: Target, value: number): void
  /** A hand takes a knob (true) or lets it go: while held, its line does not move it. Said again every half second while it lasts; the engine forgets a hold after two. */
  holdParam(target: Target, on: boolean): void
  transport(cmd: TransportCmd): void
  note(channel: number, note: number, velocity: number): void
  audition(what: Audition): void
  addSample(path: string): Promise<{ sample: Sample; peaks: number[] }>
  /** A sound that came as bytes (a file dropped on the window), with the name of its file. */
  addSampleBytes(name: string, bytes: Uint8Array): Promise<{ sample: Sample; peaks: number[] }>
  peaks(sample: number, buckets: number): Promise<Float32Array>
  openProject(path: string): Promise<{ project: unknown; path: string }>
  /** A project that came as bytes. It opens without a place on the disk. */
  openProjectBytes(name: string, bytes: Uint8Array): Promise<{ project: unknown; path: string }>
  saveProject(project: Project, path: string): Promise<string>
  askOpen(kind: 'project' | 'sound' | 'folder'): Promise<string | null>
  askSave(kind: ExportKind | 'project', name: string): Promise<string | null>
  recent(): Promise<FileEntry[]>
  demos(): Promise<FileEntry[]>
  browse(folder: string): Promise<BrowseEntry[]>
  export(project: Project, job: ExportJob): Promise<void>
  stopExport(): void
  midiInputs(): Promise<string[]>
  midiOpen(name: string | null): Promise<string | null | void>
  /** The channel a MIDI keyboard plays, said without a sound whenever another channel is taken in hand. */
  midiTarget(channel: number): void
  /** A folder of sounds leaves the list for good. */
  forgetFolder(folder: string): void
  /** The answer to a request of Claude's link: what it gives back, or the sentence why not. */
  linkAnswer(id: number, ok: unknown, error: string | null): void
  /** The switch for Claude's link. */
  linkSwitch(on: boolean): void
  /** The names of the microphones. Asking opens none of them. */
  voiceInputs(): Promise<string[]>
  /** Turns a microphone on: the named one, or the system's own. Only ever called from the button that says so. */
  voiceOpen(device: string | null): Promise<{ device: string; rate: number; latencyMs: number }>
  voiceClose(): void
  /** The page is there. Said every second while the microphone is open: without it the program lets the microphone go. */
  voiceBeat(): void
  /** Hearing oneself through the program, or not. */
  voiceHear(on: boolean): void
  /** Starts a take. `correctionMs`: later (above 0) or earlier than the program reckons. */
  voiceRecord(correctionMs: number): Promise<void>
  /** Ends the take. Null when nothing was recorded. */
  voiceStop(): Promise<VoiceTake | null>
  /** Takes that a crash left behind. */
  voiceLeft(): Promise<{ name: string; seconds: number }[]>
  voiceTakeBack(name: string): Promise<VoiceTake>
  voiceDrop(name: string): void
  voiceNotes(sample: number): Promise<VoiceNotes>
  /** The singing voice: a program outside that sings a line of notes with words (views/singer/link.ts). */
  readonly singer: SingerLink
  on<K extends keyof Events>(event: K, fn: (e: Events[K]) => void): () => void
}

/** base64 of little-endian f32, as the `peaks` command gives it. */
/** Text for a header of a request to the program: each byte of its UTF-8 as two hex digits, since a header carries no accents. */
export const hexOf = (text: string): string => Array.from(new TextEncoder().encode(text), b => b.toString(16).padStart(2, '0')).join('')

export function f32FromBase64(text: string): Float32Array {
  const bin = atob(text)
  const bytes = new Uint8Array(bin.length - (bin.length % 4))
  for (let i = 0; i < bytes.length; i++) bytes[i] = bin.charCodeAt(i)
  return new Float32Array(bytes.buffer)
}

async function realBridge(): Promise<Bridge> {
  const { invoke } = await import('@tauri-apps/api/core')
  const { listen } = await import('@tauri-apps/api/event')
  let turn = 0
  // Commands that give nothing back are not waited for, but a failure must not vanish: it is a sentence for a person.
  const fire = (cmd: string, args: Record<string, unknown>) => { invoke(cmd, args).catch(e => failed(String(e))) }
  return {
    real: true,
    start: lang => invoke('start', { language: lang }),
    soundSettings: s => invoke('sound_settings', { settings: s }),
    setProject: (project, rev) => invoke('set_project', { project, rev }),
    setParam: (target, value) => fire('set_param', { target, value }),
    holdParam: (target, on) => fire('hold_param', { target, on }),
    transport: cmd => fire('transport', { cmd }),
    note: (channel, note, velocity) => fire('note', { channel, note, velocity }),
    // Calls can overtake each other on their way; the number says which wish is the latest.
    audition: what => fire('audition', { what, turn: (turn = Math.max(turn + 1, Date.now())) }),
    addSampleBytes: async (name, bytes) => {
      const r = await invoke<{ sample: Sample; peaks: string }>('add_sample_bytes', bytes, { headers: { 'x-name': hexOf(name) } })
      return { sample: r.sample, peaks: Array.from(f32FromBase64(r.peaks)) }
    },
    openProjectBytes: (name, bytes) => invoke('open_project_bytes', bytes, { headers: { 'x-name': hexOf(name) } }),
    addSample: async path => {
      const r = await invoke<{ sample: Sample; peaks: string | number[] } | [Sample, { peaks: string | number[] }]>('add_sample', { path })
      const [sample, peaks] = Array.isArray(r) ? [r[0], r[1].peaks] : [r.sample, r.peaks]
      return { sample, peaks: typeof peaks === 'string' ? Array.from(f32FromBase64(peaks)) : peaks }
    },
    peaks: async (sample, buckets) => f32FromBase64(await invoke<string>('peaks', { sample, buckets })),
    openProject: async path => {
      const r = await invoke<{ project: unknown; path: string } | [unknown, string]>('open_project', { path })
      return Array.isArray(r) ? { project: r[0], path: r[1] } : r
    },
    saveProject: (project, path) => invoke('save_project', { project, path }),
    askOpen: kind => invoke('ask_open', { kind }),
    askSave: (kind, name) => invoke('ask_save', { kind, name }),
    recent: () => invoke('recent'),
    demos: () => invoke('demos'),
    browse: folder => invoke('browse', { folder }),
    export: (project, job) => invoke('export', { project, job }),
    stopExport: () => fire('stop_export', {}),
    midiInputs: () => invoke('midi_inputs'),
    midiOpen: name => invoke('midi_open', { name }),
    midiTarget: channel => fire('midi_target', { channel }),
    forgetFolder: folder => fire('forget_folder', { folder }),
    linkAnswer: (id, ok, error) => fire('link_answer', { id, ok, error }),
    linkSwitch: on => fire('link_switch', { on }),
    voiceInputs: () => invoke('voice_inputs'),
    voiceOpen: device => invoke('voice_open', { device }),
    voiceClose: () => fire('voice_close', {}),
    voiceBeat: () => fire('voice_beat', {}),
    voiceHear: on => fire('voice_hear', { on }),
    voiceRecord: correctionMs => invoke('voice_record', { correctionMs }),
    voiceStop: async () => {
      const r = await invoke<{ sample: Sample; peaks: string; at: number | null } | null>('voice_stop')
      return r && { sample: r.sample, peaks: Array.from(f32FromBase64(r.peaks)), at: r.at }
    },
    voiceLeft: () => invoke('voice_left'),
    voiceTakeBack: async name => {
      const r = await invoke<{ sample: Sample; peaks: string; more?: { sample: Sample; peaks: string }[] }>('voice_take_back', { name })
      return { sample: r.sample, peaks: Array.from(f32FromBase64(r.peaks)), more: (r.more ?? []).map(m => ({ sample: m.sample, peaks: Array.from(f32FromBase64(m.peaks)) })) }
    },
    voiceDrop: name => fire('voice_drop', { name }),
    voiceNotes: async sample => {
      const r = await invoke<{ rate: number; frames: number; hop: number; hz: string; level: string; notes: { s: number; e: number; midi: number }[] }>('voice_notes', { sample })
      return { ...r, hz: f32FromBase64(r.hz), level: f32FromBase64(r.level) }
    },
    singer: realSinger(invoke, listen),
    on: (event, fn) => {
      let off: (() => void) | null = null
      let closed = false
      void listen(event, e => fn(e.payload as never)).then(un => { if (closed) un(); else off = un })
      return () => { closed = true; off?.() }
    },
  }
}

let failed: (message: string) => void = message => console.error(message)
/** Where failures of commands that nobody waits for are shown. */
export const onFailure = (fn: (message: string) => void): void => { failed = fn }

let current: Bridge | null = null
/** The bridge of this window. Asked for once at start; after that `bridge()` gives it without waiting. */
export async function openBridge(): Promise<Bridge> {
  if (current) return current
  current = '__TAURI_INTERNALS__' in globalThis ? await realBridge() : (await import('./dev/bridge')).devBridge()
  return current
}
export function bridge(): Bridge {
  if (!current) throw new Error('The bridge is asked for before it is open')
  return current
}
/** For tests: a bridge of their own. */
export const useBridge = (b: Bridge | null): void => { current = b }
