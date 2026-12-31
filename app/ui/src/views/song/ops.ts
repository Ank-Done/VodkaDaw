// What the song view does to the project, each as one step of undo. Keys and buttons call these.
import { type Clip, type Ticks, PPQ, barTicks, songEnd } from '../../model'
import { t } from '../../i18n'
import { copyClips, moveClips, muteClips, newIds, removeClips, repeatClips } from '../../store/actions/playlist'
import { edit, project } from '../../store/doc'
import { live } from '../../store/live'
import { setUi, ui } from '../../store/ui'

/** What clips hold on to in the song: bars, or beats when the grid of the window is set to beats, or nothing. */
export function songGrid(alt = false): Ticks {
  const snap = ui().snap
  if (alt || snap === 'off') return 1
  return snap === 'beat' || snap === 'half' || snap === 'third' ? PPQ : barTicks(project())
}

const all = (): Set<number> => new Set(project().playlist.clips.map(c => c.id))
export function deleteSel(): void { const sel = ui().songSel; if (sel.size && edit(t('undo.deleteClips'), p => removeClips(p, sel))) setUi({ songSel: new Set() }) }
export function selectAll(): void { setUi({ songSel: all() }) }
/** Ctrl+B: the selection, or the whole song, once more right after itself. */
export function repeatSel(): void {
  const before = project()
  const sel = ui().songSel.size ? ui().songSel : all()
  if (edit(t('undo.repeat'), p => repeatClips(p, sel))) setUi({ songSel: newIds(before, project()) })
}
export function muteSel(): void { const sel = ui().songSel; if (sel.size) edit(t('undo.muteClips'), p => muteClips(p, sel)) }
export function nudge(dt: number, dlane: number): void {
  const sel = ui().songSel
  if (sel.size) edit(t('undo.moveClips'), p => moveClips(p, sel, dt * songGrid(), dlane), `songnudge:${dt}:${dlane}`)
}

let clipboard: Clip[] = []
export function copySel(): boolean {
  const sel = ui().songSel
  clipboard = project().playlist.clips.filter(c => sel.has(c.id))
  return clipboard.length > 0
}
/** Pastes at the play line, or after the end of the song when the play line stands at the start. */
export function paste(): void {
  if (!clipboard.length) return
  const before = project()
  const grid = barTicks(before)
  const from = Math.min(...clipboard.map(c => c.at))
  const at = live.at > 0 && ui().mode === 'song' ? Math.round(live.at / grid) * grid : Math.ceil(songEnd(before) / grid) * grid
  // The clips are put back first if they were cut, then copied to their new place: one way for both cases.
  const ids = new Set(clipboard.map(c => c.id))
  const present = before.playlist.clips.filter(c => ids.has(c.id)).length === clipboard.length
  if (edit(t('undo.paste'), p => {
    const base = present ? p : { ...p, playlist: { ...p.playlist, clips: [...p.playlist.clips, ...clipboard.filter(c => !p.playlist.clips.some(x => x.id === c.id))] } }
    const copied = copyClips(base, ids, at - from, 0)
    return present ? copied : removeClips(copied, ids)
  })) setUi({ songSel: newIds(before, project()) })
}

export function songKey(e: KeyboardEvent): boolean {
  const ctrl = e.ctrlKey || e.metaKey
  const k = e.key.toLowerCase()
  if (ctrl) {
    if (k === 'a') selectAll()
    else if (k === 'b' || k === 'd') repeatSel()
    else if (k === 'c') copySel()
    else if (k === 'x') { if (copySel()) deleteSel() }
    else if (k === 'v') paste()
    else return false
    return true
  }
  if (e.key === 'Delete' || e.key === 'Backspace') deleteSel()
  else if (e.key === 'Escape' && ui().songSel.size) setUi({ songSel: new Set() })
  else if (e.key === 'ArrowLeft') nudge(-1, 0)
  else if (e.key === 'ArrowRight') nudge(1, 0)
  else if (e.key === 'ArrowUp') nudge(0, -1)
  else if (e.key === 'ArrowDown') nudge(0, 1)
  else return false
  return true
}
