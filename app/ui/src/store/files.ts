// New, open, save: the three ways a project comes and goes. Work that is not saved is never thrown away without a
// question.
import { bridge } from '../bridge'
import { type Project, emptyProject } from '../model'
import { checkProject } from '../model/check'
import { t } from '../i18n'
import { isDirty, load, markSaved, nameOf, useDoc } from './doc'
import { flush } from './sync'
import { sendMode, stop } from './transport'
import { ask, setUi, toast, ui } from './ui'

const first: (() => Promise<void>)[] = []
/**
 * Something to finish before another project comes in: a take that is being recorded is stopped and put into this
 * song first. It belongs here, and only then is it known whether there is unsaved work to ask about.
 */
export function beforeLeaving(fn: () => Promise<void>): void { first.push(fn) }

/** Asks what to do with unsaved work. False means: stay here. */
async function mayLeave(): Promise<boolean> {
  for (const fn of first) await fn()
  if (!isDirty()) return true
  const a = await ask({ title: t('ask.unsaved.title'), text: t('ask.unsaved.text', { name: nameOf(useDoc.getState()) || t('file.untitled') }), yes: t('ask.unsaved.save'), no: t('ask.unsaved.drop'), other: t('ask.cancel') })
  if (a === 'yes') return save()
  return a === 'no'
}

/** Puts a project into the window and turns every view to its first pattern and channel. */
export function show(project: Project, path: string | null, saved = true): void {
  stop()
  // A line that is being sung belongs to the song that leaves.
  bridge().singer?.stop()
  load(project, path, saved)
  const channel = project.channels[0]?.id ?? 0
  setUi({ pattern: project.patterns[0]?.id ?? 1, channel, focus: channel ? { kind: 'channel', id: channel } : null, pianoSel: new Set(), songSel: new Set(), loop: null })
  flush()
  sendMode()
}

/** Reads a project that came from outside this window. A sentence is shown when it cannot be one. */
export function showChecked(raw: unknown, path: string | null, saved = true): boolean {
  const r = checkProject(raw)
  if (!r.ok) { toast(t(r.why === 'newerFormat' ? 'file.newer' : r.why === 'tooBig' ? 'file.tooBig' : 'file.notOne'), 'error'); return false }
  show(r.project, path, saved)
  if (r.fixed > 0) toast(t('file.fixed', { n: r.fixed }))
  return true
}

/** False when the person rather stays with the work that is not saved. */
export async function newProject(): Promise<boolean> {
  if (!(await mayLeave())) return false
  const p = emptyProject()
  show(p, null)
  // An empty project is no dead end: the browser with the sounds stands open beside it.
  setUi({ browser: true, panes: ['steps', ui().panes[1] === 'steps' ? 'piano' : ui().panes[1]] })
  return true
}

export async function openProject(path?: string): Promise<void> {
  if (!(await mayLeave())) return
  try {
    const from = path ?? (await bridge().askOpen('project'))
    if (!from) return
    const r = await bridge().openProject(from)
    showChecked(r.project, r.path)
  } catch (e) { toast(String(e instanceof Error ? e.message : e), 'error') }
}

/** A project file dropped on the window. It opens without a place: the first save asks where. */
export async function openDropped(file: File): Promise<void> {
  if (!(await mayLeave())) return
  try {
    const r = await bridge().openProjectBytes(file.name, new Uint8Array(await file.arrayBuffer()))
    // A song without a name is called as its file is, as everywhere; here the file's name is all that is left of the place.
    const raw = r.project as { name?: unknown } | null
    const named = raw && typeof raw === 'object' && !raw.name ? { ...raw, name: file.name.replace(/\.[^.]+$/, '') } : raw
    if (showChecked(named, null)) toast(t('drop.opened'))
  } catch (e) { toast(String(e instanceof Error ? e.message : e), 'error') }
}

/** Saves to the place the project has, or asks for one. True when the work is safe on disk. */
export async function save(as = false): Promise<boolean> {
  const doc = useDoc.getState()
  try {
    const path = (!as && doc.path) || (await bridge().askSave('project', nameOf(doc) || t('file.untitled')))
    if (!path) return false
    const written = await bridge().saveProject(doc.project, path)
    // Only the state that was written counts as saved: a change made while the disk worked stays unsaved.
    if (useDoc.getState().rev === doc.rev) markSaved(written); else useDoc.setState({ path: written })
    toast(t('file.saved'))
    return true
  } catch (e) { toast(String(e instanceof Error ? e.message : e), 'error'); return false }
}

/** The name in the title of the window: the project and a dot while it has unsaved changes. */
export const titleOf = (doc = useDoc.getState()): string => `${nameOf(doc) || t('file.untitled')}${isDirty(doc) ? ' •' : ''}`
