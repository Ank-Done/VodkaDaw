// What the voice view knows that is not the project: whether the microphone is open, what it hears, which
// recording is on the table, and what the program found in it. What the microphone hears changes 25 times a
// second, so it is kept outside React, as the meters are; the few things a panel shows are in a small store.
import { create } from 'zustand'
import { type VoiceNotes, type VoiceNow, bridge, f32FromBase64 } from '../../bridge'
import { t } from '../../i18n'
import type { Clip, Project, Sample, TuneNote } from '../../model'
import { addAudioClip } from '../../store/actions/samples'
import { mapWhere } from '../../store/actions/util'
import { edit, project } from '../../store/doc'
import { beforeLeaving } from '../../store/files'
import { live } from '../../store/live'
import { keepPeaks } from '../../store/peaks'
import { flush } from '../../store/sync'
import { pause, sendMode, setMode } from '../../store/transport'
import { toast, ui } from '../../store/ui'
import { type Found, midiOf, toKeep } from './ops'

/** How many seconds of the voice the picture shows, and how often a second its pitch is written down. */
export const TRAIL_SECONDS = 8
export const TRAIL_HZ = 50
const TRAIL = TRAIL_SECONDS * TRAIL_HZ

/** What the microphone hears now, and the tone of the last seconds (note numbers, 0 where nothing was sung). */
export const heard = { level: 0, peak: 0, hold: 0, hz: 0, seconds: 0, trail: new Float32Array(TRAIL), head: 0, last: 0 }

export interface Voice {
  /** The microphone, or a recording that is in the song. */
  mode: 'mic' | 'clip'
  open: boolean
  /** Between the press on the button and the answer of the system. */
  opening: boolean
  device: string
  /** The microphone to open: empty for the one the system uses. */
  wanted: string
  inputs: string[]
  hear: boolean
  recording: boolean
  /** Milliseconds a take is moved by: later above 0, earlier below. */
  correction: number
  /** The mixer strip takes play through. */
  strip: number
  /** Why the microphone is not open, in a sentence, when it was asked for and did not come. */
  why: string
  left: { name: string; seconds: number }[]
  /** The clip on the table. */
  clip: number | null
  sel: ReadonlySet<number>
  /** Counts what arrived from the program, so that pictures are drawn again. */
  stamp: number
}

const PREFS = 'vodkadaw.voice'
function kept(): Partial<Voice> {
  try {
    const raw = JSON.parse(globalThis.localStorage?.getItem(PREFS) ?? '{}') as Partial<Voice>
    return { ...(typeof raw.correction === 'number' && Math.abs(raw.correction) <= 500 ? { correction: Math.round(raw.correction) } : {}), ...(typeof raw.wanted === 'string' ? { wanted: raw.wanted.slice(0, 200) } : {}) }
  } catch { return {} }
}
export const useVoice = create<Voice>(() => ({ mode: 'mic', open: false, opening: false, device: '', wanted: '', inputs: [], hear: false, recording: false, correction: 0, strip: 0, why: '', left: [], clip: null, sel: new Set(), stamp: 0, ...kept() }))
export const voice = useVoice.getState
export const setVoice = useVoice.setState
useVoice.subscribe((s, old) => {
  if (s.correction === old.correction && s.wanted === old.wanted) return
  try { globalThis.localStorage?.setItem(PREFS, JSON.stringify({ correction: s.correction, wanted: s.wanted })) } catch { /* a private window remembers nothing */ }
})

/** What the program tells about the microphone. Called for every `voice` event. */
export function takeVoice(e: VoiceNow): void {
  const s = voice()
  if (e.ended) { takeEnded(e.ended); return }
  if (!e.open) {
    saidOff = true
    heard.level = heard.peak = heard.hz = 0
    // The program let the microphone go by itself and says why: it was pulled out, or Windows took it away.
    if (e.why) toast(e.why, 'error')
    if (s.open || s.opening || s.recording || s.hear) setVoice({ open: false, opening: false, recording: false, hear: false })
    // A take that was running then is on the disk: the list of takes that were not finished shows it at once.
    if (e.why) void lookAround()
    return
  }
  saidOff = false
  // The take goes on in memory only: the person reads that now, while they can still stop it and keep it.
  if (e.trouble) toast(e.trouble, 'error')
  heard.level = e.level ?? 0
  heard.peak = e.peak ?? 0
  heard.hold = Math.max(heard.peak, heard.hold * 0.93)
  heard.hz = e.hz ?? 0
  heard.seconds = e.seconds ?? 0
  // The trail moves with the clock, not with the messages: one that comes late leaves no hole and no jump.
  const now = performance.now()
  const steps = heard.last ? Math.min(TRAIL, Math.max(1, Math.round(((now - heard.last) / 1000) * TRAIL_HZ))) : 1
  const midi = heard.hz > 0 ? midiOf(heard.hz) : 0
  // Between two messages the voice went from one tone to the next: the line goes there straight, not in a step.
  const before = heard.trail[(heard.head + TRAIL - 1) % TRAIL]!
  const slide = midi > 0 && before > 0 && Math.abs(midi - before) < 5
  for (let k = 0; k < steps; k++) { heard.trail[heard.head] = slide ? before + ((midi - before) * (k + 1)) / steps : midi; heard.head = (heard.head + 1) % TRAIL }
  heard.last = now
  answer(now)
  // Whether the person hears themselves is the program's word: a page that was loaded again must not show "off"
  // over a microphone that plays through the speakers.
  const hear = e.hear ?? s.hear
  if (!s.open || s.device !== (e.device ?? s.device) || s.recording !== !!e.recording || s.hear !== hear) setVoice({ open: true, opening: false, device: e.device ?? s.device, recording: !!e.recording, hear })
}

