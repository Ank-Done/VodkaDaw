// The lines of knobs in Spanish, for the eye only: the button on an effect, the head of a line and its menu.
// Run with --lang es.
import { PPQ, songXY } from './_help.mjs'

export default async t => {
  const { page, shot, sleep, project, setUi, check } = t
  await setUi({ split: 1, panes: ['mixer', 'steps'], inspector: true })
  await sleep(250)
  await page.locator('.strip:nth-child(2) .slot.add').first().click()
  await page.getByRole('menuitem', { name: /^Rever/ }).click()
  await sleep(150)
  await page.locator('.strip:nth-child(2) .slot .line-btn').last().click()
  await sleep(150)
  await shot('1-menu')
  await page.getByRole('menuitem').nth(1).click()
  await sleep(1700)
  const p = await project()
  check('the line has its Spanish name', /^Rever.*: Mezcla$/.test(p.automations[0]?.name ?? ''), p.automations[0]?.name)
  const clip = p.playlist.clips.find(c => c.what.kind === 'automation')
  const head = await songXY(t, 4 * PPQ, clip.lane, 12)
  await page.mouse.click(head.b.x + 70, head.y)
  await sleep(150)
  await page.getByRole('menuitem').nth(4).hover()
  await sleep(250)
  await shot('2-line-menu')
  await page.keyboard.press('Escape'); await page.keyboard.press('Escape')
  await setUi({ dialog: 'help' })
  await sleep(200)
  await shot('3-help')
}
