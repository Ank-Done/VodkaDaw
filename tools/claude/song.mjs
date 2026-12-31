// Proves Claude's tools: a client of the Model Context Protocol makes a whole song from nothing, with the tools
// only, listens to it by its numbers, corrects it, and writes it out.
//   node tools/claude/song.mjs file <folder>    on a project file, with the server built from this source
//   node tools/claude/song.mjs live <folder>    on the window program (rehearsal build), out of sight and silent
// The folder gets: transcript.md (every order and every answer), the song as .vodka and .wav, a picture of its
// spectrum, numbers.json. The exit code is the number of checks that failed.
import { spawn } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { createInterface } from 'node:readline'
import { fileURLToPath } from 'node:url'

const [mode, where] = process.argv.slice(2)
if (!['file', 'live'].includes(mode) || !where) {
  console.error('Usage: node tools/claude/song.mjs file|live <folder>')
  process.exit(2)
}
const root = join(dirname(fileURLToPath(import.meta.url)), '..', '..')
const folder = resolve(where)
rmSync(folder, { recursive: true, force: true })
mkdirSync(folder, { recursive: true })
const slash = path => path.replaceAll('\\', '/')
const sleep = ms => new Promise(done => setTimeout(done, ms))
const window = join(root, 'app', 'src-tauri', 'target', 'debug', 'VodkaDaw.exe')
const env = { ...process.env, VODKADAW_HOME: folder }

// ---- the program, when the song is made in its window ----
let program = null
if (mode === 'live') {
  if (!existsSync(window)) { console.error(`No rehearsal build at ${window}. Build it: node tools/cargo.mjs me --in app/src-tauri build --features rehearse`); process.exit(2) }
  // A build older than the window's source may be one that does not keep its window out of sight.
  const source = join(root, 'app', 'src-tauri', 'src')
  const newest = Math.max(...readdirSync(source, { recursive: true }).map(name => statSync(join(source, name)).mtimeMs))
  if (statSync(window).mtimeMs < newest) { console.error('The rehearsal build is older than its source. Build it again first.'); process.exit(2) }
  program = spawn(window, [], { env: { ...env, VODKADAW_REHEARSE: 'link' }, stdio: 'ignore', windowsHide: true })
  for (let i = 0; i < 900 && !existsSync(join(folder, 'link-ready')); i++) await sleep(100)
  if (!existsSync(join(folder, 'link-ready'))) { console.error('The window program did not come up.'); program.kill(); process.exit(2) }
}

// ---- the server and the protocol ----
const server = mode === 'live' ? spawn(window, ['--mcp'], { env, stdio: ['pipe', 'pipe', 'inherit'] }) : spawn(join(root, 'target', 'debug', 'vodkadaw-mcp.exe'), [], { env, stdio: ['pipe', 'pipe', 'inherit'] })
const waiting = new Map()
createInterface({ input: server.stdout }).on('line', line => { const m = JSON.parse(line); waiting.get(m.id)?.(m); waiting.delete(m.id) })
let nextId = 1
const rpc = (method, params) => new Promise(done => { const id = nextId++; waiting.set(id, done); server.stdin.write(JSON.stringify({ jsonrpc: '2.0', id, method, params }) + '\n') })
const transcript = [`# A song through VodkaDaw's tools (${mode})\n`]
let failed = 0
const check = (ok, what) => { transcript.push(`- ${ok ? 'ok' : 'FAILED'}: ${what}`); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); if (!ok) failed++ }
/** One order. `refused: true` when it is meant to be refused. */
async function call(name, args = {}, { refused = false } = {}) {
  const r = (await rpc('tools/call', { name, arguments: args })).result
  const text = r.content[0].text
  transcript.push(`\n## ${name} ${JSON.stringify(args)}\n\n${r.isError ? '**refused:** ' : ''}${text}`)
  if (Boolean(r.isError) !== refused) check(false, `${name} ${JSON.stringify(args).slice(0, 90)}: ${text.slice(0, 300)}`)
  return text
}

