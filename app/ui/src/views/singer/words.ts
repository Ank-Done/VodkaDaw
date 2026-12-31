// From words as they are typed to one syllable for each note. Spanish follows its rules of spelling, which are
// regular; English is a good guess, since its spelling is not; Japanese is one sign of kana for each note.
// The person can always decide: a hyphen inside a word splits it there, and nothing else.
import type { SungLang, SungNote } from '../../model'

/** The sign that holds the syllable before it over one more note. */
export const HOLD = '-'
/** What may be typed for it: alone between spaces. */
const HOLDS = new Set(['-', '_', '+', '~', '—', '–', 'ー'])
export const isHold = (w: string): boolean => HOLDS.has(w)

const ES_VOWEL = 'aeiouáéíóúüy'
const ES_STRONG = 'aeoáéíóú' // i and u with an accent stand alone, as in "dí-a"
/** Two consonants that start a syllable together, as in "pla-to" and "li-bro". */
const ES_PAIRS = new Set(['pr', 'pl', 'br', 'bl', 'fr', 'fl', 'tr', 'dr', 'cr', 'cl', 'gr', 'gl', 'ch', 'll', 'rr', 'kr', 'kl', 'tl'])

/** Spanish: every syllable has one vowel sound; one consonant between vowels goes with the second. */
export function spanish(word: string): string[] {
  const w = word.toLowerCase()
  // "y" is a vowel only at the end of a word ("hoy") or alone; "u" after q, and in gue/gui, is not heard.
  const vowel = (i: number): boolean => {
    const c = w[i]
    if (c === undefined || !ES_VOWEL.includes(c)) return false
    if (c === 'y') return i === w.length - 1 || !ES_VOWEL.replace('y', '').includes(w[i + 1] ?? '')
    if (c === 'u' && i > 0 && (w[i - 1] === 'q' || (w[i - 1] === 'g' && 'eiéí'.includes(w[i + 1] ?? '')))) return false
    return true
  }
  // The places where a vowel sound starts: two strong vowels are two sounds, anything with a weak one is one.
  const nuclei: [number, number][] = []
  for (let i = 0; i < w.length; i++) {
    if (!vowel(i)) continue
    const last = nuclei[nuclei.length - 1]
    if (last && last[1] === i - 1) {
      const [a, b] = [w[i - 1]!, w[i]!]
      const hiatus = (ES_STRONG.includes(a) && ES_STRONG.includes(b)) || a === b
      if (!hiatus && last[1] - last[0] < 2) { last[1] = i; continue }
    }
    nuclei.push([i, i])
  }
  if (nuclei.length < 2) return [word]
  const cuts: number[] = []
  for (let k = 0; k < nuclei.length - 1; k++) {
    const [from, to] = [nuclei[k]![1] + 1, nuclei[k + 1]![0]] // the consonants between two vowel sounds
    // A u that is not heard is one letter of its consonant: "qu" and "gu" go on together, as in "a-quí" and "al-guien".
    const last = to - 1 > from && w[to - 1] === 'u' ? to - 2 : to - 1
    if (last <= from) cuts.push(from)
    else if (ES_PAIRS.has(w.slice(last - 1, last + 1))) cuts.push(last - 1)
    else cuts.push(last)
  }
  return cuts.concat(word.length).map((end, k) => word.slice(k ? cuts[k - 1]! : 0, end))
}

