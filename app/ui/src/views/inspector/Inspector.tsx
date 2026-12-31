// The right side: the instrument or the effect that was touched last. Every knob is drawn from the catalog; a few
// groups get a picture that says what they do.
import { type JSX, useReducer } from 'react'
import { choiceMenu, soundMenu } from '../../app/commands'
import { type Catalog, type Lang, type ParamInfo, type UnitInfo, unitOf, oneNote } from '../../catalog'
import { type Key as WordKey, useT } from '../../i18n'
import { en } from '../../i18n/en'
import { LineButton } from '../../look/LineButton'
import { type MenuItem, openMenu } from '../../look/Menu'
import { ParamKnob } from '../../look/ParamKnob'
import { Icon } from '../../look/icons'
import { Pick } from '../../look/parts'
import type { Channel, Slot, Strip, Target } from '../../model'
import { noteName } from '../../model/music'
import { setChannel } from '../../store/actions/channels'
import { addStrip, setSlot } from '../../store/actions/mixer'
import { getTarget } from '../../store/actions/target'
import { edit, useDoc } from '../../store/doc'
import { peaksFor } from '../../store/peaks'
import { setParam } from '../../store/sync'
import { setUi, showView, useUi } from '../../store/ui'
import { Envelope, EqCurve, FilterCurve, Peaks, Wave } from './pictures'
import { StepBars } from './StepBars'

/** A parameter that is a short list: shown as the list, not as a knob that has to be read. */
function Choice({ target, info, lang }: { target: Target; info: ParamInfo; lang: Lang }): JSX.Element {
  const t = useT()
  const catalog = useUi(s => s.catalog)
  const value = useDoc(s => Math.round(getTarget(s.project, target, catalog)))
  return (
    <div className="choice-row">
      <span className="label cut">{info.name[lang]}</span>
      <Pick label={info.choices?.[value]?.[lang] ?? String(value)} hint={info.name[lang]} items={() => choiceMenu(info, value, i => setParam(target, i, t('undo.turn', { name: info.name[lang] })))} />
    </div>
  )
}

function Group({ id, params, unit, make, color, get, owner }: { id: string; owner: string; params: ParamInfo[]; unit: UnitInfo; make: (param: string) => Target; color: string; get: (id: string) => number }): JSX.Element {
  const t = useT()
  const lang = useUi(s => s.lang)
  const key = `group.${id}` as WordKey
  const has = (...ids: string[]) => ids.every(x => unit.params.some(p => p.id === x))
  let picture: JSX.Element | null = null
  // Which picture belongs to a group is read off the names of its parameters, so a new instrument gets them for free.
  const n = id.match(/\d$/)?.[0] ?? ''
  if (id === 'amp' && has('attack', 'decay', 'sustain', 'release')) picture = <Envelope a={get('attack')} d={get('decay')} s={get('sustain')} r={get('release')} color={color} />
  else if (id === 'filterEnv' && has('filterAttack', 'filterDecay', 'filterSustain', 'filterRelease')) picture = <Envelope a={get('filterAttack')} d={get('filterDecay')} s={get('filterSustain')} r={get('filterRelease')} color={color} />
  else if (n && has(`attack${n}`, `decay${n}`, `sustain${n}`, `release${n}`) && params.some(p => p.id === `attack${n}`)) picture = <Envelope a={get(`attack${n}`)} d={get(`decay${n}`)} s={get(`sustain${n}`)} r={get(`release${n}`)} color={color} />
  else if (id === 'filter' && has('cutoff', 'reso')) picture = <FilterCurve cutoff={get('cutoff')} reso={get('reso')} type={has('filterType') ? get('filterType') : 0} color={color} />
  else if (n && params.some(p => p.id === `wave${n}`)) picture = <Wave shape={get(`wave${n}`)} pulse={has(`pulse${n}`) ? get(`pulse${n}`) : 0.5} color={color} />
  else if (unit.kind === 'eq' && id === 'band1' && has('freq1', 'gain1')) {
    // The first band is a low shelf and the last a high shelf, the ones between are bells: so the engine says.
    const all = [1, 2, 3, 4, 5, 6, 7, 8].filter(i => has(`freq${i}`, `gain${i}`))
    picture = <EqCurve color={color} lowCut={has('lowCut') ? get('lowCut') : 0} highCut={has('highCut') ? get('highCut') : Infinity}
      bands={all.map((i, k) => ({ freq: get(`freq${i}`), gain: get(`gain${i}`), q: has(`q${i}`) ? get(`q${i}`) : 1, shape: k === 0 ? 'low' : k === all.length - 1 ? 'high' : 'bell' }))} />
  }
  // Sixteen values called step1 to step16 are a row of bars to draw across, not sixteen knobs.
  const bars = id === 'steps' ? params.filter(p => /^step\d+$/.test(p.id)) : []
  const lists = params.filter(p => p.choices && p.choices.length > 2)
  const knobs = params.filter(p => !lists.includes(p) && !bars.includes(p))
  return (
    <section className="group">
      <h3>{key in en ? t(key) : id}</h3>
      {picture}
      {bars.length > 0 && <StepBars params={bars} make={make} color={color} get={get} />}
      {lists.map(p => <Choice key={p.id} target={make(p.id)} info={p} lang={lang} />)}
      {knobs.length > 0 && <div className="knobs">{knobs.map(p => <ParamKnob key={p.id} target={make(p.id)} info={p} color={color} owner={owner} />)}</div>}
    </section>
  )
}

