// Ten minutes as somebody who knows another studio and tries its habits: open, change the beat, new pattern, bass,
// chords, arrange 32 bars, mix, an effect, automation of the filter, save, export. Every step that needs a second
// try is a place where a person has to look for something; those are printed as "SEARCH".
import { PPQ, STEP, notesOf, pianoXY, songXY, stepXY } from './_help.mjs'

const BAR = 4 * PPQ
export default async t => {
  const { page, shot, sleep, project, ui, doc, check, calls, drag } = t
  const searched = []
  const search = what => { searched.push(what); console.log(`SEARCH ${what}`) }

  // 1. The beat: one more kick before the third beat, the tempo typed.
  let c = await stepXY(t, 0, 7)
  await page.mouse.click(c.x, c.y)
  check('a kick is added to the beat', notesOf(await project(), 1, 1).some(n => n.t === 7 * STEP))
  const tempo = await t.box('.top .numdrag')
  await page.mouse.dblclick(tempo.x + 20, tempo.y + 12)
  await page.keyboard.press('Control+a'); await page.keyboard.type('104'); await page.keyboard.press('Enter')
  if ((await project()).bpm !== 104) { search('typing the tempo: a double click on the number does not open it for typing') }
  check('the tempo is typed', (await project()).bpm === 104, String((await project()).bpm))

  // 2. A new pattern for a second bass line. F7 opens the piano roll for the channel in hand.
  await page.locator('.step-row:nth-child(5) .name').click()
  await page.keyboard.press('Control+p')
  await page.keyboard.press('F7')
  await sleep(250)
  let u = await ui()
  const pat = u.pattern
  check('new pattern, bass in hand, piano roll in front', pat === 3 && u.channel === 5 && u.panes[u.active] === 'piano', JSON.stringify([pat, u.channel, u.panes, u.active]))
  for (const [tick, n] of [[0, 45], [3 * STEP, 45], [6 * STEP, 48], [8 * STEP, 43], [12 * STEP, 40], [14 * STEP, 43]]) {
    const p = await pianoXY(t, tick + 20, n)
    if (p.y < p.b.y + 24 || p.y > p.b.y + p.b.height - 90) { search(`note ${n} is outside the piano roll as it opens`); continue }
    await page.mouse.click(p.x, p.y)
  }
  check('a bass line of six notes', notesOf(await project(), pat, 5).length === 6, String(notesOf(await project(), pat, 5).length))

  // 3. Chords on the keys, in the same pattern: pick the channel in the piano roll's own list, triads of the key.
  await page.locator('.pane.active .pane-bar').getByRole('button', { name: /Bass/ }).click()
  await page.getByRole('menuitem', { name: 'Keys', exact: true }).click()
  await page.getByRole('button', { name: 'Chord', exact: true }).click()
  await shot('1-chord-menu')
  const triad = page.getByRole('menuitem', { name: /Triad of the key/ })
  if (await triad.count()) await triad.click(); else { search('a chord that follows the key'); await page.keyboard.press('Escape') }
  // As in the studio this person knows, a drag right after drawing moves the new note; its length is pulled at its end.
  for (const [tick, n] of [[0, 57], [8 * STEP, 55]]) {
    const p = await pianoXY(t, tick + 20, n)
    await page.mouse.click(p.x, p.y)
    const len = notesOf(await project(), pat, 6).find(x => x.t === tick && x.n === n)?.d ?? STEP
    const e0 = await pianoXY(t, tick + len, n), e1 = await pianoXY(t, tick + 7 * STEP, n)
    await drag(e0.x - 3, e0.y, e1.x - 3, e1.y)
  }
  const chords = notesOf(await project(), pat, 6)
  check('two chords of the key, made long by their ends', chords.length === 6 && chords.every(n => n.d >= 6 * STEP), chords.map(n => `${n.n}:${n.d / STEP}`).join(' '))
  await shot('2-pattern')

  // 4. Arrange 32 bars: F5, paint the new pattern along a free lane with the button held.
  await page.keyboard.press('F5')
  await sleep(250)
  let a = await songXY(t, 8 * BAR + 100, 2), b = await songXY(t, 15 * BAR + 100, 2)
  await drag(a.x, a.y, b.x, b.y, { steps: 16 })
  let clips = (await project()).playlist.clips.filter(x => x.lane === 2)
  check('holding the button paints the pattern bar after bar', clips.length === 8 && clips.every(x => x.what.pattern === pat), `${clips.length} clips`)
  // All of it once more: Ctrl+A, Ctrl+B.
  await page.keyboard.press('Control+a'); await page.keyboard.press('Control+b')
  const p2 = await project()
  const end = Math.max(...p2.playlist.clips.map(x => x.at + x.len))
  check('Ctrl+A and Ctrl+B double the song to 32 bars', end === 32 * BAR, `${end / BAR} bars`)
  await page.keyboard.press('Escape')
  await shot('3-arranged')

  // 5. Mix: F9, the bass a little down, a compressor on the drums.
  await page.keyboard.press('F9')
  await sleep(250)
  const cap = await t.box('.strip:nth-child(3) .fader .cap')
  await drag(cap.x + 8, cap.y + 6, cap.x + 8, cap.y + 26)
  await page.locator('.strip:nth-child(2) .slots .slot.add').click()
  await page.getByRole('menuitem', { name: 'Compressor', exact: true }).click()
  const mixer = (await project()).mixer
  check('fader and effect', mixer[2].volumeDb < -1 && mixer[1].slots.some(s => s.kind === 'comp'))

  // 6. Automate the filter of the bass: its knob on the right, right click, "Automate this".
  await page.keyboard.press('F6')
  await page.locator('.step-row:nth-child(5) .name').click()
  const knob = page.locator('.side.right').getByRole('slider', { name: 'Cutoff', exact: true })
  await knob.scrollIntoViewIfNeeded()
  await knob.click({ button: 'right' })
  await page.getByRole('menuitem', { name: 'Automate this' }).click()
  await sleep(300)
  u = await ui()
  let pr = await project()
  const auto = pr.playlist.clips.find(x => x.what.kind === 'automation')
  check('the filter has a line in the song, and the song is in front', pr.automations.length === 1 && !!auto && u.panes.includes('song'), JSON.stringify(auto))
  if (auto) {
    // The line is flat. Take it at bar 5 and pull up: a point is made there and goes with the hand.
    check('the line is named after the bass and wears its colour', pr.automations[0].name.startsWith('Bass'), pr.automations[0].name)
    const before = pr.automations[0].points.length
    const v0 = pr.automations[0].points[0].v
    const v = await page.evaluate(() => window.__vodkadaw.song.get())
    const base = await songXY(t, auto.at + 4 * BAR, auto.lane, 0)
    const yOf = val => base.y + 17 + (1 - val) * Math.max(4, v.laneH - 22)
    await drag(base.x, yOf(v0), base.x, yOf(1) + 1)
    pr = await project()
    const made = pr.automations[0].points.find(x => x.t === 4 * BAR)
    check('a pull on the line makes a point and takes it up', pr.automations[0].points.length === before + 1 && made?.v > v0 + 0.15, JSON.stringify(pr.automations[0].points))
    if (auto.len < 8 * BAR) search(`the automation clip is only ${auto.len / BAR} bars long, not the length of the song`)
    await shot('4-automation')
  }

  // 7. Save and export.
  await page.keyboard.press('Control+s')
  await sleep(300)
  const d = await page.evaluate(() => { const s = window.__vodkadaw.doc.getState(); return { path: s.path, dirty: s.rev !== s.savedRev } })
  check('Ctrl+S saves', !!d.path && !d.dirty && (await calls('save_project')).length === 1, JSON.stringify(d))
  await page.keyboard.press('Control+e')
  await sleep(250)
  await shot('5-export')
  await page.getByRole('button', { name: 'Export…' }).click()
  await sleep(1500)
  const ex = await calls('export')
  check('the export starts with the whole song', ex.length === 1 && ex[0].args[0].kind === 'wav24' && !ex[0].args[0].range, JSON.stringify(ex[0]?.args[0]))
  await sleep(1500)
  await shot('6-done')
  console.log(`undo history: ${(await doc()).past.join(' | ')}`)
  console.log(`${searched.length} moment(s) of searching`)
}
