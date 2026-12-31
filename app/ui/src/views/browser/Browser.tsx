// The left side: sounds to pick from. The sounds stand on shelves the way a musician looks for them (kicks, basses,
// pads ...), with the drum kits first; then the sound files of your folders, and your projects. One click lets a sound be heard, a double click or a drag puts it into the song.
import { type DragEvent, type JSX, useEffect, useMemo, useState, Fragment } from 'react'
import { addFromPreset, addKit, addOfKind, hearPreset, hearUnit, kitName, usePreset } from '../../app/commands'
import { type BrowseEntry, type FileEntry, bridge } from '../../bridge'
import { type PresetInfo, instrumentsOf, kitOf, kitsOf, shelvesOf, soundFits, soundsOf } from '../../catalog'
import { type Key as WordKey, useT } from '../../i18n'
import { en } from '../../i18n/en'
import { Icon } from '../../look/icons'
import { openMenu } from '../../look/Menu'
import { IconBtn } from '../../look/parts'
import { barTicks, channelOf, songEnd } from '../../model'
import { addAudioClip, addSamplerChannel } from '../../store/actions/samples'
import { edit, project } from '../../store/doc'
import { openProject, newProject } from '../../store/files'
import { keepPeaks } from '../../store/peaks'
import { focusChannel, setUi, showView, toast, ui, useUi } from '../../store/ui'
import './browser.css'

export const PRESET_MIME = 'application/x-vodkadaw-preset'
type Tab = 'sounds' | 'files' | 'projects'

/** Tags that say what kind of instrument a sound is. The shelves say that now, so they are no mood to filter by. */
const KINDS = ['drums', 'percussion', 'bass', 'lead', 'pad', 'pluck', 'keys', 'bell', 'mallet', 'organ', 'choir', 'brass', 'strings', 'fx']

