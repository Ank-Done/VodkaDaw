// Studio programs write a track for each channel and only its name, no number of an instrument. The name mostly says
// enough: "Kick 3", "Bajo", "Synth Lead". First match wins, so what is said more exactly stands higher.

const DRUM: readonly (readonly [RegExp, string])[] = [
  [/\bkick|\bkik\b|bombo|\bbd\b|bass ?drum/, 'drum.kick'],
  [/open.?(hi)?.?hat|open.?hh|\boh\b|hat.?open|(contratiempo|hat).*abiert|abiert.*(contratiempo|hat)/, 'drum.open-hat'],
  [/hat\b|hats\b|hihat|\bhh\b|\bch\b|contratiempo|charles/, 'drum.closed-hat'],
  [/snare|tarola|redoblante|\bcaja\b(?! de musica)|\bsd\b/, 'drum.snare'],
  [/clap|palmada|\bsnap/, 'drum.clap'],
  [/crash|platillo|cymbal/, 'drum.crash'],
  [/\bride\b/, 'kit.techno.ride'],
  [/\btoms?\b/, 'drum.tom'],
  [/\brim|sidestick|\baro\b/, 'drum.rim'],
  [/cowbell|cencerro/, 'drum.cencerro'],
  [/shaker|maraca|tambourine|pandereta/, 'kit.house.shaker'],
  [/guiro/, 'drum.guiro'],
  [/conga|bongo/, 'kit.latin.conga-alta'],
  [/\bclaves?\b/, 'kit.latin.clave'],
  [/timbal/, 'kit.latin.timbal'],
  [/\bperc/, 'kit.latin.conga-alta'],
]
const PITCHED: readonly (readonly [RegExp, string])[] = [
  [/808/, 'bass.808-largo'],
  [/reese/, 'bass.reese'],
  [/acid|303/, 'bass.acido'],
  [/\bsub\b/, 'bass.sub'],
  [/bass|\bbajo/, 'bass.redondo'],
  [/music ?box|caja de musica/, 'bell.caja-de-musica'],
  [/marimba/, 'bell.marimba'],
  [/vibra|\bvibes?\b/, 'bell.vibrafono'],
  [/kalimba/, 'bell.kalimba'],
  [/glock|xylo|xilo/, 'bell.glockenspiel'],
  [/bell|campan|chime/, 'bell.campana'],
  [/organ|hammond/, 'organ.jazz'],
  [/rhodes|e\.? ?piano|electric piano|piano electrico|\bep\b/, 'keys.piano-electrico'],
  [/piano|\bkeys?\b|teclas|teclado|clav/, 'keys.piano-sintetico'],
  [/pizz/, 'strings.pizzicato'],
  [/string|cuerdas|viol|cell?o\b|chelo/, 'strings.conjunto'],
  [/choir|coro|\bvox\b|voice|vocal|\bvo[zc]/, 'choir.ah'],
  [/brass|trumpet|trompeta|\bhorns?\b|trombon|metales|\bsax/, 'brass.seccion'],
  [/flute|flauta|whistle|silbido/, 'lead.flauta'],
  [/harp\b|\barpa/, 'pluck.arpa'],
  [/guitar|\bgtr\b/, 'pluck.nailon'],
  [/pluck|\barp/, 'pluck.corto'],
  [/\bpads?\b|atmo|ambien|colchon/, 'pad.calido'],
  [/stab/, 'stab.acorde'],
  [/chip|8.?bit/, 'lead.chip'],
  [/lead|melod|\bsolo\b|hook|theme|tema/, 'lead.sierra'],
  [/chord|acorde|armon|harmon/, 'pad.calido'],
  [/riser|uplift|subida/, 'fx.subida-de-ruido'],
  [/impact|boom/, 'fx.impacto'],
]
const KIT = /drum|bateria|\bkit\b|percu|\bbeat\b/

const plain = (name: string): string => name.normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/_/g, ' ').toLowerCase()

export type Named = { is: 'drum' | 'pitched'; preset: string } | { is: 'kit' } | null
/** What a track is, by its name. `kit`: many drums on one track, each on the key where all programs have it. */
export function byName(name: string, keys: number): Named {
  const text = plain(name)
  if (keys >= 3 && KIT.test(text)) return { is: 'kit' }
  const drum = DRUM.find(([like]) => like.test(text))
  if (drum) return { is: 'drum', preset: drum[1] }
  const pitched = PITCHED.find(([like]) => like.test(text))
  return pitched ? { is: 'pitched', preset: pitched[1] } : null
}
export const NAMED_SOUNDS: readonly string[] = [...new Set([...DRUM, ...PITCHED].map(x => x[1]))]
