// The first two minutes of somebody who knows another studio and has never seen this one: hear a finished song,
// change a step, draw a note, turn a knob, set a volume, export for the games. No word of any language in here,
// so the same walk runs in English and in Spanish.
import { pianoXY, stepXY } from './_help.mjs'

export default async t => {
  const { page, shot, sleep, project, ui, check, calls, drag } = t
  await sleep(500)
  await shot('1-start')
  check('the start page is up, with a song to listen to first', await page.locator('.start-list .list-row.first').count() === 1)
  // One click: the song opens and plays.
  await page.locator('.start-list .list-row.first').click()
  await sleep(1200)
  let p = await project(), u = await ui()
  const said = (await calls('transport')).map(c => c.args[0])
  check('one click opens Neon Ink and plays it as a song', p.name === 'Neon Ink' && said.at(-1) === 'play' && said.some(c => c.mode === 'song') && u.dialog === null && u.panes[0] === 'song', JSON.stringify([p.name, said.slice(-3), u.panes]))
  check('no hint stands in the way of the song', await page.locator('.tour').count() === 0)
  await shot('2-playing')
  await page.keyboard.press('Space')

  // Every icon says what it does; those with a key name it.
  const mute = await page.evaluate(() => [...document.querySelectorAll('button.icon, .btn.icon')].filter(b => !(b.getAttribute('data-hint') ?? '').trim()).map(b => b.outerHTML.slice(0, 90)))
  check('every icon has a tooltip', mute.length === 0, mute.slice(0, 4).join(' | '))
  const hints = await page.evaluate(() => [...document.querySelectorAll('.top .btn.icon, .pane-bar .tab')].map(b => b.getAttribute('data-hint') ?? ''))
  check('the icons of the top bar and the view tabs name their key', hints.filter(h => /\(.*(F\d|Ctrl|Space|Espacio|Shift|Mayús|[A-Z])\b.*\)/.test(h)).length >= 8, hints.join(' | '))

  // Steps: one more kick.
  await page.keyboard.press('F6')
  await sleep(300)
  const before = (p.patterns[0].parts['1'] ?? []).length
  const c = await stepXY(t, 0, 3)
  await page.mouse.click(c.x, c.y)
  p = await project()
  check('F6, one click: a step changed', (p.patterns[0].parts['1'] ?? []).length !== before)

  // Piano roll for the bass: one note.
  await page.locator('.step-row[data-channel="8"] .name').click()
  await page.keyboard.press('F7')
  await sleep(350)
  u = await ui()
  const part = () => project().then(x => x.patterns.find(q => q.id === u.pattern).parts['8'] ?? [])
  const n0 = (await part()).length
  const v = await page.evaluate(() => window.__vodkadaw.piano.get())
  const at = await pianoXY(t, 5 * 240 + 20, Math.round(v.top) - 6)
  await page.mouse.click(at.x, at.y)
  check('F7, one click: a note drawn for the bass', (await part()).length === n0 + 1 && (await calls('note')).some(x => x.args[0] === 8 && x.args[2] > 0))

  // A knob of the bass on the right.
  const knob = await t.box('.side.right .knobs .knob')
  const was = JSON.stringify((await project()).channels.find(x => x.id === 8).instrument.params)
  await drag(knob.x + 20, knob.y + 20, knob.x + 20, knob.y - 15)
  check('a knob of the instrument turns', JSON.stringify((await project()).channels.find(x => x.id === 8).instrument.params) !== was)

  // Mixer: a volume.
  await page.keyboard.press('F9')
  await sleep(300)
  const vol = (await project()).mixer[1].volumeDb
  const cap = await t.box('.strip:nth-child(2) .fader .cap')
  await drag(cap.x + 8, cap.y + 6, cap.x + 8, cap.y + 36)
  check('F9, one pull: a fader moved', (await project()).mixer[1].volumeDb < vol - 0.5, `${vol} to ${(await project()).mixer[1].volumeDb}`)
  await shot('3-mixer')

  // Export for the games: Ctrl+E, the sixth choice, the main button.
  await page.keyboard.press('Control+e')
  await sleep(250)
  await page.locator('.dialog .choice').nth(5).click()
  await sleep(150)
  await shot('4-export')
  await page.locator('.dialog .foot .btn.main').click()
  await sleep(600)
  const ex = await calls('export')
  check('the song goes out as a file for the games', ex.length === 1 && ex[0].args[0].kind === 'game' && /\.rtsong$/.test(ex[0].args[0].path), JSON.stringify(ex[0]?.args[0]))
  await sleep(2500)
  await shot('5-exported')
  // First steps: F1.
  await page.keyboard.press('F1')
  await sleep(250)
  await shot('6-help')
  check('F1 shows the first steps, ten lines', await page.locator('.help li').count() === 10)
  await page.keyboard.press('Escape')
  check('Escape closes it', await page.locator('.dialog').count() === 0)
}
