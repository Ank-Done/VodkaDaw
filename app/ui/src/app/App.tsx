// The window: the bar on top, the browser on the left, the two panes in the middle, the instrument on the right, one
// line at the bottom. Menus, dialogs, hints and the small messages lie above it all.
import type { JSX } from 'react'
import { MenuHost } from '../look/Menu'
import { useUi } from '../store/ui'
import { Browser } from '../views/browser/Browser'
import { Inspector } from '../views/inspector/Inspector'
import { MicBadge } from '../views/voice/Voice'
import { Dialogs } from './Dialogs'
import { Hints } from './Hints'
import { Panes } from './Panes'
import { StatusBar } from './StatusBar'
import { TopBar } from './TopBar'

export function App(): JSX.Element {
  const browser = useUi(s => s.browser)
  const inspector = useUi(s => s.inspector)
  const toast = useUi(s => s.toast)
  return (
    <div className="app" onContextMenu={e => { if (!(e.target as HTMLElement).closest('input')) e.preventDefault() }}>
      <TopBar />
      <main className="work">
        {browser && <Browser />}
        <Panes />
        {inspector && <Inspector />}
      </main>
      <StatusBar />
      <MicBadge />
      <Hints />
      <Dialogs />
      <MenuHost />
      {toast && <div key={toast.id} className={`toast ${toast.kind}`} role="status">{toast.text}</div>}
    </div>
  )
}
