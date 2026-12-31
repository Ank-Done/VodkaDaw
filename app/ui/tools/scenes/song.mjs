// Someone arranging: puts patterns on lanes, moves and copies them, stretches one so its pattern repeats, cuts,
// mutes, repeats the selection with Ctrl+B, loops a part and plays the song.
import { PPQ, songXY } from './_help.mjs'

const BAR = 4 * PPQ
export default async t => {
  const { page, shot, sleep, project, ui, doc, check, calls, drag, setUi } = t
  await setUi({ split: 1, panes: ['song', 'steps'], pattern: 1 })
  await sleep(250)
  const clips = async () => (await project()).playlist.clips
  const at = (tick, lane, dy) => songXY(t, tick, lane, dy)
  await shot('1-start')

  // A click on an empty lane puts the open pattern there, on the bar.
  let p = await at(0 * BAR + 200, 2)
  await page.mouse.click(p.x, p.y)
  let cs = await clips()
  const fresh = cs.find(c => c.lane === 2)
  check('a click puts the open pattern on the lane', cs.length === 3 && fresh?.at === 0 && fresh?.len === 2 * BAR && fresh?.what.pattern === 1, JSON.stringify(fresh))

  // Drag it two bars later; Shift+drag copies it further on.
  let a = await at(BAR, 2), b = await at(3 * BAR, 2)
  await drag(a.x, a.y, b.x, b.y)
  cs = await clips()
  check('a drag moves a clip by bars', cs.find(c => c.lane === 2)?.at === 2 * BAR, String(cs.find(c => c.lane === 2)?.at / BAR))
  a = await at(3 * BAR, 2); b = await at(7 * BAR, 3)
  await drag(a.x, a.y, b.x, b.y, { keys: ['Shift'] })
  cs = await clips()
  const copy = cs.find(c => c.lane === 3)
  check('Shift and a drag copy it, also to another lane', cs.length === 4 && copy?.at === 6 * BAR && cs.some(c => c.lane === 2 && c.at === 2 * BAR), cs.map(c => `${c.lane}@${c.at / BAR}`).join(' '))

  // Pull the right end of the copy: the pattern repeats, the clip is twice as long.
  a = await at(8 * BAR, 3); b = await at(10 * BAR, 3)
  await drag(a.x - 3, a.y, b.x - 3, b.y)
  cs = await clips()
  check('the right end stretches a clip', cs.find(c => c.lane === 3)?.len === 4 * BAR, String(cs.find(c => c.lane === 3)?.len / BAR))
  let d = await doc()
  check('each of these is one step of undo', d.past.slice(-4).join() === 'paint clips,move clips,copy clips,clip length', d.past.slice(-4).join())
  await shot('2-arranged')

  // Cut the long clip in two, mute one half.
  await setUi({ songTool: 'cut' })
  a = await at(8 * BAR + 40, 3)
  await page.mouse.click(a.x, a.y)
  cs = await clips()
  const halves = cs.filter(c => c.lane === 3).sort((x, y) => x.at - y.at)
  check('the cut tool cuts on the bar', halves.length === 2 && halves[0].len === 2 * BAR && halves[1].at === 8 * BAR && halves[1].from === 2 * BAR, JSON.stringify(halves.map(c => [c.at / BAR, c.len / BAR, c.from])))
  await setUi({ songTool: 'mute' })
  a = await at(9 * BAR, 3)
  await page.mouse.click(a.x, a.y)
  cs = await clips()
  check('the mute tool silences a clip', cs.find(c => c.lane === 3 && c.at === 8 * BAR)?.mute === true)
  await setUi({ songTool: 'draw' })

  // Right click deletes.
  a = await at(3 * BAR, 2)
  await page.mouse.click(a.x, a.y, { button: 'right' })
  cs = await clips()
  check('right click deletes a clip', !cs.some(c => c.lane === 2))

  // Select the first eight bars of the two first lanes with Ctrl and a frame, Ctrl+B puts them once more after.
  await page.keyboard.press('Control+z'); await page.keyboard.press('Control+y')
  a = await at(40, 0, 6); b = await at(8 * BAR - 60, 1, 40)
  await drag(a.x, a.y, b.x, b.y, { keys: ['Control'] })
  let u = await ui()
  check('Ctrl and a frame select clips', u.songSel.length === 2, `${u.songSel.length}`)
  const before = (await clips()).length
  await page.keyboard.press('Control+b')
  cs = await clips()
  check('Ctrl+B repeats the selection right after itself', cs.length === before + 2 && cs.filter(c => c.lane === 0).length === 2 && cs.filter(c => c.lane === 1).length === 2, cs.map(c => `${c.lane}@${c.at / BAR}+${c.len / BAR}`).join(' '))
  await shot('3-repeated')
  await page.keyboard.press('Control+z')
  check('and one undo takes the repeat back', (await clips()).length === before)

  // Loop bars 3 and 4 by a drag on the ruler, play the song: the line stays inside.
  a = await at(2 * BAR + 30, 0); b = await at(4 * BAR - 30, 0)
  await drag(a.x, a.b.y + 12, b.x, a.b.y + 12)
  u = await ui()
  check('a drag on the ruler loops those bars', u.loop?.[0] === 2 * BAR && u.loop?.[1] === 4 * BAR, JSON.stringify(u.loop))
  await page.keyboard.press('F5')
  await setUi({ mode: 'song' })
  await page.keyboard.press('Space')
  await sleep(800)
  await shot('4-playing')
  const sent = await calls('transport')
  check('the engine was told the loop and the mode', sent.some(c => Array.isArray(c.args[0].loop)) && sent.some(c => c.args[0].mode === 'song'), sent.map(c => JSON.stringify(c.args[0])).join(' '))
  await page.keyboard.press('Space')

  // Zoom at the mouse and scroll.
  const z0 = await at(4 * BAR, 1)
  await page.mouse.move(z0.x, z0.y)
  await page.keyboard.down('Control'); await page.mouse.wheel(0, -100); await page.keyboard.up('Control')
  const z1 = await at(4 * BAR, 1)
  check('Ctrl and the wheel zoom at the mouse', Math.abs(z1.x - z0.x) < 1.5 && z1.v.ppt > z0.v.ppt, `${z0.x.toFixed(1)} to ${z1.x.toFixed(1)}`)

  // A right click on the ruler opens its menu, and the menu stays until something is chosen: a part gets its name.
  const r0 = await at(8 * BAR + 40, 0)
  const ruler = { x: r0.x, y: (await t.box('canvas[data-view="song"]')).y + 12 }
  await page.mouse.click(ruler.x, ruler.y, { button: 'right' })
  await sleep(200)
  const item = page.locator('.menu .menu-item').first()
  check('a right click on the ruler opens a menu that stays', await item.count() === 1)
  if (await item.count()) {
    await item.click()
    await page.keyboard.type('Chorus')
    await page.keyboard.press('Enter')
    await sleep(100)
  }
  check('the part that starts there has its name', (await project()).markers.some(m => m.name === 'Chorus' && m.at === 8 * BAR), JSON.stringify((await project()).markers))
}
