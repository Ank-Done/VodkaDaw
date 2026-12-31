// Finding a sound among four hundred: the shelves of the browser, the search in both languages, the menus of
// "+ Add instrument" that never run off a window 720 px high, a whole drum kit, and the list on the right side
// that stays on the shelf of the sound in hand.
export default async ({ page, shot, sleep, project, check, calls }) => {
  const left = page.locator('.side.left')
  const heads = () => left.locator('.list-head:not(.sub)')
  await sleep(300)
  await shot('1-browser')
  const names = (await heads().allTextContents()).map(x => x.replace(/\d+$/, '').trim())
  check('the shelves are few enough to see at once', names.length >= 12 && names.length <= 20, names.join(' | '))
  check('drums are sorted by kind of drum', await left.locator('.list-head.sub').count() >= 10)
  const rowsShown = await left.locator('.list-row').count()
  check('closed shelves keep the list short', rowsShown < 30, `${rowsShown} rows`)
  await left.locator('.list-head.sub', { hasText: /^(Kicks|Bombos)/ }).click()
  await sleep(100)
  const kicks = await left.locator('.list-row.deep').count()
  check('a shelf of kicks opens', kicks >= 20, `${kicks}`)
  await shot('2-kicks')
  await left.locator('.list-row.deep').nth(3).click()
  await sleep(200)
  const played = (await calls('audition')).at(-1)?.args[0]
  check('a click plays the kick', typeof played?.preset === 'string' && played.preset.startsWith('kick.'), JSON.stringify(played))

  // The search knows the shelves and the sounds in both languages, whatever language the screens are in.
  const find = left.locator('.find input')
  const found = async word => { await find.fill(word); await sleep(120); return left.locator('.list-row').count() }
  check('"bombo" finds the kicks', await found('bombo') >= 20)
  check('"kick" finds the kicks', await found('kick') >= 20)
  check('"snare" and "tarola" find the same', await found('snare') === await found('tarola') && await found('tarola') >= 18)
  check('"bajo 808" finds only the 808 basses', (n => n >= 3 && n <= 14)(await found('bajo 808')))
  await found('tom')
  await shot('3-search')
  check('nonsense finds nothing and says so', await found('zzqx') === 0 && await left.locator('.what').count() === 1)
  await shot('4-none')
  await find.fill('')

  // The menu: every list fits the window.
  const before = (await project()).channels.length
  const open = async () => { await page.locator('button:has-text("Add instrument"), button:has-text("Agregar instrumento")').first().click(); await sleep(120) }
  const fits = async what => {
    const boxes = await page.locator('.menu').evaluateAll(list => list.map(m => { const r = m.getBoundingClientRect(); return [Math.round(r.top), Math.round(r.bottom), m.scrollHeight > m.clientHeight + 1] }))
    const bad = boxes.filter(([top, bottom, scrolls]) => top < 0 || bottom > innerHeightOfPage || scrolls)
    check(`${what}: every list is inside the window`, bad.length === 0, JSON.stringify(boxes))
  }
  const innerHeightOfPage = await page.evaluate(() => window.innerHeight)
  await open()
  const top = page.locator('.menu').first().locator('.menu-item')
  check('the first list is short', await top.count() <= 20, `${await top.count()} rows`)
  await fits('add')
  await shot('5-menu')
  const labels = await top.allTextContents()
  // Walk every shelf and every shelf inside it.
  let longest = 0
  for (let i = 0; i < labels.length; i++) {
    await top.nth(i).hover()
    await sleep(140)
    if (await page.locator('.menu').count() < 2) continue
    const second = page.locator('.menu').nth(1).locator('.menu-item')
    const n = await second.count()
    longest = Math.max(longest, n)
    await fits(labels[i])
    for (let j = 0; j < n; j++) {
      await second.nth(j).hover()
      await sleep(90)
      if (await page.locator('.menu').count() > 2) {
        longest = Math.max(longest, await page.locator('.menu').nth(2).locator('.menu-item').count())
        await fits(`${labels[i]} › ${j}`)
      }
    }
  }
  check('no list is longer than 24 rows', longest <= 24, `${longest}`)
  await page.mouse.move(5, 5)
  // Drums › Kicks, for the picture.
  await top.filter({ hasText: /^(Drums|Batería y percusión)/ }).hover()
  await sleep(160)
  await page.locator('.menu').nth(1).locator('.menu-item', { hasText: /^(Kicks|Bombos)/ }).hover()
  await sleep(300)
  await shot('6-kicks-menu')
  const kickRow = page.locator('.menu').nth(2).locator('.menu-item').nth(4)
  await kickRow.hover()
  await sleep(280)
  check('resting on a kick in the menu plays it', (await calls('audition')).at(-1)?.args[0]?.preset?.startsWith('kick.'))
  await kickRow.click()
  await sleep(200)
  let p = await project()
  const kick = p.channels.at(-1)
  check('a click adds the kick', p.channels.length === before + 1 && kick.instrument.preset.startsWith('kick.'))

  // The list on the right: other kicks, whatever makes them; no snares, no pieces of other kits.
  await page.locator('.side.right .choice-row button').first().click()
  await sleep(150)
  const others = await page.locator('.menu').first().locator('.menu-item').count()
  check('the list on the right holds the kicks and only them', others >= 20 && others <= 24, `${others}`)
  await fits('the list on the right')
  await shot('7-right')
  await page.locator('.menu').first().locator('.menu-item').nth(7).click()
  await sleep(150)
  p = await project()
  check('choosing there changes the sound and stays among kicks', p.channels.at(-1).instrument.preset !== kick.instrument.preset && p.channels.at(-1).instrument.preset.startsWith('kick.'))

  // A whole kit from the menu.
  const had = p.channels.length
  await open()
  await page.locator('.menu').first().locator('.menu-item').first().hover()
  await sleep(160)
  const kits = page.locator('.menu').nth(1).locator('.menu-item')
  check('fourteen kits or more', await kits.count() >= 14, `${await kits.count()}`)
  await kits.filter({ hasText: /^(Rock kit|Batería de rock)/ }).hover()
  await sleep(200)
  await shot('8-kit-menu')
  await fits('a kit')
  await page.locator('.menu').nth(2).locator('.menu-item').first().click()
  await sleep(400)
  p = await project()
  check('the whole kit came, one row for each drum', p.channels.length >= had + 8, `${p.channels.length - had} rows`)
  await shot('9-kit-added')
}
