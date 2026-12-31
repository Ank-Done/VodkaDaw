// The lists that lead to the line of a knob: every thing that has knobs (an instrument, a strip, an effect) lists
// them, the ones that already have a line ticked. Choosing one makes its line, or goes to it.
import { type ParamInfo, MIX, PAN, VOLUME, WIDTH, unitOf } from '../catalog'
import { type Key, t } from '../i18n'
import { en } from '../i18n/en'
import type { Project, Target } from '../model'
import { sameTarget } from '../store/actions/target'
import { project } from '../store/doc'
import { openLine } from '../store/lines'
import { ui } from '../store/ui'
import type { MenuItem } from './Menu'

/** What a line can belong to. */
export type Owner = { kind: 'channel'; id: number } | { kind: 'strip'; id: number } | { kind: 'slot'; strip: number; slot: number }
export const ownerOf = (target: Target): Owner => (target.of === 'slot' ? { kind: 'slot', strip: target.strip, slot: target.slot } : { kind: target.of, id: target.id })

export const sameOwner = (target: Target, o: Owner): boolean =>
  o.kind === 'slot' ? target.of === 'slot' && target.strip === o.strip && target.slot === o.slot : target.of === o.kind && target.id === o.id
/** Whether any knob of this thing has a line. */
export const hasLines = (p: Project, o: Owner): boolean => p.automations.some(a => sameOwner(a.target, o))

export function ownerName(o: Owner): string {
  const p = project(), s = ui()
  if (o.kind === 'channel') return p.channels.find(c => c.id === o.id)?.name ?? ''
  const strip = p.mixer.find(x => x.id === (o.kind === 'strip' ? o.id : o.strip))
  if (o.kind === 'strip') return strip?.name ?? ''
  const kind = strip?.slots[o.slot]?.kind
  return kind ? unitOf(s.catalog, kind)?.name[s.lang] ?? kind : ''
}

/** The group of the knobs that every instrument and strip has. An instrument may call a group of its own "mix". */
const LEVEL = '_level'
interface KnobRow { target: Target; info: ParamInfo; group: string }
/** The knobs of a thing that a line can move. Lists to choose from and rows of steps are left out: a line slides, they click. */
function knobsOf(o: Owner): KnobRow[] {
  const p = project(), catalog = ui().catalog
  const fit = (list: ParamInfo[] | undefined) => (list ?? []).filter(x => !x.choices && !/^step\d+$/.test(x.id))
  if (o.kind === 'channel') {
    const kind = p.channels.find(c => c.id === o.id)?.instrument.kind
    return [
      ...[VOLUME, PAN].map(info => ({ target: { of: 'channel' as const, id: o.id, param: info.id }, info, group: LEVEL })),
      ...fit(kind ? unitOf(catalog, kind)?.params : undefined).map(info => ({ target: { of: 'channel' as const, id: o.id, param: info.id }, info, group: info.group })),
    ]
  }
  if (o.kind === 'strip') return [VOLUME, PAN, WIDTH].map(info => ({ target: { of: 'strip' as const, id: o.id, param: info.id }, info, group: LEVEL }))
  const kind = p.mixer.find(x => x.id === o.strip)?.slots[o.slot]?.kind
  const own = fit(kind ? unitOf(catalog, kind)?.params : undefined)
  return [
    // How much of the effect is heard stands with the first knobs of the effect.
    { target: { of: 'slot' as const, strip: o.strip, slot: o.slot, param: MIX.id }, info: MIX, group: own[0]?.group ?? LEVEL },
    ...own.map(info => ({ target: { of: 'slot' as const, strip: o.strip, slot: o.slot, param: info.id }, info, group: info.group })),
  ]
}

const groupName = (id: string): string => { if (id === LEVEL) return t('lines.level'); const key = `group.${id}` as Key; return key in en ? t(key) : id }

/** The knobs of one thing as rows of a menu. Many knobs come in their groups, so that the list stays short. */
export function knobRows(o: Owner): MenuItem[] {
  const p = project(), lang = ui().lang
  const rows = knobsOf(o)
  const row = (k: KnobRow): MenuItem => ({ label: k.info.name[lang], checked: p.automations.some(a => sameTarget(a.target, k.target)), run: () => openLine(k.target) })
  if (rows.length <= 14) return rows.map(row)
  const groups: string[] = []
  for (const k of rows) if (!groups.includes(k.group)) groups.push(k.group)
  return groups.map((g): MenuItem => {
    const mine = rows.filter(k => k.group === g)
    return { label: groupName(g), checked: mine.some(k => p.automations.some(a => sameTarget(a.target, k.target))), sub: mine.map(row) }
  })
}

/** The menu of a button on an instrument, a strip or an effect. */
export function lineMenu(o: Owner): MenuItem[] {
  return [{ title: t('lines.of', { name: ownerName(o) }) }, { label: t('lines.what'), disabled: true }, ...knobRows(o)]
}

/** A strip with its effects, each under its name: what a person means by "the lines of the drums". */
function stripRows(id: number): MenuItem[] {
  const strip = project().mixer.find(x => x.id === id)
  if (!strip) return []
  const slots = strip.slots.map((_, i): Owner => ({ kind: 'slot', strip: id, slot: i }))
  return [...knobRows({ kind: 'strip', id }), ...slots.map((o): MenuItem => ({ label: ownerName(o), checked: hasLines(project(), o), sub: knobRows(o) }))]
}

/** Everything in the song that has knobs: the instruments, then the strips of the mixer with their effects. */
export function allLineRows(): MenuItem[] {
  const p = project()
  return [
    { title: t('lines.instruments') },
    ...p.channels.map((c): MenuItem => ({ label: c.name, color: c.color, sub: knobRows({ kind: 'channel', id: c.id }) })),
    { title: t('lines.mixer') },
    ...p.mixer.map((s): MenuItem => ({ label: s.name, color: s.color, sub: stripRows(s.id) })),
  ]
}

/** The other knobs near a line: of the same instrument, or of the same strip and its effects. */
export function nearRows(target: Target): MenuItem[] {
  return target.of === 'channel' ? knobRows({ kind: 'channel', id: target.id }) : stripRows(target.of === 'slot' ? target.strip : target.id)
}
