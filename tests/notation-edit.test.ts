import { expect, onTestFinished, test } from 'vitest'
import { Editor } from '../src/core/edit'
import { parseSource, timeline, writeSource, playOrder } from '../src/notation'
import { addMark } from '../src/notation/modify'
import { beatIssues } from '../src/notation/beatIssues'

function open(source: string) {
  const editor = new Editor(source)
  onTestFinished(() => editor.dispose())
  return editor
}

test('缩短连音组末音，补入的休止在组内计时，恢复时值后保留下一房', () => {
  const original = '[nota time=1/4] |: [1 !triplet{C4/8 D4/8 E4/8}] :| [2 F4] |]'
  const editor = open(original)
  editor.select(2)
  editor.rhythm('16th')
  expect(writeSource(editor.score)).toContain('E4/16 R/16}] :|')
  expect(beatIssues(timeline(editor.score))).toEqual([])
  editor.rhythm('eighth')
  expect(writeSource(editor.score)).toBe(original)
})

test('输入音名可以填入留空，连续插入保持声部和小节边界', () => {
  const editor = open('!voice(a){C4 _/4 | E4} !voice(b){R/2 | R}')
  editor.select(1)
  editor.letter('D')
  editor.input(true)
  editor.letter('F')
  expect(writeSource(editor.score)).toBe('!voice(a){C4 D4 F4 | E4} !voice(b){R/2 | R}')
  editor.undo()
  expect(writeSource(editor.score)).toBe('!voice(a){C4 D4 | E4} !voice(b){R/2 | R}')
})

test('交叉的圆滑线和渐强线可独立添加和移除，不改变彼此端点', () => {
  const e = open('C4 D4 E4 F4')
  e.apply(addMark(e.score, 0, 2, 'slur*', []), true)
  e.apply(addMark(e.score, 1, 3, 'cresc*', []), true)
  const saved = writeSource(e.score)
  expect(saved).toContain('!start(')
  const { ranges } = timeline(parseSource(saved))
  expect(ranges.map(r => [r.mark.name, r.first, r.last]).sort((a,b) => Number(a[1])-Number(b[1]))).toEqual([
    ['slur', 0, 2],
    ['cresc', 1, 3],
  ])
  const entry = timeline(e.score).ranges.find(r => r.mark.name === 'cresc')!
  e.apply({ type: 'deleteMark', mark: entry.mark.id }, true)
  expect(writeSource(e.score)).toBe('!slur{C4 D4 E4} F4')
})

test('弱起和自由拍不提示，故意多拍、缺拍分别保留', () => {
  const score = parseSource('[nota time=4/4] !pickup C4 | C4/1 D4 | E4 | !toTime(free) R/2 | !toTime(4/4) G4/2.')
  expect(beatIssues(timeline(score)).map(i => [i.measureIndex, i.want, i.got])).toEqual([
    [1, 4, 5],
    [2, 4, 1],
  ])
})

test('复制选段产生独立的音符，保留终止线、原小节边界和组内连线', () => {
  const editor = open('!slur{C4 D4} |]')
  editor.apply(addMark(editor.score, 0, 1, 'copy*', []), true)
  editor.select(2)
  editor.letter('E')
  expect(writeSource(editor.score)).toBe('!slur{C4 D4} !slur{E4 D4} |]')
  editor.undo()
  editor.undo()
  expect(writeSource(editor.score)).toBe('!slur{C4 D4} |]')
})

test('具名跳转仅在回跳后进入指定尾声', () => {
  const score = parseSource('C4 | !segno(A) D4 | E4 !toCoda(B) | F4 !dsAlCoda(A,B) | !coda(B) G4')
  expect(playOrder(score)).toEqual([1, 2, 3, 4, 2, 3, 5])
})

test('录入中的导航可以原样保存，允许稍后添加 Fine 或 To Coda', () => {
  for (const sketch of ['C4 !dcAlFine', 'C4 !dcAlCoda | !coda D4']) {
    expect(writeSource(parseSource(sketch))).toBe(sketch)
  }
})

test('修改歌词延长范围时保留原来的词内位置', () => {
  const editor = open('!lyric("Hel",position=begin) C4 D4')
  editor.apply(addMark(editor.score, 0, 1, 'lyric*', ['Hel']), true)
  expect(writeSource(editor.score)).toBe('!lyric("Hel",position=begin){C4 D4}')
})
