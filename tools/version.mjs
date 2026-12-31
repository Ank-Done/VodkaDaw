// Sets the version of VodkaDaw in every place that states it. A newer installer goes over an older one by itself.
//   node tools/version.mjs 0.2.0
import { readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const wanted = process.argv[2] ?? ''
if (!/^\d+\.\d+\.\d+$/.test(wanted)) {
  console.error('Usage: node tools/version.mjs <number.number.number>')
  process.exit(2)
}

/** Each file, how often a version of ours stands in it, and what it looks like there. */
const places = [
  ['Cargo.toml', 1, /^(version = ")\d+\.\d+\.\d+(")/gm],
  ['app/src-tauri/Cargo.toml', 1, /^(version = ")\d+\.\d+\.\d+(")/gm],
  ['app/src-tauri/tauri.conf.json', 1, /^( {2}"version": ")\d+\.\d+\.\d+(")/gm],
  ['app/ui/package.json', 1, /^( {2}"version": ")\d+\.\d+\.\d+(")/gm],
  // The two places at the top: the lock file itself and the package it describes. Every other version is a library's.
  ['app/ui/package-lock.json', 2, /^( {2}(?: {4})?"version": ")\d+\.\d+\.\d+(",\r?\n(?: {2}"lockfileVersion"| {6}"(?:license|dependencies|devDependencies)"))/gm],
  // The plugin for Claude Code carries the number of the program it belongs to.
  ['claude-plugin/.claude-plugin/plugin.json', 1, /^( {2}"version": ")\d+\.\d+\.\d+(")/gm],
  ['.claude-plugin/marketplace.json', 1, /^( {6}"version": ")\d+\.\d+\.\d+(")/gm],
  ['Cargo.lock', null, /(name = "vodkadaw[a-z-]*"\r?\nversion = ")\d+\.\d+\.\d+(")/g],
  ['app/src-tauri/Cargo.lock', null, /(name = "vodkadaw[a-z-]*"\r?\nversion = ")\d+\.\d+\.\d+(")/g],
]
const written = places.map(([file, times, pattern]) => {
  const path = join(root, file)
  const before = readFileSync(path, 'utf8')
  const found = [...before.matchAll(pattern)].length
  if (found === 0 || (times !== null && found !== times)) {
    console.error(`${file}: the version stands there ${found} times, ${times ?? 'at least 1'} expected. Nothing was changed.`)
    process.exit(1)
  }
  return [path, before.replace(pattern, `$1${wanted}$2`), file, found]
})
for (const [path, text, file, found] of written) {
  writeFileSync(path, text)
  console.log(`${file}: ${found}`)
}
