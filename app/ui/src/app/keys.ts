// The keys of the whole window. One listener decides: a field that is being typed in keeps its keys, then the open
// dialog, then the keys that mean the same everywhere, then those of the view in hand, and last the typing keys
// that play notes.
import { bridge } from '../bridge'
import { menuIsOpen } from '../look/Menu'
import { redo, undo } from '../store/doc'
import { newProject, openProject, save } from '../store/files'
import { allNotesOff, noteOff, noteOn } from '../store/play'
import { playOrStop, toggleMode, toggleRecord } from '../store/transport'
import { type View, setUi, showView, toast, ui } from '../store/ui'
import { t } from '../i18n'
import { pianoKey } from '../views/piano/ops'
import { singerKey } from '../views/singer/Singer'
import { stepsKey } from '../views/steps/Steps'
import { songKey } from '../views/song/ops'
import { voiceKey } from '../views/voice/Voice'
import { newPattern } from './commands'

const VIEW_KEYS: Partial<Record<View, (e: KeyboardEvent) => boolean>> = { piano: pianoKey, song: songKey, steps: stepsKey, voice: voiceKey, singer: singerKey }

// Two rows of the keyboard are two octaves of a piano: Z is C5, Q is C6. Counted by where the key lies, not by the
// letter on it, so it is the same on every layout.
const LOW = ['KeyZ', 'KeyS', 'KeyX', 'KeyD', 'KeyC', 'KeyV', 'KeyG', 'KeyB', 'KeyH', 'KeyN', 'KeyJ', 'KeyM', 'Comma']
const HIGH = ['KeyQ', 'Digit2', 'KeyW', 'Digit3', 'KeyE', 'KeyR', 'Digit5', 'KeyT', 'Digit6', 'KeyY', 'Digit7', 'KeyU', 'KeyI']
export function noteOfKey(code: string): number | null {
  const low = LOW.indexOf(code)
  if (low >= 0) return 60 + low
  const high = HIGH.indexOf(code)
  return high >= 0 ? 72 + high : null
}

const typing = (e: KeyboardEvent): boolean => {
  const el = e.target as HTMLElement | null
  return !!el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT' || el.isContentEditable)
}
const clearSel = () => setUi({ pianoSel: new Set(), songSel: new Set() })

function down(e: KeyboardEvent): void {
  if (typing(e) || menuIsOpen()) return
  const s = ui()
  if (s.ask) return
  if (s.dialog) { if (e.key === 'Escape') setUi({ dialog: null }); return }
  const ctrl = e.ctrlKey || e.metaKey
  const k = e.key.toLowerCase()
  const done = () => { e.preventDefault(); e.stopPropagation() }

  if (ctrl && !e.altKey) {
    if (k === 'z' && !e.shiftKey) { const l = undo(); clearSel(); toast(l ? t('top.undone', { what: l }) : t('top.undoNone')); return done() }
    if (k === 'y' || (k === 'z' && e.shiftKey)) { const l = redo(); clearSel(); if (l) toast(t('top.redone', { what: l })); return done() }
    if (k === 's') { void save(e.shiftKey); return done() }
    if (k === 'o') { void openProject(); return done() }
    if (k === 'n') { void newProject(); return done() }
    if (k === 'e') { setUi({ dialog: 'export' }); return done() }
    if (k === 'p') { newPattern(); return done() }
  }
  if (!ctrl && !e.altKey) {
    if (e.code === 'Space') { if (!e.repeat) playOrStop(); return done() }
    if (e.key === 'F5') { showView('song'); return done() }
    if (e.key === 'F6') { showView('steps'); return done() }
    if (e.key === 'F7') { showView('piano'); return done() }
    if (e.key === 'F9') { showView('mixer'); return done() }
    if (e.key === 'F4') { showView('voice'); return done() }
    if (e.key === 'F10') { showView('singer'); return done() }
    if (e.key === 'F8') { setUi({ browser: !s.browser }); return done() }
    if (e.key === 'F1') { setUi({ dialog: 'help' }); return done() }
    if (e.key === '?') { setUi({ dialog: 'keys' }); return done() }
    if (k === 'l' && !e.shiftKey) { toggleMode(); return done() }
    if (e.key === 'Insert' || (k === 'r' && e.shiftKey)) { toggleRecord(); return done() }
  }
  const view = s.split >= 0.97 ? s.panes[0] : s.panes[s.active]
  if (VIEW_KEYS[view]?.(e)) return done()
  // With one view asking and the piano roll on screen in the other pane, the note keys still belong to the notes.
  if (view !== 'piano' && view !== 'song' && s.panes.includes('piano') && s.pianoSel.size && pianoKey(e)) return done()

  if (!ctrl && !e.altKey && !e.shiftKey && !e.repeat) {
    const note = noteOfKey(e.code)
    if (note !== null && s.channel) { noteOn(`key:${e.code}`, s.channel, note); return done() }
  }
}
function up(e: KeyboardEvent): void { noteOff(`key:${e.code}`) }

