// Someone mixing: pulls a fader, mutes and solos, adds effects, turns their knobs, draws the steps of a gate.
export default async t => {
  const { page, shot, sleep, project, ui, doc, check, calls, drag, setUi, box } = t
  await setUi({ split: 1, panes: ['mixer', 'steps'], inspector: true })
  await sleep(250)
  await page.keyboard.press('Space'); await sleep(500)
  await shot('1-playing')
  await page.keyboard.press('Space')
  const strip = async id => (await project()).mixer.find(s => s.id === id)

  // The Drums strip is the second column. Pull its fader down, double click puts it back.
  const f = await box('.strip:nth-child(2) .fader')
  const cap = await box('.strip:nth-child(2) .fader .cap')
  await drag(cap.x + 8, cap.y + 6, cap.x + 8, cap.y + 46)
  let s = await strip(1)
  check('a fader goes down with a drag', s.volumeDb < -3, `${s.volumeDb.toFixed(1)} dB`)
  check('while it moved the engine got the short way', (await calls('set_param')).some(c => c.args[0].of === 'strip' && c.args[0].id === 1))
  let d = await doc()
  check('the pull is one step of undo', d.past.length === 1, d.past.join(' | '))
  await page.mouse.dblclick(f.x + 10, f.y + f.height / 2)
  s = await strip(1)
  check('a double click sets the fader back to 0 dB', s.volumeDb === 0, String(s.volumeDb))

  // Mute, solo.
  await page.locator('.strip:nth-child(2) .ms .btn').first().click()
  check('M mutes the strip', (await strip(1)).mute === true)
  await page.locator('.strip:nth-child(2) .ms .btn').first().click()
  await page.locator('.strip:nth-child(3) .ms .btn').nth(1).click()
  check('S solos a strip', (await strip(2)).solo === true)
  await page.locator('.strip:nth-child(3) .ms .btn').nth(1).click()

  // A delay on the bass: it starts with the mix the engine gives it, and opens on the right.
  await page.locator('.strip:nth-child(3) .slots .slot.add').click()
  await shot('2-effects-menu')
  await page.getByRole('menuitem', { name: 'Delay', exact: true }).click()
  s = await strip(2)
  check('an effect is added with the mix of the catalog', s.slots.length === 1 && s.slots[0].kind === 'delay' && s.slots[0].mix === 0.3, JSON.stringify(s.slots))
  let u = await ui()
  check('and its knobs open on the right', u.focus?.kind === 'slot' && u.focus.strip === 2)
  const k = await box('.side.right .knobs .knob')
  await drag(k.x + 20, k.y + 20, k.x + 20, k.y - 20)
  s = await strip(2)
  check('a knob of the effect turns', Object.keys(s.slots[0].params).length === 1, JSON.stringify(s.slots[0].params))

  // A rhythm gate on the keys: its sixteen steps are bars, drawn with one drag.
  await page.locator('.strip:nth-child(4) .slots .slot.add').click()
  await page.getByRole('menuitem', { name: 'Rhythm gate', exact: true }).click()
  const bars = await box('.side.right .bars')
  await drag(bars.x + 4, bars.y + bars.height - 3, bars.x + bars.width - 4, bars.y + 4, { steps: 6 })
  s = await strip(3)
  const gate = s.slots.find(x => x.kind === 'gate')
  const vals = Array.from({ length: 16 }, (_, i) => gate.params[`step${i + 1}`])
  check('one drag draws all sixteen steps as a rising line', vals.every(v => typeof v === 'number') && vals.every((v, i) => i === 0 || v >= vals[i - 1]) && vals[0] < 0.1 && vals[15] > 0.9, vals.map(v => v?.toFixed(2)).join(' '))
  d = await doc()
  check('and that is one step of undo', d.past.at(-1) === 'draw steps' && d.past.at(-2) !== 'draw steps', d.past.slice(-3).join(' | '))
  await shot('3-gate')

  // The equaliser shows its curve.
  await page.locator('.strip:nth-child(2) .slots .slot.add').click()
  await page.getByRole('menuitem', { name: 'Equaliser', exact: true }).click()
  const g = await box('.side.right .knobs .knob:nth-child(2)')
  await drag(g.x + 20, g.y + 20, g.x + 20, g.y - 25)
  await shot('4-eq')

  // A new strip, and a send to it.
  await page.getByRole('button', { name: '+ Strip' }).click()
  const all = (await project()).mixer
  check('a strip is added', all.length === 5)
  await page.keyboard.press('Control+z')
  check('undo takes it away', (await project()).mixer.length === 4)
}
