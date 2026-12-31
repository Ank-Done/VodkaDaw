// A song from another program: a MIDI file comes in from the start page, from the menu and by a drop.
import { writeFileSync, mkdirSync } from 'node:fs'
import { STEP } from './_help.mjs'

// ---- a song as another program would write it: a track for each instrument, the drums on channel 10, 96 ticks a quarter ----
const Q = 96, BAR = 4 * Q, BARS = 48
const text = s => [...Buffer.from(s, 'utf8')]
const u32 = v => [v >>> 24, (v >> 16) & 255, (v >> 8) & 255, v & 255]
const long = v => (v < 128 ? [v] : [...long(v >> 7).map(x => x | 128), v & 127])
const chunk = (id, body) => [...text(id), ...u32(body.length), ...body]
function track(name, channel, program, notes, first = []) {
  const events = notes.flatMap(([t, d, n, v]) => [[t, 1, 0x90 | channel, n, v], [t + d, 0, 0x80 | channel, n, 0]]).sort((a, b) => a[0] - b[0] || a[1] - b[1])
  const body = [0, 0xff, 3, text(name).length, ...text(name), ...first, 0, 0xc0 | channel, program]
  let now = 0
  for (const [t, , ...bytes] of events) { body.push(...long(t - now), ...bytes); now = t }
  return chunk('MTrk', [...body, 0, 0xff, 0x2f, 0])
}
export function songFile(bpm = 132) {
  const us = Math.round(60e6 / bpm)
  const bars = (from, to, make) => Array.from({ length: to - from }, (_, i) => make(from + i).map(([t, ...x]) => [t + (from + i) * BAR, ...x])).flat()
  const S = Q / 4
  const drums = bars(4, BARS, b => [...[0, 4, 8, 12].map(s => [s * S, S, 36, 118]), [4 * S, S, 38, 104], [12 * S, S, 38, 110], ...[0, 2, 4, 6, 8, 10, 12].map(s => [s * S, S, 42, 70 + (s % 4) * 10]), [14 * S, S, 46, 84], ...(b % 8 === 7 ? [[13 * S, S, 45, 100], [15 * S, S, 41, 104]] : []), ...(b % 8 === 0 ? [[0, Q, 49, 96]] : [])])
  const roots = [45, 41, 36, 43]
  const bass = bars(8, BARS, b => [0, 3, 6, 8, 11, 14].map(s => [s * S, 2 * S, roots[b % 4] + (s === 14 ? 12 : 0), 100]))
  const chords = bars(0, BARS, b => [0, 3, 7].map(k => [0, BAR - 6, roots[b % 4] + 12 + (k === 3 && b % 4 !== 0 ? 4 : k), 76]))
  const lead = bars(16, 40, b => [0, 4, 6, 10, 12].map((s, i) => [s * S, 3 * S, 69 + [0, 3, 5, 7, 10][(i + b) % 5], 90 + i * 4]))
  const bells = bars(24, BARS, b => [2, 6, 10, 14].map((s, i) => [s * S, S, 81 + [0, 7, 3, 10][(i + b) % 4], 64]))
  const tracks = [
    track('Batería', 9, 0, drums, [0, 0xff, 0x51, 3, us >> 16, (us >> 8) & 255, us & 255, 0, 0xff, 0x58, 4, 4, 2, 24, 8]),
    track('Bajo', 0, 38, bass), track('Acordes', 1, 89, chords), track('Melodía', 2, 81, lead), track('Campanas', 3, 9, bells),
  ]
  return Buffer.from([...chunk('MThd', [0, 1, 0, tracks.length, 0, Q]), ...tracks.flat()])
}

