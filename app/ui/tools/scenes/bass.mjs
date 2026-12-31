// A player at the piano roll: writes a bass line, moves and stretches notes, copies a bar, selects with a frame,
// deletes with the right button, draws velocities as a line, puts down chords, zooms and scrolls.
import { PPQ, STEP, notesOf, pianoXY } from './_help.mjs'

export default async t => {
  const { page, shot, sleep, project, ui, doc, check, calls, drag, setUi } = t
  // The piano roll alone, on a new pattern of the first start's loop, for the bass (channel 5).
  await setUi({ split: 1, panes: ['piano', 'steps'], channel: 5, focus: { kind: 'channel', id: 5 } })
  await sleep(200)
  await page.keyboard.press('Control+p')
  await sleep(250)
  let u = await ui()
  const pat = u.pattern
  check('Ctrl+P makes a new pattern and opens it', pat === 3, `pattern ${pat}`)
  await shot('1-empty')
  const notes = async () => notesOf(await project(), pat, 5)
  const at = (tick, note) => pianoXY(t, tick, note)

  // Four notes by clicks: A, A, C, D on the beats.
  const line = [[0, 45], [PPQ, 45], [2 * PPQ, 48], [3 * PPQ, 50]]
  for (const [tick, n] of line) { const p = await at(tick + 30, n); await page.mouse.click(p.x, p.y) }
  let ns = await notes()
  check('a click draws a note on the grid', ns.map(n => `${n.t / STEP}:${n.n}`).join() === '0:45,4:45,8:48,12:50', ns.map(n => `${n.t / STEP}:${n.n}`).join())
  check('the placed note was heard and let go', (await calls('note')).filter(c => c.args[0] === 5).length === 8)

  // Make the first note longer by its right end: 1 step to 3 steps. The next note drawn remembers that length.
  let p0 = await at(STEP - 20, 45), p1 = await at(3 * STEP - 20, 45)
  await drag(p0.x, p0.y, p1.x, p1.y)
  ns = await notes()
  check('the right end lengthens a note', ns[0].d === 3 * STEP, `${ns[0].d / STEP} steps`)
  let c = await at(6 * STEP + 20, 52)
  await page.mouse.click(c.x, c.y)
  ns = await notes()
  const fresh = ns.find(n => n.n === 52)
  check('the next note has the length of the last one', fresh?.d === 3 * STEP, `${fresh?.d / STEP} steps`)

  // Move that note: down to 47 and two steps later, in one drag.
  p0 = await at(6 * STEP + 40, 52); p1 = await at(8 * STEP + 40, 47)
  await drag(p0.x, p0.y, p1.x, p1.y)
  ns = await notes()
  check('a drag moves a note in time and pitch', ns.some(n => n.n === 47 && n.t === 8 * STEP) && !ns.some(n => n.n === 52), ns.map(n => `${n.t / STEP}:${n.n}`).join())
  let d = await doc()
  check('that drag is one step of undo', d.past.at(-1) === 'move notes' && d.past.at(-2) === 'draw note')

  // Right click deletes it again.
  p0 = await at(8 * STEP + 40, 47)
  await page.mouse.click(p0.x, p0.y, { button: 'right' })
  ns = await notes()
  check('right click deletes a note', ns.length === 4)

  // Select the whole bar with Ctrl and a frame, then Shift+drag copies it a bar to the right.
  p0 = await at(-100, 53); p1 = await at(4 * PPQ - 60, 43)
  await drag(Math.max(p0.x, p0.b.x + 58), p0.y, p1.x, p1.y, { keys: ['Control'] })
  u = await ui()
  check('Ctrl and a frame select what it touches', u.pianoSel.length === 4, `${u.pianoSel.length} notes`)
  await shot('2-selected')
  p0 = await at(PPQ + 60, 45); p1 = await at(5 * PPQ + 60, 45)
  await drag(p0.x, p0.y, p1.x, p1.y, { keys: ['Shift'] })
  ns = await notes()
  check('Shift and a drag copy the selection', ns.length === 8 && ns.filter(n => n.t >= 4 * PPQ).length === 4, ns.map(n => n.t / STEP).join())
  const p = await project()
  check('the pattern grew to hold the second bar', p.patterns.find(x => x.id === pat).len === 8 * PPQ)

  // Arrow up moves the copies a semitone, Shift+up an octave; Alt frees a drag from the grid.
  await page.keyboard.press('ArrowUp')
  await page.keyboard.press('Shift+ArrowUp')
  ns = await notes()
  check('arrows transpose the selection', ns.filter(n => n.t >= 4 * PPQ).map(n => n.n).join() === '58,58,61,63', ns.filter(n => n.t >= 4 * PPQ).map(n => n.n).join())
  await page.keyboard.press('Shift+ArrowDown')
  await page.keyboard.press('ArrowDown')
  p0 = await at(4 * PPQ + 30, 45); p1 = await at(4 * PPQ + 30 + 77 / (await at(0, 45)).v.ppt * 0 + 0, 45)
  const free = await at(4 * PPQ + 30, 45)
  await page.keyboard.down('Alt')
  await page.mouse.move(free.x, free.y); await page.mouse.down(); await page.mouse.move(free.x + 9, free.y, { steps: 3 }); await page.mouse.up()
  await page.keyboard.up('Alt')
  ns = await notes()
  check('Alt lets a note leave the grid', ns.some(n => n.t % STEP !== 0), ns.map(n => n.t).join())
  await page.keyboard.press('Control+z')
  ns = await notes()
  check('and undo puts it back', ns.every(n => n.t % STEP === 0))

  // Velocities: a line from soft to hard across both bars, drawn with Shift.
  await page.keyboard.press('Escape')
  const box = (await at(0, 45)).b
  const y0 = box.y + box.height - 12, y1 = box.y + box.height - 62
  p0 = await at(-40, 45); p1 = await at(8 * PPQ - 100, 45)
  await drag(Math.max(p0.x, box.x + 58), y0, p1.x, y1, { keys: ['Shift'], steps: 12 })
  ns = await notes()
  const vs = ns.map(n => n.v)
  check('velocities are drawn as a rising line', vs.every((v, i) => i === 0 || v >= vs[i - 1] - 1e-6) && vs[0] < 0.3 && vs.at(-1) > 0.75, vs.map(v => v.toFixed(2)).join(' '))
  await shot('3-line')

  // Chords: minor seventh from the menu, one click, four notes.
  await page.getByRole('button', { name: 'Chord' }).click()
  await page.getByRole('menuitem', { name: 'Minor 7' }).click()
  c = await at(7 * PPQ + 20, 57)
  await page.mouse.click(c.x, c.y)
  ns = await notes()
  const chord = ns.filter(n => n.t === 7 * PPQ && n.n >= 57).map(n => n.n).join()
  check('one click puts down the chosen chord', chord === '57,60,64,67', chord)

  // Zoom at the mouse with Ctrl+wheel: the tick under the mouse stays there. Then scroll and drag the view.
  const before = await at(2 * PPQ, 48)
  await page.mouse.move(before.x, before.y)
  await page.keyboard.down('Control'); await page.mouse.wheel(0, -100); await page.mouse.wheel(0, -100); await page.keyboard.up('Control')
  const after = await at(2 * PPQ, 48)
  check('Ctrl and the wheel zoom at the mouse', Math.abs(after.x - before.x) < 1.5 && after.v.ppt > before.v.ppt * 1.4, `x ${before.x.toFixed(1)} to ${after.x.toFixed(1)}, zoom ${(after.v.ppt / before.v.ppt).toFixed(2)}`)
  await page.mouse.wheel(0, 100)
  const down = await at(2 * PPQ, 48)
  check('the wheel scrolls up and down', down.v.top < after.v.top)
  await drag(after.x, after.y, after.x - 120, after.y + 30, { button: 'middle' })
  const panned = await at(2 * PPQ, 48)
  check('the middle button drags the view', panned.v.x0 > down.v.x0 && panned.v.top > down.v.top)
  await sleep(100)
  await shot('4-zoomed')

  // Ctrl+A, Ctrl+Q after an off-grid move, Delete.
  await page.keyboard.press('Control+a')
  u = await ui()
  check('Ctrl+A selects all', u.pianoSel.length === ns.length)
  await page.keyboard.press('Delete')
  ns = await notes()
  check('Delete removes the selection', ns.length === 0)
  await page.keyboard.press('Control+z')
  ns = await notes()
  check('and one undo brings all of it back', ns.length === 12)
  d = await doc()
  console.log('undo history:', d.past.join(' | '))
}
