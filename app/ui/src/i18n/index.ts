// Two languages, every word, one file each. English is the list of keys; Spanish must have exactly the same ones,
// and the compiler says so when one is missing.
import { useCallback } from 'react'
import type { Lang } from '../catalog'
import { useUi } from '../store/ui'
import { en } from './en'
import { es } from './es'

export type Key = keyof typeof en
const words: Record<Lang, Record<Key, string>> = { en, es }
export type Vars = Record<string, string | number>

/**
 * The words for a key. `{name}` in them is replaced by the value of that name. Words that count something are
 * written twice, "one | many", and the first number among the values decides: "1 bar", "2 bars".
 */
export function tr(lang: Lang, key: Key, vars?: Vars): string {
  let text: string = words[lang][key]
  const cut = text.indexOf(' | ')
  if (cut >= 0) {
    const count = vars && Object.values(vars).find(v => typeof v === 'number')
    text = count === 1 ? text.slice(0, cut) : text.slice(cut + 3)
  }
  return vars ? text.replace(/\{(\w+)\}/g, (all, name: string) => (name in vars ? String(vars[name]) : all)) : text
}
/** For code outside React: the words in the language that is chosen now. */
export const t = (key: Key, vars?: Vars): string => tr(useUi.getState().lang, key, vars)
export type T = (key: Key, vars?: Vars) => string
/** For components: they draw again when the language changes. */
export function useT(): T {
  const lang = useUi(s => s.lang)
  return useCallback((key, vars) => tr(lang, key, vars), [lang])
}