function Knobs({ unit, make, color, catalog, owner }: { unit: UnitInfo; owner: string; make: (param: string) => Target; color: string; catalog: Catalog }): JSX.Element {
  // The pictures read values while the knobs turn; the project changes on every turn, so this follows.
  const project = useDoc(s => s.project)
  const get = (id: string) => getTarget(project, make(id), catalog)
  const groups: string[] = []
  for (const p of unit.params) if (!groups.includes(p.group)) groups.push(p.group)
  return <>{groups.map(g => <Group key={g} id={g} unit={unit} params={unit.params.filter(p => p.group === g)} make={make} color={color} get={get} owner={owner} />)}</>
}

function ChannelPanel({ c }: { c: Channel }): JSX.Element {
  const t = useT()
  const lang = useUi(s => s.lang)
  const catalog = useUi(s => s.catalog)
  const strips = useDoc(s => s.project.mixer)
  const sample = useDoc(s => s.project.samples.find(x => x.id === c.instrument.sample))
  const [, again] = useReducer((x: number) => x + 1, 0)
  const unit = unitOf(catalog, c.instrument.kind)
  const presets = catalog.presets.filter(p => p.kind === c.instrument.kind)
  const now = presets.find(p => p.id === c.instrument.preset)
  const strip = strips.find(s => s.id === c.strip)
  const stripMenu = (): MenuItem[] => [
    ...strips.map((s): MenuItem => ({ label: s.name, color: s.color, checked: s.id === c.strip, run: () => { edit(t('undo.route'), p => setChannel(p, c.id, { strip: s.id })) } })),
    'sep',
    { label: t('ch.ownStrip'), run: () => { edit(t('undo.ownStrip'), p => { const q = addStrip(p, c.name, c.color); return setChannel(q, c.id, { strip: q.mixer[q.mixer.length - 1]!.id }) }) } },
  ]
  return (
    <>
      <h2><span className="chip" style={{ background: c.color }} /><span className="cut grow">{c.name}</span><span className="dim cut">{unit?.name[lang] ?? c.instrument.kind}</span><LineButton words owner={{ kind: 'channel', id: c.id }} /></h2>
      <div className="scroll">
        <section className="group first">
          {presets.length > 0 && <div className="choice-row"><span className="label">{t('ins.sound')}</span><Pick label={now?.name[lang] ?? t('ins.own')} hint={t('ins.soundHint')} items={() => soundMenu(c)} /></div>}
          {/* Who recorded a real instrument and under which licence: some licences ask that it be said where the sound is used. */}
          {now?.credit && <p className="what credit">{t('browser.credit', { credit: now.credit })}</p>}
          {c.instrument.kind === 'synth' && <div className="choice-row"><span className="label">{t('ins.playing')}</span><span className="row two">
            {[true, false].map(chords => <button key={String(chords)} className={`btn small${oneNote(c.instrument) !== chords ? ' on' : ''}`} aria-pressed={oneNote(c.instrument) !== chords} data-hint={t(chords ? 'ins.chordsHint' : 'ins.oneNoteHint')}
              onClick={() => { if (oneNote(c.instrument) === chords) setParam({ of: 'channel', id: c.id, param: 'mode' }, chords ? 0 : 2, t('undo.playing')) }}>{t(chords ? 'ins.chords' : 'ins.oneNote')}</button>)}
          </span></div>}
          <div className="choice-row"><span className="label">{t('ins.strip')}</span><Pick label={<><span className="chip" style={{ background: strip?.color }} /><span className="cut">{strip?.name ?? 'Master'}</span></>} hint={t('ins.stripHint')} items={stripMenu} /></div>
          <div className="choice-row"><span className="label">{t('ins.root')}</span><Pick label={noteName(c.root)} hint={t('ins.rootHint')} items={() => [36, 48, 60, 72, 84].map(n => ({ label: noteName(n), checked: n === c.root, run: () => { edit(t('undo.root'), p => setChannel(p, c.id, { root: n })) } }))} /></div>
          {sample && <><Peaks peaks={peaksFor([sample.id], again).get(sample.id)} color={c.color} /><p className="dim cut">{sample.name} · {(sample.frames / sample.rate).toFixed(2)} s</p></>}
          {unit && <p className="what">{unit.what[lang]}</p>}
        </section>
        {unit ? <Knobs unit={unit} catalog={catalog} color={c.color} owner={c.name} make={param => ({ of: 'channel', id: c.id, param })} /> : <p className="what pad">{t('ins.unknown', { kind: c.instrument.kind })}</p>}
      </div>
    </>
  )
}