/** A take ended without a press on Stop. It lies in the song as one that was stopped, and the person reads why. */
function takeEnded(e: NonNullable<VoiceNow['ended']>): void {
  setVoice({ recording: false })
  pause()
  if (e.sample && e.peaks) putTake(e.sample, Array.from(f32FromBase64(e.peaks)), e.at ?? endOfSong(), t('undo.voiceTake'), true)
  toast(e.failed ? `${e.why} ${e.failed}` : e.why, 'error')
  void lookAround()
}

/**
 * The last word of the program about the microphone was "off". The answer to "open it" can come after that word
 * (the microphone was pulled out in the same moment, or the program let it go): then it is off, whatever the
 * answer says.
 */
let saidOff = false
let answered = 0
/**
 * Each second the page answers the program's own messages with "I am here". A clock of the page is not enough:
 * the clocks of a minimised window run once a minute after a while, and a long take would be ended by it. Messages
 * from the program are not slowed down.
 */
function answer(now: number): void {
  if (now - answered < 900 && now >= answered) return
  answered = now
  bridge().voiceBeat()
}

let beat: ReturnType<typeof setInterval> | null = null
let started = false
/**
 * Called when the top bar comes up. The first time is the start of the page: a page that was loaded again finds
 * the microphone as the old page left it, maybe open. It is closed, and opens again only by the button; a take
 * that was running stays on the disk. Later calls (the bar is drawn anew) must not close a microphone in use.
 */
export function startVoice(): void {
  // While the microphone is open the page says every second that it is there. A page that hangs, dies or is
  // loaded again stops saying so, and the program lets the microphone go: nobody is listened to behind a dead window.
  if (beat !== null) clearInterval(beat)
  beat = setInterval(() => { if (voice().open || voice().opening) bridge().voiceBeat() }, 1000)
  if (started) return
  started = true
  bridge().voiceClose()
  // Another song is about to come in: a take that runs belongs to this one, and is put into it first.
  beforeLeaving(async () => { if (voice().recording) await stopTake() })
}
/** The tone the trail holds `back` steps ago: 0 is the newest. */
export const trailAt = (back: number): number => heard.trail[(((heard.head - 1 - back) % TRAIL) + TRAIL) % TRAIL]!

/** The list of microphones and the takes a crash left. Looking opens no microphone. */
export async function lookAround(): Promise<void> {
  const [inputs, left] = await Promise.all([bridge().voiceInputs().catch(() => [] as string[]), bridge().voiceLeft().catch(() => [])])
  setVoice({ inputs, left })
}

/** The button that says so was pressed: the microphone opens. */
export async function openMic(): Promise<void> {
  if (voice().open || voice().opening) return
  setVoice({ opening: true, why: '' })
  heard.trail.fill(0)
  heard.last = 0
  saidOff = false
  try {
    const now = await bridge().voiceOpen(voice().wanted || null)
    if (saidOff) { setVoice({ open: false, opening: false, hear: false }); return }
    bridge().voiceBeat()
    setVoice({ open: true, opening: false, device: now.device, hear: false })
  } catch (e) {
    setVoice({ open: false, opening: false, why: String(e instanceof Error ? e.message : e) })
  }
}
/** The microphone closes. A take that runs is brought into the song first: closing must not cost a recording. */
export async function closeMic(): Promise<void> {
  if (voice().recording) await stopTake()
  if (!voice().open && !voice().opening) return
  bridge().voiceClose()
  setVoice({ open: false, opening: false, hear: false, recording: false })
}
export function setHear(on: boolean): void {
  if (!voice().open) return
  bridge().voiceHear(on)
  setVoice({ hear: on })
}

/**
 * A take begins. The song plays with it, after the count-in that recording notes has too, so that the voice has
 * something to sing to; while the song already plays, the take begins at once.
 */
