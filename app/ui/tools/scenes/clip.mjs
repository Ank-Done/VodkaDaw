// A sound in the song: its menu opens with a double click and gives it a pitch, a volume and fades of its own.
import { PPQ, songXY } from './_help.mjs'

const BAR = 4 * PPQ
export default async t => {
  const { page, shot, sleep, project, doc, check, setUi } = t
  await setUi({ split: 1, panes: ['song', 'steps'], pattern: 1 })
  // Eight seconds of sound on the third lane, as if it had been dropped there
  await page.evaluate(() => {
    const d = window.__vodkadaw.doc, p = d.getState().project
    const sample = { id: 7, name: 'guitarra.wav', file: 'samples/7.wav', rate: 48000, channels: 2, frames: 48000 * 8 }
    d.setState({ project: { ...p, samples: [...p.samples, sample], playlist: { ...p.playlist, clips: [...p.playlist.clips, { id: 900, lane: 2, at: 0, len: 4 * 3840, from: 0, what: { kind: 'audio', sample: 7, gainDb: 0, strip: 0, fadeIn: 0, fadeOut: 0 } }] } } })
  })
  await sleep(400)
  const what = async () => (await project()).playlist.clips.find(c => c.id === 900).what
  const spot = await songXY(t, BAR, 2)
  const open = async () => { await page.mouse.dblclick(spot.x, spot.y); await sleep(150) }
  const choose = async (row, item) => {
    await open()
    const rows = page.locator('.menu').first().locator('.menu-item')
    await rows.nth(row).hover(); await sleep(150)
    if (item === undefined) return
    await page.locator('.menu').nth(1).locator('.menu-item').nth(item).click(); await sleep(150)
  }
  // The rows of the first list: name of the file, lengths, original length, then pitch, volume, fade in, fade out
  await open()
  const count = await page.locator('.menu').first().locator('.menu-item').count()
  const labels = await page.locator('.menu').first().locator('.menu-item').allInnerTexts()
  check('the menu ends with pitch, volume and the two fades', count >= 7, labels.map(l => l.replace(/\s+/g, ' ').trim()).join(' | '))
  await page.keyboard.press('Escape'); await sleep(100)
  const [pitch, volume, fadeIn, fadeOut] = [count - 4, count - 3, count - 2, count - 1]

  await choose(pitch)
  await shot('1-pitch')
  await page.keyboard.press('Escape'); await page.keyboard.press('Escape'); await sleep(100)
  await choose(pitch, 4)
  check('three semitones up', (await what()).semitones === 3, JSON.stringify(await what()))
  await choose(volume, 4)
  check('six decibels down', (await what()).gainDb === -6)
  await choose(fadeIn, 3)
  await choose(fadeOut, 4)
  check('a bar in, two bars out', (await what()).fadeIn === BAR && (await what()).fadeOut === 2 * BAR)
  await page.mouse.move(spot.x + 400, spot.y + 200); await sleep(300)
  await shot('2-shown')
  await open(); await shot('3-values'); await page.keyboard.press('Escape'); await sleep(100)
  const d = await doc()
  check('each is one step of undo, with its own name', new Set(d.past.slice(-4)).size === 3, d.past.slice(-4).join(', '))
  for (let k = 0; k < 4; k++) { await page.keyboard.press('Control+z'); await sleep(60) }
  const back = await what()
  check('undo gives the sound back as it was, without a key left behind', back.gainDb === 0 && back.fadeIn === 0 && back.fadeOut === 0 && !('semitones' in back), JSON.stringify(back))
}
