// Someone who wants an effect to change during the song, and was never told how: finds "Line" on the effect, sees
// the line appear under the music, moves it with points, bends, ready shapes, folds it away, and writes one by hand
// with record on. Checks what each click did to the project and takes pictures of every step.
import { PPQ, songXY } from './_help.mjs'

const BAR = 4 * PPQ
export default async t => {
  const { page, shot, sleep, project, ui, doc, check, drag, setUi, box } = t
  const hint = () => page.locator('.status .hint').innerText()
  const autos = async () => (await project()).automations
  const lineClip = async id => (await project()).playlist.clips.find(c => c.what.kind === 'automation' && c.what.automation === id)
  /** A place on a line: a time of the song and a value 0 to 1, as the song view draws it. */
  const lineXY = async (clip, tick, value) => {
    const top = await songXY(t, clip.at + tick - clip.from, clip.lane, 0)
    const tall = Object.fromEntries(top.v.tall)[clip.lane] ?? top.v.laneH
    return { x: top.x, y: top.y + 17 + (1 - value) * Math.max(4, tall - 22) }
  }

  // 1. The mixer. An effect on the Drums strip, and on the effect a button for its lines.
  await setUi({ split: 1, panes: ['mixer', 'steps'], inspector: true, countIn: 0 })
  await sleep(250)
  await page.locator('.strip:nth-child(2) .slot.add').first().click()
  await page.getByRole('menuitem', { name: 'Reverb', exact: true }).click()
  await sleep(200)
  await shot('1-mixer')
  const before = await project()
  const drums = before.mixer[1]
  const slot = drums.slots.findIndex(s => s.kind === 'reverb')
  await page.locator('.strip:nth-child(2) .slot .line-btn').nth(slot).hover()
  await sleep(120)
  check('the button on the effect says what a line is', /move by itself/.test(await hint()), await hint())
  await page.locator('.strip:nth-child(2) .slot .line-btn').nth(slot).click()
  await sleep(150)
  await shot('2-effect-menu')
  check('its menu lists the knobs of the effect', await page.getByRole('menuitem', { name: 'Mix', exact: true }).count() === 1)
  await page.getByRole('menuitem', { name: 'Mix', exact: true }).click()
  await sleep(400)
  let as = await autos()
  let u = await ui()
  const mix = as.find(a => a.target.of === 'slot' && a.target.param === 'mix')
  check('choosing a knob makes its line and brings the song to the front', !!mix && u.panes.includes('song'), JSON.stringify(as.map(a => a.name)))
  if (!mix) return
  check('the line is called after the effect and the knob', mix.name === 'Reverb: Mix', mix.name)
  let clip = await lineClip(mix.id)
  const drumLanes = before.playlist.clips.filter(c => c.what.kind === 'pattern' && before.channels.filter(ch => ch.strip === drums.id).some(ch => (before.patterns.find(p => p.id === c.what.pattern)?.parts[String(ch.id)]?.length ?? 0) > 0)).map(c => c.lane)
  check('it lies on a lane of its own right under the music of the drums', clip.lane === Math.max(...drumLanes) + 1 && (await project()).playlist.clips.filter(c => c.lane === clip.lane).length === 1, `lane ${clip.lane}, drums on ${drumLanes}`)
  check('making it is one step of undo', (await doc()).past.at(-1) === 'automate', (await doc()).past.join(' | '))
  await setUi({ split: 1 })
  await sleep(1600)
  await shot('3-line-in-song')

  // 2. A point: click the line at bar 3 and pull up. The value is read as the knob shows it.
  let a = await lineXY(clip, 2 * BAR, mix.points[0].v), b = await lineXY(clip, 2 * BAR, 0.8)
  await page.mouse.move(a.x, a.y)
  await page.mouse.down()
  await page.mouse.move(b.x, b.y, { steps: 6 })
  await sleep(80)
  const reads = await hint()
  await shot('4-dragging-a-point')
  await page.mouse.up()
  as = await autos()
  let pts = as.find(x => x.id === mix.id).points
  const made = pts.find(p => p.t === 2 * BAR)
  check('a click on the line makes a point that goes with the hand', pts.length === 3 && Math.abs((made?.v ?? 0) - 0.8) < 0.05, JSON.stringify(pts))
  check('while it is dragged the value is read in the knob\'s units', /Reverb: Mix: \d+ %/.test(reads), reads)

  // 3. The diamond between two points bends the way.
  const mid = await lineXY(clip, BAR, (pts[0].v + made.v) / 2)
  await page.mouse.move(mid.x, mid.y)
  await sleep(120)
  check('the diamond says what it does', /bend/.test(await hint()), await hint())
  await drag(mid.x, mid.y, mid.x, mid.y + 14)
  pts = (await autos()).find(x => x.id === mix.id).points
  check('a pull on the diamond bends the way between the points', pts[0].bend > 0.2 && pts.length === 3, JSON.stringify(pts))
  await page.mouse.move(mid.x, mid.y + 14)
  await sleep(120)
  await shot('5-bent')

  // 4. Right click takes a point away.
  b = await lineXY(clip, 2 * BAR, made.v)
  await page.mouse.click(b.x, b.y, { button: 'right' })
  pts = (await autos()).find(x => x.id === mix.id).points
  check('right click removes a point', pts.length === 2, JSON.stringify(pts))
  await page.keyboard.press('Control+z')

  // 5. The name at the head of the line has a menu: other knobs of the same strip, ready shapes.
  const head = await songXY(t, 0, clip.lane, 12)
  await page.mouse.move(head.b.x + 70, head.y)
  await sleep(120)
  check('the head of the line says what a click does', /Reverb: Mix/.test(await hint()), await hint())
  await page.mouse.click(head.b.x + 70, head.y)
  await sleep(150)
  await page.getByRole('menuitem', { name: 'A line for another knob' }).hover()
  await sleep(200)
  await page.getByRole('menuitem', { name: /Reverb/ }).hover()
  await sleep(250)
  await shot('6-line-menu')
  const knobs = await page.getByRole('menuitem').allInnerTexts()
  check('the menu on the line leads to the other knobs of the strip and its effects', knobs.some(k => /Volume/.test(k)) && knobs.some(k => /Mix/.test(k)), knobs.join(' | ').slice(0, 300))
  await page.keyboard.press('Escape'); await page.keyboard.press('Escape'); await page.keyboard.press('Escape')
  await sleep(100)
  // A loop over bars 5 and 6, then a wobble in quarter notes: only there.
  const r0 = await songXY(t, 4 * BAR + 30, 0), r1 = await songXY(t, 6 * BAR - 30, 0)
  await drag(r0.x, r0.b.y + 12, r1.x, r0.b.y + 12)
  await page.mouse.click(head.b.x + 70, head.y)
  await sleep(150)
  check('with a loop the shapes are for the looped bars', await page.getByText('A ready shape, over the looped bars').count() === 1)
  await page.getByRole('menuitem', { name: /Wobble/ }).hover()
  await sleep(200)
  await shot('7-shapes')
  await page.getByRole('menuitem', { name: /quarter note/ }).click()
  await sleep(200)
  pts = (await autos()).find(x => x.id === mix.id).points
  const inside = pts.filter(p => p.t >= 4 * BAR && p.t <= 6 * BAR), outside = pts.filter(p => p.t < 4 * BAR - 1 || p.t > 6 * BAR + 1)
  check('a wobble in quarter notes is laid on the looped bars only', inside.length >= 16 && inside.length <= 28 && outside.length === 3, `${inside.length} inside, ${outside.length} outside`)
  check('a shape is one step of undo', (await doc()).past.at(-1) === 'shape of a line', (await doc()).past.at(-1))
  await page.mouse.move(head.x + 300, head.y + 200)
  await sleep(100)
  await shot('8-wobble')

  // 6. A second line from the Song view's own button: the cutoff of the bass.
  await page.locator('[data-tour="line"]').click()
  await sleep(150)
  await page.getByRole('menuitem', { name: /^Bass/ }).first().hover()
  await sleep(250)
  await shot('9-add-from-song')
  const cut = page.getByRole('menuitem', { name: /^Filter/ }).first()
  if (await cut.count()) { await cut.hover(); await sleep(200) }
  await page.getByRole('menuitem', { name: 'Cutoff', exact: true }).click()
  await sleep(300)
  as = await autos()
  const cutoff = as.find(x => x.target.of === 'channel' && x.target.param === 'cutoff')
  check('the Song view has a button that gives any knob a line', !!cutoff && cutoff.name === 'Bass: Cutoff', JSON.stringify(as.map(x => x.name)))
  clip = await lineClip(mix.id)

  // 7. Fold a line away with the triangle at its head, and all of them with the button.
  let top = await songXY(t, 0, clip.lane, 12)
  await page.mouse.click(top.b.x + 13, top.y)
  await sleep(200)
  let v = await page.evaluate(() => window.__vodkadaw.song.get())
  check('the triangle folds a line away', Object.fromEntries(v.tall)[clip.lane] === 20, JSON.stringify(v.tall))
  await sleep(1500)
  await shot('10-folded')
  const still = (await autos()).find(x => x.id === mix.id).points.length
  top = await songXY(t, 6 * BAR, clip.lane, 8)
  await page.mouse.click(top.x, top.y)
  await sleep(150)
  v = await page.evaluate(() => window.__vodkadaw.song.get())
  check('a click on a folded line opens it and changes nothing', Object.fromEntries(v.tall)[clip.lane] > 20 && (await autos()).find(x => x.id === mix.id).points.length === still)
  await page.getByRole('button', { name: 'Fold lines' }).click()
  await sleep(150)
  v = await page.evaluate(() => window.__vodkadaw.song.get())
  check('one button folds all lines', v.tall.every(([, h]) => h === 20), JSON.stringify(v.tall))
  await page.getByRole('button', { name: 'Unfold lines' }).click()

  // 8. By hand: record on, the song plays, a knob is turned. Its line is written, with few points, as one step.
  await setUi({ split: 0.55, panes: ['song', 'mixer'], mode: 'song', loop: null })
  await page.evaluate(() => window.__vodkadaw.bridge.transport({ loop: null }))
  await sleep(200)
  const steps = (await doc()).past.length
  await page.locator('.top .rec, .btn.rec').first().click()
  await sleep(700)
  check('record starts the song', (await ui()).recording === true)
  const pan = await box('.strip:nth-child(3) .strip-knobs .knob')
  await page.mouse.move(pan.x + 12, pan.y + 12)
  await page.mouse.down()
  for (let i = 1; i <= 30; i++) { await page.mouse.move(pan.x + 12, pan.y + 12 - i * 2); await sleep(25) }
  for (let i = 30; i >= 10; i--) { await page.mouse.move(pan.x + 12, pan.y + 12 - i * 2); await sleep(25) }
  await page.mouse.up()
  await sleep(200)
  await shot('11-written-by-hand')
  await page.keyboard.press('Space')
  await sleep(200)
  as = await autos()
  const hand = as.find(x => x.target.of === 'strip' && x.target.param === 'pan')
  check('turning a knob while recording writes its line', !!hand && hand.points.length >= 3, JSON.stringify(hand?.points))
  check('with few points, not one for every move of the hand', !!hand && hand.points.length <= 12, String(hand?.points.length))
  const d = await doc()
  check('and it is one step of undo', d.past.length === steps + 1, d.past.slice(steps).join(' | '))
  await page.keyboard.press('Control+z')
  check('one undo takes the line and the turn back', !(await autos()).some(x => x.target.param === 'pan' && x.target.of === 'strip'))
  await page.keyboard.press('Control+y')

  // 9. A knob with a line wears a mark, moves while the song plays, and the mark leads to the line.
  const mark = page.locator('.strip:nth-child(3) .strip-knobs .knob .auto')
  check('a knob with a line wears a mark', await mark.count() === 1)
  await mark.hover()
  await sleep(120)
  check('the mark says what it means', /line moves this/.test(await hint()), await hint())
  const needle = () => page.locator('.strip:nth-child(3) .strip-knobs .knob svg line').first().getAttribute('x2')
  await page.evaluate(() => window.__vodkadaw.bridge.transport({ seek: 0 }))
  await sleep(200)
  const start = await needle()
  await page.keyboard.press('Space')
  let movedTo = start
  for (let i = 0; i < 40 && movedTo === start; i++) { await sleep(100); movedTo = await needle() }
  await page.keyboard.press('Space')
  check('the knob moves by itself while the song plays', movedTo !== start, `${start} to ${movedTo}`)
  // A hand that takes the knob takes it where the line has it: the needle does not jump to the value kept below.
  await sleep(200)
  const stands = await needle()
  await page.mouse.move(pan.x + 12, pan.y + 12)
  await page.mouse.down()
  await sleep(120)
  const taken = await needle()
  await page.mouse.up()
  await sleep(120)
  check('a knob with a line is taken where the line has it', taken === stands && (await needle()) === stands, `${stands}, in the hand ${taken}, kept ${(await project()).mixer[2]?.pan}`)
  await setUi({ split: 1, panes: ['mixer', 'steps'] })
  await sleep(200)
  await page.locator('.strip:nth-child(3) .strip-knobs .knob .auto').click()
  await sleep(500)
  u = await ui()
  check('a click on the mark shows the line', u.panes[u.active] === 'song', JSON.stringify(u.panes))
  await shot('12-from-the-mark')

  // 10. The right side: the effect's panel has the same button, lit because the effect has a line.
  await setUi({ split: 1, panes: ['mixer', 'steps'], inspector: true, focus: { kind: 'slot', strip: drums.id, slot } })
  await sleep(300)
  check('the panel of the effect has the button too, lit', await page.locator('.side.right h2 .line-btn.on').count() === 1)
  await page.locator('.side.right h2 .line-btn').click()
  await sleep(150)
  await shot('13-panel')
  check('there the knob with a line is ticked', (await page.getByRole('menuitem', { name: /Mix/ }).innerText()).includes('✓'))
  await page.keyboard.press('Escape')

  // 11. The help page says it.
  await setUi({ dialog: 'help' })
  await sleep(200)
  check('the help page explains lines', await page.getByText(/press "Line" on the effect/).count() === 1)
  await shot('14-help')
  await setUi({ dialog: null })
}
