import { describe, expect, it } from 'vitest'
import { readCatalog } from '../catalog'
import raw from '../dev/catalog.json'
import { type Project, emptyProject, newChannel } from '../model'
import { checkProject } from '../model/check'
import { isStepPart } from '../store/actions/notes'
import { type MidiPlace, EVERY_SOUND, addMidi, drumOf, soundOf } from './arrange'
import { byName } from './names'
import { MidiError, type MidiSong, readMidi } from './read'

// ---- small files, written byte by byte as the standard says ----
const u16 = (v: number) => [v >> 8, v & 255]
const u32 = (v: number) => [v >>> 24, (v >> 16) & 255, (v >> 8) & 255, v & 255]
const text = (s: string) => [...new TextEncoder().encode(s)]
const long = (v: number): number[] => (v < 128 ? [v] : [...long(v >> 7).map(x => x | 128), v & 127])
const chunk = (id: string, body: number[]) => [...text(id), ...u32(body.length), ...body]
/** Each event with the time since the one before it. */
const track = (...events: [wait: number, ...bytes: number[]][]) => chunk('MTrk', [...events.flatMap(([wait, ...bytes]) => [...long(wait), ...bytes]), 0, 0xff, 0x2f, 0])
const file = (ppq: number, ...tracks: number[][]) => new Uint8Array([...chunk('MThd', [...u16(tracks.length > 1 ? 1 : 0), ...u16(tracks.length), ...u16(ppq)]), ...tracks.flat()])
const named = (s: string): [number, ...number[]] => [0, 0xff, 3, text(s).length, ...text(s)]
const tempo = (bpm: number) => { const us = Math.round(60_000_000 / bpm); return [0xff, 0x51, 3, us >> 16, (us >> 8) & 255, us & 255] }
const fault = (b: Uint8Array): string => { try { readMidi(b); return 'read' } catch (e) { return e instanceof MidiError ? e.code : String(e) } }