function Sounds(): JSX.Element {
  const t = useT()
  const catalog = useUi(s => s.catalog)
  const lang = useUi(s => s.lang)
  const channel = useUi(s => s.channel)
  const [find, setFind] = useState('')
  const [mood, setMood] = useState<string | null>(null)
  // With some four hundred sounds everything open would be one endless list: a shelf opens when it is asked for.
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set(['drums']))
  const [heard, setHeard] = useState<string | null>(null)
  // Tags that say how a sound feels or what music it is for; "kit:…" only groups drums and is no mood.
  // A pack of recordings brings words of its own to be found by ("violin", "bowed"): the search knows them, but only
  // the moods this program has words for become buttons.
  const moods = useMemo(() => [...new Set(catalog.presets.flatMap(p => p.tags.filter(x => !x.includes(':') && !KINDS.includes(x) && `tag.${x}` in en)))].sort(), [catalog])
  const shelves = useMemo(() => shelvesOf(catalog), [catalog])
  const word = find.trim()
  const sifting = !!word || !!mood
  // On a shelf the sounds that stand alone come first, the pieces of the drum kits after them.
  const sorted = (list: PresetInfo[]) => [...list.filter(p => !kitOf(p)), ...list.filter(p => kitOf(p))]
  const match = (p: PresetInfo) => (!mood || p.tags.includes(mood)) && soundFits(catalog, p, word)
  const kits = kitsOf(catalog)
  const tagName = (tag: string) => { const k = `tag.${tag}` as WordKey; return k in en ? t(k) : tag }
  const flip = (id: string) => setOpen(x => { const n = new Set(x); if (n.has(id)) n.delete(id); else n.add(id); return n })

  const hear = (p: PresetInfo) => { setHeard(p.id); hearPreset(p) }
  const menu = (e: React.MouseEvent, p: PresetInfo) => {
    e.preventDefault()
    const now = channelOf(project(), channel)
    openMenu({ x: e.clientX, y: e.clientY }, [
      { label: t('browser.addNew'), run: () => addFromPreset(p) },
      { label: t('browser.useOn', { name: now?.name ?? '' }), disabled: !now, run: () => now && usePreset(now.id, p) },
    ])
  }
  const row = (p: PresetInfo, deep: boolean) => (
    <Fragment key={p.id}>
      <div className={`list-row${deep ? ' deep' : ''}${heard === p.id ? ' on' : ''}`} draggable data-hint={p.credit ? t('browser.packHint', { credit: p.credit }) : t('browser.presetHint')} onClick={() => hear(p)} onDoubleClick={() => addFromPreset(p)} onContextMenu={e => menu(e, p)}
        onDragStart={e => { e.dataTransfer.setData(PRESET_MIME, p.id); e.dataTransfer.effectAllowed = 'copy' }}>
        <span className="cut grow" title={p.name[lang]}>{p.name[lang]}</span>{kitOf(p) && <span className="dim cut kit-of">{kitName(kitOf(p)!)}</span>}{p.pack && <span className="dim">{t('browser.recorded')}</span>}
      </div>
      {/* Who recorded a real instrument and under which licence: said where the sound is chosen, as some licences ask. */}
      {p.credit && heard === p.id && <p className={`credit${deep ? ' deep' : ''}`}>{t('browser.credit', { credit: p.credit })}</p>}
    </Fragment>
  )
  const plain = instrumentsOf(catalog).filter(u => u.kind !== 'multi')
  let found = 0

  return (
    <>
      <div className="find"><Icon name="search" size={13} /><input className="field" value={find} placeholder={t('browser.find')} onChange={e => setFind(e.target.value)} onKeyDown={e => e.stopPropagation()} />{find && <IconBtn icon="close" small hint={t('browser.clear')} onClick={() => setFind('')} />}</div>
      <div className="moods">{moods.map(m => <button key={m} className={`tag${mood === m ? ' on' : ''}`} aria-pressed={mood === m} onClick={() => setMood(mood === m ? null : m)}>{tagName(m)}</button>)}</div>
      <div className="scroll">
        {!sifting && kits.length > 0 && (
          <section>
            <button className="list-head" aria-expanded={open.has('kits')} data-hint={t('browser.kitHint')} onClick={() => flip('kits')}>
              <Icon name={open.has('kits') ? 'down' : 'right'} size={10} /><span className="grow">{t('browser.kits')}</span><span className="dim">{kits.length}</span>
            </button>
            {open.has('kits') && kits.map(k => <div key={k} className="list-row" data-hint={t('browser.kitHint')} onDoubleClick={() => addKit(k)}><Icon name="grid" size={13} /><span className="cut grow">{kitName(k)}</span><span className="dim">{catalog.presets.filter(p => p.tags.includes(k)).length}</span></div>)}
          </section>
        )}
        {shelves.map(({ group, inside }) => {
          const own = sorted(soundsOf(catalog, group.id).filter(match))
          const parts = inside.map(g => ({ g, list: sorted(soundsOf(catalog, g.id).filter(match)) })).filter(x => x.list.length > 0)
          const count = own.length + parts.reduce((n, x) => n + x.list.length, 0)
          if (!count) return null
          found += count
          // While something is typed, every shelf that holds an answer shows it.
          const shown = sifting || open.has(group.id)
          return (
            <section key={group.id}>
              <button className="list-head" aria-expanded={shown} onClick={() => flip(group.id)}>
                <Icon name={shown ? 'down' : 'right'} size={10} /><span className="cut grow">{group.name[lang]}</span><span className="dim">{count}</span>
              </button>
              {shown && own.map(p => row(p, false))}
              {shown && parts.map(({ g, list }) => {
                const inner = sifting || open.has(g.id)
                return (
                  <div key={g.id}>
                    <button className="list-head sub" aria-expanded={inner} onClick={() => flip(g.id)}>
                      <Icon name={inner ? 'down' : 'right'} size={10} /><span className="cut grow">{g.name[lang]}</span><span className="dim">{list.length}</span>
                    </button>
                    {inner && list.map(p => row(p, true))}
                  </div>
                )
              })}
            </section>
          )
        })}
        {sifting && found === 0 && catalog.units.length > 0 && <p className="what pad">{t('browser.noneFound')}</p>}
        {!sifting && plain.length > 0 && (
          <section>
            <button className="list-head" aria-expanded={open.has('plain')} data-hint={t('browser.plainHint')} onClick={() => flip('plain')}>
              <Icon name={open.has('plain') ? 'down' : 'right'} size={10} /><span className="cut grow">{t('add.plainTitle')}</span><span className="dim">{plain.length}</span>
            </button>
            {open.has('plain') && plain.map(unit => <div key={unit.kind} className={`list-row dim${heard === unit.kind ? ' on' : ''}`} data-hint={unit.what[lang]} onDoubleClick={() => addOfKind(unit.kind)} onClick={() => { setHeard(unit.kind); if (unit.kind !== 'sampler') hearUnit(unit.kind) }}><span className="cut grow">{unit.name[lang]}</span></div>)}
          </section>
        )}
        {!catalog.units.length && <p className="what pad">{t('add.none')}</p>}
      </div>
    </>
  )
}

