// A MIDI file that was dropped or chosen: read, turned into instruments and patterns, and told in a sentence.
import { t } from '../i18n'
import { type MidiPlace, addMidi, isBlank } from '../midi/arrange'
import { MidiError, type MidiSong, readMidi } from '../midi/read'
import { edit, project } from '../store/doc'
import { newProject } from '../store/files'
import { setMode } from '../store/transport'
import { focusChannel, setUi, toast, ui } from '../store/ui'

/** No song in notes is larger than this; a file that is, is something else. */
const MOST_BYTES = 16 * 1024 * 1024

interface Read { name: string; song: MidiSong }

/** Reads the files that can be read. For each of the others there is a sentence. */
async function readAll(files: readonly File[]): Promise<Read[]> {
  const out: Read[] = []
  for (const file of files) {
    try {
      if (file.size > MOST_BYTES) throw new MidiError('notMidi')
      out.push({ name: file.name.replace(/\.[^.]+$/, ''), song: readMidi(new Uint8Array(await file.arrayBuffer())) })
    } catch (e) { toast(`${file.name}: ${e instanceof MidiError ? t(`midi.${e.code}`) : String(e instanceof Error ? e.message : e)}`, 'error') }
  }
  return out
}

const number = (v: number): string => String(Math.round(v * 10) / 10).replace('.', ui().lang === 'es' ? ',' : '.')

function put({ name, song }: Read, place: MidiPlace): void {
  const { catalog, lang } = ui()
  const blank = isBlank(project())
  const made = addMidi(project(), song, place, { catalog, lang, name })
  if (!edit(t('undo.addMidi'), () => made.project)) return
  focusChannel(made.channel)
  setUi(place.on === 'song' ? { pattern: made.pattern, panes: ['song', ui().panes[1] === 'song' ? 'piano' : ui().panes[1]] } : { pattern: made.pattern })
  // What just came in is the whole song: the play button plays that, not the one pattern in hand.
  if (blank && place.on === 'song') setMode('song')
  const said = [t('midi.added', { file: name, n: made.instruments, bars: t('midi.bars', { n: made.bars }) })]
  // One tempo for a song: what the file wanted is said when it is not what now sounds.
  if (song.tempos > 1) said.push(t('midi.oneTempo', { bpm: number(project().bpm) }))
  else if (!blank && Math.abs(song.bpm - project().bpm) > 0.5) said.push(t('midi.otherTempo', { bpm: number(song.bpm), now: number(project().bpm) }))
  if (made.left) said.push(t('midi.left', { n: made.left }))
  toast(said.join(' '))
}

export async function takeMidi(files: readonly File[], place: MidiPlace): Promise<void> {
  for (const read of await readAll(files)) put(read, place)
}
/** Files that become a song of their own. They are read first: a file that is none leaves the open song where it is. */
export async function midiAsNew(files: readonly File[]): Promise<void> {
  const read = await readAll(files)
  if (read.length && (await newProject())) for (const x of read) put(x, { on: 'song', at: 0 })
}

/** The menu's way: the system's own window asks for the files. Into this song means from its beginning, on lanes of their own. */
export function chooseMidi(into: 'new' | 'this'): void {
  const input = document.createElement('input')
  input.type = 'file'
  input.accept = '.mid,.midi,.kar,.rmi'
  input.multiple = true
  input.hidden = true
  input.oncancel = () => input.remove()
  input.onchange = () => {
    const files = [...(input.files ?? [])]
    input.remove()
    void (into === 'new' ? midiAsNew(files) : takeMidi(files, { on: 'song', at: 0 }))
  }
  document.body.append(input)
  input.click()
}
