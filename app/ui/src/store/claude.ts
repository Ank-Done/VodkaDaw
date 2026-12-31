// Claude's link, the page's side. A helper program on this computer (the MCP server) may ask for the song and
// hand a changed one back; the window program passes each request here as a `claude` event (src-tauri/src/link.rs).
// A change by Claude is one step of undo with a label that says so, and nothing of the person's is ever written
// over: a song that changed since Claude read it is refused, and Claude reads again.
import { create } from 'zustand'
import { type ClaudeAsk, bridge } from '../bridge'
import { checkProject } from '../model/check'
import { t } from '../i18n'
import { edit, inGesture, isDirty, markSaved, undo, useDoc } from './doc'
import { show, showChecked } from './files'
import { flush } from './sync'
import { setUi, ui } from './ui'

export interface Claude {
  /** The switch in the status bar. Off: every request is refused, by the program itself. */
  on: boolean
  /** Whether a helper is connected right now. */
  here: boolean
  /** True from a request until a moment after the last one: the sign in the window. */
  working: boolean
}

const KEY = 'vodkadaw.claude'
/** What Claude's steps of undo are called, so the person knows whose they are and Claude takes back only its own. */
export const MARK = 'Claude: '
const readOn = (): boolean => { try { return globalThis.localStorage?.getItem(KEY) !== 'off' } catch { return true } }
export const useClaude = create<Claude>(() => ({ on: readOn(), here: false, working: false }))

export function switchClaude(on: boolean): void {
  useClaude.setState({ on, ...(on ? {} : { working: false }) })
  try { globalThis.localStorage?.setItem(KEY, on ? 'on' : 'off') } catch { /* nothing is remembered, nothing breaks */ }
  bridge().linkSwitch(on)
}

let quiet: ReturnType<typeof setTimeout> | null = null
function busy(): void {
  useClaude.setState({ working: true })
  if (quiet) clearTimeout(quiet)
  quiet = setTimeout(() => useClaude.setState({ working: false }), 2500)
}

/** The start page lies over the song: once Claude writes in it, the person should see the song. */
const uncover = (): void => { if (ui().dialog === 'start') setUi({ dialog: null }) }

const state = () => { const d = useDoc.getState(); return { rev: d.rev, path: d.path ?? '', dirty: isDirty(d) } }

/** What one request does. A thrown sentence goes back to Claude as the reason. */
export async function answer(ask: ClaudeAsk): Promise<unknown> {
  const doc = useDoc.getState()
  switch (ask.do) {
    case 'get':
      return { project: doc.project, ...state() }
    case 'apply': {
      // The person's hand is on something, or they changed the song since Claude read it: Claude reads again.
      // An order that does not say which state it was made from could be from any: it is treated as an old one.
      if (inGesture() || ask.rev !== doc.rev) throw new Error('changed')
      const r = checkProject(ask.project)
      if (!r.ok) throw new Error('The window could not take this project: it is not one it understands.')
      edit(MARK + (ask.label ?? ''), () => r.project)
      uncover()
      flush()
      return { ...state(), fixed: r.fixed }
    }
    case 'undo': {
      const last = doc.past[doc.past.length - 1]
      if (!last?.label.startsWith(MARK)) throw new Error('The last change in the program was made by the person, not by Claude, so it was not taken back. They can undo their own with Ctrl+Z.')
      undo()
      return { ...state(), label: last.label.slice(MARK.length) }
    }
    case 'new': {
      if (isDirty()) throw new Error('The song that is open has changes that are not saved. Ask the person to save it (or call vodka_session with action "save"), then start the new one.')
      const r = checkProject(ask.project)
      if (!r.ok) throw new Error('The window could not take this project.')
      // Not saved anywhere yet: the title shows it, and closing asks.
      show(r.project, null, false)
      uncover()
      return state()
    }
    case 'open': {
      if (isDirty()) throw new Error('The song that is open has changes that are not saved. Ask the person to save it (or call vodka_session with action "save"), then open the other one.')
      const r = await bridge().openProject(ask.path ?? '')
      if (!showChecked(r.project, r.path)) throw new Error('This file is not a project the program can open.')
      uncover()
      return state()
    }
    case 'save': {
      const path = ask.path ?? doc.path
      if (!path) throw new Error('This song has no file yet. Give a full path, like C:/Users/you/Music/song.vodka.')
      const written = await bridge().saveProject(doc.project, path)
      if (useDoc.getState().rev === doc.rev) markSaved(written); else useDoc.setState({ path: written })
      return { ...state(), path: written }
    }
    default:
      throw new Error(`The window does not know the request "${String(ask.do)}".`)
  }
}

/** From now on the page answers Claude. Called once, when the bridge is open. */
export function startClaude(): void {
  const b = bridge()
  b.on('claude', ask => {
    if (ask.guests !== undefined) { useClaude.setState({ here: ask.guests > 0, ...(ask.guests > 0 ? {} : { working: false }) }); return }
    if (ask.id === undefined) return
    const id = ask.id
    busy()
    answer(ask).then(ok => b.linkAnswer(id, ok, null), e => b.linkAnswer(id, null, e instanceof Error ? e.message : String(e)))
  })
  // The program keeps its door shut until the page says where the switch stands: a link the person switched off
  // is never on, not even while the program starts.
  b.linkSwitch(useClaude.getState().on)
}

/** The word on the switch. */
export const claudeWord = (c: Claude): string => t(!c.on ? 'claude.off' : c.working ? 'claude.working' : c.here ? 'claude.here' : 'claude.on')
