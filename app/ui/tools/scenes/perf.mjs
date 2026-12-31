// 5,000 notes in one pattern: how long a frame takes while the piano roll plays, scrolls and a note is dragged.
import { pianoXY } from './_help.mjs'

const frames = (page, ms) => page.evaluate(ms => new Promise(done => {
  const gaps = []; let last = performance.now(); const end = last + ms
  const tick = now => { gaps.push(now - last); last = now; if (now < end) requestAnimationFrame(tick); else { gaps.sort((a, b) => a - b); done({ n: gaps.length, median: gaps[gaps.length >> 1], p95: gaps[Math.floor(gaps.length * 0.95)], worst: gaps.at(-1) }) } }
  requestAnimationFrame(tick)
}), ms)
const say = (what, f) => `${what}: ${f.n} frames, median ${f.median.toFixed(1)} ms, 95 % under ${f.p95.toFixed(1)} ms, worst ${f.worst.toFixed(1)} ms`

export default async t => {
  const { page, shot, sleep, check, setUi, drag } = t
  await setUi({ split: 1, panes: ['piano', 'steps'], channel: 6, focus: { kind: 'channel', id: 6 }, pattern: 2 })
  // 5,000 notes over 32 bars and four octaves, written in as one change, the way a pasted or opened project arrives.
  await page.evaluate(() => {
    const { doc } = window.__vodkadaw
    const s = doc.getState()
    const notes = []
    for (let i = 0; i < 5000; i++) notes.push({ t: (i * 97) % (32 * 3840 / 240) * 240, d: 240 * (1 + (i % 3)), n: 40 + ((i * 31) % 48), v: 0.3 + ((i * 7) % 70) / 100 })
    notes.sort((a, b) => a.t - b.t || a.n - b.n)
    const project = { ...s.project, patterns: s.project.patterns.map(p => (p.id === 2 ? { ...p, len: 32 * 3840, parts: { ...p.parts, 6: notes } } : p)) }
    doc.setState({ project, rev: s.rev + 1 })
  })
  await sleep(400)
  const idle = await frames(page, 1500)
  console.log(say('still', idle))
  await page.keyboard.press('Space')
  await sleep(300)
  const playing = await frames(page, 3000)
  console.log(say('playing', playing))
  await shot('1-playing')
  await page.keyboard.press('Space')
  // Scroll and zoom while measuring.
  const p = await pianoXY(t, 3840, 60)
  await page.mouse.move(p.b.x + 400, p.b.y + 200)
  const scroll = (async () => { for (let i = 0; i < 40; i++) { await page.mouse.wheel(i % 2 ? 0 : 100, i % 2 ? 100 * (i % 4 === 1 ? 1 : -1) : 0); await page.waitForTimeout(40) } })()
  const scrolling = await frames(page, 1800)
  await scroll
  console.log(say('scrolling', scrolling))
  // Drag a frame of selection across everything, then move what was selected.
  const box = p.b
  const sel = drag(box.x + 80, box.y + 40, box.x + box.width - 30, box.y + box.height - 90, { keys: ['Control'], steps: 30 })
  const selecting = await frames(page, 1200)
  await sel
  console.log(say('selecting', selecting))
  const u = await t.ui()
  const hit = await page.evaluate(() => { const { doc, ui, piano } = window.__vodkadaw; return { sel: ui.getState().pianoSel.size, view: piano.get() } })
  console.log(`selected ${hit.sel} notes`)
  await shot('2-selected')
  check('5,000 notes play at 60 frames a second', playing.median < 18 && playing.p95 < 34, say('playing', playing))
  check('and scroll at 60 frames a second', scrolling.median < 18 && scrolling.p95 < 34, say('scrolling', scrolling))
  check('and a frame over many notes keeps up', selecting.median < 18 && selecting.p95 < 40, say('selecting', selecting))
}
