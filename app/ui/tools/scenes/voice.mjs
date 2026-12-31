// Someone with a microphone: turns it on, sees the voice, records a take into the song, opens the take and tunes
// its notes by hand, then leaves the view. The stand-in's microphone is a made voice: no microphone is opened.
export default async t => {
  const { page, shot, sleep, project, doc, check, calls, drag, setUi, box } = t
  await setUi({ split: 1, panes: ['voice', 'steps'], inspector: false, browser: false })
  await sleep(300)
  check('nothing listens before the button is pressed', (await calls('voice_open')).length === 0 && (await page.locator('.mic-badge').count()) === 0)
  check('a page that starts closes a microphone an earlier page may have left open', (await calls('voice_close')).length >= 1)
  check('the screen says where takes that were not finished are kept', (await page.locator('.voice-side').innerText()).includes('kept on this computer'))
  await shot('1-off')

  // A microphone that is not there says so in a sentence, and nothing is open.
  await page.locator('.voice-field .btn').first().click(); await sleep(120)
  await page.locator('.menu .menu-item').last().click(); await sleep(120)
  await page.locator('.voice-side .btn.main').click(); await sleep(250)
  check('a microphone that is gone gives a sentence', (await page.locator('.voice-text.warn').innerText()).length > 20)
  await shot('2-gone')
  await page.locator('.voice-field .btn').first().click(); await sleep(120)
  await page.locator('.menu .menu-item').first().click(); await sleep(120)

  await page.locator('.voice-side .btn.main').click()
  await sleep(4200)
  check('the button opened the microphone, once', (await calls('voice_open')).length === 2)
  check('the screen says that the microphone is open', (await page.locator('.mic-badge').count()) === 1)
  // The sign stands in the top bar between its parts: over nothing, and nothing is pushed out of the window.
  const parts = await page.locator('header.top > *').evaluateAll(els => els.map(e => { const r = e.getBoundingClientRect(); return { name: e.className, left: r.left, right: r.right, shown: r.width > 0 } }).filter(x => x.shown))
  const over = parts.filter((a, i) => parts.some((b, j) => j > i && a.right > b.left + 0.5 && b.right > a.left + 0.5))
  const wide = await page.evaluate(() => window.innerWidth)
  check('the sign lies over nothing in the top bar', parts.some(x => x.name.includes('mic-badge')) && over.length === 0 && parts.every(x => x.left >= 0 && x.right <= wide + 0.5), JSON.stringify({ over, wide, last: parts.at(-1) }))
  await shot('3-live')

  // A take that lands late is moved earlier: a number below zero, typed.
  const correction = page.locator('.voice-side .numdrag').first()
  await correction.dblclick(); await sleep(80)
  await page.keyboard.type('-20'); await page.keyboard.press('Enter'); await sleep(120)
  check('a timing correction below zero can be typed', (await correction.innerText()).trim() === '-20', await correction.innerText())
  await correction.dblclick(); await sleep(80)
  await page.keyboard.type('0'); await page.keyboard.press('Enter'); await sleep(120)
  check('and zero too', (await page.locator('.voice-side .numdrag').first().innerText()).trim() === '0')

  await page.locator('.voice-check input').check(); await sleep(150)
  check('hearing oneself warns of howling', (await page.locator('.voice-text.warn').count()) === 1 && (await calls('voice_hear')).at(-1).args[0] === true)
  await shot('4-hear')
  await page.locator('.voice-check input').uncheck(); await sleep(100)

  const before = await project()
  await page.locator('.voice-side .btn.rec').click(); await sleep(2600)
  check('recording plays the song after the count-in', (await calls('transport')).some(c => c.args[0] && typeof c.args[0] === 'object' && 'countIn' in c.args[0]))
  await shot('5-recording')
  await page.locator('.voice-side .btn.rec').click(); await sleep(400)
  let p = await project()
  const clip = p.playlist.clips.find(c => c.what.kind === 'audio' && !before.playlist.clips.some(b => b.id === c.id))
  check('the take is a sound of the project and a clip in the song', p.samples.length === before.samples.length + 1 && !!clip, JSON.stringify(clip))
  check('one step of undo', (await doc()).past.at(-1) === 'record a take', (await doc()).past.join(' | '))

  // The take on the table
  await page.locator('.pane-bar .seg .btn').nth(1).click(); await sleep(900)
  await shot('6-editor')
  const geo = async () => JSON.parse(await page.locator('canvas[data-view="voice"]').getAttribute('data-geo'))
  const b = await box('canvas[data-view="voice"]')
  const xy = (g, seconds, midi) => ({ x: b.x + g.keysW + (seconds - g.x0) * g.pps, y: b.y + g.rulerH + (g.top + 0.5 - midi) * g.rowH })
  const tune = async () => (await project()).playlist.clips.find(c => c.id === clip.id).what.tune
  check('a recording that was only opened keeps nothing', (await tune()) === undefined)

  // The made voice sings A (57) a little flat first, then C (60), each 0.6 s long. The first block goes up two rows.
  let g = await geo()
  const first = xy(g, 0.28, 57 - 0.22)
  await drag(first.x, first.y, first.x, first.y - 2 * g.rowH)
  let notes = await tune()
  check('a block dragged up two rows is two semitones higher, on a whole note', Math.abs(notes[0].pitch - 59) < 1e-6 && Math.abs(notes[0].was - (57 - 0.22)) < 1e-3, JSON.stringify(notes[0]))
  check('the other notes are as sung', notes.slice(1).every(n => n.pitch === n.was && n.at === n.s))
  const second = xy(g, 0.88, 60.12)
  await page.mouse.dblclick(second.x, second.y); await sleep(150)
  check('a double click puts a note on the key', (await tune())[1].pitch === 60, JSON.stringify((await tune())[1]))
  // Its end, pulled to the right: longer.
  const third = xy(g, 1.2 + 0.558 - 0.004, 62.31)
  await drag(third.x, third.y, third.x + 0.1 * g.pps, third.y)
  notes = await tune()
  check('an end pulled right makes the note longer, its start stays', notes[2].len > notes[2].e - notes[2].s && notes[2].at === notes[2].s, JSON.stringify(notes[2]))
  await page.mouse.move(first.x + 3, first.y - 2 * g.rowH); await sleep(200)
  await shot('7-moved')

  // Softer, typed: six decibels down for the chosen note.
  await page.mouse.click(second.x, second.y); await sleep(150)
  const level = page.locator('.numdrag[data-hint^="Louder or softer"]')
  await level.dblclick(); await sleep(80)
  await page.keyboard.type('-6'); await page.keyboard.press('Enter'); await sleep(150)
  check('a level below zero can be typed', (await tune())[1].gainDb === -6, JSON.stringify((await tune())[1]))
  await page.keyboard.press('Control+z'); await sleep(100)

  await page.mouse.click(second.x, second.y, { button: 'right' }); await sleep(200)
  await shot('8-menu')
  await page.locator('.menu .menu-item').filter({ hasText: 'Split here' }).click(); await sleep(150)
  const count = (await tune()).length
  check('split here makes two notes of one', count === notes.length + 1)

  // Fix all, all the way
  await page.locator('.pane-bar .btn').filter({ hasText: 'Fix all' }).click(); await sleep(150)
  await shot('9-fix')
  await page.locator('.menu .menu-item').filter({ hasText: '100 %' }).click(); await sleep(200)
  notes = await tune()
  check('fix all puts every note on a whole note', notes.every(n => Math.abs(n.pitch - Math.round(n.pitch)) < 1e-6), notes.map(n => n.pitch).join(' '))
  await page.mouse.move(b.x + b.width - 40, b.y + b.height - 30); await sleep(200)
  await shot('10-fixed')
  const d = await doc()
  check('every change is a step of undo with a name', d.past.slice(-5).join(' | ') === 'move notes of the voice | put the voice on the key | length of a sung note | split a sung note | fix the voice', d.past.slice(-5).join(' | '))
  for (let k = 0; k < 5; k++) { await page.keyboard.press('Control+z'); await sleep(60) }
  check('undo gives the recording back, with nothing left behind', (await tune()) === undefined)
  for (let k = 0; k < 5; k++) { await page.keyboard.press('Control+y'); await sleep(60) }

  // The keyboard: all notes, a semitone down, then as sung.
  await page.mouse.click(b.x + b.width - 60, b.y + b.height - 40); await sleep(80)
  await page.keyboard.press('Control+a'); await page.keyboard.press('ArrowDown'); await sleep(100)
  check('arrows move the chosen notes', (await tune()).every((n, i) => Math.abs(n.pitch - (notes[i].pitch - 1)) < 1e-6))
  await page.keyboard.press('Delete'); await sleep(100)
  check('Delete gives them back as sung, the cut stays', (await tune()).length === count && (await tune()).every(n => n.pitch === n.was && n.at === n.s), JSON.stringify(await tune()))

  // From the song: the menu of a sound clip leads here.
  check('the microphone was open all the while', (await page.locator('.mic-badge').count()) === 1)
  const closed = (await calls('voice_close')).length
  await setUi({ panes: ['song', 'steps'] }); await sleep(400)
  check('leaving the view turns the microphone off', (await calls('voice_close')).length > closed && (await page.locator('.mic-badge').count()) === 0)
  await shot('11-left')
}