const EN_VOWEL = 'aeiouy'
/** English by its spelling: groups of vowels are the syllables, a silent "e" at the end is none. A guess. */
export function english(word: string): string[] {
  const w = word.toLowerCase().replace(/[^a-z']/g, c => (c === '’' ? "'" : c))
  const groups: [number, number][] = []
  for (let i = 0; i < w.length; i++) {
    const c = w[i]!
    // "y" is a consonant at the start of a word and between two vowels ("yellow", "beyond"), a vowel elsewhere ("bye", "sky").
    const v = EN_VOWEL.includes(c) && !(c === 'y' && (i === 0 || (EN_VOWEL.includes(w[i - 1]!) && EN_VOWEL.includes(w[i + 1] ?? '-'))))
    if (!v) continue
    const last = groups[groups.length - 1]
    if (last && last[1] === i - 1) last[1] = i
    else groups.push([i, i])
  }
  // "make", "time", "loved": the last e is not heard. "table", "little": there it is.
  const last = groups[groups.length - 1]
  if (groups.length > 1 && last && last[0] === last[1]) {
    const silentE = last[0] === w.length - 1 && w.endsWith('e') && !/[^aeiou]le$/.test(w)
    const silentEd = w.endsWith('ed') && last[0] === w.length - 2 && !/[td]ed$/.test(w)
    const silentEs = w.endsWith('es') && last[0] === w.length - 2 && !/(s|x|z|ch|sh|c|g)es$/.test(w)
    if (silentE || silentEd || silentEs) groups.pop()
  }
  if (groups.length < 2) return [word]
  const cuts: number[] = []
  for (let k = 0; k < groups.length - 1; k++) {
    const [from, to] = [groups[k]![1] + 1, groups[k + 1]![0]]
    const n = to - from
    // One consonant goes on; of several the last goes on, but pairs that are one sound stay together.
    const pair = w.slice(to - 2, to)
    // "lit-tle", "ta-ble": the consonant before a last "le" goes with it.
    if (k === groups.length - 2 && n >= 2 && /[^aeiou]le$/.test(w) && to === w.length - 1) { cuts.push(to - 2); continue }
    cuts.push(n <= 1 ? from : ['ch', 'sh', 'th', 'ph', 'wh', 'ck', 'ng'].includes(pair) ? (n === 2 ? (pair === 'ck' || pair === 'ng' ? to : from) : to - 2) : to - 1)
  }
  return cuts.concat(word.length).map((end, k) => word.slice(k ? cuts[k - 1]! : 0, end))
}

const SMALL_KANA = 'ゃゅょぁぃぅぇぉゎャュョァィゥェォヮ'
/** Japanese: one kana a note. Small kana belong to the one before, a small "tsu" to the one after, "ー" holds. */
export function japanese(word: string): string[] {
  const out: string[] = []
  let stop = ''
  for (const c of word) {
    if (c === 'ー') out.push(HOLD)
    else if (c === 'っ' || c === 'ッ') stop += c
    else if (SMALL_KANA.includes(c) && out.length && out[out.length - 1] !== HOLD) out[out.length - 1] += c
    else { out.push(stop + c); stop = '' }
  }
  if (stop && out.length) out[out.length - 1] += stop
  return out.length ? out : [word]
}

/**
 * A letter with its accent as one sign. Some programs write "ñ" as "n" and a sign after it; pasted from there, the
 * accent would be taken for a sign around the word and dropped.
 */
const whole = (text: string): string => text.normalize('NFC')
/** A word as it is kept on one note. */
export const typed = (word: string): string => whole(word).trim().slice(0, 40)

/** Letters, digits and apostrophes: what is left of a word when the signs around it are gone. */
const bare = (token: string): string => token.replace(/[^\p{L}\p{N}'’-]/gu, '').replace(/^-+|-+$/g, '')

/**
 * The syllables of a text, in order, as they go on notes: "can-" and "ta" for "canta" (the hyphen at the end says
 * that the word goes on), "-" for a hold. A word the person split with hyphens ("ai-re") is taken as they split it.
 */
export function syllables(text: string, lang: SungLang): string[] {
  const out: string[] = []
  for (const token of whole(text).split(/\s+/)) {
    if (!token) continue
    if (isHold(token)) { out.push(HOLD); continue }
    const word = bare(token)
    if (!word) continue
    if (lang === 'ja' && !/^[\p{Script=Latin}'’-]+$/u.test(word)) { out.push(...japanese(word.replace(/-/g, ''))); continue }
    const own = word.split('-').filter(Boolean)
    const parts = own.length > 1 ? own : lang === 'en' ? english(word) : lang === 'ja' ? [word] : spanish(word) // both kinds of Spanish are written alike
    parts.forEach((part, i) => out.push(i < parts.length - 1 ? `${part}-` : part))
  }
  return out
}

/** Puts a text on the notes: one syllable each, in order. Notes that are left over lose their word. */
export function spread(notes: readonly SungNote[], text: string, lang: SungLang): SungNote[] {
  const parts = syllables(text, lang)
  return notes.map((n, i) => { const w = parts[i] ?? ''; return n.w === w ? n : { ...n, w } })
}

/** What the notes say, as a text that `spread` would put back the same way. */
export const textOf = (notes: readonly SungNote[]): string => notes.map(n => n.w).join(' ').replace(/- (?!-( |$))/g, '-').trim()
