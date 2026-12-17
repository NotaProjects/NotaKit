import { readFileSync } from 'node:fs'
import { expect, test } from 'vitest'
import { parseSource, writeSource, SourceError, playOrder, timeline } from '../src/notation'
import { bars } from '../src/core/score'

const guide = readFileSync('docs/music-syntax.md', 'utf8')
const examples = [...guide.matchAll(/```(?:text|nota)\n([\s\S]*?)```/g)].map(([, s]) => s.trim())
test.each(examples)('指南谱例可读写并按原拍位重开 %s', source => {
  const score = parseSource(source)
  const text = writeSource(score)
  const reopened = parseSource(text)
  // 文本重读允许重新分配 ID。核对规范谱码、演奏顺序和每个声部的拍位。
  const events = (s: typeof score) => timeline(s).items.map(({ lane, bar, at, duration, note }) => ({
    lane, bar, at, duration, kind: note.kind,
    pitches: note.pitches.map(({ step, alter, octave, accidental }) => ({ step, alter, octave, accidental })),
    lyrics: note.lyrics,
  }))
  expect(writeSource(reopened)).toBe(text)
  expect(playOrder(reopened)).toEqual(playOrder(score))
  expect(events(reopened)).toEqual(events(score))
})

test('换行本身分隔音符，不改变小节、谱面或字符串内容', () => {
  const source = '[nota view=jianpu] C4 C4 G4 G4 | A4 A4 G4/2'
  const expected = parseSource(source)
  for (const separator of ['\n', '\r\n', '\t', '\n  \n']) {
    const score = parseSource(source.replace('G4 G4', 'G4' + separator + 'G4'))
    expect(score.snapshot.score).toEqual(expected.snapshot.score)
    expect(writeSource(score)).toBe(source)
    expect(bars(score).map(b => b.length)).toEqual([4, 3])
  }
  const text = '!text("a  | } [ \\"春\\"") !slur{C4 D4}'
  const result = writeSource(parseSource(text))
  expect(result).toContain('!text("a  | } [ \\"春\\"")')
  expect(writeSource(parseSource(result))).toBe(result)
})

test('显式错误小节、留空、休止与调内音的拼写分别保留', () => {
  const src = '[nota key=G,time=3/4] F4 F#4 Fn4 R | _/4 !space(20mm) <Bbb4 F##5>/8.. | _'
  const score = parseSource(src)
  expect(bars(score).map(b => b.length)).toEqual([4, 2, 1])
  expect(writeSource(score)).toBe(src)
  expect(writeSource(parseSource('[nota] [1 R/4] :| [2 R/2] |]'))).toBe('[nota] [1 R] :| [2 R/2] |]')
})

test.each([
  'R2',
  'R4',
  'G4G4',
  '1 2',
  '[] C4',
  '[N1] C4',
  '[nota version=2] C4',
  '[1 C4]',
  '[nota view=other] C4',
  'C4 [nota] G4',
  '!unknown C4',
  '!tempo(0) C4',
  'C4 !ds',
  'C4 !toCoda',
  '!text("漏引号) C4',
  '!slur{G4',
  '!start(slur,a) C4',
  '[nota] [2 G4',
])('报告错误位置并保留原文 %s', source => {
  expect(() => parseSource(source)).toThrow(SourceError)
  try {
    parseSource(source)
  } catch (error) {
    expect(error).toMatchObject({ source, line: 1 })
  }
})

test('反复保留原小节，区分不同结尾与回跳后的尾声', () => {
  expect(playOrder(parseSource('|: C4 | [1 D4] :| [2 E4] |]'))).toEqual([1, 2, 1, 3])
  expect(playOrder(parseSource('C4 | !segno D4 | E4 !toCoda | F4 !dsAlCoda | !coda G4'))).toEqual([1, 2, 3, 4, 2, 3, 5])
  expect(playOrder(parseSource('C4 | D4 !fine | E4 !dcAlFine'))).toEqual([1, 2, 3, 1, 2])
  expect(playOrder(parseSource('C4 |: D4 :|x3 E4'))).toEqual([1, 2, 2, 2, 3])
})

test('拍位按声部独立推进，三连音和倚音不会挤走下一拍', () => {
  const src =
    '[nota time=4/4] !voice(a){!grace{C4/8} !triplet{D4/8 E4/8 F4/8} G4/2. | !toTime(3/4) _} !voice(b){R/1 | !barRest}'
  const { bars, items } = timeline(parseSource(src))
  expect(bars.map(b => b.length)).toEqual([128, 96])
  expect(items.map(t => t.bar)).toEqual([0, 0, 0, 0, 0, 1, 0, 1])
  expect(items[4].at).toBe(32)
})
