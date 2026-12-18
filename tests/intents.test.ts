import { expect, onTestFinished, test } from 'vitest'
import { Editor } from '../src/core/edit'
import { writeSource } from '../src/notation'
import { createNotationCommands } from '../src/headless/commands/notationCommands'

function open(source: string) {
  const e = new Editor(source)
  onTestFinished(() => e.dispose())
  return e
}

test('替换整节休止、填空、编辑和弦和两种删除逐步撤销', () => {
  const e = open('[nota time=3/4] _ | !barRest')
  const original = e.score.snapshot.score
  e.select(1)
  e.letter('C')
  expect(writeSource(e.score)).toBe('[nota time=3/4] _ | C4/2.')
  e.select(0)
  e.rhythm('eighth', false)
  e.letter('E')
  e.toggleChord()
  e.write({ step: 'G', octave: 4, alter: 0 })
  const chord = e.score.snapshot.score
  const stale = e.note!.pitches[0].id
  e.select(0, false, stale)
  e.remove()
  expect(writeSource(e.score)).toBe('[nota time=3/4] G4/8 | C4/2.')
  expect(e.apply({ type: 'erase', events: e.eventIds, note: stale, mode: 'rest' })).toBe(false)
  e.undo()
  expect(e.score.snapshot.score).toEqual(chord)
  e.select(0)
  e.remove()
  expect(writeSource(e.score)).toBe('[nota time=3/4] R/8 | C4/2.')
  e.remove('remove')
  expect(e.note).toBeUndefined()
  expect(e.state.measure).toBe(e.score.timeline.bars[0].id)
  for (let i = 0; i < 5; i++) e.undo()
  expect(e.score.snapshot.score).toEqual(original)
  expect(e.canUndo).toBe(false)
})

test('嵌套连音余量与预览、实际吸收一致，选择和查询不写历史', () => {
  for (const tail of ['F4/16', 'F4/8', '| F4/16']) {
    const e = open('!tuplet(3,2,unit=8){!triplet{C4/16 D4/16 E4/16} G4/8.} ' + tail)
    const commands = createNotationCommands(() => e, () => e)
    e.select(3)
    const draft = e.session.draft()
    const g = commands.getTuplets().existing!
    expect(g.remaining).toEqual({ num: 1, den: 16 })
    expect(g.canExtend).toBe(tail === 'F4/16')
    const cmd = { type: 'editTuplet', events: e.eventIds, action: { kind: 'extend', group: g.id } }
    expect(!e.session.command_reason(JSON.stringify(cmd))).toBe(g.canExtend)
    expect(e.session.draft()).toBe(draft)
    expect(e.canUndo).toBe(false)
    expect(commands.setTuplet(3, 2, 'extend')).toBe(g.canExtend)
    if (g.canExtend) {
      expect(commands.getTuplets().existing!.remaining.num).toBe(0)
      e.undo()
    } else {
      expect(e.apply(cmd)).toBe(false)
    }
    expect(e.session.draft()).toBe(draft)
  }
})