function SlotPanel({ strip, slot, index }: { strip: Strip; slot: Slot; index: number }): JSX.Element {
  const t = useT()
  const lang = useUi(s => s.lang)
  const catalog = useUi(s => s.catalog)
  const unit = unitOf(catalog, slot.kind)
  return (
    <>
      <h2><span className="chip" style={{ background: strip.color }} /><span className="cut grow">{unit?.name[lang] ?? slot.kind}</span><span className="dim cut">{strip.name}</span><LineButton words owner={{ kind: 'slot', strip: strip.id, slot: index }} /></h2>
      <div className="scroll">
        <section className="group first">
          <div className="row">
            <button className={`btn small${slot.on ? ' on' : ''}`} aria-pressed={slot.on} data-hint={t('mixer.bypass')} onClick={() => edit(t('undo.bypass'), p => setSlot(p, strip.id, index, { on: !slot.on }))}>{slot.on ? t('ins.on') : t('ins.off')}</button>
            <span className="grow" />
            <ParamKnob target={{ of: 'slot', strip: strip.id, slot: index, param: 'mix' }} color={strip.color} owner={unit?.name[lang]} />
          </div>
          {unit && <p className="what">{unit.what[lang]}</p>}
        </section>
        {unit ? <Knobs unit={unit} catalog={catalog} color={strip.color} owner={`${strip.name} · ${unit.name[lang]}`} make={param => ({ of: 'slot', strip: strip.id, slot: index, param })} /> : <p className="what pad">{t('ins.unknown', { kind: slot.kind })}</p>}
      </div>
    </>
  )
}

function StripPanel({ strip }: { strip: Strip }): JSX.Element {
  const t = useT()
  const lang = useUi(s => s.lang)
  const catalog = useUi(s => s.catalog)
  return (
    <>
      <h2><span className="chip" style={{ background: strip.color }} /><span className="cut grow">{strip.name}</span><span className="dim">{t('ins.stripKind')}</span><LineButton words owner={{ kind: 'strip', id: strip.id }} /></h2>
      <div className="scroll">
        <section className="group first">
          <div className="knobs">
            <ParamKnob target={{ of: 'strip', id: strip.id, param: 'volumeDb' }} color={strip.color} owner={strip.name} />
            <ParamKnob target={{ of: 'strip', id: strip.id, param: 'pan' }} color={strip.color} owner={strip.name} />
            <ParamKnob target={{ of: 'strip', id: strip.id, param: 'width' }} color={strip.color} owner={strip.name} />
          </div>
        </section>
        <section className="group">
          <h3>{t('ins.effects')}</h3>
          {strip.slots.length === 0 && <p className="what">{t('ins.noEffects')}</p>}
          {strip.slots.map((s, i) => <button key={i} className="list-row" onClick={() => setUi({ focus: { kind: 'slot', strip: strip.id, slot: i } })}><span className="cut grow">{unitOf(catalog, s.kind)?.name[lang] ?? s.kind}</span><Icon name="right" size={12} /></button>)}
          <button className="btn quiet" onClick={() => showView('mixer')}>{t('ins.toMixer')}</button>
        </section>
      </div>
    </>
  )
}

export function Inspector(): JSX.Element {
  const t = useT()
  const focus = useUi(s => s.focus)
  const channel = useDoc(s => (focus?.kind === 'channel' ? s.project.channels.find(c => c.id === focus.id) : undefined))
  const strip = useDoc(s => (focus?.kind === 'strip' || focus?.kind === 'slot' ? s.project.mixer.find(x => x.id === (focus.kind === 'strip' ? focus.id : focus.strip)) : undefined))
  const slot = focus?.kind === 'slot' ? strip?.slots[focus.slot] : undefined
  return (
    <aside className="side right" onContextMenu={e => { if ((e.target as HTMLElement).closest('.pic')) openMenu({ x: e.clientX, y: e.clientY }, []) }}>
      {channel ? <ChannelPanel key={channel.id} c={channel} />
        : strip && slot && focus?.kind === 'slot' ? <SlotPanel key={`${strip.id}:${focus.slot}`} strip={strip} slot={slot} index={focus.slot} />
          : strip ? <StripPanel strip={strip} />
            : <><h2>{t('ins.title')}</h2><div className="empty rel"><p>{t('ins.empty')}</p></div></>}
    </aside>
  )
}
