// Things a person can ask for from more than one place: a menu, a key, a button, the browser. Each is one step of undo
// and leaves the window looking at what it made.
import { bridge } from '../bridge'
import { type Catalog, type ParamInfo, type PresetInfo, homeNote, instrumentsOf, kitOf, kitsOf, shelvesOf, soundsLike, soundsOf, unitOf } from '../catalog'
import { type Channel, PALETTE, type Project, channelOf, colorAt, nextId, patternOf } from '../model'
import { type Key, t, tr } from '../i18n'
import { en } from '../i18n/en'
import type { MenuItem } from '../look/Menu'
import { addChannel, duplicateChannel, removeChannel, setChannel, setInstrument } from '../store/actions/channels'
import { stripForChannel } from '../store/actions/mixer'
import { clearPart, fillSteps, shiftPart } from '../store/actions/notes'
import { addPattern, duplicatePattern, removePattern, setPattern } from '../store/actions/patterns'
import { edit, project, useDoc } from '../store/doc'
import { ping } from '../store/play'
import { openPattern } from '../store/transport'
import { focusChannel, setUi, showView, ui } from '../store/ui'

/** Lets a sound be heard before it is chosen; what comes back makes it quiet again. */
export function hearPreset(preset: PresetInfo, note = homeNote(preset)): () => void {
  bridge().audition({ preset: preset.id, note })
  return () => bridge().audition(null)
}
export function hearUnit(unit: string): () => void {
  bridge().audition({ unit, note: 60 })
  return () => bridge().audition(null)
}

const newest = (p: Project): number => p.channels.reduce((m, c) => Math.max(m, c.id), 0)

/** A recorded instrument needs to know its pack of recordings: the newest channel gets it. */
const packed = (p: Project, pack: string | undefined): Project => (pack ? { ...p, channels: p.channels.map((c, i) => (i === p.channels.length - 1 ? { ...c, instrument: { ...c.instrument, pack } } : c)) } : p)

/** A new channel that plays a preset. It becomes the one in hand, and is heard once. */
export function addFromPreset(preset: PresetInfo, sound = true): number | null {
  const lang = ui().lang
  const ok = edit(t('undo.addChannel'), p => packed(addChannel(p, { name: preset.name[lang], kind: preset.kind, params: { ...preset.params }, preset: preset.id, root: homeNote(preset) }), preset.pack))
  if (!ok) return null
  const id = newest(project())
  focusChannel(id)
  if (sound) ping(id, channelOf(project(), id)?.root ?? 60)
  return id
}
/** A new channel with an instrument as it comes, every knob at its default. */
export function addOfKind(kind: string): number | null {
  const unit = unitOf(ui().catalog, kind)
  if (!unit || !edit(t('undo.addChannel'), p => addChannel(p, { name: unit.name[ui().lang], kind }))) return null
  const id = newest(project())
  focusChannel(id)
  return id
}
/** Puts a preset on a channel that exists: its notes stay, its sound changes. */
export function usePreset(channel: number, preset: PresetInfo): void {
  const lang = ui().lang
  const before = channelOf(project(), channel)
  if (!before) return
  // A channel still called after its old preset takes the new one's name; a name the person gave stays.
  const old = before.instrument.preset ? ui().catalog.presets.find(x => x.id === before.instrument.preset) : undefined
  const rename = !before.name || (old && (before.name === old.name.es || before.name === old.name.en))
  edit(t('undo.preset'), p => setInstrument(p, channel, { kind: preset.kind, params: { ...preset.params }, preset: preset.id, ...(preset.pack ? { pack: preset.pack } : {}) }, rename ? preset.name[lang] : undefined))
  ping(channel, before.root)
}

/** A whole drum kit: each of its drums on a row of its own. The last one is in hand, and the step view shows them. */
export function addKit(tag: string): void {
  let last: number | null = null
  const hats: number[] = []
  for (const p of ui().catalog.presets.filter(x => x.tags.includes(tag))) {
    const id = addFromPreset(p, false)
    if (!id) continue
    if (p.group === 'drums.closed-hats' || p.group === 'drums.open-hats') hats.push(id)
    last = id
  }
  // A closed hat ends the open one, as on a real kit.
  if (hats.length > 1) edit(t('undo.choke'), p => hats.reduce((q, id) => setChannel(q, id, { choke: 1 }), p))
  if (last) { focusChannel(last); showView('steps') }
}
/** A kit's name: "kit:house" is the House kit. A kit without words of its own shows its tag. */
export function kitName(tag: string): string {
  const k = `kit.${tag.slice(4)}` as Key
  return k in en ? t(k) : tag.slice(4)
}