export default async t => {
  const { page, shot, sleep, project, doc, ui, check, setUi } = t
  const song = { name: 'Marcha de papel.mid', mimeType: 'audio/midi', buffer: songFile() }
  const es = (await ui()).lang === 'es'
  const choose = async open => { const [chooser] = await Promise.all([page.waitForEvent('filechooser'), open()]); await chooser.setFiles(song); await sleep(500) }
  const toast = () => page.locator('.toast').innerText().catch(() => '')

  // From the start page: the song stands alone, with its own tempo and name
  await setUi({ dialog: 'start' }); await sleep(300)
  await shot('1-start')
  await choose(() => page.locator('.start .btn.big').nth(2).click())
  const p = await project()
  const u = await ui()
  check('it is a song of its own, with the name, the tempo and the length of the file', p.name === 'Marcha de papel' && p.bpm === 132 && Math.max(...p.playlist.clips.map(c => c.at + c.len)) === 48 * 3840, `${p.name}, ${p.bpm}`)
  check('each instrument has a channel with a sound of ours', p.channels.length === 10 && p.channels.every(c => c.instrument.preset), p.channels.map(c => `${c.name}: ${c.instrument.preset}`).join(' | '))
  check('each instrument has its lane, the drums on top', p.playlist.lanes.slice(0, 5).map(l => l.name).join() === `${es ? 'Batería' : 'Drums'},Bajo,Acordes,Melodía,Campanas`, p.playlist.lanes.slice(0, 6).map(l => l.name).join())
  check('clips begin where the music begins', p.playlist.clips.map(c => c.at / 3840).join() === '4,8,0,16,24', p.playlist.clips.map(c => c.at / 3840).join())
  check('the song plays, not the pattern', u.mode === 'song' && u.panes[0] === 'song')
  check('a sentence says what came', /10/.test(await toast()), await toast())
  await shot('2-song')
  mkdirSync('../../out/midi', { recursive: true })
  writeFileSync('../../out/midi/scene.json', JSON.stringify(p))

  // The beat stands in the step view as steps
  await setUi({ panes: ['steps', 'piano'], pattern: p.playlist.clips[0].what.pattern, channel: p.channels[0].id }); await sleep(400)
  const beat = p.patterns.find(x => x.id === p.playlist.clips[0].what.pattern)
  check('every drum hit is a step', Object.values(beat.parts).flat().every(n => n.d <= STEP && n.t % STEP === 0))
  await shot('3-steps')
  const lead = p.channels.find(c => c.name === 'Melodía')
  await setUi({ pattern: p.playlist.clips[3].what.pattern, channel: lead.id }); await sleep(400)
  await shot('4-piano')

  // One step of undo, and back again
  await page.keyboard.press('Control+z'); await sleep(150)
  check('one step back and nothing is left of it', (await project()).channels.length === 0 && (await project()).bpm === 120)
  await page.keyboard.press('Control+y'); await sleep(150)
  check('and forward again', (await project()).channels.length === 10)

  // From the menu into the song that is open: below what is there, at the tempo that is there
  await page.evaluate(() => { const d = window.__vodkadaw.doc, s = d.getState(); d.setState({ project: { ...s.project, bpm: 140 } }) })
  const menu = async item => { await page.locator('header.top button').first().click(); await sleep(150); await page.locator('.menu-item', { hasText: 'MIDI' }).first().hover(); await sleep(200); await page.locator('.menu').nth(1).locator('.menu-item').nth(item).click() }
  await choose(() => menu(1))
  const two = await project()
  check('into this song: five lanes more, the tempo stays', two.channels.length === 20 && two.bpm === 140 && new Set(two.playlist.clips.map(c => c.lane)).size === 10, `${two.channels.length} channels, lanes ${two.playlist.clips.map(c => c.lane).join()}`)
  check('the other tempo is said', /132/.test(await toast()) && /140/.test(await toast()), await toast())
  await setUi({ panes: ['song', 'mixer'] }); await sleep(300)
  await shot('5-into')
  await setUi({ panes: ['song', 'piano'] }); await sleep(300)

  // A drop beside the rows and lanes: a song of its own, after the question about the work that is not saved
  const drop = (name, bytes, selector) => page.evaluate(([name, bytes, selector]) => {
    const data = new DataTransfer()
    data.items.add(new File([new Uint8Array(bytes)], name))
    const el = document.querySelector(selector), b = el.getBoundingClientRect()
    el.dispatchEvent(new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: data, clientX: b.x + b.width / 2, clientY: b.y + b.height / 2 }))
  }, [name, [...bytes], selector])
  await drop('roto.mid', text('esto no es nada'), 'canvas[data-view="piano"]'); await sleep(300)
  check('a file that is none leaves the open song alone', (await project()).channels.length === 20 && !(await ui()).ask, await toast())
  await drop('Otra.MID', song.buffer, 'canvas[data-view="piano"]'); await sleep(400)
  check('it asks about the work that is not saved', await page.locator('[role=alertdialog]').isVisible())
  await shot('6-ask')
  await page.locator('[role=alertdialog] .btn').nth(1).click(); await sleep(400)
  check('then the new song stands there', (await project()).name === 'Otra' && (await project()).channels.length === 10, (await project()).name)

  // On a lane: there, from the beat under the mouse
  await drop('Encima.mid', song.buffer, 'canvas[data-view="song"]'); await sleep(400)
  const three = await project()
  check('on a lane it goes to that place', three.channels.length === 20 && three.name === 'Otra' && three.playlist.clips.slice(5).every(c => c.at > 0 && c.at % 3840 === 0), three.playlist.clips.slice(5).map(c => `${c.lane}@${c.at / 3840}`).join())
  // On the rows: into the pattern in hand
  await setUi({ panes: ['steps', 'piano'] }); await sleep(300)
  const inHand = (await ui()).pattern
  await drop('Filas.mid', song.buffer, '.steps'); await sleep(400)
  const four = await project()
  check('on the rows it goes into the pattern in hand', four.channels.length === 30 && four.patterns.length === three.patterns.length && Object.keys(four.patterns.find(x => x.id === inHand).parts).length >= 10)
  await shot('7-rows')
  check('each has its name in the list of steps back', (await doc()).past.slice(-2).every(l => /MIDI/.test(l)), (await doc()).past.slice(-3).join(', '))
}
