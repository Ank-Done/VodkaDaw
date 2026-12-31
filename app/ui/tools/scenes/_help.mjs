// What the scenes share: where a step, a note or a bar is on screen, worked out the way the views do it.
export const STEP = 240, PPQ = 960

/** The middle of a cell of the step grid. Rows and steps count from 0. */
export async function stepXY({ box, page }, row, step) {
  const b = await box('canvas.steps-grid')
  const g = await page.evaluate(() => JSON.parse(document.querySelector('canvas.steps-grid').dataset.grid))
  const x = step * (g.cell + g.gap) + Math.floor(step / 4) * g.beatGap + Math.floor(step / g.stepsPerBar) * g.barGap
  return { x: b.x + x + g.cell / 2, y: b.y + row * g.rowH + g.rowH / 2 }
}
/** A place in the piano roll: a tick and a note give the middle of that row at that time. */
export async function pianoXY({ box, page }, tick, note) {
  const b = await box('canvas[data-view="piano"]')
  const v = await page.evaluate(() => window.__vodkadaw.piano.get())
  return { x: b.x + 56 + (tick - v.x0) * v.ppt, y: b.y + 22 + (v.top - note) * v.rowH + v.rowH / 2, b, v }
}
/** A place in the song view: a tick and a lane. `dy` moves down inside the lane (the title of a clip is its top 13 px). */
export async function songXY({ box, page }, tick, lane, dy = 28) {
  const b = await box('canvas[data-view="song"]')
  const v = await page.evaluate(() => window.__vodkadaw.song.get())
  // The line of a knob has a lane of another height: `tall` lists those lanes with their heights.
  const extra = (v.tall ?? []).reduce((sum, [l, h]) => (l < lane ? sum + h - v.laneH : sum), 0)
  return { x: b.x + 124 + (tick - v.x0) * v.ppt, y: b.y + 26 + lane * v.laneH + extra - v.y0 + dy, b, v }
}
export const notesOf = (project, pattern, channel) => project.patterns.find(p => p.id === pattern)?.parts[String(channel)] ?? []
export const stepsOf = (project, pattern, channel) => notesOf(project, pattern, channel).map(n => n.t / STEP)
