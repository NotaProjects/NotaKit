import { expect, onTestFinished, test } from 'vitest'
import { Editor } from '../src/core/edit'
import { parseSource, writeSource, timeline } from '../src/notation'
import { addMark } from '../src/notation/modify'
import { beatIssues } from '../src/notation/beatIssues'

function open(source: string) {
  const editor = new Editor(source)
  onTestFinished(() => editor.dispose())
  return editor
}

test('未选音时给各参与声部追加作答空，清空后可以在当前声部继续录入', () => {
  const editor = open('[nota time=2/4] !voice(a){C4/2 |]} !voice(b){G3/2}')
  const { lane, voice } = timeline(editor.score).items[1]
  editor.setLane(lane)
  editor.apply({ type: 'insertBlankMeasures' }, true)
  expect(writeSource(editor.score)).toBe('[nota time=2/4] !voice(a){C4/2 | _ |]} !voice(b){G3/2 | _}')
  expect(timeline(editor.score).items[editor.state.selected].lane).toBe(lane)
  const measure = editor.state.measure
  editor.apply({ type: 'clearMeasure', measure }, true)
  expect(editor.state.voice).toBe(voice)
  expect(beatIssues(timeline(editor.score))).toHaveLength(2)
  editor.write({ step: 'D', octave: 3, alter: 0 })
  expect(writeSource(editor.score)).toBe('[nota time=2/4] !voice(a){C4/2 | !empty |]} !voice(b){G3/2 | D3}')
})

test('作答空可直接填音，沿用当前时值并保留相邻空小节', () => {
  const editor = open('[nota time=3/4]')
  editor.rhythm('eighth', true)
  editor.apply({ type: 'insertBlankMeasures', count: 2 }, true)
  editor.select(0)
  editor.write({ step: 'E', octave: 4, alter: 0 })
  expect(writeSource(editor.score)).toBe('[nota time=3/4] E4/8. | _')
  editor.select(1)
  editor.rhythm('half', false)
  editor.input(true)
  editor.write(null)
  expect(writeSource(editor.score)).toBe('[nota time=3/4] E4/8. | R/2')
  editor.undo()
  expect(writeSource(editor.score)).toBe('[nota time=3/4] E4/8. | _')
})

test('整小节替换只影响当前声部，保留变拍和结尾，撤销恢复声部内的连线', () => {
  const s = '[nota time=2/4] !voice(a){C4 D4 | !toTime(3/4) !slur{G4 A4} G4 |]} !voice(b){E4 F4 | C4/2.}'
  const editor = open(s)
  editor.select(3)
  editor.apply(addMark(editor.score, 3, 3, 'barRest', []), true)
  expect(writeSource(editor.score)).toBe(
    '[nota time=2/4] !voice(a){C4 D4 | !toTime(3/4) !barRest |]} !voice(b){E4 F4 | C4/2.}'
  )
  expect(editor.note?.kind).toBe('barRest')
  expect(beatIssues(timeline(editor.score))).toEqual([])
  editor.undo()
  expect(writeSource(editor.score)).toBe(s)
})

test('不连续选音的力度、时值、删除和撤销均保留未选中的音', () => {
  const editor = open('C4 D4 E4 F4')
  editor.select(0)
  editor.toggle(2)
  expect(editor.linkable).toBe(false)
  editor.edit({ dynamic: 'pp' })
  expect(writeSource(editor.score)).toBe('!pp C4 D4 !pp E4 F4')
  editor.undo()
  editor.rhythm('eighth')
  expect(writeSource(editor.score)).toBe('C4/8 R/8 D4 E4/8 R/8 F4')
  editor.undo()
  editor.remove()
  expect(writeSource(editor.score)).toBe('R D4 R F4')
  editor.undo()
  editor.remove('remove')
  expect(writeSource(editor.score)).toBe('D4 F4')
  editor.undo()
  expect(editor.selection.indices).toEqual([0, 2])
})

