// What the sung-voice view has in hand: which line and note, what the program said about itself, and how far a
// run or a download is. None of it belongs to the project.
import { create } from 'zustand'
import { bridge } from '../../bridge'
import { t } from '../../i18n'
import { type Sung, type Ticks, PPQ, barTicks } from '../../model'
import { edit, inGesture, loadCount, project } from '../../store/doc'
import { keepPeaks } from '../../store/peaks'
import { toast } from '../../store/ui'
import type { FetchStep, SingStep, SingerInfo } from './link'
import { addLine, lineOf, linesOf, placeSung, setLine, takesOf } from './ops'
import { typed } from './words'

export interface SingUi {
  line: number
  /** Index of the note in hand, -1 for none. */
  note: number
  /** The word of that note is being typed. */
  typing: boolean
  /** How long the next new note is: as the last one was made. */
  len: Ticks
  info: SingerInfo | null
  run: { step: SingStep; share: number } | null
  fetch: { step: FetchStep; share: number } | null
  /** The question before a download is open. */
  asking: boolean
  terms: boolean
}
export const useSing = create<SingUi>(() => ({ line: 0, note: -1, typing: false, len: PPQ, info: null, run: null, fetch: null, asking: false, terms: false }))
export const sing = useSing.getState
export const setSing = useSing.setState

/** The line the view shows: the chosen one, else the first. */
export const lineNow = (): Sung | undefined => lineOf(project(), sing().line) ?? linesOf(project())[0]

export async function readInfo(): Promise<void> {
  try { setSing({ info: await bridge().singer.info() }) } catch (e) { toast(String(e instanceof Error ? e.message : e), 'error') }
}

let listening = false
/** Hears how far a run or a download is, once for the whole window. */
export function listen(): void {
  if (listening) return
  listening = true
  bridge().singer.on(news => {
    if (news.step && sing().run) setSing({ run: { step: news.step, share: news.share ?? 0 } })
    const f = news.fetch
    if (!f) return
    if (f.done) { setSing({ fetch: null, asking: false }); toast(t('sing.fetched')); void readInfo() }
    else if (f.error !== undefined) { setSing({ fetch: null, asking: false }); if (f.error !== 'stopped') toast(f.error, 'error') }
    else setSing({ fetch: { step: f.step, share: f.share } })
  })
}

export function newLine(): void {
  const p = project()
  // A new line starts where the song ends on a whole bar, so it does not land on top of the one before.
  const bar = barTicks(p)
  const after = linesOf(p).reduce((m, l) => Math.max(m, l.at + l.notes.reduce((e, n) => Math.max(e, n.t + n.d), 0)), 0)
  if (edit(t('undo.singLine'), q => addLine(q, t('sing.lineName', { n: linesOf(q).length + 1 }), Math.ceil(after / bar) * bar))) setSing({ line: linesOf(project()).at(-1)!.id, note: -1, typing: false })
}

/** One change of the line in hand, as one step of undo. */
export function change(label: string, with_: (line: Sung) => Sung, mergeKey?: string): boolean {
  const line = lineNow()
  return !!line && edit(label, p => setLine(p, line.id, with_), mergeKey)
}

/** Waits while the person's hand is on something: a change of ours in the middle would make their drag jump. */
async function handOff(): Promise<void> {
  while (inGesture()) await new Promise(done => setTimeout(done, 40))
}

/** Has the line sung and puts the sound into the song. */
export async function singNow(): Promise<void> {
  const line = lineNow()
  if (!line || sing().run) return
  if (!line.notes.length) { toast(t('sing.noNotes')); return }
  // The take is of this song and of this tempo, whatever the window holds when it is done.
  const [bpm, song] = [project().bpm, loadCount()]
  setSing({ run: { step: 'words', share: 0 }, typing: false })
  try {
    const sound = await bridge().singer.sing({ name: line.name || t('sing.lineName', { n: 1 }), bpm, lang: line.lang, voice: line.voice, notes: line.notes.map(n => ({ ...n, w: typed(n.w) })), breath: line.breath, power: line.power, vibrato: line.vibrato })
    await handOff()
    // Another song took the window meanwhile, or the line was removed: the take has no place, and nothing is said.
    const now = lineOf(project(), line.id)
    if (song !== loadCount() || !now) return
    keepPeaks(sound.sample.id, sound.peaks)
    // The line may have moved while it was sung; its notes then are what was sung, and the clip goes where it is now.
    const again = takesOf(project(), now).length > 0
    edit(t('undo.sing'), q => placeSung(q, line.id, sound.sample, sound.leadMs, bpm))
    // The bar the person hears it at: the line's own, unless they keep its clip somewhere else.
    const p = project()
    const put = p.playlist.clips.find(c => c.id === lineOf(p, line.id)?.clip)
    const at = put && (put.at > now.at || now.at - put.at > barTicks(p)) ? put.at : now.at
    toast(t(again ? 'sing.doneAgain' : 'sing.done', { bar: Math.floor(at / barTicks(p)) + 1 }))
  } catch (e) {
    const why = String(e instanceof Error ? e.message : e)
    if (why !== 'stopped') toast(why, 'error')
  } finally { setSing({ run: null }) }
}
