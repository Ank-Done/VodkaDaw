// The middle of the window: two panes, one above the other, with a border that can be moved. Each shows one of the
// four views; which one is chosen on its own bar, where the tools of that view stand too.
import { type JSX, type PointerEvent, useRef } from 'react'
import { useT } from '../i18n'
import { Icon, type IconName } from '../look/icons'
import { type View, VIEWS, setUi, ui, useUi } from '../store/ui'
import { dropPreset, overPreset } from '../views/browser/Browser'
import { Mixer, MixerTools } from '../views/mixer/Mixer'
import { Piano } from '../views/piano/Piano'
import { PianoTools } from '../views/piano/PianoTools'
import { Song } from '../views/song/Song'
import { SongTools } from '../views/song/SongTools'
import { Singer, SingerTools } from '../views/singer/Singer'
import { Steps, StepsTools } from '../views/steps/Steps'
import { Voice } from '../views/voice/Voice'
import { VoiceTools } from '../views/voice/VoiceTools'

const BODY: Record<View, () => JSX.Element> = { steps: Steps, piano: Piano, song: Song, mixer: Mixer, voice: Voice, singer: Singer }
const TOOLS: Record<View, () => JSX.Element> = { steps: StepsTools, piano: PianoTools, song: SongTools, mixer: MixerTools, voice: VoiceTools, singer: SingerTools }
const ICON: Record<View, IconName> = { steps: 'grid', piano: 'keys', song: 'lanes', mixer: 'mixer', voice: 'mic', singer: 'words' }
const KEY: Record<View, string> = { steps: 'F6', piano: 'F7', song: 'F5', mixer: 'F9', voice: 'F4', singer: 'F10' }

function choose(pane: 0 | 1, view: View): void {
  const panes: [View, View] = [...ui().panes]
  const other = pane === 0 ? 1 : 0
  // A view is on screen once: taking the one the other pane shows swaps the two.
  if (panes[other] === view) panes[other] = panes[pane]
  panes[pane] = view
  setUi({ panes, active: pane })
}

function Pane({ index, view, active }: { index: 0 | 1; view: View; active: boolean }): JSX.Element {
  const t = useT()
  const Body = BODY[view]
  const Tools = TOOLS[view]
  return (
    <section className={`pane${active ? ' active' : ''}`} data-pane={index} onPointerDownCapture={() => { if (ui().active !== index) setUi({ active: index }) }}>
      <div className="pane-bar">
        <div className="tabs" role="tablist">
          {VIEWS.map(v => (
            <button key={v} role="tab" aria-selected={v === view} className={`tab${v === view ? ' on' : ''}`} data-hint={`${t(`view.${v}Hint`)} (${KEY[v]})`} onClick={() => choose(index, v)}>
              <Icon name={ICON[v]} size={14} />{v === view && <span>{t(`view.${v}`)}</span>}
            </button>
          ))}
        </div>
        <Tools />
      </div>
      <div className="pane-body"><Body /></div>
    </section>
  )
}

export function Panes(): JSX.Element {
  const t = useT()
  const panes = useUi(s => s.panes)
  const split = useUi(s => s.split)
  const active = useUi(s => s.active)
  const box = useRef<HTMLDivElement>(null)
  const drag = useRef(false)
  const single = split >= 0.97
  const move = (e: PointerEvent) => {
    if (!drag.current || !box.current) return
    const r = box.current.getBoundingClientRect()
    const share = (e.clientY - r.top) / r.height
    // Pulled almost to the bottom, the lower pane goes away; it comes back with a double click or a pull.
    setUi({ split: share > 0.9 ? 1 : Math.min(0.85, Math.max(0.15, share)) })
  }
  return (
    <div className="panes" ref={box} onDragOver={overPreset} onDrop={dropPreset}>
      <div className="pane-slot" style={{ flex: single ? '1 1 0' : `${split} 1 0` }}><Pane index={0} view={panes[0]} active={active === 0 || single} /></div>
      <div className={`splitter${single ? ' closed' : ''}`} data-hint={t('pane.splitHint')} onPointerDown={e => { e.currentTarget.setPointerCapture(e.pointerId); drag.current = true }}
        onPointerMove={move} onPointerUp={() => { drag.current = false }} onDoubleClick={() => setUi({ split: single ? 0.5 : 1, active: 0 })} />
      {!single && <div className="pane-slot" style={{ flex: `${1 - split} 1 0` }}><Pane index={1} view={panes[1]} active={active === 1} /></div>}
    </div>
  )
}
