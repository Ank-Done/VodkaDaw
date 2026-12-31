// Opens the screens in a headless browser, uses them with a scripted mouse and keyboard as a musician would, and saves
// pictures, so that a screen is judged by eye and by what it did to the project. No window, no sound.
//   node tools/shot.mjs <scene> [--size 1280x720] [--lang es|en]
// A scene is tools/scenes/<scene>.mjs: `export default async ({ page, shot, sleep, ui, project, calls, box, check }) => { ... }`.
// Pictures go to <project>/out/ui/<scene>-<name>.png, never wider than 1280. Errors in the page make the run fail.
import { mkdirSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { chromium } from 'playwright-core'
import { createServer } from 'vite'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const args = process.argv.slice(2)
const scene = args[0]
const opt = (name, fallback) => { const i = args.indexOf(`--${name}`); return i > 0 ? args[i + 1] : fallback }
if (!scene) { console.error('Usage: node tools/shot.mjs <scene> [--size 1280x720] [--lang es]'); process.exit(2) }
const [width, height] = opt('size', '1280x720').split('x').map(Number)
const lang = opt('lang', 'en')
// --out look writes to out/look; --full keeps every pixel of a large window (otherwise pictures are at most 1280 wide).
const outDir = join(root, '..', '..', 'out', opt('out', 'ui'))
const full = args.includes('--full')
mkdirSync(outDir, { recursive: true })

const server = await createServer({ root, logLevel: 'error', server: { port: 0, host: '127.0.0.1', hmr: false, watch: null } })
await server.listen()
const { port } = server.httpServer.address()
const browser = await chromium.launch({ channel: 'msedge', headless: true, args: ['--mute-audio', '--hide-scrollbars', '--use-angle=d3d11', '--ignore-gpu-blocklist'] })
const problems = []
const failed = []
try {
  // A larger window is photographed smaller, so no picture is wider than 1280.
  const context = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: full ? 1 : Math.min(1, 1280 / width), locale: lang === 'es' ? 'es-MX' : 'en-US' })
  const page = await context.newPage()
  page.on('console', m => { if (m.type() === 'error' && !m.text().startsWith('Failed to load resource')) problems.push(m.text()) })
  page.on('response', r => { if (r.status() >= 400 && !r.url().endsWith('/favicon.ico')) problems.push(`${r.status()} ${r.url()}`) })
  page.on('pageerror', e => problems.push(String(e.stack ?? e)))
  await page.goto(`http://127.0.0.1:${port}/`, { waitUntil: 'load', timeout: 90_000 })
  await page.waitForFunction(() => window.__vodkadaw?.ui.getState().ready, null, { timeout: 60_000 })
  const tools = {
    page,
    sleep: ms => page.waitForTimeout(ms),
    shot: async name => { const file = join(outDir, `${scene}-${name}.png`); await page.screenshot({ path: file }); console.log(file); return file },
    project: () => page.evaluate(() => window.__vodkadaw.doc.getState().project),
    doc: () => page.evaluate(() => { const s = window.__vodkadaw.doc.getState(); return { past: s.past.map(x => x.label), future: s.future.length, rev: s.rev } }),
    ui: () => page.evaluate(() => { const s = window.__vodkadaw.ui.getState(); return { ...s, catalog: undefined, pianoSel: [...s.pianoSel], songSel: [...s.songSel] } }),
    setUi: patch => page.evaluate(p => window.__vodkadaw.ui.setState(p), patch),
    calls: cmd => page.evaluate(c => window.__vodkadaw.bridge.calls.filter(x => !c || x.cmd === c), cmd),
    box: async selector => { const b = await page.locator(selector).first().boundingBox(); if (!b) throw new Error(`Nothing on screen matches ${selector}`); return b },
    check: (what, ok, detail = '') => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}${detail ? `  (${detail})` : ''}`); if (!ok) failed.push(what) },
    /** Presses, moves in small steps and lets go: a drag as a hand makes it. */
    drag: async (x0, y0, x1, y1, { button = 'left', steps = 8, keys = [] } = {}) => {
      for (const k of keys) await page.keyboard.down(k)
      await page.mouse.move(x0, y0)
      await page.mouse.down({ button })
      await page.mouse.move(x1, y1, { steps })
      await page.mouse.up({ button })
      for (const k of keys.slice().reverse()) await page.keyboard.up(k)
    },
  }
  // The first hints are in the way of everything but the scene that looks at them.
  // Scenes about the first minutes meet the start page and the hints; all others begin behind them.
  if (scene !== 'first' && scene !== 'two' && scene !== 'neon') await tools.setUi({ hint: 3, dialog: null })
  else if (scene === 'first') await tools.setUi({ dialog: null })
  const run = (await import(pathToFileURL(join(root, 'tools', 'scenes', `${scene}.mjs`)).href)).default
  await run(tools)
} catch (e) {
  problems.push(String(e?.stack ?? e))
} finally {
  await browser.close()
  await server.close()
}
if (problems.length) console.error(`${problems.length} problem(s):\n` + [...new Set(problems)].slice(0, 12).join('\n'))
if (failed.length) console.error(`${failed.length} check(s) failed: ${failed.join('; ')}`)
process.exit(problems.length || failed.length ? 1 : 0)