describe('reading a MIDI file', () => {
  it('reads name, instrument, tempo, bar and notes of each track', () => {
    const song = readMidi(file(480,
      track([0, ...tempo(140)], [0, 0xff, 0x58, 4, 3, 2, 24, 8]),
      track(named('Bajo ñ'), [0, 0xc1, 38], [0, 0xb1, 7, 90], [0, 0xb1, 10, 0], [0, 0x91, 40, 127], [240, 0x81, 40, 0], [240, 0x91, 43, 64], [480, 0x91, 43, 0]),
    ))
    expect(song).toEqual({
      ppq: 480, bpm: 140, tempos: 1, beatsPerBar: 3,
      lines: [{ name: 'Bajo ñ', channel: 1, program: 38, volume: 90, pan: 0, notes: [{ t: 0, d: 240, n: 40, v: 1 }, { t: 480, d: 480, n: 43, v: 64 / 127 }] }],
    } satisfies MidiSong)
  })
  it('goes on when a message leaves out what kind it is, and over messages that are none of its business', () => {
    const song = readMidi(file(96, track([0, 0x90, 60, 100], [48, 60, 0], [0, 0xf0, 3, 1, 2, 0xf7], [0, 0xe0, 0, 64], [0, 0x90, 62, 100], [48, 62, 0])))
    expect(song.lines[0]!.notes.map(n => [n.t, n.d, n.n])).toEqual([[0, 48, 60], [48, 48, 62]])
  })
  it('takes the channels of a file with one track apart', () => {
    const song = readMidi(file(96, track(named('La canción entera'), [0, 0x90, 60, 90], [0, 0x99, 36, 90], [24, 0x99, 36, 0], [72, 0x80, 60, 0])))
    expect(song.lines.map(l => [l.channel, l.name, l.notes.length])).toEqual([[0, '', 1], [9, '', 1]])
  })
  it('lets the pedal hold what was let go, until it comes up', () => {
    const song = readMidi(file(96, track([0, 0xb0, 64, 127], [0, 0x90, 60, 90], [10, 0x80, 60, 0], [86, 0xb0, 64, 0], [0, 0x90, 62, 90], [10, 0x80, 62, 0])))
    expect(song.lines[0]!.notes.map(n => n.d)).toEqual([96, 10])
  })
  it('ends a note that is struck again, and one that nobody lets go', () => {
    const song = readMidi(file(96, track([0, 0x90, 60, 90], [30, 0x90, 60, 90], [50, 0xb0, 1, 0])))
    expect(song.lines[0]!.notes.map(n => [n.t, n.d])).toEqual([[0, 30], [30, 50]])
  })
  it('takes the tempo that lasts longest and counts how many there are', () => {
    const song = readMidi(file(96, track([0, ...tempo(90)], [96, ...tempo(128)], [0, 0x90, 60, 90], [960, 0x80, 60, 0], [0, ...tempo(60)])))
    expect([song.bpm, song.tempos]).toEqual([128, 2])
    // A hair of difference is no change that anybody hears.
    expect(readMidi(file(96, track([0, ...tempo(128)], [96, ...tempo(128.6)], [0, 0x90, 60, 90], [960, 0x80, 60, 0]))).tempos).toBe(1)
  })
  it('means 120 in four when the file says nothing, and leaves a bar alone that this program does not have', () => {
    const quiet = readMidi(file(96, track([0, 0x90, 60, 90], [96, 0x80, 60, 0])))
    expect([quiet.bpm, quiet.beatsPerBar]).toEqual([120, 4])
    expect(readMidi(file(96, track([0, 0xff, 0x58, 4, 7, 3, 24, 8], [0, 0x90, 60, 90], [96, 0x80, 60, 0]))).beatsPerBar).toBe(4)
    expect(readMidi(file(96, track([0, 0xff, 0x58, 4, 6, 3, 24, 8], [0, 0x90, 60, 90], [96, 0x80, 60, 0]))).beatsPerBar).toBe(3)
  })
  it('hears the instrument that another track names for the channel', () => {
    const song = readMidi(file(96, track([0, 0xc2, 48]), track([0, 0x92, 60, 90], [96, 0x82, 60, 0])))
    expect(song.lines[0]!.program).toBe(48)
  })
  it('finds the file inside its coat', () => {
    const inside = [...file(96, track([0, 0x90, 60, 90], [96, 0x80, 60, 0]))]
    const le = (v: number) => u32(v).reverse()
    expect(readMidi(new Uint8Array([...text('RIFF'), ...le(inside.length + 12), ...text('RMID'), ...text('data'), ...le(inside.length), ...inside])).lines).toHaveLength(1)
  })
  it('says what is wrong with a file that is none', () => {
    expect(fault(new Uint8Array())).toBe('notMidi')
    expect(fault(new Uint8Array(text('MThd')))).toBe('notMidi')
    expect(fault(new Uint8Array(text('ID3 and then a whole song in sound')))).toBe('notMidi')
    expect(fault(file(0xe728, track([0, 0x90, 60, 90])))).toBe('clock')
    expect(fault(file(96, track(named('vacío'))))).toBe('noNotes')
  })
  it('never hangs or breaks on a file that is cut off or scrambled', () => {
    const whole = file(480, track([0, ...tempo(140)]), track(named('a'), [0, 0xc1, 38], [0, 0x91, 40, 127], [240, 0x81, 40, 0], [240, 0x91, 43, 64], [480, 0x91, 43, 0]))
    for (let n = 0; n <= whole.length; n++) expect(['read', 'notMidi', 'noNotes']).toContain(fault(whole.slice(0, n)))
    // The same strange bytes every time.
    let x = 7
    const next = () => (x = (x * 48271) % 2147483647)
    for (let round = 0; round < 3000; round++) {
      const bad = whole.slice()
      for (let k = 0; k < 4; k++) bad[14 + (next() % (bad.length - 14))] = next() & 255
      expect(['read', 'notMidi', 'noNotes']).toContain(fault(bad))
    }
  })
})

