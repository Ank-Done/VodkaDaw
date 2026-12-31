import { describe, expect, it } from 'vitest'
import { english, japanese, spanish, spread, syllables, typed } from './words'

describe('words on notes', () => {
  it('splits Spanish words where a singer would', () => {
    const split = (text: string) => text.split(' ').map(w => spanish(w).join('-')).join(' ')
    expect(split('canta conmigo esta canción la luna nos mira hoy')).toBe('can-ta con-mi-go es-ta can-ción la lu-na nos mi-ra hoy')
    // Pairs that start a syllable together, and letters that are one sound.
    expect(split('plato libro mucho calle perro extraño')).toBe('pla-to li-bro mu-cho ca-lle pe-rro ex-tra-ño')
    // Two strong vowels are two syllables, one with a weak one is not; an accent on the weak one parts them.
    expect(split('poeta aire cielo día país ciudad')).toBe('po-e-ta ai-re cie-lo dí-a pa-ís ciu-dad')
    // The silent u of "que" and "gui", and "y" as the vowel it is at the end of a word.
    expect(split('quiero guitarra yo voy muy instante')).toBe('quie-ro gui-ta-rra yo voy muy ins-tan-te')
  })

  it('keeps the silent u of que, qui, gue and gui with its consonant inside a word', () => {
    const split = (text: string) => text.split(' ').map(w => spanish(w).join('-')).join(' ')
    expect(split('aquí porque pequeño siguiente juguete alguien parque inquieto seguir')).toBe('a-quí por-que pe-que-ño si-guien-te ju-gue-te al-guien par-que in-quie-to se-guir')
    // Where the u is heard it is a vowel as before.
    expect(split('pingüino agua cuando')).toBe('pin-güi-no a-gua cuan-do')
  })

  it('reads letters with accents the same however the text wrote them', () => {
    // Text pasted from some programs writes "ñ" as "n" and a sign after it: it is the same word.
    const apart = 'año canción día'.normalize('NFD')
    expect(apart).not.toBe('año canción día')
    expect(syllables(apart, 'es')).toEqual(['a-', 'ño', 'can-', 'ción', 'dí-', 'a'])
    expect(typed('  ' + 'niño'.normalize('NFD') + ' ')).toBe('niño')
    expect(typed('x'.repeat(50))).toHaveLength(40)
  })

  it('guesses English syllables from the spelling', () => {
    const split = (text: string) => text.split(' ').map(w => english(w).join('-')).join(' ')
    expect(split('sing with me tonight the stars are shining bright never say goodbye')).toBe('sing with me to-night the stars are shi-ning bright ne-ver say good-bye')
    expect(split('time loved wanted little yellow type beyond')).toBe('time loved wan-ted lit-tle yel-low type be-yond')
  })

  it('takes Japanese one kana a note', () => {
    expect(japanese('そらにうたを')).toEqual(['そ', 'ら', 'に', 'う', 'た', 'を'])
    expect(japanese('きょうはずっとラーメン')).toEqual(['きょ', 'う', 'は', 'ず', 'っと', 'ラ', '-', 'メ', 'ン'])
  })

  it('marks where a word goes on, keeps holds and the person\'s own splits, and drops the signs around words', () => {
    expect(syllables('¡Canta, conmigo! - hoy', 'es')).toEqual(['Can-', 'ta', 'con-', 'mi-', 'go', '-', 'hoy'])
    expect(syllables('fire fi-re', 'en')).toEqual(['fire', 'fi-', 're'])
    expect(syllables('そら ー sora', 'ja')).toEqual(['そ', 'ら', '-', 'sora'])
    expect(syllables('  \n ', 'es')).toEqual([])
  })

  it('puts one syllable on each note and empties the notes that are left over', () => {
    const notes = [0, 1, 2, 3].map(i => ({ t: i * 960, d: 960, n: 60, w: 'x' }))
    expect(spread(notes, 'luna llena', 'es').map(n => n.w)).toEqual(['lu-', 'na', 'lle-', 'na'])
    expect(spread(notes, 'sol', 'es-ES').map(n => n.w)).toEqual(['sol', '', '', ''])
  })
})
