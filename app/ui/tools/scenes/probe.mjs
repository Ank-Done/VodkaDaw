// Asks the page what it really shows, when a picture raises a question.
export default async ({ page }) => {
  const r = await page.evaluate(() => [...document.querySelectorAll('.btn.on')].map(b => { const s = getComputedStyle(b); return [b.className, b.textContent, s.color, s.backgroundColor, s.fontSize, s.opacity, s.width, s.overflow] }))
  console.log(JSON.stringify(r))
  const v = await page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('--bg0') + '|' + getComputedStyle(document.documentElement).getPropertyValue('--text'))
  console.log(v)
}
