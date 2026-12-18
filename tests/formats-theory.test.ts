import { expect, test } from 'vitest'
import { alter, duration, keys, lengthOf, meter, steps } from '../formats/core/theory'
import { tonic } from '../formats/numbered/symbols'
import { parseSource } from '../src/notation'
import { pitch_keyboard } from '@engine/nota_wasm'

test('独立转换器与 NotaCore 对各调的无点音级、升降和八度解释一致', () => {
  for (const key of keys.flat()) {
    const { pitches } = JSON.parse(pitch_keyboard(key, 38, true, 0))
    for (let degree = 1; degree <= 7; degree++) {
      const pos = tonic(key) + degree - 1
      const step = steps[(pos + 7) % 7]
      expect(pitches[degree - 1]).toEqual({ step, alter: alter(key, step), octave: 4 + Math.floor(pos / 7) })
    }
  }
})

test('混合拍号、附点时值与引擎快照一致', () => {
  const score = parseSource('[nota time=3+2/8] C4/4. D4/8.. E4/32')
  const music = score.snapshot.score.body.Music!
  expect(meter('3+2/8')).toEqual(music.meter)
  for (const item of score.timeline.items) {
    const time = score.snapshot.timing.events[item.note.id].length!
    const length = time.num / time.den
    const d = duration(length)
    expect(d.dots).toBe(item.note.doubleDot ? 2 : Number(item.note.dotted))
    expect(lengthOf(d)).toBe(length)
  }
})
