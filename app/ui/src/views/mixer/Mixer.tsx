// The mixer: a strip for the master and one for each group of instruments. Level, pan, mute, solo, the effects in
// their places, sends, and where the strip plays into.
import { type JSX, type PointerEvent, useRef, useState } from 'react'
import { PAN, SEND, WIDTH, effectsOf, showValue, unitOf } from '../../catalog'
import { useT } from '../../i18n'
import { Fader } from '../../look/Fader'
import { LineButton } from '../../look/LineButton'
import { type MenuItem, openMenu } from '../../look/Menu'
import { ParamKnob } from '../../look/ParamKnob'
import { ProjectKnob } from '../../look/ProjectKnob'
import { IconBtn, Rename } from '../../look/parts'
import { PALETTE, type Strip } from '../../model'
import { addSend, addSlot, addStrip, moveSlot, reaches, removeSend, removeSlot, removeStrip, setSend, setSlot, setSlotListens, setStrip, soloStrip, stripForChannel } from '../../store/actions/mixer'
import { edit, useDoc } from '../../store/doc'
import { setUi, ui, useUi } from '../../store/ui'

export function MixerTools(): JSX.Element {
  const t = useT()
  const channel = useUi(s => s.channel)
  const loose = useDoc(s => s.project.channels.find(c => c.id === channel && c.strip === 0))
  return (
    <>
      <span className="grow" />
      {loose && <button className="btn quiet" data-hint={t('mixer.forChannelHint')} onClick={() => edit(t('undo.ownStrip'), p => stripForChannel(p, loose.id))}>{t('mixer.forChannel', { name: loose.name })}</button>}
      <button className="btn quiet" data-hint={t('mixer.addHint')} onClick={() => edit(t('undo.addStrip'), p => addStrip(p, t('mixer.newName', { n: p.mixer.length })))}>+ {t('mixer.add')}</button>
    </>
  )
}

function Slots({ s }: { s: Strip }): JSX.Element {
  const t = useT()
  const lang = useUi(st => st.lang)
  const catalog = useUi(st => st.catalog)
  const focus = useUi(st => st.focus)
  const drag = useRef<{ from: number; y: number } | null>(null)
  const strips = useDoc(st => st.project.mixer)
  const add = (el: Element) => openMenu(el, [{ title: t('mixer.addEffect') }, ...effectsOf(catalog).map((u): MenuItem => ({
    label: u.name[lang], run: () => { if (edit(t('undo.addEffect'), p => { const q = addSlot(p, s.id, u.kind); return u.mix === undefined ? q : setSlot(q, s.id, s.slots.length, { mix: u.mix }) })) setUi({ focus: { kind: 'slot', strip: s.id, slot: s.slots.length }, inspector: true }) },
  }))])
  const menu = (e: React.MouseEvent, i: number) => {
    e.preventDefault()
    const slot = s.slots[i]!
    const gone = () => { const f = ui().focus; if (f?.kind === 'slot' && f.strip === s.id) setUi({ focus: { kind: 'strip', id: s.id } }) }
    openMenu({ x: e.clientX, y: e.clientY }, [
      { label: slot.on ? t('mixer.bypass') : t('mixer.unbypass'), run: () => edit(t('undo.bypass'), p => setSlot(p, s.id, i, { on: !slot.on })) },
      { label: t('mixer.up'), disabled: i === 0, run: () => { edit(t('undo.moveEffect'), p => moveSlot(p, s.id, i, i - 1)); gone() } },
      { label: t('mixer.down'), disabled: i === s.slots.length - 1, run: () => { edit(t('undo.moveEffect'), p => moveSlot(p, s.id, i, i + 1)); gone() } },
      ...(slot.kind === 'comp' || slot.kind === 'duck' ? [{ label: t('mixer.listens'), sub: [
        { label: t('mixer.listensSelf'), checked: slot.listens === undefined, run: () => edit(t('undo.listens'), p => setSlotListens(p, s.id, i, null)) },
        ...strips.filter(x => x.id !== s.id && x.id !== 0).map((x): MenuItem => ({ label: x.name, color: x.color, checked: slot.listens === x.id, run: () => edit(t('undo.listens'), p => setSlotListens(p, s.id, i, x.id)) })),
      ] } satisfies MenuItem] : []),
      'sep',
      { label: t('mixer.removeEffect'), danger: true, run: () => { edit(t('undo.removeEffect'), p => removeSlot(p, s.id, i)); gone() } },
    ])
  }
  // A slot is sorted by pulling it up or down past its neighbours.
  const up = (e: PointerEvent, i: number) => {
    const d = drag.current
    drag.current = null
    if (!d) return
    const to = Math.min(s.slots.length - 1, Math.max(0, d.from + Math.round((e.clientY - d.y) / 24)))
    if (to !== d.from) { edit(t('undo.moveEffect'), p => moveSlot(p, s.id, d.from, to)); setUi({ focus: { kind: 'slot', strip: s.id, slot: to } }) }
    else setUi({ focus: { kind: 'slot', strip: s.id, slot: i }, inspector: true })
  }
  return (
    <div className="slots">
      {s.slots.map((slot, i) => (
        <div key={i} className={`slot${slot.on ? '' : ' off'}${focus?.kind === 'slot' && focus.strip === s.id && focus.slot === i ? ' open' : ''}`} data-hint={t('mixer.slotHint')}
          onPointerDown={e => { if (e.button === 0) { e.currentTarget.setPointerCapture(e.pointerId); drag.current = { from: i, y: e.clientY } } }} onPointerUp={e => up(e, i)} onContextMenu={e => menu(e, i)}>
          <button className={`led${slot.on ? ' on' : ''}`} aria-label={t('mixer.bypass')} onPointerDown={e => e.stopPropagation()} onClick={() => edit(t('undo.bypass'), p => setSlot(p, s.id, i, { on: !slot.on }))} />
          <span className="cut grow">{unitOf(catalog, slot.kind)?.name[lang] ?? slot.kind}</span>
          <LineButton owner={{ kind: 'slot', strip: s.id, slot: i }} />
        </div>
      ))}
      <button className="slot add" data-hint={t('mixer.addEffectHint')} onClick={e => add(e.currentTarget)}>+ {t('mixer.effect')}</button>
    </div>
  )
}

