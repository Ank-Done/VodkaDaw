// Runs cargo for VodkaDaw. By default it simply runs cargo.
// On a computer where builds must wait for each other, name a queue script: in the environment variable
// VODKADAW_QUEUE, or as the one line of the file tools/queue.local (git ignores it). The script is called as
//   node <script> "<label>" -- <command...>
// runs the command when its turn has come, and sets HEAVY_HELD=heavy for it. Then cargo also waits for free memory.
// Usage: node tools/cargo.mjs "<who>" [--in app/src-tauri] test -p vodkadaw-engine
import { spawn, spawnSync } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { delimiter, dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const [who, ...all] = process.argv.slice(2)
const elsewhere = all[0] === '--in' ? all[1] : null
const args = elsewhere ? all.slice(2) : all
if (!who || args.length === 0) { console.error('Usage: node tools/cargo.mjs "<who>" [--in <folder>] <cargo arguments>'); process.exit(2) }
const here = fileURLToPath(import.meta.url)
const root = join(dirname(here), '..')
const local = join(root, 'tools', 'queue.local')
const heavy = (process.env.VODKADAW_QUEUE || (existsSync(local) ? readFileSync(local, 'utf8').trim() : '')) || null
const env = { ...process.env, PATH: join(homedir(), '.cargo', 'bin') + delimiter + (process.env.PATH ?? ''), CARGO_TERM_COLOR: 'never', CARGO_TERM_PROGRESS_WHEN: 'never' }
const run = (command, list) => {
  const child = spawn(command, list, { cwd: elsewhere ? join(root, elsewhere) : root, env, stdio: 'inherit' })
  child.on('exit', (code, signal) => process.exit(signal ? 1 : (code ?? 1)))
  child.on('error', e => { console.error(String(e)); process.exit(1) })
}
const roomGb = () => {
  if (process.platform !== 'win32' || process.env.CI) return Infinity
  const out = spawnSync('powershell', ['-NoProfile', '-Command', '(Get-CimInstance Win32_OperatingSystem).FreeVirtualMemory'], { encoding: 'utf8' }).stdout
  return Number(out) / 2 ** 20 || Infinity
}
// The engine alone is small, also optimised. The program with its window library takes more, its optimised build the most.
const release = args.includes('--release')
const need = elsewhere ? (release ? 4.2 : 3.4) : release ? 3.2 : 2.9
const pause = ms => new Promise(done => setTimeout(done, ms))
/** What a job says when its turn came but the room had gone: it goes back and waits outside, so that smaller ones can pass. */
const NO_ROOM = 3
const queued = (process.env.HEAVY_HELD ?? '').split(',').includes('heavy')
if (args[0] === 'fmt' || (!queued && (!heavy || !existsSync(heavy)))) run('cargo', args)
else if (!queued) {
  const until = Date.now() + 45 * 60_000
  for (let told = false; ; ) {
    let room = roomGb()
    if (room < need && !told) { console.error(`Waiting for memory: ${room.toFixed(1)} GB left to promise, ${need} wanted.`); told = true }
    while (room < need && Date.now() < until) { await pause(10_000); room = roomGb() }
    if (room < need) { console.error('Still no memory after 45 minutes. Nothing was started.'); process.exit(NO_ROOM) }
    const child = spawn(process.execPath, [heavy, `${who}: cargo ${args.join(' ')}`.slice(0, 110), '--', process.execPath, here, who, ...all], { cwd: root, env, stdio: 'inherit' })
    const code = await new Promise(done => {
      child.on('exit', (c, signal) => done(signal ? 1 : (c ?? 1)))
      child.on('error', e => { console.error(String(e)); done(1) })
    })
    if (code !== NO_ROOM) process.exit(code)
    await pause(5_000)
  }
} else {
  let room = roomGb()
  for (let i = 0; room < need && i < 4; i++) { await pause(5_000); room = roomGb() }
  if (room < need) process.exit(NO_ROOM)
  // Every compiler that runs beside the others wants up to 0.7 GB, and 2 GB always stay free for other programs.
  if (room !== Infinity) env.CARGO_BUILD_JOBS ??= String(Math.max(1, Math.min(8, Math.floor((room - 2.1) / 0.7))))
  run('cargo', args)
}
