// Small pictures that say what a group of knobs does: the shape of an envelope, the curve of a filter, a wave, the
// bands of an equaliser. They follow the knobs while these turn.
import type { JSX } from 'react'
import { tokens } from '../../look/tokens'

const W = 252, H = 56
const Frame = ({ children }: { children: React.ReactNode }): JSX.Element => (
  <svg className="pic" viewBox={`0 0 ${W} ${H}`} width="100%" height={H} preserveAspectRatio="none" aria-hidden="true">
    <rect width={W} height={H} rx="4" fill={tokens.bg0} />
    {children}
  </svg>
)
const line = (pts: [number, number][]): string => pts.map(([x, y], i) => `${i ? 'L' : 'M'}${x.toFixed(1)} ${y.toFixed(1)}`).join('')

/** Attack, decay, sustain, release. Times are shown on a root scale, so that 5 ms and 5 s both have a visible width. */
export function Envelope({ a, d, s, r, color }: { a: number; d: number; s: number; r: number; color: string }): JSX.Element {
  const wide = (sec: number) => Math.sqrt(Math.min(8, Math.max(0, sec)) / 8) * 78 + 2
  const top = 6, floor = H - 6
  const x1 = 6 + wide(a), x2 = x1 + wide(d), x3 = x2 + 42, x4 = x3 + wide(r)
  const ys = floor - s * (floor - top)
  const path = line([[6, floor], [x1, top], [x2, ys], [x3, ys], [x4, floor]])
  return (
    <Frame>
      <path d={`${path}L6 ${floor}Z`} fill={color} opacity="0.16" />
      <path d={path} fill="none" stroke={color} strokeWidth="1.6" strokeLinejoin="round" vectorEffect="non-scaling-stroke" />
      <line x1={x2} x2={x3} y1={floor + 2} y2={floor + 2} stroke={tokens.line2} strokeWidth="2" />
    </Frame>
  )
}

const xOf = (hz: number) => (Math.log(hz / 20) / Math.log(1000)) * W
/** The loudness a filter lets through, from 20 Hz to 20 kHz. type: 0 and 1 low pass, 2 band pass, 3 high pass, 4 none. */
export function FilterCurve({ cutoff, reso, type, color }: { cutoff: number; reso: number; type: number; color: string }): JSX.Element {
  const q = 0.6 + reso * reso * 14
  const steep = type === 1 ? 2 : 1
  const pts: [number, number][] = []
  for (let i = 0; i <= 84; i++) {
    const hz = 20 * 1000 ** (i / 84)
    const w = hz / Math.max(20, cutoff)
    // A second-order section, squared for the steeper low pass: close enough to show where and how sharp.
    const den = Math.hypot(1 - w * w, w / q)
    const gain = type === 4 ? 1 : type === 3 ? (w * w) / den : type === 2 ? (w / q) / den : (1 / den) ** steep
    const db = Math.max(-36, Math.min(18, 20 * Math.log10(Math.max(1e-4, gain))))
    pts.push([(i / 84) * W, H - 8 - ((db + 36) / 54) * (H - 14)])
  }
  const path = line(pts)
  return (
    <Frame>
      <line x1={xOf(100)} x2={xOf(100)} y1="0" y2={H} stroke={tokens.gridStep} />
      <line x1={xOf(1000)} x2={xOf(1000)} y1="0" y2={H} stroke={tokens.gridStep} />
      <line x1={xOf(10000)} x2={xOf(10000)} y1="0" y2={H} stroke={tokens.gridStep} />
      <path d={`${path}L${W} ${H}L0 ${H}Z`} fill={color} opacity="0.14" />
      <path d={path} fill="none" stroke={color} strokeWidth="1.6" vectorEffect="non-scaling-stroke" />
    </Frame>
  )
}

