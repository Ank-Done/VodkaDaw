import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'

// The engine reads what the page writes. Nothing checks that when the program is built, so this does: the fields
// of a sound clip are read from both sources and compared, with which of them may be left out.

/** `name` or `name?` for each field of the sound clip in the engine (`ClipWhat::Audio`), in the file's spelling. */
function engineFields(): string[] {
  const rust = readFileSync('../../engine/src/model.rs', 'utf8')
  const from = rust.indexOf('Audio {', rust.indexOf('pub enum ClipWhat'))
  const body = rust.slice(from + 'Audio {'.length, rust.indexOf('\n    },', from))
  const fields: string[] = []
  let optional = false
  for (const line of body.split('\n').map(l => l.trim())) {
    if (line.startsWith('#[serde(') && line.includes('default')) optional = true
    const m = /^([a-z_]+): /.exec(line)
    if (!m) continue
    const camel = m[1]!.replace(/_([a-z])/g, (_, c: string) => c.toUpperCase())
    fields.push(camel + (optional ? '?' : ''))
    optional = false
  }
  return fields.sort()
}

/** The same for the page's own type. */
function pageFields(): string[] {
  const ts = readFileSync('src/model.ts', 'utf8')
  const m = /\| \{ kind: 'audio'; ([^}]*) \}/.exec(ts)
  return (m?.[1] ?? '').split(';').map(f => f.trim().split(':')[0]!.trim()).filter(Boolean).sort()
}

describe('a sound clip', () => {
  it('has the same fields in the engine and in the page, and the same ones may be left out', () => {
    expect(engineFields()).toEqual(pageFields())
    expect(pageFields()).toEqual(['fadeIn', 'fadeOut', 'fit?', 'gainDb', 'sample', 'semitones?', 'strip', 'tune?'])
  })
})