function StripCol({ s, index }: { s: Strip; index: number }): JSX.Element {
  const t = useT()
  const lang = useUi(st => st.lang)
  const focus = useUi(st => st.focus)
  const strips = useDoc(st => st.project.mixer)
  // The list is filtered here, not in the selector: a selector must give the same thing back for the same project.
  const channels = useDoc(st => st.project.channels)
  const feeds = channels.filter(c => c.strip === s.id)
  const [naming, setNaming] = useState(false)
  const master = s.id === 0
  const open = (focus?.kind === 'strip' && focus.id === s.id) || (focus?.kind === 'slot' && focus.strip === s.id)
  const project = () => useDoc.getState().project
  // Sound may go to any strip from which it cannot come back here: no rings.
  const routes = (to: (id: number) => void, now: number | null, also: (x: Strip) => boolean = () => true): MenuItem[] => {
    const list = strips.filter(x => x.id !== s.id && also(x) && !reaches(project(), x.id, s.id)).map((x): MenuItem => ({ label: x.name, color: x.color, checked: x.id === now, run: () => to(x.id) }))
    return list.length ? list : [{ label: t('mixer.nowhere'), disabled: true }]
  }
  const menu = (e: React.MouseEvent) => {
    e.preventDefault()
    openMenu({ x: e.clientX, y: e.clientY }, [
      { title: s.name },
      { label: t('ch.rename'), run: () => setNaming(true) },
      { label: t('ch.color'), sub: PALETTE.map((color, i) => ({ label: t('color.n', { n: i + 1 }), color, checked: color === s.color, run: () => { edit(t('undo.color'), p => setStrip(p, s.id, { color })) } })) },
      'sep',
      { label: t('mixer.removeStrip'), danger: true, disabled: master, run: () => { edit(t('undo.removeStrip'), p => removeStrip(p, s.id)); setUi({ focus: null }) } },
    ])
  }
  return (
    <div className={`strip${open ? ' open' : ''}${master ? ' master' : ''}${s.mute ? ' muted' : ''}`} onPointerDown={() => { if (!open) setUi({ focus: { kind: 'strip', id: s.id } }) }}>
      <div className="strip-name" style={{ ['--c' as string]: s.color }} onContextMenu={menu} data-hint={t('mixer.nameHint')}>
        <Rename value={s.name} editing={naming || undefined} onClose={() => setNaming(false)} onDone={name => edit(t('undo.rename'), p => setStrip(p, s.id, { name }))} />
      </div>
      <div className="feeds" data-hint={feeds.length ? t('mixer.feeds', { names: feeds.map(c => c.name).join(', ') }) : master ? t('mixer.feedsMaster') : t('mixer.feedsNone')}>
        {feeds.slice(0, 8).map(c => <i key={c.id} style={{ background: c.color }} />)}
      </div>
      <Slots s={s} />
      <div className="sends">
        {s.sends.map(send => {
          const to = strips.find(x => x.id === send.to)
          return (
            <div key={send.to} className="send" onContextMenu={e => { e.preventDefault(); edit(t('undo.removeSend'), p => removeSend(p, s.id, send.to)) }} data-hint={t('mixer.sendHint', { name: to?.name ?? '', value: showValue(SEND, send.db, lang) })}>
              <ProjectKnob info={SEND} value={send.db} change={(p, v) => setSend(p, s.id, send.to, v)} label={false} size={20} color={to?.color} mergeKey={`send:${s.id}:${send.to}`} />
              <span className="cut">{to?.name}</span>
            </div>
          )
        })}
        {!master && <button className="slot add" data-hint={t('mixer.addSendHint')} onClick={e => openMenu(e.currentTarget, [{ title: t('mixer.sendTo') },
          ...routes(id => edit(t('undo.addSend'), p => addSend(p, s.id, id)), null, x => x.id !== 0 && x.id !== s.out && !s.sends.some(y => y.to === x.id))])}>+ {t('mixer.send')}</button>}
      </div>
      <div className="strip-knobs">
        <ParamKnob target={{ of: 'strip', id: s.id, param: 'pan' }} info={PAN} label={false} size={24} color={s.color} owner={s.name} />
        <ParamKnob target={{ of: 'strip', id: s.id, param: 'width' }} info={WIDTH} label={false} size={24} color={s.color} owner={s.name} />
        <LineButton owner={{ kind: 'strip', id: s.id }} />
      </div>
      <Fader target={{ of: 'strip', id: s.id, param: 'volumeDb' }} value={s.volumeDb} color={s.color} name={s.name} strip={index} />
      <div className="db">{showValue({ unit: 'dB', min: -60, max: 12 }, s.volumeDb, lang).replace(' dB', '')}</div>
      <div className="row ms">
        <button className={`btn small${s.mute ? ' on' : ''}`} aria-pressed={s.mute} data-hint={t('mixer.muteHint')} onClick={() => edit(t('undo.mute'), p => setStrip(p, s.id, { mute: !s.mute }))}>M</button>
        {!master && <button className={`btn small${s.solo ? ' on' : ''}`} aria-pressed={s.solo} data-hint={t('mixer.soloHint')} onClick={e => edit(t('undo.solo'), p => soloStrip(p, s.id, e.shiftKey))}>S</button>}
      </div>
      {!master && (
        <button className="out cut" data-hint={t('mixer.outHint')} onClick={e => openMenu(e.currentTarget, [{ title: t('mixer.outTo') }, ...routes(id => edit(t('undo.out'), p => setStrip(p, s.id, { out: id })), s.out)])}>
          → {strips.find(x => x.id === s.out)?.name ?? 'Master'}
        </button>
      )}
    </div>
  )
}

export function Mixer(): JSX.Element {
  const t = useT()
  const strips = useDoc(s => s.project.mixer)
  return (
    <div className="mixer">
      {strips.map((s, i) => <StripCol key={s.id} s={s} index={i} />)}
      <div className="strip ghost">
        <IconBtn icon="plus" quiet={false} hint={t('mixer.addHint')} onClick={() => edit(t('undo.addStrip'), p => addStrip(p, t('mixer.newName', { n: p.mixer.length })))} />
        {strips.length === 1 && <p>{t('mixer.empty')}</p>}
      </div>
    </div>
  )
}