/** Listens from now on. Also takes the notes of a MIDI keyboard, which play the same channel. */
export function startKeys(): () => void {
  window.addEventListener('keydown', down)
  window.addEventListener('keyup', up)
  window.addEventListener('blur', allNotesOff)
  const off = bridge().on('midi', m => {
    const channel = ui().channel
    if (!channel) return
    if (m.lost) { allNotesOff(); toast(t('sound.midiLost'), 'error'); return }
    if (m.note === undefined) return
    if ((m.velocity ?? 0) > 0) noteOn(`midi:${m.note}`, m.channel || channel, m.note, m.velocity); else noteOff(`midi:${m.note}`)
  })
  return () => { window.removeEventListener('keydown', down); window.removeEventListener('keyup', up); window.removeEventListener('blur', allNotesOff); off() }
}

/** Every key the program knows, for the page that "?" opens. Grouped as a person looks for them. */
export const KEY_LIST: { group: 'play' | 'views' | 'edit' | 'mouse' | 'file'; keys: string; what: 'space' | 'l' | 'rec' | 'notes' | 'f5' | 'f6' | 'f7' | 'f9' | 'f10' | 'f8' | 'f4' | 'undo' | 'redo' | 'copy' | 'all' | 'repeat' | 'quantize' | 'delete' | 'arrows' | 'octave' | 'left' | 'right' | 'ctrlDrag' | 'shiftDrag' | 'alt' | 'wheel' | 'ctrlWheel' | 'middle' | 'knob' | 'save' | 'open' | 'new' | 'export' | 'newPattern' | 'help' }[] = [
  { group: 'play', keys: 'Space', what: 'space' }, { group: 'play', keys: 'L', what: 'l' }, { group: 'play', keys: 'Shift+R', what: 'rec' }, { group: 'play', keys: 'Z…M · Q…I', what: 'notes' },
  { group: 'views', keys: 'F5', what: 'f5' }, { group: 'views', keys: 'F6', what: 'f6' }, { group: 'views', keys: 'F7', what: 'f7' }, { group: 'views', keys: 'F9', what: 'f9' }, { group: 'views', keys: 'F10', what: 'f10' }, { group: 'views', keys: 'F8', what: 'f8' }, { group: 'views', keys: 'F4', what: 'f4' },
  { group: 'edit', keys: 'Ctrl+Z', what: 'undo' }, { group: 'edit', keys: 'Ctrl+Y', what: 'redo' }, { group: 'edit', keys: 'Ctrl+C · X · V', what: 'copy' }, { group: 'edit', keys: 'Ctrl+A', what: 'all' },
  { group: 'edit', keys: 'Ctrl+B · Ctrl+D', what: 'repeat' }, { group: 'edit', keys: 'Ctrl+Q', what: 'quantize' }, { group: 'edit', keys: 'Delete', what: 'delete' }, { group: 'edit', keys: '← → ↑ ↓', what: 'arrows' }, { group: 'edit', keys: 'Shift+↑ ↓', what: 'octave' },
  { group: 'mouse', keys: '', what: 'left' }, { group: 'mouse', keys: '', what: 'right' }, { group: 'mouse', keys: '', what: 'ctrlDrag' }, { group: 'mouse', keys: '', what: 'shiftDrag' }, { group: 'mouse', keys: '', what: 'alt' },
  { group: 'mouse', keys: '', what: 'wheel' }, { group: 'mouse', keys: '', what: 'ctrlWheel' }, { group: 'mouse', keys: '', what: 'middle' }, { group: 'mouse', keys: '', what: 'knob' },
  { group: 'file', keys: 'Ctrl+S', what: 'save' }, { group: 'file', keys: 'Ctrl+O', what: 'open' }, { group: 'file', keys: 'Ctrl+N', what: 'new' }, { group: 'file', keys: 'Ctrl+E', what: 'export' }, { group: 'file', keys: 'Ctrl+P', what: 'newPattern' }, { group: 'file', keys: '?', what: 'help' },
]
