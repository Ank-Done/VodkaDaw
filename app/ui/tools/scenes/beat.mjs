// A drummer at the step view: starts from nothing, adds drums, clicks and paints a beat, changes how hard hits are,
// fills a row from the menu, takes things back.
import { stepXY, stepsOf } from './_help.mjs'

export default async t => {
  const { page, shot, sleep, project, doc, check, calls, drag } = t
  // Start from an empty project: Ctrl+N. The loop of the first start has no unsaved changes, so nothing is asked.
  await page.keyboard.press('Control+n')
  await sleep(200)
  let p = await project()
  check('a new project is empty', p.channels.length === 0 && p.patterns.length === 1)
  await shot('1-empty')

  // The one thing to do: add an instrument. Drums > Kick.
  await page.getByRole('button', { name: 'Add instrument' }).first().click()
  await page.getByRole('menuitem', { name: 'Drum' }).hover()
  await shot('2-menu')
  await page.getByRole('menuitem', { name: 'Kick', exact: true }).click()
  for (const name of ['Snare', 'Closed hat']) {
    await page.locator('.steps-head .add').click()
    await page.getByRole('menuitem', { name: 'Drum' }).hover()
    await page.getByRole('menuitem', { name, exact: true }).click()
  }
  p = await project()
  check('three drums were added', p.channels.map(c => c.name).join() === 'Kick,Snare,Closed hat', p.channels.map(c => c.name).join())
  check('each new drum was heard once', (await calls('note')).filter(c => c.args[2] > 0).length === 3)

  // Kick on 1, 5, 9, 13 by clicks.
  for (const s of [0, 4, 8, 12]) { const at = await stepXY(t, 0, s); await page.mouse.click(at.x, at.y) }
  // Snare on 5 and 13.
  for (const s of [4, 12]) { const at = await stepXY(t, 1, s); await page.mouse.click(at.x, at.y) }
  // Hats: one drag across the whole row.
  const a = await stepXY(t, 2, 0), b = await stepXY(t, 2, 15)
  await drag(a.x, a.y, b.x, b.y, { steps: 5 })
  p = await project()
  check('clicks set the kick', stepsOf(p, 1, 1).join() === '0,4,8,12', stepsOf(p, 1, 1).join())
  check('a fast drag paints every cell it crossed', stepsOf(p, 1, 3).length === 16, `${stepsOf(p, 1, 3).length} of 16`)
  let d = await doc()
  check('the whole drag is one step of undo', d.past.filter(l => l === 'paint steps').length === 7, d.past.join(' | '))
  await shot('3-beat')

  // Right button drags clear: every second hat goes.
  for (const s of [1, 3, 5, 7]) { const at = await stepXY(t, 2, s); await page.mouse.click(at.x, at.y, { button: 'right' }) }
  const c0 = await stepXY(t, 2, 9), c1 = await stepXY(t, 2, 11)
  await drag(c0.x, c0.y, c1.x, c1.y, { button: 'right' })
  p = await project()
  check('right click and right drag clear cells', stepsOf(p, 1, 3).join() === '0,2,4,6,8,12,13,14,15', stepsOf(p, 1, 3).join())

  // The wheel over a hit makes it softer.
  const soft = await stepXY(t, 2, 2)
  await page.mouse.move(soft.x, soft.y)
  await page.mouse.wheel(0, 100); await page.mouse.wheel(0, 100); await page.mouse.wheel(0, 100)
  p = await project()
  const v = p.patterns[0].parts['3'].find(n => n.t === 480).v
  check('the wheel over a step changes its velocity', Math.abs(v - 0.5) < 0.001, String(v))
  d = await doc()
  check('three turns of the wheel are one step of undo', d.past.at(-1) === 'velocity' && d.past.at(-2) !== 'velocity')

  // Fill from the menu: hats on every second step.
  const name = await t.box('.step-row:nth-child(3) .name')
  await page.mouse.click(name.x + 10, name.y + 10, { button: 'right' })
  await page.getByRole('menuitem', { name: 'Fill with steps' }).hover()
  await shot('4-fill-menu')
  await page.getByRole('menuitem', { name: 'Every 2 steps' }).click()
  p = await project()
  check('the menu fills every second step', stepsOf(p, 1, 3).join() === '0,2,4,6,8,10,12,14', stepsOf(p, 1, 3).join())

  // Undo takes it back, redo brings it again.
  await page.keyboard.press('Control+z')
  p = await project()
  check('Ctrl+Z takes the fill back', stepsOf(p, 1, 3).join() === '0,2,4,6,8,12,13,14,15')
  await page.keyboard.press('Control+y')
  p = await project()
  check('Ctrl+Y brings it again', stepsOf(p, 1, 3).length === 8)

  // Play it: the line runs, the meters move, the engine got the project and never more than 20 a second.
  await page.keyboard.press('Space')
  await sleep(700)
  await shot('5-playing')
  await page.keyboard.press('Space')
  const sent = await calls('set_project')
  // At most 20 a second; the one send that play asks for right away is the only one allowed on top.
  let most = 0
  for (let i = 0; i < sent.length; i++) { let n = 1; while (i + n < sent.length && sent[i + n].at - sent[i].at < 1000) n++; most = Math.max(most, n) }
  check('the project went to the engine, at most 20 times a second', sent.length > 5 && most <= 21, `${sent.length} sends, at most ${most} in one second`)

  // Mute and solo, a knob by drag, by wheel, by double click, by typing.
  await page.locator('.step-row:nth-child(2) .dot').click()
  p = await project()
  check('the dot mutes a channel', p.channels[1].mute === true)
  const knob = await t.box('.step-row:nth-child(1) .knob')
  await drag(knob.x + 12, knob.y + 12, knob.x + 12, knob.y + 48)
  p = await project()
  const dragged = p.channels[0].volumeDb
  check('a knob turns by dragging', dragged < -5, `${dragged.toFixed(1)} dB`)
  check('while it turned, the engine got the short way', (await calls('set_param')).length >= 3)
  await page.mouse.move(knob.x + 12, knob.y + 12)
  await page.mouse.wheel(0, -100)
  p = await project()
  check('a knob turns by the wheel', p.channels[0].volumeDb > dragged)
  await page.mouse.dblclick(knob.x + 12, knob.y + 12)
  p = await project()
  check('a double click sets a knob back', p.channels[0].volumeDb === 0)
  await page.mouse.click(knob.x + 12, knob.y + 12, { button: 'right' })
  await page.getByRole('menuitem', { name: 'Type a value…' }).click()
  await page.keyboard.type('-6')
  await page.keyboard.press('Enter')
  p = await project()
  check('a typed value lands on the knob', p.channels[0].volumeDb === -6, String(p.channels[0].volumeDb))
  await shot('6-mixed')
}