function Files(): JSX.Element {
  const t = useT()
  const folders = useUi(s => s.folders)
  const [at, setAt] = useState<string | null>(null)
  const [list, setList] = useState<BrowseEntry[] | null>(null)
  const [heard, setHeard] = useState<string | null>(null)
  useEffect(() => {
    if (at === null) { setList(null); return }
    let live = true
    bridge().browse(at).then(l => { if (live) setList(l) }, e => { if (live) { setList([]); toast(String(e instanceof Error ? e.message : e), 'error') } })
    return () => { live = false }
  }, [at])
  const addFolder = async () => { const f = await bridge().askOpen('folder').catch(() => null); if (f && !ui().folders.includes(f)) setUi({ folders: [...ui().folders, f] }); if (f) setAt(f) }
  const take = async (path: string, how: 'channel' | 'clip') => {
    try {
      const { sample, peaks } = await bridge().addSample(path)
      keepPeaks(sample.id, peaks)
      if (how === 'channel') { if (edit(t('undo.addChannel'), p => addSamplerChannel(p, sample))) { focusChannel(project().channels.at(-1)!.id); showView('steps') } }
      else if (edit(t('undo.addSound'), p => addAudioClip(p, sample, Math.ceil(songEnd(p) / barTicks(p)) * barTicks(p)))) showView('song')
    } catch (e) { toast(String(e instanceof Error ? e.message : e), 'error') }
  }
  if (at === null) return (
    <div className="scroll">
      {folders.map(f => <button key={f} className="list-row" onClick={() => setAt(f)} onContextMenu={e => { e.preventDefault(); openMenu({ x: e.clientX, y: e.clientY }, [{ label: t('browser.forget'), run: () => { bridge().forgetFolder(f); setUi({ folders: ui().folders.filter(x => x !== f) }) } }]) }}><Icon name="folder" size={13} /><span className="cut grow">{f.split(/[\\/]/).filter(Boolean).pop() ?? f}</span></button>)}
      <div className="empty rel">
        {!folders.length && <p>{t('browser.noFolders')}</p>}
        <button className={`btn${folders.length ? ' quiet' : ' main'}`} onClick={() => void addFolder()}>{t('browser.addFolder')}</button>
      </div>
    </div>
  )
  const parent = at.replace(/[\\/][^\\/]+[\\/]?$/, '')
  const inRoot = folders.includes(at)
  return (
    <div className="scroll">
      <button className="list-head" onClick={() => setAt(inRoot || !parent || parent === at ? null : parent)}><Icon name="right" size={10} /><span className="cut grow">{at.split(/[\\/]/).filter(Boolean).pop()}</span><span className="dim">{t('browser.back')}</span></button>
      {list === null && <p className="what pad">…</p>}
      {list?.length === 0 && <p className="what pad">{t('browser.noSounds')}</p>}
      {list?.map(f => f.dir
        ? <button key={f.path} className="list-row" onClick={() => setAt(f.path)}><Icon name="folder" size={13} /><span className="cut grow">{f.name}</span></button>
        : <div key={f.path} className={`list-row${heard === f.path ? ' on' : ''}`} data-hint={t('browser.fileHint')} onClick={() => { setHeard(f.path); bridge().audition({ path: f.path }) }} onDoubleClick={() => void take(f.path, 'channel')}
            onContextMenu={e => { e.preventDefault(); openMenu({ x: e.clientX, y: e.clientY }, [{ label: t('browser.asChannel'), run: () => void take(f.path, 'channel') }, { label: t('browser.asClip'), run: () => void take(f.path, 'clip') }]) }}>
            <Icon name="wave" size={13} /><span className="cut grow">{f.name}</span>
          </div>)}
    </div>
  )
}

function Projects(): JSX.Element {
  const t = useT()
  const [recent, setRecent] = useState<FileEntry[]>([])
  const [demos, setDemos] = useState<FileEntry[]>([])
  useEffect(() => { void bridge().recent().then(setRecent, () => {}); void bridge().demos().then(setDemos, () => {}) }, [])
  const row = (f: FileEntry) => <button key={f.path} className="list-row" data-hint={f.path} onClick={() => void openProject(f.path)}><span className="cut grow">{f.name || f.path}</span>{f.bpm ? <span className="dim">{Math.round(f.bpm)}</span> : null}</button>
  return (
    <div className="scroll">
      <div className="row pad"><button className="btn grow" onClick={() => void newProject()}>{t('file.new')}</button><button className="btn grow" onClick={() => void openProject()}>{t('file.open')}</button></div>
      <div className="list-head static">{t('browser.recent')}</div>
      {recent.length ? recent.map(row) : <p className="what pad">{t('browser.noRecent')}</p>}
      {demos.length > 0 && <><div className="list-head static">{t('browser.demos')}</div>{demos.map(row)}</>}
    </div>
  )
}

export function Browser(): JSX.Element {
  const t = useT()
  const [tab, setTab] = useState<Tab>('sounds')
  return (
    <aside className="side left">
      <div className="seg wide" role="tablist">
        {(['sounds', 'files', 'projects'] as const).map(x => <button key={x} role="tab" aria-selected={tab === x} className={`btn small${tab === x ? ' on' : ' quiet'}`} onClick={() => { setTab(x); if (tab === x) bridge().audition(null) }}>{t(`browser.${x}`)}</button>)}
      </div>
      {tab === 'sounds' ? <Sounds /> : tab === 'files' ? <Files /> : <Projects />}
    </aside>
  )
}

/** A preset dragged out of the browser lands in the middle: on a channel's row it changes that channel's sound, anywhere else it becomes a new channel. */
export function dropPreset(e: DragEvent): void {
  const id = e.dataTransfer.getData(PRESET_MIME)
  const preset = ui().catalog.presets.find(p => p.id === id)
  if (!preset) return
  e.preventDefault()
  const row = (e.target as HTMLElement).closest('[data-channel]')
  const channel = row ? Number(row.getAttribute('data-channel')) : NaN
  if (Number.isFinite(channel) && channelOf(project(), channel)) usePreset(channel, preset)
  else addFromPreset(preset)
}
export const overPreset = (e: DragEvent): void => { if (e.dataTransfer.types.includes(PRESET_MIME)) { e.preventDefault(); e.dataTransfer.dropEffect = 'copy' } }
