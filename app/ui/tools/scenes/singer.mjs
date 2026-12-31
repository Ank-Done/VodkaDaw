// The sung voice: without the singing program the view says what is missing and asks before it downloads; with
// it, a line gets notes from a pattern, words by syllable, is sung into the song, sung again, and undone.
import { PPQ } from './_help.mjs'

const BAR = 4 * PPQ
export default async t => {
  const { page, shot, sleep, project, doc, check, setUi, box, drag } = t
  const line = async () => (await project()).sung?.[0]
  await setUi({ split: 1, panes: ['singer', 'steps'], inspector: false })
  await sleep(300)
  await shot('1-missing')
  const said = await page.locator('.sing-setup p').innerText()
  check('the view says in two sentences what is missing', said.split(/[.:;] /).length <= 4 && /OpenUtau/.test(said), said)
  check('nothing can be sung yet, and nothing was asked of the network', (await page.locator('.sing-go').count()) === 0)

  // The question before a download names size, source and terms; "Not now" leaves everything as it was
  await page.locator('.sing-setup .btn.main').click(); await sleep(150)
  await shot('2-before-download')
  const asked = await page.locator('.sing-ask').innerText()
  check('the question names the size, the source and the terms of the voice', /622 MB/.test(asked) && /github\.com\/chiakich/.test(asked) && /chiaki\.ch/.test(asked) && /Vocal: CHiAKi/.test(asked), asked.slice(0, 80))
  await page.locator('.sing-ask .btn').nth(1).click(); await sleep(100)
  check('"Not now" downloads nothing', (await page.locator('.sing-fetch').count()) === 0 && !(await page.evaluate(() => window.__vodkadawSinger.found)))
  // A download that is stopped leaves the program missing
  await page.locator('.sing-setup .btn.main').click(); await page.locator('.sing-ask .btn.main').click(); await sleep(500)
  await shot('3-downloading')
  await page.locator('.sing-fetch .btn').click(); await sleep(400)
  check('a stopped download leaves the program missing', !(await page.evaluate(() => window.__vodkadawSinger.found)) && (await page.locator('.sing-fetch').count()) === 0)
  // Let it finish this time
  await page.locator('.sing-setup .btn.main').click(); await page.locator('.sing-ask .btn.main').click(); await sleep(3200)
  check('after the download the banner is gone', (await page.locator('.sing-setup').count()) === 0)

  // A melody in the first pattern, an octave below the voice, to take the notes from
  await page.evaluate(PPQ => {
    const d = window.__vodkadaw.doc, p = d.getState().project
    const ch = p.channels[0].id
    const tune = [48, 50, 52, 55, 57, 55, 52, 50].map((n, i) => ({ t: i * PPQ, d: PPQ, n, v: 0.8 }))
    d.setState({ project: { ...p, bpm: 100, patterns: p.patterns.map((x, i) => (i ? x : { ...x, len: 8 * PPQ, parts: { ...x.parts, [String(ch)]: tune } })) } })
  }, PPQ)
  await page.locator('.empty .btn.main').click(); await sleep(150)
  check('a new line is there', (await line())?.notes.length === 0)
  await page.locator('.pane-bar .btn', { hasText: /Notes from a pattern|Notas de un patrón/ }).click(); await sleep(150)
  await page.locator('.menu .menu-item').first().hover(); await sleep(200)
  await page.locator('.menu').nth(1).locator('.menu-item').first().click(); await sleep(250)
  check('eight notes came from the pattern, in the voice\'s range', (await line()).notes.length === 8 && (await line()).notes[0].n >= 48, JSON.stringify((await line()).notes.map(n => n.n)))

  await page.locator('.pane-bar .btn', { hasText: /Spanish \(Latin America\)|Español \(Latinoamérica\)/ }).click(); await sleep(150)
  const langs = await page.locator('.menu .menu-item').allInnerTexts()
  check('Spanish of Latin America is the language of a new line, and Spain is offered beside it', langs.length === 4 && /Spain|España/.test(langs[1]), langs.join(' | '))
  await page.keyboard.press('Escape'); await sleep(100)
  // Words: typed once, spread by syllable
  await page.locator('.sing-text').fill('canta conmigo esta canción')
  await sleep(100)
  await page.locator('.sing-put .btn').click(); await sleep(150)
  const words = (await line()).notes.map(n => n.w)
  check('the words went on the notes by syllable', words.join(' ') === 'can- ta con- mi- go es- ta can-', words.join(' '))
  check('the count warns that a syllable is left over', (await page.locator('.sing-put .warn').count()) === 1)
  // One more note for the last syllable: a click in the roll right after the last note, then its word typed on the note
  const last = await box('.sing-note >> nth=7')
  await page.mouse.click(last.x + last.width + 20, last.y + 7); await sleep(150)
  check('a click puts a ninth note after the others', (await line()).notes.length === 9, JSON.stringify((await line()).notes.at(-1)))
  await page.mouse.dblclick(last.x + last.width + 20, last.y + 7); await sleep(150)
  await page.keyboard.type('ción'); await page.keyboard.press('Enter'); await sleep(150)
  check('its word is typed on the note itself', (await line()).notes[8].w === 'ción')
  // The fifth note held over the sixth: the hold sign, typed on the note; Space walks on
  const sixth = await box('.sing-note >> nth=5')
  await page.mouse.dblclick(sixth.x + 8, sixth.y + 7); await sleep(120)
  await page.keyboard.type('-'); await page.keyboard.press('Space'); await sleep(120)
  check('a hold is typed as a hyphen, and Space goes to the next note', (await line()).notes[5].w === '-' && (await page.locator('.sing-word').count()) === 1)
  await page.keyboard.press('Escape'); await sleep(100)
  // Drag the last note two rows up and make it longer
  const ninth = await box('.sing-note >> nth=8')
  await drag(ninth.x + 10, ninth.y + 7, ninth.x + 10, ninth.y + 7 - 30)
  await drag(ninth.x + ninth.width - 2, ninth.y - 23, ninth.x + ninth.width + 84, ninth.y - 23)
  const n9 = (await line()).notes[8]
  check('a drag moves a note up, a drag on its end makes it longer', n9.n === (await line()).notes[7].n + 2 && n9.d === 2 * PPQ, JSON.stringify(n9))
  await page.locator('.sing-slider input').nth(2).fill('40'); await sleep(100)
  check('vibrato is kept with the line', (await line()).vibrato === 0.4)
  await page.mouse.move(700, 300); await sleep(250)
  await shot('4-written')

  // Sing: progress and a stop button while it runs, then a clip in the song where the line starts
  await page.locator('.sing-go').click(); await sleep(350)
  await shot('5-singing')
  check('while it sings there is a stop button', (await page.locator('.sing-run').count()) === 1)
  await sleep(1400)
  let p = await project()
  const clip = p.playlist.clips.find(c => c.id === p.sung[0].clip)
  const job = await page.evaluate(() => window.__vodkadawSinger.sung.at(-1))
  check('the program got the notes with their words, the language and the tempo', job.notes.length === 9 && job.lang === 'es' && job.bpm === 100 && job.vibrato === 0.4, JSON.stringify(job.notes.map(n => n.w)))
  check('the sound is a clip of the song at the line\'s start', clip?.what.kind === 'audio' && clip.at + clip.from === p.sung[0].at + BAR - (BAR - clip.from) && p.samples.some(s => s.id === clip.what.sample), JSON.stringify(clip))
  const first = clip.what.sample
  // Change a word and sing again: the same clip, a new sound
  await page.locator('.sing-text').fill('canta conmigo esta mañana -'); await page.locator('.sing-put .btn').click(); await sleep(100)
  await page.locator('.sing-go').click(); await sleep(1800)
  p = await project()
  const again = p.playlist.clips.filter(c => c.what.kind === 'audio')
  check('singing again replaces the take in its place', again.length === 1 && again[0].id === clip.id && again[0].what.sample !== first && !p.samples.some(s => s.id === first), JSON.stringify(again.map(c => c.what.sample)))
  // The tempo changes after the take: the line says that its clip no longer fits, and offers to sing again
  check('a fresh take says nothing about the tempo', (await page.locator('.sing-stale').count()) === 0)
  await page.evaluate(() => { const d = window.__vodkadaw.doc, s = d.getState(); d.setState({ project: { ...s.project, bpm: 90 } }) }); await sleep(200)
  await shot('5b-tempo-changed')
  check('after a tempo change the line says so and offers to sing again', /100.*90/.test(await page.locator('.sing-stale p').innerText()))
  await page.locator('.sing-stale .btn').click(); await sleep(1800)
  p = await project()
  check('sung again at the new tempo, the notice is gone', (await page.locator('.sing-stale').count()) === 0 && p.sung[0].sungBpm === 90 && p.playlist.clips.filter(c => c.what.kind === 'audio').length === 1)
  // Back to where the scene was: that take undone, the tempo as before
  await page.keyboard.press('Control+z'); await sleep(100)
  await page.evaluate(() => { const d = window.__vodkadaw.doc, s = d.getState(); d.setState({ project: { ...s.project, bpm: 100 } }) }); await sleep(150)
  await setUi({ split: 0.55, panes: ['singer', 'song'] }); await sleep(400)
  await shot('6-in-the-song')
  // The credit of the voice can be found and read
  await setUi({ split: 1 }); await sleep(200)
  const credit = await page.locator('.sing-credit .sing-copy').innerText()
  await page.locator('.sing-credit .btn.quiet').click(); await sleep(150)
  check('the credit the voice asks for is on screen, with its terms', credit === 'Vocal: CHiAKi (DiffSinger)' && /chiaki\.ch/.test(await page.locator('.sing-terms').innerText()), credit)
  await page.locator('.sing-side').evaluate(el => el.scrollTo(0, el.scrollHeight)); await sleep(150)
  await shot('7-credit')
  // Undo walks back: the second take, the words, and at last the first take is gone from the song
  const d = await doc()
  check('each change is a step of undo with a name', d.past.length >= 10 && d.past.at(-1) !== d.past.at(-2), d.past.slice(-4).join(', '))
  await page.keyboard.press('Control+z'); await sleep(80)
  p = await project()
  check('undo gives the first take back', p.playlist.clips.find(c => c.id === clip.id)?.what.sample === first && p.samples.some(s => s.id === first))
  for (let k = 0; k < 3; k++) { await page.keyboard.press('Control+z'); await sleep(80) }
  p = await project()
  check('and further back the song has no sung clip', !p.playlist.clips.some(c => c.what.kind === 'audio') && p.sung[0].clip === undefined, JSON.stringify(p.sung[0].clip))
}
