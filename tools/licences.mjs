// Writes docs/licences.md: every library the program is built with, by its licence, and what each licence asks.
// The lists come from the lock files, for Windows, as the installer is built.
//   node tools/licences.mjs
import { spawnSync } from 'node:child_process'
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { packsIn } from './packs.mjs'
import { homedir } from 'node:os'
import { delimiter, dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const env = { ...process.env, PATH: join(homedir(), '.cargo', 'bin') + delimiter + (process.env.PATH ?? '') }

function crates(folder) {
  const run = spawnSync('cargo', ['metadata', '--format-version', '1', '--locked', '--offline', '--filter-platform', 'x86_64-pc-windows-msvc'], { cwd: join(root, folder), env, encoding: 'utf8', maxBuffer: 256 << 20 })
  if (run.status !== 0) { console.error(run.stderr); process.exit(1) }
  const meta = JSON.parse(run.stdout)
  // Only what is compiled in for Windows: the packages the resolver reached, without build-only helpers apart.
  const used = new Set(meta.resolve.nodes.map(n => n.id))
  return meta.packages.filter(p => used.has(p.id) && p.source !== null).map(p => ({ name: p.name, version: p.version, licence: p.license ?? (p.license_file ? 'see its licence file' : 'not stated') }))
}

function packages() {
  const ui = join(root, 'app', 'ui')
  const wanted = Object.keys(JSON.parse(readFileSync(join(ui, 'package.json'), 'utf8')).dependencies ?? {})
  const seen = new Map()
  const walk = name => {
    if (seen.has(name)) return
    const file = join(ui, 'node_modules', name, 'package.json')
    if (!existsSync(file)) return
    const p = JSON.parse(readFileSync(file, 'utf8'))
    seen.set(name, { name, version: p.version, licence: typeof p.license === 'string' ? p.license : 'not stated' })
    Object.keys(p.dependencies ?? {}).forEach(walk)
  }
  wanted.forEach(walk)
  return [...seen.values()]
}

// The recorded instruments: who made the recordings of each pack, under which licence, and where they come from,
// read from each pack.json. They lie in packs/ (or out/packs, where they are made) and are not in the repository:
// without them the section of the last run is kept, so that the file is the same wherever it is written.
const BEGIN = '<!-- recordings -->'
const END = '<!-- /recordings -->'
function recordings() {
  const folders = [join(root, 'packs'), join(root, 'out', 'packs'), process.env.VODKADAW_PACKS ?? ''].filter(Boolean).map(f => packsIn(f)).find(list => list.length) ?? []
  if (!folders.length) {
    const before = existsSync(join(root, 'docs', 'licences.md')) ? readFileSync(join(root, 'docs', 'licences.md'), 'utf8') : ''
    const [a, b] = [before.indexOf(BEGIN), before.indexOf(END)]
    return a >= 0 && b > a ? before.slice(a, b + END.length) : `${BEGIN}\n## Recorded instruments\n\nNot listed: no packs were found when this file was written.\n${END}`
  }
  const sources = new Map()
  for (const folder of folders) {
    const p = JSON.parse(readFileSync(join(folder, 'pack.json'), 'utf8'))
    const key = `${p.by ?? ''}|${p.licence}|${p.source ?? ''}`
    const s = sources.get(key) ?? { by: p.by ?? '', licence: p.licence, source: p.source ?? '', packs: [] }
    s.packs.push(p.name?.en ?? p.id)
    sources.set(key, s)
  }
  const rows = [...sources.values()].sort((a, b) => a.licence.localeCompare(b.licence) || a.by.localeCompare(b.by))
  const credit = rows.filter(s => !/^CC0/i.test(s.licence))
  return `${BEGIN}
## Recorded instruments

The installer carries ${folders.length} instruments made of recordings (\`packs/\`, format in \`docs/packs.md\`). The
recordings are not in this repository. \`packs/CREDITS.md\` names every source and what was changed, and
\`packs/licences/\` holds the licence texts; both go along in the installer. The program shows who made the
recordings of a sound, the licence and the source where the sound is chosen: under it in the browser on the left,
and under "Sound" on the right for the channel in hand.

${credit.length ? `**Credit that must be given** (${credit.map(s => s.licence).filter((x, i, all) => all.indexOf(x) === i).join(', ')}): ${credit.map(s => `${s.packs.sort().join(', ')}: ${s.by}, ${s.licence}, ${s.source}`).join('. ')}. Music made with these sounds needs no credit; a copy of the recordings does.\n\n` : ''}| Recordings by | Licence | Source | Instruments |
|---|---|---|---|
${rows.map(s => `| ${s.by} | ${s.licence} | ${s.source} | ${s.packs.sort().join(', ')} |`).join('\n')}
${END}`
}

const all = new Map()
for (const lib of [...crates('.'), ...crates('app/src-tauri')]) all.set(`${lib.name} ${lib.version}`, { ...lib, from: 'Rust' })
for (const lib of packages()) all.set(`${lib.name} ${lib.version}`, { ...lib, from: 'JavaScript' })

const groups = new Map()
for (const lib of all.values()) {
  const key = lib.licence.replaceAll('/', ' OR ')
  groups.set(key, [...(groups.get(key) ?? []), lib])
}
const sorted = [...groups.entries()].sort((a, b) => b[1].length - a[1].length)

const asks = `## What the licences ask

VodkaDaw itself is under the MIT licence (\`LICENSE\`). The libraries it is built with are under the licences
below. None of them forbids giving the program away or selling it, and none asks for the program's own source.

- **MIT, ISC, BSD (2 and 3 clause), Zlib, 0BSD, Unlicense, CC0**: free to use in any program. MIT, ISC and BSD
  ask that their copyright line and licence text go along with copies. This file and the lock files name every
  library and version; the texts are in each library's own package.
- **Apache-2.0** (most Rust libraries offer "MIT OR Apache-2.0": either may be chosen, and MIT is chosen here
  where it is offered): like MIT, and in addition a NOTICE file of a library, where there is one, must go along,
  and changed files must say so. No library is changed here.
- **Unicode-3.0, Unicode-DFS-2016**: for the Unicode data tables; the notice goes along, as above.
- **MPL-2.0**: a library under it may be used in a program under another licence. If a file *of that library* is
  changed and given on, the changed file must be offered under MPL-2.0. No such file is changed here.
- **BSL-1.0** (Boost): free to use; the text goes along with copies of the source.
- **WebView2** (the browser part of the window) is not in the installer's source: it is a part of Windows 11, and
  on Windows 10 the installer fetches Microsoft's own runtime, under Microsoft's terms.
- **The singing program** (OpenUtau in the Chiaki build, MIT) and **its voice** (CHiAKi, under its maker's own
  terms; vocoder Apache-2.0) are not in the installer and not in this repository. A person downloads them from their
  maker with a button that names size, source and terms, or points at their own copy. VodkaDaw only starts the
  program. \`docs/singer.md\` has the terms in short and what was checked.

A release should carry this file. Before one, run \`node tools/licences.mjs\` again and read the groups at the end
of the list: a licence that is new here (a copyleft one above all) is a decision for a person, not for a script.
`

let text = `# Libraries and their licences

Written by \`tools/licences.mjs\` from the lock files: ${all.size} libraries, as they are compiled in for Windows.
Do not edit by hand.

${asks}
${recordings()}

## By licence

| Licence | Libraries |
|---|---|
${sorted.map(([licence, libs]) => `| ${licence} | ${libs.length} |`).join('\n')}

## Every library

`
for (const [licence, libs] of sorted) {
  text += `### ${licence}\n\n${libs.sort((a, b) => a.name.localeCompare(b.name)).map(l => `${l.name} ${l.version}${l.from === 'JavaScript' ? ' (js)' : ''}`).join(', ')}\n\n`
}
// The recordings the instrument packs are cut from are no libraries; their list is kept by tools/packs/build.py.
const recordings = join(root, 'docs', 'recordings.md')
if (existsSync(recordings)) text += readFileSync(recordings, 'utf8')
writeFileSync(join(root, 'docs', 'licences.md'), text)
console.log(`docs/licences.md: ${all.size} libraries, ${sorted.length} kinds of licence`)
for (const [licence, libs] of sorted) if (!/MIT|Apache|BSD|ISC|Zlib|Unicode|CC0|Unlicense|BSL|0BSD/.test(licence)) console.log(`  look at: ${licence}: ${libs.map(l => l.name).join(', ')}`)
