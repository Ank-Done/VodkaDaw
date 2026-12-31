// The look, in one place. Dark, quiet, precise: the window itself has no colour at all, so that the only colour on
// screen is music: channels, patterns, strips. Canvases read these values directly; CSS gets them as variables.
export const tokens = {
  bg0: '#0e1013', // behind everything, and the floor of the big views
  bg1: '#14171b', // panes
  bg2: '#1a1e23', // bars and panels
  bg3: '#232830', // things to press
  bg4: '#2e343e', // under the mouse
  line: '#272c34', // hairlines between areas
  line2: '#3a414c', // edges of things to press
  text: '#e1e5eb',
  text2: '#a5adba', // labels: 7:1 on bg2
  text3: '#7a8391', // hints and what is switched off: 4.5:1 on bg2
  focus: '#f1f3f6', // the play line, selection, the ring of the keyboard focus
  rec: '#e5574f',
  warn: '#e0b050',
  // The big views
  gridBar: '#3a414c',
  gridBeat: '#272c34',
  gridStep: '#1c2026',
  rowDark: '#121418',
  rowLight: '#171a1f',
  rowKey: '#1c2027', // rows of the notes that belong to the key
  keyWhite: '#c9ced6',
  keyBlack: '#1d2026',
} as const

export const sizes = { top: 44, bar: 30, status: 24, browser: 232, inspector: 292, radius: 4 } as const
export const font = '"Segoe UI Variable Text", "Segoe UI", system-ui, -apple-system, sans-serif'
export const canvasFont = (px: number, weight = 400): string => `${weight} ${px}px ${font}`

/** Writes the tokens into the page as CSS variables. Called once, before the first picture. */
/** The names the styles know the tokens by: "--bg0", "--line2", "--grid-step", "--s-top". */
export function cssVars(): Record<string, string> {
  const out: Record<string, string> = { '--font': font }
  for (const [k, v] of Object.entries(tokens)) out[`--${k.replace(/[A-Z]/g, m => `-${m.toLowerCase()}`)}`] = v
  for (const [k, v] of Object.entries(sizes)) out[`--s-${k}`] = `${v}px`
  return out
}
export function applyTokens(root: HTMLElement = document.documentElement): void {
  for (const [k, v] of Object.entries(cssVars())) root.style.setProperty(k, v)
}

/** A colour with see-through, for canvases: "#rrggbb" and 0 to 1. */
export function alpha(hex: string, a: number): string {
  const n = parseInt(hex.slice(1), 16)
  return `rgba(${(n >> 16) & 255},${(n >> 8) & 255},${n & 255},${a})`
}
/** A colour pulled towards black (t below 0) or white (t above 0). */
export function shade(hex: string, t: number): string {
  const n = parseInt(hex.slice(1), 16)
  const to = t < 0 ? 0 : 255
  const k = Math.abs(t)
  const ch = (v: number) => Math.round(v + (to - v) * k)
  return `rgb(${ch((n >> 16) & 255)},${ch((n >> 8) & 255)},${ch(n & 255)})`
}
/** Black or white, whichever can be read on this colour. */
export function inkOn(hex: string): string {
  const n = parseInt(hex.slice(1), 16)
  const lum = (0.299 * ((n >> 16) & 255) + 0.587 * ((n >> 8) & 255) + 0.114 * (n & 255)) / 255
  return lum > 0.55 ? '#0e1013' : '#f1f3f6'
}