/** A list of a menu never grows longer than a window of 720 px shows: 26 px a row. */
const MENU_ROWS = 22
/** The start of a name, short enough that two of them fit one row: "Violín, lento y suave" is "Violín". */
const brief = (name: string): string => { const head = name.split(/[,(]/)[0]!.trim(); return head.length > 18 ? `${head.slice(0, 17)}…` : head }

/** Rows of a menu; a list too long for one menu is cut into parts named by their first and last sound. */
function inParts(list: PresetInfo[], lang: 'es' | 'en', row: (x: PresetInfo) => MenuItem): MenuItem[] {
  if (list.length <= MENU_ROWS) return list.map(row)
  const parts: MenuItem[] = []
  for (let i = 0; i < list.length; i += MENU_ROWS) {
    const part = list.slice(i, i + MENU_ROWS)
    parts.push({ label: `${brief(part[0]!.name[lang])} … ${brief(part[part.length - 1]!.name[lang])}`, sub: part.map(row) })
  }
  return parts
}
/** The sounds of a shelf as rows that add a channel. */
const soundRows = (list: PresetInfo[], lang: 'es' | 'en'): MenuItem[] => inParts(list, lang, x => ({ label: x.name[lang], hear: () => hearPreset(x), run: () => addFromPreset(x) }))

/** A sound's name as lists show it: a piece of a drum kit says which kit, since two kits may each have an "Acoustic kick". */
export function soundName(p: PresetInfo, lang: 'es' | 'en'): string {
  const kit = kitOf(p)
  return kit ? `${p.name[lang]} · ${kitName(kit)}` : p.name[lang]
}

/** The list "Sound" of a channel: the sounds of the shelf its sound stands on, to change to. */
export function soundMenu(c: Channel): MenuItem[] {
  const { catalog, lang } = ui()
  return inParts(soundsLike(catalog, c.instrument), lang, p => ({ label: soundName(p, lang), checked: p.id === c.instrument.preset, hear: () => hearPreset(p, c.root), run: () => usePreset(c.id, p) }))
}

/**
 * The list of a parameter that is a choice. A long one that the engine sorted into sets (the forty-seven drum
 * models) opens as those sets, each a short list; the set of the current choice is ticked.
 */
export function choiceMenu(info: ParamInfo, value: number, pick: (i: number) => void): MenuItem[] {
  const { lang } = ui()
  const row = (i: number): MenuItem => ({ label: info.choices?.[i]?.[lang] ?? String(i), checked: i === value, run: () => pick(i) })
  if (!info.sets) return (info.choices ?? []).map((_, i) => row(i))
  return info.sets.map((s): MenuItem => ({ label: s.name[lang], checked: s.items.includes(value), sub: s.items.map(row) }))
}
/** In a menu a shelf lists the sounds that stand alone; the pieces of drum kits are found under their kit. */
const alone = (c: Catalog, group: string): PresetInfo[] => soundsOf(c, group).filter(p => !kitOf(p))

/**
 * The list behind every "add an instrument" button, sorted the way a musician looks: the drum kits, then each shelf
 * (drums by kind of drum, bass, keys ...), whatever instrument makes its sounds, and last the plain instruments.
 */
export function addMenu(): MenuItem[] {
  const { catalog, lang } = ui()
  const items: MenuItem[] = []
  const kits = kitsOf(catalog)
  if (kits.length) {
    items.push({ label: t('add.kits'), sub: kits.map((tag): MenuItem => {
      const pieces = catalog.presets.filter(x => x.tags.includes(tag))
      return { label: kitName(tag), sub: [{ label: t('add.wholeKit', { n: pieces.length }), run: () => addKit(tag) }, 'sep', ...soundRows(pieces, lang)] }
    }) })
    items.push('sep')
  }
  for (const { group, inside } of shelvesOf(catalog)) {
    const sub: MenuItem[] = [
      ...soundRows(alone(catalog, group.id), lang),
      ...inside.flatMap((g): MenuItem[] => { const list = alone(catalog, g.id); return list.length ? [{ label: g.name[lang], sub: soundRows(list, lang) }] : [] }),
    ]
    if (sub.length) items.push({ label: group.name[lang], sub })
  }
  const plain = instrumentsOf(catalog).filter(u => u.kind !== 'multi')
  if (plain.length) {
    if (items.length) items.push('sep')
    items.push({ label: t('add.plainTitle'), sub: plain.map((unit): MenuItem => ({ label: unit.name[lang], hear: unit.kind === 'sampler' ? undefined : () => hearUnit(unit.kind), run: () => addOfKind(unit.kind) })) })
  }
  return items.length ? [{ title: t('add.title') }, ...items] : [{ label: t('add.none'), disabled: true }]
}

const colorMenu = (pick: (color: string) => void, now: string): MenuItem[] => PALETTE.map((color, i) => ({ label: t('color.n', { n: i + 1 }), color, checked: color === now, run: () => pick(color) }))

/** Everything that can be done to one channel. `rename` opens the name for typing where the row shows it. */
export function channelMenu(id: number, rename: () => void): MenuItem[] {
  const p = project()
  const c = channelOf(p, id)
  if (!c) return []
  const pattern = ui().pattern
  const one = (label: string, change: (q: Project) => Project) => () => { edit(label, change) }
  return [
    { title: c.name },
    { label: t('ch.piano'), keys: 'F7', run: () => { focusChannel(id); showView('piano') } },
    { label: t('ch.rename'), keys: 'F2', run: rename },
    { label: t('ch.color'), sub: colorMenu(color => edit(t('undo.color'), q => setChannel(q, id, { color })), c.color) },
    'sep',
    { label: t('ch.fill'), sub: [2, 4, 8].map(n => ({ label: t('ch.fillEvery', { n }), run: one(t('undo.fill'), q => fillSteps(q, pattern, id, n)) })) },
    { label: t('ch.shiftLeft'), run: one(t('undo.shift'), q => shiftPart(q, pattern, id, -1)) },
    { label: t('ch.shiftRight'), run: one(t('undo.shift'), q => shiftPart(q, pattern, id, 1)) },
    { label: t('ch.clear'), run: one(t('undo.clear'), q => clearPart(q, pattern, id)) },
    'sep',
    { label: t('ch.choke'), sub: [0, 1, 2, 3, 4].map(n => ({ label: n === 0 ? t('ch.chokeNone') : t('ch.chokeN', { n }), checked: c.choke === n, run: one(t('undo.choke'), q => setChannel(q, id, { choke: n })) })) },
    { label: t('ch.hole'), checked: c.hole, run: one(t('undo.hole'), q => ({ ...q, channels: q.channels.map(x => (x.id === id ? { ...x, hole: !c.hole } : x.hole && !c.hole ? { ...x, hole: false } : x)) })) },
    { label: t('ch.ownStrip'), disabled: c.strip !== 0, run: one(t('undo.ownStrip'), q => stripForChannel(q, id)) },
    { label: t('ch.duplicate'), run: () => { if (edit(t('undo.duplicate'), q => duplicateChannel(q, id))) focusChannel(newest(project())) } },
    'sep',
    { label: t('ch.delete'), danger: true, run: () => {
      edit(t('undo.deleteChannel'), q => removeChannel(q, id))
      const left = project().channels
      if (ui().channel === id) setUi({ channel: left[0]?.id ?? 0, focus: left[0] ? { kind: 'channel', id: left[0].id } : null, pianoSel: new Set() })
    } },
  ]
}

export function newPattern(): void {
  if (!edit(t('undo.addPattern'), p => addPattern(p))) return
  openPattern(nextId(project().patterns) - 1)
}
export function clonePattern(id: number): void {
  const src = patternOf(project(), id)
  if (!src || !edit(t('undo.duplicatePattern'), p => duplicatePattern(p, id, `${src.name} ${tr(ui().lang, 'pattern.copy')}`))) return
  openPattern(nextId(project().patterns) - 1)
}
export function deletePattern(id: number): void {
  if (!edit(t('undo.deletePattern'), p => removePattern(p, id))) return
  if (!patternOf(project(), ui().pattern)) openPattern(project().patterns[0]?.id ?? 1)
}
/** The list of patterns, to choose one and to do things with the open one. */
export function patternMenu(rename: () => void): MenuItem[] {
  const p = useDoc.getState().project
  const open = ui().pattern
  const now = patternOf(p, open)
  return [
    ...p.patterns.map((x): MenuItem => ({ label: x.name || t('pattern.unnamed', { n: x.id }), color: x.color, checked: x.id === open, run: () => openPattern(x.id) })),
    'sep',
    { label: t('pattern.new'), keys: 'Ctrl+P', run: newPattern },
    { label: t('pattern.duplicate'), run: () => clonePattern(open) },
    { label: t('pattern.rename'), run: rename },
    { label: t('pattern.color'), sub: colorMenu(color => edit(t('undo.color'), q => setPattern(q, open, { color })), now?.color ?? colorAt(0)) },
    { label: t('pattern.delete'), danger: true, disabled: p.patterns.length < 2, run: () => deletePattern(open) },
  ]
}
