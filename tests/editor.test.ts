import { expect, onTestFinished, test } from 'vitest'
import { Editor } from '../src/core/edit'
import { pitchName } from '../src/core/pitch'
import { bars } from '../src/core/score'
import { writeSource, SourceError } from '../src/notation'

const blank = '[nota view=mixed,time=4/4]'
const samples = {
  两小节旋律: blank + ' C4 C4 G4 G4 | A4 A4 G4/2',
  和弦与双段歌词:
    blank +
    ' !mf !lyric("一","满") C3 !lyric("闪","天") C#4 !slur{!lyric("一","都") G4/4. !lyric("闪","是") G4/8 | !lyric("亮","小") Ab4} !lyric("晶","星") <A4 C5> !lyric("晶","星") G5/2',
}

function open(source: string) {
  const editor = new Editor(source)
  onTestFinished(() => editor.dispose())
  return editor
}

test('连续录入按实际时值分小节，重做恢复光标和末音', () => {
  const e = open(blank)
  e.input(true)
  e.rhythm('quarter')
  for (const step of ['C', 'C', 'G', 'G', 'A', 'A'] as const) e.letter(step)
  e.rhythm('half')
  e.letter('G')
  expect(writeSource(e.score)).toBe(samples['两小节旋律'])
  expect(bars(e.score).map(bar => bar.length)).toEqual([4, 3])
  e.undo()
  expect(e.cursor).toBe(6)
  e.redo()
  expect(e.cursor).toBe(7)
  expect(e.note?.duration).toBe('half')
})

test('调号、跨八度、等音异名和休止在重新打开后仍然可区分', () => {
  const e = open('[nota key=G]')
  e.letter('F')
  e.letter('B')
  e.letter('C')
  e.insert(null)
  e.insert({ step: 'G', alter: -1, octave: 4 })
  const reopened = open(writeSource(e.score))
  expect(reopened.score.notes.map(n => n.pitches.map(pitchName))).toEqual([['F♯4'], ['B4'], ['C5'], [], ['G♭4']])
})

test('跨小节连线随端点向内收缩，撤销恢复完整和弦、附点和歌词', () => {
  const e = open(samples['和弦与双段歌词'])
  const original = e.score.snapshot.score
  e.select(4)
  e.remove()
  expect(e.score.timeline.ranges).toMatchObject([{ mark: { name: 'slur' }, first: 2, last: 3 }])
  e.undo()
  expect(e.score.snapshot.score).toEqual(original)
  e.select(5)
  e.edit({ lyrics: ['改', '词'] })
  expect(e.score.notes[5].lyrics).toEqual(['改', '词'])
  expect(e.canRedo).toBe(false)
  e.undo()
  expect(e.score.snapshot.score).toEqual(original)
})

test('草稿和纯谱码重开后改长音符，均按时值消耗普通休止', () => {
  const e = open(samples['两小节旋律'])
  const secondBar = bars(e.score)[1]
  e.select(1)
  e.rhythm('eighth')
  expect(e.score.notes[2]).toMatchObject({ pitches: [], duration: 'eighth', dotted: false })
  expect(bars(e.score)[1]).toEqual(secondBar)
  const reopened = open('')
  reopened.restore(e.session.draft())
  reopened.select(1)
  reopened.rhythm('quarter')
  expect(writeSource(reopened.score)).toBe(samples['两小节旋律'])
  reopened.undo()
  expect(reopened.score.snapshot.score).toEqual(e.score.snapshot.score)
  const fromText = open(writeSource(e.score))
  fromText.select(1)
  fromText.rhythm('quarter')
  expect(writeSource(fromText.score)).toBe(samples['两小节旋律'])
  e.select(2)
  e.remove('remove')
  e.remove('remove')
  expect(bars(e.score)[1]).toEqual(secondBar)
  expect(bars(e.score)[0]).toHaveLength(3)
})

test('宿主只改分隔空白保留选区与历史，错误回传不覆盖上次有效乐谱', () => {
  const e = open('!text("a  b") C4 D4')
  e.select(1)
  e.letter('E')
  const note = e.note?.id
  const text = writeSource(e.score)
  expect(e.receive(text.replace('C4 E4', 'C4\r\n E4'))).toBe(false)
  expect(e.note?.id).toBe(note)
  expect(() => e.receive('C4\nR2')).toThrow(SourceError)
  expect(e.canUndo).toBe(true)
  expect(writeSource(e.score)).toBe(text)
  expect(e.receive(text.replace('a  b', 'a b'))).toBe(true)
  expect(e.canUndo).toBe(false)
  expect(e.note).toBeUndefined()
})
