// What the page does with what the program tells it about the microphone, and when it says so itself.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { type Bridge, useBridge } from '../../bridge'
import { emptyProject } from '../../model'
import type { Sample } from '../../model'
import { isDirty, load, project } from '../../store/doc'
import { newProject } from '../../store/files'
import { live } from '../../store/live'
import { setUi, ui } from '../../store/ui'
import { openMic, setVoice, startTake, startVoice, stopTake, takeBack, takeVoice, voice } from './state'

const sample = (id: number, frames = 48_000): Sample => ({ id, name: `Voice ${id}`, file: `samples/${id}.flac`, rate: 48_000, channels: 1, frames })
const PEAKS = 'AAAAAAAAAAA='
let said: string[] = []
let stops: (() => { sample: Sample; peaks: number[]; at: number | null } | null)[] = []

beforeEach(() => {
  said = []
  stops = []
  const log = (name: string) => (...args: unknown[]) => { said.push(args.length ? `${name} ${JSON.stringify(args)}` : name) }
  useBridge({
    voiceClose: log('close'), voiceBeat: log('beat'), voiceHear: log('hear'), transport: log('transport'),
    voiceOpen: async () => { said.push('open'); return { device: 'Made', rate: 48_000, latencyMs: 0 } },
    voiceRecord: async () => { said.push('record') },
    voiceStop: async () => { said.push('stop'); return stops.shift()?.() ?? null },
    voiceInputs: async () => [], voiceLeft: async () => { said.push('left'); return [] },
    voiceTakeBack: async () => ({ sample: sample(7, 48_000 * 60), peaks: [0, 0], more: [{ sample: sample(8, 48_000 * 30), peaks: [0, 0] }] }),
    setProject: async (_: unknown, rev: number) => ({ rev, notes: [] }),
  } as unknown as Bridge)
  load(emptyProject(), null, true)
  setVoice({ open: false, opening: false, recording: false, hear: false, clip: null, strip: 0 })
  live.playing = false
  live.at = 0
})
afterEach(() => { useBridge(null); vi.useRealTimers() })

const clips = () => project().playlist.clips.filter(c => c.what.kind === 'audio')

describe('what the program tells about the microphone', () => {
  it('a take that ended by itself lies in the song, and the list of takes is read again', () => {
    setVoice({ open: true, recording: true })
    takeVoice({ ended: { sample: sample(3), peaks: PEAKS, at: 3840, why: 'The take reached the longest a take can be.' } })
    expect(clips().map(c => [c.at, c.what.kind === 'audio' && c.what.sample])).toEqual([[3840, 3]])
    expect(voice().recording).toBe(false)
    expect(said).toContain('left')
    expect(said).toContain('transport ["pause"]')
  })
  it('a microphone that went away by itself is shown as off at once, with hearing off', () => {
    setVoice({ open: true, recording: true, hear: true })
    takeVoice({ open: false, hear: false, why: 'The microphone was disconnected and is off now.' })
    expect([voice().open, voice().recording, voice().hear]).toEqual([false, false, false])
    expect(said).toContain('left')
  })
  it('whether the person hears themselves is what the program says, also after the page was loaded again', () => {
    takeVoice({ open: true, device: 'Made', hear: true })
    expect([voice().open, voice().hear]).toEqual([true, true])
    takeVoice({ open: true, device: 'Made', hear: false })
    expect(voice().hear).toBe(false)
  })
  it('"off" that came before the answer to "open it" stays the last word', async () => {
    // The microphone opens and is gone again (pulled out) before the page hears that it had opened.
    let answer: (v: { device: string; rate: number; latencyMs: number }) => void = () => {}
    useBridge({ voiceBeat: () => { said.push('beat') }, voiceLeft: async () => [], voiceInputs: async () => [], voiceOpen: () => new Promise(done => { answer = done }) } as unknown as Bridge)
    const opening = openMic()
    expect(voice().opening).toBe(true)
    takeVoice({ open: true, device: 'Made', hear: false })
    takeVoice({ open: false, hear: false, why: 'The microphone was disconnected and is off now.' })
    answer({ device: 'Made', rate: 48_000, latencyMs: 0 })
    await opening
    expect([voice().open, voice().opening]).toEqual([false, false])
    // Opened again, with nothing in between, it is on.
    const again = openMic()
    answer({ device: 'Made', rate: 48_000, latencyMs: 0 })
    await again
    expect(voice().open).toBe(true)
  })
  it('a take that cannot be written to the disk is said at once, and goes on', () => {
    setVoice({ open: true, recording: true })
    takeVoice({ open: true, device: 'Made', recording: true, trouble: 'The take cannot be written to the disk.' })
    expect(ui().toast).toMatchObject({ text: 'The take cannot be written to the disk.', kind: 'error' })
    expect([voice().open, voice().recording]).toEqual([true, true])
  })
  it('the page answers the messages of an open microphone once a second, without a clock of its own', () => {
    vi.useFakeTimers()
    vi.setSystemTime(10_000_000)
    const from = performance.now() + 5000
    const clock = vi.spyOn(performance, 'now')
    for (let ms = 0; ms < 5000; ms += 40) { clock.mockReturnValue(from + ms); takeVoice({ open: true, device: 'Made' }) }
    clock.mockRestore()
    const beats = said.filter(x => x === 'beat').length
    expect(beats).toBeGreaterThanOrEqual(5)
    expect(beats).toBeLessThanOrEqual(6)
    takeVoice({ open: false })
    expect(said.filter(x => x === 'beat').length).toBe(beats)
  })
  it('a page that starts closes whatever microphone an earlier page left open, once', () => {
    startVoice()
    expect(said).toEqual(['close'])
    // The bar that holds the sign is drawn anew while a microphone is in use: that is no new page.
    setVoice({ open: true, recording: true })
    startVoice()
    expect(said).toEqual(['close'])
  })
  it('says every second that it is there while the microphone is open, and not otherwise', async () => {
    vi.useFakeTimers()
    startVoice()
    vi.advanceTimersByTime(3000)
    expect(said.filter(x => x === 'beat')).toHaveLength(0)
    await openMic()
    // Once at the moment it opens, so the program's patience starts from there.
    expect(said.filter(x => x === 'beat')).toHaveLength(1)
    said = []
    vi.advanceTimersByTime(3100)
    expect(said.filter(x => x === 'beat')).toHaveLength(3)
    takeVoice({ open: false })
    said = []
    vi.advanceTimersByTime(3000)
    expect(said).toEqual([])
  })
})

