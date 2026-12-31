// What is folded away belongs to the song that is open, and to nothing else.
import { describe, expect, it } from 'vitest'
import { emptyProject } from '../model'
import { starterProject } from '../model/starter'
import { automate } from './actions/automation'
import { begin, during, edit, end, load, project } from './doc'
import { foldAll, foldLine, useLines } from './lines'

const withLine = () => automate(starterProject('en'), { of: 'channel', id: 1, param: 'pan' }, 'x', 0.5)

describe('folded lines', () => {
  it('stay folded through edits, gestures and undo steps of the same song', () => {
    load(withLine(), null)
    foldLine(1, true)
    begin()
    during(p => ({ ...p, bpm: p.bpm + 1 }))
    end('tempo')
    edit('name', p => ({ ...p, name: 'other' }))
    expect([...useLines.getState().folded]).toEqual([1])
  })
  it('are forgotten when another project is loaded', () => {
    load(withLine(), null)
    foldAll()
    expect(useLines.getState().folded.size).toBe(project().automations.length)
    load(emptyProject('next'), 'next.vodka')
    expect(useLines.getState().folded.size).toBe(0)
  })
})
