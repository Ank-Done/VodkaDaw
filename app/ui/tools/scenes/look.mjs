// A first look: the window as it opens, then with the music moving.
export default async ({ page, shot, sleep, project, check, calls }) => {
  await shot('open')
  const p = await project()
  check('the first start opens a finished loop', p.channels.length === 6 && p.patterns.length === 2, `${p.channels.length} channels`)
  await page.keyboard.press('Space')
  await sleep(900)
  await shot('playing')
  const sent = await calls('transport')
  check('space asks the engine to play', sent.some(c => c.args[0] === 'play'))
  await page.keyboard.press('Space')
}