const hello = await rpc('initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'song.mjs', version: '1' } })
server.stdin.write(JSON.stringify({ jsonrpc: '2.0', method: 'notifications/initialized' }) + '\n')
const tools = (await rpc('tools/list', {})).result.tools
check(hello.result.serverInfo.name === 'vodkadaw' && tools.length === 11, `the server is VodkaDaw ${hello.result.serverInfo.version} with ${tools.length} tools`)

// ---- the song: "Night Bus", two-step garage, 134 BPM, F minor, 50 bars ----
await call('vodka_look', { what: 'song' }, { refused: true }) // no song yet: the answer says how to start
if (mode === 'live') await call('vodka_session', { action: 'live' })
await call('vodka_session', { action: 'new', name: 'Night Bus', bpm: 134, key: 'F minor', swing: 0.4 })
await call('vodka_look', { what: 'sounds', filter: 'kit house' })
await call('vodka_theory', {})

for (const [preset, name, strip, volume_db, more] of [
  ['kit.house.kick', 'Kick', 'Kick', -7, {}],
  ['kit.house.clap', 'Clap', 'Drums', -8, {}],
  ['kit.house.hat', 'Hat', 'Drums', -13, { choke: 1, pan: 0.15 }],
  ['kit.house.open-hat', 'Open hat', 'Drums', -15, { choke: 1, pan: 0.15 }],
  ['drum.rim', 'Rim', 'Drums', -14, { pan: -0.25 }],
  ['kit.house.shaker', 'Shaker', 'Drums', -20, { pan: -0.3 }],
  ['bass.sub', 'Sub', 'Bass', -9, {}],
  ['bass.goma', 'Rubber bass', 'Bass', -13, {}],
  ['keys.piano-suave', 'Keys', 'Chords', -9, {}],
  ['pad.aire', 'Pad', 'Chords', -11, {}],
  ['pluck.brillante', 'Pluck', 'Lead', -11, { pan: 0.2 }],
  ['bell.vibrafono', 'Vibes', 'Lead', -12, { pan: -0.2 }],
  ['fx.subida-de-ruido', 'Riser', 'FX', -16, {}],
  ['fx.impacto', 'Impact', 'FX', -10, {}],
]) await call('vodka_instrument', { preset, name, strip, volume_db, ...more })

// Drums: the kick leaves out the second and fourth beat; the hats shuffle; ghost notes on the rim.
await call('vodka_write', { pattern: 'Drums A', bars: 2, parts: [
  { channel: 'Kick', steps: 'x---------x-----|x------x--x-----' },
  { channel: 'Clap', steps: '----x-------x---|----x-------x---' },
  { channel: 'Hat', steps: '--x-x-x---x-x-x-|--x-x-x-x-x-x-x-', humanize: 0.6 },
  { channel: 'Open hat', steps: '--------x-------|--------------x-' },
  { channel: 'Rim', steps: '-------o-o------|-------o-----o--' },
  { channel: 'Shaker', steps: 'o-xoo-xoo-xoo-xo|o-xoo-xoo-xoo-xo', humanize: 0.5 },
] })
await call('vodka_write', { pattern: 'Drums B', bars: 2, parts: [
  { channel: 'Kick', steps: 'x-----x---x-----|x------x--x--x--' },
  { channel: 'Clap', steps: '----x-------x---|----x-------x--o' },
  { channel: 'Hat', steps: '--x-x-x---x-x-x-|--x-x-x-x-x-x-x-', humanize: 0.6 },
  { channel: 'Open hat', steps: '--------x-----x-|--------x-----x-' },
  { channel: 'Rim', steps: '-o-----o-o------|-o-----o-----o--' },
  { channel: 'Shaker', steps: 'o-xoo-xoo-xoo-xo|o-xoo-xoo-xoo-xo', humanize: 0.5 },
] })
await call('vodka_write', { pattern: 'Drums light', bars: 2, parts: [
  { channel: 'Hat', steps: '--x-x-x---x-x-x-|--x-x-x-x-x-x-x-', humanize: 0.6 },
  { channel: 'Rim', steps: '----o--o-o--o---|----o--o----o-o-' },
  { channel: 'Shaker', steps: 'o-xoo-xoo-xoo-xo|o-xoo-xoo-xoo-xo', humanize: 0.5 },
] })
await call('vodka_write', { pattern: 'Fill', bars: 1, parts: [
  { channel: 'Kick', steps: 'x-----x---------' },
  { channel: 'Clap', steps: '----x-----x-x-xX' },
  { channel: 'Rim', steps: '--o--o--o--o-o--' },
  { channel: 'Open hat', steps: '--------------x-' },
] })
await call('vodka_write', { pattern: 'Lift', bars: 2, parts: [
  { channel: 'Riser', notes: 'C5:1 ~:1' },
  { channel: 'Clap', steps: '--------------------x---x-x-xxxx', at_bar: 1 },
] })
await call('vodka_write', { pattern: 'Hit', bars: 2, channel: 'Impact', notes: 'C5:1' })

// Bass: the sub answers late, between the kicks; the rubber bass takes the turnaround.
await call('vodka_write', { pattern: 'Sub A', bars: 4, channel: 'Sub', notes:
  'r:1/8 F3:1/4 r:1/8 r:1/4 F3:1/8 Ab3:1/8 | r:1/8 F3:1/4 r:1/8 r:1/8 Eb3:1/4 r:1/8 | r:1/8 Db3:1/4 r:1/8 r:1/4 Db3:1/8 F3:1/8 | r:1/8 Eb3:1/4 r:1/8 r:1/8 Eb3:1/8 >G3:1/4' })
await call('vodka_write', { pattern: 'Rubber A', bars: 4, channel: 'Rubber bass', notes:
  'r:1 | r:1/2 r:1/8 C4:1/16 Eb4 F4:1/8! r:1/8 | r:1 | r:1/2 Bb3:1/16 C4 Eb4:1/8! G4:1/8! r:1/8' })
// Chords that never land on a beat: Fm9, Dbmaj7, Abmaj7, Eb with its seventh.
await call('vodka_write', { pattern: 'Keys A', bars: 4, channel: 'Keys', humanize: 0.4, notes:
  'r:1/8 [Fm9]:1/8! r:1/4 r:1/8 [Fm9]:1/4. | r:1/8 [Dbmaj7]:1/8! r:1/4 r:1/8 [Dbmaj7]:1/4. | r:1/8 [Abmaj7]:1/8! r:1/4 r:1/8 [Abmaj7]:1/4. | r:1/8 [Eb7]:1/8! r:1/4 r:1/8 [Eb7]:1/8! [Eb7]:1/4' })
await call('vodka_write', { pattern: 'Pad A', bars: 4, channel: 'Pad', notes: '[Fm7]5:1@0.6 | [Dbmaj7]5:1@0.6 | [Abmaj7]4:1@0.6 | [Eb]5:1@0.6' })
// The tune: a short call, repeated, then answered.
await call('vodka_write', { pattern: 'Pluck A', bars: 4, channel: 'Pluck', humanize: 0.3, notes:
  'C6:1/8 r Ab5:1/8 r F5:1/4 r:1/4 | r:1/8 Eb5:1/8 F5 r Ab5:1/4 r:1/4 | C6:1/8 r Ab5:1/8 r G5:1/4 r:1/4 | r:1/4 Eb5:1/8 F5:1/8 r:1/2' })
await call('vodka_write', { pattern: 'Pluck B', bars: 4, channel: 'Pluck', humanize: 0.3, notes:
  'C6:1/8 r Ab5:1/8 r F5:1/8 G5 Ab5 r | r:1/8 Eb6:1/8 C6 r Ab5:1/4 r:1/4 | Bb5:1/8 r G5:1/8 r Eb5:1/8 F5 G5 r | F5:1/2 r:1/2' })
await call('vodka_write', { pattern: 'Vibes A', bars: 4, channel: 'Vibes', notes: 'r:1/2 C6:1/4 Ab5:1/4 | r:1 | r:1/2 Bb5:1/4 G5:1/4 | r:1/2 r:1/4 C6:1/4@0.6' })
await call('vodka_look', { what: 'pattern', name: 'Pluck A' })

// The form: 8 + 8 + 16 + 8 + 8 + 2 = 50 bars, 89.6 seconds and the ring-out.
await call('vodka_arrange', { sections: [
  { name: 'Intro', bars: 8, patterns: ['Pad A', 'Drums light@5-8', 'Vibes A@5-8'] },
  { name: 'Build', bars: 8, patterns: ['Pad A', 'Keys A', 'Drums light@1-6', 'Sub A@5-8', 'Lift@7-8'] },
  { name: 'Drop', bars: 16, patterns: ['Hit@1-2', 'Drums A@1-7', 'Fill@8', 'Drums B@9-15', 'Fill@16', 'Sub A', 'Rubber A', 'Keys A', 'Pluck A@1-8', 'Pluck B@9-16', 'Pad A@9-16'] },
  { name: 'Break', bars: 8, patterns: ['Pad A', 'Vibes A', 'Keys A@5-8', 'Drums light@5-6', 'Lift@7-8'] },
  { name: 'Drop 2', bars: 8, patterns: ['Hit@1-2', 'Drums B@1-7', 'Fill@8', 'Sub A', 'Rubber A', 'Keys A', 'Pluck B', 'Vibes A', 'Pad A'] },
  { name: 'Outro', bars: 2, patterns: ['Pad A', 'Vibes A'] },
] })
await call('vodka_song', { preview_bar: 17 })
await call('vodka_instrument', { action: 'change', channel: 'Pluck', player_line: true })

// The mix: room for the kick, one shared reverb, clean lows, a safe master. The kick has a strip of its own inside
// the drums, so that bass and chords can duck to it alone and not to every hat.
await call('vodka_mix', { strip: 'Kick', out: 'Drums' })
await call('vodka_mix', { strip: 'Drums', effect: { kind: 'comp', params: { threshold: -16, ratio: 3, attack: 0.01, release: 0.12, makeup: 2 } } })
await call('vodka_mix', { strip: 'Bass', effect: { kind: 'duck', listens: 'Kick', params: { depth: 0.7, release: 0.18 } } })
await call('vodka_mix', { strip: 'Chords', effect: { kind: 'eq', params: { lowCut: 180, gain2: -3, freq2: 320 } } })
await call('vodka_mix', { strip: 'Chords', effect: { kind: 'filter', params: { type: 'Low pass 24', cutoff: 14000, reso: 0.15 } } })
await call('vodka_mix', { strip: 'Chords', effect: { kind: 'duck', listens: 'Kick', params: { depth: 0.45 } } })
await call('vodka_mix', { strip: 'Lead', effect: { kind: 'eq', params: { lowCut: 250 } } })
await call('vodka_mix', { strip: 'Lead', effect: { kind: 'delay', mix: 0.22, params: { time: '1/8 dotted', feedback: 0.35, mode: 'Ping-pong' } } })
await call('vodka_mix', { strip: 'Reverb', add: true })
await call('vodka_mix', { strip: 'Reverb', effect: { kind: 'reverb', mix: 1, params: { size: 0.6, decay: 2.4, lowCut: 300 } } })
for (const [strip, db] of [['Chords', -12], ['Lead', -10], ['FX', -8]]) await call('vodka_mix', { strip, send: { to: 'Reverb', db } })
await call('vodka_mix', { strip: 'Chords', width: 1.4, effect: { kind: 'chorus', mix: 0.35, params: { rate: 0.5, depth: 0.5 } } })
await call('vodka_mix', { strip: 'Lead', width: 1.3 })
await call('vodka_mix', { strip: 'Master', effect: { kind: 'limiter', params: { ceiling: -1, gain: 0 } } })
// Movement: the chords open through the build and close for the break.
await call('vodka_automate', { target: 'effect:Chords:filter:cutoff', until_bar: 16, points: [{ bar: 1, value: 1800 }, { bar: 9, value: 2600 }, { bar: 16.9, value: 14000, bend: 0.4 }] })
await call('vodka_automate', { target: 'channel:Pad:volumeDb', until_bar: 40, points: [{ bar: 33, value: -24 }, { bar: 35, value: -11 }, { bar: 40.9, value: -9 }] })

// What cannot be done is refused with a way out, and changes nothing.
await call('vodka_write', { pattern: 'Sub A', channel: 'Sub', notes: 'F3:1/2 F3 F3 | C3' }, { refused: true })
await call('vodka_mix', { strip: 'Drumz', volume_db: -3 }, { refused: true })
await call('vodka_automate', { target: 'channel:Sub:sparkle', points: [{ bar: 1, value: 1 }] }, { refused: true })

// ---- listening: the numbers decide ----
const read = (text, pattern) => { const m = pattern.exec(text); return m ? Number(m[1]) : NaN }
const numbers = text => ({
  seconds: read(text, /Length (\d+(?:\.\d+)?) s/), lufs: read(text, /Loudness: (-?\d+(?:\.\d+)?) LUFS/), truePeak: read(text, /true peak (-?\d+(?:\.\d+)?) dBTP/), clipped: read(text, /(\d+) samples at full scale/),
  correlation: read(text, /correlation (-?\d+(?:\.\d+)?)/), sub: read(text, /sub \(20-60 Hz\) (-?\d+(?:\.\d+)?)/), bass: read(text, /bass \(60-250 Hz\) (-?\d+(?:\.\d+)?)/), lowMid: read(text, /low mid \(250-500 Hz\) (-?\d+(?:\.\d+)?)/), mid: read(text, /mid \(500-2000 Hz\) (-?\d+(?:\.\d+)?)/), highMid: read(text, /high mid \(2000-6000 Hz\) (-?\d+(?:\.\d+)?)/), air: read(text, /air \(6000-20000 Hz\) (-?\d+(?:\.\d+)?)/),
  onGrid: read(text, /(\d+)% within 20 ms/), median: read(text, /half of them within (\d+) ms/), masking: read(text, /as loud as it (\d+)% of the time/), bassOverKick: read(text, /bass ([+-]\d+(?:\.\d+)?) dB against the kick/), intro: read(text, /Intro \(bar 1\) (-?\d+(?:\.\d+)?)/), drop: read(text, /Drop \(bar 17\) (-?\d+(?:\.\d+)?)/), breakPart: read(text, /Break \(bar 33\) (-?\d+(?:\.\d+)?)/),
})
let heard = numbers(await call('vodka_listen', {}))
const first = heard
// The low end, by the meter: when the band under 60 Hz holds most of the power, find who holds it (each alone),
// and bring that one down. One fader a round, then listen again.
let [kickLevel, subLevel] = [-7, -9]
for (let round = 0; round < 4 && heard.sub > -3; round++) {
  const kick = numbers(await call('vodka_listen', { from_bar: 17, to_bar: 24, only: ['Kick'] }))
  const bass = numbers(await call('vodka_listen', { from_bar: 17, to_bar: 24, only: ['Sub', 'Rubber bass'] }))
  // Loudness times the share under 60 Hz: how much sub each one brings.
  if (kick.lufs + kick.sub >= bass.lufs + bass.sub) await call('vodka_instrument', { action: 'change', channel: 'Kick', volume_db: (kickLevel -= 2) })
  else await call('vodka_instrument', { action: 'change', channel: 'Sub', volume_db: (subLevel -= 2) })
  heard = numbers(await call('vodka_listen', {}))
}
// Bring the loudness to about -12 LUFS with the limiter's gain, as an engineer would with the meter in view.
for (let round = 0; round < 3 && Math.abs(heard.lufs + 12) > 1; round++) {
  const mixer = await call('vodka_look', { what: 'mixer' })
  const now = read(mixer, /limiter: gain (-?\d+(?:\.\d+)?) dB/) || 0
  await call('vodka_mix', { strip: 'Master', effect: { kind: 'limiter', params: { gain: Math.max(0, Math.min(24, Math.round((now + (-12 - heard.lufs)) * 2) / 2)) } } })
  heard = numbers(await call('vodka_listen', {}))
}
await call('vodka_listen', { from_bar: 17, to_bar: 24, only: ['Kick', 'Sub'] })
const picture = slash(join(folder, 'night-bus.png'))
heard = numbers(await call('vodka_listen', { picture }))

if (mode === 'live') {
  // The sign in the window, while orders arrive; then one step back and forward again, as the person could.
  writeFileSync(join(folder, 'shot.txt'), 'window-claude-working')
  await call('vodka_song', { bpm: 150 })
  for (let i = 0; i < 50 && existsSync(join(folder, 'shot.txt')); i++) await sleep(100)
  check((await call('vodka_session', { action: 'status' })).includes('150 BPM'), 'the window holds what was ordered (150 BPM)')
  check((await call('vodka_session', { action: 'undo' })).includes('song settings'), 'one order is one step of undo in the window')
  check((await call('vodka_session', { action: 'status' })).includes('134 BPM'), 'after the undo the tempo is 134 again')
  await sleep(3200)
  writeFileSync(join(folder, 'shot.txt'), 'window-at-rest')
  for (let i = 0; i < 50 && existsSync(join(folder, 'shot.txt')); i++) await sleep(100)
}

// A file that is there already is the person's: not replaced unless that is asked for, on a file and in the window alike.
for (const name of ['theirs.wav', 'theirs.vodka', 'theirs.png']) writeFileSync(join(folder, name), 'the person\'s own')
await call('vodka_render', { path: slash(join(folder, 'theirs.wav')) }, { refused: true })
await call('vodka_session', { action: 'save', path: slash(join(folder, 'theirs.vodka')) }, { refused: true })
await call('vodka_listen', { from_bar: 17, to_bar: 18, picture: slash(join(folder, 'theirs.png')) }, { refused: true })
await call('vodka_session', { action: 'save', path: `//localhost/C$/${slash(folder).slice(3)}/unc.vodka` }, { refused: true })
await call('vodka_session', { action: 'save', path: `${slash(folder)}/up/../night-bus.vodka` }, { refused: true })
check(['theirs.wav', 'theirs.vodka', 'theirs.png'].every(name => readFileSync(join(folder, name), 'utf8') === 'the person\'s own') && !existsSync(join(folder, 'unc.vodka')) && !existsSync(join(folder, 'up')), 'files that were there are untouched, and strange paths wrote nothing')

const song = slash(join(folder, 'night-bus.vodka'))
await call('vodka_session', { action: 'save', path: song })
await call('vodka_session', { action: 'save', path: song }) // its own file, again: no question
const wrote = await call('vodka_render', { path: slash(join(folder, 'night-bus.wav')) })
await call('vodka_render', { path: slash(join(folder, 'night-bus.rtsong')), format: 'rtsong' })
const summary = await call('vodka_look', { what: 'song' })

check(heard.seconds >= 88 && heard.seconds <= 100, `about 90 seconds: ${heard.seconds} s`)
check(heard.lufs >= -14 && heard.lufs <= -9.5, `loudness ${heard.lufs} LUFS (first take ${first.lufs})`)
check(heard.truePeak <= -0.5 && heard.clipped === 0, `true peak ${heard.truePeak} dBTP, ${heard.clipped} clipped samples`)
check(heard.masking <= 30, `kick and bass: the bass covers the kick ${heard.masking}% of the time (${heard.bassOverKick} dB against it while the kick sounds)`)
check(heard.drop - heard.intro >= 4 && heard.drop - heard.breakPart >= 4, `the song moves: intro ${heard.intro}, drop ${heard.drop}, break ${heard.breakPart} LUFS`)
check(heard.lowMid <= -6 && heard.highMid >= -30 && heard.highMid <= -8 && heard.sub <= -3, `balance: sub ${heard.sub}, bass ${heard.bass}, low mid ${heard.lowMid}, mid ${heard.mid}, high mid ${heard.highMid}, air ${heard.air}`)
check(heard.correlation >= 0.3 && heard.correlation <= 0.97, `stereo correlation ${heard.correlation}`)
// Pads, the sub and the riser swell in slowly and count as late: the middle hit says whether the groove is tight.
check(heard.median <= 10 && heard.onGrid >= 60, `timing: half of the hits within ${heard.median} ms of the swung grid, ${heard.onGrid}% within 20 ms`)
check(summary.includes('50 bars') && summary.includes('14 channels'), 'the song has its 50 bars and 14 channels')
check(existsSync(song) && existsSync(picture) && wrote.includes('night-bus.wav') && existsSync(join(folder, 'night-bus.rtsong')), 'project, sound file, game song and picture are written')

server.stdin.end()
if (program) {
  writeFileSync(join(folder, 'link-done'), '')
  const closed = await new Promise(done => { program.on('exit', code => done(code)); setTimeout(() => done('still running'), 20000) })
  if (closed === 'still running') program.kill()
  const report = existsSync(join(folder, 'report-link.json')) ? JSON.parse(readFileSync(join(folder, 'report-link.json'), 'utf8')) : {}
  check(closed === 0, `the program closed in order (${closed})`)
  check(report.page === true && report.linkOpen === true && report.windowOnAScreen === false && report.silent === true, `the window was up, out of sight and silent: ${JSON.stringify({ ...report, pictures: report.pictures?.length })}`)
  check(!existsSync(join(folder, 'data', 'link.json')), 'the link file is gone after the program closed')
}
writeFileSync(join(folder, 'numbers.json'), JSON.stringify({ mode, first, final: heard, failed }, null, 2))
writeFileSync(join(folder, 'transcript.md'), transcript.join('\n') + '\n')
console.log(`${failed} failed. Everything is in ${folder}`)
process.exit(failed)