export async function startTake(): Promise<void> {
  const s = voice()
  if (!s.open || s.recording || starting || stopping) return
  starting = true
  try {
    // A take lies in the song, so the song is what plays. A pattern that goes round is stopped first: its place
    // says nothing about where in the song the voice belongs.
    const rolling = live.playing && ui().mode === 'song'
    if (!rolling) {
      if (live.playing) { pause(); await until(() => !live.playing, 600) }
      setMode('song')
      flush()
      sendMode()
    }
    try { await bridge().voiceRecord(s.correction) } catch (e) { toast(String(e instanceof Error ? e.message : e), 'error'); return }
    setVoice({ recording: true })
    if (!rolling) bridge().transport(ui().countIn > 0 ? { countIn: ui().countIn } : 'play')
  } finally { starting = false }
}
let starting = false
/** A take is on its way into the song. The button says Record again already: a double click on Stop must not begin another. */
let stopping = false
/** Waits until something is so, looking every few milliseconds, and no longer than `ms`. */
function until(is: () => boolean, ms: number): Promise<void> {
  return new Promise(done => {
    const from = performance.now()
    const look = () => { if (is() || performance.now() - from >= ms) done(); else setTimeout(look, 15) }
    look()
  })
}
/** The first bar line after everything that is in the song. */
function endOfSong(): number {
  const p = project(), bar = p.beatsPerBar * 960
  return Math.ceil(p.playlist.clips.reduce((m, c) => Math.max(m, c.at + c.len), 0) / bar) * bar
}
/** The take ends and lies in the song as a clip of its own, on the strip that was chosen. One step of undo. */
export async function stopTake(): Promise<void> {
  if (!voice().recording) return
  stopping = true
  setVoice({ recording: false })
  pause()
  try {
    const take = await bridge().voiceStop()
    if (!take) { toast(t('voice.nothing')); return }
    // No place: the song never played during the take, and the program does not know where its play line stood.
    if (take.at === null || take.at === undefined) toast(t('voice.atEnd'))
    putTake(take.sample, take.peaks, take.at ?? endOfSong(), t('undo.voiceTake'), take.at === null || take.at === undefined)
  } catch (e) { toast(String(e instanceof Error ? e.message : e), 'error') } finally { stopping = false }
}
function putTake(sample: Sample, peaks: number[], at: number, label: string, quiet = false): void {
  keepPeaks(sample.id, peaks)
  const before = new Set(project().playlist.clips.map(c => c.id))
  const strip = project().mixer.some(m => m.id === voice().strip) ? voice().strip : 0
  if (!edit(label, p => addAudioClip(p, sample, Math.max(0, Math.round(at)), strip))) return
  const made = project().playlist.clips.find(c => !before.has(c.id))
  if (made) setVoice({ clip: made.id, sel: new Set() })
  if (!quiet) toast(t('voice.taken', { name: sample.name }))
}
/** A take that a crash left on the disk comes into the song, at its end: where it was sung is not known any more. */
export async function takeBack(name: string): Promise<void> {
  try {
    const take = await bridge().voiceTakeBack(name)
    const parts = [{ sample: take.sample, peaks: take.peaks }, ...(take.more ?? [])]
    // A take that was too long for one sound comes as several, one right after the other.
    let at = endOfSong()
    for (const part of parts) {
      putTake(part.sample, part.peaks, at, t('undo.voiceBack'), parts.length > 1)
      at += Math.round((part.sample.frames / Math.max(1, part.sample.rate)) * (project().bpm / 60) * 960)
    }
    if (parts.length > 1) toast(t('voice.backParts', { n: parts.length }))
  } catch (e) { toast(String(e instanceof Error ? e.message : e), 'error') }
  void lookAround()
}
export function dropLeft(name: string): void {
  bridge().voiceDrop(name)
  setVoice({ left: voice().left.filter(l => l.name !== name) })
}

// ---- recordings on the table ----

const found = new Map<string, VoiceNotes | 'asked' | 'failed'>()
/**
 * What the program found in a sound: asked for once, and the picture drawn again when it comes. Kept by the
 * sound's number, file and length, since another project may use the same number for another sound.
 */
export function notesFor(sample: Sample): VoiceNotes | 'asked' | 'failed' {
  const name = `${sample.id}:${sample.file}:${sample.frames}`
  const have = found.get(name)
  if (have) return have
  found.set(name, 'asked')
  const came = (what: VoiceNotes | 'failed') => { found.set(name, what); setVoice({ stamp: voice().stamp + 1 }) }
  bridge().voiceNotes(sample.id).then(came, e => { came('failed'); toast(String(e instanceof Error ? e.message : e), 'error') })
  return 'asked'
}

export type SoundClip = Clip & { what: Extract<Clip['what'], { kind: 'audio' }> }
export const soundClips = (): SoundClip[] => project().playlist.clips.filter((c): c is SoundClip => c.what.kind === 'audio')
export const clipOnTable = (): SoundClip | undefined => soundClips().find(c => c.id === voice().clip)

/** Opens a recording of the song in the editor. */
export function tuneClip(id: number): void {
  setVoice({ mode: 'clip', clip: id, sel: new Set() })
}

/** The notes of a clip, written into a project. Where nothing changes, the same project comes back. */
export function withTune(p: Project, id: number, notes: readonly TuneNote[], sung: readonly Found[]): Project {
  const tune = toKeep(notes, sung)
  const clips = mapWhere(p.playlist.clips, c => c.id === id && c.what.kind === 'audio', c => {
    if (c.what.kind !== 'audio') return c
    const { tune: was, ...plain } = c.what
    if (JSON.stringify(was ?? null) === JSON.stringify(tune ?? null)) return c
    return { ...c, what: tune ? { ...plain, tune } : plain }
  })
  return clips === p.playlist.clips ? p : { ...p, playlist: { ...p.playlist, clips } }
}