describe('a take and the song it belongs to', () => {
  it('another song comes in during a take: the take is stopped and put into this song before the question', async () => {
    startVoice()
    setVoice({ open: true, recording: true })
    stops.push(() => ({ sample: sample(4), peaks: [0, 0], at: 1920 }))
    said = []
    const answer = newProject()
    // The question about unsaved work stands open now: the take made the song unsaved.
    await vi.waitFor(() => expect(ui().ask).not.toBeNull())
    expect(said[0]).toBe('transport ["pause"]')
    expect(said).toContain('stop')
    expect(clips().map(c => c.at)).toEqual([1920])
    expect(isDirty()).toBe(true)
    ui().ask?.done('other')
    expect(await answer).toBe(false)
    expect(clips()).toHaveLength(1)
  })
  it('a pattern that goes round is stopped and the song plays instead, before the take begins', async () => {
    setVoice({ open: true })
    setUi({ mode: 'pattern', countIn: 0 })
    live.playing = true
    setTimeout(() => { live.playing = false }, 30)
    await startTake()
    const order = said.filter(x => x === 'record' || x.startsWith('transport'))
    expect(order).toEqual(['transport ["pause"]', 'transport [{"mode":"song"}]', 'transport [{"mode":"song"}]', 'record', 'transport ["play"]'])
    expect(ui().mode).toBe('song')
    expect(voice().recording).toBe(true)
  })
  it('a double click on Stop does not begin another take', async () => {
    setVoice({ open: true, recording: true })
    stops.push(() => ({ sample: sample(5), peaks: [0, 0], at: 0 }))
    const stop = stopTake()
    await startTake()
    await stop
    expect(said).not.toContain('record')
    expect(voice().recording).toBe(false)
    expect(clips()).toHaveLength(1)
  })
  it('a take without a place lies at the end of the song, and a long one that comes back lies there in its parts', async () => {
    setVoice({ open: true, recording: true })
    stops.push(() => ({ sample: sample(5), peaks: [0, 0], at: null }))
    live.at = 777
    await stopTake()
    expect(clips().map(c => c.at)).toEqual([0])
    await takeBack('old.take')
    const bar = 4 * 960
    const at = clips().map(c => c.at)
    expect(at[1]).toBe(bar)
    // A minute at 120 beats a minute is 120 beats: the second part begins where the first ends.
    expect(at[2]).toBe(bar + 120 * 960)
  })
})
