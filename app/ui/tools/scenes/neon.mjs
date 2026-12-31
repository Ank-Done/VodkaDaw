// The main window with "Neon Ink" open and playing, for a picture.
export default async ({ page, shot, sleep, setUi }) => {
  await sleep(400)
  await page.locator('.start-list .list-row.first').click()
  await setUi({ split: 0.56 })
  await sleep(2600)
  await page.mouse.move(700, 300)
  await shot('main')
  await page.keyboard.press('Space')
}
