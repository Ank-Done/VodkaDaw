// One picture of every view and dialog, with no word of any language in the script: for looking at both languages
// and both sizes.
export default async ({ page, shot, sleep, setUi, check }) => {
  const dialogs = ['export', 'sound', 'keys', 'project']
  for (const view of ['steps', 'piano', 'song', 'mixer']) {
    await setUi({ split: 1, panes: [view, view === 'steps' ? 'piano' : 'steps'], active: 0, channel: 6, focus: { kind: 'channel', id: 6 }, pattern: 2 })
    await sleep(350)
    await shot(view)
  }
  await setUi({ split: 0.5, panes: ['steps', 'song'] })
  await page.keyboard.press('Space'); await sleep(700)
  await shot('split-playing')
  await page.keyboard.press('Space')
  for (const d of dialogs) { await setUi({ dialog: d }); await sleep(250); await shot(`dialog-${d}`) }
  await setUi({ dialog: null })
  // Nothing may be cut off or run out of its box: no text wider than the element that holds it, among buttons and labels.
  const cut = await page.evaluate(() => [...document.querySelectorAll('.btn, .label, .list-row, .strip-name, h2, h3')].filter(e => e.scrollWidth > e.clientWidth + 1 && !e.querySelector('.cut') && !e.classList.contains('cut') && getComputedStyle(e).textOverflow !== 'ellipsis').map(e => `${e.className}: ${e.textContent.slice(0, 40)}`))
  check('no word runs out of its button or label', cut.length === 0, cut.slice(0, 8).join(' | '))
}
