// Draws the icon of the program: four step cells in a row, the second one lit. No library: a PNG is a few
// chunks with zlib inside, and an ICO is a list of PNGs. Run: node app/src-tauri/icons/draw.mjs
import { deflateSync } from 'node:zlib'
import { writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const GROUND = [0x14, 0x16, 0x1b], CELL = [0x3a, 0x3f, 0x4b], LIT = [0xff, 0xa2, 0x3d]

/** How much of the pixel (x, y) lies inside a rounded square: 0 to 1, soft at the edge. */
const inside = (x, y, left, top, size, round) => {
  const dx = Math.max(left + round - x, 0, x - (left + size - round))
  const dy = Math.max(top + round - y, 0, y - (top + size - round))
  return Math.min(1, Math.max(0, round - Math.hypot(dx, dy) + 0.5))
}

function picture(n) {
  const px = Buffer.alloc(n * n * 4)
  const cell = n * 0.17, gap = n * 0.045, row = cell * 4 + gap * 3, left = (n - row) / 2, top = (n - cell) / 2
  for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) {
    const cx = x + 0.5, cy = y + 0.5
    const a = inside(cx, cy, 0, 0, n, n * 0.22)
    let c = GROUND
    for (let i = 0; i < 4; i++) {
      const k = inside(cx, cy, left + i * (cell + gap), top, cell, cell * 0.22)
      if (k > 0) { const to = i === 1 ? LIT : CELL; c = c.map((v, j) => v + (to[j] - v) * k) }
    }
    px.set([c[0], c[1], c[2], Math.round(a * 255)], (y * n + x) * 4)
  }
  return px
}

const table = Array.from({ length: 256 }, (_, n) => { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; return c >>> 0 })
const crc = bytes => { let c = 0xffffffff; for (const b of bytes) c = table[(c ^ b) & 255] ^ (c >>> 8); return (c ^ 0xffffffff) >>> 0 }
const chunk = (name, data) => {
  const body = Buffer.concat([Buffer.from(name), data]), out = Buffer.alloc(body.length + 8)
  out.writeUInt32BE(data.length, 0); body.copy(out, 4); out.writeUInt32BE(crc(body), body.length + 4)
  return out
}
function png(n) {
  const px = picture(n), raw = Buffer.alloc((n * 4 + 1) * n)
  for (let y = 0; y < n; y++) px.copy(raw, y * (n * 4 + 1) + 1, y * n * 4, (y + 1) * n * 4)
  const head = Buffer.alloc(13); head.writeUInt32BE(n, 0); head.writeUInt32BE(n, 4); head.set([8, 6, 0, 0, 0], 8)
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', head), chunk('IDAT', deflateSync(raw, { level: 9 })), chunk('IEND', Buffer.alloc(0))])
}
function ico(sizes) {
  const pictures = sizes.map(png), head = Buffer.alloc(6 + 16 * sizes.length)
  head.writeUInt16LE(1, 2); head.writeUInt16LE(sizes.length, 4)
  let at = head.length
  sizes.forEach((n, i) => {
    const e = 6 + i * 16
    head.set([n & 255, n & 255, 0, 0], e); head.writeUInt16LE(1, e + 4); head.writeUInt16LE(32, e + 6)
    head.writeUInt32LE(pictures[i].length, e + 8); head.writeUInt32LE(at, e + 12); at += pictures[i].length
  })
  return Buffer.concat([head, ...pictures])
}

writeFileSync(join(here, 'icon.ico'), ico([16, 24, 32, 48, 64, 256]))
writeFileSync(join(here, 'icon.png'), png(512))
writeFileSync(join(here, '32x32.png'), png(32))
writeFileSync(join(here, '128x128.png'), png(128))
writeFileSync(join(here, '128x128@2x.png'), png(256))
console.log('icons drawn')
