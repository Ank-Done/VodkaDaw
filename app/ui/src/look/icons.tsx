// The small pictures on buttons: one line weight, one grid of 16, drawn here so that they are ours.
import type { JSX } from 'react'

const P = {
  play: 'M4.5 2.8v10.4L13 8z',
  pause: 'M4 3h3v10H4zM9 3h3v10H9z',
  stop: 'M3.5 3.5h9v9h-9z',
  rec: 'M8 3.5a4.5 4.5 0 1 0 0 9 4.5 4.5 0 0 0 0-9z',
} as const
const S = {
  undo: 'M6 3 2.5 6.5 6 10M3 6.5h6.5a3.5 3.5 0 0 1 0 7H7',
  redo: 'M10 3l3.5 3.5L10 10M13 6.5H6.5a3.5 3.5 0 0 0 0 7H9',
  metro: 'M5.5 13.5 6.8 2.5h2.4l1.3 11zM8 10.5l4-6M4.5 13.5h7',
  plus: 'M8 3v10M3 8h10',
  minus: 'M3 8h10',
  close: 'M4 4l8 8M12 4l-8 8',
  more: 'M3.5 8h.01M8 8h.01M12.5 8h.01',
  down: 'M4 6.5 8 10.5 12 6.5',
  right: 'M6.5 4 10.5 8 6.5 12',
  search: 'M7 2.5a4.5 4.5 0 1 0 0 9 4.5 4.5 0 0 0 0-9zM10.3 10.3l3.2 3.2',
  folder: 'M2 4.5h4l1.5 1.5H14v6.5H2z',
  wave: 'M2 8h1.5M5 5v6M7.5 3v10M10 6v4M12.5 7v2M14 8h.01',
  panel: 'M2.5 3h11v10h-11zM6 3v10',
  panelR: 'M2.5 3h11v10h-11zM10 3v10',
  ghost: 'M3 5.5h6v3H3zM7 9.5h6v3H7z',
  loop: 'M3 6.5a3 3 0 0 1 3-3h5l-2-2M13 9.5a3 3 0 0 1-3 3H5l2 2',
  cut: 'M8 2v12M4.5 5 8 8M11.5 5 8 8',
  draw: 'M3 13l1-3.5L10.5 3l2.5 2.5L6.5 12zM9 4.5 11.5 7',
  mute: 'M3 6h2.5L9 3v10L5.5 10H3zM11 6l3 4M14 6l-3 4',
  keys: 'M2 4h12v8H2zM5 4v5M8 4v5M11 4v5',
  grid: 'M2.5 2.5h4v4h-4zM9.5 2.5h4v4h-4zM2.5 9.5h4v4h-4zM9.5 9.5h4v4h-4z',
  lanes: 'M2 4h7v2.5H2zM6 9.5h8V12H6z',
  mixer: 'M4 2v12M8 2v12M12 2v12M2.5 10h3M6.5 5h3M10.5 8h3',
  mic: 'M8 2a2 2 0 0 0-2 2v4a2 2 0 0 0 4 0V4a2 2 0 0 0-2-2zM3.8 7.5a4.2 4.2 0 0 0 8.4 0M8 11.7V14M5.5 14h5',
  words: 'M2 2.5h12v8.5H7.5L4.5 13.5V11H2zM5 5.5h6M5 8h4',
  line: 'M2 12.5 5.5 6.5l4 3.5 4.5-6.5M4.3 6.5a1.2 1.2 0 1 0 2.4 0 1.2 1.2 0 1 0-2.4 0M8.3 10a1.2 1.2 0 1 0 2.4 0 1.2 1.2 0 1 0-2.4 0',
} as const
export type IconName = keyof typeof P | keyof typeof S

export function Icon({ name, size = 16 }: { name: IconName; size?: number }): JSX.Element {
  const solid = name in P
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" aria-hidden="true" fill={solid ? 'currentColor' : 'none'} stroke={solid ? 'none' : 'currentColor'} strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round">
      <path d={solid ? P[name as keyof typeof P] : S[name as keyof typeof S]} />
    </svg>
  )
}
