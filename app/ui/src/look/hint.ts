// One quiet line at the bottom of the window says what the thing under the mouse does. Anything can carry a hint:
// an element with data-hint, or a canvas that calls setHint as the mouse moves over its parts.
import { create } from 'zustand'

export const useHint = create<{ text: string }>(() => ({ text: '' }))
export const setHint = (text: string): void => { if (useHint.getState().text !== text) useHint.setState({ text }) }

/** Follows the mouse through the page and shows the nearest data-hint. Called once. */
export function watchHints(root: Document = document): () => void {
  const over = (e: Event) => {
    const el = (e.target as Element | null)?.closest?.('[data-hint]')
    // A canvas speaks for itself through setHint; leaving it clears the line.
    if (el) setHint(el.getAttribute('data-hint') ?? '')
    else if (!(e.target as Element | null)?.closest?.('canvas')) setHint('')
  }
  root.addEventListener('pointerover', over)
  return () => root.removeEventListener('pointerover', over)
}
