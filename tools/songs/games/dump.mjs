// Reads the games' eight songs from their own notation (read only) and writes, for the importer:
//   out/sounds/games/<id>.json        the song as data: tempo, parts, every track with its mix numbers and hits
//   out/sounds/games/<id>.wav         the song as the games render it, with the missing line put back
//   out/sounds/games/<id>.<n>.wav     each track alone through the games' own mix (for its colour, not its level)
// Nothing is played. It needs the games' source, which is not in this repository: name its `ui/src` folder.
//   node tools/songs/games/dump.mjs --games <folder of the games' ui/src> [id ...] [--no-stems]
import { mkdirSync, writeFileSync } from 'node:fs'
import { registerHooks } from 'node:module'
import { join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'

const named = process.argv.indexOf('--games')
if (named < 0 || !process.argv[named + 1]) {
  console.error("Say where the games' source lies: node tools/songs/games/dump.mjs --games <folder of the games' ui/src> [id ...]")
  process.exit(2)
}
const src = resolve(process.argv[named + 1])
// The games import with "@/..." and without ".ts"; node needs both spelled out.
registerHooks({
  resolve(specifier, context, next) {
    const asked = specifier.startsWith('@/') ? pathToFileURL(join(src, specifier.slice(2))).href : specifier
    try { return next(asked, context) } catch (e) {
      if (!asked.startsWith('.') && !asked.startsWith('file:')) throw e
      try { return next(`${asked}.ts`, context) } catch { return next(`${asked}/index.ts`, context) }
    }
  },
})
const { defs } = await import(pathToFileURL(join(src, 'music/songs/index.ts')).href)
const { renderDef, withPerformance } = await import(pathToFileURL(join(src, 'music/render.ts')).href)
const out = resolve('out/sounds/games')
mkdirSync(out, { recursive: true })
const RATE = 48000
const wanted = process.argv.slice(2).filter((a, i) => !a.startsWith('--') && i + 2 !== named + 1)
const stems = !process.argv.includes('--no-stems')

function save(path, left, right) {
  const data = Buffer.alloc(left.length * 8)
  for (let i = 0; i < left.length; i++) { data.writeFloatLE(left[i], i * 8); data.writeFloatLE(right[i], i * 8 + 4) }
  const head = Buffer.alloc(44)
  head.write('RIFF', 0); head.writeUInt32LE(36 + data.length, 4); head.write('WAVEfmt ', 8); head.writeUInt32LE(16, 16); head.writeUInt16LE(3, 20); head.writeUInt16LE(2, 22)
  head.writeUInt32LE(RATE, 24); head.writeUInt32LE(RATE * 8, 28); head.writeUInt16LE(8, 32); head.writeUInt16LE(32, 34); head.write('data', 36); head.writeUInt32LE(data.length, 40)
  writeFileSync(path, Buffer.concat([head, data]))
}

for (const def of Array.isArray(defs) ? defs : Object.values(defs)) {
  if (wanted.length && !wanted.includes(def.id)) continue
  const { song, report } = renderDef(def, RATE)
  const [l, r] = withPerformance(song, def)
  save(join(out, `${def.id}.wav`), l, r)
  const tracks = def.tracks.map((t, i) => ({ ...t, index: i, report: report.tracks.find(x => x.name === t.name) ?? null }))
  writeFileSync(join(out, `${def.id}.json`), JSON.stringify({ ...def, tracks, report: { lufs: report.lufs, truePeakDb: report.truePeakDb, limitedDb: report.limitedDb } }))
  if (stems) {
    for (const [i, t] of def.tracks.entries()) {
      if (!t.hits.length) continue
      // Alone, without the stops and the kick's push: only the track's own voice and effects.
      const alone = { ...def, tracks: [t], stops: [], duckFrom: undefined }
      const one = renderDef(alone, RATE)
      const [a, b] = t.perform ? withPerformance(one.song, alone) : [one.song.left, one.song.right]
      save(join(out, `${def.id}.${i}.wav`), a, b)
    }
  }
  console.log(def.id.padEnd(16), def.tracks.length, 'tracks', (l.length / RATE).toFixed(1), 's', report.lufs.toFixed(1), 'LUFS')
}