const catalog = readCatalog(raw)
const line = (over: Partial<MidiSong['lines'][number]>): MidiSong['lines'][number] => ({ name: '', channel: 0, program: 0, volume: 100, pan: 64, notes: [{ t: 0, d: 480, n: 60, v: 0.8 }], ...over })
const song = (over: Partial<MidiSong>): MidiSong => ({ ppq: 480, bpm: 140, tempos: 1, beatsPerBar: 4, lines: [line({})], ...over })
const put = (p: Project, s: MidiSong, place: MidiPlace = { on: 'song', at: 0 }) => addMidi(p, s, place, { catalog, lang: 'es', name: 'Mi canción' })

describe('a MIDI song in the project', () => {
  it('has a preset of ours for every instrument and every drum', () => {
    for (const id of EVERY_SOUND) expect(catalog.presets.some(x => x.id === id), id).toBe(true)
    for (let i = 0; i < 128; i++) { expect(EVERY_SOUND).toContain(soundOf(i)); expect(EVERY_SOUND).toContain(drumOf(i).preset) }
  })
  it('gives an empty project its tempo, its bar and its name, and leaves a begun one as it is', () => {
    const empty = put(emptyProject(), song({ beatsPerBar: 3 })).project
    expect([empty.name, empty.bpm, empty.beatsPerBar]).toEqual(['Mi canción', 140, 3])
    expect(empty.mixer[0]!.slots.map(s => s.kind)).toEqual(['limiter'])
    const mine = emptyProject('La mía')
    mine.channels = [newChannel(1, 'Bombo', '#ffffff', 'drum')]
    mine.patterns[0]!.parts = { 1: [{ t: 0, d: 240, n: 60, v: 1 }] }
    const both = put(mine, song({ beatsPerBar: 3 })).project
    expect([both.name, both.bpm, both.beatsPerBar]).toEqual(['La mía', 120, 4])
    expect(both.patterns[0]).toBe(mine.patterns[0])
  })
  it('makes one instrument, one pattern and one lane of each line, the drums on top', () => {
    const { project: p, instruments, bars } = put(emptyProject(), song({ lines: [
      line({ name: 'Lead', program: 81 }),
      line({ channel: 1, program: 33, notes: [{ t: 0, d: 480, n: 33, v: 1 }, { t: 1920 * 2, d: 480, n: 36, v: 1 }] }),
      line({ channel: 9, notes: [{ t: 0, d: 10, n: 36, v: 1 }, { t: 480, d: 10, n: 38, v: 1 }, { t: 960, d: 10, n: 42, v: 0.5 }, { t: 1440, d: 10, n: 46, v: 0.5 }] }),
    ] }))
    expect([instruments, bars]).toEqual([6, 3])
    expect(p.channels.map(c => [c.name, c.instrument.preset, c.choke])).toEqual([
      ['Bombo', 'drum.kick', 0], [expect.any(String), 'drum.snare', 0], [expect.any(String), 'drum.closed-hat', 1], [expect.any(String), 'drum.open-hat', 1],
      ['Lead', 'lead.sierra', 0], ['Bajo de dedos', 'bass.dedos', 0],
    ])
    expect(p.playlist.clips.map(c => [c.lane, c.at, c.len])).toEqual([[0, 0, 3840], [1, 0, 3840], [2, 0, 3840 * 3]])
    expect(p.playlist.lanes.slice(0, 3).map(l => l.name)).toEqual(['Batería', 'Lead', 'Bajo de dedos'])
    expect(p.mixer.map(s => s.name)).toEqual(['Master', 'Batería', 'Lead', 'Bajo de dedos'])
    expect(p.channels.map(c => c.strip)).toEqual([1, 1, 1, 1, 2, 3])
    expect(p.patterns.at(-1)!.parts[String(p.channels.at(-1)!.id)]).toEqual([{ t: 0, d: 960, n: 33, v: 1 }, { t: 7680, d: 960, n: 36, v: 1 }])
  })
  // A file from a studio program: a track for each channel, with its name and no number of an instrument.
  const track8 = (name: string, keys: number[], channel = 0) => line({ name, channel, program: null, notes: keys.map((n, i) => ({ t: i * 480, d: 480, n, v: 0.8 })) })
  it('knows channels by their names when the file has no numbers', () => {
    const { project: p, bars } = put(emptyProject(), song({ lines: [
      track8('Kick 3', [60, 60, 60, 60]), track8('Snare_02', [60, 60, 62, 60]), track8('Hat', [60, 60]), track8('Open Hat', [60]), track8('808', [60, 60, 63, 58]),
      track8('Bajo', [36, 36, 43]), track8('Lead', [72, 74, 76]), track8('Sytr 1', [31, 31, 38]), track8('Sytr 2', [72, 76, 79]),
    ] }))
    expect(bars).toBe(1)
    expect(p.channels.map(c => [c.name, c.instrument.preset])).toEqual([
      ['Kick 3', 'drum.kick'], ['Snare_02', 'drum.snare'], ['Hat', 'drum.closed-hat'], ['Open Hat', 'drum.open-hat'],
      ['808', 'bass.808-largo'], ['Bajo', 'bass.redondo'], ['Lead', 'lead.sierra'], ['Sytr 1', 'bass.redondo'], ['Sytr 2', 'keys.piano-sintetico'],
    ])
    expect(p.playlist.lanes.slice(0, 3).map(l => l.name)).toEqual(['Batería', '808', 'Bajo'])
    const notes = (name: string) => { const id = String(p.channels.find(c => c.name === name)!.id); return p.patterns.flatMap(x => x.parts[id] ?? []).map(n => n.n) }
    expect(notes('Kick 3')).toEqual([60, 60, 60, 60])
    // One hit two semitones up keeps them: that is how a roll is written.
    expect(notes('Snare_02')).toEqual([60, 60, 62, 60])
    // Recorded sounds lie on the middle key; as a bass they belong two octaves lower, in tune with the rest.
    expect(notes('808')).toEqual([36, 36, 39, 34])
    expect(p.channels.find(c => c.name === '808')!.root).toBe(36)
    expect(notes('Bajo')).toEqual([36, 36, 43])
  })
  it('takes the usual key of a drum as its own pitch, wherever that is', () => {
    const p = put(emptyProject(), song({ lines: [track8('Clap', [38, 38, 41, 38])] })).project
    expect(Object.values(p.patterns.at(-1)!.parts)[0]!.map(n => n.n)).toEqual([60, 60, 63, 60])
  })
  it('spreads a whole kit on one track over its drums', () => {
    const p = put(emptyProject(), song({ lines: [track8('Drums', [36, 38, 42, 46])] })).project
    expect(p.channels.map(c => c.instrument.preset)).toEqual(['drum.kick', 'drum.snare', 'drum.closed-hat', 'drum.open-hat'])
  })
  it('believes the numbers when the file has them', () => {
    const p = put(emptyProject(), song({ lines: [line({ name: 'Lead', program: 0 }), line({ name: 'Bass', program: 56, channel: 1 })] })).project
    expect(p.channels.map(c => c.instrument.preset)).toEqual(['keys.piano-sintetico', 'brass.suave'])
  })
  it('reads names as people write them', () => {
    const is = (name: string) => { const x = byName(name, 1); return x && 'preset' in x ? x.preset : null }
    expect(['BD 01', 'BASS DRUM', '808 Kick', 'Contratiempo abierto', 'HiHat closed', 'hh', 'Güiro', 'Percusión', 'Ride', 'Caja', 'pride'].map(is)).toEqual(
      ['drum.kick', 'drum.kick', 'drum.kick', 'drum.open-hat', 'drum.closed-hat', 'drum.closed-hat', 'drum.guiro', 'kit.latin.conga-alta', 'kit.techno.ride', 'drum.snare', null])
    expect(['BooBass', 'Sub', 'FL Keys', 'Órgano', 'Cuerdas', 'Caja de música', 'Rhodes', 'Arp 2', 'Melodía', 'Acordes', 'Pad', 'Track 7', ''].map(is)).toEqual(
      ['bass.redondo', 'bass.sub', 'keys.piano-sintetico', 'organ.jazz', 'strings.conjunto', 'bell.caja-de-musica', 'keys.piano-electrico', 'pluck.corto', 'lead.sierra', 'pad.calido', 'pad.calido', null, null])
  })
  it('shows a beat as steps, however long the file holds each drum', () => {
    const p = put(emptyProject(), song({ lines: [line({ channel: 9, notes: [0, 480, 960, 1440].map(t => ({ t, d: 480, n: 36, v: 1 })) })] })).project
    const c = p.channels[0]!
    expect(isStepPart(p.patterns.at(-1)!.parts[String(c.id)]!, c.root)).toBe(true)
  })
  it('begins a clip in the bar where its music begins', () => {
    const p = put(emptyProject(), song({ lines: [line({ notes: [{ t: 1920 * 4 + 240, d: 240, n: 60, v: 1 }] })] })).project
    expect(p.playlist.clips[0]).toMatchObject({ at: 3840 * 4, len: 3840 })
    expect(Object.values(p.patterns.at(-1)!.parts)[0]).toEqual([{ t: 480, d: 480, n: 60, v: 1 }])
  })
  it('writes into the pattern in hand when it lands on the rows', () => {
    const made = put(emptyProject(), song({ lines: [line({ notes: [{ t: 1920, d: 240, n: 60, v: 1 }] })] }), { on: 'rows', pattern: 1 })
    expect(made.pattern).toBe(1)
    expect(made.project.playlist.clips).toHaveLength(0)
    expect(made.project.patterns).toHaveLength(1)
    expect(made.project.patterns[0]).toMatchObject({ len: 7680, parts: { 1: [{ t: 3840, d: 480, n: 60, v: 1 }] } })
  })
  it('goes below what already lies in the song at that place', () => {
    const once = put(emptyProject(), song({})).project
    const twice = put(once, song({ lines: [line({}), line({ channel: 1 })] })).project
    expect(twice.playlist.clips.map(c => c.lane)).toEqual([0, 1, 2])
  })
  it('plays a tempo outside of ours at half or double speed, with the notes to match', () => {
    const fast = put(emptyProject(), song({ bpm: 340 })).project
    expect([fast.bpm, Object.values(fast.patterns.at(-1)!.parts)[0]![0]!.d]).toEqual([170, 480])
    const slow = put(emptyProject(), song({ bpm: 30 })).project
    expect([slow.bpm, Object.values(slow.patterns.at(-1)!.parts)[0]![0]!.d]).toEqual([60, 1920])
  })
  it('cuts a name that is longer than a project may have', () => {
    expect(addMidi(emptyProject(), song({}), { on: 'song', at: 0 }, { catalog, lang: 'en', name: 'x'.repeat(200) }).project.name).toHaveLength(120)
  })
  it('is a project that opens again exactly as it is', () => {
    const p = put(emptyProject(), song({ lines: Array.from({ length: 14 }, (_, i) => line({ channel: i === 9 ? 10 : i, program: i * 9, volume: i * 9, pan: i * 9 })) })).project
    expect(checkProject(JSON.parse(JSON.stringify(p)))).toEqual({ ok: true, project: p, fixed: 0 })
  })
  it('stops at the number of instruments a project can have and counts what was left out', () => {
    const made = put(emptyProject(), song({ lines: Array.from({ length: 300 }, () => line({})) }))
    expect([made.project.channels.length, made.instruments, made.left]).toEqual([256, 256, 44])
  })
})
