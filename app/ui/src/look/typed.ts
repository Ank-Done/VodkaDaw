// What a person typed into a field for a number.

/**
 * The number that was typed, held between `min` and `max`, or null when it is none. A comma counts as the point
 * and a typeset minus as a minus. A field that goes below zero takes zero and negative numbers; one that does not
 * (a tempo) refuses them, so a slip of the hand does not set the lowest value. Nothing typed changes nothing.
 */
export function typedNumber(text: string, min: number, max: number): number | null {
  const plain = text.trim().replace(',', '.').replace(/^[\u2212\u2013]/, '-')
  if (plain === '') return null
  const v = Number(plain)
  if (!Number.isFinite(v) || (v <= 0 && min > 0)) return null
  return Math.min(max, Math.max(min, v))
}