/** Two periods of an oscillator's wave. shape: 0 saw, 1 square, 2 triangle, 3 sine; pulse is the square's width. */
export function Wave({ shape, pulse = 0.5, color }: { shape: number; pulse?: number; color: string }): JSX.Element {
  const pts: [number, number][] = []
  const mid = H / 2, amp = H / 2 - 9
  for (let i = 0; i <= 200; i++) {
    const ph = ((i / 200) * 2) % 1
    const v = shape === 0 ? 1 - 2 * ph : shape === 1 ? (ph < pulse ? 1 : -1) : shape === 2 ? (ph < 0.5 ? 4 * ph - 1 : 3 - 4 * ph) : Math.sin(ph * Math.PI * 2)
    pts.push([8 + (i / 200) * (W - 16), mid - v * amp])
  }
  return (
    <Frame>
      <line x1="8" x2={W - 8} y1={mid} y2={mid} stroke={tokens.gridStep} />
      <path d={line(pts)} fill="none" stroke={color} strokeWidth="1.6" strokeLinejoin="round" vectorEffect="non-scaling-stroke" />
    </Frame>
  )
}

/** The curve of an equaliser: each band lifts or lowers the sound around its frequency. */
export interface EqBand { freq: number; gain: number; q: number; shape: 'low' | 'bell' | 'high' }
export function EqCurve({ bands, lowCut = 0, highCut = Infinity, color }: { bands: EqBand[]; lowCut?: number; highCut?: number; color: string }): JSX.Element {
  const pts: [number, number][] = []
  for (let i = 0; i <= 84; i++) {
    const hz = 20 * 1000 ** (i / 84)
    let db = 0
    for (const b of bands) {
      const oct = Math.log2(hz / Math.max(20, b.freq))
      // A shelf lifts everything on its side of the frequency; a bell only what is around it. Close enough to read a mix by.
      if (b.shape === 'bell') db += b.gain * Math.exp(-(oct * oct) * Math.max(0.3, b.q) * 1.4)
      else db += b.gain / (1 + Math.exp((b.shape === 'low' ? oct : -oct) * 3.2))
    }
    if (lowCut > 20) db -= 10 * Math.log10(1 + (lowCut / hz) ** 4)
    if (highCut < 20_000) db -= 10 * Math.log10(1 + (hz / highCut) ** 4)
    pts.push([(i / 84) * W, H / 2 - (Math.max(-18, Math.min(18, db)) / 18) * (H / 2 - 6)])
  }
  const path = line(pts)
  return (
    <Frame>
      <line x1="0" x2={W} y1={H / 2} y2={H / 2} stroke={tokens.gridBeat} />
      <path d={`${path}L${W} ${H / 2}L0 ${H / 2}Z`} fill={color} opacity="0.16" />
      <path d={path} fill="none" stroke={color} strokeWidth="1.6" vectorEffect="non-scaling-stroke" />
      {bands.map((b, i) => <circle key={i} cx={xOf(b.freq)} cy={H / 2 - ((b.shape === 'bell' ? b.gain : b.gain / 2) / 18) * (H / 2 - 6)} r="2.5" fill={tokens.bg0} stroke={color} />)}
    </Frame>
  )
}

/** The picture of a sound file, from its peaks: low and high for each bucket. */
export function Peaks({ peaks, color }: { peaks: Float32Array | undefined; color: string }): JSX.Element {
  const n = peaks ? peaks.length / 2 : 0
  let d = ''
  for (let i = 0; i < n; i++) { const x = 4 + (i / n) * (W - 8); d += `M${x.toFixed(1)} ${(H / 2 - peaks![i * 2 + 1]! * (H / 2 - 5)).toFixed(1)}V${(H / 2 - peaks![i * 2]! * (H / 2 - 5) + 0.6).toFixed(1)}` }
  return <Frame>{n ? <path d={d} stroke={color} strokeWidth="1" vectorEffect="non-scaling-stroke" /> : <line x1="4" x2={W - 4} y1={H / 2} y2={H / 2} stroke={tokens.line2} />}</Frame>
}