test('整节删除按声部和当节拍号补休止，跨小节一次撤销，录入时退格移除时值', () => {
  const source = '[nota time=3/4] !voice(a){C4 D4 E4 | !toTime(2/4) F4 G4 |]} !voice(b){C3/2. | E3/2}'
  const e = open(source)
  const { items } = timeline(e.score)
  const upper = items.filter(t => t.lane === items[0].lane)
  e.pick(upper.map(t => t.index))
  e.remove()
  expect(writeSource(e.score)).toBe('[nota time=3/4] !voice(a){!barRest | !toTime(2/4) !barRest |]} !voice(b){C3/2. | E3/2}')
  expect(beatIssues(timeline(e.score))).toEqual([])
  expect(e.note?.kind).toBe('barRest')
  e.letter('F')
  expect(e.note).toMatchObject({ duration: 'half', dotted: true })
  expect(beatIssues(timeline(e.score))).toEqual([])
  e.undo()
  e.undo()
  expect(writeSource(e.score)).toBe(source)
  e.select(upper[2].index)
  e.input(true)
  e.remove()
  expect(e.state.entering).toBe(true)
  expect(e.note?.pitches[0].step).toBe('D')
  expect(writeSource(e.score)).toBe(source.replace('D4 E4', 'D4'))
})

test('删除连音组和双音震音内的音保留后音拍位，删除和弦内音只移除该音', () => {
  const e = open('[nota time=4/4] !triplet{C4/8 D4/8 E4/8} !tremolo(2){F4 G4} <A4 C5>/2')
  e.pick([1, 3])
  e.remove()
  expect(writeSource(e.score)).toBe('[nota time=4/4] !triplet{C4/8 R/8 E4/8} R/8 G4/8 <A4 C5>/2')
  expect(beatIssues(timeline(e.score))).toEqual([])
  e.select(5, false, e.score.notes[5].pitches[0].id)
  e.remove()
  expect(e.note?.pitches.map(p => p.step)).toEqual(['C'])
  expect(beatIssues(timeline(e.score))).toEqual([])
})

test('跨谱表音与原声部共享拍位，和目标谱表中同拍的音分属不同声部', () => {
  const s = parseSource('[nota time=4/4] !staff(u,treble){C5/1} !staff(l,bass){G3 !onStaff(u){C4 E4} G3}')
  const { items } = timeline(s)
  const upper = items.filter(t => t.staff === 'u')
  expect(upper.map(t => t.at)).toEqual([0, 32, 64])
  expect(upper[1].voice).not.toBe(upper[0].voice)
  expect(upper[1].owner).toBe('l')
  expect(items.filter(t => t.staff === 'l').map(t => t.at)).toEqual([0, 96])
})

test('多小节休止与并行声部逐小节对齐，第三小节同步变拍', () => {
  const s = parseSource('[nota time=4/4] !voice(a){!multiRest(2) | G4/2} !voice(b){C3/1 | D3/1 | !toTime(2/4) E3/2}')
  const tl = timeline(s)
  expect(tl.items.map(t => t.bar)).toEqual([0, 1, 2, 0, 1, 2])
  expect(beatIssues(tl)).toEqual([])
  expect(tl.bars.map(b => b.items.map(t => t.duration))).toEqual([[128, 128], [128, 128], [64, 64]])
})

test('连音组在小节和声部末尾补齐后结束，后续音留在本声部的组外', () => {
  const editor = open('[nota time=4/4] !voice(a){!tuplet(5,4){C4/8 D4/8 E4/8} |]} !voice(b){C3/1}')
  editor.select(2)
  editor.input(true)
  editor.write(null)
  editor.letter('F')
  editor.letter('G')
  expect(writeSource(editor.score)).toBe(
    '[nota time=4/4] !voice(a){!tuplet(5,4){C4/8 D4/8 E4/8 R/8 F4/8} G4/8 |]} !voice(b){C3/1}'
  )
})

test('混合时值已占满三连音时，继续输入不会改动原组', () => {
  const e = open('!triplet{C4 D4/8} |]')
  e.select(1)
  e.input(true)
  e.letter('E')
  expect(writeSource(e.score)).toBe('!triplet{C4 D4/8} E4/8 |]')
})

test('快捷连线可连接节奏符头和有音高音符，休止不能作为端点', () => {
  const editor = open('X X C4 R')
  editor.select(0)
  editor.slur()
  expect(writeSource(editor.score)).toBe('!slur{X X} C4 R')
  editor.select(0)
  editor.slur()
  editor.pick([0, 1, 2])
  editor.slur()
  expect(writeSource(editor.score)).toBe('!slur{X X C4} R')
  editor.select(2)
  expect(editor.linkable).toBe(false)
})
