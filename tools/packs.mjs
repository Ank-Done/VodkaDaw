// Lays the recorded instruments into `packs/`, beside `demos/`, where the program and the installer find them.
// They are made in out/packs and are too big for the repository, so `packs/` holds only its README there.
//   node tools/packs.mjs [--from <folder>] [--to <folder>] [--check]
// Copies every pack (a folder with pack.json), presets.json, CREDITS.md and licences/; leaves out the makers' own
// checks (_check, _report). With --check it copies nothing and only says what is there. Ends with 1 when no pack
// was found, so that a build that needs them stops.
import { cpSync, existsSync, mkdirSync, readdirSync, rmSync, statSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const args = process.argv.slice(2)
const opt = (name, fallback) => { const i = args.indexOf(`--${name}`); return i >= 0 && args[i + 1] ? args[i + 1] : fallback }
const from = opt('from', join(root, 'out', 'packs'))
const to = opt('to', join(root, 'packs'))
const checkOnly = args.includes('--check')

/** The packs under a folder, up to three folders deep, as the program looks for them. */
export function packsIn(folder, depth = 3) {
  if (!existsSync(folder) || !statSync(folder).isDirectory()) return []
  if (existsSync(join(folder, 'pack.json'))) return [folder]
  if (depth === 0) return []
  return readdirSync(folder, { withFileTypes: true }).filter(e => e.isDirectory() && !e.name.startsWith('_') && !e.name.startsWith('.')).flatMap(e => packsIn(join(folder, e.name), depth - 1))
}
const size = folder => readdirSync(folder, { withFileTypes: true }).reduce((n, e) => n + (e.isDirectory() ? size(join(folder, e.name)) : statSync(join(folder, e.name)).size), 0)

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const there = checkOnly ? packsIn(to) : packsIn(from)
  if (!there.length) {
    console.error(`NO RECORDED INSTRUMENTS: no pack (a folder with pack.json) under ${checkOnly ? to : from}.`)
    console.error('The program works without them, but the violins, saxophones, guitars and the rest are then missing from its shelves.')
    process.exit(1)
  }
  if (!checkOnly) {
    // What was there before goes, but for the note that the repository keeps.
    mkdirSync(to, { recursive: true })
    for (const e of readdirSync(to)) if (e !== 'README.md') rmSync(join(to, e), { recursive: true, force: true })
    for (const e of readdirSync(from, { withFileTypes: true })) {
      if (e.name.startsWith('_') || e.name.startsWith('.')) continue
      if (e.isDirectory() || ['presets.json', 'CREDITS.md'].includes(e.name)) cpSync(join(from, e.name), join(to, e.name), { recursive: true })
    }
  }
  const laid = packsIn(to)
  const extras = ['presets.json', 'CREDITS.md', 'licences'].filter(name => !existsSync(join(to, name)))
  console.log(`packs: ${laid.length} recorded instruments, ${(size(to) / 1e6).toFixed(1)} MB, in ${to}`)
  if (extras.length) console.error(`packs: MISSING beside them: ${extras.join(', ')} (the credits and licence texts must go along with the recordings)`)
  if (extras.includes('CREDITS.md') || extras.includes('licences')) process.exit(1)
}
